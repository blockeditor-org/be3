use std::sync::Arc;

use futures_util::{
    SinkExt, StreamExt,
    stream::{SplitSink, SplitStream},
};
use rustls::pki_types::{CertificateDer, pem::PemObject};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream, client_async_tls_with_config,
    tungstenite::{Message, client::IntoClientRequest, protocol::WebSocketConfig},
};

/// A connection a socket or request runs over: TCP (through a proxy's tunnel or not), or one a
/// `Dial` made.
pub trait Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send {}

impl<T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send> Io for T {}

/// Makes each connection in place of reaching the URL's host, which it is given: a stream in
/// memory to a server in process (be-server's `listen::Dialer`), for the deterministic test host
/// (projects/be3/guides/test_host.md, The server inside). None where nothing listens.
pub type Dial = Arc<dyn Fn(&str) -> Option<tokio::io::DuplexStream> + Send + Sync>;

/// A new connection `dial` made to `host`.
pub fn dialed(dial: &Dial, host: &str) -> Result<Box<dyn Io>, String> {
    dial(host)
        .map(|stream| Box::new(stream) as Box<dyn Io>)
        .ok_or_else(|| "nothing listens where the network dials".to_owned())
}

type Stream = WebSocketStream<MaybeTlsStream<Box<dyn Io>>>;

/// What a socket hears.
pub enum Frame {
    Binary(Vec<u8>),
    Ping(Vec<u8>),
    Closed,
}

/// The end of a socket that sends.
pub struct SocketWriter(SplitSink<Stream, Message>);

/// The end of a socket that hears.
pub struct SocketReader(SplitStream<Stream>);

/// Opens a WebSocket to `url`, sending `headers` with its handshake as given and then
/// `replacing` in place of any of theirs of the same names, through `HTTPS_PROXY` for a `wss:`
/// URL, or over a connection `dial` makes, taking messages of at most `max_message` bytes.
pub async fn socket(
    url: &str,
    headers: &[(String, String)],
    replacing: &[(String, String)],
    dial: Option<&Dial>,
    max_message: usize,
) -> Result<(SocketWriter, SocketReader), String> {
    let config = WebSocketConfig {
        max_frame_size: Some(max_message),
        max_message_size: Some(max_message),
        ..WebSocketConfig::default()
    };
    let mut request = url
        .into_client_request()
        .map_err(|error| error.to_string())?;
    // A guest's headers go as given (projects/be3/decisions/plugins_are_trusted_for_now.md); a header that
    // HTTP cannot carry fails the handshake rather than being dropped.
    for (name, value) in headers {
        let name = tokio_tungstenite::tungstenite::http::HeaderName::from_bytes(name.as_bytes())
            .map_err(|_| format!("the header {name:?} is not valid"))?;
        let value = value
            .parse()
            .map_err(|_| format!("the value of the header {name} is not valid"))?;
        request.headers_mut().append(name, value);
    }
    // After them, so they are the ones sent.
    for (name, value) in replacing {
        let name = tokio_tungstenite::tungstenite::http::HeaderName::from_bytes(name.as_bytes())
            .map_err(|_| format!("the header {name:?} is not valid"))?;
        let value = value
            .parse()
            .map_err(|_| format!("the value of the header {name} is not valid"))?;
        request.headers_mut().insert(name, value);
    }
    let target = request.uri().clone();
    let host = target.host().unwrap_or_default().to_owned();
    let secure = target.scheme_str() == Some("wss");
    let stream: Box<dyn Io> = match (dial, proxy_for(&host).filter(|_| secure)) {
        (Some(dial), _) => dialed(dial, &host)?,
        (None, Some(proxy)) => {
            let port = target.port_u16().unwrap_or(443);
            let stream = tokio::time::timeout(TUNNEL_WAIT, tunnel(&proxy, &host, port))
                .await
                .map_err(|_| format!("the proxy at {proxy} did not open a tunnel in time"))??;
            Box::new(stream)
        }
        (None, None) => {
            let port = target.port_u16().unwrap_or(if secure { 443 } else { 80 });
            let stream = TcpStream::connect((host.trim_matches(['[', ']']), port))
                .await
                .map_err(|error| format!("could not reach {host}: {error}"))?;
            let _ = stream.set_nodelay(true);
            Box::new(stream)
        }
    };
    let connector = match secure {
        true => Some(Connector::Rustls(Arc::new(tls_config()?))),
        false => Some(Connector::Plain),
    };
    let (socket, _) = client_async_tls_with_config(request, stream, Some(config), connector)
        .await
        .map_err(|error| error.to_string())?;
    let (sink, source) = socket.split();
    Ok((SocketWriter(sink), SocketReader(source)))
}

pub fn proxy_for(host: &str) -> Option<String> {
    let proxy = ["HTTPS_PROXY", "https_proxy"]
        .iter()
        .find_map(|name| std::env::var(name).ok())
        .filter(|proxy| !proxy.trim().is_empty())?;
    let bypassed = ["NO_PROXY", "no_proxy"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .flat_map(|list| {
            list.split(',')
                .map(|entry| entry.trim().trim_start_matches('.').to_owned())
                .collect::<Vec<_>>()
        })
        .any(|entry| !entry.is_empty() && (host == entry || host.ends_with(&format!(".{entry}"))));
    let local = matches!(host, "localhost" | "127.0.0.1" | "::1" | "[::1]");
    (!bypassed && !local).then_some(proxy)
}

pub const TUNNEL_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

pub async fn tunnel(proxy: &str, host: &str, port: u16) -> Result<TcpStream, String> {
    let proxy = proxy.trim();
    let address = match proxy.split_once("://") {
        None => proxy,
        Some(("http", address)) => address,
        Some((scheme, _)) => {
            return Err(format!(
                "the proxy {proxy} is {scheme}, and only http:// proxies are supported"
            ));
        }
    };
    let address = address.trim_end_matches('/');
    let mut stream = TcpStream::connect(address)
        .await
        .map_err(|error| format!("could not reach the proxy at {address}: {error}"))?;
    stream
        .write_all(
            format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n\r\n").as_bytes(),
        )
        .await
        .map_err(|error| error.to_string())?;
    let mut answer = Vec::new();
    let mut byte = [0u8; 1];
    while !answer.ends_with(b"\r\n\r\n") {
        if answer.len() > 16 * 1024 {
            return Err("the proxy sent an overlong answer".to_owned());
        }
        let read = stream
            .read(&mut byte)
            .await
            .map_err(|error| error.to_string())?;
        if read == 0 {
            return Err("the proxy closed the connection".to_owned());
        }
        answer.push(byte[0]);
    }
    let status = String::from_utf8_lossy(&answer);
    let line = status.lines().next().unwrap_or_default();
    match line.split_whitespace().nth(1) {
        Some("200") => Ok(stream),
        _ => Err(format!("the proxy refused {host}:{port}: {line}")),
    }
}

/// What a connection made outside a browser trusts: the web's roots, and the certificates
/// `SSL_CERT_FILE` (or curl's or requests' variable) names, which a proxy that terminates TLS,
/// as a cloud environment's does, signs with. `be` downloads its release's apps with it too.
pub fn tls_config() -> Result<rustls::ClientConfig, String> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    for name in ["SSL_CERT_FILE", "CURL_CA_BUNDLE", "REQUESTS_CA_BUNDLE"] {
        let Ok(path) = std::env::var(name) else {
            continue;
        };
        let certificates = CertificateDer::pem_file_iter(&path)
            .map_err(|error| format!("could not read {path}: {error}"))?;
        for certificate in certificates.flatten() {
            let _ = roots.add(certificate);
        }
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Ok(rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|error| error.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth())
}

impl SocketWriter {
    pub async fn send(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        self.0
            .send(Message::Binary(bytes))
            .await
            .map_err(|error| error.to_string())
    }

    pub async fn pong(&mut self, payload: Vec<u8>) -> Result<(), String> {
        self.0
            .send(Message::Pong(payload))
            .await
            .map_err(|error| error.to_string())
    }
}

impl SocketReader {
    /// What it hears next, a text or pong skipped: closed once it ends.
    pub async fn next(&mut self) -> Option<Frame> {
        loop {
            return match self.0.next().await? {
                Ok(Message::Binary(bytes)) => Some(Frame::Binary(bytes)),
                Ok(Message::Ping(payload)) => Some(Frame::Ping(payload)),
                Ok(Message::Text(_) | Message::Pong(_) | Message::Frame(_)) => continue,
                Ok(Message::Close(_)) | Err(_) => Some(Frame::Closed),
            };
        }
    }
}
