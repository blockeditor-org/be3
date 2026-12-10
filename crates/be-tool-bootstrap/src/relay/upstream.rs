//! The way to the server: HTTPS through the environment's proxy (`Outer`), each call as its own HTTP/1.1 request
//! (`Plain`) or every call over HTTP/2 inside the tunnel (`Tunneled`, tunnel.rs); and `call`, which makes a call
//! again until it answers with gRPC.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::Bytes;
use http::{HeaderMap, HeaderName, HeaderValue, Method, Request, Response, StatusCode};
use hyper::body::Incoming;
use hyper::client::conn::{http1, http2};
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::net::TcpStream;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use super::body::{MessageReader, ReadBody, RelayBody, read_body};
use super::log;
use super::tunnel::{self, Times};

/// A call to the server: its path, headers and whole body.
#[derive(Clone)]
pub struct UpRequest {
    pub path: String,
    pub headers: HeaderMap,
    pub body: Bytes,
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

/// HTTP/1.1 requests to one server, over TLS and through the environment's HTTPS proxy unless NO_PROXY names the
/// server: at most `connections` at once, and the idle ones kept for the next request.
pub struct Outer {
    /// host:port of the server.
    address: String,
    host: String,
    tls: Option<tokio_rustls::TlsConnector>,
    proxy: Option<Proxy>,
    idle: Mutex<Vec<Idle>>,
    permits: Arc<Semaphore>,
}

struct Proxy {
    address: String,
    authorization: Option<String>,
}

impl Outer {
    /// HTTPS to `host` on 443.
    pub fn https(host: &str, connections: usize) -> Result<Arc<Self>, String> {
        let address = if host.contains(':') {
            host.to_owned()
        } else {
            format!("{host}:443")
        };
        let bare = address.rsplit_once(':').map_or(host, |(bare, _)| bare);
        Ok(Arc::new(Self {
            host: bare.to_owned(),
            proxy: proxy_for(bare)?,
            tls: Some(tls_connector()?),
            address,
            idle: Mutex::new(Vec::new()),
            permits: Arc::new(Semaphore::new(connections)),
        }))
    }

    /// Plain HTTP to `address`, host:port, with no proxy: for tests.
    pub fn plain(address: &str) -> Arc<Self> {
        Arc::new(Self {
            host: address.to_owned(),
            address: address.to_owned(),
            tls: None,
            proxy: None,
            idle: Mutex::new(Vec::new()),
            permits: Arc::new(Semaphore::new(64)),
        })
    }

    /// The URL of `path` and query on the server.
    pub fn url(&self, path_and_query: &str) -> String {
        let scheme = if self.tls.is_some() { "https" } else { "http" };
        format!("{scheme}://{}{path_and_query}", self.address)
    }

    async fn connect(&self) -> Result<Box<dyn Stream>, String> {
        let stream = match &self.proxy {
            None => TcpStream::connect(&self.address)
                .await
                .map_err(|error| format!("connecting to {}: {error}", self.address))?,
            Some(proxy) => {
                let mut stream = TcpStream::connect(&proxy.address).await.map_err(|error| {
                    format!("connecting to the proxy {}: {error}", proxy.address)
                })?;
                let mut connect = format!("CONNECT {0} HTTP/1.1\r\nHost: {0}\r\n", self.address);
                if let Some(authorization) = &proxy.authorization {
                    connect.push_str(&format!("Proxy-Authorization: {authorization}\r\n"));
                }
                connect.push_str("\r\n");
                stream
                    .write_all(connect.as_bytes())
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
        let _ = stream.set_nodelay(true);
        match &self.tls {
            None => Ok(Box::new(stream)),
            Some(connector) => {
                let name = rustls::pki_types::ServerName::try_from(self.host.clone())
                    .map_err(|error| format!("{}: {error}", self.host))?;
                let stream = connector
                    .connect(name, stream)
                    .await
                    .map_err(|error| format!("TLS with {}: {error}", self.host))?;
                Ok(Box::new(stream))
            }
        }
    }

    /// A connection ready for a request: an idle one, or a new one once fewer than `connections` are open.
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
        let stream = self.connect().await?;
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

/// The proxy for `host` from HTTPS_PROXY, unless NO_PROXY names the host.
fn proxy_for(host: &str) -> Result<Option<Proxy>, String> {
    let variable = |names: [&str; 2]| {
        names
            .iter()
            .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
    };
    let Some(url) = variable(["HTTPS_PROXY", "https_proxy"]) else {
        return Ok(None);
    };
    let excluded = variable(["NO_PROXY", "no_proxy"]).unwrap_or_default();
    for entry in excluded
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
    {
        let entry = entry.trim_start_matches("*.").trim_start_matches('.');
        if entry == "*" || host == entry || host.ends_with(&format!(".{entry}")) {
            return Ok(None);
        }
    }
    let rest = url.strip_prefix("http://").ok_or_else(|| {
        format!("the proxy {url} is not http://: only an HTTP proxy is supported")
    })?;
    let rest = rest.split('/').next().unwrap_or(rest);
    let (credentials, address) = match rest.rsplit_once('@') {
        Some((credentials, address)) => (Some(credentials), address),
        None => (None, rest),
    };
    let address = if address.contains(':') {
        address.to_owned()
    } else {
        format!("{address}:80")
    };
    let authorization = credentials.map(|credentials| {
        use base64::Engine as _;
        format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD.encode(percent_decode(credentials))
        )
    });
    Ok(Some(Proxy {
        address,
        authorization,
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

/// TLS that trusts the web's roots and those SSL_CERT_FILE names, as a proxy that reads HTTPS needs.
fn tls_connector() -> Result<tokio_rustls::TlsConnector, String> {
    use rustls::pki_types::CertificateDer;
    use rustls::pki_types::pem::PemObject as _;
    let mut roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    if let Some(file) = std::env::var_os("SSL_CERT_FILE").filter(|file| !file.is_empty()) {
        let certificates = CertificateDer::pem_file_iter(&file)
            .map_err(|error| format!("reading SSL_CERT_FILE: {error}"))?;
        for certificate in certificates.flatten() {
            let _ = roots.add(certificate);
        }
    }
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|error| error.to_string())?
    .with_root_certificates(roots)
    .with_no_client_auth();
    Ok(tokio_rustls::TlsConnector::from(Arc::new(config)))
}

// ---- Each call its own request ----

/// Each call as its own HTTP/1.1 request through the proxy.
pub struct Plain {
    pub outer: Arc<Outer>,
}

impl Upstream for Plain {
    fn send(self: Arc<Self>, request: UpRequest) -> BoxFuture<Result<UpResponse, String>> {
        let outer = Arc::clone(&self.outer);
        Box::pin(async move {
            let mut out = Request::builder()
                .method(Method::POST)
                .uri(outer.url(&request.path))
                .body(RelayBody::data(request.body))
                .map_err(|error| error.to_string())?;
            copy_headers(out.headers_mut(), &request.headers);
            grpc_response(outer.request(out).await?).await
        })
    }
}

// ---- Every call through the tunnel ----

/// HTTP/2 over a tunnel to the upstream's tunnel-server: one tunnel carries every call, and a new one is opened when
/// it ends.
pub struct Tunneled {
    pub outer: Arc<Outer>,
    pub base: String,
    pub authorization: Arc<super::Authorization>,
    pub times: Times,
    pub authority: String,
    sender: tokio::sync::Mutex<Option<http2::SendRequest<RelayBody>>>,
}

impl Tunneled {
    pub fn new(
        outer: Arc<Outer>,
        authority: &str,
        authorization: Arc<super::Authorization>,
        times: Times,
    ) -> Arc<Self> {
        Arc::new(Self {
            base: tunnel::TUNNEL_PATH.to_owned(),
            outer,
            authorization,
            times,
            authority: authority.to_owned(),
            sender: tokio::sync::Mutex::new(None),
        })
    }

    async fn sender(&self) -> Result<http2::SendRequest<RelayBody>, String> {
        let mut held = self.sender.lock().await;
        if let Some(sender) = held.as_ref()
            && !sender.is_closed()
        {
            return Ok(sender.clone());
        }
        let conn = tunnel::dial(
            Arc::clone(&self.outer),
            &self.base,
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
        *held = Some(sender.clone());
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
                .body(RelayBody::data(request.body))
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
