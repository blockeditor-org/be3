use std::fmt;
use std::time::Duration;

use be_wasm_schema::{Decode, Encode, Schema};
use uuid::Uuid;

/// Silence after which a client's connection calls `ping` ahead of anything queued
/// (be-block-client's connection.rs): once it has heard nothing, or sent nothing, for this long.
/// It is a protocol call because a browser cannot send websocket pings; any frame from the server
/// proves it alive.
pub const PING_INTERVAL: Duration = Duration::from_secs(15);
/// How long after a ping is actually written, with nothing heard, before a client's connection
/// closes itself; a write still stuck this long after the ping fell due closes it too. Only an
/// unanswered ping closes it, so a process suspended for longer keeps a live connection when it
/// wakes.
pub const PONG_WAIT: Duration = Duration::from_secs(20);
/// How long a connection may go with nothing read from it or written to it before the server
/// gives up on it (be-server's `IDLE_TIMEOUT`), which writes that it left every session, so a
/// holder that went silent gives up its lease within it. A live client sends something at least
/// every `PING_INTERVAL`, and twice that with the `PONG_WAIT` covers a ping queued behind a write.
/// What the server writes does not count, since a write completes once it fits in a buffer: a
/// client busy reading still pings (it pings once it has sent nothing for `PING_INTERVAL`), and a
/// browser tab the browser throttles in the background, whose own pings may wait, still answers
/// the server's websocket pings with its automatic Pong, which is what keeps it.
pub const CLIENT_SILENCE: Duration =
    Duration::from_secs(2 * PING_INTERVAL.as_secs() + PONG_WAIT.as_secs());

/// What a client asks of the server and what it hears back, over one websocket
/// (projects/be3/guides/blocks/server.md, "Protocol"). A connection starts with the raw `be3 hello`
/// frame (`be_block_protocol::hello`) each way, which signs it in: what the greeting says,
/// `Greeting` from the client and `Welcome` from the server. After that every frame is a
/// be-wasm-ops frame carrying values in be-wasm-schema's format, and each function below is an op
/// whose id is the only correlation.
///
/// Five calls and one stream carry everything: `read`, `unfollow`, `write`, `send` and `events`,
/// beside `ping` and the one-shot browser sign-in. Each names its organization: none for what is
/// the account's own (its links, mailbox, recovery key and storage), else one the account is a
/// member of. No organization is open on a connection: one connection works in any of its account's
/// organizations at once.
///
/// Each query, op and target states once who may make it (`client::rule` in be-server), and the
/// server applies that before handling it. Calls on one connection are taken in the order they were
/// sent, so what a call follows is in place before any call sent after it is answered.
#[be_wasm_ops::interface(package = "be3:server", network)]
pub mod server {
    use crate::{
        DeviceLoginAnswer, DeviceLoginStep, Done, Error, Event, Op, OrganizationId, Page, Query,
        Target, Topic, WriteError,
    };

    pub trait Server {
        /// Answers at once, so a client learns its socket is alive; the server answers it ahead of
        /// anything else it is doing.
        async fn ping();
        /// A browser sign-in's step. Made as a one-shot call, like the read of an invitation: a
        /// connection signs in with its greeting (`Greeting`), before any call.
        async fn device_login(step: DeviceLoginStep) -> Result<DeviceLoginAnswer, Error>;
        /// Answers `query` in `organization`, and with `follow` follows its topic first, so nothing
        /// that changes during the read is missed.
        async fn read(
            organization: Option<OrganizationId>,
            query: Query,
            follow: bool,
        ) -> Result<Page, Error>;
        /// Stops following `topic`; for a session, leaves it.
        async fn unfollow(organization: Option<OrganizationId>, topic: Topic) -> Result<(), Error>;
        /// Applies `ops` in order, in one transaction, and answers what each made.
        async fn write(
            organization: Option<OrganizationId>,
            ops: Vec<Op>,
        ) -> Result<Vec<Done>, WriteError>;
        /// Sends `payload` to `target`.
        async fn send(
            organization: Option<OrganizationId>,
            target: Target,
            payload: Vec<u8>,
        ) -> Result<(), Error>;
        /// Everything the server tells this connection: the trees, sessions and topics it follows,
        /// and its account's other connections' messages. A connection holds one; another replaces
        /// it.
        fn events() -> Stream<Event>;
    }
}

mod account;
mod blocks;
mod contacts;
mod keys;
mod logs;
mod members;
mod notifications;
mod objects;
mod organizations;
mod requests;
mod sessions;
mod types;

pub use account::*;
pub use blocks::*;
pub use contacts::*;
pub use keys::*;
pub use logs::*;
pub use members::*;
pub use notifications::*;
pub use objects::*;
pub use organizations::*;
pub use requests::*;
pub use sessions::*;
pub use types::*;

/// The email an agent account has: none it receives mail at, derived from its id, so its maker
/// names it on the card it keeps for it before the server makes it.
pub fn agent_email(account: Uuid) -> String {
    format!("agent-{}@agents.invalid", account.simple())
}

pub const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;
/// The most blocks one `Query::Blocks` names.
pub const MAX_SUMMARIES_ASKED: usize = 4096;

/// The most blocks of either kind a page of `Query::Tree` answers.
pub const MAX_CHANGES_PER_PAGE: u32 = 500;

/// How long the server remembers that a block left a tree (`ChangedPage::removed`), in
/// milliseconds: a month, after which a device that was away lists each tree again.
pub const DEPARTURES_KEPT: i64 = 30 * 24 * 60 * 60 * 1000;
/// What a frame spends on more than its answer's items: the op's envelope and the lengths and
/// fixed fields around them. An answer sized to fit leaves this much of a frame spare.
pub const FRAME_ENVELOPE_BYTES: usize = 64 * 1024;
/// The blocks one block references, which its server refuses past (`Op::CreateBlock`,
/// `Op::Publish`) and a client before it sends them. A publish adding as many still fits a frame:
/// each is at most 27 bytes (`PlacedReference`). No summary lists them (a reader takes them from
/// the block's content).
pub const MAX_REFERENCES: usize = 250_000;
/// The most bytes `value` takes as an item of an answer's list, its length before it (alone, it
/// has a key as well): what a server measures an answer by so that it fits a frame.
pub fn encoded_len<T: Encode + ?Sized>(value: &T) -> usize {
    be_wasm_schema::encoded_len(value).unwrap_or(usize::MAX)
}
/// The largest object the server stores.
pub const MAX_OBJECT_BYTES: usize = 8 * 1024 * 1024;
/// The most objects one `Op::ReserveUploads` or `Query::DownloadUrls` call names, which keeps its
/// answer well inside a frame.
pub const MAX_OBJECT_URLS: usize = 1024;
/// The largest sealed notification `notify` takes: what an app writes is about 1 KiB, and
/// the push carrying it must stay within the 4 KiB Web Push allows (RFC 8030), encryption
/// included.
pub const MAX_NOTIFICATION_BYTES: usize = 2048;
/// Keys one notification may name (`notify`), and how many the server remembers told per
/// account and block: as many as a device remembers sending (be-block-client
/// `refs/announcements.rs`, `REMEMBERED`). A device telling more at once names the newest.
pub const MAX_TOLD_KEYS: usize = 256;

/// What `notify` names of an announcement's `key` about `block`: a digest, so the server
/// keeps opaque bytes of a fixed size rather than anything a type wrote.
pub fn told_key(block: Uuid, key: &str) -> be_lib_parts::Hash {
    be_lib_parts::Hash::of_parts(&[block.as_bytes(), key.as_bytes()])
}

/// What one push carries to a device, encrypted to it (RFC 8291): the block's organization and
/// id, the account that sent it, which the server vouches for, then the notification sealed
/// under the block's data key. Bytes, so a service worker reads it without a decoder: 16 bytes
/// each of organization, block and sender, then the sealed notification. A device names the
/// sender and the block itself, from its own contacts and graph: the sealed part holds only
/// the text, bound to the organization, block, sender and time it was sent
/// (`be_block_client::Notification`).
#[derive(Clone, Debug, PartialEq, Eq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct PushMessage {
    pub organization: Uuid,
    pub block: Uuid,
    pub sender: Uuid,
    pub sealed: Vec<u8>,
}

impl PushMessage {
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(48 + self.sealed.len());
        bytes.extend_from_slice(self.organization.as_bytes());
        bytes.extend_from_slice(self.block.as_bytes());
        bytes.extend_from_slice(self.sender.as_bytes());
        bytes.extend_from_slice(&self.sealed);
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        Some(Self {
            organization: Uuid::from_slice(bytes.get(..16)?).ok()?,
            block: Uuid::from_slice(bytes.get(16..32)?).ok()?,
            sender: Uuid::from_slice(bytes.get(32..48)?).ok()?,
            sealed: bytes.get(48..)?.to_vec(),
        })
    }
}

impl ObjectChange {
    /// What turns the objects `before` holds into those `after` holds.
    pub fn between(before: &[be_lib_parts::Hash], after: &[be_lib_parts::Hash]) -> Self {
        let had: std::collections::HashSet<_> = before.iter().collect();
        let has: std::collections::HashSet<_> = after.iter().collect();
        let mut seen = std::collections::HashSet::new();
        Self {
            added: after
                .iter()
                .filter(|hash| !had.contains(hash) && seen.insert(**hash))
                .copied()
                .collect(),
            removed: before
                .iter()
                .filter(|hash| !has.contains(hash) && seen.insert(**hash))
                .copied()
                .collect(),
        }
    }

    /// `before` without what was removed, then what was added, each object once. Removing an
    /// object `before` lacks or adding one it has changes nothing.
    pub fn apply(&self, before: &[be_lib_parts::Hash]) -> Vec<be_lib_parts::Hash> {
        let removed: std::collections::HashSet<_> = self.removed.iter().collect();
        let mut seen = std::collections::HashSet::new();
        before
            .iter()
            .filter(|hash| !removed.contains(hash))
            .chain(&self.added)
            .filter(|hash| seen.insert(**hash))
            .copied()
            .collect()
    }
}

impl ReferenceChange {
    /// What turns the references `before` into `after`: those that keep their order (the
    /// longest run of `before` that `after` keeps in order) stay, every other one in `before`
    /// is removed and every other one in `after` is added at its index.
    pub fn between(before: &[Uuid], after: &[Uuid]) -> Self {
        let position: std::collections::HashMap<Uuid, usize> = before
            .iter()
            .enumerate()
            .rev()
            .map(|(index, reference)| (*reference, index))
            .collect();
        let shared: Vec<(usize, usize)> = after
            .iter()
            .enumerate()
            .filter_map(|(index, reference)| Some((index, *position.get(reference)?)))
            .collect();
        let kept: std::collections::HashSet<Uuid> = longest_increasing(&shared)
            .into_iter()
            .map(|index| after[index])
            .collect();
        let mut seen = std::collections::HashSet::new();
        Self {
            removed: before
                .iter()
                .filter(|reference| !kept.contains(reference) && seen.insert(**reference))
                .copied()
                .collect(),
            added: after
                .iter()
                .enumerate()
                .filter(|(_, reference)| !kept.contains(reference))
                .map(|(index, block)| PlacedReference {
                    index: u32::try_from(index).unwrap_or(u32::MAX),
                    block: *block,
                })
                .collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.removed.is_empty() && self.added.is_empty()
    }

    /// `before` without what was removed, with each added reference put in at its index (or at
    /// the end, past it), in one pass. An added reference `before` already holds moves to its
    /// index, since a client diffs against its own view of the list, which may already hold it;
    /// removing one `before` lacks changes nothing. A change `between` never makes, naming an
    /// added reference twice or with indices that do not increase, is none, and a server
    /// refuses it.
    pub fn apply(&self, before: &[Uuid]) -> Option<Vec<Uuid>> {
        let mut added = std::collections::HashSet::with_capacity(self.added.len());
        let canonical = self.added.iter().all(|placed| added.insert(placed.block))
            && self
                .added
                .windows(2)
                .all(|pair| pair[0].index < pair[1].index);
        if !canonical {
            return None;
        }
        let gone: std::collections::HashSet<&Uuid> = self.removed.iter().chain(&added).collect();
        let mut kept = before
            .iter()
            .filter(|reference| !gone.contains(reference))
            .copied();
        let mut merged = Vec::with_capacity(before.len() + self.added.len());
        for placed in &self.added {
            let index = usize::try_from(placed.index).unwrap_or(usize::MAX);
            while merged.len() < index
                && let Some(reference) = kept.next()
            {
                merged.push(reference);
            }
            merged.push(placed.block);
        }
        merged.extend(kept);
        Some(merged)
    }
}

/// The first items of the longest run of `pairs` whose second items increase, where each
/// pair is (an index in a new list, its position in an old one) and the pairs come in new
/// order.
fn longest_increasing(pairs: &[(usize, usize)]) -> Vec<usize> {
    let mut tails: Vec<usize> = Vec::new();
    let mut before = vec![None; pairs.len()];
    for (at, (_, old)) in pairs.iter().enumerate() {
        let length = tails.partition_point(|tail| pairs[*tail].1 < *old);
        if length > 0 {
            before[at] = Some(tails[length - 1]);
        }
        match tails.get_mut(length) {
            Some(tail) => *tail = at,
            None => tails.push(at),
        }
    }
    let mut run = Vec::with_capacity(tails.len());
    let mut at = tails.last().copied();
    while let Some(index) = at {
        run.push(pairs[index].0);
        at = before[index];
    }
    run.reverse();
    run
}

impl OrganizationRole {
    pub fn label(self) -> &'static str {
        match self {
            Self::Administrator => "Administrator",
            Self::Editor => "Editor",
            Self::Guest => "Guest",
        }
    }
}

/// Whether `key` names the scope key of an owner-only block. Its maker gives it a version-8 id
/// (`owner_only_key_id`), and the id is bound into every seal of the key, so a server cannot
/// pass the key off as an ordinary one to be escrowed, nor an ordinary key off as this.
pub fn owner_only_key(key: Uuid) -> bool {
    key.get_version_num() == 8
}

/// A fresh id for an owner-only block's scope key (`owner_only_key`).
pub fn owner_only_key_id() -> Uuid {
    uuid::Builder::from_custom_bytes(*Uuid::new_v4().as_bytes()).into_uuid()
}

impl Op {
    /// The signed access log records (`be_block_keys::Entry`) the op appends to the logs they
    /// name. Every op that may append a lowering carries it here: a client marks each as
    /// perhaps appended before it sends the op, and the server answers an op whose records it
    /// holds already as done, so an op sent again after its answer was lost lands once.
    pub fn log_records(&self) -> Vec<&Vec<u8>> {
        match self {
            Op::AppendLog(LogRecord::Grant { signed, .. })
            | Op::AppendLog(LogRecord::Role { signed, .. })
            | Op::DeleteLink { signed, .. } => signed.iter().collect(),
            Op::AppendLog(LogRecord::Ban { signed, .. })
            | Op::AppendLog(LogRecord::Owner { signed, .. })
            | Op::RevokeShareLink { signed, .. } => vec![signed],
            Op::AppendLog(LogRecord::Member {
                signed,
                revocations,
            }) => std::iter::once(signed).chain(revocations).collect(),
            Op::DeleteAgent {
                signed,
                revocations,
                ..
            } => signed.iter().chain(revocations).collect(),
            Op::RemoveContact { revocations, .. } => revocations.iter().collect(),
            _ => Vec::new(),
        }
    }

    /// `log_records`, to sign again (`be_block_keys::Entry::committing`).
    pub fn log_records_mut(&mut self) -> Vec<&mut Vec<u8>> {
        match self {
            Op::AppendLog(LogRecord::Grant { signed, .. })
            | Op::AppendLog(LogRecord::Role { signed, .. })
            | Op::DeleteLink { signed, .. } => signed.iter_mut().collect(),
            Op::AppendLog(LogRecord::Ban { signed, .. })
            | Op::AppendLog(LogRecord::Owner { signed, .. })
            | Op::RevokeShareLink { signed, .. } => vec![signed],
            Op::AppendLog(LogRecord::Member {
                signed,
                revocations,
            }) => std::iter::once(signed).chain(revocations).collect(),
            Op::DeleteAgent {
                signed,
                revocations,
                ..
            } => signed.iter_mut().chain(revocations).collect(),
            Op::RemoveContact { revocations, .. } => revocations.iter_mut().collect(),
            _ => Vec::new(),
        }
    }
}

impl BlockSummary {
    pub fn no_access(id: Uuid, content_type: Uuid, access: be_block_graph::Access) -> Self {
        Self {
            id,
            content_type,
            access,
            author: None,
            parent: None,
            head: None,
            metadata: Vec::new(),
            version: None,
            key: None,
            scope: None,
            changed: 0,
            entry: None,
            held: true,
            unplaced: None,
            opens_inside: false,
            sets_access: false,
            size: 0,
            tree_size: 0,
            owner_only: false,
        }
    }
}

/// An organization's escrow key at `epoch`, made by the administrator `maker` under the
/// organization log's `head`, whose identity key signs both chained to the epoch before
/// (`EscrowKey::chained`): a device takes it only from an administrator its checked organization
/// log names, once that log reaches `head`. Clients seal its bytes too (`encode`: a pinned escrow
/// key, an invitation's or a link's).
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct EscrowKey {
    pub id: Uuid,
    pub epoch: u64,
    pub public: [u8; 32],
    /// The head of the organization's access log it was made under (projects/be3/guides/blocks/keys.md,
    /// "Epochs name their heads"): a device takes it, and seals it, only once it holds the log that
    /// far.
    pub head: [u8; 32],
    /// The administrator who made it, whose identity key signs `chained`.
    pub maker: Uuid,
    pub signature: Vec<u8>,
}

impl EscrowKey {
    pub fn encode(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).expect("an escrow key always encodes")
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        be_wasm_schema::decode(bytes).ok()
    }

    /// What its maker signs (`RecoverySecret::sign_escrow`, which adds the domain): the key and
    /// the log head it was made under, chained to the epoch before (`previous`, nil for the
    /// first).
    pub fn chained(&self, organization: Uuid, previous: Uuid) -> Vec<u8> {
        [
            organization.as_bytes().as_slice(),
            self.maker.as_bytes(),
            previous.as_bytes(),
            self.id.as_bytes(),
            &self.epoch.to_be_bytes(),
            &self.public,
            &self.head,
        ]
        .concat()
    }
}

impl KeySet {
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty() && self.wrapped.is_empty()
    }

    pub fn extend(&mut self, other: KeySet) {
        self.keys.extend(other.keys);
        self.wrapped.extend(other.wrapped);
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl Error {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the server refused ({}): {}",
            self.code, self.message
        )
    }
}

impl std::error::Error for Error {}

const HELLO: &[u8] = b"be3 hello\n";

/// What a client's greeting says after its build: the token it signs in with. None signs in
/// with the request's Authorization header instead (`be` behind a proxy that injects it), and
/// is what a one-shot call, which signs nothing in, says.
#[derive(Clone, Debug, Default, Schema)]
#[schema(unfrozen)]
pub struct Greeting {
    pub token: Option<Secret>,
}

/// What signs in whoever holds it: a token, or a browser sign-in's secret. Its `Debug` leaves it
/// out, so no log ever holds it.
#[derive(Clone, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Secret(pub String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Secret(..)")
    }
}

/// What the server's greeting says after its build to a connection of the same build: who
/// the greeting signed it in as, or why it did not, the connection then closed before any call.
/// A one-shot call's answer says nothing (`()`).
pub type Welcome = Result<Authenticated, Error>;

/// A greeting: `HELLO`, the build, then, past a zero byte, what it says. Only the build is
/// read before both ends know they are of one build, so what follows it may change freely.
pub fn hello(build: &str, said: &impl Encode) -> Vec<u8> {
    let mut frame = [HELLO, build.as_bytes(), &[0]].concat();
    frame.extend(be_wasm_schema::encode(said).unwrap_or_default());
    frame
}

/// A greeting's build, and what it says, to decode with `Hello::said` once the build is
/// known to be ours.
pub struct Hello<'a> {
    pub build: String,
    said: &'a [u8],
}

impl Hello<'_> {
    pub fn said<T: for<'b> Decode<'b>>(&self) -> Option<T> {
        be_wasm_schema::decode(self.said).ok()
    }
}

pub fn read_hello(frame: &[u8]) -> Option<Hello<'_>> {
    let rest = frame.strip_prefix(HELLO)?;
    let (build, said) = match rest.iter().position(|byte| *byte == 0) {
        Some(at) => (&rest[..at], &rest[at + 1..]),
        None => (rest, &[][..]),
    };
    Some(Hello {
        build: String::from_utf8(build.to_vec()).ok()?,
        said,
    })
}

/// The sealed payload one entry of a block's signed log carries at most, which the server
/// refuses past and a device before it keeps the entry.
pub const MAX_LOG_ENTRY_BYTES: usize = 64 * 1024;

/// The logs one `Query::LogRedactions` asks of at most, which the server refuses past.
pub const MAX_LOG_REDACTIONS_ASKED: usize = 256;

/// What an entry's author signs (`sign_authored`, which binds it to its block): the entry's id
/// and `said`, the hash of a byte that says it wrote this rather than imported it, a random salt
/// sealed with the payload, then the payload as the app wrote it framed by the app's id
/// (`be_block_client::Said::hash`), not the sealed bytes: so it
/// verifies wherever its plaintext and salt go (an export), only in the app that wrote it, and
/// the server can neither move it to another id nor replay it under a new one (an id the log
/// holds is answered, not appended again). The salt keeps a signature from confirming a guessed
/// payload to anyone without the block's key, the server included, before or after the entry
/// is redacted. The leaf commits to the sealed bytes, so who wrote a redacted entry is still the
/// log's word.
pub fn log_signed(id: Uuid, said: be_lib_parts::Hash) -> Vec<u8> {
    let mut signed = Vec::with_capacity(LOG_SIGNED_DOMAIN.len() + 16 + 32);
    signed.extend_from_slice(LOG_SIGNED_DOMAIN);
    signed.extend_from_slice(id.as_bytes());
    signed.extend_from_slice(said.as_bytes());
    signed
}

const LOG_SIGNED_DOMAIN: &[u8] = b"be3.log.entry\0";

impl LogEntry {
    /// The entry's leaf in its log's Merkle tree (`be_block_keys::merkle::leaf_hash` of): its
    /// place, arrival, author, id, payload hash and signature, everything the server fixes or
    /// the author signed, and not the payload itself, so a redacted entry still verifies.
    pub fn leaf(&self) -> [u8; 32] {
        let mut data = Vec::with_capacity(8 + 8 + 16 + 16 + 32 + self.signature.len());
        data.extend_from_slice(&self.seq.to_be_bytes());
        data.extend_from_slice(&self.arrival.to_be_bytes());
        data.extend_from_slice(self.author.as_bytes());
        data.extend_from_slice(self.id.as_bytes());
        data.extend_from_slice(self.payload_hash.as_bytes());
        data.extend_from_slice(&self.signature);
        // RFC 6962's leaf hash, `be_block_keys::merkle::leaf_hash`, which this crate does not
        // depend on so that apps' wasm need not build the key crate.
        *be_lib_parts::Hash::of_parts(&[&[0], &data]).as_bytes()
    }
}

/// The case of `Page` a query is answered with, so a read names what it expects.
pub trait FromPage: Sized {
    fn from_page(page: Page) -> Option<Self>;
}

/// The case of `Done` an op is answered with.
pub trait FromDone: Sized {
    fn from_done(done: Done) -> Option<Self>;
}

macro_rules! answers {
    ($trait:ident, $method:ident, $from:ident { $($case:ident => $ty:ty,)* }) => {
        $(impl $trait for $ty {
            fn $method(answer: $from) -> Option<Self> {
                match answer {
                    $from::$case(value) => Some(value),
                    _ => None,
                }
            }
        })*
    };
}

answers!(FromPage, from_page, Page {
    Summaries => Vec<Option<BlockSummary>>,
    Contents => Contents,
    Listed => Listed,
    Tree => ChangedPage,
    History => HistoryPage,
    Log => AccessLogPage,
    BlockLog => LogPage,
    LogRedactions => Vec<LogRedactions>,
    Access => AccessList,
    Names => Vec<AccountName>,
    OwnerOffers => Vec<OwnerOffer>,
    Keys => KeyPage,
    KeyWork => KeyWork,
    Revocations => Vec<Revocation>,
    Below => Vec<Below>,
    RecoveryKey => RecoveryKey,
    SigningKeys => Vec<SigningKey>,
    Members => Vec<Member>,
    Organizations => Vec<Organization>,
    Invitations => Vec<InvitationRow>,
    Storage => AccountStorage,
    Mailbox => Vec<Message>,
    Link => Link,
    Invitation => InvitationPreview,
    ShareLink => ShareLink,
    ShareLinks => Vec<ShareLinkRow>,
    DownloadUrls => Vec<Option<String>>,
    ServerInfo => ServerInfo,
    Mutes => Vec<BlockMute>,
    Session => JoinedSession,
});

answers!(FromDone, from_done, Done {
    Block => BlockSummary,
    Published => PublishOutcome,
    Uploads => Vec<Option<UploadUrl>>,
    Organization => Organization,
    Agent => CreatedAgent,
    Token => Secret,
    Logged => Vec<Logged>,
});

/// What a `publish` with no commit answers: the block as it is now, or, when its head was not
/// the one expected, that head, as a stale publish with a commit is rejected.
#[derive(Clone, Debug, PartialEq)]
pub enum Described {
    Block(BlockSummary),
    Rejected(Option<be_block_commit::CommitId>),
}

impl FromDone for Described {
    fn from_done(done: Done) -> Option<Self> {
        match done {
            Done::Block(summary) => Some(Self::Block(summary)),
            Done::Published(PublishOutcome::Rejected(head)) => Some(Self::Rejected(head)),
            _ => None,
        }
    }
}

impl FromDone for () {
    fn from_done(done: Done) -> Option<Self> {
        matches!(done, Done::Nothing).then_some(())
    }
}

fn unexpected() -> Error {
    Error::new(
        ErrorCode::InvalidRequest,
        "the server answered with another case than the call asked for",
    )
}

/// Reads `query` in `organization` (`server::Server::read`), as the page case `T` it is answered
/// with. The call starts now, so calls made one after another reach the server in that order.
pub fn read<T: FromPage + Send, C: be_wasm_ops::net::Caller + Clone>(
    caller: &C,
    organization: Option<Uuid>,
    query: Query,
) -> impl Future<Output = Result<Result<T, Error>, be_wasm_ops::OpError>> + Send + 'static + use<T, C>
{
    answered(server::client::read(caller, organization, query, false))
}

/// Reads `query` as `read` does, and with `follow` follows its topic first
/// (`server::Server::read`): what changes after it arrives as `server::Server::events`.
pub fn ask<T: FromPage + Send, C: be_wasm_ops::net::Caller + Clone>(
    caller: &C,
    organization: Option<Uuid>,
    query: Query,
    follow: bool,
) -> impl Future<Output = Result<Result<T, Error>, be_wasm_ops::OpError>> + Send + 'static + use<T, C>
{
    answered(server::client::read(caller, organization, query, follow))
}

// Not an `async fn`: the future it returns must be `'static` whatever `T` borrows, which an
// `async fn`'s does not promise (clippy's manual_async_fn would drop the bound).
#[allow(clippy::manual_async_fn)]
fn answered<T: FromPage + Send>(
    pending: impl Future<Output = Result<Result<Page, Error>, be_wasm_ops::OpError>> + Send + 'static,
) -> impl Future<Output = Result<Result<T, Error>, be_wasm_ops::OpError>> + Send + 'static {
    async move {
        Ok(pending
            .await?
            .and_then(|page| T::from_page(page).ok_or_else(unexpected)))
    }
}

/// Writes one op in `organization` (`server::Server::write`), answered as the case `T` it makes.
pub fn write<T: FromDone + Send, C: be_wasm_ops::net::Caller + Clone>(
    caller: &C,
    organization: Option<Uuid>,
    op: Op,
) -> impl Future<Output = Result<Result<T, Error>, be_wasm_ops::OpError>> + Send + 'static + use<T, C>
{
    write_all(caller, organization, vec![op])
}

/// Writes `ops` in `organization` in one write (`server::Server::write`), applied whole or not at
/// all, answered as the case `T` the first makes; what the others make is dropped. A refusal is the
/// refused op's error, whichever op it was.
pub fn write_all<T: FromDone + Send, C: be_wasm_ops::net::Caller + Clone>(
    caller: &C,
    organization: Option<Uuid>,
    ops: Vec<Op>,
) -> impl Future<Output = Result<Result<T, Error>, be_wasm_ops::OpError>> + Send + 'static + use<T, C>
{
    let count = ops.len();
    let pending = server::client::write(caller, organization, ops);
    async move {
        Ok(pending
            .await?
            .map_err(|refused| refused.error)
            .and_then(
                |done| match (done.len() == count, done.into_iter().next()) {
                    (true, Some(done)) => T::from_done(done).ok_or_else(unexpected),
                    _ => Err(unexpected()),
                },
            ))
    }
}

impl fmt::Display for WriteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "op {} of the write: {}", self.index, self.error)
    }
}

impl std::error::Error for WriteError {}

#[cfg(test)]
mod tests;
