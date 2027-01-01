//! The block server a test signs its devices in against (`Server`): be-server on data of its
//! own, with accounts, a fault relay for each device that is that device's network, and a
//! listener that stops and starts again at its address. be-host-stack's test harness
//! (`be_host_stack::testing::Harness`) signs one account's stack in against it, and be-host's
//! host tests sign each host they start in as a device of one of its accounts.
//!
//! The server half of the fixture lives here, beneath be-host-stack, rather than in
//! `be_host_stack::testing`, which every native build compiles, so nothing a host ships links
//! be-server (projects/be3/decisions/test_hooks_are_ordinary_code.md).

use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, Weak},
    time::Duration,
};

pub use be_block_fault_relay::Refused;
use be_block_fault_relay::Relay;
use uuid::Uuid;

use crate::EmbeddedServer;

/// The reads a test's server fails, by what they ask (`Server::fail_reads`).
pub type FailedReads = Arc<dyn Fn(&be_block_protocol::Query) -> bool + Send + Sync>;

/// How a test's server is set up.
#[derive(Clone)]
pub struct Options {
    /// Where it may push: tests that serve a push service on loopback allow local endpoints.
    pub push: be_server::push::PushConfig,
    /// The moment its clock starts at, in milliseconds since the epoch, when a test's devices
    /// run on a clock of their own: it stamps when it took each edit, which a device reads
    /// against when the edit was made.
    pub starts_at: Option<i64>,
    /// The host-channel messages an account may send a holder at once, for a test that holds
    /// sends back after a few (`ServerConfig::host_message_burst`); none for the server's own.
    pub host_message_burst: Option<f64>,
    /// How its devices reach it.
    pub transport: Transport,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            push: be_server::push::PushConfig::DEFAULT,
            starts_at: None,
            host_message_burst: None,
            transport: Transport::Tcp,
        }
    }
}

/// How a test's devices reach its server.
#[derive(Clone, Default)]
pub enum Transport {
    /// A TCP listener on loopback, each device through a fault relay of its own (`relay`), the
    /// server on a thread of its own.
    #[default]
    Tcp,
    /// Streams in memory (`Server::connect`), the server on `runtime`: a current-thread runtime
    /// the test polls (be-sim's `Polled`), with its randomness from `seed` and its time of day
    /// from that runtime's clock, starting at `Options::starts_at`
    /// (`be_server::outside::Outside::seeded`), so it answers the same every run. `ticks`
    /// counts the test's polls of that runtime (be-sim's `Polled::ticks`, once a round), which
    /// a device's network holds a slow server's answers by (`link`).
    Memory {
        runtime: tokio::runtime::Handle,
        seed: u64,
        ticks: tokio::sync::watch::Receiver<u64>,
        /// Polls a future on that runtime, and every task ready beside it, until it is done or
        /// nothing is ready (be-sim's `Polled::run`), answering whether it is done: how the
        /// test's store calls run (`Server::block_on`), so a server task they wait on runs too.
        polling: Polling,
    },
}

/// Polls a future on the runtime a test polls until it is done or nothing is ready, answering
/// whether it is done (`Transport::Memory`'s `polling`).
pub type Polling =
    Arc<dyn Fn(std::pin::Pin<&mut (dyn Future<Output = ()> + '_)>) -> bool + Send + Sync>;

/// Where the server listens, as it started.
enum Listening {
    Tcp(SocketAddr),
    /// What dials the server, and the count of the test's polls of its runtime.
    Memory(
        Mutex<be_server::listen::Dialer>,
        tokio::sync::watch::Receiver<u64>,
    ),
}

/// How many bytes each direction of a pipe to a server in memory holds before its writer waits.
const PIPE_BYTES: usize = 64 * 1024;

/// The URL a server in memory is reached at.
const IN_MEMORY_URL: &str = "http://be-server.test";

/// A test's block server. Clones are handles on one server, which stops and deletes its data
/// when the last goes.
#[derive(Clone)]
pub struct Server {
    inner: Arc<Inner>,
}

// Its fields go in order: the server stops first, then the store's handles close, and the data
// goes last (`Data`), once nothing has it open.
struct Inner {
    running: Mutex<Option<EmbeddedServer>>,
    /// The test's own handle on the server's data, opened before the server so the two never
    /// set the database up at once; it makes accounts and signs devices in.
    store: be_server::ServerStore,
    listening: Listening,
    /// What it does to its connections in memory (`offline`, `stall`, `hold_new`, `cut`).
    wire: Wire,
    /// What it serves with, again when it starts again.
    config: be_server::ServerConfig,
    relays: Mutex<Vec<Weak<Relay>>>,
    /// How long each device's relay holds each answer of the server's (`slow`).
    latency: Mutex<Duration>,
    /// The runtime of the server's own thread over TCP, or in memory the test's, which the
    /// network in memory runs on.
    handle: tokio::runtime::Handle,
    /// How the test's store calls run in memory (`Transport::Memory`'s `polling`): none over
    /// TCP, where they run on `handle`.
    polling: Option<Polling>,
    /// The runtime of a server on a thread of its own, kept while it runs; none in memory.
    _runtime: Option<tokio::runtime::Runtime>,
    /// Whether it started the process's clock at a set moment (`Options::starts_at`), which
    /// it undoes as it goes.
    shifted: bool,
    data: Data,
}

impl Drop for Inner {
    fn drop(&mut self) {
        if self.shifted {
            be_block_commit::run_now_on_the_system_clock();
        }
    }
}

/// The server's data, deleted when it goes.
struct Data(PathBuf);

impl Drop for Data {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Where a block's journal stands in the server's data (`Server::journal_of`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JournalAt {
    /// The commit its base rests on, as its hash in hex.
    pub base: Option<String>,
    pub base_sequence: u64,
    pub sequence: u64,
}

/// An account on a [`Server`].
#[derive(Clone)]
pub struct Account {
    pub server: Server,
    pub id: Uuid,
    pub email: String,
    pub name: String,
}

/// The test's own handle on the server's data in `directory`.
fn open(directory: &Path, outside: be_server::outside::Outside) -> be_server::ServerStore {
    be_server::ServerStore::open_with(
        directory,
        be_server::store::StorageLimits::DEFAULT,
        None,
        outside,
    )
    .unwrap_or_else(|error| panic!("the test server's data could not be set up: {error}"))
}

impl Server {
    pub fn start() -> Self {
        Self::with(Options::default())
    }

    pub fn with(options: Options) -> Self {
        let directory = std::env::temp_dir().join(format!("be3-test-server-{}", Uuid::new_v4()));
        let mut config = crate::embedded_config(options.push);
        // A device may begin a browser sign-in, which waits for a browser no test opens.
        config.allow_login = true;
        if let Some(burst) = options.host_message_burst {
            config.host_message_burst = burst;
        }
        let shifted = matches!(options.transport, Transport::Tcp) && options.starts_at.is_some();
        let (store, running, listening, handle, runtime, polling) = match options.transport {
            Transport::Tcp => {
                if let Some(starts_at) = options.starts_at {
                    be_block_commit::start_now_at(starts_at);
                }
                let runtime = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .thread_name("test-server")
                    .enable_all()
                    .build()
                    .expect("the test server's runtime starts");
                let store = open(&directory, be_server::outside::Outside::SYSTEM);
                let running = crate::start_embedded_server_at(
                    "127.0.0.1:0",
                    directory.clone(),
                    config.clone(),
                )
                .expect("the test server starts");
                let address = running
                    .url
                    .trim_start_matches("http://")
                    .parse()
                    .expect("the test server listens on an address");
                let handle = runtime.handle().clone();
                (
                    store,
                    running,
                    Listening::Tcp(address),
                    handle,
                    Some(runtime),
                    None,
                )
            }
            Transport::Memory {
                runtime,
                seed,
                ticks,
                polling,
            } => {
                let starts_at = options.starts_at.unwrap_or_default();
                config.outside = be_server::outside::Outside::seeded(seed, starts_at);
                // The test's handle draws from a seed of its own, on the server's clock.
                let store = open(&directory, config.outside.with_seed(seed.wrapping_add(1)));
                let (running, dialer) = crate::start_in_memory(
                    &runtime,
                    IN_MEMORY_URL,
                    directory.clone(),
                    config.clone(),
                );
                let listening = Listening::Memory(Mutex::new(dialer), ticks);
                (store, running, listening, runtime, None, Some(polling))
            }
        };
        Self {
            inner: Arc::new(Inner {
                running: Mutex::new(Some(running)),
                store,
                listening,
                wire: Wire::default(),
                config,
                relays: Mutex::new(Vec::new()),
                latency: Mutex::new(Duration::ZERO),
                handle,
                polling,
                _runtime: runtime,
                shifted,
                data: Data(directory),
            }),
        }
    }

    /// Where a device that reaches it directly, past any relay, signs in.
    pub fn url(&self) -> String {
        match &self.inner.listening {
            Listening::Tcp(address) => format!("http://{address}"),
            Listening::Memory(..) => IN_MEMORY_URL.to_owned(),
        }
    }

    /// The address it listens on over TCP (`Transport::Tcp`).
    pub fn address(&self) -> SocketAddr {
        match &self.inner.listening {
            Listening::Tcp(address) => *address,
            Listening::Memory(..) => panic!("a server in memory has no address: dial it"),
        }
    }

    /// A new connection to it in memory (`Transport::Memory`): none while it is offline
    /// (`offline`) or stopped. Each runs through a pipe of its own on the test's runtime, which
    /// going offline or `cut` ends and `stall` stops, as a device's relay does its connections
    /// over TCP; while `hold_new` holds, it is accepted and reaches nothing.
    pub fn connect(&self) -> Option<tokio::io::DuplexStream> {
        let Listening::Memory(dialer, _) = &self.inner.listening else {
            panic!("a server over TCP is reached at its address");
        };
        self.inner
            .wire
            .carry(&self.inner.handle, None, || lock(dialer).connect())
    }

    /// A network of its own in memory for one device (`Transport::Memory`), as `relay` is over
    /// TCP: its connections to the server, which it takes away, stalls, holds and cuts apart
    /// from every other device's, its answers as late as `slow` said when it was made.
    pub fn link(&self) -> Arc<Link> {
        let Listening::Memory(_, ticks) = &self.inner.listening else {
            panic!("a server over TCP is reached through a relay");
        };
        // A round stands for a frame of the network's time.
        let latency = (*lock(&self.inner.latency)).max(stressed_latency());
        let rounds = latency.as_millis().div_ceil(ROUND.as_millis());
        Arc::new(Link {
            server: self.clone(),
            late: (rounds > 0).then(|| (u64::try_from(rounds).unwrap_or(u64::MAX), ticks.clone())),
            wire: Wire::default(),
        })
    }

    /// Runs a call of the test's store to its end: on the server's runtime over TCP, or, in
    /// memory, polled on the test's runtime with every server task ready beside it, between its
    /// polls, so a call that waits on one (for the database's lock) is not left waiting.
    fn block_on<T>(&self, call: impl Future<Output = T>) -> T {
        let Some(polling) = &self.inner.polling else {
            return self.inner.handle.block_on(call);
        };
        let mut answer = None;
        let done = {
            let mut asked = std::pin::pin!(async {
                answer = Some(call.await);
            });
            polling(asked.as_mut())
        };
        match (done, answer) {
            (true, Some(answer)) => answer,
            _ => panic!("a call of the test's store waits on something its server never does"),
        }
    }

    /// The server's data, which a test may read or change behind its back.
    pub fn directory(&self) -> &Path {
        &self.inner.data.0
    }

    /// Makes an account named `name`, with its own My files in the server's personal
    /// organization. A test's devices of different accounts reach each other only as accounts
    /// on one server do.
    pub fn account(&self, name: &str) -> Account {
        let email = format!("{}@example.com", name.to_lowercase().replace(' ', "."));
        let (profile, _) = self
            .block_on(self.inner.store.register(&email, name))
            .unwrap_or_else(|error| {
                panic!("the test server could not make the account {name}: {error}")
            });
        Account {
            server: self.clone(),
            id: profile.account,
            email: profile.email,
            name: profile.display_name,
        }
    }

    /// The organization of its personal accounts.
    pub fn personal_organization(&self) -> Uuid {
        self.block_on(self.inner.store.personal_organization())
            .expect("the test server has its personal organization")
    }

    /// The addresses `account`'s devices registered for pushes in the server's personal
    /// organization, oldest first.
    pub fn push_addresses(&self, account: Uuid) -> Vec<String> {
        let (store, organization) = (&self.inner.store, self.personal_organization());
        self.block_on(async {
            store
                .push_endpoints(account, organization)
                .await
                .expect("the test server reads its push endpoints")
        })
        .into_iter()
        .map(|endpoint| endpoint.address)
        .collect()
    }

    /// A new sign-in for one device of `account`.
    pub fn token(&self, account: Uuid) -> String {
        self.block_on(self.inner.store.issue_session(account))
            .unwrap_or_else(|error| panic!("the test server could not sign a device in: {error}"))
    }

    /// Whether `token` still signs a device in.
    pub fn signed_in(&self, token: &str) -> bool {
        self.block_on(self.inner.store.resolve_token(token)).is_ok()
    }

    /// Stops the server, as a device losing its connection finds it: its listener is closed
    /// before this returns, so `start_again` binds the address again at once (std's listeners
    /// set SO_REUSEADDR on Unix, so connections left in TIME_WAIT hold nothing). A relay going
    /// offline is not this: the server keeps running behind it.
    pub fn stop(&self) {
        *lock(&self.inner.running) = None;
    }

    /// Starts the server again on the same data and address after `stop`.
    /// In memory, devices connect to it again (`connect`).
    pub fn start_again(&self) {
        let (data, config) = (self.inner.data.0.clone(), self.inner.config.clone());
        let running = match &self.inner.listening {
            Listening::Tcp(address) => {
                crate::start_embedded_server_at(&address.to_string(), data, config)
                    .expect("the test server starts again")
            }
            Listening::Memory(dialer, _) => {
                let (running, again) =
                    crate::start_in_memory(&self.inner.handle, IN_MEMORY_URL, data, config);
                *lock(dialer) = again;
                running
            }
        };
        *lock(&self.inner.running) = Some(running);
    }

    /// A network of its own for one device, carrying its connections to the server.
    pub fn relay(&self) -> Arc<Relay> {
        let relay = Arc::new(Relay::start(self.address()));
        relay.delay_answers((*lock(&self.inner.latency)).max(stressed_latency()));
        lock(&self.inner.relays).push(Arc::downgrade(&relay));
        relay
    }

    /// Has the server answer the devices started from now on `by` late, as a distant or busy
    /// one does, each answer in order.
    pub fn slow(&self, by: Duration) {
        *lock(&self.inner.latency) = by;
    }

    /// Takes the server away from every device's relay, and in memory cuts every connection
    /// `connect` made and refuses new ones, or brings it back.
    pub fn offline(&self, offline: bool) {
        for relay in self.relays() {
            relay.offline(offline);
        }
        self.inner.wire.offline(offline);
    }

    /// Has every connection to it so far carry nothing, held open, as a network that silently
    /// drops what it is sent: each device's relay's, and in memory every pipe `connect` made,
    /// until `cut`.
    pub fn stall(&self) {
        for relay in self.relays() {
            relay.stall();
        }
        self.inner.wire.stall();
    }

    /// Has each new connection to it accepted and never answered while `holding`, as a network
    /// that drops what it is sent: each device's relay's, and in memory `connect`'s, until `cut`.
    pub fn hold_new(&self, holding: bool) {
        for relay in self.relays() {
            relay.hold_new(holding);
        }
        self.inner.wire.hold_new(holding);
    }

    /// Ends each connection on which a device sends a request `refused` matches, before the
    /// server hears it, as a network that drops it: each device's relay's, and in memory every
    /// pipe `connect` makes, until `refuse(None)`.
    pub fn refuse(&self, refused: Option<Refused>) {
        for relay in self.relays() {
            relay.refuse(refused.clone());
        }
        self.inner.wire.refuse(refused);
    }

    /// Answers the reads `failing` matches as a server whose store fails does, until
    /// `fail_reads(None)`: each device's relay does, and in memory every pipe `connect` makes.
    pub fn fail_reads(&self, failing: Option<FailedReads>) {
        self.refuse_reads(be_block_protocol::ErrorCode::Storage, failing);
    }

    /// As `fail_reads`, refusing them with `code`.
    pub fn refuse_reads(&self, code: be_block_protocol::ErrorCode, failing: Option<FailedReads>) {
        use be_block_protocol::{Error, Page, server::__args};
        let refusal: Result<Page, Error> = Err(Error {
            code,
            message: "a read the test refused".to_owned(),
        });
        let answer = be_wasm_ops::encode(&refusal);
        let answering = failing.map(|failing| {
            let asked: Refused = Arc::new(move |method, args| {
                method == __args::SERVER_READ
                    && be_wasm_ops::decode::<__args::ServerReadArgs>(args)
                        .is_some_and(|asked| failing(&asked.query))
            });
            (asked, answer)
        });
        for relay in self.relays() {
            relay.answer(answering.clone());
        }
        self.inner.wire.answer(answering);
    }

    /// Ends every connection to it so far, stalled and held ones too, as a network that comes
    /// back resets what timed out on it: each device's relay's, and in memory `connect`'s.
    pub fn cut(&self) {
        for relay in self.relays() {
            relay.cut();
        }
        self.inner.wire.cut();
    }

    /// Ends every sign-in of `of`'s devices, as the server does once a session expires or the
    /// account signs out everywhere, and cuts the connections they are on (`cut`): each device
    /// finds its token refused as it connects again.
    pub fn end_sessions(&self, of: &Account) {
        be_lib_sqlite_schema::open(self.inner.data.0.join("metadata.sqlite"))
            .unwrap_or_else(|error| panic!("the test server's database did not open: {error}"))
            .execute(
                "DELETE FROM sessions WHERE account_id = ?1",
                [of.id.to_string().as_str()],
            )
            .unwrap_or_else(|error| panic!("the test server could not end the sessions: {error}"));
        self.cut();
    }

    /// Has the server serve `of` its account's block, which holds its contacts' records, with
    /// keys that do not open, as a server tampering with them would: a device that saw the
    /// records keeps the ones it pinned, and says it cannot read the server's copy
    /// (projects/be3/guides/blocks/keys.md, "Contacts"). Every contact's record is spoiled alike.
    pub fn spoil_contacts(&self, of: &Account) {
        let of = of.id.to_string();
        be_lib_sqlite_schema::open(self.inner.data.0.join("metadata.sqlite"))
            .unwrap_or_else(|error| panic!("the test server's database did not open: {error}"))
            .execute(
                "UPDATE wrapped_keys SET sealed = x'07070707070707070707070707070707'
                 WHERE wrapped_by = 'account:' || ?1 AND key_id IN (
                    SELECT keys.id FROM keys JOIN blocks
                        ON blocks.organization_id = keys.organization_id
                        AND blocks.id = keys.block_id
                    WHERE blocks.author = ?1 AND blocks.owner_only = 1
                        AND blocks.parent_kind = 1)",
                [of.as_str()],
            )
            .unwrap_or_else(|error| panic!("the test server could not spoil the keys: {error}"));
    }

    /// Has the server say that there is no `account` while `overlooked`, as one that lets another
    /// take the ids kept for it (`be_block::my_files`) would.
    pub fn overlook(&self, account: Uuid, overlooked: bool) {
        let hidden = format!("{account}-");
        let (from, to) = match overlooked {
            true => (account.to_string(), hidden),
            false => (hidden, account.to_string()),
        };
        be_lib_sqlite_schema::open(self.inner.data.0.join("metadata.sqlite"))
            .and_then(|database| {
                database.execute_batch("PRAGMA foreign_keys = OFF")?;
                database.execute("UPDATE accounts SET id = ?2 WHERE id = ?1", [&from, &to])
            })
            .unwrap_or_else(|error| panic!("the test server could not rename it: {error}"));
    }

    /// Marks every block's journal as one that was started over without entries it held, as when
    /// a build of other formats finds one it cannot replay: a device that opens the block from now
    /// on says edits of it were lost, until the journal moves to another commit.
    pub fn lose_edits(&self) {
        be_lib_sqlite_schema::open(self.inner.data.0.join("metadata.sqlite"))
            .unwrap_or_else(|error| panic!("the test server's database did not open: {error}"))
            .execute("UPDATE block_journals SET lost = 1", [])
            .unwrap_or_else(|error| panic!("the test server could not lose the edits: {error}"));
    }

    /// Adds `joiner` to the organization named `name` that `of` belongs to, as an editor,
    /// straight into the server's data, as a server adding a member on its own would: no
    /// invitation signed them into the organization's log.
    pub fn add_member(&self, of: &Account, name: &str, joiner: &Account) {
        let added = be_lib_sqlite_schema::open(self.inner.data.0.join("metadata.sqlite"))
            .unwrap_or_else(|error| panic!("the test server's database did not open: {error}"))
            .execute(
                "INSERT INTO memberships (organization_id, account_id, role)
                 SELECT organizations.id, ?3, 'editor' FROM organizations
                 JOIN memberships ON memberships.organization_id = organizations.id
                 WHERE organizations.name = ?1 AND memberships.account_id = ?2",
                [
                    name,
                    of.id.to_string().as_str(),
                    joiner.id.to_string().as_str(),
                ],
            )
            .unwrap_or_else(|error| panic!("the test server could not add the member: {error}"));
        assert_eq!(
            added, 1,
            "the account belongs to one organization of that name"
        );
    }

    /// Where `block`'s journal stands in the server's data: the commit its base rests on, the
    /// base's number and the order's last number. None while the block has no journal.
    pub fn journal_of(&self, block: Uuid) -> Option<JournalAt> {
        let database = be_lib_sqlite_schema::open(self.inner.data.0.join("metadata.sqlite"))
            .unwrap_or_else(|error| panic!("the test server's database did not open: {error}"));
        let mut statement = database
            .prepare(
                "SELECT base_commit, base_sequence, sequence FROM block_journals
                 WHERE block_id = ?1",
            )
            .unwrap_or_else(|error| panic!("the test server's journal did not read: {error}"));
        let mut rows = statement
            .query_map([block.to_string()], |row| {
                Ok(JournalAt {
                    base: row.get(0)?,
                    base_sequence: row.get::<_, i64>(1)? as u64,
                    sequence: row.get::<_, i64>(2)? as u64,
                })
            })
            .unwrap_or_else(|error| panic!("the test server's journal did not read: {error}"));
        rows.next()
            .transpose()
            .unwrap_or_else(|error| panic!("the test server's journal did not read: {error}"))
    }

    /// Loses the bytes of `object`, which the server goes on listing.
    pub fn lose_object(&self, object: be_lib_parts::Hash) {
        let hex = object.to_hex();
        let file = (self.inner.data.0.join("objects"))
            .join(&hex[..2])
            .join(&hex[2..]);
        std::fs::remove_file(file)
            .unwrap_or_else(|error| panic!("the test server has no object {hex}: {error}"));
    }

    fn relays(&self) -> Vec<Arc<Relay>> {
        let mut relays = lock(&self.inner.relays);
        relays.retain(|relay| relay.strong_count() > 0);
        relays.iter().filter_map(Weak::upgrade).collect()
    }
}

/// `HOST_TEST_LATENCY_MS`, which slows every answer too, for every test that relays or links:
/// host tests under `stress --latency` (projects/be3/crates/be-tool-local), and the stack's own.
fn stressed_latency() -> Duration {
    std::env::var("HOST_TEST_LATENCY_MS")
        .ok()
        .and_then(|milliseconds| milliseconds.parse().ok())
        .map_or(Duration::ZERO, Duration::from_millis)
}

/// One device's network to a [`Server`] in memory (`Server::link`), as a [`Relay`] is over TCP.
pub struct Link {
    server: Server,
    /// How many of the test's polls it holds each of the server's answers, if it holds them,
    /// and their count.
    late: Option<(u64, tokio::sync::watch::Receiver<u64>)>,
    wire: Wire,
}

/// How much of a slow server's latency a round of the test's stands for in memory (`link`).
const ROUND: Duration = Duration::from_millis(16);

impl Link {
    /// A new connection to the server through it: none while it is offline.
    pub fn connect(&self) -> Option<tokio::io::DuplexStream> {
        self.wire
            .carry(&self.server.inner.handle, self.late.clone(), || {
                self.server.connect()
            })
    }

    /// Takes the server away from this device, cutting its connections and refusing new ones,
    /// as a laptop that lost its Wi-Fi, or gives it back.
    pub fn offline(&self, offline: bool) {
        self.wire.offline(offline);
    }

    /// Has every connection so far carry nothing, held open, until `cut`.
    pub fn stall(&self) {
        self.wire.stall();
    }

    /// Has each new connection accepted and never answered while `holding`, until `cut`.
    pub fn hold_new(&self, holding: bool) {
        self.wire.hold_new(holding);
    }

    /// Ends every connection so far, stalled and held ones too.
    pub fn cut(&self) {
        self.wire.cut();
    }

    /// Has a gateway in front of the server answer each request from now on, or not, with that it
    /// takes no token the request brings, as one the device was given no token for does.
    pub fn refuse_at_a_gateway(&self, refuses: bool) {
        self.wire
            .gated
            .store(refuses, std::sync::atomic::Ordering::SeqCst);
    }

    /// Has the server greet this device's new connections as another build than it is, while
    /// `another`: as one updated before the device, once its connections so far are `cut`.
    pub fn serve_as_another_build(&self, another: bool) {
        self.wire
            .another_build
            .store(another, std::sync::atomic::Ordering::SeqCst);
    }
}

/// What a network in memory does to the connections it carries: the server's own
/// (`Server::connect`) and each device's (`Link`).
#[derive(Default)]
struct Wire {
    /// Whether it is away (`offline`), refusing new connections.
    away: std::sync::atomic::AtomicBool,
    /// How many times its connections were cut (`offline`, `cut`): each time ends every pipe it
    /// made before, even when it comes back before a pipe hears of it.
    cuts: Counter,
    /// How many times its connections were stalled (`stall`): each time leaves every pipe made
    /// before open, carrying nothing, until it is cut.
    stalls: Counter,
    /// Whether a new connection is held (`hold_new`): accepted, and never reaching the far end,
    /// until it is cut.
    holding: std::sync::atomic::AtomicBool,
    /// Which requests end the pipe they come on (`refuse`).
    refusing: Arc<Mutex<Option<Refused>>>,
    /// Which requests a pipe answers itself, and with what (`answer`).
    answering: Answering,
    /// Whether its new connections reach a gateway that lets nothing past
    /// (`Link::refuse_at_a_gateway`).
    gated: std::sync::atomic::AtomicBool,
    /// Whether its new connections reach a server of another build (`Link::serve_as_another_build`).
    another_build: std::sync::atomic::AtomicBool,
}

type Answering = Arc<Mutex<Option<(Refused, Vec<u8>)>>>;

/// A count a pipe watches for a change of.
struct Counter(tokio::sync::watch::Sender<u64>);

impl Default for Counter {
    fn default() -> Self {
        Self(tokio::sync::watch::channel(0).0)
    }
}

impl Wire {
    fn offline(&self, offline: bool) {
        self.away
            .store(offline, std::sync::atomic::Ordering::SeqCst);
        if offline {
            self.cut();
        }
    }

    fn stall(&self) {
        self.stalls.0.send_modify(|stalls| *stalls += 1);
    }

    fn hold_new(&self, holding: bool) {
        self.holding
            .store(holding, std::sync::atomic::Ordering::SeqCst);
    }

    fn cut(&self) {
        self.cuts.0.send_modify(|cuts| *cuts += 1);
    }

    fn refuse(&self, refused: Option<Refused>) {
        *lock(&self.refusing) = refused;
    }

    fn answer(&self, answering: Option<(Refused, Vec<u8>)>) {
        *lock(&self.answering) = answering;
    }

    /// A new connection over it to what `far` connects to, through a pipe of its own on
    /// `handle`'s runtime, its far end's answers each held as many polls as `late` says: none
    /// while it is away.
    fn carry(
        &self,
        handle: &tokio::runtime::Handle,
        late: Option<(u64, tokio::sync::watch::Receiver<u64>)>,
        far: impl FnOnce() -> Option<tokio::io::DuplexStream>,
    ) -> Option<tokio::io::DuplexStream> {
        use std::sync::atomic::Ordering;
        if self.away.load(Ordering::SeqCst) {
            return None;
        }
        let (device, mut near) = tokio::io::duplex(PIPE_BYTES);
        let mut cuts = self.cuts.0.subscribe();
        if self.holding.load(Ordering::SeqCst) {
            // Its far end is kept, answering nothing, until a cut ends it.
            handle.spawn(async move {
                let _ = cuts.changed().await;
                drop(near);
            });
            return Some(device);
        }
        if self.gated.load(Ordering::SeqCst) {
            handle.spawn(refuse(near));
            return Some(device);
        }
        let mut far = far()?;
        let mut stalls = self.stalls.0.subscribe();
        let refusing = Arc::clone(&self.refusing);
        let answering = Arc::clone(&self.answering);
        let hidden = (self.another_build.load(Ordering::SeqCst))
            .then(|| be_lib_build_id::current().expect("a test has a build"));
        handle.spawn(async move {
            // Any cut since the pipe was made ends it: dropping both ends, the device reads the
            // end of its stream. A stall stops it carrying anything, both ends held open, until a
            // cut.
            tokio::select! {
                biased;
                _ = cuts.changed() => {}
                _ = stalls.changed() => {
                    let _ = cuts.changed().await;
                }
                _ = pipe(&mut near, &mut far, late, &refusing, &answering, hidden) => {}
            }
        });
        Some(device)
    }
}

/// Answers the request `near` sends as a gateway that lets it no further does.
async fn refuse(mut near: tokio::io::DuplexStream) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut asked = [0; PIPE_BYTES];
    let _read = near.read(&mut asked).await;
    let refused = "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    let _written = near.write_all(refused.as_bytes()).await;
    // Closed with what is asked still unread, the answer would be lost with it.
    let _ended = near.shutdown().await;
    while matches!(near.read(&mut asked).await, Ok(1..)) {}
}

/// Carries bytes both ways between `near` and `far` until either ends, what `far` sends each
/// held as many polls as `late` says, in order, and ends once `near` sends a request `refusing`
/// refuses. What `answering` matches it answers itself, ahead of `far`, which hears it too. The
/// build `hidden` reads as another's in what `far` sends.
async fn pipe(
    near: &mut tokio::io::DuplexStream,
    far: &mut tokio::io::DuplexStream,
    mut late: Option<(u64, tokio::sync::watch::Receiver<u64>)>,
    refusing: &Mutex<Option<Refused>>,
    answering: &Mutex<Option<(Refused, Vec<u8>)>>,
    hidden: Option<&str>,
) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (mut near_reads, mut near_writes) = tokio::io::split(near);
    let (mut far_reads, mut far_writes) = tokio::io::split(far);
    let answers = Mutex::new(Vec::new());
    let answered = tokio::sync::Notify::new();
    let sending = async {
        let mut requests = be_block_fault_relay::Requests::default();
        let mut bytes = vec![0; PIPE_BYTES];
        loop {
            let read = match near_reads.read(&mut bytes).await {
                Ok(0) | Err(_) => return,
                Ok(read) => read,
            };
            let heard = requests.starts(&bytes[..read]);
            let refused = lock(refusing).clone();
            if let Some(refused) = refused
                && heard.iter().any(|(_, method, args)| refused(*method, args))
            {
                return;
            }
            if let Some((asked, answer)) = &*lock(answering) {
                let asked = heard
                    .iter()
                    .filter(|(_, method, args)| asked(*method, args));
                for (op, ..) in asked {
                    lock(&answers).extend(be_block_fault_relay::completed(*op, answer));
                    answered.notify_one();
                }
            }
            if far_writes.write_all(&bytes[..read]).await.is_err() {
                return;
            }
        }
    };
    let returning = async {
        let mut messages = be_block_fault_relay::Requests::default();
        let mut bytes = vec![0; PIPE_BYTES];
        loop {
            let read = tokio::select! {
                biased;
                () = answered.notified(), if messages.whole() => 0,
                read = far_reads.read(&mut bytes) => match read {
                    Ok(0) | Err(_) => return,
                    Ok(read) => read,
                },
            };
            if let Some((polls, ticks)) = &mut late {
                for _ in 0..*polls {
                    if ticks.changed().await.is_err() {
                        return;
                    }
                }
            }
            let mut sent = match messages.whole() {
                true => std::mem::take(&mut *lock(&answers)),
                false => Vec::new(),
            };
            if let Some(build) = hidden
                && let Some(at) =
                    (bytes[..read].windows(build.len())).position(|part| part == build.as_bytes())
            {
                // As long as it was, so messages keep their lengths.
                bytes[at..at + build.len()].fill(b'x');
            }
            messages.starts(&bytes[..read]);
            sent.extend_from_slice(&bytes[..read]);
            if near_writes.write_all(&sent).await.is_err() {
                return;
            }
        }
    };
    tokio::select! {
        () = sending => {}
        () = returning => {}
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests;
