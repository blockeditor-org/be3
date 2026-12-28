mod access;
mod address;
mod browser_auth;
mod changes;
mod client;
pub mod mail;
mod portal;
mod running;
mod test_bucket;
use std::{
    borrow::Cow,
    error::Error,
    fmt, io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use be_block_protocol::{ErrorCode, Greeting, Hello, MAX_FRAME_BYTES, hello, read_hello, server};
use be_wasm_ops::Incoming;
use futures_util::{
    SinkExt, StreamExt,
    stream::{SplitSink, SplitStream},
};
pub use listen::Listener;
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::{Notify, Semaphore, mpsc},
};
use tokio_tungstenite::{WebSocketStream, tungstenite::Message};

pub mod backup;
pub mod blocks;
pub mod contacts;
#[cfg(test)]
mod fake_authenticator;
#[cfg(test)]
mod fake_provider;
mod http;
pub mod journal;
pub mod keys;
pub mod limits;
pub mod listen;
pub mod log;
mod notifications;
pub mod objects;
pub mod oidc;
mod organization;
pub mod outside;
mod passkeys;
pub mod push;
pub mod retention;
pub mod s3;
pub mod schema;
pub mod sessions;
pub mod share_links;
pub mod store;
pub mod watch;

pub use blocks::PublishOutcome;
pub use running::Running;
pub use sessions::SessionRegistry;
pub use store::{Identity, ServerStore};
pub use test_bucket::TestBucket;
pub use watch::{Place, Push, WatchHub};

use client::Client;

#[derive(Debug)]
pub enum ServerError {
    Refused(ErrorCode, String),
    Corrupt,
    Io(io::Error),
    Database(rusqlite::Error),
    Store(be_block_store::StoreError),
    Schema(be_lib_sqlite_schema::SchemaError),
    Socket(String),
}

/// What a client did wrong: refused, with this text, as an invalid request.
pub(crate) fn refused(message: &str) -> ServerError {
    ServerError::Refused(ErrorCode::InvalidRequest, message.to_owned())
}

impl ServerError {
    /// What a client is told of this error: why it was refused, and nothing of the server's
    /// own failures (its storage, its build), whose text is logged instead.
    pub(crate) fn told(self) -> String {
        match self {
            Self::Refused(_, message) => message,
            error => {
                tracing::warn!(%error, "a request failed");
                "the request failed".to_owned()
            }
        }
    }

    pub fn code(&self) -> ErrorCode {
        match self {
            Self::Refused(code, _) => *code,
            Self::Corrupt | Self::Database(_) | Self::Store(_) | Self::Schema(_) | Self::Io(_) => {
                ErrorCode::Storage
            }
            Self::Socket(_) => ErrorCode::InvalidRequest,
        }
    }
}

impl fmt::Display for ServerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(_, message) => formatter.write_str(message),
            Self::Corrupt => formatter.write_str("stored server state is inconsistent"),
            Self::Io(error) => write!(formatter, "server io failed: {error}"),
            Self::Database(error) => write!(formatter, "server database failed: {error}"),
            Self::Store(error) => write!(formatter, "object store failed: {error}"),
            Self::Schema(error) => write!(formatter, "server database failed: {error}"),
            Self::Socket(message) => write!(formatter, "websocket failed: {message}"),
        }
    }
}

impl Error for ServerError {}

impl From<io::Error> for ServerError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<rusqlite::Error> for ServerError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}

impl From<be_lib_sqlite_schema::SchemaError> for ServerError {
    fn from(error: be_lib_sqlite_schema::SchemaError) -> Self {
        Self::Schema(error)
    }
}

impl From<be_block_store::StoreError> for ServerError {
    fn from(error: be_block_store::StoreError) -> Self {
        Self::Store(error)
    }
}

impl From<tokio_tungstenite::tungstenite::Error> for ServerError {
    fn from(error: tokio_tungstenite::tungstenite::Error) -> Self {
        Self::Socket(error.to_string())
    }
}

#[derive(Clone, Debug)]
pub struct ServerConfig {
    pub allow_registration: bool,
    pub allow_login: bool,
    pub auth_origin: Option<String>,
    pub portal: Option<be_server_portal::Portal>,
    /// The bytes each account may store (`--account-quota`): the distinct objects of the blocks
    /// it pays for, and its uploads no block holds yet. None for no limit.
    pub account_quota: Option<u64>,
    /// How long an upload no block holds is kept before it is collected.
    pub upload_grace: Duration,
    /// The bytes one commit of a search index may hold (`limits::MAX_INDEX_BYTES` unless a test
    /// sets a smaller one).
    pub max_index_bytes: u64,
    /// The bytes one commit of a thumbnail may hold (`be_block::MAX_THUMBNAIL_BYTES` unless a
    /// test sets a smaller one).
    pub max_thumbnail_bytes: u64,
    /// The bytes of keys one `Query::Keys` page holds (`limits::KEY_PAGE_BYTES` unless a test pages
    /// through a few keys).
    pub key_page_bytes: usize,
    /// The bytes of summaries one `Query::List` page holds, its ids taking half that more
    /// (`limits::LISTING_PAGE_BYTES` unless a test lists in many pages; never more).
    pub listing_page_bytes: usize,
    /// The host-channel messages an account may send a lease holder at once
    /// (`limits::HOST_MESSAGE_BURST` unless a test holds sends back after a few).
    pub host_message_burst: f64,
    /// Peers whose `X-Forwarded-For` names the client; anyone else's is ignored. By default
    /// only this host, where the reverse proxy runs.
    pub trusted_proxies: Cow<'static, [IpAddr]>,
    /// The fewest seconds between two polls of a browser sign-in, at first; tests that poll
    /// one sign-in again at once set it to zero.
    pub sign_in_poll_interval: Duration,
    /// Where objects live: this bucket, behind a cache of its `cache_bytes` in
    /// `DATA/object-cache`, or with none a `FileStore` in `DATA/objects`.
    pub bucket: Option<objects::BucketConfig>,
    /// The URL clients reach the server at (`--public-url`), with its path behind a proxy
    /// (`https://api.be3.pfg.pw/api/be`). With no bucket, clients move object bytes through
    /// the server's own S3 endpoint below it. None for `http://` and the address it listens
    /// on, which is right wherever clients connect to it directly.
    pub public_url: Option<String>,
    /// Where pushes may go, and FCM's credentials when it sends through FCM
    /// (`--fcm-credentials`).
    pub push: push::PushConfig,
    /// The OpenID Connect providers people may sign in with (`--oidc-providers`).
    pub providers: Cow<'static, [oidc::Provider]>,
    /// For tests only: what a server that lies would change in the pages it answers (`Lies`).
    /// None for every real server.
    pub lies: Option<Lies>,
    /// Where its randomness and time of day come from: the system's, or for a server a test
    /// runs in process a seed's and tokio's clock (`Outside::seeded`).
    pub outside: outside::Outside,
}

/// What a server that lies changes in the pages it answers one account, set by a test
/// (`Running::lie`) to show a client refuses what "the server alone" could say: a block's
/// parent, its current key, a contact's name. It rewrites read answers only, not the
/// summaries pushed to a client that follows a tree, so a test that lies reads what it checks.
/// A plain field rather than a test-only one: no flag or configuration sets it, only `Running`
/// does (`with_mail`), so a deployed server, which leaves it None, never lies, and the harness
/// other crates' tests share needs no feature.
#[derive(Clone, Default)]
pub struct Lies(Arc<std::sync::Mutex<Vec<Lie>>>);

/// One rewrite: the account it lies to, and what it does to each page that account is sent.
type Lie = (
    uuid::Uuid,
    Arc<dyn Fn(&mut be_block_protocol::Page) + Send + Sync>,
);

impl std::fmt::Debug for Lies {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Lies")
    }
}

impl Lies {
    /// Rewrites every page sent to `account` with `lie`, from now on.
    pub fn to(
        &self,
        account: uuid::Uuid,
        lie: impl Fn(&mut be_block_protocol::Page) + Send + Sync + 'static,
    ) {
        self.0.lock().unwrap().push((account, Arc::new(lie)));
    }

    /// `page`, as sent to `account`.
    pub(crate) fn apply(&self, account: uuid::Uuid, page: &mut be_block_protocol::Page) {
        let lies: Vec<_> = self
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|(to, _)| *to == account)
            .map(|(_, lie)| Arc::clone(lie))
            .collect();
        for lie in lies {
            lie(page);
        }
    }
}

/// The block summaries `page` carries (`Query::Blocks`, with or without contents, and
/// listings), for a lie that rewrites them (`Lies`).
pub fn summaries_in(
    page: &mut be_block_protocol::Page,
) -> Vec<&mut be_block_protocol::BlockSummary> {
    match page {
        be_block_protocol::Page::Summaries(summaries) => summaries.iter_mut().flatten().collect(),
        be_block_protocol::Page::Contents(contents) => contents.blocks.iter_mut().collect(),
        be_block_protocol::Page::Listed(listed) => listed.blocks.iter_mut().collect(),
        _ => Vec::new(),
    }
}

impl ServerConfig {
    const CLOSED: Self = Self {
        allow_registration: false,
        allow_login: false,
        auth_origin: None,
        portal: None,
        account_quota: Some(store::DEFAULT_ACCOUNT_QUOTA),
        upload_grace: store::DEFAULT_UPLOAD_GRACE,
        max_index_bytes: limits::MAX_INDEX_BYTES,
        max_thumbnail_bytes: be_block::MAX_THUMBNAIL_BYTES,
        key_page_bytes: limits::KEY_PAGE_BYTES,
        listing_page_bytes: limits::LISTING_PAGE_BYTES,
        host_message_burst: limits::HOST_MESSAGE_BURST,
        trusted_proxies: Cow::Borrowed(&[
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            IpAddr::V6(Ipv6Addr::LOCALHOST),
        ]),
        sign_in_poll_interval: browser_auth::POLL_INTERVAL,
        bucket: None,
        public_url: None,
        push: push::PushConfig::DEFAULT,
        providers: Cow::Borrowed(&[]),
        lies: None,
        outside: outside::Outside::SYSTEM,
    };

    pub const OPEN: Self = Self {
        allow_registration: true,
        allow_login: true,
        ..Self::CLOSED
    };
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self::CLOSED
    }
}

const MAX_CONNECTIONS: usize = 1024;
/// Connections one client address (see [`address::address_key`]) may hold open at once.
const MAX_CONNECTIONS_PER_ADDRESS: usize = 64;
/// Connections not signed in yet, counted from their first byte until they sign in. Taking one
/// past this lets go of the oldest (`address::Unsigned`), so they never hold more than this of
/// `MAX_CONNECTIONS`, and signed-in clients always have the rest.
const MAX_UNSIGNED_CONNECTIONS: usize = MAX_CONNECTIONS / 4;
/// Connections not signed in that one address (see [`address::unsigned_key`]: an IPv6 /48)
/// may hold at once.
pub(crate) const MAX_UNSIGNED_CONNECTIONS_PER_ADDRESS: usize = 8;
pub(crate) const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const PING_INTERVAL: Duration = Duration::from_secs(30);
/// A connection silent this long is given up on, and leaves every session it was in: as long as a
/// live client ever goes without sending (be-block-protocol's `CLIENT_SILENCE`), and no longer,
/// so a holder that went silent gives up its lease soon.
pub(crate) const IDLE_TIMEOUT: Duration = be_block_protocol::CLIENT_SILENCE;
const DRAIN_TIMEOUT: Duration = Duration::from_secs(30);
/// How often idle, unauthenticated and overflowing HTTP sessions are swept away.
const SWEEP_INTERVAL: Duration = Duration::from_secs(10);
/// While more than this many frames, or `OUTBOUND_BYTES`, wait to be written, a connection's loop
/// takes no new frame, so a client that does not read its socket is slowed rather than buffered.
const OUTBOUND_FRAMES: usize = 64;
pub(crate) const OUTBOUND_BYTES: usize = MAX_FRAME_BYTES;
/// What one connection may have waiting to be written, from replies and every stream together,
/// before it is closed: a client that does not read what it is sent is disconnected rather
/// than buffered.
pub(crate) const MAX_OUTBOUND_BYTES: usize = 8 * MAX_FRAME_BYTES;
/// The bytes of what one connection sent that may wait for their turn, each frame counted as
/// `INBOUND_FRAME_BYTES` at least: past them the server stops reading it, its pings too, which its
/// client takes for a server that is gone. Behind one long read there may be many small requests. So
/// a client makes the server hold at most 16 of the largest frames that wait, 128 MiB, beside the
/// one it works on and the one it reads.
const INBOUND_BYTES: usize = 16 * MAX_FRAME_BYTES;
const INBOUND_FRAME_BYTES: usize = 1024;
const PING_FRAME_BYTES: usize = 32;

/// What a connection has waiting to be written.
#[derive(Default)]
pub(crate) struct Outbound {
    frames: AtomicUsize,
    bytes: AtomicUsize,
    overflowed: AtomicBool,
    room: Notify,
}

impl Outbound {
    /// Counts a frame about to be queued, or refuses it and marks the connection overflowed when
    /// it would hold more than `MAX_OUTBOUND_BYTES`.
    pub(crate) fn queue(&self, size: usize) -> bool {
        if self.overflowed.load(Ordering::Relaxed) {
            return false;
        }
        if self.bytes.fetch_add(size, Ordering::Relaxed) + size > MAX_OUTBOUND_BYTES {
            self.bytes.fetch_sub(size, Ordering::Relaxed);
            self.overflowed.store(true, Ordering::Relaxed);
            self.room.notify_one();
            return false;
        }
        self.frames.fetch_add(1, Ordering::Relaxed);
        true
    }

    pub(crate) fn sent(&self, size: usize) {
        self.frames.fetch_sub(1, Ordering::Relaxed);
        self.bytes.fetch_sub(size, Ordering::Relaxed);
        self.room.notify_one();
    }

    pub(crate) fn bytes(&self) -> usize {
        self.bytes.load(Ordering::Relaxed)
    }

    fn roomy(&self) -> bool {
        self.frames.load(Ordering::Relaxed) < OUTBOUND_FRAMES && self.bytes() < OUTBOUND_BYTES
    }

    pub(crate) fn overflowed(&self) -> bool {
        self.overflowed.load(Ordering::Relaxed)
    }
}

fn not_reading() -> ServerError {
    refused("the client is not reading what it is sent")
}

fn is_ping(frame: &[u8]) -> bool {
    frame.len() <= PING_FRAME_BYTES
        && matches!(
            be_wasm_ops::FrameHead::of(frame),
            Ok(be_wasm_ops::FrameHead::Start { method, .. }) if method == be_block_protocol::server::__args::SERVER_PING
        )
}

enum Arrived {
    Frame(Vec<u8>),
    Events(Vec<Incoming>),
}

/// What arrived, with its share of `INBOUND_BYTES` until its turn is over.
type Waiting = (Arrived, tokio::sync::OwnedSemaphorePermit);

/// A push or a frame from the client, as a connection takes them in turn (`in_turn`).
enum Turn<P, A> {
    Pushed(Option<P>),
    Arrived(Option<A>),
}

/// Takes a push (`pushes`) or what the client sent (`arriving`, only while `roomy`), the push
/// first when `pushes_first` and the other first otherwise; the second is asked only if the first
/// has nothing, so neither is taken and left behind. A connection alternates which goes first,
/// so a client flooding requests and a stream of pushes each wait behind one of the other.
fn in_turn<P, A>(
    pushes: &mut mpsc::Receiver<P>,
    arriving: &mut mpsc::Receiver<A>,
    roomy: bool,
    pushes_first: bool,
    context: &mut std::task::Context<'_>,
) -> std::task::Poll<Turn<P, A>> {
    for pushes_now in [pushes_first, !pushes_first] {
        let taken = match pushes_now {
            true => pushes.poll_recv(context).map(Turn::Pushed),
            false if roomy => arriving.poll_recv(context).map(Turn::Arrived),
            false => std::task::Poll::Pending,
        };
        if taken.is_ready() {
            return taken;
        }
    }
    std::task::Poll::Pending
}

/// What a connection's loop takes next (`serve_socket`'s `answering`).
enum Next {
    SessionChanged,
    Pushed(Option<Push>),
    Arrived(Option<Waiting>),
    Late(Option<client::Late>),
    Room,
    Ping,
}

fn pong(peer: &be_wasm_ops::net::Peer, frame: &[u8]) -> Vec<Incoming> {
    let Ok(events) = peer.receive(frame) else {
        return Vec::new();
    };
    let mut others = Vec::new();
    for event in events {
        match event {
            Incoming::Started(started)
                if started.method == be_block_protocol::server::__args::SERVER_PING =>
            {
                let call = server::embed::Call::accept(&mut peer.lock(), started);
                if let Some(server::embed::Call::Ping { reply }) = call {
                    reply.send(&mut peer.lock(), &());
                }
            }
            other => others.push(other),
        }
    }
    others
}

const ACCEPT_RETRY: Duration = Duration::from_millis(100);
/// The share of a `Query::Blocks` answer its objects take at most; its journals take half that,
/// and its summaries `SUMMARY_BYTES` (`contents_room`).
const CONTENTS_BYTES: usize = MAX_FRAME_BYTES / 2;
/// The summaries of one `Query::Blocks` answer: hundreds of blocks as they
/// usually are, and a few with metadata near `limits::MAX_METADATA_BYTES`. The client asks again
/// for those left out.
const SUMMARY_BYTES: usize = MAX_FRAME_BYTES / 16;
/// What room a `Query::Blocks` answer whose summaries took `summaries` bytes leaves its objects
/// and its journals: `CONTENTS_BYTES` and half that, or less beside one summary larger than
/// `SUMMARY_BYTES`, sent alone.
fn contents_room(summaries: usize) -> (usize, usize) {
    let left =
        (MAX_FRAME_BYTES - be_block_protocol::FRAME_ENVELOPE_BYTES).saturating_sub(summaries);
    let journals = (CONTENTS_BYTES / 2).min(left / 3);
    (CONTENTS_BYTES.min(left - journals), journals)
}
// One summary, with the most metadata a block may have, fits a frame on its own: the rest of a
// summary is well under 1 KiB, and it names none of the block's references (its content does).
pub(crate) const LARGEST_SUMMARY_BYTES: usize = limits::MAX_METADATA_BYTES + 1024;
const _: () =
    assert!(LARGEST_SUMMARY_BYTES + be_block_protocol::FRAME_ENVELOPE_BYTES <= MAX_FRAME_BYTES);
const _: () = assert!(
    SUMMARY_BYTES + CONTENTS_BYTES + CONTENTS_BYTES / 2 + be_block_protocol::FRAME_ENVELOPE_BYTES
        <= MAX_FRAME_BYTES
);
// A page of a listing: its summaries, then ids in half as many bytes, with one summary larger.
const _: () = assert!(
    limits::LISTING_PAGE_BYTES
        + LARGEST_SUMMARY_BYTES
        + limits::LISTING_PAGE_BYTES / 2
        + be_block_protocol::FRAME_ENVELOPE_BYTES
        <= MAX_FRAME_BYTES
);

pub async fn serve_with_config(
    listener: impl Listener,
    data_dir: impl Into<PathBuf>,
    config: ServerConfig,
    shutdown: impl Future<Output = impl Sized>,
) -> Result<(), ServerError> {
    serve_with_mail(
        listener,
        data_dir,
        config,
        Arc::new(mail::LogDelivery),
        shutdown,
    )
    .await
}

/// Serves the connections `listener` accepts (a TCP listener, or streams in memory:
/// `listen::memory`) until `shutdown`.
pub async fn serve_with_mail(
    mut listener: impl Listener,
    data_dir: impl Into<PathBuf>,
    config: ServerConfig,
    mail: Arc<dyn mail::Delivery>,
    shutdown: impl Future<Output = impl Sized>,
) -> Result<(), ServerError> {
    if let Some(origin) = &config.auth_origin {
        mail::validate_origin(origin).map_err(ServerError::Socket)?;
    }
    let public_url = public_url(&config, &listener)?;
    let interval = config.sign_in_poll_interval;
    let store = Arc::new(ServerStore::open_with(
        data_dir.into(),
        store::StorageLimits {
            account_quota: config.account_quota,
            upload_grace: config.upload_grace,
            max_index_bytes: config.max_index_bytes,
            max_thumbnail_bytes: config.max_thumbnail_bytes,
            key_page_bytes: config.key_page_bytes,
            listing_page_bytes: config.listing_page_bytes,
        },
        config.bucket.as_ref(),
        config.outside.clone(),
    )?);
    let vapid = store
        .with_database(|_, database| push::Vapid::load_or_create(database))
        .await?;
    // RFC 8292 wants an https: URL or a mailto: to reach the operator by; some push services
    // refuse anything else.
    let subject = config
        .auth_origin
        .clone()
        .unwrap_or_else(|| public_url.to_string());
    if !subject.starts_with("https://") {
        tracing::warn!(
            %subject,
            "push services may refuse this server's pushes: set --auth-origin or --public-url to an https:// URL"
        );
    }
    let stranded = store
        .stranded_accounts(
            config
                .providers
                .iter()
                .map(|provider| provider.issuer.clone())
                .collect(),
            passkeys::configured_rp_id(&config),
        )
        .await?;
    if stranded > 0 {
        tracing::warn!(
            stranded,
            "accounts sign in only with providers this server no longer has, or with passkeys made for another --auth-origin: let one in with `be-server login-link --account ID`"
        );
    }
    let hub = Arc::new(WatchHub::new());
    let outside = store.outside().clone();
    let services = Services {
        discovery: Arc::default(),
        pusher: push::Pusher::new(vapid, subject, &config.push),
        notifications: Arc::new(address::Rate::new(
            limits::MAX_NOTIFICATIONS_PER_MINUTE,
            Duration::from_secs(60),
        )),
        block_notifications: Arc::new(address::Rate::new(
            limits::MAX_NOTIFICATIONS_PER_BLOCK,
            Duration::from_secs(60),
        )),
        log_entries: Arc::new(address::Rate::new(
            log::MAX_ENTRIES_PER_MINUTE,
            Duration::from_secs(60),
        )),
        portal: config
            .portal
            .map(|portal| Arc::new(portal::Served::new(portal))),
        transfers: match store.objects().bucket() {
            Some(bucket) => bucket.clone(),
            None => store.s3_endpoint().transfers(&public_url),
        },
        s3: match store.objects() {
            objects::Objects::Local(_) => Some(s3::service(
                &store.s3_endpoint(),
                Arc::new(store.objects().clone()),
                outside.clone(),
            )),
            objects::Objects::Bucket(_) => None,
        },
        store,
        registry: Arc::new(SessionRegistry::new(
            Arc::clone(&hub),
            config.host_message_burst,
        )),
        hub,
        config,
        mail,
        http: Arc::new(http::Sessions::new(outside.clone())),
        browser_auth: Arc::new(browser_auth::Sessions::polled_every(
            interval,
            outside.clone(),
        )),
        addresses: address::PerAddress::new(MAX_CONNECTIONS_PER_ADDRESS),
        unsigned: address::Unsigned::new(
            MAX_UNSIGNED_CONNECTIONS,
            MAX_UNSIGNED_CONNECTIONS_PER_ADDRESS,
        ),
        calls: Arc::new(address::Rate::new(
            http::MAX_CALLS_PER_ADDRESS,
            http::CALLS_WINDOW,
        )),
    };
    let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let routes = http::Routes::new(&services);
    let upkeep = tokio::spawn(upkeep(services.clone()));
    tokio::pin!(shutdown);
    loop {
        tokio::select! {
            biased;
            _ = &mut shutdown => {
                upkeep.abort();
                services.http.close_all().await;
                // Stopping as asked: a checkpoint that fails now (the WAL is kept, and the next
                // open replays it) is no reason to call the stop a failure.
                if let Err(error) = services.store.checkpoint().await {
                    tracing::warn!(%error, "the checkpoint on stopping failed");
                }
                return Ok(());
            }
            accepted = listener.accept() => {
                let (stream, peer) = match accepted {
                    Ok(accepted) => accepted,
                    Err(error) => {
                        tracing::warn!(%error, "accepting a connection failed");
                        tokio::time::sleep(ACCEPT_RETRY).await;
                        continue;
                    }
                };
                let address = peer.map_or(listen::IN_PROCESS, |peer| peer.ip());
                let Ok(slot) = Arc::clone(&slots).try_acquire_owned() else {
                    tracing::warn!(%address, "refusing a connection: the server is full");
                    continue;
                };
                // A proxy speaks for many clients, so its connections are counted by the
                // address it forwards, once the request head is read.
                let eviction = Arc::new(address::Eviction::default());
                let (place, anonymous) = match services.config.trusted_proxies.contains(&address.to_canonical()) {
                    true => (None, None),
                    false => match (
                        services.addresses.take(address),
                        services.unsigned.admit(address, &eviction),
                    ) {
                        (Some(place), Some(anonymous)) => (Some(place), Some(anonymous)),
                        _ => {
                            tracing::debug!(%address, "refusing a connection: its address holds too many");
                            continue;
                        }
                    },
                };
                let (routes, services) = (routes.clone(), services.clone());
                tokio::spawn(async move {
                    let admitted = http::Admitted { place, anonymous, eviction, slot };
                    if let Err(error) = http::serve(stream, address, admitted, routes, services).await {
                        tracing::debug!(%address, %error, "a connection ended with an error");
                    }
                });
            }
        }
    }
}

/// The URL clients reach the server at: `ServerConfig::public_url`, or the listener's own.
fn public_url(config: &ServerConfig, listener: &impl Listener) -> Result<url::Url, ServerError> {
    let url = match &config.public_url {
        Some(url) => url.clone(),
        None => listener.url()?,
    };
    url::Url::parse(&url)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https") && url.host().is_some())
        .ok_or_else(|| ServerError::Socket(format!("the public URL {url} is not an http(s) URL")))
}

/// Sweeps HTTP sessions and abandoned uploads on timers and closes sessions whose account token
/// is revoked, away from the accept loop so accepting never waits on them.
async fn upkeep(services: Services) {
    let mut sweeps = tokio::time::interval(SWEEP_INTERVAL);
    let mut upload_sweeps = tokio::time::interval(store::usage::UPLOAD_SWEEP_INTERVAL);
    let mut session_changes = services.store.session_changes.subscribe();
    loop {
        tokio::select! {
            biased;
            _ = sweeps.tick() => services.http.sweep().await,
            _ = upload_sweeps.tick() => {
                if let Err(error) = services.store.collect_uploads().await {
                    tracing::warn!(%error, "collecting abandoned uploads failed");
                }
            }
            changed = session_changes.changed() => {
                if changed.is_err() {
                    return;
                }
                services.http.revoke_invalid().await;
            }
        }
    }
}

#[derive(Clone)]
pub(crate) struct Services {
    store: Arc<ServerStore>,
    hub: Arc<WatchHub>,
    registry: Arc<SessionRegistry>,
    config: ServerConfig,
    mail: Arc<dyn mail::Delivery>,
    http: Arc<http::Sessions>,
    browser_auth: Arc<browser_auth::Sessions>,
    portal: Option<Arc<portal::Served>>,
    addresses: Arc<address::PerAddress>,
    /// Connections and requests that are not signed in.
    unsigned: Arc<address::Unsigned>,
    /// One-shot calls (`http::one_shot`) per address.
    calls: Arc<address::Rate>,
    /// What presigns the URLs clients move object bytes with: the bucket, or with none the
    /// server's own S3 endpoint at its public URL.
    transfers: objects::Bucket,
    /// The S3 endpoint over the server's objects (`s3`), served only when they are kept on its
    /// own disk: with a bucket, clients move bytes to and from the bucket directly.
    s3: Option<s3s::service::S3Service>,
    /// Sends pushes to members who are not connected.
    pusher: Arc<push::Pusher>,
    /// The providers' discovery documents.
    discovery: Arc<oidc::Discovery>,
    /// Notifications each account sent this minute.
    notifications: Arc<address::Rate<uuid::Uuid>>,
    /// Notifications each account sent about each block this minute.
    block_notifications: Arc<address::Rate<(uuid::Uuid, uuid::Uuid)>>,
    /// Log entries each account appended this minute.
    log_entries: Arc<address::Rate<uuid::Uuid>>,
}

impl Services {
    /// The address a request comes from; see [`address::client_address`].
    pub(crate) fn client_address(&self, peer: IpAddr, forwarded: Option<&str>) -> IpAddr {
        address::client_address(peer, forwarded, &self.config.trusted_proxies)
    }
}

/// When a connection last read any bytes, so a message still arriving is not taken for silence.
/// Writes do not count: one completes once it fits in a buffer (the kernel's, or Caddy's in front),
/// whether or not anyone reads it, so the server's own pings would keep a vanished client. A
/// client reading what the server sends pings once it has sent nothing for `PING_INTERVAL`
/// (be-block-protocol), so it is heard.
#[derive(Clone)]
pub(crate) struct Heard(Arc<std::sync::Mutex<tokio::time::Instant>>);

impl Heard {
    fn last(&self) -> tokio::time::Instant {
        *self.0.lock().unwrap()
    }
}

/// A stream that notes in its `Heard` each time it reads.
pub(crate) struct Watched<S> {
    inner: S,
    heard: Heard,
}

impl<S> Watched<S> {
    pub(crate) fn new(inner: S) -> (Self, Heard) {
        let heard = Heard(Arc::new(std::sync::Mutex::new(tokio::time::Instant::now())));
        (
            Self {
                inner,
                heard: heard.clone(),
            },
            heard,
        )
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Watched<S> {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        context: &mut std::task::Context<'_>,
        buffer: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        let before = buffer.filled().len();
        let polled = std::pin::Pin::new(&mut self.inner).poll_read(context, buffer);
        if buffer.filled().len() > before {
            *self.heard.0.lock().unwrap() = tokio::time::Instant::now();
        }
        polled
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Watched<S> {
    fn poll_write(
        mut self: std::pin::Pin<&mut Self>,
        context: &mut std::task::Context<'_>,
        buffer: &[u8],
    ) -> std::task::Poll<io::Result<usize>> {
        std::pin::Pin::new(&mut self.inner).poll_write(context, buffer)
    }

    fn poll_flush(
        mut self: std::pin::Pin<&mut Self>,
        context: &mut std::task::Context<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        std::pin::Pin::new(&mut self.inner).poll_flush(context)
    }

    fn poll_shutdown(
        mut self: std::pin::Pin<&mut Self>,
        context: &mut std::task::Context<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        std::pin::Pin::new(&mut self.inner).poll_shutdown(context)
    }
}

/// The next message, or none once nothing at all has been read for `IDLE_TIMEOUT`. A large
/// message on a slow link takes as long as it takes, as long as its bytes keep coming.
pub(crate) async fn next_heard<M>(
    source: &mut (impl futures_util::Stream<Item = M> + Unpin),
    heard: &Heard,
) -> Option<M> {
    let mut next = source.next();
    loop {
        tokio::select! {
            // A message waiting in the buffer counts before the deadline does: when this
            // connection's own work held the reader past it, the client was not silent.
            biased;
            message = &mut next => return message,
            () = tokio::time::sleep_until(heard.last() + IDLE_TIMEOUT) => {
                if heard.last() + IDLE_TIMEOUT <= tokio::time::Instant::now() {
                    return None;
                }
            }
        }
    }
}

/// Our build, and what a client's greeting (`theirs`) says once its build is ours; none for
/// another build's client, which is answered with our build and closed. A greeting of our
/// build that says nothing readable says no token.
pub(crate) fn greeting(
    theirs: Option<&Hello>,
) -> Result<(&'static str, Option<Greeting>), ServerError> {
    let ours = be_lib_build_id::current().map_err(ServerError::Socket)?;
    let Some(theirs) = theirs.filter(|theirs| be_lib_build_id::compatible(ours, &theirs.build))
    else {
        tracing::info!(
            ours,
            theirs = theirs.map_or("a build from before the greeting", |theirs| &theirs.build),
            "refused a client of another build"
        );
        return Ok((ours, None));
    };
    let said = theirs.said().unwrap_or_else(|| {
        tracing::debug!("a greeting of our build said nothing readable; taking it as no token");
        Greeting::default()
    });
    Ok((ours, Some(said)))
}

/// Reads a client's greeting: our build, and what it says once its build is ours. Another
/// build's client is answered and closed.
async fn greet<S>(
    sink: &mut SplitSink<WebSocketStream<S>, Message>,
    source: &mut SplitStream<WebSocketStream<S>>,
) -> Result<(&'static str, Option<Greeting>), ServerError>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    let greeting_frame = async {
        loop {
            match source.next().await {
                Some(Ok(Message::Binary(bytes))) => return Ok(Some(bytes)),
                Some(Ok(Message::Ping(payload))) => sink.send(Message::Pong(payload)).await?,
                Some(Ok(Message::Text(_) | Message::Pong(_) | Message::Frame(_))) => {}
                Some(Ok(Message::Close(_))) | None => return Ok(None),
                Some(Err(error)) => return Err(ServerError::from(error)),
            }
        }
    };
    let frame = tokio::time::timeout(HANDSHAKE_TIMEOUT, greeting_frame)
        .await
        .map_err(|_| refused("the client never said which build it is"))??;
    let (ours, greeting) = greeting(frame.as_deref().and_then(read_hello).as_ref())?;
    if greeting.is_none() {
        sink.send(Message::Binary(hello(ours, &()))).await?;
        sink.send(Message::Close(None)).await?;
    }
    Ok((ours, greeting))
}

async fn serve_socket<S>(
    socket: tokio_tungstenite::WebSocketStream<S>,
    heard: &Heard,
    services: &Services,
    address: IpAddr,
    authorization: Option<String>,
    anonymous: (address::Anonymous, Arc<address::Eviction>),
) -> Result<(), ServerError>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    let (mut sink, mut source) = socket.split();
    let (ours, greeting) = tokio::select! {
        biased;
        greeted = greet(&mut sink, &mut source) => greeted?,
        () = anonymous.1.wait() => return Ok(()),
    };
    let Some(greeting) = greeting else {
        return Ok(());
    };
    let mut pings =
        tokio::time::interval_at(tokio::time::Instant::now() + PING_INTERVAL, PING_INTERVAL);
    let (outgoing, mut sending) = mpsc::unbounded_channel::<Message>();
    let queued = Arc::new(Outbound::default());
    let mut client = {
        let (outgoing, queued) = (outgoing.clone(), Arc::clone(&queued));
        Client::open(services, address, move |frame| {
            if queued.queue(frame.len()) {
                let _ = outgoing.send(Message::Binary(frame));
            }
        })
        .await
    };
    let mut session_changes = services.store.session_changes.subscribe();
    client.connection.header_token = bearer(authorization.as_deref());
    let welcome = client.greeted(greeting.token).await;
    let signed_in = welcome.is_ok();
    sink.send(Message::Binary(hello(ours, &welcome))).await?;
    if !signed_in {
        tracing::debug!("closing a connection whose greeting did not sign it in");
        sink.send(Message::Close(None)).await?;
        client.close().await;
        return Ok(());
    }
    // Signed in, it no longer counts among the connections that are not.
    drop(anonymous);
    let (arrived, mut arriving) =
        mpsc::channel::<Waiting>(INBOUND_BYTES / INBOUND_FRAME_BYTES);
    let room = Arc::new(tokio::sync::Semaphore::new(INBOUND_BYTES));
    let arrive = async move |arriving: Arrived| {
        let size = match &arriving {
            Arrived::Frame(bytes) => bytes.len(),
            Arrived::Events(_) => 0,
        };
        let share = size.clamp(INBOUND_FRAME_BYTES, INBOUND_BYTES) as u32;
        match Arc::clone(&room).acquire_many_owned(share).await {
            Ok(share) => arrived.send((arriving, share)).await.is_ok(),
            Err(_) => false,
        }
    };
    let (finish, mut finished) = tokio::sync::oneshot::channel::<()>();

    let writing = {
        let queued = Arc::clone(&queued);
        async move {
            let mut write = async |message: Message| {
                let binary = match &message {
                    Message::Binary(frame) => Some(frame.len()),
                    _ => None,
                };
                sink.send(message).await?;
                if let Some(size) = binary {
                    queued.sent(size);
                }
                Ok::<_, ServerError>(())
            };
            loop {
                tokio::select! {
                    biased;
                    message = sending.recv() => match message {
                        Some(message) => write(message).await?,
                        None => return Ok(()),
                    },
                    _ = &mut finished => {
                        while let Ok(message) = sending.try_recv() {
                            write(message).await?;
                        }
                        return Ok::<_, ServerError>(());
                    }
                }
            }
        }
    };
    let reading = {
        let (outgoing, peer) = (outgoing.clone(), client.peer.clone());
        async move {
            loop {
                let Some(frame) = next_heard(&mut source, heard).await else {
                    return Ok(());
                };
                let sent = match frame? {
                    Message::Binary(bytes) if is_ping(&bytes) => {
                        let others = pong(&peer, &bytes);
                        others.is_empty() || arrive(Arrived::Events(others)).await
                    }
                    Message::Binary(bytes) => arrive(Arrived::Frame(bytes)).await,
                    Message::Ping(payload) => outgoing.send(Message::Pong(payload)).is_ok(),
                    Message::Close(_) => return Ok(()),
                    Message::Text(_) | Message::Pong(_) | Message::Frame(_) => true,
                };
                if !sent {
                    return Ok::<_, ServerError>(());
                }
            }
        }
    };
    let answering = {
        let client = &mut client;
        let queued = Arc::clone(&queued);
        async move {
            // Counts the pushes and frames taken, whose parity says which goes first.
            let mut turn: u64 = 0;
            loop {
                if queued.overflowed() {
                    tracing::warn!("dropping a connection that is not reading what it is sent");
                    return Err(not_reading());
                }
                let roomy = queued.roomy();
                // In a fixed order, so what the client is sent follows only from what happened
                // (projects/be3/guides/test_host.md, The server inside): a sign-out first,
                // then what others did and what it asked, taking turns (`turn`) so a client
                // flooding requests and a stream of pushes each wait behind one of the other,
                // then a late answer, then a ping.
                let pushes_first = turn % 2 == 0;
                let (pushes, arriving) = (&mut client.pushes, &mut arriving);
                let taken = std::future::poll_fn(|context| {
                    in_turn(pushes, arriving, roomy, pushes_first, context).map(|turn| match turn {
                        Turn::Pushed(push) => Next::Pushed(push),
                        Turn::Arrived(arrived) => Next::Arrived(arrived),
                    })
                });
                let next = tokio::select! {
                    biased;
                    _ = session_changes.changed() => Next::SessionChanged,
                    next = taken => next,
                    late = client.lates.recv() => Next::Late(late),
                    () = queued.room.notified() => Next::Room,
                    _ = pings.tick() => Next::Ping,
                };
                match next {
                    Next::SessionChanged => {
                        if client.connection.signed_in().await.is_err() {
                            let _ = outgoing.send(Message::Close(None));
                            return Ok(());
                        }
                    }
                    Next::Pushed(push) => {
                        turn += 1;
                        if client.connection.signed_in().await.is_err() {
                            let _ = outgoing.send(Message::Close(None));
                            return Ok(());
                        }
                        let Some(push) = push else { return Ok(()) };
                        if let Err(error) = client.push(push).await {
                            tracing::warn!(%error, "dropping a connection that is not reading what it is sent");
                            return Err(error);
                        }
                    }
                    Next::Late(late) => {
                        if let Some(late) = late {
                            client.late(late).await;
                        }
                    }
                    Next::Arrived(arrived) => {
                        turn += 1;
                        match arrived {
                            None => return Ok(()),
                            Some((Arrived::Frame(bytes), _share)) => client.receive(&bytes).await?,
                            Some((Arrived::Events(events), _share)) => client.handle(events).await,
                        }
                        if client.connection.closing {
                            let _ = outgoing.send(Message::Close(None));
                            return Ok(());
                        }
                    }
                    Next::Room => {}
                    Next::Ping => {
                        if outgoing.send(Message::Ping(Vec::new())).is_err() {
                            return Ok(());
                        }
                    }
                }
            }
        }
    };
    let served = async {
        tokio::pin!(answering);
        let outcome = tokio::select! {
            biased;
            outcome = &mut answering => outcome,
            outcome = reading => {
                match tokio::time::timeout(DRAIN_TIMEOUT, answering).await {
                    Ok(answered) => outcome.and(answered),
                    Err(_) => outcome,
                }
            }
        };
        let _ = finish.send(());
        outcome
    };
    let (outcome, written) = tokio::join!(served, writing);
    let outcome = outcome.and(written);

    client.close().await;
    outcome
}

#[cfg(test)]
mod tests;

fn bearer(header: Option<&str>) -> Option<String> {
    let (scheme, token) = header?.split_once(' ')?;
    (scheme.eq_ignore_ascii_case("Bearer")
        && !token.is_empty()
        && !token.chars().any(char::is_whitespace))
    .then(|| token.to_owned())
}
