//! The way to the server: HTTPS through the environment's proxy (`Outer`), and every call over HTTP/2 inside a tunnel
//! made of it (`Tunneled`, tunnel.rs); and `call`, which makes a call again until it answers with gRPC.

use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use http::{HeaderMap, HeaderName, HeaderValue, Method, Request, Response, StatusCode};
use hyper::body::Incoming;
use hyper::client::conn::{http1, http2};
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};
use rustls::pki_types::CertificateDer;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::net::TcpStream;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use super::body::{MessageReader, ReadBody, RelayBody, RequestBody, read_body};
use super::log;
use super::tunnel::{self, Times};

/// A call to the server: its path, headers and whole body.
#[derive(Clone)]
pub struct UpRequest {
    pub path: String,
    pub headers: HeaderMap,
    pub body: RequestBody,
}

/// The server's answer to a call: gRPC's, whose status is in `headers` for an answer with no messages, or else in
/// the body's trailers, which a proxy that speaks HTTP/1.1 may drop.
pub struct UpResponse {
    pub headers: HeaderMap,
    pub body: ReadBody,
}

pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// Where calls go: one attempt at a call, the response when it is gRPC's, or why it is not.
pub trait Upstream: Send + Sync + 'static {
    fn send(self: Arc<Self>, request: UpRequest) -> BoxFuture<Result<UpResponse, String>>;
}

/// The proxy between here and the build server sometimes answers a call itself, with an HTTP error and a page of
/// text, when it could not reach the upstream. That is not gRPC, and passed on as it was it read to buck2 as a corrupt
/// message and failed the whole build. Every call buck2 makes to remote execution is safe to make again: reads, cache
/// lookups, uploads of content named by its hash, and Execute, which runs the action again at worst; and none streams
/// in both directions, so each request body is read whole first, and a call that fails before any of its answer has
/// been passed on is made again. One that still fails is UNAVAILABLE, which buck2 knows how to report.
pub const ATTEMPTS: u32 = 5;
/// How long a connection, or a short request about the tunnel, may take.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(10);

/// A call made until it answers with gRPC, or why it never did.
pub async fn call(upstream: &Arc<dyn Upstream>, request: &UpRequest) -> Result<UpResponse, String> {
    let mut attempt = 1;
    loop {
        match Arc::clone(upstream).send(request.clone()).await {
            Ok(response) => return Ok(response),
            Err(failure) => {
                log(&format!(
                    "{} attempt {attempt} of {ATTEMPTS}: {failure}",
                    request.path
                ));
                if attempt == ATTEMPTS {
                    return Err(failure);
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(250 << (attempt - 1))).await;
        attempt += 1;
    }
}

/// The response when it is gRPC's, or why it is not, with the start of the page the proxy answered instead.
pub async fn grpc_response(response: Response<Incoming>) -> Result<UpResponse, String> {
    let (parts, body) = response.into_parts();
    let grpc = parts
        .headers
        .get(http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/grpc"));
    if parts.status == StatusCode::OK && grpc {
        return Ok(UpResponse {
            headers: parts.headers,
            body: read_body(body),
        });
    }
    let page = MessageReader::new(read_body(body)).page(512).await;
    Err(format!("the proxy answered {}: {page}", parts.status))
}

/// Headers that belong to one connection, which are never passed on.
pub fn hop_by_hop(name: &HeaderName) -> bool {
    matches!(
        name.as_str(),
        "connection"
            | "keep-alive"
            | "proxy-connection"
            | "transfer-encoding"
            | "upgrade"
            | "content-length"
            | "trailer"
            | "host"
    )
}

pub fn copy_headers(to: &mut HeaderMap, from: &HeaderMap) {
    for (name, value) in from {
        if !hop_by_hop(name) {
            to.append(name.clone(), value.clone());
        }
    }
}

// ---- HTTPS through the proxy ----

trait Stream: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Stream for T {}

/// A connection to the server held for another request, and the permit it counts against.
struct Idle {
    sender: http1::SendRequest<RelayBody>,
    _permit: OwnedSemaphorePermit,
}

/// The most connections to the server at once: a tunnel holds two, and one more for each short request about it.
const CONNECTIONS: usize = 64;

/// HTTP/1.1 requests to one server, over TLS and through the environment's HTTPS proxy unless NO_PROXY names the
/// server: at most `CONNECTIONS` at once, and the idle ones kept for the next request.
pub struct Outer {
    /// host:port of the server.
    address: String,
    tls: Option<tokio_rustls::TlsConnector>,
    proxy: Option<Proxy>,
    idle: Mutex<Vec<Idle>>,
    permits: Arc<Semaphore>,
}

/// The proxy to the server, from HTTPS_PROXY. Its address is host:port alone: what the URL says of a user and password
/// is only in `authorization`, which no error or log shows.
pub struct Proxy {
    pub address: String,
    pub authorization: Option<String>,
    /// How the proxy itself is reached, when it is an https:// one.
    pub tls: Option<tokio_rustls::TlsConnector>,
}

impl Outer {
    /// HTTPS to `host` on 443.
    pub fn https(host: &str) -> Result<Arc<Self>, String> {
        let address = with_port(host, 443);
        let [https_proxy, no_proxy, ..] = environment();
        let proxy = proxy_for(&address, &https_proxy, &no_proxy)?;
        Ok(Self::through(
            &address,
            proxy,
            tls_connector(platform_roots())?,
        ))
    }

    /// HTTPS to `address`, host:port, through `proxy`, if any.
    pub fn through(
        address: &str,
        proxy: Option<Proxy>,
        tls: tokio_rustls::TlsConnector,
    ) -> Arc<Self> {
        Arc::new(Self {
            proxy,
            tls: Some(tls),
            ..Self::new(address)
        })
    }

    fn new(address: &str) -> Self {
        Self {
            address: address.to_owned(),
            tls: None,
            proxy: None,
            idle: Mutex::new(Vec::new()),
            permits: Arc::new(Semaphore::new(CONNECTIONS)),
        }
    }

    /// Plain HTTP to `address`, host:port, with no proxy: for tests.
    pub fn plain(address: &str) -> Arc<Self> {
        Arc::new(Self::new(address))
    }

    /// The URL of `path` and query on the server.
    pub fn url(&self, path_and_query: &str) -> String {
        let scheme = if self.tls.is_some() { "https" } else { "http" };
        format!("{scheme}://{}{path_and_query}", self.address)
    }

    async fn connect(&self) -> Result<Box<dyn Stream>, String> {
        let stream = match &self.proxy {
            None => tcp(&self.address)
                .await
                .map_err(|error| format!("connecting to {}: {error}", self.address))?,
            Some(proxy) => {
                let mut stream = tcp(&proxy.address).await.map_err(|error| {
                    format!("connecting to the proxy {}: {error}", proxy.address)
                })?;
                if let Some(connector) = &proxy.tls {
                    stream = tls(connector, &proxy.address, stream).await?;
                }
                let mut connect = format!("CONNECT {0} HTTP/1.1\r\nHost: {0}\r\n", self.address);
                if let Some(authorization) = &proxy.authorization {
                    connect.push_str(&format!("Proxy-Authorization: {authorization}\r\n"));
                }
                connect.push_str("\r\n");
                let asked = async {
                    stream.write_all(connect.as_bytes()).await?;
                    stream.flush().await
                };
                asked
                    .await
                    .map_err(|error| format!("asking the proxy to connect: {error}"))?;
                let mut answer = Vec::new();
                while !answer.ends_with(b"\r\n\r\n") {
                    if answer.len() > 16 << 10 {
                        return Err("the proxy's answer to CONNECT is too long".to_owned());
                    }
                    let byte = stream.read_u8().await.map_err(|error| {
                        format!("reading the proxy's answer to CONNECT: {error}")
                    })?;
                    answer.push(byte);
                }
                let answer = String::from_utf8_lossy(&answer);
                let status = answer.lines().next().unwrap_or_default();
                if status.split_whitespace().nth(1) != Some("200") {
                    return Err(format!("the proxy refused to connect: {status}"));
                }
                stream
            }
        };
        match &self.tls {
            None => Ok(stream),
            Some(connector) => tls(connector, &self.address, stream).await,
        }
    }

    /// A connection ready for a request: an idle one, or a new one once fewer than `CONNECTIONS` are open.
    async fn sender(&self) -> Result<Idle, String> {
        loop {
            let idle = self.idle.lock().unwrap().pop();
            match idle {
                Some(idle) if idle.sender.is_ready() => return Ok(idle),
                Some(_) => continue,
                None => break,
            }
        }
        let permit = Arc::clone(&self.permits)
            .acquire_owned()
            .await
            .map_err(|error| error.to_string())?;
        let stream = tokio::time::timeout(ANSWER_WITHIN, self.connect())
            .await
            .map_err(|_| format!("connecting to {} took too long", self.address))??;
        let (sender, connection) = http1::Builder::new()
            .handshake(TokioIo::new(stream))
            .await
            .map_err(|error| format!("HTTP with {}: {error}", self.address))?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        Ok(Idle {
            sender,
            _permit: permit,
        })
    }

    /// Sends a request, its path and query given as a URL from `url`, its Host set here.
    pub async fn request(
        self: &Arc<Self>,
        mut request: Request<RelayBody>,
    ) -> Result<Response<Incoming>, String> {
        let mut idle = self.sender().await?;
        if let Ok(host) = HeaderValue::from_str(&self.address) {
            request.headers_mut().insert(http::header::HOST, host);
        }
        // An HTTP/1.1 request names its path; the URL's scheme and host are for the proxy and TLS.
        let path = request
            .uri()
            .path_and_query()
            .map_or("/".to_owned(), ToString::to_string);
        *request.uri_mut() = path.parse().map_err(|error| format!("{path}: {error}"))?;
        let response = idle
            .sender
            .send_request(request)
            .await
            .map_err(|error| format!("{}: {error}", self.address))?;
        // Kept for another request once this one's answer has been read.
        let outer = Arc::clone(self);
        tokio::spawn(async move {
            if idle.sender.ready().await.is_ok() {
                outer.idle.lock().unwrap().push(idle);
            }
        });
        Ok(response)
    }
}

/// What the environment says of the way to the server: the proxy, what it is not used for, and the certificates to
/// trust.
pub fn environment() -> [String; 4] {
    let variable = |names: &[&str]| {
        let mut values = names.iter().filter_map(|name| std::env::var(name).ok());
        values.find(|value| !value.is_empty()).unwrap_or_default()
    };
    [
        variable(&["HTTPS_PROXY", "https_proxy"]),
        variable(&["NO_PROXY", "no_proxy"]),
        variable(&["SSL_CERT_FILE"]),
        variable(&["SSL_CERT_DIR"]),
    ]
}

/// A connection to `address`, host:port, that notices when the other end has gone, as when a laptop slept.
async fn tcp(address: &str) -> io::Result<Box<dyn Stream>> {
    let stream = TcpStream::connect(address).await?;
    let _ = stream.set_nodelay(true);
    let keepalive = socket2::TcpKeepalive::new()
        .with_time(Duration::from_secs(30))
        .with_interval(Duration::from_secs(10));
    let _ = socket2::SockRef::from(&stream).set_tcp_keepalive(&keepalive);
    Ok(Box::new(stream))
}

/// TLS with `address`, host:port, over `stream`.
async fn tls(
    connector: &tokio_rustls::TlsConnector,
    address: &str,
    stream: Box<dyn Stream>,
) -> Result<Box<dyn Stream>, String> {
    let host = host_and_port(address).map_or(address, |(host, _)| host);
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    let name = rustls::pki_types::ServerName::try_from(bare.to_owned())
        .map_err(|error| format!("{host}: {error}"))?;
    let stream = connector
        .connect(name, stream)
        .await
        .map_err(|error| format!("TLS with {host}: {error}"))?;
    Ok(Box::new(stream))
}

/// `address`'s host and port, if it names a port. An IPv6 host is in brackets.
fn host_and_port(address: &str) -> Option<(&str, u16)> {
    let (host, port) = address.rsplit_once(':')?;
    if host.contains(':') && !host.ends_with(']') {
        return None;
    }
    Some((host, port.parse().ok()?))
}

fn with_port(address: &str, port: u16) -> String {
    if host_and_port(address).is_some() {
        address.to_owned()
    } else {
        format!("{address}:{port}")
    }
}

/// The proxy to `address`, host:port, given the environment's HTTPS_PROXY and NO_PROXY, read as Go and curl read them.
/// HTTPS_PROXY is `[http[s]://][USER[:PASSWORD]@]HOST[:PORT]`. NO_PROXY lists what no proxy is used for: `*`, a host
/// with its subdomains, or `.HOST` or `*.HOST`, its subdomains alone, each with `:PORT` for only that port.
pub fn proxy_for(
    address: &str,
    https_proxy: &str,
    no_proxy: &str,
) -> Result<Option<Proxy>, String> {
    let (host, port) = host_and_port(address).ok_or("the server's address names no port")?;
    let host = host.to_ascii_lowercase();
    let excluded = no_proxy.split(',').any(|entry| {
        let entry = entry.trim().to_ascii_lowercase();
        let (name, only) = match host_and_port(&entry) {
            Some((name, only)) => (name, Some(only)),
            None => (entry.as_str(), None),
        };
        if only.is_some_and(|only| only != port) {
            return false;
        }
        let name = if name == "*" {
            return true;
        } else {
            name.strip_prefix('*').unwrap_or(name)
        };
        match name.strip_prefix('.') {
            Some(parent) => !parent.is_empty() && host.ends_with(name),
            None => !name.is_empty() && (host == name || host.ends_with(&format!(".{name}"))),
        }
    });
    if https_proxy.is_empty() || excluded {
        return Ok(None);
    }
    // No error here shows any of the URL, which may hold a password.
    let (scheme, rest) = https_proxy
        .split_once("://")
        .unwrap_or(("http", https_proxy));
    let (default_port, tls) = match scheme.to_ascii_lowercase().as_str() {
        "http" => (80, None),
        "https" => (443, Some(tls_connector(platform_roots())?)),
        _ => return Err("HTTPS_PROXY names neither an http:// nor an https:// proxy".to_owned()),
    };
    let (credentials, rest) = match rest.rsplit_once('@') {
        Some((credentials, rest)) => (Some(credentials), rest),
        None => (None, rest),
    };
    let address = rest.split('/').next().unwrap_or(rest);
    if address.is_empty() {
        return Err("HTTPS_PROXY names no host".to_owned());
    }
    let authorization = credentials.map(|credentials| {
        use base64::Engine as _;
        let mut credentials = percent_decode(credentials);
        if !credentials.contains(&b':') {
            credentials.push(b':');
        }
        format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD.encode(credentials)
        )
    });
    Ok(Some(Proxy {
        address: with_port(address, default_port),
        authorization,
        tls,
    }))
}

fn percent_decode(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && let Some(byte) = text
                .get(index + 1..index + 3)
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
        {
            out.push(byte);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    out
}

/// The roots this machine trusts, or those SSL_CERT_FILE and SSL_CERT_DIR name in their place, as a proxy that reads
/// HTTPS needs.
fn platform_roots() -> Vec<CertificateDer<'static>> {
    let found = rustls_native_certs::load_native_certs();
    for error in &found.errors {
        log(&format!("reading this machine's certificates: {error}"));
    }
    found.certs
}

/// TLS that trusts `roots`, and the web's own, for a machine that has none.
pub fn tls_connector(
    roots: Vec<CertificateDer<'static>>,
) -> Result<tokio_rustls::TlsConnector, String> {
    let mut trusted = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    trusted.add_parsable_certificates(roots);
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|error| error.to_string())?
    .with_root_certificates(trusted)
    .with_no_client_auth();
    Ok(tokio_rustls::TlsConnector::from(Arc::new(config)))
}

// ---- Every call through the tunnel ----

/// HTTP/2 over a tunnel to the upstream's tunnel-server: one tunnel carries every call, and a new one is opened when
/// it ends.
pub struct Tunneled {
    pub outer: Arc<Outer>,
    pub authorization: Arc<super::Authorization>,
    pub times: Times,
    pub authority: String,
    held: tokio::sync::Mutex<HeldTunnel>,
}

#[derive(Default)]
struct HeldTunnel {
    sender: Option<http2::SendRequest<RelayBody>>,
    /// When the last tunnel failed to open, and why.
    failed: Option<(Instant, String)>,
}

impl Tunneled {
    pub fn new(
        outer: Arc<Outer>,
        authority: &str,
        authorization: Arc<super::Authorization>,
        times: Times,
    ) -> Arc<Self> {
        Arc::new(Self {
            outer,
            authorization,
            times,
            authority: authority.to_owned(),
            held: tokio::sync::Mutex::default(),
        })
    }

    async fn sender(&self) -> Result<http2::SendRequest<RelayBody>, String> {
        let asked = Instant::now();
        let mut held = self.held.lock().await;
        if let Some(sender) = &held.sender
            && !sender.is_closed()
        {
            return Ok(sender.clone());
        }
        // One that failed to open while this call waited for it failed for this call too: opening one after another,
        // each taking its time to fail, a build's many calls would wait for hours.
        if let Some((when, failure)) = &held.failed
            && *when >= asked
        {
            return Err(failure.clone());
        }
        let opened = self.open().await;
        match &opened {
            Ok(sender) => held.sender = Some(sender.clone()),
            Err(failure) => held.failed = Some((Instant::now(), failure.clone())),
        }
        opened
    }

    async fn open(&self) -> Result<http2::SendRequest<RelayBody>, String> {
        let conn = tunnel::dial(
            Arc::clone(&self.outer),
            Arc::clone(&self.authorization),
            self.times,
        )
        .await?;
        let (sender, connection) = http2::Builder::new(TokioExecutor::new())
            .timer(TokioTimer::new())
            // Enough window for a fast download across an ocean.
            .initial_connection_window_size(32 << 20)
            .initial_stream_window_size(16 << 20)
            .max_concurrent_reset_streams(4096)
            // A tunnel that stops answering is replaced rather than waited on.
            .keep_alive_interval(Duration::from_secs(30))
            .keep_alive_timeout(Duration::from_secs(60))
            .keep_alive_while_idle(true)
            .handshake(TokioIo::new(conn))
            .await
            .map_err(|error| format!("HTTP/2 in the tunnel: {error}"))?;
        tokio::spawn(async move {
            if let Err(error) = connection.await {
                log(&format!("the tunnel's HTTP/2 connection ended: {error}"));
            }
        });
        Ok(sender)
    }
}

impl Upstream for Tunneled {
    fn send(self: Arc<Self>, request: UpRequest) -> BoxFuture<Result<UpResponse, String>> {
        let this = self;
        Box::pin(async move {
            let mut sender = this.sender().await?;
            let mut out = Request::builder()
                .method(Method::POST)
                .uri(format!("http://{}{}", this.authority, request.path))
                .body(request.body.stream())
                .map_err(|error| error.to_string())?;
            copy_headers(out.headers_mut(), &request.headers);
            sender
                .ready()
                .await
                .map_err(|error| format!("the tunnel: {error}"))?;
            let response = sender
                .send_request(out)
                .await
                .map_err(|error| format!("the tunnel: {error}"))?;
            grpc_response(response).await
        })
    }
}
