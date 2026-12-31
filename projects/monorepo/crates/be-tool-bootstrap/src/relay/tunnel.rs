//! The tunnel: one byte stream between the relay and the build server carried by two long HTTP/1.1 requests, so that
//! HTTP/2 can run inside it and multiplex every call on it. A Claude Code cloud session's HTTPS proxy speaks only
//! HTTP/1.1, handles about 240 requests a second however many connections carry them, and adds about 80 ms to each
//! request on its way up; a cache-warm ./scripts/verify makes about 24,000 calls, so each call as its own request
//! spent about 100 s in that limit. Through the tunnel the proxy sees one long POST carrying everything the relay
//! sends and one long GET carrying everything the server sends, and it passes both along as they come.
//!
//! The client side is `TunnelConn`, a byte stream an HTTP/2 client runs over. Its bytes go up a chunked POST to
//! /__be3-tunnel/stream, which says the stream offset it starts at; the server writes what it has not written yet and
//! skips the rest. The server's bytes come down a GET to /__be3-tunnel/down, which streams from the offset the client
//! asks for. Each ends after `up_life` or `down_life` to stay clear of the proxy's five-minute cut, and when one ends
//! or breaks the client starts another from where the server, or it, got to. While anything is unconfirmed the client
//! asks /__be3-tunnel/status about once a second how far the server got, saying how much it has received, so each
//! side can forget what the other has.
//!
//! The server side is re-storage's `tunnel` (projects/monorepo/crates/be-tool-re-storage/src/tunnel.rs), behind Caddy, which checks the
//! token, and joins each session to one TCP connection to re-storage's cleartext HTTP/2 port.

use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use bytes::{Buf as _, Bytes, BytesMut};
use http::{Method, Request, StatusCode};
use http_body::Frame;
use http_body_util::BodyExt as _;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::Notify;
use tokio::time::Instant;

use super::Authorization;
use super::body::{MessageReader, RelayBody, read_body};
use super::log;
use super::upstream::{ANSWER_WITHIN, Outer};

pub const TUNNEL_PATH: &str = "/__be3-tunnel";

/// The most the relay has written and the server has not confirmed before a write waits, and the most the client
/// holds unread before it stops reading what feeds it.
const UP_BUFFER: usize = 64 << 20;
const DOWN_BUFFER: usize = 64 << 20;
/// A quarter of what the server's end holds for a relay.
const CONFIRM_EVERY: u64 = 8 << 20;
/// Requests that fail in a row before the tunnel gives up.
const ATTEMPTS: u32 = 8;
/// How long one short request is made again: a way that answers nothing is given up, with why, rather than waited on.
const ASK_FOR: Duration = Duration::from_secs(60);
/// The most one write into a POST, or one read of a GET, carries.
const CHUNK: usize = 256 << 10;

/// How long the client streams one POST before ending it, under the proxy's five-minute cut, and how often it asks
/// how far the server got while anything is unconfirmed.
#[derive(Clone, Copy)]
pub struct Times {
    pub up_life: Duration,
    pub status_every: Duration,
}

impl Default for Times {
    fn default() -> Self {
        Self {
            up_life: Duration::from_secs(240),
            status_every: Duration::from_secs(1),
        }
    }
}

#[derive(Default)]
struct State {
    /// Written and not confirmed by the server, from stream offset `up_base`.
    up: BytesMut,
    up_base: u64,
    /// The offset the POST streaming now got to.
    sent: u64,
    /// Received and not yet read.
    down: BytesMut,
    /// Bytes received in all.
    received: u64,
    /// Received as of the last status the server was given.
    confirmed: u64,
    /// Why the tunnel ended.
    error: Option<String>,
    read_waker: Option<Waker>,
    write_waker: Option<Waker>,
    stats: Stats,
}

/// What a tunnel did since it last said, for re-relay's log.
#[derive(Default)]
struct Stats {
    posts: u32,
    gets: u32,
    statuses: u32,
    sent: u64,
}

struct Shared {
    outer: Arc<Outer>,
    session: String,
    authorization: Arc<Authorization>,
    times: Times,
    state: Mutex<State>,
    changed: Notify,
}

/// The client end of a tunnel, a byte stream. Dropping it ends the tunnel.
pub struct TunnelConn {
    shared: Arc<Shared>,
}

/// Opens a tunnel to the tunnel-server on `outer`'s server.
pub async fn dial(
    outer: Arc<Outer>,
    authorization: Arc<Authorization>,
    times: Times,
) -> Result<TunnelConn, String> {
    let mut id = [0u8; 16];
    getrandom::fill(&mut id).map_err(|error| error.to_string())?;
    let shared = Arc::new(Shared {
        outer,
        session: id.iter().map(|byte| format!("{byte:02x}")).collect(),
        authorization,
        times,
        state: Mutex::new(State::default()),
        changed: Notify::new(),
    });
    if let Err(failure) = shared.ask(Method::POST, "open", 0).await {
        // The server may have opened it, and its answer been lost.
        if !failure.permanent {
            shared.close();
        }
        return Err(format!("opening the tunnel: {}", failure.message));
    }
    // Each waits on the server, which a cut may leave silent for good: the tunnel's end ends their requests, and with
    // them gives up their connections, which only so many may be open of.
    let up = Arc::clone(&shared);
    tokio::spawn(async move {
        tokio::select! {
            () = up.ended() => {}
            () = up.upload() => {}
        }
    });
    let down = Arc::clone(&shared);
    tokio::spawn(async move {
        tokio::select! {
            () = down.ended() => {}
            () = down.receive() => {}
        }
    });
    tokio::spawn(Arc::clone(&shared).confirm());
    tokio::spawn(Arc::clone(&shared).report());
    Ok(TunnelConn { shared })
}

/// Why a request to the tunnel-server failed, and whether making it again could help.
struct Failure {
    message: String,
    permanent: bool,
}

impl Failure {
    fn again(message: String) -> Self {
        Self {
            message,
            permanent: false,
        }
    }
}

impl Shared {
    /// Wakes everything waiting on the state.
    fn wake(&self, state: &mut State) {
        if let Some(waker) = state.read_waker.take() {
            waker.wake();
        }
        if let Some(waker) = state.write_waker.take() {
            waker.wake();
        }
        self.changed.notify_waiters();
    }

    fn failed(&self) -> bool {
        self.state.lock().unwrap().error.is_some()
    }

    fn fail(&self, error: String) {
        let mut state = self.state.lock().unwrap();
        if state.error.is_none() {
            state.error = Some(error);
        }
        self.wake(&mut state);
    }

    async fn ended(&self) {
        self.wait(None, |_| false).await;
    }

    /// Waits until `ready` says the state is ready, or the tunnel ended, or `deadline` passes: false unless ready.
    async fn wait(
        &self,
        deadline: Option<Instant>,
        mut ready: impl FnMut(&mut State) -> bool,
    ) -> bool {
        loop {
            let notified = self.changed.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            {
                let mut state = self.state.lock().unwrap();
                if state.error.is_some() {
                    return false;
                }
                if ready(&mut state) {
                    return true;
                }
            }
            match deadline {
                Some(deadline) => {
                    tokio::select! {
                        () = notified => {}
                        () = tokio::time::sleep_until(deadline) => return false,
                    }
                }
                None => notified.await,
            }
        }
    }

    fn request(
        &self,
        method: Method,
        what: &str,
        offset: u64,
        body: RelayBody,
    ) -> Result<Request<RelayBody>, String> {
        let received = self.state.lock().unwrap().received;
        let url = self.outer.url(&format!(
            "{TUNNEL_PATH}/{what}?s={}&off={offset}&ack={received}",
            self.session
        ));
        let mut request = Request::builder()
            .method(method)
            .uri(url)
            .header(http::header::CONTENT_TYPE, "application/octet-stream");
        if let Some(authorization) = self.authorization.get() {
            request = request.header(http::header::AUTHORIZATION, authorization);
        }
        request.body(body).map_err(|error| error.to_string())
    }

    /// One short request, made again until it is answered, for at most `ATTEMPTS` or about `ASK_FOR`: its answer.
    async fn ask(&self, method: Method, what: &str, offset: u64) -> Result<Bytes, Failure> {
        let mut last = String::new();
        let start = Instant::now();
        for attempt in 1..=ATTEMPTS {
            if start.elapsed() > ASK_FOR {
                break;
            }
            let request = self
                .request(method.clone(), what, offset, RelayBody::empty())
                .map_err(Failure::again)?;
            let answered = async {
                let response = self.outer.request(request).await.map_err(Failure::again)?;
                if response.status() != StatusCode::OK {
                    return Err(status_failure(response).await);
                }
                match response.into_body().collect().await {
                    Ok(body) => Ok(body.to_bytes()),
                    Err(error) => Err(Failure::again(error.to_string())),
                }
            };
            match tokio::time::timeout(ANSWER_WITHIN, answered).await {
                Ok(Ok(body)) => return Ok(body),
                Ok(Err(failure)) if failure.permanent => return Err(failure),
                Ok(Err(failure)) => last = failure.message,
                Err(_) => last = "the tunnel took too long to answer".to_owned(),
            }
            back_off(attempt).await;
        }
        Err(Failure::again(last))
    }

    /// Asks how far the server got, telling it how much has been received, and forgets what it confirms.
    async fn status(&self) -> Result<(), String> {
        let received = {
            let mut state = self.state.lock().unwrap();
            state.stats.statuses += 1;
            state.received
        };
        let answer = self.ask(Method::GET, "status", 0).await;
        let answer = answer.map_err(|failure| failure.message)?;
        let text = String::from_utf8_lossy(&answer);
        let next: u64 = text
            .trim()
            .parse()
            .map_err(|_| format!("the tunnel's status was {text:?}"))?;
        let mut state = self.state.lock().unwrap();
        if next > state.up_base && next <= state.up_base + state.up.len() as u64 {
            let confirmed = (next - state.up_base) as usize;
            state.up.advance(confirmed);
            state.up_base = next;
            self.wake(&mut state);
        }
        state.confirmed = state.confirmed.max(received);
        Ok(())
    }

    /// Asks how far the server got every `status_every` while anything sent or received is unconfirmed, and once
    /// `CONFIRM_EVERY` has been received: the server holds only so much until it is told.
    async fn confirm(self: Arc<Self>) {
        let mut ticks = tokio::time::interval(self.times.status_every);
        loop {
            tokio::select! {
                _ = ticks.tick() => {}
                _ = self.wait(None, |state| state.received - state.confirmed >= CONFIRM_EVERY) => {}
            }
            let unconfirmed = {
                let state = self.state.lock().unwrap();
                if state.error.is_some() {
                    return;
                }
                state.sent > state.up_base || state.received > state.confirmed
            };
            if unconfirmed && let Err(error) = self.status().await {
                self.fail(format!("asking the tunnel how far it got: {error}"));
                return;
            }
        }
    }

    /// Writes what the tunnel did to re-relay's log every 30 s that it did anything.
    async fn report(self: Arc<Self>) {
        let mut ticks = tokio::time::interval(Duration::from_secs(30));
        ticks.tick().await;
        loop {
            ticks.tick().await;
            let (stats, received) = {
                let mut state = self.state.lock().unwrap();
                if state.error.is_some() {
                    return;
                }
                (std::mem::take(&mut state.stats), state.received)
            };
            if stats.sent == 0 && stats.posts == 0 && stats.gets == 0 {
                continue;
            }
            log(&format!(
                "tunnel {}: {} bytes sent, {received} received in all; {} POSTs, {} GETs and {} status checks started",
                &self.session[..8],
                stats.sent,
                stats.posts,
                stats.gets,
                stats.statuses
            ));
        }
    }

    /// Streams what is written up one POST after another, each starting where the server got to.
    async fn upload(&self) {
        let mut failures = 0;
        let mut first = true;
        while !self.failed() {
            if !first && let Err(error) = self.status().await {
                self.fail(format!("asking the tunnel how far it got: {error}"));
                return;
            }
            first = false;
            let offset = {
                let mut state = self.state.lock().unwrap();
                state.sent = state.up_base;
                state.stats.posts += 1;
                state.sent
            };
            let (sender, body) = RelayBody::channel(1);
            let request = match self.request(Method::POST, "stream", offset, body) {
                Ok(request) => request,
                Err(error) => {
                    self.fail(error);
                    return;
                }
            };
            let mut answered = Box::pin(async {
                let response = self.outer.request(request).await.map_err(Failure::again)?;
                if response.status() != StatusCode::OK {
                    return Err(status_failure(response).await);
                }
                let _ = response.into_body().collect().await;
                Ok(())
            });
            let early = self.pump(sender, &mut answered).await;
            let result = match early {
                Some(result) => result,
                None => answered.await,
            };
            // A POST ends only when this side ends it: an answer is the end of one that went well.
            match result {
                Err(failure) if failure.permanent => {
                    self.fail(format!("streaming to the tunnel: {}", failure.message));
                    return;
                }
                Err(failure) => {
                    if self.failed() {
                        return;
                    }
                    failures += 1;
                    if failures >= ATTEMPTS {
                        self.fail(format!("streaming to the tunnel: {}", failure.message));
                        return;
                    }
                    back_off(failures).await;
                }
                Ok(()) => failures = 0,
            }
        }
    }

    /// Writes what is written into one POST's body as it comes, until `up_life` has passed or the POST is over: the
    /// POST's end when it ended first.
    async fn pump(
        &self,
        sender: tokio::sync::mpsc::Sender<Frame<Bytes>>,
        answered: &mut (impl Future<Output = Result<(), Failure>> + Unpin),
    ) -> Option<Result<(), Failure>> {
        let deadline = Instant::now() + self.times.up_life;
        loop {
            let mut chunk = Vec::new();
            let waiting = self.wait(Some(deadline), |state| {
                let from = (state.sent - state.up_base) as usize;
                if from >= state.up.len() {
                    return false;
                }
                chunk = state.up[from..state.up.len().min(from + CHUNK)].to_vec();
                true
            });
            let ready = tokio::select! {
                ready = waiting => ready,
                result = &mut *answered => return Some(result),
            };
            if !ready {
                return None;
            }
            let length = chunk.len() as u64;
            tokio::select! {
                sent = sender.send(Frame::data(Bytes::from(chunk))) => if sent.is_err() { return None },
                result = &mut *answered => return Some(result),
            }
            let mut state = self.state.lock().unwrap();
            state.sent += length;
            state.stats.sent += length;
        }
    }

    /// Reads the server's stream, asking again from where it got to whenever a GET ends.
    async fn receive(&self) {
        let mut failures = 0;
        while !self.failed() {
            let offset = {
                let mut state = self.state.lock().unwrap();
                state.stats.gets += 1;
                state.received
            };
            let request = match self.request(Method::GET, "down", offset, RelayBody::empty()) {
                Ok(request) => request,
                Err(error) => {
                    self.fail(error);
                    return;
                }
            };
            let failure = match self.outer.request(request).await {
                Ok(response) if response.status() == StatusCode::OK => {
                    let mut body = response.into_body();
                    while let Some(Ok(frame)) = body.frame().await {
                        let Ok(data) = frame.into_data() else {
                            continue;
                        };
                        if data.is_empty() {
                            continue;
                        }
                        failures = 0;
                        if !self
                            .wait(None, |state| state.down.len() < DOWN_BUFFER)
                            .await
                        {
                            return;
                        }
                        let mut state = self.state.lock().unwrap();
                        state.down.extend_from_slice(&data);
                        state.received += data.len() as u64;
                        self.wake(&mut state);
                    }
                    continue;
                }
                Ok(response) => status_failure(response).await,
                Err(error) => Failure::again(error),
            };
            if failure.permanent {
                self.fail(failure.message);
                return;
            }
            failures += 1;
            if failures >= ATTEMPTS {
                self.fail(format!("receiving from the tunnel: {}", failure.message));
                return;
            }
            back_off(failures).await;
        }
    }
}

async fn status_failure(response: http::Response<hyper::body::Incoming>) -> Failure {
    let status = response.status();
    let page = MessageReader::new(read_body(response.into_body()))
        .page(512)
        .await;
    Failure {
        message: format!("the tunnel answered {status}: {page}"),
        permanent: matches!(
            status,
            StatusCode::GONE
                | StatusCode::NOT_FOUND
                | StatusCode::UNAUTHORIZED
                | StatusCode::FORBIDDEN
                | StatusCode::CONFLICT
                // It has as many sessions as it takes. Not a 503, which a proxy on the way answers too.
                | StatusCode::INSUFFICIENT_STORAGE
        ),
    }
}

async fn back_off(failures: u32) {
    tokio::time::sleep(Duration::from_millis(100 << failures.min(5))).await;
}

impl AsyncRead for TunnelConn {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let shared = &self.shared;
        let mut state = shared.state.lock().unwrap();
        if state.down.is_empty() {
            if let Some(error) = &state.error {
                return Poll::Ready(Err(io::Error::other(error.clone())));
            }
            state.read_waker = Some(context.waker().clone());
            return Poll::Pending;
        }
        let n = state.down.len().min(buffer.remaining());
        buffer.put_slice(&state.down[..n]);
        state.down.advance(n);
        shared.wake(&mut state);
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for TunnelConn {
    fn poll_write(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        let shared = &self.shared;
        let mut state = shared.state.lock().unwrap();
        if let Some(error) = &state.error {
            return Poll::Ready(Err(io::Error::other(error.clone())));
        }
        if state.up.len() >= UP_BUFFER {
            state.write_waker = Some(context.waker().clone());
            return Poll::Pending;
        }
        state.up.extend_from_slice(data);
        shared.wake(&mut state);
        Poll::Ready(Ok(data.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.shared.fail("the tunnel was closed".to_owned());
        Poll::Ready(Ok(()))
    }
}

impl Shared {
    /// Ends the tunnel if it has not ended, and tells the server so it can let go of its end at once.
    fn close(self: &Arc<Self>) {
        self.fail("the tunnel was closed".to_owned());
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            let shared = Arc::clone(self);
            runtime.spawn(async move {
                let closing = shared.ask(Method::POST, "close", 0);
                let _ = tokio::time::timeout(ANSWER_WITHIN, closing).await;
            });
        }
    }
}

impl Drop for TunnelConn {
    fn drop(&mut self) {
        self.shared.close();
    }
}
