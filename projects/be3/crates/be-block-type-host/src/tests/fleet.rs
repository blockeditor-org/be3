//! Devices of one account around one server, all in one runtime the test polls until nothing is
//! ready, over streams in memory: each device opens the same counter and does what the worker's
//! loop does around its replicas (its connection, its outbox), and the test says what each edits,
//! what its network carries and when, and when it stops. What the test asks fixes the order things
//! run in; ids, keys and commit times are drawn anew each time, so a run that turns on those
//! (which of two seals is the lesser, say) may end otherwise when run again.

use std::{
    pin::Pin,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use be_block_client::{Clock, Connection, Drained, Event, Saved, Write};
use be_block_commit::Unanswered;
use be_host_server::testing::{Options, Server, Transport};
use be_sdk_type_guest::editor::{EditorMirror, FromEditor};
use be_sdk_type_testing::tally::{Tally, TallyOp};
use be_sim::{Polled, Rounds, Run};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt, DuplexStream},
    sync::{mpsc, watch},
};

use super::*;

pub(super) mod attaching;

/// How much one direction of a device's network carries.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Carries {
    Everything,
    /// This many more writes, and then nothing: what comes after waits.
    Next(u64),
}

/// A device's network to the server.
pub(super) struct Wire {
    away: AtomicBool,
    cuts: watch::Sender<u64>,
    /// What it carries to the server, and from it.
    up: watch::Sender<Carries>,
    down: watch::Sender<Carries>,
    /// The file that `written` is told the length of, where a test asks.
    writes: std::sync::OnceLock<std::path::PathBuf>,
    /// How long that file was as the last message was carried to the server.
    written: std::sync::atomic::AtomicU64,
}

impl Wire {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            away: AtomicBool::new(false),
            cuts: watch::Sender::new(0),
            up: watch::Sender::new(Carries::Everything),
            down: watch::Sender::new(Carries::Everything),
            writes: std::sync::OnceLock::new(),
            written: std::sync::atomic::AtomicU64::new(0),
        })
    }

    fn connect(self: &Arc<Self>, server: &Server) -> Option<DuplexStream> {
        if self.away.load(Ordering::SeqCst) {
            return None;
        }
        let far = server.connect()?;
        let (device, near) = tokio::io::duplex(1 << 20);
        let mut cuts = self.cuts.subscribe();
        let wire = Arc::clone(self);
        tokio::spawn(async move {
            let (near_reads, near_writes) = tokio::io::split(near);
            let (far_reads, far_writes) = tokio::io::split(far);
            tokio::select! {
                biased;
                _ = cuts.changed() => {}
                () = carry(near_reads, far_writes, &wire.up, || wire.note_written()) => {}
                () = carry(far_reads, near_writes, &wire.down, || ()) => {}
            }
        });
        Some(device)
    }

    fn note_written(&self) {
        if let Some(file) = self.writes.get() {
            let length = std::fs::metadata(file).map_or(0, |file| file.len());
            self.written.store(length, Ordering::SeqCst);
        }
    }
}

/// Carries what `from` says to `to`, as `carries` allows, telling `carried` of each message.
async fn carry(
    mut from: impl tokio::io::AsyncRead + Unpin,
    mut to: impl tokio::io::AsyncWrite + Unpin,
    carries: &watch::Sender<Carries>,
    carried: impl Fn(),
) {
    let mut bytes = vec![0; 1 << 20];
    let mut allowed = carries.subscribe();
    loop {
        let read = match from.read(&mut bytes).await {
            Ok(0) | Err(_) => return,
            Ok(read) => read,
        };
        if allowed
            .wait_for(|carries| *carries != Carries::Next(0))
            .await
            .is_err()
        {
            return;
        }
        carries.send_modify(|carries| {
            if let Carries::Next(left) = carries {
                *left = left.saturating_sub(1);
            }
        });
        carried();
        if to.write_all(&bytes[..read]).await.is_err() {
            return;
        }
    }
}

/// What the test has a device do.
#[derive(Clone, Copy, Debug)]
pub(super) enum Told {
    /// Its editor adds this to the counter.
    Add(i64),
    /// Its editor grows the session state past what restarts the order at the next seal.
    Grow,
    /// Offline, a commit adding this is made on the head it holds, beside its replica, as a
    /// definition is, and waits in its outbox. Online its editor adds it.
    Keep(i64),
    /// Offline, it seals an edit adding this that the server never answered by itself, beside
    /// its replica, on the head it holds if any.
    KeepUnanswered(i64, Unanswered),
    /// Its block is replaced with what its editor shows and this, as a restore or Replace does.
    Replace(i64),
    /// It reads the commit it holds (`Shown::sealed`), as a version command does once it sealed.
    Read,
    /// A copy of the edit this names, adding this, reaches the server by its connection.
    SendLate(i64, Unanswered),
    Seal,
    Claim,
    /// It asks the server for the block's head, as news of the block has it do.
    Head,
    Connect,
    Drain,
    /// It writes what it keeps (`Peer::write_waiting`), as the worker does within a moment.
    Write,
    /// It loses the content of the commit it holds, which the server prunes as the next replaces
    /// it.
    Lose,
}

/// What a device shows the test.
#[derive(Default)]
pub(super) struct Shown {
    /// Its loop waits for something to do, having done all it was told.
    pub(super) idle: bool,
    pub(super) count: Option<i64>,
    /// What the commit it held counted as it was last read (`Told::Read`).
    sealed: Option<i64>,
    pub(super) clean: bool,
    /// Whether it is in the server's session.
    pub(super) joined: bool,
    pub(super) status: String,
    /// Whether it says that its edits cannot be combined (`Status::uncombined`).
    pub(super) uncombined: bool,
    /// How many commits of its wait in the outbox.
    pub(super) waiting: usize,
    /// The commits set aside among the unsent edits, as they could not be combined.
    pub(super) set_aside: usize,
    pub(super) journal: Option<be_block_protocol::Journal>,
    /// How many entries its journal holds that its base, a merge, was made without.
    pub(super) past_a_merge: usize,
    /// How many entries its journal numbers between a seal and the restart that names it.
    pub(super) before_a_restart: usize,
}

pub(super) struct Device {
    /// Its process: none while it is stopped.
    process: Option<(tokio::task::LocalSet, mpsc::UnboundedSender<Told>)>,
    pub(super) wire: Arc<Wire>,
    pub(super) shown: Arc<Mutex<Shown>>,
    pub(super) held: Arc<Mutex<Quiet>>,
    clock: Clock,
    /// The name of the formats its block type has as it starts: the type's own for none.
    pub(super) formats: Option<&'static str>,
    store: MemoryStore,
    refs: RefsDb,
    /// Where `refs` is written.
    file: std::path::PathBuf,
}

impl Drop for Device {
    fn drop(&mut self) {
        for end in ["", "-wal", "-shm"] {
            let mut file = self.file.clone().into_os_string();
            file.push(end);
            let _ = std::fs::remove_file(file);
        }
    }
}

pub(super) struct Fleet {
    pub(super) devices: Vec<Device>,
    block: Uuid,
    /// A device with no replicas, always connected, which writes the block's head as another
    /// app or an import does, and reads what the server holds.
    elsewhere: Arc<Peer<MemoryStore>>,
    account: Uuid,
    phrase: be_block_keys::RecoveryPhrase,
    token: String,
    server: Server,
    rounds: Rounds,
}

/// The session state past which a device alone in the session restarts the order
/// (`Replicas::restart_limits`), and what `Told::Grow` adds: enough with others in it too.
const RESTART_LIMIT: u64 = 256;
const GROWTH: usize = 2048;

/// The one editor of each device.
const EDITOR: EditorId = 7;

/// Far more polls than a fleet takes to come to rest.
const POLLS: usize = 5_000;

const STARTED: &str = "the fleet runs until nothing is ready";

/// A server reached over streams in memory, and what polls it.
fn served() -> (Server, Rounds) {
    be_lib_build_id::install("test");
    let rounds = Rounds::new(Run::OneAtATime);
    rounds.poll(Polled::new());
    let runtime = rounds.polled().handle().clone();
    let server = Server::with(Options {
        starts_at: Some(be_block_commit::now_milliseconds()),
        transport: Transport::Memory {
            runtime,
            polling: rounds.polling(),
            seed: 1,
            ticks: rounds.polled().ticks(),
        },
        ..Options::default()
    });
    (server, rounds)
}

impl Fleet {
    pub(super) fn new(devices: usize) -> Self {
        Self::of(devices, true)
    }

    /// Of a counter nobody wrote yet, unless it was `published`.
    pub(super) fn of(devices: usize, published: bool) -> Self {
        let (server, rounds) = served();
        let account = server.account("Owner").id;
        let token = server.token(account);
        let phrase = be_block_keys::RecoveryPhrase::generate();
        let config = PeerConfig::new(
            be_block_client::socket_url(&server.url()),
            phrase.secret(),
            Credentials::Token(token.clone()),
        )
        .dialing({
            let server = server.clone();
            Arc::new(move |_| server.connect())
        });
        let (elsewhere, block) = rounds
            .polled()
            .run(async {
                let peer = Peer::connect(config, MemoryStore::new())
                    .await
                    .expect("the peer signs in");
                let block = peer
                    .create::<Tally>(BlockParent::Root)
                    .await
                    .expect("the counter is made");
                if published {
                    peer.save(block, &Tally::default(), None)
                        .await
                        .expect("the counter publishes");
                }
                (Arc::new(peer), block)
            })
            .expect(STARTED);
        let mut fleet = Self {
            devices: Vec::new(),
            block,
            elsewhere,
            account,
            phrase,
            token,
            server,
            rounds,
        };
        for _ in 0..devices {
            let file = std::env::temp_dir().join(format!("be-fleet-{}.sqlite3", Uuid::new_v4()));
            fleet.devices.push(Device {
                process: None,
                wire: Wire::new(),
                shown: Arc::default(),
                held: Arc::default(),
                clock: Clock::manual(),
                formats: None,
                store: MemoryStore::new(),
                refs: RefsDb::open(&file).expect("the device's refs open"),
                file,
            });
            let device = fleet.devices.len() - 1;
            fleet.start(device, true);
            fleet.settle();
        }
        fleet
    }

    fn config(&self, device: usize) -> PeerConfig {
        let (wire, server) = (Arc::clone(&self.devices[device].wire), self.server.clone());
        PeerConfig::new(
            be_block_client::socket_url(&self.server.url()),
            self.phrase.secret(),
            Credentials::Token(self.token.clone()),
        )
        .organization(Some(self.elsewhere.organization()))
        .refs(self.devices[device].refs.clone())
        .dialing(Arc::new(move |_| wire.connect(&server)))
    }

    /// Starts `device`'s process: signed in for the first time, or from what it kept.
    pub(super) fn start(&mut self, device: usize, first: bool) {
        assert!(
            self.devices[device].process.is_none(),
            "one process at a time"
        );
        let (config, account, token, block) = (
            self.config(device),
            self.account,
            self.token.clone(),
            self.block,
        );
        let dialed = self.config(device).dial.expect("a dialed device");
        let url = config.url.clone();
        let held = &mut self.devices[device];
        held.shown = Arc::default();
        let formats = held.formats;
        let (shown, quiet, clock, store) = (
            Arc::clone(&held.shown),
            Arc::clone(&held.held),
            held.clock.clone(),
            held.store.clone(),
        );
        let (tell, told) = mpsc::unbounded_channel();
        let local = tokio::task::LocalSet::new();
        local.spawn_local(async move {
            let kept = store.clone();
            let peer = match first {
                true => Peer::connect(config, store)
                    .await
                    .expect("the device signs in"),
                false => Peer::cached(config, account, store).expect("it kept its session"),
            };
            Process {
                peer: Arc::new(peer),
                shared: quiet,
                replicas: Replicas::new(test_modules_of(clock, formats).await),
                block,
                store: kept,
                shown,
                dial: (url, dialed, token),
                line: None,
                told,
                news: mpsc::unbounded_channel(),
                draining: false,
                sent: crate::Sent::default(),
                rejoin: false,
                arrived: false,
                mirror: EditorMirror::default(),
                connecting: false,
                up: first,
                sealed: None,
            }
            .run()
            .await;
        });
        held.process = Some((local, tell));
    }

    /// Ends `device`'s process once it did what it was told and wrote what it kept.
    pub(super) fn stop(&mut self, device: usize) {
        self.tell(device, Told::Write);
        self.settle();
        self.crash(device);
    }

    /// Ends `device`'s process where it stands, as a crash does: what it wrote stays.
    pub(super) fn crash(&mut self, device: usize) {
        let held = &mut self.devices[device];
        // Its connection goes with it; what it had sent already still reaches the server.
        drop(held.process.take());
        held.wire.cuts.send_modify(|cuts| *cuts += 1);
        held.refs = RefsDb::open(&held.file).expect("the device's refs open again");
    }

    pub(super) fn runs(&self, device: usize) -> bool {
        self.devices[device].process.is_some()
    }

    /// Whether `device`'s editor is shown the counter, so takes edits.
    pub(super) fn shows(&self, device: usize) -> bool {
        self.runs(device) && self.devices[device].shown.lock().unwrap().count.is_some()
    }

    /// What `device`'s editor shows.
    fn shown(&self, device: usize) -> i64 {
        let shown = self.devices[device].shown.lock().unwrap();
        shown.count.unwrap_or_default()
    }

    pub(super) fn tell(&mut self, device: usize, told: Told) {
        if let Some((_, tell)) = &self.devices[device].process {
            let _ = tell.send(told);
        }
    }

    /// Takes the server away from `device`, or gives it back.
    pub(super) fn offline(&mut self, device: usize, offline: bool) {
        let wire = &self.devices[device].wire;
        wire.away.store(offline, Ordering::SeqCst);
        if offline {
            wire.cuts.send_modify(|cuts| *cuts += 1);
            wire.up.send_replace(Carries::Everything);
            wire.down.send_replace(Carries::Everything);
        }
    }

    pub(super) fn carries(&mut self, device: usize, up: Carries, down: Carries) {
        let wire = &self.devices[device].wire;
        wire.up.send_replace(up);
        wire.down.send_replace(down);
    }

    /// Moves every device's clock on, and runs what that makes due. The server's stays, as do
    /// the connections' (a connection's is the system's), which would ping without end.
    pub(super) fn advance(&mut self, by: Duration) {
        for device in &self.devices {
            device.clock.advance(by);
        }
        self.settle();
    }

    /// Runs everything until nothing is ready.
    pub(super) fn settle(&mut self) {
        let devices = &mut self.devices;
        let mut polls = 0;
        let _: Option<()> = self.rounds.polled().run(std::future::poll_fn(|context| {
            polls += 1;
            assert!(polls < POLLS, "the fleet never rests");
            for device in devices.iter_mut() {
                if let Some((local, _)) = &mut device.process {
                    let _ = Pin::new(local).poll(context);
                }
            }
            std::task::Poll::Pending
        }));
    }

    /// Adds `by` to the server's head from outside the block's session; false when the head
    /// moved first.
    pub(super) fn publish_elsewhere(&mut self, by: i64) -> bool {
        self.publish_unanswered(by, None)
    }

    /// `publish_elsewhere`, of an edit the server never answered, which the commit says.
    pub(super) fn publish_unanswered(
        &mut self,
        by: i64,
        unanswered: Option<be_block_commit::Unanswered>,
    ) -> bool {
        let (peer, block) = (Arc::clone(&self.elsewhere), self.block);
        self.rounds
            .polled()
            .run(async move {
                let head = peer.remote_head(block).await.expect("the head is read");
                let mut content = read(&peer, head.expect("the counter has a head")).await;
                be_block_content::LiveEdit::apply(&mut content, &TallyOp::Add(by));
                let write = Write::encoded(Tally::CONTENT_TYPE, content.parts(), head)
                    .unanswered(unanswered);
                match peer.write(block, write).await {
                    Ok(Saved::Published(_)) => true,
                    Ok(Saved::Rejected { .. }) => false,
                    saved => panic!("the head publishes or is refused: {saved:?}"),
                }
            })
            .expect("the server answers the device that is always connected")
    }

    pub(super) fn first_run(&self) -> be_block_commit::Run {
        self.elsewhere.first_run()
    }

    /// The server's order as `device` heard it.
    pub(super) fn journal(&self, device: usize) -> be_block_protocol::Journal {
        let shown = self.devices[device].shown.lock().unwrap();
        shown.journal.clone().expect("the device heard the order")
    }

    /// How often each edit counts on each device that shows the counter.
    pub(super) fn counts(&self, edits: u32) -> Vec<Option<Vec<i64>>> {
        self.devices
            .iter()
            .map(|device| {
                let shown = device.shown.lock().unwrap();
                shown.count.map(|count| times(count, edits))
            })
            .collect()
    }

    /// Where each device stands, for a failure to print.
    pub(super) fn statuses(&self) -> String {
        let lines: Vec<String> = self
            .devices
            .iter()
            .map(|device| {
                let shown = device.shown.lock().unwrap();
                let held = device.held.lock().unwrap();
                format!(
                    "idle {} joined {} clean {} {} locked {} errors {:?}",
                    shown.idle,
                    shown.joined,
                    shown.clean,
                    shown.status,
                    !held.locked.is_empty(),
                    held.errors
                )
            })
            .collect();
        lines.join("\n")
    }

    /// Whether `device` says that its edits cannot be combined (`Status::uncombined`).
    pub(super) fn uncombined(&self, device: usize) -> bool {
        self.devices[device].shown.lock().unwrap().uncombined
    }

    /// How many commits the devices keep set aside among the unsent edits, as they could not be
    /// combined with the server's.
    pub(super) fn set_aside(&self) -> usize {
        self.devices
            .iter()
            .map(|device| device.shown.lock().unwrap().set_aside)
            .sum()
    }

    /// What the server's head holds.
    pub(super) fn on_the_server(&mut self) -> i64 {
        let (peer, block) = (Arc::clone(&self.elsewhere), self.block);
        self.rounds
            .polled()
            .run(async move {
                let head = peer.remote_head(block).await.expect("the head is read");
                read(&peer, head.expect("the counter has a head"))
                    .await
                    .count
            })
            .expect("the server answers the device that is always connected")
    }
}

async fn read(peer: &Peer<MemoryStore>, head: CommitId) -> Tally {
    let manifest = peer
        .load_reached(head)
        .await
        .expect("the head is read")
        .manifest;
    let stored = peer
        .load_manifest(&manifest)
        .await
        .expect("the head's content is read");
    Tally::from_stored(&stored).expect("the counter decodes")
}

/// What a device's own tasks answer its loop.
enum News {
    Connected(Result<Arc<Connection>, ClientError>),
    Drained(Result<Vec<Drained>, ClientError>),
    Head(Option<CommitId>),
}

type Tasks = (mpsc::UnboundedSender<News>, mpsc::UnboundedReceiver<News>);

struct Process {
    peer: Arc<Peer<MemoryStore>>,
    shared: Arc<Mutex<Quiet>>,
    replicas: Replicas<Quiet>,
    block: Uuid,
    store: MemoryStore,
    shown: Arc<Mutex<Shown>>,
    dial: (String, be_lib_net::Dial, String),
    line: Option<(
        Arc<Connection>,
        tokio::sync::broadcast::Receiver<Event>,
        watch::Receiver<bool>,
    )>,
    told: mpsc::UnboundedReceiver<Told>,
    news: Tasks,
    draining: bool,
    /// What its replicas have yet to hear of the drains.
    sent: crate::Sent,
    rejoin: bool,
    arrived: bool,
    mirror: EditorMirror<Tally>,
    connecting: bool,
    up: bool,
    sealed: Option<i64>,
}

enum Woken {
    Told(Told),
    News(News),
    Event(Event),
    Gone,
    Module,
    Stopped,
}

impl Process {
    fn hold(&mut self, connection: Arc<Connection>) {
        let (events, closed) = (connection.subscribe(), connection.closed());
        self.line = Some((connection, events, closed));
    }

    async fn run(mut self) {
        self.replicas
            .restart_limits
            .lower(self.block, RESTART_LIMIT);
        if self.up {
            let connection = self.peer.connection();
            self.hold(connection);
        }
        self.open().await;
        loop {
            self.replicas.modules.tick_due();
            self.replicas.pump((&self.peer, &self.shared)).await;
            self.settle_outbox().await;
            if self.arrived && !self.rejoin {
                self.arrived = false;
                if !self.replicas.is_open(self.block) {
                    self.open().await;
                }
            }
            receive_frames(
                &self.shared,
                &mut self.replicas,
                self.block,
                EDITOR,
                &mut self.mirror,
            );
            self.show();
            let woken = self.woken().await;
            self.shown.lock().unwrap().idle = false;
            match woken {
                Woken::Told(told) => self.take(told).await,
                Woken::News(news) => self.hear(news).await,
                Woken::Event(event) => self.replicas.heard((&self.peer, &self.shared), &event),
                Woken::Gone => {
                    self.line = None;
                    self.rejoin = false;
                    self.replicas.disconnected();
                }
                Woken::Module => {}
                Woken::Stopped => return,
            }
        }
    }

    /// Opens the counter, its editor with it, as the worker does what is wanted open: as it
    /// starts, and as it connects again, for one it could not open until then.
    async fn open(&mut self) {
        self.replicas
            .open_beside(
                (&self.peer, &self.shared),
                self.block,
                Tally::CONTENT_TYPE,
                true,
            )
            .await
            .expect("the counter opens");
        self.replicas.attach(self.block, EDITOR, true);
        self.relay(&FromEditor::Resend);
    }

    fn relay(&mut self, message: &FromEditor) {
        let now = std::time::Instant::now();
        self.replicas
            .relay_from_editor(self.block, EDITOR, message.encode(), now);
    }

    async fn woken(&mut self) -> Woken {
        let wake_at = self.replicas.modules.wake_at();
        let clock = self.replicas.modules.clock().clone();
        let timer = async move {
            match wake_at {
                Some(at) => clock.sleep_until(at).await,
                None => std::future::pending().await,
            }
        };
        let line = async {
            match &mut self.line {
                Some((_, events, closed)) => tokio::select! {
                    biased;
                    event = events.recv() => event.map_or(Woken::Gone, Woken::Event),
                    _ = closed.changed() => Woken::Gone,
                },
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            biased;
            woken = line => woken,
            Some(news) = self.news.1.recv() => Woken::News(news),
            () = self.replicas.woken() => Woken::Module,
            () = timer => Woken::Module,
            told = self.told.recv() => told.map_or(Woken::Stopped, Woken::Told),
        }
    }

    fn add(&mut self, by: i64) {
        self.operate(TallyOp::Add(by));
    }

    fn operate(&mut self, operation: TallyOp) {
        let message = self
            .mirror
            .operate(None, operation)
            .expect("the editor was shown the counter");
        self.relay(&message);
    }

    async fn take(&mut self, told: Told) {
        match told {
            Told::Keep(by) if self.line.is_some() => self.add(by),
            Told::Add(by) => self.add(by),
            Told::Grow => self.operate(TallyOp::Grow(GROWTH)),
            Told::Replace(by) => {
                let content = self.mirror.content();
                let mut content = content.expect("the editor was shown the counter").clone();
                be_block_content::LiveEdit::apply(&mut content, &TallyOp::Add(by));
                let replaced = self.replicas.replace(self.block, content.encode(), true);
                let shared = Arc::clone(&self.shared);
                tokio::task::spawn_local(async move {
                    if replaced.await == be_sdk_type_api::Changed::Not {
                        shared.lock().unwrap().reported.push(not_replaced(by));
                    }
                });
            }
            Told::Read => {
                let head = self.peer.held_head(self.block);
                let head = head.expect("the device holds the counter it shows");
                self.sealed = Some(read(&self.peer, head).await.count);
            }
            Told::Keep(by) => {
                let head = self
                    .peer
                    .held_head(self.block)
                    .expect("the device holds the counter it shows");
                let mut content = read(&self.peer, head).await;
                be_block_content::LiveEdit::apply(&mut content, &TallyOp::Add(by));
                match self.peer.save(self.block, &content, Some(head)).await {
                    Ok(Saved::Kept(kept)) => {
                        self.replicas.moved_here(self.block, kept);
                    }
                    saved => panic!("the commit is kept: {saved:?}"),
                }
            }
            Told::KeepUnanswered(by, edit) => {
                let head = self.peer.held_head(self.block);
                let mut content = match head {
                    Some(head) => read(&self.peer, head).await,
                    None => Tally::default(),
                };
                be_block_content::LiveEdit::apply(&mut content, &TallyOp::Add(by));
                // An order of its own, as every device's offline one is.
                let run = be_block_commit::Run {
                    order: edit.origin ^ 1,
                    number: 0,
                };
                let sealed = be_block_commit::SealedThrough {
                    run,
                    sequence: edit.through,
                    offline: true,
                };
                let write = Write::encoded(Tally::CONTENT_TYPE, content.parts(), head)
                    .sealed_through(Some(sealed))
                    .unanswered(Some(edit));
                match self.peer.write(self.block, write).await {
                    Ok(Saved::Kept(kept)) => self.replicas.moved_here(self.block, kept),
                    saved => panic!("the commit is kept: {saved:?}"),
                }
            }
            Told::SendLate(by, edit) => {
                let tag = self.replicas.modules.tag(Tally::CONTENT_TYPE);
                let tag = be_lib_parts::Hash::from_bytes(tag.expect("the type has a module").0);
                let operation =
                    <Tally as be_block_content::LiveEdit>::encode_operation(&TallyOp::Add(by));
                let submission = be_block_session::Submission {
                    id: be_block_session::OpId {
                        origin: edit.origin,
                        counter: 1000 + edit.through,
                    },
                    base: self
                        .peer
                        .local_journal(self.block)
                        .ok()
                        .flatten()
                        .map_or(0, |journal| journal.base.sequence),
                    barrier: false,
                    payload: be_wasm_schema::encode(&be_sdk_type_guest::wire::Submitted {
                        first: edit.through,
                        through: edit.through,
                        unanswered: None,
                        entry: be_sdk_type_guest::wire::Entry::Operation(
                            be_block_session::Payload::Inline(operation),
                        ),
                    })
                    .expect("the edit encodes"),
                };
                let _ = self.peer.submit(self.block, tag, submission, true).await;
            }
            Told::Seal => self.replicas.seal_later(self.block, false),
            Told::Claim => self.replicas.claim(self.block),
            Told::Head if self.line.is_some() => {
                let (peer, block, news) = (Arc::clone(&self.peer), self.block, self.news.0.clone());
                tokio::task::spawn_local(async move {
                    let _ = news.send(News::Head(peer.remote_head(block).await.ok().flatten()));
                });
            }
            Told::Head => {}
            Told::Connect if self.line.is_none() && !self.connecting => {
                self.connecting = true;
                let ((url, dial, token), news) = (self.dial.clone(), self.news.0.clone());
                let peer = Arc::clone(&self.peer);
                // Beside the loop, as the host does: what is typed meanwhile is kept.
                tokio::task::spawn_local(async move {
                    let connected = async {
                        let (connection, _) = Connection::connect_dialed(
                            &url,
                            &Clock::real(),
                            &Credentials::Token(token.clone()),
                            &dial,
                        )
                        .await?;
                        peer.attach(Arc::clone(&connection), token).await?;
                        Ok(connection)
                    }
                    .await;
                    let _ = news.send(News::Connected(connected));
                });
            }
            Told::Connect => {}
            Told::Drain => self.drain(),
            Told::Write => self.peer.write_waiting().expect("the device writes"),
            Told::Lose => {
                let head = self.peer.held_head(self.block);
                let head = head.expect("the device holds the counter it shows");
                let commit = self.peer.load_reached(head).await.expect("it is held");
                let objects = self.peer.objects_of(&commit.manifest).await;
                for object in objects.expect("its objects are named") {
                    self.store.remove(object).expect("the store lets go of it");
                }
            }
        }
    }

    fn drain(&mut self) {
        if self.draining || self.line.is_none() {
            return;
        }
        self.draining = true;
        let (peer, news) = (Arc::clone(&self.peer), self.news.0.clone());
        tokio::task::spawn_local(async move {
            let _ = news.send(News::Drained(peer.drain(|_| false).await));
        });
    }

    async fn hear(&mut self, news: News) {
        match news {
            News::Connected(connected) => {
                self.connecting = false;
                let Ok(connection) = connected else {
                    return;
                };
                self.hold(connection);
                self.rejoin = true;
                self.arrived = true;
                self.drain();
            }
            News::Head(head) => {
                if let Some(head) = head
                    && !self.peer.superseded(self.block, head)
                {
                    self.replicas
                        .heard_head((&self.peer, &self.shared), self.block, head);
                }
            }
            News::Drained(drained) => {
                self.draining = false;
                self.sent.hear(&self.peer, &drained.unwrap_or_default());
            }
        }
    }

    /// What the worker does with its outbox on every pass.
    async fn settle_outbox(&mut self) {
        let sent = std::mem::take(&mut self.sent);
        self.replicas
            .settle_outbox((&self.peer, &self.shared), self.draining, sent)
            .await;
        if self.replicas.take_kept() {
            self.drain();
        }
        if self.rejoin && !self.draining {
            self.rejoin = false;
            self.replicas.reconnect((&self.peer, &self.shared));
        }
    }

    /// The entries its journal holds past a merge it starts from, and those between a seal and
    /// the restart that names it.
    fn unsealed(&self) -> (usize, usize) {
        let Ok(Some(journal)) = self.peer.local_journal(self.block) else {
            return (0, 0);
        };
        let merged = journal.base.commit.is_some_and(|base| {
            let base = self.peer.commits().get(base);
            base.is_ok_and(|base| base.kind == be_block_commit::CommitKind::Merge)
        });
        let carried = journal.entries.iter().filter_map(|entry| {
            let submitted = be_sdk_type_guest::wire::Submitted::decode(&entry.payload)?;
            let restart = matches!(
                submitted.entry,
                be_sdk_type_guest::wire::Entry::Reload { replaced: None, .. }
            );
            restart.then_some((entry.sequence - entry.base - 1) as usize)
        });
        let past = if merged { journal.entries.len() } else { 0 };
        (past, carried.sum())
    }

    /// Shows the test where it stands.
    fn show(&mut self) {
        let (past_a_merge, before_a_restart) = self.unsealed();
        let status = self.replicas.status(self.block);
        let mut shown = self.shown.lock().unwrap();
        *shown = Shown {
            idle: true,
            count: self.mirror.content().map(|content| content.count),
            sealed: self.sealed,
            clean: status.as_ref().is_some_and(|status| status.clean)
                && self.peer.pending_commits(self.block).is_empty()
                && self.replicas.settled(self.block),
            uncombined: status.as_ref().is_some_and(|status| status.uncombined),
            joined: self.line.is_some() && !self.replicas.joining() && !self.rejoin,
            status: format!(
                "{} head {:?} pending {:?}",
                status.map_or_else(
                    || "not open".to_owned(),
                    |status| format!(
                        "holder {} clean {} taken {} journaled {} sealed {} owes {} {:?} {:?}",
                        status.holder,
                        status.clean,
                        status.taken,
                        status.journaled_taken,
                        status.sealed_taken,
                        status.owes_seal,
                        status.unjournaled,
                        status.unreadable,
                    )
                ),
                self.peer.local_head(self.block),
                self.peer.pending_commits(self.block),
            ),
            waiting: self.peer.pending_commits(self.block).len(),
            journal: self.peer.local_journal(self.block).ok().flatten(),
            past_a_merge,
            before_a_restart,
            set_aside: self
                .peer
                .unsent()
                .iter()
                .filter(|unsent| {
                    unsent.refused
                        == Some(be_block_client::Unsendable::SetAside(
                            be_block_client::Aside::Uncombined,
                        ))
                })
                .map(|unsent| unsent.commits.len())
                .sum(),
        };
    }
}

/// What is reported where the replacement with what adds `by` did not apply.
fn not_replaced(by: i64) -> String {
    format!("nothing was replaced with what adds {by}")
}

/// A run's draws, from its seed (splitmix64).
pub(super) struct Draws(pub(super) u64);

impl Draws {
    pub(super) fn below(&mut self, limit: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut drawn = self.0;
        drawn = (drawn ^ (drawn >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        drawn = (drawn ^ (drawn >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (drawn ^ (drawn >> 31)) % limit
    }
}

/// How often each of a run's first `edits` edits counts in `count`: edit `n` adds 16 to the
/// `n`.
pub(super) fn times(count: i64, edits: u32) -> Vec<i64> {
    (0..edits).map(|edit| count >> (4 * edit) & 15).collect()
}

/// How many devices a run has.
pub(super) const DEVICES: usize = 3;
/// The most edits of a run: each adds 16 to the power of its number, so the counter says how
/// often each counts.
const EDITS: u32 = 15;

#[derive(Clone, Copy, Debug)]
pub(super) enum Step {
    /// The device's editor adds an edit, if it is shown the counter.
    Add(usize),
    /// As `Add`, but a commit beside its replica if it is offline (`Told::Keep`).
    Keep(usize),
    /// The device restores the content its editor shows with an edit more: nothing it shows is
    /// gone for that, and what it does not show may be.
    Replace(usize),
    /// The device seals, as a version command has it do: offline the commit holds all it shows,
    /// whether the server answered it or not.
    Finish(usize),
    PublishElsewhere,
    Tell(usize, Told),
    /// Its server goes, or is there again and it connects.
    Away(usize, bool),
    /// Its network carries this to the server, and from it.
    Carries(usize, Carries, Carries),
    /// Its process stops, having written what it kept, or starts again.
    Stop(usize),
    /// Its process ends having written nothing since it last did (`Told::Write`): an edit of
    /// its the server does not hold may be gone.
    Crash(usize),
    Start(usize),
    Wait(Duration),
    /// Everything runs until nothing is ready.
    Settle,
}

/// How many writes `device`'s network carries to the server, and from it, once `steps` were taken
/// and it connects again, until nothing is ready.
pub(super) fn writes(steps: &[Step], device: usize) -> [u64; 2] {
    let mut fleet = Fleet::new(DEVICES);
    let mut edits = Edits::default();
    edits.take(&mut fleet, steps);
    fleet.carries(device, Carries::Next(u64::MAX), Carries::Next(u64::MAX));
    edits.take(&mut fleet, &[Step::Away(device, false), Step::Settle]);
    let wire = &fleet.devices[device].wire;
    [&wire.up, &wire.down].map(|carries| match *carries.borrow() {
        Carries::Next(left) => u64::MAX - left,
        Carries::Everything => unreachable!("it stayed connected"),
    })
}

/// Takes `steps`, brings every device back, and answers how the edits count unless each does
/// once everywhere.
pub(super) fn run(steps: &[Step]) -> Result<(), String> {
    let mut fleet = Fleet::new(DEVICES);
    let mut edits = Edits::default();
    edits.take(&mut fleet, steps);
    edits.end(&mut fleet)
}

/// The edits a run made so far.
#[derive(Default)]
pub(super) struct Edits {
    pub(super) made: u32,
    /// Those the server is not known to hold, with the device that made each and has not written
    /// it for sure.
    waiting: Vec<(u32, usize)>,
    /// Those a crash may have taken, or a replacement made without them: each counts once
    /// everywhere, or nowhere.
    pub(super) may_be_gone: Vec<u32>,
    /// The replacements, each an edit too, with the device that made it.
    replaced: Vec<(u32, usize)>,
    /// What a sealed commit lacked (`Step::Finish`).
    lacked: Vec<String>,
}

impl Edits {
    /// Brings every device back, and answers how the edits count unless each does once everywhere.
    pub(super) fn end(&self, fleet: &mut Fleet) -> Result<(), String> {
        let edits = self.made;
        if let Some(lacked) = self.lacked.first() {
            return Err(lacked.clone());
        }
        let refused = |fleet: &Fleet, edit: u32| {
            self.replaced.iter().any(|(replaced, device)| {
                let held = fleet.devices[*device].held.lock().unwrap();
                *replaced == edit && held.reported.contains(&not_replaced(16_i64.pow(edit)))
            })
        };
        bring_back(fleet);
        let mut ended = String::new();
        for _ in 0..12 {
            round(fleet);
            let counts = fleet.counts(edits);
            let server = times(fleet.on_the_server(), edits);
            let once = (0..).zip(&server).all(|(edit, times)| match times {
                0 => self.may_be_gone.contains(&edit) || refused(fleet, edit),
                times => *times == 1,
            });
            if once && counts.iter().all(|count| count.as_ref() == Some(&server)) {
                return Ok(());
            }
            ended = format!(
                "devices {counts:?}\nserver {server:?}\nset aside {}\n{}",
                fleet.set_aside(),
                fleet.statuses()
            );
        }
        Err(ended)
    }

    /// Nothing is ready: the server holds what each device in its session made and shows, if its
    /// network carries everything. A replacement is shown once the order has it.
    fn held(&mut self, fleet: &Fleet) {
        self.waiting.retain(|(edit, device)| {
            let shows = fleet.shown(*device) >> (4 * edit) & 15 != 0;
            let device = &fleet.devices[*device];
            let wire = &device.wire;
            let carries = [&wire.up, &wire.down].map(|carries| *carries.borrow());
            let joined = device.shown.lock().unwrap().joined;
            !(joined && shows && carries == [Carries::Everything; 2])
        });
    }

    /// The commit `device` holds once it sealed what it showed, `shown`, holds all of it but what
    /// the server's head does, with the server away: that may be another's seal it has not fetched.
    /// In the server's session another device may be the one that seals.
    fn finished(&mut self, fleet: &mut Fleet, device: usize, shown: i64) {
        if !fleet.devices[device].wire.away.load(Ordering::SeqCst) {
            return;
        }
        let server = times(fleet.on_the_server(), self.made);
        let now = fleet.devices[device].shown.lock().unwrap();
        let sealed = now.sealed.unwrap_or_default();
        let (sealed, shown) = (times(sealed, self.made), times(shown, self.made));
        let held = sealed
            .iter()
            .zip(&server)
            .map(|(ours, theirs)| ours.max(theirs));
        if held.zip(&shown).any(|(held, shown)| held < shown) {
            self.lacked.push(format!(
                "device {device}, offline, showed {shown:?} and its commit holds {sealed:?}\n{}",
                now.status
            ));
        }
    }

    /// Counts an edit made where `shown` is, which may be gone if a replacement that is not in
    /// that lands after it.
    fn makes(&mut self, shown: i64) {
        let lands = |(replaced, _): &(u32, usize)| shown >> (4 * replaced) & 15 == 0;
        if self.replaced.iter().any(lands) {
            self.may_be_gone.push(self.made);
        }
        self.made += 1;
    }

    /// Takes `steps` in `fleet`.
    pub(super) fn take(&mut self, fleet: &mut Fleet, steps: &[Step]) {
        for step in steps {
            let next = 16_i64.pow(self.made);
            match *step {
                Step::Add(device) if self.made < EDITS && fleet.shows(device) => {
                    fleet.tell(device, Told::Add(next));
                    self.waiting.push((self.made, device));
                    self.makes(fleet.shown(device));
                }
                Step::Keep(device) if self.made < EDITS && fleet.shows(device) => {
                    fleet.tell(device, Told::Keep(next));
                    self.waiting.push((self.made, device));
                    self.makes(fleet.shown(device));
                }
                Step::Replace(device) if self.made < EDITS && fleet.shows(device) => {
                    fleet.settle();
                    self.held(fleet);
                    let shown = fleet.shown(device);
                    let unseen = (0..).zip(times(shown, self.made));
                    let unseen = unseen.filter(|(_, times)| *times == 0);
                    self.may_be_gone.extend(unseen.map(|(edit, _)| edit));
                    fleet.tell(device, Told::Replace(next));
                    self.waiting.push((self.made, device));
                    let replaced = (self.made, device);
                    self.makes(shown);
                    self.replaced.push(replaced);
                }
                Step::Finish(device) if fleet.shows(device) => {
                    fleet.settle();
                    let shown = fleet.shown(device);
                    fleet.tell(device, Told::Seal);
                    fleet.settle();
                    fleet.tell(device, Told::Read);
                    fleet.settle();
                    self.held(fleet);
                    self.finished(fleet, device, shown);
                }
                Step::PublishElsewhere if self.made < EDITS => {
                    let on = match self.replaced.is_empty() {
                        true => 0,
                        false => fleet.on_the_server(),
                    };
                    if fleet.publish_elsewhere(next) {
                        self.makes(on);
                    }
                }
                Step::Add(_)
                | Step::Keep(_)
                | Step::Replace(_)
                | Step::Finish(_)
                | Step::PublishElsewhere => {}
                Step::Tell(device, Told::Grow) if !fleet.shows(device) => {}
                Step::Tell(device, told) => fleet.tell(device, told),
                Step::Away(device, away) => {
                    fleet.offline(device, away);
                    if !away {
                        fleet.tell(device, Told::Connect);
                    }
                }
                Step::Carries(device, up, down) => fleet.carries(device, up, down),
                Step::Stop(device) if fleet.runs(device) => {
                    fleet.stop(device);
                    self.waiting.retain(|(_, of)| *of != device);
                }
                Step::Crash(device) if fleet.runs(device) => {
                    fleet.settle();
                    self.held(fleet);
                    fleet.crash(device);
                    let gone = self.waiting.extract_if(.., |(_, of)| *of == device);
                    self.may_be_gone.extend(gone.map(|(edit, _)| edit));
                }
                Step::Start(device) if !fleet.runs(device) => fleet.start(device, false),
                Step::Stop(_) | Step::Crash(_) | Step::Start(_) => {}
                Step::Wait(by) => fleet.advance(by),
                Step::Settle => {
                    fleet.settle();
                    self.held(fleet);
                }
            }
        }
    }
}

/// Every device's network and process are there again.
pub(super) fn bring_back(fleet: &mut Fleet) {
    for device in 0..DEVICES {
        fleet.offline(device, false);
        fleet.carries(device, Carries::Everything, Carries::Everything);
        if !fleet.runs(device) {
            fleet.start(device, false);
        }
    }
}

/// A while in which every device reconnects if it must, sends what it kept, and seals once its
/// editors rest.
pub(super) fn round(fleet: &mut Fleet) {
    for device in 0..DEVICES {
        fleet.tell(device, Told::Connect);
        fleet.tell(device, Told::Drain);
        fleet.tell(device, Told::Head);
    }
    fleet.advance(Duration::from_secs(30));
}

/// Runs that end with two seals of one run of the order made on an older commit than the newest
/// that both devices hold.
pub(super) const TWO_SEALS: [(&str, &[Step]); 3] = [
    (
        "a seal that lacks an edit both sides hold by their parents",
        &[
            Step::PublishElsewhere,
            Step::Away(1, true),
            Step::Add(0),
            Step::Settle,
            Step::Away(2, true),
            Step::Add(0),
            Step::PublishElsewhere,
            Step::Stop(0),
        ],
    ),
    (
        "seals through 1 and 2, each beside an edit kept apart",
        &[
            Step::Away(0, true),
            Step::Add(2),
            Step::Settle,
            Step::Away(1, true),
            Step::Add(2),
            Step::Settle,
            Step::Keep(1),
            Step::Away(2, true),
            Step::Keep(1),
            Step::Settle,
        ],
    ),
    (
        "the device that numbered goes away last",
        &[
            Step::Away(1, true),
            Step::Add(0),
            Step::Settle,
            Step::Away(2, true),
            Step::Settle,
            Step::Keep(0),
            Step::Keep(1),
            Step::Keep(2),
            Step::Settle,
            Step::Away(0, true),
        ],
    ),
];
