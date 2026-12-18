use std::collections::VecDeque;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use be_block_protocol::MAX_FRAME_BYTES;
use futures_util::{
    SinkExt, StreamExt,
    stream::{SplitSink, SplitStream},
};
use rustls::pki_types::{CertificateDer, pem::PemObject};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::Instant;
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream, client_async_tls_with_config,
    tungstenite::{Message, client::IntoClientRequest, protocol::WebSocketConfig},
};

use super::Frame;

mod http;

pub(crate) use http::{exchange, post_once, request};

/// A connection a socket or request runs over: TCP (through a proxy's tunnel or not), or one a
/// `Dial` made.
pub(crate) trait Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send {}

impl<T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send> Io for T {}

/// Makes each connection in place of reaching the URL's host, whatever it names: a stream in
/// memory to a server in process (be-server's `listen::Dialer`), for the deterministic test host
/// (projects/be3/guides/test_host.md, The server inside). None once nothing listens.
pub type Dial = Arc<dyn Fn() -> Option<tokio::io::DuplexStream> + Send + Sync>;

/// A new connection `dial` made.
fn dialed(dial: &Dial) -> Result<Box<dyn Io>, String> {
    dial()
        .map(|stream| Box::new(stream) as Box<dyn Io>)
        .ok_or_else(|| "nothing listens where the network dials".to_owned())
}

type Stream = WebSocketStream<MaybeTlsStream<Box<dyn Io>>>;

pub(crate) enum Writer {
    Socket(SplitSink<Stream, Message>),
    Channel(tokio::sync::mpsc::UnboundedSender<Vec<u8>>),
}

pub(crate) enum Reader {
    Socket(SplitStream<Stream>),
    Channel(tokio::sync::mpsc::UnboundedReceiver<Frame>),
}

pub(crate) fn spawn(future: impl Future<Output = ()> + Send + 'static) {
    tokio::spawn(future);
}

pub(crate) async fn connect(url: &str) -> Result<(Writer, Reader), String> {
    let (writer, reader) = open(url).await?;
    Ok(match latency()? {
        Some(latency) => delayed(writer, reader, latency / 2),
        None => (writer, reader),
    })
}

fn latency() -> Result<Option<Duration>, String> {
    let Ok(value) = std::env::var("BE_LATENCY") else {
        return Ok(None);
    };
    let milliseconds: u64 = value.trim().parse().map_err(|_| {
        format!("BE_LATENCY is {value:?}, and should be a round trip in milliseconds")
    })?;
    Ok((milliseconds > 0).then(|| Duration::from_millis(milliseconds)))
}

fn delayed(mut writer: Writer, mut reader: Reader, delay: Duration) -> (Writer, Reader) {
    let (sending, mut outbound) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
    let (inbound, frames) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        let mut sent: VecDeque<(Instant, Vec<u8>)> = VecDeque::new();
        let mut heard: VecDeque<(Instant, Frame)> = VecDeque::new();
        let mut reading = true;
        let mut writing = true;
        while writing || !sent.is_empty() {
            let due = [
                sent.front().map(|(at, _)| *at),
                heard.front().map(|(at, _)| *at),
            ]
            .into_iter()
            .flatten()
            .min();
            tokio::select! {
                bytes = outbound.recv(), if writing => match bytes {
                    Some(bytes) => sent.push_back((Instant::now() + delay, bytes)),
                    None => writing = false,
                },
                frame = reader.next(), if reading => match frame {
                    Some(Frame::Ping(payload)) => {
                        if writer.pong(payload).await.is_err() {
                            return;
                        }
                    }
                    frame => {
                        let frame = frame.unwrap_or(Frame::Closed);
                        reading = matches!(frame, Frame::Binary(_));
                        heard.push_back((Instant::now() + delay, frame));
                    }
                },
                () = tokio::time::sleep_until(due.unwrap_or_else(Instant::now)), if due.is_some() => {
                    let now = Instant::now();
                    while let Some((_, bytes)) = sent.pop_front_if(|(at, _)| *at <= now) {
                        if writer.send(bytes).await.is_err() {
                            let _ = inbound.send(Frame::Closed);
                            return;
                        }
                    }
                    while let Some((_, frame)) = heard.pop_front_if(|(at, _)| *at <= now) {
                        let _ = inbound.send(frame);
                    }
                }
            }
        }
    });
    (Writer::Channel(sending), Reader::Channel(frames))
}

async fn open(url: &str) -> Result<(Writer, Reader), String> {
    if url.starts_with("http://") || url.starts_with("https://") {
        let (writer, reader) = http::connect(url).await?;
        return Ok((Writer::Channel(writer), Reader::Channel(reader)));
    }
    socket(url, &[], None).await
}

/// Opens a WebSocket to `url`, sending `headers` with its handshake as given, and the gateway's
/// authorization in place of any of theirs, through `HTTPS_PROXY` for a `wss:` URL, or over a
/// connection `dial` makes.
pub(crate) async fn socket(
    url: &str,
    headers: &[(String, String)],
    dial: Option<&Dial>,
) -> Result<(Writer, Reader), String> {
    let config = WebSocketConfig {
        max_frame_size: Some(MAX_FRAME_BYTES),
        max_message_size: Some(MAX_FRAME_BYTES),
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
    // The host's own credential for the gateway, after them, so it is the one sent.
    if let Some(header) = crate::authorization(url) {
        request.headers_mut().insert(
            "be3-gateway-authorization",
            header
                .parse()
                .map_err(|_| "the Authorization header is not valid".to_owned())?,
        );
    }
    let target = request.uri().clone();
    let host = target.host().unwrap_or_default().to_owned();
    let secure = target.scheme_str() == Some("wss");
    let stream: Box<dyn Io> = match (dial, proxy_for(&host).filter(|_| secure)) {
        (Some(dial), _) => dialed(dial)?,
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
    Ok((Writer::Socket(sink), Reader::Socket(source)))
}

fn proxy_for(host: &str) -> Option<String> {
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

const TUNNEL_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

async fn tunnel(proxy: &str, host: &str, port: u16) -> Result<TcpStream, String> {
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

impl Writer {
    pub(crate) async fn send(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        self.send_message(Message::Binary(bytes)).await
    }

    pub(crate) async fn pong(&mut self, payload: Vec<u8>) -> Result<(), String> {
        self.send_message(Message::Pong(payload)).await
    }

    async fn send_message(&mut self, message: Message) -> Result<(), String> {
        match self {
            Self::Socket(sink) => sink.send(message).await.map_err(|error| error.to_string()),
            Self::Channel(posts) => match message {
                Message::Binary(bytes) => posts
                    .send(bytes)
                    .map_err(|_| "the connection closed".to_owned()),
                _ => Ok(()),
            },
        }
    }
}

impl Reader {
    pub(crate) async fn next(&mut self) -> Option<Frame> {
        let source = match self {
            Self::Socket(source) => source,
            Self::Channel(frames) => return frames.recv().await,
        };
        loop {
            return match source.next().await? {
                Ok(Message::Binary(bytes)) => Some(Frame::Binary(bytes)),
                Ok(Message::Ping(payload)) => Some(Frame::Ping(payload)),
                Ok(Message::Text(_) | Message::Pong(_) | Message::Frame(_)) => continue,
                Ok(Message::Close(_)) | Err(_) => Some(Frame::Closed),
            };
        }
    }
}
