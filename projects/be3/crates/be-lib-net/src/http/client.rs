use std::{
    io::Read as _,
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
    task::{Context, Poll},
    time::Duration,
};

use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf},
    net::TcpStream,
};

use super::Error;
use crate::{Dial, Io, TUNNEL_WAIT, proxy_for, tls_config, tunnel};

/// Longest a request may go with no bytes moving either way before it fails. A large one or its
/// answer on a slow link takes as long as it takes, as long as its bytes keep moving.
const QUIET_WAIT: Duration = Duration::from_secs(120);
pub const MAX_HEAD_BYTES: usize = 16 * 1024;
const MAX_HEADERS: usize = 64;

/// When bytes last moved on a client's connection, either way.
#[derive(Clone)]
pub struct Moved(Arc<Mutex<tokio::time::Instant>>);

impl Moved {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(tokio::time::Instant::now())))
    }

    pub fn now(&self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = tokio::time::Instant::now();
    }

    pub fn last(&self) -> tokio::time::Instant {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A connection that notes in its `Moved` each time bytes are read or written.
pub struct Moving {
    pub inner: Box<dyn Io>,
    pub moved: Moved,
}

impl AsyncRead for Moving {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let before = buffer.filled().len();
        let polled = Pin::new(&mut self.inner).poll_read(context, buffer);
        if buffer.filled().len() > before {
            self.moved.now();
        }
        polled
    }
}

impl AsyncWrite for Moving {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        let polled = Pin::new(&mut self.inner).poll_write(context, buffer);
        if matches!(polled, Poll::Ready(Ok(written)) if written > 0) {
            self.moved.now();
        }
        polled
    }

    fn poll_flush(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(context)
    }

    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(context)
    }
}

/// Runs `exchange`, failing it once no bytes have moved for `QUIET_WAIT`.
pub async fn while_moving<T>(
    exchange: impl Future<Output = Result<T, String>>,
    moved: &Moved,
) -> Result<T, String> {
    moved.now();
    let mut exchange = std::pin::pin!(exchange);
    loop {
        tokio::select! {
            done = &mut exchange => return done,
            () = tokio::time::sleep_until(moved.last() + QUIET_WAIT) => {
                if moved.last() + QUIET_WAIT <= tokio::time::Instant::now() {
                    return Err("the server stopped answering".to_owned());
                }
            }
        }
    }
}

/// Where a request goes: its scheme, host, port and path.
#[derive(Clone)]
pub struct Target {
    pub secure: bool,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Target {
    pub fn parse(url: &str) -> Result<Self, String> {
        let (scheme, rest) = url
            .split_once("://")
            .ok_or_else(|| format!("{url} has no scheme"))?;
        let secure = match scheme {
            "https" => true,
            "http" => false,
            other => return Err(format!("{other} is not http or https")),
        };
        let (authority, path) = match rest.find('/') {
            Some(slash) => (&rest[..slash], &rest[slash..]),
            None => (rest, "/"),
        };
        let default = if secure { 443 } else { 80 };
        let (host, port) = match authority.strip_prefix('[') {
            Some(bracketed) => {
                let (host, after) = bracketed
                    .split_once(']')
                    .ok_or_else(|| format!("{authority} is not a valid host"))?;
                (host, after.strip_prefix(':'))
            }
            None => match authority.rsplit_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (authority, None),
            },
        };
        let port = match port {
            Some(port) => port
                .parse()
                .map_err(|_| format!("{authority} has no valid port"))?,
            None => default,
        };
        Ok(Self {
            secure,
            host: host.to_owned(),
            port,
            path: path.to_owned(),
        })
    }

    pub fn host_header(&self) -> String {
        let host = match self.host.contains(':') {
            true => format!("[{}]", self.host),
            false => self.host.clone(),
        };
        match (self.secure, self.port) {
            (true, 443) | (false, 80) => host,
            (_, port) => format!("{host}:{port}"),
        }
    }

    /// A connection to it, or one `dial` makes.
    pub async fn open(&self, dial: Option<&Dial>) -> Result<Box<dyn Io>, String> {
        if let Some(dial) = dial {
            return crate::dialed(dial, &self.host);
        }
        let stream = match proxy_for(&self.host).filter(|_| self.secure) {
            Some(proxy) => tokio::time::timeout(TUNNEL_WAIT, tunnel(&proxy, &self.host, self.port))
                .await
                .map_err(|_| format!("the proxy at {proxy} did not open a tunnel in time"))??,
            None => TcpStream::connect((self.host.as_str(), self.port))
                .await
                .map_err(|error| format!("could not reach {}: {error}", self.host))?,
        };
        let _ = stream.set_nodelay(true);
        if !self.secure {
            return Ok(Box::new(stream));
        }
        let name = rustls::pki_types::ServerName::try_from(self.host.clone())
            .map_err(|_| format!("{} is not a valid server name", self.host))?;
        let tls = tokio_rustls::TlsConnector::from(Arc::new(tls_config()?))
            .connect(name, stream)
            .await
            .map_err(|error| format!("could not open TLS to {}: {error}", self.host))?;
        Ok(Box::new(tls))
    }
}

/// The connection closed before any answer: one reused may have gone stale, and the request may
/// be sent again on a new one.
pub struct Stale;

/// How an answer's body is delimited.
pub enum Framing {
    Chunked,
    Length(usize),
    ToEnd,
}

/// An answer's status line and headers, and the bytes read past them.
pub struct Head {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    /// Whether the connection closes after it.
    pub close: bool,
    pub framing: Framing,
    pub rest: Vec<u8>,
}

impl Head {
    /// The value of its header `name`, if it has one.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

pub enum BodyError {
    /// The body is longer than the limit it was read with.
    TooLarge,
    Failed(String),
}

impl From<std::io::Error> for BodyError {
    fn from(error: std::io::Error) -> Self {
        Self::Failed(error.to_string())
    }
}

impl BodyError {
    pub fn message(self) -> String {
        match self {
            Self::TooLarge => "the server's answer is too long".to_owned(),
            Self::Failed(error) => error,
        }
    }
}

const CLOSED_MID_ANSWER: &str = "the server closed the connection mid-answer";

pub async fn read_head(stream: &mut Box<dyn Io>) -> Result<Result<Head, String>, Stale> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 8192];
    let size = loop {
        let mut headers = [httparse::EMPTY_HEADER; MAX_HEADERS];
        let mut response = httparse::Response::new(&mut headers);
        match response.parse(&buffer) {
            Ok(httparse::Status::Complete(size)) => break size,
            Ok(httparse::Status::Partial) if buffer.len() <= MAX_HEAD_BYTES => {}
            _ => return Ok(Err("the server's answer is not HTTP".to_owned())),
        }
        let read = match stream.read(&mut chunk).await {
            Ok(read) => read,
            Err(_) if buffer.is_empty() => return Err(Stale),
            Err(error) => return Ok(Err(error.to_string())),
        };
        if read == 0 {
            return match buffer.is_empty() {
                true => Err(Stale),
                false => Ok(Err(CLOSED_MID_ANSWER.to_owned())),
            };
        }
        buffer.extend_from_slice(&chunk[..read]);
    };
    let mut headers = [httparse::EMPTY_HEADER; MAX_HEADERS];
    let mut parsed = httparse::Response::new(&mut headers);
    let _ = parsed.parse(&buffer);
    let header = |name: &str| {
        parsed
            .headers
            .iter()
            .find(|header| header.name.eq_ignore_ascii_case(name))
            .and_then(|header| std::str::from_utf8(header.value).ok())
            .map(|value| value.trim().to_owned())
    };
    let chunked = header("transfer-encoding")
        .is_some_and(|value| value.to_ascii_lowercase().contains("chunked"));
    let length = match header("content-length") {
        Some(value) => match value.parse::<usize>() {
            Ok(length) => Some(length),
            Err(_) => return Ok(Err("the server's answer has a malformed length".to_owned())),
        },
        None => None,
    };
    let framing = match (chunked, length) {
        (true, _) => Framing::Chunked,
        (false, Some(length)) => Framing::Length(length),
        (false, None) => Framing::ToEnd,
    };
    let close = header("connection").is_some_and(|value| value.eq_ignore_ascii_case("close"))
        || matches!(framing, Framing::ToEnd);
    Ok(Ok(Head {
        status: parsed.code.unwrap_or_default(),
        headers: parsed
            .headers
            .iter()
            .filter_map(|header| {
                let value = std::str::from_utf8(header.value).ok()?;
                Some((header.name.to_owned(), value.trim().to_owned()))
            })
            .collect(),
        close,
        framing,
        rest: buffer.split_off(size),
    }))
}

/// Reads a body delimited by `framing`, failing with `TooLarge` once it is longer than `limit`.
pub async fn read_body(
    stream: &mut Box<dyn Io>,
    framing: Framing,
    rest: Vec<u8>,
    limit: usize,
) -> Result<Vec<u8>, BodyError> {
    match framing {
        Framing::Chunked => dechunk(stream, rest, limit).await,
        Framing::Length(length) if length > limit => Err(BodyError::TooLarge),
        Framing::Length(length) => exactly(stream, rest, length).await,
        Framing::ToEnd => to_end(stream, rest, limit).await,
    }
}

async fn exactly(
    stream: &mut Box<dyn Io>,
    mut body: Vec<u8>,
    length: usize,
) -> Result<Vec<u8>, BodyError> {
    let mut chunk = [0u8; 8192];
    while body.len() < length {
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            return Err(BodyError::Failed(CLOSED_MID_ANSWER.to_owned()));
        }
        body.extend_from_slice(&chunk[..read]);
    }
    body.truncate(length);
    Ok(body)
}

async fn to_end(
    stream: &mut Box<dyn Io>,
    mut body: Vec<u8>,
    limit: usize,
) -> Result<Vec<u8>, BodyError> {
    let mut chunk = [0u8; 8192];
    loop {
        if body.len() > limit {
            return Err(BodyError::TooLarge);
        }
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            return Ok(body);
        }
        body.extend_from_slice(&chunk[..read]);
    }
}

async fn dechunk(
    stream: &mut Box<dyn Io>,
    mut pending: Vec<u8>,
    limit: usize,
) -> Result<Vec<u8>, BodyError> {
    let mut body = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let Some(line_end) = pending.windows(2).position(|window| window == b"\r\n") else {
            if pending.len() > MAX_HEAD_BYTES {
                return Err(BodyError::Failed(
                    "the server's answer has a malformed chunk".to_owned(),
                ));
            }
            let read = stream.read(&mut chunk).await?;
            if read == 0 {
                return Err(BodyError::Failed(CLOSED_MID_ANSWER.to_owned()));
            }
            pending.extend_from_slice(&chunk[..read]);
            continue;
        };
        let line = String::from_utf8_lossy(&pending[..line_end]).to_string();
        let size = usize::from_str_radix(line.split(';').next().unwrap_or_default().trim(), 16)
            .map_err(|_| {
                BodyError::Failed("the server's answer has a malformed chunk".to_owned())
            })?;
        if size > limit.saturating_sub(body.len()) {
            return Err(BodyError::TooLarge);
        }
        while pending.len() < line_end + 2 + size + 2 {
            let read = stream.read(&mut chunk).await?;
            if read == 0 {
                return Err(BodyError::Failed(CLOSED_MID_ANSWER.to_owned()));
            }
            pending.extend_from_slice(&chunk[..read]);
        }
        if size == 0 {
            return Ok(body);
        }
        body.extend_from_slice(&pending[line_end + 2..line_end + 2 + size]);
        pending.drain(..line_end + 2 + size + 2);
    }
}

/// The body the gzipped `packed` holds, unpacked no further than `limit`.
fn unpack(packed: &[u8], limit: usize) -> Result<Vec<u8>, BodyError> {
    let mut body = Vec::new();
    if packed.is_empty() {
        return Ok(body);
    }
    flate2::read::MultiGzDecoder::new(packed)
        .take(u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1))
        .read_to_end(&mut body)
        .map_err(|error| {
            BodyError::Failed(format!("the server's answer does not unpack: {error}"))
        })?;
    match body.len() > limit {
        true => Err(BodyError::TooLarge),
        false => Ok(body),
    }
}

/// The longest refusal read to describe a failed request.
const REFUSAL_BYTES: usize = 16 * 1024;

/// Sends one `method` request to `url` with `headers` and `body`, on a connection of its own,
/// and answers the body of a 2xx answer, refusing one longer than `limit`. `Host`,
/// `Content-Length`, `Connection`, `Transfer-Encoding` and `Accept-Encoding` are the request's own
/// and are dropped from `headers`: it asks for gzip, unless for a `Range`, and unpacks the body,
/// whose length `limit` then is, as a browser does. The connection is one `dial` makes, if given.
pub async fn request(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: &[u8],
    limit: usize,
    dial: Option<&Dial>,
) -> Result<Vec<u8>, Error> {
    let (status, _, answer) = send(method, url, headers, body, limit, REFUSAL_BYTES, dial).await?;
    if (200..300).contains(&status) {
        return answer;
    }
    // A refusal too long or too broken to read is still a refusal, with nothing said why.
    let message = answer
        .map(|answer| String::from_utf8_lossy(&answer).trim().to_owned())
        .unwrap_or_default();
    Err(Error::from_status(status, message))
}

/// Sends one `method` request as `request` does and answers its status, headers and body,
/// whatever the status, refusing a body longer than `limit`, over a connection `dial` makes if
/// given. The headers are as the server sent them, `Content-Encoding` and the packed body's
/// `Content-Length` too, as in a browser.
pub async fn exchange(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: &[u8],
    limit: usize,
    dial: Option<&Dial>,
) -> Result<(u16, Vec<(String, String)>, Vec<u8>), Error> {
    let (status, headers, answer) = send(method, url, headers, body, limit, limit, dial).await?;
    Ok((status, headers, answer?))
}

type Answered = (u16, Vec<(String, String)>, Result<Vec<u8>, Error>);

/// Sends one `method` request and answers its status and headers, and its body read up to
/// `limit` for a 2xx answer and `refusal_limit` for any other, or why it was not read.
async fn send(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: &[u8],
    limit: usize,
    refusal_limit: usize,
    dial: Option<&Dial>,
) -> Result<Answered, Error> {
    let target = Target::parse(url).map_err(Error::Invalid)?;
    let mut head = format!(
        "{method} {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n",
        target.path,
        target.host_header()
    );
    if method != "GET" || !body.is_empty() {
        head.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    for (name, value) in headers {
        if [
            "host",
            "content-length",
            "connection",
            "transfer-encoding",
            "accept-encoding",
        ]
        .iter()
        .any(|own| name.eq_ignore_ascii_case(own))
        {
            continue;
        }
        let token = !name.is_empty()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte));
        if !token
            || value
                .bytes()
                .any(|byte| byte == b'\r' || byte == b'\n' || byte == 0)
        {
            return Err(Error::Invalid(format!("the header {name:?} is not valid")));
        }
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    let ranged = (headers.iter()).any(|(name, _)| name.eq_ignore_ascii_case("range"));
    head.push_str(match ranged {
        true => "Accept-Encoding: identity\r\n\r\n",
        false => "Accept-Encoding: gzip\r\n\r\n",
    });
    let moved = Moved::new();
    let exchange = async {
        let mut stream: Box<dyn Io> = Box::new(Moving {
            inner: target.open(dial).await?,
            moved: moved.clone(),
        });
        stream
            .write_all(head.as_bytes())
            .await
            .map_err(|error| error.to_string())?;
        stream
            .write_all(body)
            .await
            .map_err(|error| error.to_string())?;
        stream.flush().await.map_err(|error| error.to_string())?;
        let head = read_head(&mut stream)
            .await
            .unwrap_or_else(|Stale| Err("the server closed the connection".to_owned()))?;
        let limit = match (200..300).contains(&head.status) {
            true => limit,
            false => refusal_limit,
        };
        let packed = head.header("content-encoding").is_some_and(|encoding| {
            ["gzip", "x-gzip"]
                .iter()
                .any(|gzip| encoding.eq_ignore_ascii_case(gzip))
        });
        // What does not pack is sent longer: up to 9 bits a byte, in deflate's own code.
        let sent_limit = match packed {
            true => limit.saturating_add(limit / 8 + 1024),
            false => limit,
        };
        // These end with their headers, whatever length those give.
        let bodiless = method == "HEAD" || matches!(head.status, 204 | 304);
        let framing = match bodiless {
            true => Framing::Length(0),
            false => head.framing,
        };
        let read = read_body(&mut stream, framing, head.rest, sent_limit).await;
        let answer = match read.and_then(|body| match packed {
            true => unpack(&body, limit),
            false => Ok(body),
        }) {
            Ok(body) => Ok(body),
            Err(BodyError::TooLarge) => Err(Error::TooLarge { limit }),
            Err(BodyError::Failed(error)) => Err(Error::Failed(error)),
        };
        Ok(Ok((head.status, head.headers, answer)))
    };
    while_moving(exchange, &moved)
        .await
        .unwrap_or_else(|error| Err(Error::Failed(error)))
}

#[cfg(test)]
mod tests;
