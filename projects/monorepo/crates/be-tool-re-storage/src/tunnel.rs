//! `re-storage tunnel`: the server end of re-relay's tunnel (projects/monorepo/crates/be-tool-bootstrap/src/relay/tunnel.rs says
//! what it is for and how the client end works). Behind Caddy, which checks the token, it joins each session to one TCP
//! connection to re-storage's cleartext HTTP/2 port: what the client streams up a session's POSTs is written to that
//! connection, skipping what was written already, and what the connection says is kept until the client confirms it
//! and streamed down the session's GETs from the offset each asks for.

use std::collections::{HashMap, VecDeque};
use std::convert::Infallible;
use std::mem::take;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use bytes::Bytes;
use http::{HeaderValue, Method, Request, Response, StatusCode};
use http_body::{Body, Frame, SizeHint};
use http_body_util::BodyExt as _;
use hyper::body::Incoming;
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::{Notify, mpsc};

pub const TUNNEL_PATH: &str = "/__be3-tunnel";
/// The most the server keeps sent and unconfirmed before it stops reading what feeds it.
const DOWN_BUFFER: usize = 32 << 20;
const CHUNK: usize = 256 << 10;
/// Each relay holds one session, and each checkout behind a proxy runs a relay. With every one of them behind on reading
/// its `DOWN_BUFFER`, the service still fits the memory projects/monorepo/servers/build gives it.
const MOST_SESSIONS: usize = 80;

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

/// What the upstream sent and the client has not said it received, of the stream's bytes from `base` to `end`: each read
/// with its offset, so that what is received is freed at once.
#[derive(Default)]
struct Down {
    reads: VecDeque<(u64, Bytes)>,
    base: u64,
    end: u64,
}

impl Down {
    fn length(&self) -> usize {
        (self.end - self.base) as usize
    }

    fn push(&mut self, read: Bytes) {
        let at = self.end;
        self.end += read.len() as u64;
        self.reads.push_back((at, read));
    }

    /// Forgets the stream up to `received`: false when it holds none of that.
    fn forget(&mut self, received: u64) -> bool {
        if received <= self.base || received > self.end {
            return false;
        }
        self.base = received;
        while self
            .reads
            .front()
            .is_some_and(|(at, read)| at + read.len() as u64 <= received)
        {
            self.reads.pop_front();
        }
        true
    }

    /// Bytes from `position`, which is one it holds.
    fn from(&self, position: u64) -> Bytes {
        let after = self.reads.partition_point(|(at, _)| *at <= position);
        let (at, read) = &self.reads[after - 1];
        read.slice((position - at) as usize..)
    }
}

struct State {
    /// The offset the client's stream has been written up to.
    written: u64,
    down: Down,
    /// The session is over: the connection has nothing more to say, or nobody is to hear it.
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
    /// `None` once the session ended.
    writer: tokio::sync::Mutex<Option<OwnedWriteHalf>>,
    state: Mutex<State>,
    changed: Notify,
}

impl Session {
    fn new(connection: OwnedWriteHalf) -> Arc<Self> {
        Arc::new(Self {
            writer: tokio::sync::Mutex::new(Some(connection)),
            state: Mutex::new(State {
                written: 0,
                down: Down::default(),
                ended: false,
                gets: 0,
                seen: Instant::now(),
                streaming: false,
                sent: 0,
                most_queued: 0,
            }),
            changed: Notify::new(),
        })
    }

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

    /// Takes what the upstream sends into `down`, until the client is too far behind. Lets go of the upstream once it
    /// has nothing more to say, or the session is over.
    async fn read(self: Arc<Self>, mut connection: OwnedReadHalf) {
        let mut buffer = vec![0; CHUNK];
        loop {
            let n = tokio::select! {
                read = connection.read(&mut buffer) => read.unwrap_or(0),
                () = self.ended() => 0,
            };
            if n == 0 {
                break;
            }
            self.wait(None, None, |state| {
                state.down.length() < DOWN_BUFFER || state.ended
            })
            .await;
            let mut state = self.state.lock().unwrap();
            if state.ended {
                break;
            }
            state.down.push(Bytes::copy_from_slice(&buffer[..n]));
            self.changed.notify_waiters();
        }
        self.end();
        self.writer.lock().await.take();
    }

    async fn ended(&self) {
        while !self.wait(None, None, |state| state.ended).await {}
    }

    /// Forgets what the client says it has received.
    fn acknowledge(&self, state: &mut State, ack: u64) {
        if state.down.forget(ack) {
            self.changed.notify_waiters();
        }
        state.seen = Instant::now();
    }

    /// Ends the session, whatever its upstream is doing: `read` closes the connection.
    fn end(&self) {
        self.state.lock().unwrap().ended = true;
        self.changed.notify_waiters();
    }

    /// Writes what of `data`, which starts at stream offset `at`, has not been written yet.
    async fn write(&self, at: u64, data: &[u8]) -> Result<(), String> {
        let mut writer = self.writer.lock().await;
        let written = self.written();
        let Some(skip) = written.checked_sub(at) else {
            return Err(format!("the stream skipped from {written} to {at}"));
        };
        let mut rest = data.get(skip as usize..).unwrap_or_default();
        while !rest.is_empty() {
            let Some(connection) = writer.as_mut() else {
                return Err("the session ended".to_owned());
            };
            // The POST can break off here, and the client then sends again what is not counted, so what goes is counted
            // as it goes.
            let wrote = tokio::select! {
                wrote = connection.write(rest) => wrote,
                () = self.ended() => return Err("the session ended".to_owned()),
            };
            match wrote {
                Ok(n) => {
                    rest = &rest[n..];
                    self.state.lock().unwrap().written += n as u64;
                }
                Err(error) => {
                    self.end();
                    return Err(error.to_string());
                }
            }
        }
        self.state.lock().unwrap().seen = Instant::now();
        Ok(())
    }

    fn written(&self) -> u64 {
        self.state.lock().unwrap().written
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
            let stream = match listener.accept().await {
                Ok((stream, _)) => stream,
                Err(error) => {
                    // Out of open files, most likely, which passes.
                    tracing::warn!("accepting a connection: {error}");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    continue;
                }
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
                    session.end();
                }
                answer(StatusCode::OK, "")
            }
            _ => answer(StatusCode::NOT_FOUND, "no such request"),
        }
    }

    /// The answer to a request to open a session that is open already, or one too many.
    fn settled(&self, id: &str, sessions: &HashMap<String, Arc<Session>>) -> Option<Answer> {
        if sessions.contains_key(id) {
            return Some(answer(StatusCode::OK, ""));
        }
        // One that ended, and whose client has the last of it, holds nothing.
        let held = sessions.values().filter(|session| {
            let state = session.state.lock().unwrap();
            !state.ended || state.down.length() > 0
        });
        (held.count() >= MOST_SESSIONS).then(|| {
            answer(
                StatusCode::INSUFFICIENT_STORAGE,
                format!("{MOST_SESSIONS} tunnels are open, as many as it takes: try again later"),
            )
        })
    }

    async fn open(&self, query: &Query) -> Answer {
        if query.session.len() != 32 || !query.session.bytes().all(|b| b.is_ascii_hexdigit()) {
            return answer(StatusCode::BAD_REQUEST, "no session");
        }
        if let Some(answer) = self.settled(&query.session, &self.sessions.lock().unwrap()) {
            return answer;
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
        let session = Session::new(writing);
        {
            let mut sessions = self.sessions.lock().unwrap();
            if let Some(answer) = self.settled(&query.session, &sessions) {
                return answer;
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
        answer(StatusCode::OK, session.written().to_string())
    }

    /// How far the stream has been written, after forgetting what the client says it has received.
    async fn status(&self, query: &Query) -> Answer {
        let Some(session) = self.session(&query.session) else {
            return answer(StatusCode::GONE, "no such session");
        };
        session.acknowledge(&mut session.state.lock().unwrap(), query.ack);
        answer(StatusCode::OK, session.written().to_string())
    }

    fn down(&self, query: &Query) -> Answer {
        let Some(session) = self.session(&query.session) else {
            return answer(StatusCode::GONE, "no such session");
        };
        let offset = query.offset;
        let mine = {
            let mut state = session.state.lock().unwrap();
            session.acknowledge(&mut state, offset);
            if offset < state.down.base || offset > state.down.end {
                return answer(StatusCode::GONE, "that part of the stream is gone");
            }
            if state.ended && offset == state.down.end {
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
                let mut chunk = Bytes::new();
                let ready = session
                    .wait(Some(deadline), Some(&sender), |state| {
                        if state.gets != mine || position < state.down.base {
                            return true;
                        }
                        if position >= state.down.end {
                            return state.ended;
                        }
                        state.most_queued = state.most_queued.max(state.down.end - position);
                        chunk = state.down.from(position);
                        state.sent += chunk.len() as u64;
                        state.seen = Instant::now();
                        true
                    })
                    .await;
                if !ready || chunk.is_empty() {
                    break;
                }
                position += chunk.len() as u64;
                if sender.send(chunk).await.is_err() {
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
        let headers = response.headers_mut();
        headers.insert(
            http::header::CONTENT_TYPE,
            HeaderValue::from_static("text/event-stream"),
        );
        headers.insert(
            http::header::CACHE_CONTROL,
            HeaderValue::from_static("no-store, no-transform"),
        );
        headers.insert("x-accel-buffering", HeaderValue::from_static("no"));
        response
    }

    /// Ends sessions no client has asked anything of for ten minutes, and every 30 s logs what each busy one sent and
    /// the most that queued behind its GET: what an answer may wait behind on its way down.
    async fn reap(self: Arc<Self>) {
        let mut ticks = tokio::time::interval(Duration::from_secs(30));
        loop {
            ticks.tick().await;
            let mut busy = Vec::new();
            self.sessions.lock().unwrap().retain(|id, session| {
                let mut state = session.state.lock().unwrap();
                let (sent, queued) = (take(&mut state.sent), take(&mut state.most_queued));
                if sent > 0 {
                    busy.push((id[..8].to_owned(), sent, queued));
                }
                let keep = state.streaming || state.seen.elapsed() <= Duration::from_secs(600);
                drop(state);
                if !keep {
                    session.end();
                }
                keep
            });
            for (id, sent, queued) in busy {
                tracing::info!(
                    "tunnel {id}: sent {sent} bytes, at most {queued} queued behind the GET"
                );
            }
        }
    }
}

/// A request's `s` (the session), `off` (a stream offset) and `ack` (what the client has received).
struct Query {
    session: String,
    offset: u64,
    ack: u64,
}

impl Query {
    fn of(query: &str) -> Self {
        let mut parsed = Self {
            session: String::new(),
            offset: 0,
            ack: 0,
        };
        for pair in query.split('&') {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            match key {
                "s" => parsed.session = value.to_owned(),
                "off" => parsed.offset = value.parse().unwrap_or(0),
                "ack" => parsed.ack = value.parse().unwrap_or(0),
                _ => {}
            }
        }
        parsed
    }
}

#[cfg(test)]
mod tests;
