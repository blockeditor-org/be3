use std::{
    net::SocketAddr,
    sync::{Arc, Mutex, PoisonError},
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{
        TcpListener, TcpSocket, TcpStream,
        tcp::{OwnedReadHalf, OwnedWriteHalf},
    },
    sync::watch,
};

pub struct Relay {
    address: SocketAddr,
    state: Arc<State>,
    runtime: Option<tokio::runtime::Runtime>,
}

struct State {
    upstream: SocketAddr,
    offline: Mutex<bool>,
    links: Mutex<Vec<Link>>,
    holding: Mutex<bool>,
    stalling: Mutex<bool>,
    jamming: Mutex<bool>,
    heard: watch::Sender<u64>,
    /// The bytes from the server held back while answers are held (`hold_answers`).
    held: watch::Sender<u64>,
    counters: Mutex<Vec<Counter>>,
    /// Which requests end the connection they come on (`refuse`).
    refusing: Mutex<Option<Refused>>,
    losing: Mutex<Option<Refused>>,
    holding_at: Mutex<Option<Refused>>,
    letting_past: Mutex<Option<Refused>>,
    /// Which requests the relay answers itself, and with what (`answer`).
    answering: Mutex<Option<(Refused, Vec<u8>)>>,
    /// How long each read from the server waits before it goes on to the client
    /// (`delay_answers`).
    answer_delay: Mutex<std::time::Duration>,
    rewriting: Arc<Mutex<Option<Rewrite>>>,
}

/// The bytes to find in what the server answers, and what goes to the client in their place
/// (`Relay::serve_as_newer`, `Relay::serve_as_another_build`).
type Rewrite = (Vec<u8>, Vec<u8>);

/// The requests a test's network refuses or holds back, by method and encoded arguments
/// (`Relay::refuse`, `Relay::hold_requests_at`).
pub type Refused = std::sync::Arc<dyn Fn(be_wasm_ops::MethodId, &[u8]) -> bool + Send + Sync>;

/// What a counter counts: the calls whose method and encoded arguments it matches.
type Counter = (
    Box<dyn Fn(be_wasm_ops::MethodId, &[u8]) -> bool + Send>,
    watch::Sender<u64>,
);

#[derive(Clone)]
struct Link {
    stalled: watch::Sender<bool>,
    jammed: watch::Sender<bool>,
    cut: watch::Sender<bool>,
    /// Requests (to the server) and answers (to the client) held back, delivered in order once
    /// let go (`hold_requests`, `hold_answers`).
    holding_requests: watch::Sender<bool>,
    holding_answers: watch::Sender<bool>,
    /// The relay's count of the bytes held back from the server (`State::held`).
    held: watch::Sender<u64>,
    answer_delay: std::time::Duration,
    rewriting: Arc<Mutex<Option<Rewrite>>>,
    /// The relay's own answers on their way to the client.
    answers: Arc<Mutex<Vec<u8>>>,
    answered: Arc<tokio::sync::Notify>,
}

impl Link {
    fn take_answers(&self) -> Vec<u8> {
        std::mem::take(&mut *self.answers.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Relay {
    pub fn start(upstream: SocketAddr) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("fault-relay")
            .enable_io()
            .enable_time()
            .build()
            .expect("the relay's runtime starts");
        let listener = {
            let _entered = runtime.enter();
            let socket = TcpSocket::new_v4().expect("the relay opens a socket");
            socket
                .set_recv_buffer_size(RECEIVE_BUFFER)
                .expect("the relay sizes what it buffers");
            socket
                .bind("127.0.0.1:0".parse().expect("a local address parses"))
                .expect("the relay binds");
            socket.listen(64).expect("the relay listens")
        };
        let address = listener.local_addr().expect("the relay has an address");
        let state = Arc::new(State {
            upstream,
            offline: Mutex::new(false),
            links: Mutex::new(Vec::new()),
            holding: Mutex::new(false),
            stalling: Mutex::new(false),
            jamming: Mutex::new(false),
            heard: watch::Sender::new(0),
            held: watch::Sender::new(0),
            counters: Mutex::new(Vec::new()),
            refusing: Mutex::new(None),
            losing: Mutex::new(None),
            holding_at: Mutex::new(None),
            letting_past: Mutex::new(None),
            answering: Mutex::new(None),
            answer_delay: Mutex::new(std::time::Duration::ZERO),
            rewriting: Arc::default(),
        });
        runtime.spawn(accept(listener, Arc::clone(&state)));
        Self {
            address,
            state,
            runtime: Some(runtime),
        }
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn url(&self) -> String {
        format!("ws://{}", self.address)
    }

    pub fn stall(&self) {
        for link in self.state.links() {
            link.stalled.send_replace(true);
        }
    }

    pub fn stall_at_next_request(&self) {
        *self
            .state
            .stalling
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = true;
    }

    /// Holds back, as `hold_requests` does, the first request a client sends that `asked`
    /// matches, with all its connection sends after it, until `hold_requests(false)`.
    pub fn hold_requests_at(&self, asked: Refused) {
        *self
            .state
            .holding_at
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(asked);
    }

    /// While requests are held back, lets go past those `ahead` matches, as a server long at work
    /// answers some ahead of the rest.
    pub fn let_past(&self, ahead: Refused) {
        *self
            .state
            .letting_past
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(ahead);
    }

    pub fn jam_at_next_request(&self) {
        *self
            .state
            .jamming
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = true;
    }

    /// Holds back what the connections open now send the server, unlike `stall`, which drops it:
    /// delivered in order once let go, even when its client went away meanwhile.
    pub fn hold_requests(&self, holding: bool) {
        for link in self.state.links() {
            link.holding_requests.send_replace(holding);
        }
    }

    /// Holds back what the server answers on the connections open now: a request the server
    /// has answered reaches the client only once let go.
    pub fn hold_answers(&self, holding: bool) {
        for link in self.state.links() {
            link.holding_answers.send_replace(holding);
        }
    }

    /// Delays what the server answers on each connection opened from now on by `by`, as a
    /// distant or busy server would: each read from the server goes on `by` after it came, in
    /// order, so a burst arrives together, late. A flake that needs a slow server shows under
    /// `stress --latency` (projects/be3/guides/testing_a_gui.md), not only on a loaded build server.
    pub fn delay_answers(&self, by: std::time::Duration) {
        *self
            .state
            .answer_delay
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = by;
    }

    pub fn cut(&self) {
        for link in self.state.links() {
            link.cut.send_replace(true);
        }
    }

    pub fn hold_new(&self, holding: bool) {
        *self
            .state
            .holding
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = holding;
    }

    /// Takes the server away, as a network that went down: cuts every connection and closes
    /// each new one as soon as it is accepted, so a client learns at once that it cannot
    /// connect, until `offline(false)`.
    pub fn offline(&self, offline: bool) {
        *self
            .state
            .offline
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = offline;
        if offline {
            self.cut();
        }
    }

    /// The bytes the relay has read from its clients, on their way to the server: not what the
    /// server answers (`held`).
    pub fn heard(&self) -> u64 {
        *self.state.heard.borrow()
    }

    pub async fn heard_beyond(&self, bytes: u64) {
        let mut heard = self.state.heard.subscribe();
        let _ = heard.wait_for(|heard| *heard > bytes).await;
    }

    /// The bytes from the server held back so far while answers are held (`hold_answers`):
    /// what the server has answered and the client has not been given.
    pub fn held(&self) -> u64 {
        *self.state.held.borrow()
    }

    /// Waits until more than `bytes` from the server are held back: an answer the server sent
    /// since `held` was read waits at the relay.
    pub async fn held_beyond(&self, bytes: u64) {
        let mut held = self.state.held.subscribe();
        let _ = held.wait_for(|held| *held > bytes).await;
    }

    /// Has the server's answers hold, in the place of `record`, one of a kind this build does not
    /// know, as a newer build's access log would. It is found only within one read, with nothing
    /// else on its way. `None` gives clients what the server answers again.
    pub fn serve_as_newer(&self, record: Option<&be_block_keys::Record>) {
        let rewrite = record.map(|record| {
            let known = be_wasm_schema::encode(record).expect("a record always encodes");
            let mut newer = known.clone();
            // Past the key and length of the record: the key of its variant, whose id is then
            // past the ones `Record` has. As long as it was, so frames keep their lengths.
            newer[2] |= 0xf0;
            assert!(
                be_wasm_schema::decode::<be_block_keys::Record>(&newer)
                    .is_err_and(|error| error.is_newer())
            );
            (known[2..].to_vec(), newer[2..].to_vec())
        });
        self.rewrite(rewrite);
    }

    /// Has the server greet as another build than `build`, which it is.
    pub fn serve_as_another_build(&self, build: &str) {
        // As long as it was, so frames keep their lengths.
        self.rewrite(Some((build.into(), vec![b'x'; build.len()])));
    }

    fn rewrite(&self, rewrite: Option<Rewrite>) {
        *self
            .state
            .rewriting
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = rewrite;
    }

    /// Loses each request a client sends from now on that `lost` matches, so the server never answers
    /// it, while all else goes through. `None` loses nothing again.
    pub fn lose(&self, lost: Option<Refused>) {
        *self
            .state
            .losing
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = lost;
    }

    /// Ends each connection on which a client sends a request `refused` matches, before it
    /// reaches the server, as a network that drops it: the client's call fails as its
    /// connection goes. `None` refuses nothing again.
    pub fn refuse(&self, refused: Option<Refused>) {
        *self
            .state
            .refusing
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = refused;
    }

    /// Answers each request a client sends that `asked` matches with `answer`, encoded as the
    /// server encodes its own, before the server does: the client hears what the server says after
    /// that no more. `None` answers nothing again.
    pub fn answer(&self, answering: Option<(Refused, Vec<u8>)>) {
        *self
            .state
            .answering
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = answering;
    }

    pub fn count(
        &self,
        counted: impl Fn(be_wasm_ops::MethodId, &[u8]) -> bool + Send + 'static,
    ) -> watch::Receiver<u64> {
        let (sender, receiver) = watch::channel(0);
        self.state
            .counters
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((Box::new(counted), sender));
        receiver
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.cut();
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

impl State {
    fn links(&self) -> Vec<Link> {
        let mut links = self.links.lock().unwrap_or_else(PoisonError::into_inner);
        links.retain(|link| !*link.cut.borrow());
        links.clone()
    }
}

async fn accept(listener: TcpListener, state: Arc<State>) {
    while let Ok((client, _)) = listener.accept().await {
        let holding = *state.holding.lock().unwrap_or_else(PoisonError::into_inner);
        let link = Link {
            stalled: watch::Sender::new(holding),
            jammed: watch::Sender::new(false),
            cut: watch::Sender::new(false),
            holding_requests: watch::Sender::new(false),
            holding_answers: watch::Sender::new(false),
            held: state.held.clone(),
            answer_delay: *state
                .answer_delay
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
            rewriting: Arc::clone(&state.rewriting),
            answers: Arc::default(),
            answered: Arc::default(),
        };
        {
            // Checked under the links' lock, which `offline` takes to cut them after setting
            // the flag: a connection is either refused here or listed in time to be cut.
            let mut links = state.links.lock().unwrap_or_else(PoisonError::into_inner);
            if *state.offline.lock().unwrap_or_else(PoisonError::into_inner) {
                drop(client);
                continue;
            }
            links.push(link.clone());
        }
        tokio::spawn(carry(client, link, Arc::clone(&state), holding));
    }
}

async fn carry(client: TcpStream, link: Link, state: Arc<State>, holding: bool) {
    let mut cut = link.cut.subscribe();
    let (mut from_client, mut to_client) = client.into_split();
    let server = if holding {
        None
    } else {
        TcpStream::connect(state.upstream).await.ok()
    };
    let carried = async {
        let Some(server) = server else {
            pump(&mut from_client, None, &link, Some(&state)).await;
            return;
        };
        let (mut from_server, mut to_server) = server.into_split();
        let mut up = std::pin::pin!(pump(
            &mut from_client,
            Some(&mut to_server),
            &link,
            Some(&state)
        ));
        let down = std::pin::pin!(pump(&mut from_server, Some(&mut to_client), &link, None));
        tokio::select! {
            () = &mut up => {}
            () = down => {
                // What is held for the server still goes once let go.
                if *link.stalled.borrow() || *link.holding_requests.borrow() {
                    up.await;
                }
            }
        }
    };
    tokio::select! {
        () = carried => {}
        _ = cut.wait_for(|cut| *cut) => {}
    }
    link.cut.send_replace(true);
}

async fn pump(
    from: &mut OwnedReadHalf,
    mut to: Option<&mut OwnedWriteHalf>,
    link: &Link,
    heard: Option<&State>,
) {
    let mut buffer = vec![0u8; 64 * 1024];
    let mut frames = Requests::default();
    // How much went on of the client's message not read whole yet: what is lost is whole, so while
    // anything is (`Relay::lose`), a message goes on once it is.
    let mut begun = 0;
    let holding = match heard {
        Some(_) => &link.holding_requests,
        None => &link.holding_answers,
    };
    let mut let_go = holding.subscribe();
    let mut held: Vec<u8> = Vec::new();
    // Answers on their way, each due its delay after it was read (`delay_answers`): a burst
    // arrives together, late, rather than one delay after another. While answers are delayed,
    // every write goes through here, so what was held never overtakes them.
    let delay = match heard {
        Some(_) => std::time::Duration::ZERO,
        None => link.answer_delay,
    };
    let mut delayed: Delayed = std::collections::VecDeque::new();
    loop {
        if *link.jammed.borrow() {
            std::future::pending::<()>().await;
        }
        let due = delayed.front().map(|(due, _)| *due);
        let woke = tokio::select! {
            read = from.read(&mut buffer) => Woke::Read(read),
            let_go = let_go.wait_for(|holding| !*holding), if !held.is_empty() => {
                drop(let_go);
                Woke::LetGo
            }
            () = link.answered.notified(), if heard.is_none() && frames.whole() => {
                Woke::Answered
            }
            () = tokio::time::sleep_until(due.unwrap_or_else(tokio::time::Instant::now)),
                if due.is_some() => Woke::Due,
        };
        let read = match woke {
            Woke::Read(read) => Some(read),
            Woke::LetGo => None,
            Woke::Answered => {
                if !send(&mut to, &mut delayed, delay, link.take_answers()).await {
                    return;
                }
                continue;
            }
            Woke::Due => {
                if let Some((_, bytes)) = delayed.pop_front()
                    && let Some(to) = &mut to
                    && to.write_all(&bytes).await.is_err()
                {
                    return;
                }
                continue;
            }
        };
        let Some(read) = read else {
            // Let go: what was held goes now, in order.
            if !send(&mut to, &mut delayed, delay, std::mem::take(&mut held)).await {
                return;
            }
            continue;
        };
        let read = match read {
            Ok(0) | Err(_) => {
                // Requests held when the client went away were sent before it did: they reach
                // the server once let go, as bytes already on their way would.
                if heard.is_some() && !held.is_empty() {
                    let _ = let_go.wait_for(|holding| !*holding).await;
                    if let Some(to) = &mut to {
                        let _ = to.write_all(&held).await;
                    }
                    return;
                }
                for (due, bytes) in delayed {
                    tokio::time::sleep_until(due).await;
                    if let Some(to) = &mut to
                        && to.write_all(&bytes).await.is_err()
                    {
                        return;
                    }
                }
                return;
            }
            Ok(read) => read,
        };
        let mut going = Vec::new();
        let mut ahead = false;
        if let Some(state) = heard {
            if std::mem::take(
                &mut *state
                    .stalling
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner),
            ) {
                for link in state.links() {
                    link.stalled.send_replace(true);
                }
            }
            if std::mem::take(&mut *state.jamming.lock().unwrap_or_else(PoisonError::into_inner)) {
                for link in state.links() {
                    link.jammed.send_replace(true);
                }
            }
            state.heard.send_modify(|heard| *heard += read as u64);
            let losing = state
                .losing
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            let mut starts = Vec::new();
            for (bytes, start) in frames.passed(&buffer[..read]) {
                let sent = std::mem::take(&mut begun);
                let lost = (losing.as_ref().zip(start.as_ref()))
                    .is_some_and(|(lost, (_, method, args))| sent == 0 && lost(*method, args));
                if !lost {
                    going.extend_from_slice(&bytes[sent..]);
                }
                starts.extend(start);
            }
            if losing.is_none() {
                going.extend_from_slice(&frames.unread[begun..]);
                begun = frames.unread.len();
            }
            if let Some((asked, answer)) = &*state
                .answering
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
            {
                let mut answers = link.answers.lock().unwrap_or_else(PoisonError::into_inner);
                for (op, ..) in starts
                    .iter()
                    .filter(|(_, method, args)| asked(*method, args))
                {
                    answers.extend(completed(*op, answer));
                }
                if !answers.is_empty() {
                    link.answered.notify_one();
                }
            }
            let messages: Vec<_> = (starts.into_iter())
                .map(|(_, method, args)| (method, args))
                .collect();
            // The one request read, if `of` matches it.
            let alone = |of: &Mutex<Option<Refused>>| {
                let of = of.lock().unwrap_or_else(PoisonError::into_inner);
                match (&*of, &messages[..]) {
                    (Some(of), [(method, args)]) => of(*method, args),
                    _ => false,
                }
            };
            ahead = alone(&state.letting_past);
            let refused = state
                .refusing
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            if let Some(refused) = refused
                && messages.iter().any(|(method, args)| refused(*method, args))
            {
                link.cut.send_replace(true);
                return;
            }
            {
                let mut holding_at = state
                    .holding_at
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                if holding_at
                    .as_ref()
                    .is_some_and(|asked| messages.iter().any(|(method, args)| asked(*method, args)))
                {
                    *holding_at = None;
                    link.holding_requests.send_replace(true);
                }
            }
            if !messages.is_empty() {
                let counters = state
                    .counters
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                for (counted, count) in counters.iter() {
                    let matched = messages
                        .iter()
                        .filter(|(method, args)| counted(*method, args))
                        .count();
                    if matched > 0 {
                        count.send_modify(|count| *count += matched as u64);
                    }
                }
            }
        }
        if heard.is_none() {
            // What the server answers the same requests may be read before this wakes for them.
            if frames.whole() && !send(&mut to, &mut delayed, delay, link.take_answers()).await {
                return;
            }
            frames.starts(&buffer[..read]);
        }
        if heard.is_none()
            && let Some((from, to)) = &*link
                .rewriting
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
        {
            let answered = &mut buffer[..read];
            while let Some(at) = answered
                .windows(from.len())
                .position(|answer| answer == from)
            {
                answered[at..at + to.len()].copy_from_slice(to);
            }
        }
        if heard.is_none() {
            going.extend_from_slice(&buffer[..read]);
        }
        if *link.stalled.borrow() || going.is_empty() {
            continue;
        }
        if *holding.borrow() && ahead {
            if !send(&mut to, &mut delayed, delay, going).await {
                return;
            }
            continue;
        }
        if *holding.borrow() {
            held.extend_from_slice(&going);
            if heard.is_none() {
                link.held.send_modify(|held| *held += read as u64);
            }
            continue;
        }
        if !held.is_empty() && !send(&mut to, &mut delayed, delay, std::mem::take(&mut held)).await
        {
            return;
        }
        if !send(&mut to, &mut delayed, delay, going).await {
            return;
        }
    }
}

/// Writes held or delayed bytes go out through, each with when it is due.
type Delayed = std::collections::VecDeque<(tokio::time::Instant, Vec<u8>)>;

/// Writes `bytes` now, or with a `delay` queues them `delay` from now and never before what is
/// queued already, so they keep their order. Answers whether the connection is still there.
async fn send(
    to: &mut Option<&mut OwnedWriteHalf>,
    delayed: &mut Delayed,
    delay: std::time::Duration,
    bytes: Vec<u8>,
) -> bool {
    if delay.is_zero() {
        return match to {
            Some(to) => to.write_all(&bytes).await.is_ok(),
            None => true,
        };
    }
    let mut due = tokio::time::Instant::now() + delay;
    if let Some((last, _)) = delayed.back() {
        due = due.max(*last);
    }
    delayed.push_back((due, bytes));
    true
}

/// What a pump woke for.
enum Woke {
    Read(std::io::Result<usize>),
    /// What was held back is let go.
    LetGo,
    /// The relay answered requests itself.
    Answered,
    /// The first delayed answer is due.
    Due,
}

const RECEIVE_BUFFER: u32 = 64 * 1024;

/// The requests a client sends over a connection to be-server, read from its bytes as they come:
/// past the WebSocket upgrade, each call a frame starts.
#[derive(Default)]
pub struct Requests {
    upgraded: bool,
    unread: Vec<u8>,
}

impl Requests {
    /// The calls `bytes` complete.
    pub fn starts(&mut self, bytes: &[u8]) -> Vec<Start> {
        let passed = self.passed(bytes).into_iter();
        passed.filter_map(|(_, start)| start).collect()
    }

    /// The messages `bytes` complete, each whole with the call it starts, if it does.
    fn passed(&mut self, bytes: &[u8]) -> Vec<(Vec<u8>, Option<Start>)> {
        self.unread.extend_from_slice(bytes);
        let mut messages = Vec::new();
        if !self.upgraded {
            let Some(end) = self
                .unread
                .windows(4)
                .position(|window| window == b"\r\n\r\n")
            else {
                return messages;
            };
            messages.push((self.unread.drain(..end + 4).collect(), None));
            self.upgraded = true;
        }
        while let Some((payload, length)) = frame(&self.unread) {
            let start = match be_wasm_ops::FrameHead::split(&payload) {
                Ok((be_wasm_ops::FrameHead::Start { op, method, .. }, args)) => {
                    Some((op, method, args.to_vec()))
                }
                _ => None,
            };
            messages.push((self.unread.drain(..length).collect(), start));
        }
        messages
    }

    /// Whether what was read so far ends with a whole message, so another may follow it.
    pub fn whole(&self) -> bool {
        self.unread.is_empty()
    }
}

/// A call a client starts: what its answer names it by, its method and encoded arguments.
pub type Start = (be_wasm_ops::OpId, be_wasm_ops::MethodId, Vec<u8>);

/// The WebSocket message a server ends the call `op` with, answering `answer`.
pub fn completed(op: be_wasm_ops::OpId, answer: &[u8]) -> Vec<u8> {
    let head = be_wasm_ops::FrameHead::Complete { op, error: None };
    let payload = head.frame(&be_wasm_ops::Carried::encoded(answer.to_vec()));
    let length = u16::try_from(payload.len()).expect("the relay's own answers are short");
    let [high, low] = length.to_be_bytes();
    let head = match length {
        ..126 => vec![0x82, low],
        _ => vec![0x82, 126, high, low],
    };
    [head, payload].concat()
}

fn frame(bytes: &[u8]) -> Option<(Vec<u8>, usize)> {
    let [first, second, ..] = *bytes else {
        return None;
    };
    let (length, mut at) = match second & 0x7f {
        126 => (
            u64::from(u16::from_be_bytes(bytes.get(2..4)?.try_into().ok()?)),
            4,
        ),
        127 => (u64::from_be_bytes(bytes.get(2..10)?.try_into().ok()?), 10),
        length => (u64::from(length), 2),
    };
    let mask: [u8; 4] = if second & 0x80 == 0 {
        [0; 4]
    } else {
        at += 4;
        bytes.get(at - 4..at)?.try_into().ok()?
    };
    let end = at.checked_add(usize::try_from(length).ok()?)?;
    let payload = bytes.get(at..end)?;
    let binary = first & 0x0f == 2;
    let payload = if binary {
        payload
            .iter()
            .enumerate()
            .map(|(index, byte)| byte ^ mask[index % 4])
            .collect()
    } else {
        Vec::new()
    };
    Some((payload, end))
}
