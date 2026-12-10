//! `re-storage tunnel`: the server end of re-relay's tunnel (crates/be-tool-bootstrap/src/relay/tunnel.rs says what it
//! is for and how the client end works). Behind Caddy, which checks the token, it joins each session to one TCP
//! connection to re-storage's cleartext HTTP/2 port: what the client streams up a session's POSTs is written to that
//! connection, skipping what was written already, and what the connection says is kept until the client confirms it
//! and streamed down the session's GETs from the offset each asks for.
//!
//! It also answers tunnel-probe's probes (`probe-down`, `probe-up`, `probe-stream`), which time the way through a
//! proxy each way.

use std::collections::{HashMap, VecDeque};
use std::convert::Infallible;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use http::{HeaderValue, Method, Request, Response, StatusCode};
use http_body::{Body, Frame, SizeHint};
use http_body_util::BodyExt as _;
use hyper::body::Incoming;
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio::net::tcp::OwnedWriteHalf;
use tokio::sync::{Notify, mpsc};

pub const TUNNEL_PATH: &str = "/__be3-tunnel";
/// The most the server keeps sent and unconfirmed before it stops reading what feeds it.
const DOWN_BUFFER: usize = 64 << 20;
const CHUNK: usize = 256 << 10;

/// A body sent whole, or streamed from a channel.
pub enum TunnelBody {
    Frames(VecDeque<Frame<Bytes>>),
    Channel(mpsc::Receiver<Bytes>),
}

impl TunnelBody {
    fn text(text: String) -> Self {
        Self::Frames(VecDeque::from([Frame::data(Bytes::from(text))]))
    }
}

impl Body for TunnelBody {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        match self.get_mut() {
            Self::Frames(frames) => Poll::Ready(frames.pop_front().map(Ok)),
            Self::Channel(receiver) => receiver
                .poll_recv(context)
                .map(|data| data.map(|data| Ok(Frame::data(data)))),
        }
    }

    fn is_end_stream(&self) -> bool {
        matches!(self, Self::Frames(frames) if frames.is_empty())
    }

    fn size_hint(&self) -> SizeHint {
        match self {
            Self::Frames(frames) => SizeHint::with_exact(
                frames
                    .iter()
                    .filter_map(Frame::data_ref)
                    .map(|data| data.len() as u64)
                    .sum(),
            ),
            Self::Channel(_) => SizeHint::default(),
        }
    }
}

type Answer = Response<TunnelBody>;

fn answer(status: StatusCode, text: impl Into<String>) -> Answer {
    let mut response = Response::new(TunnelBody::text(text.into()));
    *response.status_mut() = status;
    response
}

struct Writer {
    connection: Option<OwnedWriteHalf>,
    /// The stream offset written up to.
    next: u64,
}

struct State {
    /// Sent or to send, from offset `base`.
    down: Vec<u8>,
    base: u64,
    /// The connection has nothing more to say.
    ended: bool,
    /// The GET streaming now, by number.
    gets: u64,
    seen: Instant,
    streaming: bool,
    /// Since the last report: bytes sent down, and the most that waited behind the GET to be sent.
    sent: u64,
    most_queued: u64,
}

struct Session {
    writer: tokio::sync::Mutex<Writer>,
    state: Mutex<State>,
    changed: Notify,
}

impl Session {
    /// Waits until `ready` says the state is ready, or `deadline` passes or `stop` ends: false unless ready.
    async fn wait(
        &self,
        deadline: Option<tokio::time::Instant>,
        stop: Option<&mpsc::Sender<Bytes>>,
        mut ready: impl FnMut(&mut State) -> bool,
    ) -> bool {
        loop {
            let notified = self.changed.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if ready(&mut self.state.lock().unwrap()) {
                return true;
            }
            let deadline = deadline
                .unwrap_or_else(|| tokio::time::Instant::now() + Duration::from_secs(86_400));
            let closed = async {
                match stop {
                    Some(stop) => stop.closed().await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                () = notified => {}
                () = tokio::time::sleep_until(deadline) => return false,
                () = closed => return false,
            }
        }
    }

    /// Takes what the upstream sends into `down`, until the client is too far behind.
    async fn read(self: Arc<Self>, mut connection: tokio::net::tcp::OwnedReadHalf) {
        let mut buffer = vec![0; CHUNK];
        loop {
            let read = connection.read(&mut buffer).await;
            let n = *read.as_ref().unwrap_or(&0);
            if n > 0
                && !self
                    .wait(None, None, |state| {
                        state.down.len() < DOWN_BUFFER || state.ended
                    })
                    .await
            {
                return;
            }
            let mut state = self.state.lock().unwrap();
            state.down.extend_from_slice(&buffer[..n]);
            if n == 0 {
                state.ended = true;
            }
            self.changed.notify_waiters();
            if n == 0 {
                return;
            }
        }
    }

    /// Forgets what the client says it has received.
    fn acknowledge(&self, state: &mut State, ack: u64) {
        if ack > state.base && ack <= state.base + state.down.len() as u64 {
            state.down.drain(..(ack - state.base) as usize);
            state.base = ack;
            self.changed.notify_waiters();
        }
        state.seen = Instant::now();
    }

    async fn end(&self) {
        if let Some(mut connection) = self.writer.lock().await.connection.take() {
            let _ = connection.shutdown().await;
        }
        self.state.lock().unwrap().ended = true;
        self.changed.notify_waiters();
    }

    /// Writes what of `data`, which starts at stream offset `at`, has not been written yet.
    async fn write(&self, at: u64, data: &[u8]) -> Result<(), String> {
        let mut writer = self.writer.lock().await;
        if at > writer.next {
            return Err(format!("the stream skipped from {} to {at}", writer.next));
        }
        let skip = writer.next - at;
        if skip < data.len() as u64 {
            let Some(connection) = writer.connection.as_mut() else {
                return Err("the session ended".to_owned());
            };
            if let Err(error) = connection.write_all(&data[skip as usize..]).await {
                drop(writer);
                self.end().await;
                return Err(error.to_string());
            }
            writer.next = at + data.len() as u64;
        }
        self.state.lock().unwrap().seen = Instant::now();
        Ok(())
    }

    async fn written(&self) -> u64 {
        self.writer.lock().await.next
    }
}

/// The tunnel's server end, in front of `upstream`, re-storage's address.
pub struct Tunnel {
    upstream: String,
    /// How long one GET streams before it ends, under a proxy's five-minute cut.
    down_life: Duration,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
}

impl Tunnel {
    pub fn new(upstream: &str, down_life: Duration) -> Arc<Self> {
        Arc::new(Self {
            upstream: upstream.to_owned(),
            down_life,
            sessions: Mutex::new(HashMap::new()),
        })
    }

    /// Serves the tunnel's requests on `listener`, ending sessions nobody has asked anything of for ten minutes.
    pub async fn serve(self: Arc<Self>, listener: TcpListener) {
        tokio::spawn(Arc::clone(&self).reap());
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            let _ = stream.set_nodelay(true);
            let tunnel = Arc::clone(&self);
            tokio::spawn(async move {
                let service = hyper::service::service_fn(move |request| {
                    let tunnel = Arc::clone(&tunnel);
                    async move { Ok::<_, Infallible>(tunnel.handle(request).await) }
                });
                let _ = hyper::server::conn::http1::Builder::new()
                    .serve_connection(TokioIo::new(stream), service)
                    .await;
            });
        }
    }

    fn session(&self, id: &str) -> Option<Arc<Session>> {
        self.sessions.lock().unwrap().get(id).cloned()
    }

    pub async fn handle(self: &Arc<Self>, request: Request<Incoming>) -> Answer {
        let Some(what) = request
            .uri()
            .path()
            .strip_prefix(TUNNEL_PATH)
            .and_then(|rest| rest.strip_prefix('/'))
        else {
            return answer(StatusCode::NOT_FOUND, "not the tunnel");
        };
        let query = Query::of(request.uri().query().unwrap_or_default());
        match (request.method().clone(), what) {
            (Method::POST, "open") => self.open(&query).await,
            (Method::POST, "stream") => self.stream(&query, request.into_body()).await,
            (Method::GET, "status") => self.status(&query).await,
            (Method::GET, "down") => self.down(&query),
            (Method::POST, "close") => {
                let session = self.sessions.lock().unwrap().remove(&query.session);
                if let Some(session) = session {
                    session.end().await;
                }
                answer(StatusCode::OK, "")
            }
            (Method::GET, "probe-down") => probe_down(&query),
            (Method::POST, "probe-up") => {
                let arrived = unix_nanos();
                let _ = request.into_body().collect().await;
                answer(StatusCode::OK, arrived.to_string())
            }
            (Method::POST, "probe-stream") => probe_stream(request.into_body()).await,
            _ => answer(StatusCode::NOT_FOUND, "no such request"),
        }
    }

    async fn open(&self, query: &Query) -> Answer {
        if query.session.len() != 32 {
            return answer(StatusCode::BAD_REQUEST, "no session");
        }
        if self.session(&query.session).is_some() {
            return answer(StatusCode::OK, "");
        }
        let connected = tokio::time::timeout(
            Duration::from_secs(10),
            tokio::net::TcpStream::connect(&self.upstream),
        )
        .await;
        let connection = match connected {
            Ok(Ok(connection)) => connection,
            Ok(Err(error)) => return answer(StatusCode::BAD_GATEWAY, error.to_string()),
            Err(_) => return answer(StatusCode::BAD_GATEWAY, "connecting took too long"),
        };
        let _ = connection.set_nodelay(true);
        let (reading, writing) = connection.into_split();
        let session = Arc::new(Session {
            writer: tokio::sync::Mutex::new(Writer {
                connection: Some(writing),
                next: 0,
            }),
            state: Mutex::new(State {
                down: Vec::new(),
                base: 0,
                ended: false,
                gets: 0,
                seen: Instant::now(),
                streaming: false,
                sent: 0,
                most_queued: 0,
            }),
            changed: Notify::new(),
        });
        {
            let mut sessions = self.sessions.lock().unwrap();
            if sessions.contains_key(&query.session) {
                return answer(StatusCode::OK, "");
            }
            sessions.insert(query.session.clone(), Arc::clone(&session));
        }
        tokio::spawn(session.read(reading));
        answer(StatusCode::OK, "")
    }

    /// One POST's body, written to the upstream as it arrives; answers with how far the stream has been written.
    async fn stream(&self, query: &Query, mut body: Incoming) -> Answer {
        let Some(session) = self.session(&query.session) else {
            return answer(StatusCode::GONE, "no such session");
        };
        session.acknowledge(&mut session.state.lock().unwrap(), query.ack);
        let mut offset = query.offset;
        while let Some(Ok(frame)) = body.frame().await {
            let Ok(data) = frame.into_data() else {
                continue;
            };
            if let Err(error) = session.write(offset, &data).await {
                return answer(StatusCode::CONFLICT, error);
            }
            offset += data.len() as u64;
        }
        answer(StatusCode::OK, session.written().await.to_string())
    }

    /// How far the stream has been written, after forgetting what the client says it has received.
    async fn status(&self, query: &Query) -> Answer {
        let Some(session) = self.session(&query.session) else {
            return answer(StatusCode::GONE, "no such session");
        };
        session.acknowledge(&mut session.state.lock().unwrap(), query.ack);
        answer(StatusCode::OK, session.written().await.to_string())
    }

    fn down(&self, query: &Query) -> Answer {
        let Some(session) = self.session(&query.session) else {
            return answer(StatusCode::GONE, "no such session");
        };
        let offset = query.offset;
        let mine = {
            let mut state = session.state.lock().unwrap();
            session.acknowledge(&mut state, offset);
            let end = state.base + state.down.len() as u64;
            if offset < state.base || offset > end {
                return answer(StatusCode::GONE, "that part of the stream is gone");
            }
            if state.ended && offset == end {
                return answer(StatusCode::GONE, "the session ended");
            }
            state.gets += 1;
            state.streaming = true;
            // A GET that took over from the one before ends it.
            session.changed.notify_waiters();
            state.gets
        };
        let (sender, receiver) = mpsc::channel(4);
        let deadline = tokio::time::Instant::now() + self.down_life;
        tokio::spawn(async move {
            let mut position = offset;
            loop {
                let mut chunk = Vec::new();
                let ready = session
                    .wait(Some(deadline), Some(&sender), |state| {
                        let end = state.base + state.down.len() as u64;
                        if state.gets != mine || position < state.base {
                            return true;
                        }
                        if position >= end {
                            return state.ended;
                        }
                        let from = (position - state.base) as usize;
                        state.most_queued = state.most_queued.max((state.down.len() - from) as u64);
                        chunk = state.down[from..state.down.len().min(from + CHUNK)].to_vec();
                        state.sent += chunk.len() as u64;
                        state.seen = Instant::now();
                        true
                    })
                    .await;
                if !ready || chunk.is_empty() {
                    break;
                }
                position += chunk.len() as u64;
                if sender.send(Bytes::from(chunk)).await.is_err() {
                    break;
                }
            }
            let mut state = session.state.lock().unwrap();
            if state.gets == mine {
                state.streaming = false;
            }
            state.seen = Instant::now();
        });
        let mut response = Response::new(TunnelBody::Channel(receiver));
        // What proxies stream as it comes rather than collect first.
        streaming_headers(response.headers_mut());
        response
    }

    /// Ends sessions no client has asked anything of for ten minutes, and every 30 s logs what each busy one sent and
    /// the most that queued behind its GET: what an answer may wait behind on its way down.
    async fn reap(self: Arc<Self>) {
        let mut ticks = tokio::time::interval(Duration::from_secs(30));
        loop {
            ticks.tick().await;
            let mut idle = Vec::new();
            {
                let mut sessions = self.sessions.lock().unwrap();
                sessions.retain(|id, session| {
                    let mut state = session.state.lock().unwrap();
                    if state.sent > 0 {
                        tracing::info!(
                            "tunnel {}: sent {} bytes, at most {} queued behind the GET",
                            &id[..8],
                            state.sent,
                            state.most_queued
                        );
                    }
                    state.sent = 0;
                    state.most_queued = 0;
                    let keep = state.streaming || state.seen.elapsed() <= Duration::from_secs(600);
                    if !keep {
                        idle.push(Arc::clone(session));
                    }
                    keep
                });
            }
            for session in idle {
                session.end().await;
            }
        }
    }
}

fn streaming_headers(headers: &mut http::HeaderMap) {
    headers.insert(
        http::header::CONTENT_TYPE,
        HeaderValue::from_static("text/event-stream"),
    );
    headers.insert(
        http::header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, no-transform"),
    );
    headers.insert("x-accel-buffering", HeaderValue::from_static("no"));
}

/// A request's `s` (the session), `off` (a stream offset) and `ack` (what the client has received).
struct Query {
    session: String,
    offset: u64,
    ack: u64,
    size: usize,
}

impl Query {
    fn of(query: &str) -> Self {
        let mut parsed = Self {
            session: String::new(),
            offset: 0,
            ack: 0,
            size: 0,
        };
        for pair in query.split('&') {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            match key {
                "s" => parsed.session = value.to_owned(),
                "off" => parsed.offset = value.parse().unwrap_or(0),
                "ack" => parsed.ack = value.parse().unwrap_or(0),
                "size" => parsed.size = value.parse().unwrap_or(0),
                _ => {}
            }
        }
        parsed
    }
}

fn unix_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos())
}

/// Streams a line holding the server's clock, in Unix nanoseconds, every 100 ms for 10 s, padded to the size asked
/// for: what tunnel-probe times on its way down.
fn probe_down(query: &Query) -> Answer {
    let size = query.size;
    let (sender, receiver) = mpsc::channel(1);
    tokio::spawn(async move {
        for _ in 0..100 {
            let mut line = unix_nanos().to_string();
            line.push_str(&" ".repeat(size.saturating_sub(line.len() + 1)));
            line.push('\n');
            if sender.send(Bytes::from(line)).await.is_err() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    });
    let mut response = Response::new(TunnelBody::Channel(receiver));
    streaming_headers(response.headers_mut());
    response
}

/// Reads lines each holding the client's clock in Unix nanoseconds as they arrive, and answers with how long each
/// took to arrive by the server's clock: whether the way up passes a request's body along as it comes.
async fn probe_stream(mut body: Incoming) -> Answer {
    let mut pending = Vec::new();
    let mut arrivals = Vec::new();
    while let Some(Ok(frame)) = body.frame().await {
        let Ok(data) = frame.into_data() else {
            continue;
        };
        pending.extend_from_slice(&data);
        while let Some(end) = pending.iter().position(|&byte| byte == b'\n') {
            let line: Vec<u8> = pending.drain(..=end).collect();
            let sent: i128 = String::from_utf8_lossy(&line).trim().parse().unwrap_or(0);
            arrivals.push((unix_nanos() as i128 - sent).to_string());
        }
    }
    answer(StatusCode::OK, arrivals.join("\n"))
}
