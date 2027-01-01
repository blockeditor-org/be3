use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, Mutex},
};

use be_block::OrganizationPolicies;
use be_block_commit::{Commit, CommitId, now_milliseconds};
use be_block_content::{BlockContent, BlockMetadata, Entries, Misread, Root, derived_metadata};
use be_block_graph::{Access, BlockParent};
use be_block_keys::{RecoveryPublic, RecoverySecret};
use be_block_protocol::{
    AccessList, BlockSummary, ChangeCursor, ChangedPage, ClientId, ErrorCode, EscrowKey,
    HistoryEntry, JournalBase, JournalSeal, KeyKind, KeySet, Listing, ObjectChange,
    OrganizationKind, OrganizationRole, PublishOutcome, ReferenceChange, ServerAccount, WrappedBy,
};
use be_block_store::{
    CommitStore, Descent, DescentWalk, Keyring, MergeBase, MergeBaseWalk, ObjectStore, StoreError,
    Vault,
};
use be_lib_parts::{ChunkerConfig, Hash, LoadedPart, Manifest, Part, Stored};
use be_wasm_schema::Unknown;
use uuid::Uuid;

use crate::{
    ClientError,
    connection::{Answer, Connection, Credentials},
    keys::KeyBook,
    refs::{
        Creation, InJournals, ListedBlock, Pending, Refs, RefsDb, Scope, SentLowering, Session,
    },
};

/// Where the creations and moves the server took stood when a listing was asked for
/// (`Peer::sent_since`): those it took after are laid over its answer (`Peer::with_outbox`).
#[derive(Clone, Copy, Debug)]
pub struct SentSince(u64);

/// The creations and moves the drain sent and the server took, with where each put its block,
/// numbered in the order it took them: the last `TAKEN_KEPT` of them, which listings out longer than that many writes no
/// longer see laid over (their answers then stand as the server gave them).
#[derive(Default)]
struct Taken {
    next: u64,
    recent: std::collections::VecDeque<(u64, Uuid, Option<BlockParent>)>,
    /// The blocks the server never had that were discarded, each numbered with the rest
    /// (`Peer::discarded_since`).
    discarded: HashMap<Uuid, u64>,
}

const TAKEN_KEPT: usize = 256;

/// A listing's blocks, and the organization's change sequence the server read them at: a block
/// that changes after it does so at a larger `changed`.
#[derive(Clone, Debug, Default)]
pub struct Listed {
    pub sequence: u64,
    pub blocks: Vec<BlockSummary>,
    /// Why a block that belongs in it is not, if what this device alone keeps of one does not read.
    pub lacks: Option<Misread>,
}

/// A block as `Peer::read_contents` read it.
#[derive(Debug)]
pub struct BlockRead {
    pub summary: BlockSummary,
    /// The content of the summary's head.
    pub stored: Option<Stored>,
    /// What the block's session sequenced past its base, opened, or why it does not open: the
    /// block then holds edits `stored` lacks. None when it has nothing.
    pub journal: Result<Option<be_block_protocol::Journal>, ClientError>,
}

const CARRIED_BYTES: usize = be_block_protocol::MAX_FRAME_BYTES / 2;
/// How many blocks one `ReadContents` asks for; the server may answer fewer, as many as fit
/// its answer, and the rest are asked for again. Tests read across several such calls with a
/// few blocks each, rather than making hundreds of blocks to cross one.
pub(crate) const CONTENTS_BLOCKS: usize = if cfg!(test) { 8 } else { 256 };

pub mod account_block;
mod authorship;
pub mod carry;
pub mod forks;
pub mod former;
mod gather;
pub mod hosted;
mod import;
pub(crate) mod journal;
pub use journal::Submitted;
pub mod log;
mod notifications;
mod offline;
pub(crate) use offline::lost_access;
mod prefixes;
mod reseal;
mod rotation;
mod transfers;
mod update;

pub use notifications::{
    MAX_NOTIFICATION_AGE_MILLISECONDS, MAX_NOTIFICATION_TEXT, Notification, OpenedNotification,
};

pub use authorship::entry_statement;
pub use import::Imported;
pub use prefixes::Registry;
pub use rotation::PendingRotation;
#[cfg(test)]
pub(crate) use update::backoff;
pub use update::{NewContent, UPDATE_ATTEMPTS};

/// Follows `query`'s topic, answering whether the server took it.
fn followed<T: be_block_protocol::FromPage + Send + 'static>(
    connection: &Arc<Connection>,
    organization: Option<Uuid>,
    query: be_block_protocol::Query,
) -> std::pin::Pin<Box<dyn Future<Output = bool> + Send>> {
    let asked = be_block_protocol::ask::<T, _>(connection, organization, query, true);
    Box::pin(async move { matches!(asked.await, Ok(Ok(_))) })
}

pub struct PeerConfig {
    pub url: String,
    pub identity: RecoverySecret,
    pub credentials: Credentials,
    pub organization: Option<Uuid>,
    pub organization_name: String,
    pub chunker: ChunkerConfig,
    pub refs: RefsDb,
    /// What makes its connections' streams, and those of its objects' transfers, in place of a
    /// socket to `url`'s host: a server in process, over streams in memory
    /// (`Connection::connect_dialed`).
    #[cfg(not(target_arch = "wasm32"))]
    pub dial: Option<be_lib_net::Dial>,
}

impl PeerConfig {
    pub fn new(url: impl Into<String>, identity: RecoverySecret, credentials: Credentials) -> Self {
        Self {
            url: url.into(),
            identity,
            credentials,
            organization: None,
            organization_name: "Organization".into(),
            chunker: ChunkerConfig::DEFAULT,
            refs: RefsDb::memory(),
            #[cfg(not(target_arch = "wasm32"))]
            dial: None,
        }
    }

    /// Has its connections dialed by `dial` (`PeerConfig::dial`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn dialing(mut self, dial: be_lib_net::Dial) -> Self {
        self.dial = Some(dial);
        self
    }

    pub fn refs(mut self, refs: RefsDb) -> Self {
        self.refs = refs;
        self
    }

    pub fn organization(mut self, organization: Option<Uuid>) -> Self {
        self.organization = organization;
        self
    }

    pub fn chunker(mut self, chunker: ChunkerConfig) -> Self {
        self.chunker = chunker;
        self
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Saved {
    /// The write changed nothing: the block stays at this head.
    Unchanged(CommitId),
    /// The server took the commit: its head.
    Published(CommitId),
    /// Sealed and kept in the outbox, which sends it later (`Peer::drain`): the server does not
    /// have it yet.
    Kept(CommitId),
    Rejected {
        head: Option<CommitId>,
    },
}

impl Saved {
    /// The head the write left the block at on this device, unless it was rejected.
    pub fn published(self) -> Option<CommitId> {
        match self {
            Self::Unchanged(head) | Self::Published(head) | Self::Kept(head) => Some(head),
            Self::Rejected { .. } => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Sealed {
    Unchanged(CommitId),
    Sealed(CommitId),
}

enum Content<'a> {
    Encoded(Uuid, Part<'a>),
    Written(Manifest),
}

pub struct Write<'a> {
    content: Content<'a>,
    references: Vec<Uuid>,
    derived: Entries,
    defined: Option<Entries>,
    expected: Option<CommitId>,
    merging: Option<(Option<CommitId>, CommitId)>,
    bookmark: Option<String>,
    sealed_through: Option<be_block_commit::SealedThrough>,
    unanswered: Option<be_block_commit::Unanswered>,
    journal: Option<SealsJournal>,
    /// A seal of the session this write merges in, made on a commit it goes over
    /// (`Write::trims_journal_to`).
    trims: Option<JournalSeal>,
    journaled: bool,
    whole: bool,
}

/// A seal of a block's live session, as a write carries it (`Write::seals_journal`): the build
/// that sealed it, the run of the order (`JournalSeal::run`), the last sequence number it holds
/// and the session state as of it.
#[derive(Clone, Debug)]
pub struct SealsJournal {
    pub tag: Hash,
    pub run: be_block_commit::Run,
    /// The commit the journal starts from, when it is one this write goes over rather than the
    /// one it makes: a merge made offline holds entries this device numbered itself, and the
    /// server's order numbers others there.
    pub commit: Option<CommitId>,
    pub through: u64,
    pub state: Vec<u8>,
    /// The objects of the parts `state` names, which the server keeps while the journal's base
    /// names them (`JournalBase::parts`).
    pub parts: Vec<Hash>,
}

impl<'a> Write<'a> {
    /// The head it goes on.
    pub fn expected(&self) -> Option<CommitId> {
        self.expected
    }

    /// Content's stored form, as bytes or as `BlockContent::parts`.
    pub fn encoded(
        content_type: Uuid,
        parts: impl Into<Part<'a>>,
        expected: Option<CommitId>,
    ) -> Self {
        Self::of(Content::Encoded(content_type, parts.into()), expected)
    }

    pub fn written(manifest: Manifest, expected: Option<CommitId>) -> Self {
        Self::of(Content::Written(manifest), expected)
    }

    fn of(content: Content<'a>, expected: Option<CommitId>) -> Self {
        Self {
            content,
            references: Vec::new(),
            derived: Entries::default(),
            defined: None,
            expected,
            merging: None,
            bookmark: None,
            sealed_through: None,
            unanswered: None,
            journal: None,
            trims: None,
            journaled: false,
            whole: false,
        }
    }

    pub fn described(mut self, references: Vec<Uuid>, derived: Entries) -> Self {
        self.references = references;
        self.derived = derived;
        self
    }

    pub fn defined(mut self, defined: Entries) -> Self {
        self.defined = Some(defined);
        self
    }

    /// Merges `ours` in, which went from `base`. Where `base` is the head it goes on, there is
    /// nothing to merge: it only keeps `ours` in history, and is kept itself for that (pinned).
    pub fn merging(mut self, base: Option<CommitId>, ours: CommitId) -> Self {
        self.merging = Some((base, ours));
        self
    }

    pub fn bookmark(mut self, label: &str) -> Self {
        self.bookmark = Some(label.to_owned());
        self
    }

    /// The commit holds its session through a sequence of a generation
    /// (`Commit::sealed_through`).
    pub fn sealed_through(mut self, sealed: Option<be_block_commit::SealedThrough>) -> Self {
        self.sealed_through = sealed;
        self
    }

    /// The commit holds edits the server was sent and never answered (`Commit::unanswered`).
    pub fn unanswered(mut self, unanswered: Option<be_block_commit::Unanswered>) -> Self {
        self.unanswered = unanswered;
        self
    }

    /// The commit seals its block's live session: the server's journal starts from it only if
    /// it wins the head (`publish`'s `journal`). None for a seal made outside the server's
    /// session.
    pub fn seals_journal(mut self, journal: Option<SealsJournal>) -> Self {
        self.journal = journal;
        self
    }

    /// The commit merges in `seal`'s commit, a seal of the block's live session that never won
    /// the head (the drain found it diverged): as this commit wins the head, the server's
    /// journal starts from that seal, its parent, so the entries the seal holds, which this
    /// commit holds too, are not left in the journal to be applied again under it.
    pub fn trims_journal_to(mut self, seal: Option<JournalSeal>) -> Self {
        self.trims = seal;
        self
    }

    /// Every edit the commit holds past the one it goes on is in the server's journal, or in a
    /// commit it goes on or brings in (`InJournals::journaled`).
    pub fn journaled(mut self, journaled: bool) -> Self {
        self.journaled = journaled;
        self
    }

    /// The server is told all the commit holds and references rather than what changed since the
    /// commit it goes on, whose content is not read (`Peer::reset`).
    fn whole(mut self, whole: bool) -> Self {
        self.whole = whole;
        self
    }
}

/// What the server refused of a block and is let go of: the block is as the server has it again.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Restored {
    /// Its place, the one asked for being `refused`.
    Place {
        refused: BlockParent,
    },
    Definition,
    /// What goes beside its content (objects held for it, an entry of its log).
    Dropped,
}

/// What kept something from being sent, which two are the same of only as one.
#[derive(Clone, Debug)]
pub struct Failure(std::sync::Arc<ClientError>);

impl From<ClientError> for Failure {
    fn from(error: ClientError) -> Self {
        Self(std::sync::Arc::new(error))
    }
}

impl std::ops::Deref for Failure {
    type Target = ClientError;

    fn deref(&self) -> &ClientError {
        &self.0
    }
}

impl PartialEq for Failure {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Failure {}

/// `Diverged` stays in the outbox for the replica host to merge. `Refused` drops a move or
/// define or what goes beside content (`Restored`), and keeps a create or publish with the rest of
/// that block waiting for the next drain; `Failed` is kept likewise.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Drained {
    Created {
        block: Uuid,
    },
    Published {
        block: Uuid,
        head: CommitId,
    },
    Diverged {
        block: Uuid,
        local: CommitId,
        remote: Option<CommitId>,
    },
    Unsent {
        block: Uuid,
    },
    Moved {
        block: Uuid,
        /// Where it was before.
        from: Option<BlockParent>,
    },
    Defined {
        block: Uuid,
    },
    /// Objects held for the block offline were uploaded and held.
    Held {
        block: Uuid,
    },
    /// The server took an entry this device appended to the block's signed log
    /// (`Peer::append`): its place and when it arrived.
    Appended {
        block: Uuid,
        id: Uuid,
        seq: u64,
        arrival: i64,
    },
    /// The server refused an entry for the block's signed log: it is not sent again, and is
    /// kept, with why, until let go (`Peer::refused_entries`).
    NotAppended {
        block: Uuid,
        id: Uuid,
        code: ErrorCode,
    },
    /// The server refused a change: one let go of (`restored`), or, with none, one that waits for
    /// the next drain.
    Refused {
        block: Uuid,
        code: ErrorCode,
        restored: Option<Restored>,
    },
    /// The server refused to make the block, or one it was made under, or what was sealed of
    /// it offline is under a key its log shows outdated and could not be sealed again
    /// (`Resealed`): what this device made of it is set aside among the unsent
    /// (`UnsentBlock::refused`).
    SetAside {
        block: Uuid,
        why: crate::refs::Aside,
    },
    /// The server will never take a seal of its own order: it is dropped, as the server's journal
    /// holds its edits, and a replica that opens on that seals again once they may pass. Or it has
    /// what another device wrote over a head that did not open: the blank this one wrote over it is
    /// dropped (`Aside::Uncombined`).
    TakenBack {
        block: Uuid,
        why: crate::refs::Aside,
    },
    /// What this device sealed of the block offline was sealed again, in its place in the
    /// outbox (`Peer::resealed_as` names what it replaced), and sent on: under a new epoch, as
    /// it was under a key its log shows outdated and this account may still write it, or with
    /// times the server takes, as it was stamped by a clock running fast (`Peer::restamp`).
    Resealed {
        block: Uuid,
    },
    Failed {
        block: Uuid,
        why: Failure,
    },
    /// Something kept of the block does not read, so nothing of it is sent by this build. What
    /// waits of it that is damaged is let go of as the person says (`Unsendable::Damaged`).
    Unread {
        block: Uuid,
        why: Misread,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Reconciled {
    Done,
    Merge {
        base: Option<CommitId>,
        /// The entries both sides count that `base` lacks, which it stands with replayed on it
        /// (`MergeBase::Replayed`).
        shared: Option<be_block_store::SharedEntries>,
        ours: CommitId,
        theirs: CommitId,
    },
    /// What the base held cannot be told, and would count twice: nothing is merged.
    Uncombined,
}

/// How a lowering this device made ended, once its write's answer was lost and a read settled
/// it (`Peer::take_lowerings`), by a log it lowered someone in: a block's, or the
/// organization's under its id.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Lowering {
    /// It went through after all: the write landed, or sent again, it did.
    WentThrough(Uuid),
    /// It did not go through: by the time a read showed it missing, who may open the log had
    /// changed, so it no longer followed it, or the server refused it sent again. Whom it
    /// lowered keeps what they had; the person makes the change again.
    DidNotGoThrough(Uuid),
}

/// Keys arrived: what was found missing is asked for again, and a search under way as they
/// did asks once more (`Peer::arrivals`).
fn keys_arrived(tried: &Mutex<HashSet<Uuid>>, arrived: &std::sync::atomic::AtomicU64) {
    tried.lock().unwrap().clear();
    arrived.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}

/// How many blocks' histories a peer keeps listed to ask what changed of (`Peer::history`).
const LISTED_HISTORIES: usize = 16;

/// The histories a peer listed from the server (`Peer::history`), each with the cursor it was
/// read at and when it was last listed, by a count each listing raises.
#[derive(Default)]
struct ListedHistories {
    blocks: HashMap<Uuid, ListedHistory>,
    listings: u64,
}

struct ListedHistory {
    cursor: Vec<u8>,
    entries: Vec<HistoryEntry>,
    used: u64,
}

impl ListedHistories {
    /// Keeps `entries` as `block`'s history read at `cursor`, letting go of the least recently
    /// listed block past `LISTED_HISTORIES`.
    fn keep(&mut self, block: Uuid, cursor: Vec<u8>, entries: Vec<HistoryEntry>) {
        self.listings += 1;
        if !self.blocks.contains_key(&block)
            && self.blocks.len() >= LISTED_HISTORIES
            && let Some(least) = self
                .blocks
                .iter()
                .min_by_key(|(_, listed)| listed.used)
                .map(|(block, _)| *block)
        {
            self.blocks.remove(&least);
        }
        self.blocks.insert(
            block,
            ListedHistory {
                cursor,
                entries,
                used: self.listings,
            },
        );
    }
}

pub struct Peer<S: ObjectStore> {
    connection: Arc<Mutex<Arc<Connection>>>,
    /// What makes its transfers' streams (`PeerConfig::dial`).
    dial: Option<crate::http::Dial>,
    commits: CommitStore<S>,
    token: Mutex<String>,
    account: Uuid,
    organization: Uuid,
    session: Mutex<(OrganizationRole, OrganizationKind)>,
    refs: Arc<Refs>,
    resolver: Mutex<Option<Resolver>>,
    keys: KeyBook,
    current: Mutex<HashMap<Uuid, Uuid>>,
    /// Keys looked for and found missing, not asked for again until keys are stored
    /// (`keys_changed`) or a key opens.
    tried: Arc<Mutex<HashSet<Uuid>>>,
    /// The heads of blocks' signed logs commits named that this device compared with its own
    /// (`Peer::compare_commit_head`), each compared once a run.
    compared_heads: Mutex<HashSet<(Uuid, u64, [u8; 32])>>,
    /// Whether a pass of `trade_account_heads` is under way: one at a time, so two passes never
    /// compare and share the same heads at once.
    trading_heads: std::sync::atomic::AtomicBool,
    /// The members key work last listed as signed into the organization's log by no record
    /// (`KeyWork::unsigned_members`).
    unsigned: Mutex<Vec<Uuid>>,
    /// The histories last listed from the server, by block, with the sequence each was read at
    /// (`Peer::history`): listed again, only what changed since is asked for. At most
    /// `LISTED_HISTORIES` blocks.
    listed_histories: Mutex<ListedHistories>,
    /// The trees a demotion outdated whose rotation `tend` owes and has failed, by top
    /// (`rotate_demoted`, `pending_rotations`).
    pending_rotations: Mutex<HashMap<Uuid, PendingRotation>>,
    /// How many times keys arrived (`keys_changed`): a search for keys under way as it changes
    /// asks once more, since what arrived may have come after the server answered.
    keys_arrived: Arc<std::sync::atomic::AtomicU64>,
    /// The newest head the server took on from one this device knew, per block, by whatever read
    /// learned it, until taken (`take_moved_heads`): one per block, so a peer that never takes
    /// them holds no more than it knows blocks.
    moved_heads: Mutex<HashMap<Uuid, CommitId>>,
    /// Each block's history as `history_held` last walked it, which a walk from a later head
    /// takes up where it reaches a commit already walked.
    held_histories: Mutex<HashMap<Uuid, offline::HeldHistory>>,
    /// The creations and moves the server took, for listings out while it did (`SentSince`).
    taken: Mutex<Taken>,
    /// How many outbox drains are under way: announcements wait for their end
    /// (`send_announcements`).
    draining: std::sync::atomic::AtomicUsize,
    /// Commits whose objects the store holds every one of (`holds`). The store never drops an
    /// object, so a commit found whole stays whole.
    whole: Mutex<HashSet<CommitId>>,
    /// Records `verify_authored` found forged after asking the server, by account, block and
    /// a hash of the bytes and signature, for the connection that answered: asked again, they
    /// cost no round trip until the device reconnects (`authorship::Forged`).
    forged: Mutex<authorship::Forged>,
    /// The server's clock as measured when the session opened, which commits are stamped by
    /// (`commit_time`, `server_now`).
    server_clock: Mutex<ServerClock>,
    /// The server's database (`ServerInfo::database`), as last attached or kept.
    database: Mutex<Option<Uuid>>,
    /// A local account's peer (`Peer::local`), which has no server: what it makes is final as
    /// it is made.
    local: bool,
    /// Whether this peer only reaches the account's own block (`AccountRecords`), whose keys are
    /// all the account's own: it never reads contacts, which would reach for the block again.
    account_records: bool,
    /// The blocks a local account's peer settled since they were last taken
    /// (`take_settled_here`): with no server to list what changed, this is how its host hears
    /// of them (a search index catching up, above all).
    settled_here: Mutex<HashSet<Uuid>>,
    /// The scope logs that answered in this run to judge each key (`Peer::outdated`).
    log_reads: Mutex<LogReads>,
    /// The logs whose reads went unanswered for `LOG_READ_LIMIT` during the drain under way: not
    /// asked for again before it ends, or each block they judge would wait that long.
    unanswered_logs: Mutex<HashSet<Uuid>>,
    /// How many drains in this run found each block's waiting edit outdated while a log its
    /// keys are judged by stayed short of a lowering this device sent, or unsure of one
    /// (`ClientError::Withheld` from `Peer::reseal`), or a log's entry, by its id, with no key to
    /// seal it: past `WITHHELD_DRAINS` it is set aside rather than tried again forever.
    withheld_drains: Mutex<HashMap<Uuid, u32>>,
    /// Held across each change to an unsure mark in the key book together with its row in the
    /// refs (`KeyBook::sending` and `set_unsure`, `KeyBook::sent` or `answered` and the row's
    /// clearing), so a mark made while another is cleared never finds its row about to go. It
    /// holds the logs whose awaited lowering the refs did not take (`keep_awaited`).
    ///
    /// What a log's unsure row (`refs::Table::Unsure`) guarantees: it is written before any
    /// write carrying a lowering to the log leaves, and holds every op that carried one whose
    /// write no answer settled; it goes only once the key book's mark went (an answer, or a
    /// read sent after the mark that found each op held or sent it again, `answered`) and the
    /// log is not listed here, its awaited lowering then kept with the refs. So at any point,
    /// across a crash too, a log short of a lowering this device sent has a row or a kept
    /// awaited lowering: a restart reads it before sealing under its scope, and the read that
    /// answers sends again each op the log as served does not hold (`resend`). A row the refs
    /// failed to clear outlives its need, which costs a read and nothing more.
    unsure_rows: Mutex<HashSet<Uuid>>,
    /// What became of each lowering this device made whose write went unanswered, once a read
    /// settled it (`answered`, `resend`): for the host to tell the person (`take_lowerings`).
    lowerings: Mutex<Vec<Lowering>>,
    /// How far this device's clock reads past `now_milliseconds` (`local_now`): a test's fast
    /// clock, beside a server in the same process that reads the true one.
    #[cfg(test)]
    clock_ahead: std::sync::atomic::AtomicI64,
    /// Where the next `seal` waits before its commit is queued (`pause_before_queue`).
    #[cfg(test)]
    #[allow(clippy::type_complexity)]
    pause_before_queue: Mutex<Option<(Arc<tokio::sync::Notify>, Arc<tokio::sync::Notify>)>>,
    /// The whole access logs served in this run, those read last, by log (the organization's
    /// under its id): a read names the last entry held and is sent only the
    /// entries after it (`served_access`).
    served_logs: Mutex<ServedLogs>,
    /// Logs checked as of the heads records name their authority at, so authority from another
    /// log is checked once as of each (`be_block_keys::CheckedAsOf`).
    checked_as_of: Arc<be_block_keys::CheckedAsOf>,
}

/// The access logs a peer holds for reading again (`Peer::served_access`), weighed by their
/// entries: at most `SERVED_ENTRIES` in all, the log read longest ago let go first, so a run that
/// reads many logs holds no more than the ones it reads again.
pub(crate) type ServedLogs = be_block_keys::lru::Lru<Uuid, HeldLog>;

/// An access log as `Peer::served_access_held` read it: its entries, how many of the first this
/// device checked before (`trusted`), and the very log it holds for reading again, which only a
/// check of these entries marks checked (`Peer::served_checked`).
pub(crate) struct ServedRead {
    pub(crate) steps: Vec<be_block_keys::Step>,
    pub(crate) trusted: usize,
    /// `KeyBook::marks` as the read began.
    begun: u64,
    held: Option<Arc<Vec<be_block_keys::Step>>>,
}

/// A whole access log as served, and how many of its first entries this device checked: those a
/// check goes on from without hashing them again (`Checked::resume_trusting`).
#[derive(Clone)]
pub(crate) struct HeldLog {
    steps: Arc<Vec<be_block_keys::Step>>,
    checked: usize,
}

/// How many entries of the access logs a peer holds for reading again (`ServedLogs`).
pub(crate) const SERVED_ENTRIES: usize = 1 << 16;

/// How many times a write of lowerings is signed again for logs below that moved before it is
/// left refused (`Peer::write_committing`): each try asks the server what to commit to afresh,
/// and only a record its lowered signer appends below meanwhile moves it.
const BELOW_TRIES: usize = 3;

/// How long a read of an access log before a write may take before what was kept of it is
/// used to seal by, and what waits to be sent waits on (`Peer::bounded_read`).
pub const LOG_READ_LIMIT: std::time::Duration = std::time::Duration::from_secs(10);

/// How many drains in a run try an edit again while the log its keys are judged by stays short
/// of a lowering this device sent, or unsure of one, before setting it aside
/// (`Peer::withheld_drains`): a log whose read keeps failing for a reason other than the server
/// being out of reach (a block deleted or no longer readable, a root this device cannot place)
/// would otherwise hold the edit back for good, never offered to the person.
pub(crate) const WITHHELD_DRAINS: u32 = 3;

/// Which scope logs answered on this connection (`Peer::read_logs`).
#[derive(Default)]
struct LogReads {
    /// Each key with a log that answered since it was to be judged by it.
    answered: HashSet<(Uuid, Uuid)>,
    /// How often marks were dropped (`Peer::forget_log_reads`): a read begun before the last
    /// time marks nothing, as it may show the log from before what dropped them.
    forgets: u64,
}

/// What this device knows of the server's clock (`Peer::server_now`).
struct ServerClock {
    anchor: Option<Anchor>,
    offset: Option<i64>,
    /// How far, in milliseconds, this device's clock read past the server's when the last
    /// measurement was not believed (`trusts_measurement`): set until one is.
    ahead: Option<i64>,
}

/// The server's clock when this run's session opened, and the connection's clock then.
struct Anchor {
    server: i64,
    at: std::time::Duration,
    clock: crate::Clock,
}

/// Resolves the references `block`'s content names, in its scope's ids, to blocks (a checkout's
/// copies, be-host-stack's `resolve_through_graph`), given the references its own commit names
/// (`written`): a copy named there is the one a reference means, whatever else is known yet.
pub type Resolver = Arc<dyn Fn(Uuid, Vec<Uuid>, &[Uuid]) -> Vec<Uuid> + Send + Sync>;

thread_local! {
    /// The connection a peer's session is being opened over, while that is polled (`over`).
    static OPENING: std::cell::RefCell<Option<Arc<Connection>>> =
        const { std::cell::RefCell::new(None) };
}

/// Runs `opening`, which opens a peer's session, over `connection`: what it asks goes there
/// (`Peer::connection`), and what else the peer does beside it goes where the peer is still.
async fn over<T>(connection: &Arc<Connection>, opening: impl Future<Output = T>) -> T {
    struct Restores(Option<Arc<Connection>>);
    impl Drop for Restores {
        fn drop(&mut self) {
            OPENING.set(self.0.take());
        }
    }
    let mut opening = std::pin::pin!(opening);
    std::future::poll_fn(|context| {
        let _restores = Restores(OPENING.replace(Some(Arc::clone(connection))));
        opening.as_mut().poll(context)
    })
    .await
}

impl<S: ObjectStore> Peer<S> {
    pub async fn connect(config: PeerConfig, store: S) -> Result<Self, ClientError> {
        let clock = crate::Clock::real();
        #[cfg(not(target_arch = "wasm32"))]
        // Boxed, as each is a large future the peer's own need not hold.
        let connected = match &config.dial {
            Some(dial) => {
                Box::pin(Connection::connect_dialed(
                    &config.url,
                    &clock,
                    &config.credentials,
                    dial,
                ))
                .await
            }
            None => {
                Box::pin(Connection::connect(
                    &config.url,
                    &clock,
                    &config.credentials,
                ))
                .await
            }
        };
        #[cfg(target_arch = "wasm32")]
        let connected = Connection::connect(&config.url, &clock, &config.credentials).await;
        let (connection, be_block_protocol::Authenticated { account, token, .. }) = connected?;
        Self::signed_in(connection, account, token.0, config, store).await
    }

    /// Publishes the account's name card (`be_block_keys::NameCard`), signed here, when the
    /// name and email the server greeted this connection with differ from the card the server
    /// holds: a rename made in the server's portal then reaches the account's contacts, who
    /// show the newest card its signing key signs (projects/be3/guides/blocks/keys.md, "Contacts"). Once per
    /// connection; a failed attempt is made again by the next call.
    pub async fn publish_name(&self) -> Result<(), ClientError> {
        let connection = self.connection();
        let Some((display_name, email)) = connection.greeted.lock().unwrap().take() else {
            return Ok(());
        };
        let published = self.publish_greeted(&display_name, &email).await;
        if published.is_err() {
            *connection.greeted.lock().unwrap() = Some((display_name, email));
        }
        published
    }

    async fn publish_greeted(&self, display_name: &str, email: &str) -> Result<(), ClientError> {
        let signing = self.keys.identity().signing();
        let held = be_block_protocol::read::<Vec<be_block_protocol::SigningKey>, _>(
            &self.connection(),
            Some(self.organization),
            be_block_protocol::Query::SigningKeys(vec![self.account]),
        )
        .await??
        .into_iter()
        .find(|served| served.account == self.account)
        .and_then(|served| be_block_keys::NameCard::open(&served.name, &signing));
        // A greeting with no name names no one: nothing to publish.
        if display_name.is_empty()
            || held
                .as_ref()
                .is_some_and(|held| held.display_name == display_name && held.email == email)
        {
            return Ok(());
        }
        let now = Uuid::now_v7()
            .get_timestamp()
            .map_or(0, |time| time.to_unix().0 * 1000);
        let card = be_block_keys::NameCard {
            account: self.account.into_bytes(),
            display_name: display_name.to_owned(),
            email: email.to_owned(),
            dated: now.max(held.map_or(0, |held| held.dated.saturating_add(1))),
        };
        be_block_protocol::write::<(), _>(
            &self.connection(),
            Some(self.organization),
            be_block_protocol::Op::PublishName(card.sign(self.keys.identity())),
        )
        .await??;
        Ok(())
    }

    pub async fn signed_in(
        connection: Arc<Connection>,
        account: Uuid,
        token: String,
        config: PeerConfig,
        store: S,
    ) -> Result<Self, ClientError> {
        let organization = match config.organization {
            Some(organization) => organization,
            None => {
                crate::contacts::create_organization(
                    &connection,
                    &config.identity,
                    account,
                    config.organization_name.clone(),
                )
                .await?
                .id
            }
        };
        let peer = Self::assemble(Connection::offline(), account, organization, config, store)?;
        peer.attach(connection, token).await?;
        Ok(peer)
    }

    pub fn cached(config: PeerConfig, account: Uuid, store: S) -> Result<Self, ClientError> {
        let Some(organization) = config.organization else {
            return Err(ClientError::Disconnected(
                "a workspace is only made with the server".into(),
            ));
        };
        let peer = Self::assemble(Connection::offline(), account, organization, config, store)?;
        if peer.refs.session().is_none() {
            return Err(ClientError::Disconnected(format!(
                "this device has nothing saved for workspace {organization}"
            )));
        }
        Ok(peer)
    }

    /// A local account's peer, which has no server (projects/be3/guides/blocks/client.md, Saving and the
    /// outbox): its organization is made on this device the first time, with this account its one
    /// member, and what it makes is final as it is made. A commit is the block's head once it is
    /// sealed, as the server would take it, compared with the head it went on (`send_pending`), and
    /// creations, moves and definitions are settled as they are kept (`settle_locally`), so nothing
    /// waits to be sent. Listings answer from what the device holds (`Refs::local_listing`), and
    /// everything that needs a server, sharing above all, is refused as offline.
    pub fn local(
        config: PeerConfig,
        account: Uuid,
        organization: Uuid,
        store: S,
    ) -> Result<Self, ClientError> {
        let config = PeerConfig {
            url: String::new(),
            ..config
        };
        let mut peer = Self::assemble(Connection::offline(), account, organization, config, store)?;
        peer.local = true;
        if peer.refs.session().is_none() {
            peer.refs.set_session(Session {
                role: OrganizationRole::Editor,
                kind: OrganizationKind::Personal,
                escrows: Vec::new(),
                pinned: crate::contacts::Pinned::default(),
                server: None,
                server_offset: None,
                database: None,
                rest: Unknown::default(),
            })?;
        }
        *peer.session.lock().unwrap() = (OrganizationRole::Editor, OrganizationKind::Personal);
        peer.settle_locally()?;
        Ok(peer)
    }

    /// Whether this is a local account's peer, with no server (`Peer::local`).
    pub fn is_local(&self) -> bool {
        self.local
    }

    /// The blocks a local account's peer made, changed, moved or named since this was last
    /// asked: what a server's `Query::Tree` would list for it.
    pub fn take_settled_here(&self) -> HashSet<Uuid> {
        std::mem::take(&mut *self.settled_here.lock().unwrap())
    }

    /// What became of each lowering this device made whose write's answer was lost, by every
    /// log it lowered someone in, since this was last asked, each once: the person was told the
    /// change failed, so is told how it ended (`Lowering`).
    pub fn take_lowerings(&self) -> Vec<Lowering> {
        let mut seen = HashSet::new();
        let mut taken = std::mem::take(&mut *self.lowerings.lock().unwrap());
        taken.retain(|lowering| seen.insert(*lowering));
        taken
    }

    /// Tells, for every log `sent` lowers someone in, that the lowering it carries went through
    /// or did not (`take_lowerings`), and for the organization too when it changes who is in it
    /// (a member record, which removing a plain member lowers no one by there).
    fn tell_lowered(&self, sent: &SentLowering, went_through: bool) {
        let mut logs = lowered_logs(&sent.records);
        let membership = (sent.records.iter())
            .filter_map(|record| be_block_keys::Entry::decode(record).ok())
            .any(|entry| matches!(entry.record, be_block_keys::Record::Member(_)));
        if membership && !logs.contains(&self.organization) {
            logs.insert(0, self.organization);
        }
        let mut lowerings = self.lowerings.lock().unwrap();
        for log in logs {
            lowerings.push(match went_through {
                true => Lowering::WentThrough(log),
                false => Lowering::DidNotGoThrough(log),
            });
        }
    }

    fn assemble(
        connection: Arc<Connection>,
        account: Uuid,
        organization: Uuid,
        config: PeerConfig,
        store: S,
    ) -> Result<Self, ClientError> {
        let scope = Scope {
            server: config.url.clone(),
            account,
            organization,
        };
        let owner = scope.owner();
        let refs = Arc::new(config.refs.scope(scope)?);
        let session = refs.session();
        let ring = Keyring::new();
        let _ = refs.add_signer(account, config.identity.signing().0, true, None);
        let keys = KeyBook::new(account, organization, config.identity, ring.clone());
        keys.set_contacts(
            refs.contacts()
                .into_iter()
                .map(|(account, record)| (account, record.card.public)),
        );
        if let Some(session) = &session {
            keys.set_escrows(session.escrows.clone());
            keys.set_pinned(Some(session.pinned.clone()));
            if let Some(server) = session.server {
                keys.set_server(server.account, RecoveryPublic(server.public));
            }
        }
        keys.set_kept_logs(refs.kept_logs());
        keys.set_awaited(refs.awaited());
        keys.set_unsure(refs.unsure());
        keys.set_unmade(refs.unmade());
        let mut kept = refs.keys();
        for (_, op) in refs.outbox() {
            if let crate::refs::Op::Create(creation) = op
                && let Some(root) = made_root(&creation)
            {
                keys.note_made(creation.block, root);
            }
        }
        // The server has none of them to give again, should a row of one not have read.
        for creation in refs.creations() {
            kept.extend(creation.keys);
        }
        keys.absorb(kept);
        let unnamed = config.refs.unnamed(store.identity())?;
        let peer = Self {
            connection: Arc::new(Mutex::new(connection)),
            #[cfg(not(target_arch = "wasm32"))]
            dial: config.dial,
            #[cfg(target_arch = "wasm32")]
            dial: None,
            commits: CommitStore::new(
                Vault::new(store, ring)
                    .with_chunker(config.chunker)
                    .with_unnamed(unnamed, owner),
            ),
            token: Mutex::new(String::new()),
            account,
            organization,
            session: Mutex::new(session.as_ref().map_or(
                (OrganizationRole::Editor, OrganizationKind::default()),
                |session| (session.role, session.kind),
            )),
            refs,
            resolver: Mutex::new(None),
            keys,
            current: Mutex::new(HashMap::new()),
            tried: Arc::default(),
            compared_heads: Mutex::new(HashSet::new()),
            trading_heads: std::sync::atomic::AtomicBool::new(false),
            unsigned: Mutex::new(Vec::new()),
            listed_histories: Mutex::new(ListedHistories::default()),
            served_logs: Mutex::new(ServedLogs::new(SERVED_ENTRIES)),
            checked_as_of: Arc::new(be_block_keys::CheckedAsOf::new(SERVED_ENTRIES)),
            pending_rotations: Mutex::new(HashMap::new()),
            keys_arrived: Arc::default(),
            moved_heads: Mutex::new(HashMap::new()),
            held_histories: Mutex::new(HashMap::new()),
            taken: Mutex::new(Taken::default()),
            draining: std::sync::atomic::AtomicUsize::new(0),
            whole: Mutex::new(HashSet::new()),
            forged: Mutex::new(authorship::Forged::default()),
            database: Mutex::new(session.as_ref().and_then(|session| session.database)),
            server_clock: Mutex::new(ServerClock {
                anchor: None,
                offset: session.as_ref().and_then(|session| session.server_offset),
                ahead: None,
            }),
            local: false,
            account_records: false,
            settled_here: Mutex::new(HashSet::new()),
            log_reads: Mutex::new(LogReads::default()),
            unanswered_logs: Mutex::default(),
            withheld_drains: Mutex::new(HashMap::new()),
            unsure_rows: Mutex::new(HashSet::new()),
            lowerings: Mutex::new(Vec::new()),
            #[cfg(test)]
            clock_ahead: std::sync::atomic::AtomicI64::new(0),
            #[cfg(test)]
            pause_before_queue: Mutex::new(None),
        };
        for summary in peer.refs.summaries() {
            if let Some(key) = summary.key {
                peer.make_current(summary.id, key);
            }
        }
        // Every key that opens from here on arrived, by whatever path opened it: it is told as
        // keys the server says were stored are (`Event::KeysChanged`), and counted alike.
        let (tried, arrived, connection) = (
            Arc::clone(&peer.tried),
            Arc::clone(&peer.keys_arrived),
            Arc::clone(&peer.connection),
        );
        peer.keys.on_opened(move || {
            keys_arrived(&tried, &arrived);
            let connection = connection.lock().unwrap().clone();
            connection.keys_opened();
        });
        Ok(peer)
    }

    /// Goes on at the server over `connection`, once its session there is open. However long the
    /// server takes over that, and if it fails, the peer stays as it was: what the device does
    /// meanwhile it does as offline, and asks nothing of the server that may not answer.
    pub async fn attach(
        &self,
        connection: Arc<Connection>,
        token: String,
    ) -> Result<(), ClientError> {
        *self.token.lock().unwrap() = token;
        // Another connection may be another server's, whose cursors name nothing here.
        self.listed_histories.lock().unwrap().blocks.clear();
        // Who lost access while this device was away it was not told: each log is read again
        // before anything leaves under a key it judges, on this connection.
        self.keys.connected();
        {
            let mut reads = self.log_reads.lock().unwrap();
            reads.forgets += 1;
            reads.answered.clear();
        }
        // Boxed, as it is a large future that whoever connects a peer would hold on its stack.
        over(&connection, Box::pin(self.open_session())).await?;
        *self.connection.lock().unwrap() = connection;
        Ok(())
    }

    /// The time a commit made now is stamped with: this device's clock, held to the server's
    /// plus a little once a session measured it, and not before `parent`'s
    /// (`be_block_commit::commit_time`).
    pub fn commit_time(&self, parent: Option<&Commit>) -> i64 {
        be_block_commit::commit_time(
            self.local_now(),
            self.server_now(),
            parent.map(|parent| parent.time),
        )
    }

    /// The latest commit time this device believes (`be_block_commit::latest_believed`).
    pub fn latest_believed(&self) -> i64 {
        be_block_commit::latest_believed(self.local_now(), self.server_now())
    }

    /// This device's clock, which commits are stamped by until the server's is measured.
    pub(crate) fn local_now(&self) -> i64 {
        #[cfg(test)]
        return now_milliseconds()
            .saturating_add(self.clock_ahead.load(std::sync::atomic::Ordering::Relaxed));
        #[cfg(not(test))]
        now_milliseconds()
    }

    /// Has the next `seal` stop just before its commit is queued, telling `paused` and waiting
    /// for `resume`: a test's way to rewrite what it goes on in between.
    #[cfg(test)]
    pub(crate) fn pause_before_queue(
        &self,
        paused: Arc<tokio::sync::Notify>,
        resume: Arc<tokio::sync::Notify>,
    ) {
        *self.pause_before_queue.lock().unwrap() = Some((paused, resume));
    }

    /// The blocks whose server history this peer keeps listed (`Peer::history`).
    #[cfg(test)]
    pub(crate) fn listed_history_blocks(&self) -> Vec<Uuid> {
        self.listed_histories
            .lock()
            .unwrap()
            .blocks
            .keys()
            .copied()
            .collect()
    }

    /// This peer's refs, for a test to change what they hold behind its back.
    #[cfg(test)]
    pub(crate) fn kept_refs(&self) -> &Refs {
        &self.refs
    }

    #[cfg(test)]
    async fn paused_before_queue(&self) {
        let pause = self.pause_before_queue.lock().unwrap().take();
        if let Some((paused, resume)) = pause {
            paused.notify_one();
            resume.notified().await;
        }
    }

    /// Makes this device's clock read `ahead` past the true one (`local_now`), as a device
    /// whose clock runs fast; the server, and every other peer in the process, keep theirs.
    #[cfg(test)]
    pub(crate) fn set_clock_ahead(&self, ahead: i64) {
        self.clock_ahead
            .store(ahead, std::sync::atomic::Ordering::Relaxed);
    }

    /// The server's clock now, as estimated: from when this run's session opened by the
    /// connection's monotonic clock, so a jump of the wall clock after that changes nothing;
    /// before that (offline since a restart) from the offset last measured; none if never
    /// measured. A pinned clock (`be_block_commit::pin_now`) is the test's, which an embedded
    /// server reads too, so it is used with the offset.
    pub fn server_now(&self) -> Option<i64> {
        let held = self.server_clock.lock().unwrap();
        match &held.anchor {
            Some(anchor) if !be_block_commit::is_pinned() => {
                let elapsed = anchor.clock.now().saturating_sub(anchor.at);
                Some(
                    anchor
                        .server
                        .saturating_add(i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)),
                )
            }
            _ => held
                .offset
                .map(|offset| self.local_now().saturating_add(offset)),
        }
    }

    /// Takes the server's clock it answered with as the session opened, unless it would pull
    /// commit times back too far (`be_block_commit::trusts_measurement`).
    fn measured_server(&self, server: i64, clock: &crate::Clock) {
        let local = self.local_now();
        if !be_block_commit::trusts_measurement(local, server) {
            // Commits are stamped by this device's clock, which the server refuses as ahead
            // of its own: the host says so (`clock_ahead_of_server`).
            self.server_clock.lock().unwrap().ahead = Some(local.saturating_sub(server));
            return;
        }
        *self.server_clock.lock().unwrap() = ServerClock {
            anchor: Some(Anchor {
                server,
                at: clock.now(),
                clock: clock.clone(),
            }),
            offset: Some(server.saturating_sub(local)),
            ahead: None,
        };
    }

    /// How far, in milliseconds, this device's clock read past the server's as its session
    /// last opened, when that is too far to believe the server's (`be_block_commit::
    /// MAX_CLOCK_PULLBACK`): every commit it makes is refused as ahead of the server's clock
    /// until its clock is set right. None once a measurement is believed.
    pub fn clock_ahead_of_server(&self) -> Option<i64> {
        self.server_clock.lock().unwrap().ahead
    }

    /// Measures the server's clock again while this device's read too far past it
    /// (`clock_ahead_of_server`): set right since, it is believed from here on, with no new
    /// connection.
    async fn measure_server_again(&self) -> Result<(), ClientError> {
        if self.clock_ahead_of_server().is_none() {
            return Ok(());
        }
        let connection = self.connection();
        let info = crate::ask(be_block_protocol::read::<be_block_protocol::ServerInfo, _>(
            &connection,
            None,
            be_block_protocol::Query::ServerInfo,
        ))
        .await?;
        self.measured_server(info.time, connection.clock());
        Ok(())
    }

    pub fn detach(&self) {
        *self.connection.lock().unwrap() = Connection::offline();
        self.listed_histories.lock().unwrap().blocks.clear();
    }

    /// Writes what this device keeps and has yet to write (`Refs::write_waiting`).
    pub fn write_waiting(&self) -> Result<(), ClientError> {
        Ok(self.refs.write_waiting()?)
    }

    /// Whether this device has something to write (`write_waiting`).
    pub fn any_waits(&self) -> bool {
        self.refs.any_waits()
    }

    /// Returns once this device has something to write.
    pub async fn until_any_waits(&self) {
        self.refs.until_any_waits().await;
    }

    /// Whether this device has yet to write some of what it keeps of `block`'s local edits
    /// (`write_waiting`).
    pub fn edits_wait(&self, block: Uuid) -> bool {
        self.refs.edits_wait(block)
    }

    /// Whether the peer goes on at the server (`attach`).
    pub fn is_attached(&self) -> bool {
        !self.connection().is_closed()
    }

    async fn open_session(&self) -> Result<(), ClientError> {
        let connection = self.connection();
        let organization = self.organization;
        // Asked together, answered in one round trip.
        let info = crate::ask(be_block_protocol::read::<be_block_protocol::ServerInfo, _>(
            &connection,
            None,
            be_block_protocol::Query::ServerInfo,
        ));
        let listed = crate::ask(be_block_protocol::read::<
            Vec<be_block_protocol::Organization>,
            _,
        >(
            &connection, None, be_block_protocol::Query::Organizations
        ));
        let be_block_protocol::ServerInfo {
            server,
            time,
            database,
            ..
        } = info.await?;
        if self
            .database
            .lock()
            .unwrap()
            .is_some_and(|was| was != database)
        {
            self.refs.server_restored()?;
        }
        *self.database.lock().unwrap() = Some(database);
        let be_block_protocol::Organization {
            role,
            kind,
            escrows,
            ..
        } = listed
            .await?
            .into_iter()
            .find(|listed| listed.id == organization)
            .ok_or_else(|| {
                ClientError::Refused(
                    ErrorCode::PermissionDenied,
                    "that account is not a member of this organization".into(),
                )
            })?;
        self.measured_server(time, connection.clock());
        *self.session.lock().unwrap() = (role, kind);
        self.keys
            .set_server(server.account, RecoveryPublic(server.public));
        self.follow_topics().await;
        let pins = self.contact_pins();
        let read =
            crate::contacts::read_contacts(&connection, self.account, self.keys.identity(), &pins)
                .await?;
        // Before any key is read: one a contact sealed to a key this account replaced opens
        // with the secret the account's block keeps of it.
        self.retire(read.retired, &read.listed);
        if let Some(former) = read.former {
            self.adopt_former(former)?;
        }
        let verified = read.listed;
        crate::contacts::register_identity(&connection, self.keys.identity()).await?;
        // What this account pinned for the organization, from its block in the personal
        // organization (an agent's from the letter its maker left).
        self.keys.set_pinned(
            crate::contacts::pinned(
                &connection,
                self.account,
                self.keys.identity(),
                organization,
            )
            .await?,
        );
        let made = escrows.is_empty();
        self.learn_administrators().await;
        self.keys.set_escrows(escrows);
        self.adopt_contacts(&verified);
        self.persist_session()?;
        self.refresh_keys(None).await?;
        if made && kind == OrganizationKind::Company && role == OrganizationRole::Administrator {
            let _ = self.make_escrow().await;
        }
        self.save_pin().await?;
        if kind == OrganizationKind::Company && role == OrganizationRole::Administrator {
            self.ensure_organization_settings().await?;
        }
        self.persist_session()
    }

    /// Follows what this device hears of the organization and the account as it changes
    /// (`Event`): its keys, its key work and roots, notification modes, and the account's
    /// mailbox, where its contacts' records arrive, and storage. Each read follows its topic first, answered with what it
    /// reads, which is left for the readers that want it; one refused (a block's agent follows
    /// less) is let go.
    async fn follow_topics(&self) {
        let connection = self.connection();
        let organization = Some(self.organization);
        let follows: Vec<std::pin::Pin<Box<dyn Future<Output = bool> + Send>>> = vec![
            followed::<be_block_protocol::KeyPage>(
                &connection,
                organization,
                be_block_protocol::Query::Keys {
                    blocks: Some(Vec::new()),
                    after: None,
                },
            ),
            followed::<be_block_protocol::KeyWork>(
                &connection,
                organization,
                be_block_protocol::Query::KeyWork,
            ),
            followed::<be_block_protocol::Listed>(
                &connection,
                organization,
                be_block_protocol::Query::List {
                    listing: be_block_protocol::Listing::Children(BlockParent::Root),
                    after: None,
                },
            ),
            followed::<Vec<be_block_protocol::BlockMute>>(
                &connection,
                organization,
                be_block_protocol::Query::Mutes,
            ),
            followed::<Vec<be_block_protocol::Message>>(
                &connection,
                None,
                be_block_protocol::Query::Mailbox,
            ),
            followed::<be_block_protocol::AccountStorage>(
                &connection,
                None,
                be_block_protocol::Query::Storage,
            ),
        ];
        futures_util::future::join_all(follows).await;
    }

    pub fn server(&self) -> Option<ServerAccount> {
        self.keys.server().map(|(account, public)| ServerAccount {
            account,
            public: public.0,
        })
    }

    pub fn organization_settings(&self) -> Uuid {
        be_block::organization_settings(self.organization)
    }

    pub async fn share_with_server(&self, block: Uuid) -> Result<(), ClientError> {
        // A standing grant, which takes no record (`signed_grant`).
        let (account, public) = self.keys.server().ok_or(ClientError::Unexpected)?;
        self.share_sealed(block, account, Access::View, &public, None)
            .await
    }

    async fn ensure_organization_settings(&self) -> Result<(), ClientError> {
        let settings = self.organization_settings();
        let made = match self.summary(settings).await {
            Ok(summary) => summary,
            Err(ClientError::Refused(ErrorCode::BlockNotFound, _)) => {
                match self
                    .create_with_id::<be_block::SettingsContent>(settings, BlockParent::Root)
                    .await
                {
                    // Another administrator's device made it since.
                    Ok(_) | Err(ClientError::Refused(ErrorCode::BlockAlreadyExists, _)) => {}
                    Err(error) => return Err(error),
                }
                self.summary(settings).await?
            }
            Err(error) => return Err(error),
        };
        // Shared each time, as nothing this device reads says whether the server holds it: a
        // device that stopped between making the settings and sharing them would otherwise leave
        // the server refusing what the policies govern (`PolicyUnreadable`). Sharing again
        // changes nothing. A device that cannot open the settings' key yet leaves it to one
        // that can.
        match self.share_with_server(settings).await.map_err(locked) {
            Ok(()) | Err(ClientError::Locked(_)) => {}
            Err(error) => return Err(error),
        }
        if made.head.is_none() {
            self.save(settings, &be_block::SettingsContent::default(), None)
                .await?;
        }
        Ok(())
    }

    pub async fn organization_policies(&self) -> Result<OrganizationPolicies, ClientError> {
        if self.kind() != OrganizationKind::Company {
            return Ok(OrganizationPolicies::default());
        }
        let settings = match self
            .open::<be_block::SettingsContent>(self.organization_settings())
            .await
        {
            Ok(settings) => settings,
            Err(ClientError::Refused(ErrorCode::BlockNotFound, _)) => None,
            Err(error) => return Err(error),
        };
        let Some(block) = settings
            .and_then(|settings| settings.root().policy(OrganizationPolicies::CONTENT_TYPE))
        else {
            return Ok(OrganizationPolicies::default());
        };
        Ok(self
            .open::<be_block::OrganizationPoliciesContent>(block)
            .await?
            .map(|content| content.root())
            .unwrap_or_default())
    }

    fn persist_session(&self) -> Result<(), ClientError> {
        let (role, kind) = *self.session.lock().unwrap();
        Ok(self.refs.set_session(Session {
            role,
            kind,
            escrows: self.keys.escrows(),
            pinned: self.keys.pins(),
            server: self.server(),
            server_offset: self.server_clock.lock().unwrap().offset,
            database: *self.database.lock().unwrap(),
            rest: Unknown::default(),
        })?)
    }

    pub(crate) fn adopt_escrows(&self, chain: Vec<EscrowKey>) {
        self.keys.set_escrows(chain);
        let _ = self.persist_session();
    }

    /// Reads the organization from its log, checked from the root this account pinned: its
    /// administrators, for the escrow keys they make (`verify_escrow`), and its members, whose
    /// escrow wraps are opened. None are known when the log does not check, so no newer escrow
    /// key is taken and no escrow wrap opened.
    pub(crate) async fn learn_administrators(&self) {
        match self.checked_organization().await {
            // A log short of what was kept leaves the organization as this device last held
            // it, or judged by what was kept (`KeyBook::kept`).
            Err(ClientError::Withheld(_)) => {}
            // Nor does a read that did not get through: the last one this run took stands.
            Err(error) if error.is_unreachable() => {}
            checked => self.keys.set_organization(checked.ok().flatten().as_ref()),
        }
        self.keys.absorb(KeySet::default());
    }

    /// Takes the keys opened from escrow wraps (`KeyBook::escrowed`) whose sender administers
    /// the organization (holding the escrow key, they read everything it opens, and pass on a
    /// root only one they pinned), or whom the block's log names with Edit or above: checked from
    /// the root this device pinned for the block, or, for one it pinned none for (reached only
    /// through escrow), from the root the wrap carries, which is then pinned. A member could so
    /// root a block id an administrator never pinned at themselves (projects/be3/guides/blocks/keys.md,
    /// "Accepted limits"); the server, which is no member, cannot. Others wait: a grant may come.
    pub(crate) async fn settle_escrowed(&self) {
        // Again while a pass takes a key: a root it pinned may settle, or conflict with, a wrap
        // a pass looked at before.
        while self.settle_escrowed_once().await > 0 {}
    }

    async fn settle_escrowed_once(&self) -> usize {
        let mut taken = 0;
        for escrowed in self.keys.escrowed() {
            // An administrator's word stands for escrow wraps alone (it holds the escrow key).
            let administrator = escrowed.escrow && self.keys.is_administrator(escrowed.sender);
            let (pinned, weak) = match (self.keys.root_pin(escrowed.block), escrowed.root) {
                (
                    crate::keys::RootPin::Pinned(root) | crate::keys::RootPin::Weak(root),
                    Some(carried),
                ) if carried != root => {
                    self.keys.conflicting_escrowed(escrowed.key, carried);
                    continue;
                }
                (crate::keys::RootPin::Pinned(root), _) => (root, false),
                (crate::keys::RootPin::Weak(root), _) => (root, !administrator),
                (crate::keys::RootPin::Unknown, Some(carried)) => (carried, !administrator),
                _ => continue,
            };
            if administrator {
                self.keys.take_escrowed(escrowed.key, pinned, false, true);
                taken += 1;
                continue;
            }
            let Ok(read) = self.served_access_held(Some(escrowed.block)).await else {
                continue;
            };
            let Ok(mut around) = self.logs_around(escrowed.block, &[&read.steps]).await else {
                continue;
            };
            let kept = self
                .keys
                .kept_checked(escrowed.block, pinned)
                .filter(|kept| kept.positions.len() <= read.steps.len());
            let checked = around
                .check(
                    self.organization,
                    escrowed.block,
                    pinned,
                    kept,
                    &read.steps,
                    read.trusted,
                )
                .ok();
            // Taken as any check of the log is: one short of what an earlier check kept is
            // withheld, and the key waits.
            let checked = checked.and_then(|checked| {
                self.take_checked(escrowed.block, read, checked)
                    .ok()
                    .map(|(_, checked)| checked)
            });
            let granted = checked
                .and_then(|checked| checked.grants.get(&escrowed.sender.into_bytes()).copied())
                .is_some_and(|(level, _)| level >= be_block_keys::Level::Edit);
            if granted {
                self.keys.take_escrowed(escrowed.key, pinned, weak, false);
                taken += 1;
            }
        }
        if taken > 0 {
            self.keys.absorb(KeySet::default());
        }
        taken
    }

    pub(crate) fn adopt_pinned(&self, pinned: crate::contacts::Pinned) {
        self.keys.set_pinned(Some(pinned));
        let _ = self.persist_session();
    }

    /// The organization's access log, root first, once its root checks against the one this
    /// account pinned (`KeyBook::organization_root`): from making the organization or the
    /// invitation it joined by. The personal organization has none. Whole to an administrator,
    /// else a proof path.
    pub async fn organization_log(&self) -> Result<Vec<be_block_keys::Step>, ClientError> {
        Ok(self.organization_log_checked().await?.0)
    }

    /// `organization_log`, and the log as it checked, none for the personal organization.
    /// Checked on from what this device kept, without hashing again the prefix it checked
    /// before (`Checked::resume_trusting`).
    pub(crate) async fn organization_log_checked(
        &self,
    ) -> Result<(Vec<be_block_keys::Step>, Option<be_block_keys::Checked>), ClientError> {
        let read = self.served_access_held(None).await?;
        let (served, trusted) = (&read.steps, read.trusted);
        let organization = self.organization;
        let Some(pinned) = self.keys.organization_root() else {
            return match served.is_empty() {
                true => Ok((Vec::new(), None)),
                false => Err(ClientError::Locked(organization)),
            };
        };
        let kept = self
            .keys
            .kept_checked(organization, pinned)
            .filter(|kept| kept.positions.len() <= served.len());
        let checked = kept
            .unwrap_or_else(|| be_block_keys::Checked::unchecked(pinned))
            .resume_trusting(
                be_block_keys::LogId::Organization(organization.into_bytes()),
                served,
                trusted,
                &|_| None,
            )
            .map_err(|error| self.stopped(organization, unread(organization, error)))?;
        if !checked.partial {
            self.served_checked(organization, &read, served.len());
        }
        Ok((read.steps, Some(checked)))
    }

    pub(crate) fn adopt_contacts(&self, contacts: &[crate::Contact]) {
        for contact in contacts {
            let _ = match contact.signing() {
                Some(signing) => {
                    self.refs
                        .add_signer(contact.account, signing.0, true, self.server_now())
                }
                // Not confirmed: never verified, or its chain of key changes broke, when every
                // key it was verified by is no longer its own.
                None => self
                    .refs
                    .supersede_signers(contact.account, self.server_now()),
            };
        }
        let verified: Vec<(Uuid, RecoveryPublic)> = contacts
            .iter()
            .filter_map(|contact| Some((contact.account, contact.public()?)))
            .collect();
        // Pins only move forward: a contact the server stops listing keeps its pin, so it is
        // not trusted afresh from an older record if it comes back.
        let mut pinned: HashMap<Uuid, crate::contacts::OwnContact> =
            self.refs.contacts().into_iter().collect();
        for record in contacts
            .iter()
            .filter_map(|contact| contact.record.as_ref())
        {
            let account = Uuid::from_bytes(record.card.account);
            if pinned
                .get(&account)
                .is_none_or(|pin| pin.verified <= record.verified)
            {
                pinned.insert(account, record.clone());
            }
        }
        let _ = self.refs.set_contacts(pinned.into_iter().collect());
        self.keys.set_contacts(verified);
        let _ = self.refs.set_contact_names(
            contacts
                .iter()
                .map(|contact| (contact.account, contact.display_name.clone()))
                .collect(),
        );
    }

    /// The contacts' records this device pinned, which `contacts::contacts` checks the server's
    /// against.
    pub fn contact_pins(&self) -> HashMap<Uuid, crate::contacts::OwnContact> {
        self.refs.contacts().into_iter().collect()
    }

    /// A contact's name as its verified card gives it, kept for when there is no connection.
    pub fn contact_name(&self, account: Uuid) -> Option<String> {
        self.refs.contact_name(account)
    }

    /// The name of `block` as this device last heard it, with no network: from its kept
    /// summary, opened with the keys kept here.
    pub fn kept_name(&self, block: Uuid) -> Option<String> {
        self.metadata(&self.refs.summary(block)?).ok()?.name()
    }

    pub fn kind(&self) -> OrganizationKind {
        self.session.lock().unwrap().1
    }

    pub fn current_key(&self, block: Uuid) -> Option<Uuid> {
        self.current.lock().unwrap().get(&block).copied()
    }

    pub fn keys(&self) -> &KeyBook {
        &self.keys
    }

    /// Reads the keys the server holds for this account of `blocks`, or of all, and opens what
    /// it can of them: how many are new.
    pub async fn refresh_keys(&self, blocks: Option<Vec<Uuid>>) -> Result<usize, ClientError> {
        Ok(self.read_keys(blocks).await?.opened)
    }

    async fn read_keys(&self, blocks: Option<Vec<Uuid>>) -> Result<KeysRead, ClientError> {
        let mut keys = KeySet::default();
        let mut after = None;
        loop {
            let page = be_block_protocol::read::<be_block_protocol::KeyPage, _>(
                &self.connection(),
                Some(self.organization),
                be_block_protocol::Query::Keys {
                    blocks: blocks.clone(),
                    after: after,
                },
            )
            .await??;
            keys.keys.extend(page.keys.keys);
            keys.wrapped.extend(page.keys.wrapped);
            match page.next {
                Some(next) if after.is_none_or(|after| next > after) => after = Some(next),
                Some(_) => return Err(ClientError::Unexpected),
                None => break,
            }
        }
        self.refs.add_keys(&keys)?;
        let served = keys.keys.iter().map(|row| row.id).collect();
        let unknown = keys.wrapped.iter().any(|wrap| {
            wrap.wrapped_by == WrappedBy::Account(self.account)
                && self.keys.sender(wrap.sender).is_none()
        });
        if unknown && !self.account_records {
            // Boxed: contacts reach the account's block through a peer of its own, which reads
            // its keys here too.
            Box::pin(self.refresh_contacts()).await?;
        }
        if self.keys.escrow_senders_unknown(&keys) {
            self.learn_administrators().await;
        }
        // A seal from a sender no contact or organization log vouches for (an editor sealing a
        // newer epoch to a share link's opener; projects/be3/guides/blocks/keys.md, "Share links") opens by
        // the keys the block's own log names, so that log is read first, then taken again. A
        // member's opens by the organization's log, but is trusted by the block's alone
        // (`KeyBook::open_by_log`), which is read again as the block's key is asked for.
        let mut named_by_log: Vec<Uuid> = keys
            .wrapped
            .iter()
            .filter(|wrap| {
                wrap.wrapped_by == WrappedBy::Account(self.account)
                    && wrap.sender != self.account
                    && self.keys.sender(wrap.sender).is_none()
                    && (blocks.is_some() || !self.keys.member_named(wrap.sender))
                    && !self.keys.trusted(wrap.key)
            })
            .filter_map(|wrap| {
                keys.keys
                    .iter()
                    .find(|row| row.id == wrap.key)
                    .copied()
                    .or_else(|| self.keys.row(wrap.key))
            })
            .filter(|row| row.kind == KeyKind::Scope)
            .map(|row| row.block)
            .collect();
        named_by_log.sort();
        named_by_log.dedup();
        // A contact's seal is checked against the block's log as of the head its epoch names
        // (`KeyBook::sender_may`), so that log is read first for each block a
        // contact sealed a key of that is new here, when this device pinned its root. A key from
        // a sender the log never names is taken only when the sender is found, as it arrives, to
        // hold Edit or above on a block the signed parent records place the block under
        // (`KeyBook::vouch`).
        // A contact's seal of a block this device has not pinned the root of waits until the
        // rest is taken: this account's own keys pin roots, whose logs are then read first.
        let block_of_key = |key: Uuid| {
            keys.keys
                .iter()
                .find(|row| row.id == key)
                .copied()
                .or_else(|| self.keys.row(key))
                .map(|row| row.block)
        };
        let (held_back, rest): (Vec<_>, Vec<_>) = keys.wrapped.iter().cloned().partition(|wrap| {
            wrap.wrapped_by == WrappedBy::Account(self.account)
                && wrap.sender != self.account
                && self.keys.contact(wrap.sender).is_some()
                && block_of_key(wrap.key).is_some_and(|block| {
                    !matches!(self.keys.root_pin(block), crate::keys::RootPin::Pinned(_))
                })
        });
        let mut opened = 0;
        if !held_back.is_empty() {
            opened += self.keys.absorb(KeySet {
                keys: keys.keys.clone(),
                wrapped: rest,
            });
            keys.wrapped = held_back;
        }
        let mut sealed_by_contacts: Vec<(Uuid, Uuid, Uuid, Vec<u8>)> = keys
            .wrapped
            .iter()
            .filter(|wrap| {
                wrap.wrapped_by == WrappedBy::Account(self.account)
                    && wrap.sender != self.account
                    && self.keys.contact(wrap.sender).is_some()
                    && !self.keys.trusted(wrap.key)
            })
            .filter_map(|wrap| {
                let row = keys
                    .keys
                    .iter()
                    .find(|row| row.id == wrap.key)
                    .copied()
                    .or_else(|| self.keys.row(wrap.key))?;
                Some((row, wrap.sender, wrap.sealed.clone()))
            })
            .filter(|(row, _, _)| row.kind == KeyKind::Scope)
            .map(|(row, sender, sealed)| (row.block, sender, row.id, sealed))
            .filter(|(block, _, _, _)| {
                matches!(self.keys.root_pin(*block), crate::keys::RootPin::Pinned(_))
            })
            .collect();
        sealed_by_contacts.sort();
        sealed_by_contacts.dedup();
        let mut checked_logs: HashMap<Uuid, Option<be_block_keys::Checked>> = HashMap::new();
        for (block, sender, key, sealed) in sealed_by_contacts {
            if !checked_logs.contains_key(&block) {
                let checked = self
                    .checked_access(block)
                    .await
                    .ok()
                    .map(|(_, checked)| checked);
                checked_logs.insert(block, checked);
            }
            let Some(Some(checked)) = checked_logs.get(&block) else {
                continue;
            };
            if self.keys.names(block, sender) {
                continue;
            }
            let above = self
                .held_above(checked, sender.into_bytes(), be_block_keys::Level::Edit)
                .await;
            if let Ok(Some(_)) = above
                && let Some(kept) = self.keys.vouch(block, key, sender, &sealed)
            {
                let _ = self.refs.keep_log(block, kept);
            }
        }
        opened += self.keys.absorb(keys);
        let mut read = false;
        for block in named_by_log {
            if matches!(self.keys.root_pin(block), crate::keys::RootPin::Pinned(_)) {
                read |= self.checked_access(block).await.is_ok();
            }
        }
        if read {
            opened += self.keys.absorb(KeySet::default());
        }
        self.settle_escrowed().await;
        self.reseal_retired().await;
        // Each scope's log, once, so a write offline later is judged by what was kept of it
        // (`Peer::outdated`) rather than refused.
        if !self.local {
            use futures_util::StreamExt;
            let unkept: Vec<Uuid> = self
                .keys
                .unkept_scopes()
                .into_iter()
                .filter(|scope| !self.uncreated(*scope))
                .collect();
            futures_util::stream::iter(unkept)
                .map(|scope| async move { self.bounded_read(scope).await })
                .buffer_unordered(8)
                .collect::<Vec<_>>()
                .await;
        }
        Ok(KeysRead { opened, served })
    }

    /// Keeps what the server said of blocks, in one write however many they are.
    pub fn note(&self, summaries: &[BlockSummary]) {
        for summary in summaries {
            if let Some(key) = summary.key {
                self.make_current(summary.id, key);
            }
        }
        self.observe(summaries);
        let laid: Vec<BlockSummary> = summaries
            .iter()
            .map(|summary| self.summary_with_outbox(summary.clone()))
            .collect();
        let _ = self.refs.note(&laid);
        for summary in summaries {
            if !summary.access.can_edit() && self.refs.has_pending(summary.id) {
                let _ = self.move_to_unsent(summary.id, None);
            }
        }
    }

    /// Keeps the server's heads `summaries` name (`behind`).
    fn observe(&self, summaries: &[BlockSummary]) {
        if let Ok(moved) = self.refs.observe(summaries, self.behind())
            && !moved.is_empty()
        {
            self.moved_heads.lock().unwrap().extend(moved);
        }
    }

    /// The heads the server moved on to since this was last asked, from one this device knew
    /// (`Refs::observe`): read by a listing, a tree or a summary alike. A head this device
    /// published is known as it publishes, so it is none of them.
    pub fn take_moved_heads(&self) -> Vec<(Uuid, CommitId)> {
        std::mem::take(&mut *self.moved_heads.lock().unwrap())
            .into_iter()
            .collect()
    }

    /// Whether a remote head this device hears of is behind the one it knows. The server's head
    /// only ever moves on to a new commit, so a head the known one descends from was heard of
    /// late: a summary read before this device published the newer one and answered after, or
    /// a merge of a divergence a later merge already settled.
    pub(crate) fn behind(&self) -> impl Fn(CommitId, CommitId) -> bool + '_ {
        |head, known| match self.commits.try_get(head) {
            // The common case, a publish or a merge on the known head: the newer, at once.
            Ok(Some(commit)) if commit.parents.contains(&known) => false,
            Ok(Some(_)) => matches!(self.commits.is_ancestor(head, known), Ok(Descent::Yes)),
            // A head this device does not hold is no ancestor of one it does.
            Ok(None) | Err(_) => false,
        }
    }

    fn make_current(&self, block: Uuid, key: Uuid) {
        let mut current = self.current.lock().unwrap();
        let older = current.get(&block).is_some_and(|known| {
            let epoch = |id| self.keys.row(id).map(|row| row.epoch);
            matches!((epoch(key), epoch(*known)), (Some(new), Some(old)) if new < old)
        });
        if !older {
            current.insert(block, key);
        }
    }

    /// Keys this account may open were stored (`Event::KeysChanged`): a key looked for and
    /// missing is asked for again, by `learn` or a read, rather than taken for locked.
    pub fn keys_changed(&self) {
        keys_arrived(&self.tried, &self.keys_arrived);
    }

    /// How many times keys arrived (`keys_changed`): a read that found a key missing, taken
    /// before it started, tells whether keys arrived during it, so it should read again rather
    /// than take the block for locked.
    pub fn arrivals(&self) -> u64 {
        self.keys_arrived.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub async fn learn(&self, summaries: &[BlockSummary]) -> Result<(), ClientError> {
        let mut wanted = Vec::new();
        let mut arrivals = self.arrivals();
        {
            let mut tried = self.tried.lock().unwrap();
            self.note(summaries);
            for summary in summaries {
                if let Some(key) = summary.key
                    && summary.access.can_view()
                    && !self.keys.has(key)
                    && tried.insert(key)
                {
                    wanted.push((summary.id, key));
                }
            }
        }
        while !wanted.is_empty() {
            let blocks = wanted.iter().map(|(block, _)| *block).collect();
            self.look_for(&wanted, Some(blocks)).await?;
            self.again(&mut wanted, &mut arrivals);
        }
        Ok(())
    }

    /// `refresh_keys` of `blocks` for the keys of `wanted`, `tried` by now. With no answer none was
    /// found missing, so the next read asks for them again.
    async fn look_for<T>(
        &self,
        wanted: &[(T, Uuid)],
        blocks: Option<Vec<Uuid>>,
    ) -> Result<(), ClientError> {
        let asked = self.refresh_keys(blocks).await;
        if asked.is_err() {
            let mut tried = self.tried.lock().unwrap();
            for (_, key) in wanted {
                tried.remove(key);
            }
        }
        asked.map(drop)
    }

    /// Keeps the keys of `wanted` to ask for once more: those still missing, if keys arrived
    /// while they were asked for (`keys_changed` since `arrivals`), since what arrived may
    /// have come after the server answered.
    fn again<T>(&self, wanted: &mut Vec<(T, Uuid)>, arrivals: &mut u64) {
        let now = self.arrivals();
        if now == *arrivals {
            wanted.clear();
            return;
        }
        *arrivals = now;
        let mut tried = self.tried.lock().unwrap();
        wanted.retain(|(_, key)| {
            tried.insert(*key);
            !self.keys.has(*key)
        });
    }

    async fn retrying<T>(
        &self,
        attempt: impl Fn() -> Result<T, ClientError>,
    ) -> Result<T, ClientError> {
        let mut arrivals = self.arrivals();
        let key = match attempt() {
            Err(ClientError::Store(StoreError::MissingKey(key))) => key,
            outcome => return outcome,
        };
        if !self.tried.lock().unwrap().insert(key) {
            return Err(ClientError::Locked(key));
        }
        let mut wanted = vec![((), key)];
        while !wanted.is_empty() {
            self.look_for(&wanted, None).await?;
            self.again(&mut wanted, &mut arrivals);
        }
        attempt().map_err(locked)
    }

    /// The key `block` is sealed with now. One its scope's log outdates gets the scope a new
    /// epoch first. When the server refuses that, the write fails as `Locked`: what is sealed
    /// here may be uploaded at once (a part, a relay, a journal entry). When the server cannot
    /// be reached, it fails as that (`ClientError::is_unreachable`), to wait for a connection.
    pub async fn sealing_key(&self, block: Uuid) -> Result<Uuid, ClientError> {
        self.sealing_key_for(block, false).await
    }

    /// Why `block` does not open here though its content may read: something this device alone
    /// keeps of it does not (`refs::State::load`).
    pub fn unread(&self, block: Uuid) -> Option<Misread> {
        self.refs.unread(block).or_else(|| {
            // With no server to give it, a key a local account does not hold is one that does not
            // read.
            let why = self.refs.unread_keys()?;
            let key = self.refs.summary(block)?.key?;
            (!self.keys.has(key)).then_some(why)
        })
    }

    /// Whether `block` does not open for damage to its edits not sent yet alone, which the person
    /// may discard (`discard_unsent`).
    pub fn edits_damaged(&self, block: Uuid) -> bool {
        self.refs.edits_damaged(block)
    }

    /// Whether this device holds the key `block` is sealed with now, its keys asked for again
    /// when it does not: what `sealing_key` finds, read only, never rotating. A server that
    /// cannot be reached for the block's summary or keys fails as that, not as false.
    pub async fn holds_key(&self, block: Uuid) -> Result<bool, ClientError> {
        Ok(self.key_now(block).await?.is_some_and(|(_, usable)| usable))
    }

    /// The key `block` is sealed with now (`current`, else the one its summary names, offline
    /// the summary last heard), and whether this device may seal and open with it
    /// (`usable_key`). One that is not has the block's keys asked for again first; with no
    /// connection to ask over, that fails as unreachable. None when the summary names no key.
    async fn key_now(&self, block: Uuid) -> Result<Option<(Uuid, bool)>, ClientError> {
        let known = self.current.lock().unwrap().get(&block).copied();
        let key = match known {
            Some(key) => key,
            None => match self.summary(block).await?.key {
                Some(key) => key,
                None => return Ok(None),
            },
        };
        if !self.usable_key(block, key) {
            if !self.local && !self.is_attached() {
                return Err(ClientError::Disconnected("offline".into()));
            }
            self.refresh_keys(Some(vec![block])).await?;
        }
        Ok(Some((key, self.usable_key(block, key))))
    }

    /// Whether `key` may seal and open `block` here: one this device trusts. A key the server
    /// holds (the settings' and those opened through them) seals only the settings block
    /// itself, which the server reads by design: never a block the server's graph places
    /// there, since the server could place any block there. A key minted with a creation no
    /// server took (`KeyBook::unmade`) opens what was set aside of it and seals nothing.
    fn usable_key(&self, block: Uuid, key: Uuid) -> bool {
        (self.keys.trusted(key) && !self.keys.unmade(key))
            || (block == self.organization_settings() && self.keys.server_held(key))
    }

    /// `sealing_key` for what goes only into the outbox (a commit and the content it holds),
    /// which `send_pending` judges again before it is sent: offline, or where this account may no
    /// longer edit the block and so gives it no new epoch, an outdated key is used rather than
    /// refuse a person's edit, and the edit is set aside then if it still is.
    async fn sealing_key_kept(&self, block: Uuid) -> Result<Uuid, ClientError> {
        self.sealing_key_for(block, true).await
    }

    async fn sealing_key_for(&self, block: Uuid, outbox: bool) -> Result<Uuid, ClientError> {
        let key = match self.key_now(block).await? {
            Some((key, true)) => key,
            Some((key, false)) => return Err(ClientError::Locked(key)),
            None => return Err(ClientError::Locked(block)),
        };
        let usable = |key: Uuid| self.usable_key(block, key);
        // The server names the current key; a key of another block would seal this one where
        // that block's readers read it.
        if self.keys.block_of(key) != Some(block) {
            return Err(ClientError::Forged(block));
        }
        let newest = || {
            let epoch = self.keys.row(key).map_or(0, |row| row.epoch);
            self.keys
                .keys_of(block, KeyKind::Data)
                .into_iter()
                .rev()
                .find(|row| {
                    row.epoch > epoch && usable(row.id) && self.keys.block_of(row.id) == Some(block)
                })
                .map_or(key, |row| row.id)
        };
        let chosen = newest();
        // An epoch its scope's log outdates (named before a revocation, a downgrade or a
        // closing, whose subject may hold it) is written under no more: the scope gets a new
        // epoch first.
        let kept = match self.refs.summary(block) {
            Some(kept) => Some(kept),
            None => self.summary(block).await.ok(),
        };
        let Some(scope) = kept.and_then(|kept| scope_of(&kept).ok()) else {
            return Ok(chosen);
        };
        let (outdated, failed) = self.outdated_reading(chosen, scope).await;
        // Whether a log that stops at what only a newer build knows outdates the key is not known,
        // and no new epoch can be told to be current by it either (`rotate`).
        if let Some(error @ ClientError::Newer(_)) = failed {
            return match outbox {
                true => Ok(chosen),
                false => Err(error),
            };
        }
        if outdated {
            // A log still short of a lowering this device appended to it, or unsure of one (its
            // read just failed or was withheld), outdates every epoch it judges, a new one too:
            // rotating now would only leave an epoch no one can use. Offline, as a rotation that
            // cannot reach the server below: a person's edit for the outbox is kept, to be judged
            // again before it is sent. `rotate` refuses the same on its own, as every caller of it
            // (key work too) must mint nothing then. This check comes first so that a seal whose
            // log read failed for want of the server (timed out, say, while other calls answer)
            // keeps an outbox edit rather than go on to the rotation, whose own reads wait with
            // no `LOG_READ_LIMIT` and whose refusal would answer `Locked`; and so that nothing
            // else is asked of the server for a seal that cannot succeed. Fully offline the
            // rotation fails as unreachable first either way.
            if self.awaiting(chosen, scope) {
                return match failed {
                    Some(_) if outbox => Ok(chosen),
                    Some(error) => Err(error),
                    None => Err(ClientError::Locked(block)),
                };
            }
            // Another editor may have given the scope its new epoch already and sealed it here:
            // asked for first, so this device rotates only when no one has, and one that may
            // not rotate (a viewer whose lowering outdated the epoch) seals under theirs.
            if !self.local && self.refresh_keys(Some(vec![block])).await.is_ok() {
                let fresh = newest();
                if fresh != chosen && !self.outdated(fresh, scope).await {
                    return Ok(fresh);
                }
            }
            match self.rotate_outdated(scope).await {
                Ok(()) => {}
                // A person's edit made offline is never refused: it is sealed and kept here,
                // and judged again before it is sent (`Peer::send_pending`), which sets it aside
                // rather than send it under an outdated key.
                Err(error) if outbox && error.is_for_now() => return Ok(chosen),
                // Anything else sealed here may be sent at once: it waits.
                Err(error) if error.is_for_now() => return Err(error),
                Err(_) if outbox => {
                    let asked = self.asked_summary(block).await;
                    return match asked.is_ok_and(|summary| !summary.access.can_edit()) {
                        true => Ok(chosen),
                        false => Err(ClientError::Locked(block)),
                    };
                }
                Err(_) => return Err(ClientError::Locked(block)),
            }
            let rotated = newest();
            if self.keys.outdated(rotated, scope) {
                return Err(ClientError::Locked(block));
            }
            return Ok(rotated);
        }
        Ok(chosen)
    }

    /// Whether the logs of `scope` and of the scopes above whose keys `key` was opened through
    /// outdate it (`KeyBook::outdated`): each read first when this device holds none of it (as
    /// on a new device, or after a restart: logs are kept in memory alone), or when the key
    /// names a head it does not reach, which may be newer.
    ///
    /// A log whose read fails, or that does not reach what this device kept of it, is judged by
    /// what was kept (`KeyBook::outdated`), but for one that stops at what only a newer build
    /// knows, which judges nothing (`outdated_reading` answers `ClientError::Newer`); each is
    /// read once per key in a run that answers, so a key naming a head no log the server serves
    /// reaches is not read for on every save, while one that failed is asked for again at the
    /// next. A local account has no server to withhold anything.
    ///
    /// A scope whose creation still waits in the outbox is not read: the server holds nothing
    /// of it to withhold, and what this device kept on making it stands. A read that does not
    /// answer within `LOG_READ_LIMIT` leaves what was kept.
    async fn outdated(&self, key: Uuid, scope: Uuid) -> bool {
        self.outdated_reading(key, scope).await.0
    }

    /// `outdated`, with the read that failed only for now, if any (`read_logs`): what a seal
    /// refused for a log still short of this device's lowering (`awaiting`) answers offline.
    async fn outdated_reading(&self, key: Uuid, scope: Uuid) -> (bool, Option<ClientError>) {
        if self.local {
            return (false, None);
        }
        let failed = self.read_logs(key, scope).await;
        (self.keys.outdated(key, scope), failed)
    }

    /// Reads the logs `outdated` judges `key`, of `scope`, by that this device has not checked
    /// or that fall short of the head the key names (`KeyBook::logs_to_read`), each once per key
    /// on a connection that it answered; one short of a lowering this device appended, or unsure of one
    /// (`KeyBook::awaiting`), is read every time, as nothing can be sealed under its scope until
    /// it shows the lowering, or a read answers after the dropped append. Answers the first read
    /// that failed only for now (`ClientError::is_for_now`), before any other one of a log that
    /// stops at what only a newer build knows.
    async fn read_logs(&self, key: Uuid, scope: Uuid) -> Option<ClientError> {
        let mut failed = None;
        for log in self.keys.logs_to_read(key, scope) {
            let forgets = {
                let reads = self.log_reads.lock().unwrap();
                if self.uncreated(log)
                    || (!self.keys.awaiting(log) && reads.answered.contains(&(key, log)))
                {
                    continue;
                }
                reads.forgets
            };
            // Marked as read only once it answered: until then, and after one that failed,
            // another seal asks too, rather than judge by what was kept from before.
            match self.bounded_read(log).await {
                Ok(()) => {
                    let mut reads = self.log_reads.lock().unwrap();
                    if reads.forgets == forgets {
                        reads.answered.insert((key, log));
                    }
                }
                Err(error @ ClientError::Newer(_)) => failed = Some(error),
                Err(error) if error.is_for_now() => {
                    failed.get_or_insert(error);
                }
                Err(_) => {}
            }
        }
        failed
    }

    /// Whether a log `outdated` judges `key`, of `scope`, by still falls short of a lowering this
    /// device appended to it (`KeyBook::awaiting`): every epoch it judges, any minted now too, is
    /// outdated until a read shows the lowering.
    fn awaiting(&self, key: Uuid, scope: Uuid) -> bool {
        self.keys
            .logs_to_read(key, scope)
            .into_iter()
            .any(|log| self.keys.awaiting(log))
    }

    /// Whether `key`, which something of `block` about to leave this device is sealed under, is
    /// outdated (`KeyBook::outdated`): the one rule a commit, a log entry and an object go by.
    /// Each log is read first as `outdated` reads them, and what cannot be judged is not sent: a
    /// scope that cannot be told, or a log whose read failed only for now, is the error.
    pub(crate) async fn key_outdated(&self, block: Uuid, key: Uuid) -> Result<bool, ClientError> {
        if self.local {
            return Ok(false);
        }
        let summary = match self.refs.summary(block) {
            Some(kept) => kept,
            None => self.summary(block).await?,
        };
        self.key_outdated_in(key, scope_of(&summary)?).await
    }

    /// `key_outdated` of a key of a block in `scope`: one made here that no server has
    /// (`KeyBook::unmade`) opens to no one else.
    async fn key_outdated_in(&self, key: Uuid, scope: Uuid) -> Result<bool, ClientError> {
        if self.keys.unmade(key) {
            return Ok(true);
        }
        match self.outdated_reading(key, scope).await {
            (_, Some(error)) => Err(error),
            (outdated, None) => Ok(outdated),
        }
    }

    /// The block `hash` is an object of, when it is sealed under an outdated key of it
    /// (`Peer::key_outdated`): an object not sealed, or under a key it cannot place, is none. One
    /// whose block's scope cannot be told counts as outdated.
    pub(crate) async fn object_outdated(&self, hash: Hash) -> Result<Option<Uuid>, ClientError> {
        let Ok(key) = self.commits.vault().sealed_under(hash) else {
            return Ok(None);
        };
        let Some(block) = self.keys.block_of(key) else {
            return Ok(None);
        };
        match self.key_outdated(block, key).await {
            Ok(outdated) => Ok(outdated.then_some(block)),
            Err(error) if error.is_for_now() => Err(error),
            Err(_) => Ok(Some(block)),
        }
    }

    /// Gives `scope`, whose key at hand is outdated, a new epoch: from the highest scope above
    /// it whose newest key is outdated too (`rotation_top`), so one rotation covers them all, or
    /// from `scope` when that one cannot be rotated from here.
    async fn rotate_outdated(&self, scope: Uuid) -> Result<(), ClientError> {
        let top = self.rotation_top(scope).await;
        match Box::pin(self.rotate(top)).await {
            Err(error) if top != scope && !error.is_for_now() => Box::pin(self.rotate(scope)).await,
            rotated => rotated,
        }
    }

    /// `scope`, or the highest scope above it, up the scopes this device holds keys of, whose
    /// newest key is outdated as `scope`'s is. A demotion outdates every scope under the escrow
    /// at once, and a scope's new epoch is wrapped under the one above it,
    /// which must be new too: rotating from below would rotate each scope above again for each
    /// level, where rotating from the top once rotates every scope under it.
    pub(super) async fn rotation_top(&self, scope: Uuid) -> Uuid {
        let mut top = scope;
        for _ in 0..crate::keys::MAX_PATH {
            let Some(above) = self.scope_above(top).await else {
                break;
            };
            let Some(key) = self.keys.scope_key(above) else {
                break;
            };
            if above == top || !self.outdated(key, above).await {
                break;
            }
            top = above;
        }
        top
    }

    /// The scope `scope`'s key is wrapped under, from the summaries kept here or the server's:
    /// none for a block at the top.
    async fn scope_above(&self, scope: Uuid) -> Option<Uuid> {
        let summary = match self.refs.summary(scope) {
            Some(kept) => kept,
            None => self.summary(scope).await.ok()?,
        };
        let BlockParent::Block(parent) = parent_of(&summary).ok()? else {
            return None;
        };
        let summary = match self.refs.summary(parent) {
            Some(kept) => kept,
            None => self.summary(parent).await.ok()?,
        };
        scope_of(&summary).ok()
    }

    /// `checked_access`, or for the organization's id `checked_organization`, given up after
    /// `LOG_READ_LIMIT`, so one that does not arrive holds nothing else up: new content is sealed
    /// by what was kept of the log (`sealing_key`), and what would leave under the key waits
    /// (`key_outdated`).
    async fn bounded_read(&self, block: Uuid) -> Result<(), ClientError> {
        const READING: ClientError = ClientError::TimedOut("reading an access log");
        if self.unanswered_logs.lock().unwrap().contains(&block) {
            return Err(READING);
        }
        let clock = self.connection().clock().clone();
        let read = std::pin::pin!(async {
            match block == self.organization {
                true => self.checked_organization().await.map(|_| ()),
                false => self.checked_access(block).await.map(|_| ()),
            }
        });
        match futures_util::future::select(read, clock.sleep(LOG_READ_LIMIT)).await {
            futures_util::future::Either::Left((read, _)) => read,
            futures_util::future::Either::Right(_) => {
                if self.draining.load(std::sync::atomic::Ordering::SeqCst) > 0 {
                    self.unanswered_logs.lock().unwrap().insert(block);
                }
                Err(READING)
            }
        }
    }

    /// The newest scope key of `scope` this device holds; one its log outdates (as
    /// `sealing_key` finds a data key) is wrapped under no more, so the scope gets a new epoch
    /// first.
    async fn scope_key(&self, scope: Uuid) -> Result<Uuid, ClientError> {
        let key = match self.keys.scope_key(scope) {
            Some(key) => key,
            None => {
                self.refresh_keys(Some(vec![scope])).await?;
                self.keys
                    .scope_key(scope)
                    .ok_or(ClientError::Locked(scope))?
            }
        };
        let (outdated, failed) = self.outdated_reading(key, scope).await;
        if let Some(error @ ClientError::Newer(_)) = failed {
            return Err(error);
        }
        if outdated {
            // As `sealing_key_for`: no epoch minted now would be current.
            if self.awaiting(key, scope) {
                return Err(failed.unwrap_or(ClientError::Locked(scope)));
            }
            self.rotate_outdated(scope)
                .await
                .map_err(|error| match error.is_for_now() {
                    true => error,
                    false => ClientError::Locked(scope),
                })?;
            return self
                .keys
                .scope_key(scope)
                .filter(|key| !self.keys.outdated(*key, scope))
                .ok_or(ClientError::Locked(scope));
        }
        Ok(key)
    }

    /// The key a block made or moved under `parent` is wrapped under: its scope's, once the
    /// signed parent records place `parent` under that scope (`signed_below`).
    async fn scope_key_under(&self, parent: Uuid) -> Result<Uuid, ClientError> {
        Ok(self.scope_under(parent).await?.1)
    }

    /// The scope `parent` lies in and its key, once the signed parent records place `parent`
    /// under it.
    async fn scope_under(&self, parent: Uuid) -> Result<(Uuid, Uuid), ClientError> {
        let summary = self.summary(parent).await?;
        self.note(std::slice::from_ref(&summary));
        let scope = scope_of(&summary)?;
        self.signed_below(parent, scope).await?;
        Ok((scope, self.scope_key(scope).await?))
    }

    /// `scope_key_under` for a creation, which is never refused offline: where the logs cannot
    /// be read, as offline, or as the server has none where a creation that waits does not read,
    /// the scope the kept summary names is taken, and the creation is marked to be checked so
    /// before it is sent (`Creation::unchecked`, `Peer::send_creation`). Answers the
    /// key and whether that is so.
    pub(crate) async fn scope_key_making(&self, parent: Uuid) -> Result<(Uuid, bool), ClientError> {
        let summary = self.summary(parent).await?;
        self.note(std::slice::from_ref(&summary));
        let scope = scope_of(&summary)?;
        let unchecked = match self.signed_below(parent, scope).await {
            Err(error) if error.is_unreachable() => true,
            Err(error) if error.is_lost_access() && self.made_in_unread(parent) => true,
            checked => {
                checked?;
                false
            }
        };
        Ok((self.scope_key(scope).await?, unchecked))
    }

    /// Whether the creation of `block`, or of one it waits to be made in, waits and does not read:
    /// the server has no log of that one, nor does this device say where it lies.
    fn made_in_unread(&self, block: Uuid) -> bool {
        let mut at = Some(block);
        for _ in 0..be_block_keys::MAX_ANCESTRY {
            let Some(block) = at.filter(|block| self.refs.creating(*block)) else {
                return false;
            };
            if self.refs.creation_placement(block).is_none() {
                return true;
            }
            let summary = self.refs.summary(block);
            at = summary.and_then(|summary| summary.parent?.block());
        }
        false
    }

    /// A new block's data key and the rows it makes, and whether the scope it is wrapped under
    /// was taken unchecked (`scope_key_making`).
    async fn new_keys(
        &self,
        block: Uuid,
        parent: BlockParent,
        owner_only: bool,
        kept: (&KeyBook, &[Uuid]),
    ) -> Result<(Uuid, KeySet, bool), ClientError> {
        let under = match parent {
            BlockParent::Block(parent) if !owner_only => Some(self.scope_key_making(parent).await?),
            _ => None,
        };
        let unchecked = under.is_some_and(|(_, unchecked)| unchecked);
        let scope = self.scope_made(block, under, owner_only)?;
        let (data, keys) = self.keys_under(block, scope, kept)?;
        Ok((data, keys, unchecked))
    }

    /// The keys of `block`, which is made or carried here: the data keys `kept` of a book of this
    /// device, which its content is sealed under already (`KeyBook::keep_data`), and one made now
    /// after them, all under the key `scope`, made with the keys beside it. The data key made comes
    /// with them.
    fn keys_under(
        &self,
        block: Uuid,
        (scope, mut keys): (Uuid, KeySet),
        (from, kept): (&KeyBook, &[Uuid]),
    ) -> Result<(Uuid, KeySet), ClientError> {
        keys.extend(self.keys.keep_data(from, block, kept, scope)?);
        let (data, more) = self.keys.mint_data(block, scope)?;
        keys.extend(more);
        Ok((data, keys))
    }

    pub async fn read_manifest(&self, manifest: &Manifest) -> Result<Vec<u8>, ClientError> {
        self.fetch_range(manifest, 0, u64::MAX).await?;
        self.retrying(|| Ok(self.commits.vault().read(manifest)?))
            .await
    }

    /// The tree of parts a commit this device holds was saved in, without its bytes: what a
    /// save just made reads its parts as (`Part::saved_as`).
    pub fn outline_of(&self, commit: CommitId) -> Result<Option<LoadedPart>, ClientError> {
        let commit = self.commits.get(commit)?;
        Ok(self.commits.vault().outline(&commit.manifest)?)
    }

    /// The stored form and the parts it was saved in, for `BlockContent::from_stored`.
    pub async fn load_manifest(&self, manifest: &Manifest) -> Result<Stored, ClientError> {
        self.fetch_range(manifest, 0, u64::MAX).await?;
        self.retrying(|| Ok(self.commits.vault().load(manifest)?))
            .await
    }

    /// The stored form as a replica loads it (`Vault::load_content`), fetching no more than that:
    /// opening a large payload costs the tree's depth.
    pub async fn load_content(&self, manifest: &Manifest) -> Result<Stored, ClientError> {
        self.fetch_content(manifest).await?;
        self.retrying(|| Ok(self.commits.vault().load_content(manifest)?))
            .await
    }

    /// Fetches what `load_content` reads: the content's own nodes and the objects on the path to
    /// its first part's end, never the nodes the vault split a large part over, and the rest where
    /// that part is no head of a payload.
    async fn fetch_content(&self, manifest: &Manifest) -> Result<(), ClientError> {
        let vault = self.commits.vault();
        loop {
            let missing = vault.missing_outline(manifest)?;
            if missing.is_empty() {
                break;
            }
            self.fetch(&missing).await?;
        }
        let end = (vault.outline(manifest)?).map_or(0, |root| root.first_end());
        self.fetch_range(manifest, 0, end).await?;
        if end == manifest.length() {
            return Ok(());
        }
        let first = self.retrying(|| Ok(vault.read_range(manifest, 0, end)?));
        match Stored::is_head(&first.await?) {
            true => Ok(()),
            false => self.fetch_range(manifest, end, u64::MAX).await,
        }
    }

    /// Whether `part`'s top object is sealed under a key of `block`, as this device placed that
    /// key (`KeyBook::block_of`). An object this device does not hold is fetched only if the
    /// server says `block` holds it, so a part of another block is told apart without fetching
    /// any of it; one the server does not have for `block` is not of it.
    pub async fn is_part_of(
        &self,
        part: be_lib_parts::PartRef,
        block: Uuid,
    ) -> Result<bool, ClientError> {
        let hash = part.hash();
        let store = self.commits.vault().store();
        if !store.has(hash)? {
            self.try_fetch_held_by(block, &[hash]).await?;
            if !store.has(hash)? {
                return Ok(false);
            }
        }
        Ok(self.block_of_part(part).await? == Some(block))
    }

    /// The block of the key `part`'s top object is sealed under, as this device placed that
    /// key (`KeyBook::block_of`), fetching the object if it is not held: none for a key this
    /// device does not place. To ask whether a part is one block's, `is_part_of` fetches
    /// nothing of another's.
    pub async fn block_of_part(
        &self,
        part: be_lib_parts::PartRef,
    ) -> Result<Option<Uuid>, ClientError> {
        let hash = part.hash();
        if !self.commits.vault().store().has(hash)? {
            self.fetch(&[hash]).await?;
        }
        let key = self.commits.vault().sealed_under(hash)?;
        Ok(self.keys.block_of(key))
    }

    /// A range of a saved part's bytes, fetching only the objects under it.
    pub async fn read_part(
        &self,
        part: be_lib_parts::PartRef,
        offset: u64,
        length: u64,
    ) -> Result<Vec<u8>, ClientError> {
        let manifest = Manifest {
            content_type: Uuid::nil(),
            root: Some(part),
        };
        self.read_span(&manifest, offset, length).await
    }

    /// Fetches the objects of the manifest tree under a range of the stored form, a level of
    /// nodes at a time.
    async fn fetch_range(
        &self,
        manifest: &Manifest,
        offset: u64,
        length: u64,
    ) -> Result<(), ClientError> {
        loop {
            let missing = self
                .commits
                .vault()
                .missing_objects(manifest, offset, length)?;
            if missing.is_empty() {
                return Ok(());
            }
            self.fetch(&missing).await?;
        }
    }

    /// Every object of a manifest tree, fetching the nodes this peer lacks but not the chunks.
    pub async fn objects_of(&self, manifest: &Manifest) -> Result<Vec<Hash>, ClientError> {
        self.fetch_nodes(manifest).await?;
        Ok(self.commits.vault().objects(manifest)?)
    }

    async fn fetch_nodes(&self, manifest: &Manifest) -> Result<(), ClientError> {
        loop {
            let missing = self.commits.vault().missing_nodes(manifest)?;
            if missing.is_empty() {
                return Ok(());
            }
            self.fetch(&missing).await?;
        }
    }

    /// What a commit of `block` references: `Commit::references` (the content's own and its
    /// metadata's) and then those of the parts of its manifest tree, resolved, each once. Reading
    /// it fetches the commit's nodes, never its chunks.
    pub async fn references_of(
        &self,
        block: Uuid,
        commit: &Commit,
    ) -> Result<Vec<Uuid>, ClientError> {
        self.fetch_nodes(&commit.manifest).await?;
        let parts = self.commits.vault().references(&commit.manifest)?;
        let mut references = commit.references.clone();
        references.extend(self.resolve(block, parts, &commit.references));
        Ok(deduplicated(references))
    }

    /// What `summary`'s block references, in its order, as its content says: no summary names
    /// it. Read from the newest commit this device has of the block (one waiting in the outbox
    /// first, else the head the summary names) by `references_of`, fetching what it does not
    /// hold, so offline it answers only for content this device kept; for a block with no
    /// content yet, from its metadata.
    pub async fn content_references(
        &self,
        summary: &BlockSummary,
    ) -> Result<Vec<Uuid>, ClientError> {
        let block = summary.id;
        let head = match self.is_attached() {
            true => None,
            false => self.held_head(block),
        };
        match head.or_else(|| self.head_of(summary)) {
            Some(head) => {
                let commit = self.load_head(block, head).await?;
                self.references_of(block, &commit).await
            }
            None => {
                let metadata = self.metadata_of_summary(summary).await?;
                Ok(deduplicated(self.resolve(
                    block,
                    metadata.references(),
                    &[],
                )))
            }
        }
    }

    /// The blocks `block`'s content references that this device knows of, from what it holds:
    /// a local account's answer to `Listing::References`, and an offline one's when it kept the
    /// block's content, and whether those are all it references. None when it holds no summary of
    /// the block it may view, or cannot read its content.
    async fn references_here(&self, block: Uuid) -> Option<(Vec<BlockSummary>, bool)> {
        let summary = self
            .refs
            .summary(block)
            .filter(|summary| summary.access.can_view())?;
        let references = self.content_references(&summary).await.ok()?;
        let mut known = Vec::new();
        let mut all = true;
        for reference in references {
            match self.refs.summary(reference) {
                Some(summary) if summary.access.can_know_exists() => known.push(summary),
                Some(_) => {}
                None => all = false,
            }
        }
        known.sort_by_key(|summary| summary.id);
        known.dedup_by_key(|summary| summary.id);
        Some((known, all))
    }

    /// The deleted blocks as this device has them, which no server tells it of: those put nowhere,
    /// and those the content of their parent names no more, nor does it wait to
    /// (`be_block_graph::Unplaced`). What lies in a parent whose content cannot be read is where
    /// its summary says (`refs::lies_in`). Like `backrefs_here`, it reads the head of every block
    /// with others in it.
    async fn deleted_here(&self) -> Vec<BlockSummary> {
        let mut deleted = Vec::new();
        let mut inside: HashMap<Uuid, Vec<BlockSummary>> = HashMap::new();
        for summary in self.refs.summaries() {
            match summary.parent {
                _ if !summary.access.can_know_exists() => {}
                Some(BlockParent::Block(parent)) => inside.entry(parent).or_default().push(summary),
                Some(BlockParent::Detached) => deleted.push(summary),
                Some(BlockParent::Root) | None => {}
            }
        }
        for (parent, children) in inside {
            let parent = (self.refs.summary(parent)).filter(|parent| parent.access.can_view());
            let (named, over) = match &parent {
                Some(parent) if parent.content_type == be_block_graph::UNFILED_TYPE => continue,
                Some(parent) => (
                    self.content_references(parent).await.ok(),
                    self.head_of(parent),
                ),
                None => (None, None),
            };
            let named: Option<HashSet<Uuid>> = named.map(|named| named.into_iter().collect());
            deleted.extend(children.into_iter().filter_map(|child| {
                let left_out = match &named {
                    Some(named) => {
                        !named.contains(&child.id)
                            && child.unplaced != Some(be_block_graph::Unplaced { over })
                    }
                    None => crate::refs::lies_in(Listing::Deleted, &child) == Some(true),
                };
                left_out.then_some(BlockSummary {
                    held: false,
                    unplaced: None,
                    ..child
                })
            }));
        }
        deleted.sort_by_key(|summary| summary.id);
        deleted
    }

    /// The blocks this device holds whose content references `block`: a local account's answer
    /// to `Listing::Backrefs`, which has no server keeping references. One whose content cannot
    /// be read is left out. It reads every head the account holds, each from the local store:
    /// a local account is one person's blocks on one device, and nothing lists its backrefs
    /// often enough yet to want them kept.
    async fn backrefs_here(&self, block: Uuid) -> Vec<BlockSummary> {
        let mut found = Vec::new();
        for summary in self.refs.summaries() {
            if summary.access.can_view()
                && self
                    .content_references(&summary)
                    .await
                    .is_ok_and(|references| references.contains(&block))
            {
                found.push(summary);
            }
        }
        found
    }

    /// What the server holds for `block`'s `commit` (`held_by`) and what that references.
    async fn held_and_listed(
        &self,
        block: Uuid,
        commit: &Commit,
    ) -> Result<(Vec<Hash>, Vec<Uuid>), ClientError> {
        Ok((
            self.held_by(commit).await?,
            self.references_of(block, commit).await?,
        ))
    }

    /// The objects the server holds for a commit besides the commit itself: its manifest
    /// tree's, and for a merge each other parent and its tree's, as `seal` lists them.
    async fn held_by(&self, commit: &Commit) -> Result<Vec<Hash>, ClientError> {
        let mut held = self.objects_of(&commit.manifest).await?;
        for parent in commit.parents.iter().skip(1) {
            held.push(parent.hash());
            held.extend(
                self.objects_of(&self.load_reached(*parent).await?.manifest)
                    .await?,
            );
        }
        Ok(held)
    }

    pub async fn write_content<'a>(
        &self,
        block: Uuid,
        content_type: Uuid,
        parts: impl Into<Part<'a>>,
    ) -> Result<Manifest, ClientError> {
        let key = self.sealing_key(block).await?;
        self.write_content_under(key, content_type, parts).await
    }

    /// The content of `manifest` as a commit of `block` made now would name it: the same, but for
    /// the parts sealed under another key, which are sealed again and kept on this device.
    pub async fn sealed_for(
        &self,
        block: Uuid,
        manifest: Manifest,
    ) -> Result<Manifest, ClientError> {
        let parts = manifest
            .root
            .map_or_else(|| Part::from(Vec::new()), Part::Reused);
        self.write_content_kept(block, manifest.content_type, parts)
            .await
    }

    /// `write_content` for a commit headed for the outbox (`prepare_write`): written here and
    /// uploaded only with that commit, which is judged before it is sent, so offline it takes
    /// the key at hand (`sealing_key_kept`).
    async fn write_content_kept<'a>(
        &self,
        block: Uuid,
        content_type: Uuid,
        parts: impl Into<Part<'a>>,
    ) -> Result<Manifest, ClientError> {
        let key = self.sealing_key_kept(block).await?;
        self.write_content_under(key, content_type, parts).await
    }

    async fn write_content_under<'a>(
        &self,
        key: Uuid,
        content_type: Uuid,
        parts: impl Into<Part<'a>>,
    ) -> Result<Manifest, ClientError> {
        let parts = parts.into();
        let vault = self.commits.vault();
        // A reused part this device never read (one another device put) names its key in its
        // top object alone: fetch those first, so only a part sealed under another key is
        // fetched whole.
        let tops: Vec<Hash> = vault
            .stale_parts(key, &parts)?
            .iter()
            .map(|part| part.hash())
            .collect();
        self.fetch(&tops).await?;
        let stale = vault.stale_parts(key, &parts)?;
        for part in stale {
            let manifest = Manifest {
                content_type,
                root: Some(part),
            };
            self.fetch_range(&manifest, 0, u64::MAX).await?;
        }
        Ok(vault.write(key, content_type, parts)?)
    }

    pub fn account(&self) -> Uuid {
        self.account
    }

    pub fn organization(&self) -> Uuid {
        self.organization
    }

    /// The members no record in the organization's log signed in yet, as key work last listed
    /// them: every such member, to an administrator; this account alone, to a member it names,
    /// whose escrow wraps administrators do not open until one is.
    pub fn unsigned_members(&self) -> Vec<Uuid> {
        self.unsigned.lock().unwrap().clone()
    }

    pub fn role(&self) -> OrganizationRole {
        self.session.lock().unwrap().0
    }

    pub fn token(&self) -> String {
        self.token.lock().unwrap().clone()
    }

    pub fn commits(&self) -> &CommitStore<S> {
        &self.commits
    }

    pub fn connection(&self) -> Arc<Connection> {
        OPENING
            .with_borrow(Clone::clone)
            .unwrap_or_else(|| self.connection.lock().unwrap().clone())
    }

    /// Whether `block`'s local edits were discarded and no join has said since that this
    /// account may edit it (`refs::Dropped`): nothing typed into it would be kept or sealed.
    pub fn discarded(&self, block: Uuid) -> bool {
        self.refs.discarded(block)
    }

    /// Keeps `picture`, drawn of `block`'s content `source`, as a thumbnail this device keeps
    /// for itself (`Refs::keep_local_thumbnail`): sealed under the block's current key, so it
    /// is no more readable at rest than the block, and never synced.
    pub fn keep_local_thumbnail(
        &self,
        block: Uuid,
        source: &[u8],
        picture: &[u8],
    ) -> Result<(), ClientError> {
        let key = self
            .current_key(block)
            .ok_or(ClientError::Store(StoreError::MissingKey(block)))?;
        let sealed = self.commits.vault().seal(key, picture)?;
        Ok(self
            .refs
            .keep_local_thumbnail(block, source.to_vec(), sealed)?)
    }

    /// Forgets the thumbnail this device keeps for itself of `block`: this account may no
    /// longer read it.
    pub fn forget_local_thumbnail(&self, block: Uuid) -> Result<(), ClientError> {
        Ok(self.refs.forget_local_thumbnail(block)?)
    }

    /// The thumbnail this device keeps for itself of `block` (`keep_local_thumbnail`): the
    /// content it shows and the picture. One sealed under a key other than the block's current
    /// one (its keys rotated) or that no longer opens is forgotten.
    pub fn local_thumbnail(&self, block: Uuid) -> Option<(Vec<u8>, Vec<u8>)> {
        let (source, sealed) = self.refs.local_thumbnail(block)?;
        let current = be_block_store::sealed_key(&sealed).ok() == self.current_key(block);
        match current.then(|| self.open_for(block, &sealed)) {
            Some(Ok(picture)) => Some((source, picture)),
            _ => {
                let _ = self.refs.forget_local_thumbnail(block);
                None
            }
        }
    }

    /// No replica holds what was discarded of `block` any more (`discard_unsent`), so it
    /// may be edited on, if this account may edit it.
    pub fn replica_gone(&self, block: Uuid) {
        self.refs.replica_gone(block);
    }

    /// Every block whose local edits were discarded as access to it was lost, and that the server has
    /// not said since that this account may edit, as the refs database keeps them across restarts.
    pub fn all_discarded(&self) -> Vec<Uuid> {
        self.refs.all_discarded()
    }

    /// Joins `block`'s session (`Connection::join_session`). The server answers whether this
    /// account may edit it: once it may, edits of it are kept again where they were discarded
    /// (`refs::Dropped`), since a listing this device holds may be older than its access.
    pub async fn join_session(
        &self,
        block: Uuid,
        tag: Hash,
    ) -> Result<
        (
            ClientId,
            be_block_protocol::SessionState,
            Option<be_block_protocol::Journal>,
        ),
        ClientError,
    > {
        let (client, state, journal, may_edit) = self
            .connection()
            .join_session(self.organization, block, tag)
            .await?;
        if may_edit {
            self.refs.may_edit_again(block)?;
        }
        Ok((client, state, journal))
    }

    /// Whether `descendant` has `ancestor` in its history (a commit is its own ancestor),
    /// fetching only the commits that takes (`DescentWalk`). A walk stopped by history the server
    /// thinned away answers no: it cannot say yes.
    pub async fn descends(
        &self,
        descendant: CommitId,
        ancestor: CommitId,
    ) -> Result<bool, ClientError> {
        let hashes = |ids: &[CommitId]| -> Vec<Hash> { ids.iter().map(|id| id.hash()).collect() };
        let mut walk = DescentWalk::new(descendant, ancestor);
        loop {
            let (frontier, behind) = (hashes(walk.frontier()), hashes(walk.behind()));
            // What is behind the ancestor only saves reading: the walk goes on without what of it
            // cannot be fetched, as another device's commit offline.
            let (fetched, _) = futures_util::future::join(
                self.try_fetch_all(&frontier),
                self.try_fetch_all(&behind),
            )
            .await;
            fetched?;
            if let Some(descent) = walk.step(&self.commits)? {
                return Ok(descent == Descent::Yes);
            }
        }
    }

    /// Takes `walk` (`MergeBaseWalk`) to where its two heads meet, fetching only the commits it
    /// reaches, a level of both sides in one round of requests.
    pub async fn merge_base(&self, walk: &mut MergeBaseWalk) -> Result<MergeBase, ClientError> {
        loop {
            let frontier: Vec<_> = walk.frontier().map(CommitId::hash).collect();
            self.try_fetch_all(&frontier).await?;
            if let Some(found) = walk.step(&self.commits)? {
                return Ok(found);
            }
        }
    }

    pub fn local_head(&self, block: Uuid) -> Option<CommitId> {
        self.refs.head(block)
    }

    /// The blocks the search indexer let go after their commit could not be read, kept on this
    /// device across restarts (projects/be3/guides/blocks/host.md, "Catching up").
    pub fn let_go_blocks(&self) -> Vec<(Uuid, Option<ListedBlock>)> {
        self.refs.let_go_blocks()
    }

    /// Keeps `block` as one the search indexer let go, with what a catch-up listed of it.
    pub fn let_go(&self, block: Uuid, listed: Option<ListedBlock>) -> Result<(), ClientError> {
        Ok(self.refs.let_go(block, listed)?)
    }

    /// Forgets `block` as one the search indexer let go: it was read, or is no longer indexed.
    pub fn forget_let_go(&self, block: Uuid) -> Result<(), ClientError> {
        Ok(self.refs.forget_let_go(block)?)
    }

    /// The newest head this device knows of `summary`'s block: its own commit while one waits in
    /// the outbox, which no summary names, else the head `summary` names, unless this device
    /// already knows a newer one the server took (`behind`): an answer read before a publish of
    /// this device's and taken after it. None for a reader who may not view the block, whom the
    /// server names no head.
    pub fn head_of(&self, summary: &BlockSummary) -> Option<CommitId> {
        if !summary.access.can_view() {
            return None;
        }
        if let Some(head) = self.waiting_head(summary.id) {
            return Some(head);
        }
        self.known_remote_head(summary.id)
            .filter(|known| summary.head.is_none_or(|head| self.behind()(head, *known)))
            .or(summary.head)
    }

    /// This device's own commit of `block` while one waits in the outbox, or something that does
    /// not read, which may be one.
    fn waiting_head(&self, block: Uuid) -> Option<CommitId> {
        use crate::refs::Op::{Publish, Unread};
        let waits = self.refs.pending_for(block, |ops| {
            let mut ours = ops.filter(|(_, op)| matches!(op, Publish(_) | Unread(_)));
            ours.next().is_some()
        });
        waits.then(|| self.local_head(block)).flatten()
    }

    /// Whether the server's head of `block`, as this device knows it, has moved on past `head`
    /// (`behind`): a moved head this device published on top of before it was taken. The host
    /// skips such a head for an open block's replica on the assumption that only the replica
    /// publishes on an open, readable block: any path that publishes on one from outside it must
    /// tell the replica itself.
    pub fn superseded(&self, block: Uuid, head: CommitId) -> bool {
        self.known_remote_head(block)
            .is_some_and(|known| known != head && self.behind()(head, known))
    }

    /// The newest organization sequence this device knows of, by any summary or listing read.
    pub fn newest_sequence(&self) -> u64 {
        self.refs.newest_sequence()
    }

    pub fn known_remote_head(&self, block: Uuid) -> Option<CommitId> {
        self.refs.remote(block)
    }

    /// Whether the server or this device last named `commit` as `block`'s head.
    pub fn is_known_head(&self, block: Uuid, commit: CommitId) -> bool {
        let summary = self.refs.summary(block).and_then(|summary| summary.head);
        [
            self.known_remote_head(block),
            self.local_head(block),
            summary,
        ]
        .contains(&Some(commit))
    }

    /// Notes that the server's head of `block` moved to `head`, as its session told.
    pub fn heard_head(&self, block: Uuid, head: CommitId) -> Result<(), ClientError> {
        Ok(self.refs.set_remote(block, head, self.behind())?)
    }

    pub fn remember(&self, block: Uuid, head: CommitId) -> Result<(), ClientError> {
        Ok(self.refs.set_head(block, head)?)
    }

    pub async fn create<C: BlockContent>(&self, parent: BlockParent) -> Result<Uuid, ClientError> {
        self.create_with_id::<C>(Uuid::now_v7(), parent).await
    }

    pub async fn create_with_id<C: BlockContent>(
        &self,
        block: Uuid,
        parent: BlockParent,
    ) -> Result<Uuid, ClientError> {
        self.create_block(
            block,
            C::CONTENT_TYPE,
            parent,
            &BlockMetadata::default(),
            false,
        )
        .await
        .map(|summary| summary.id)
    }

    /// Makes a block. With `owner_only`, only this account reads it, on any of its devices: its
    /// own scope root, whose key is sealed to this account alone and never escrowed
    /// (`KindVisibility::Owner`), made only in this account's own settings.
    pub async fn create_block(
        &self,
        block: Uuid,
        content_type: Uuid,
        parent: BlockParent,
        metadata: &BlockMetadata,
        owner_only: bool,
    ) -> Result<BlockSummary, ClientError> {
        // A local account makes the block here (`keep_creation`).
        if self.local {
            return self
                .keep_creation(block, content_type, parent, metadata, owner_only)
                .await;
        }
        let (creation, made) = self
            .creation(block, content_type, parent, metadata, owner_only)
            .await?;
        // A parent whose creation waits in the outbox, or was set aside, is not on the server: this
        // one waits behind it, or is set aside with it as the outbox drains. One whose scope was taken unchecked goes only through the outbox, which
        // checks it before sending (`Creation::unchecked`).
        if let BlockParent::Block(above) = parent
            && (self.uncreated(above) || creation.unchecked)
        {
            return self.create_locally(creation, made);
        }
        let response = crate::ask(be_block_protocol::write_all::<
            be_block_protocol::BlockSummary,
            _,
        >(
            &self.connection(),
            Some(self.organization),
            creation.ops(),
        ))
        .await;
        // Refused, the root made for it is let go as `made` drops; unless another device of this
        // account made the block under the id first, whose log starts at the same root.
        let response = match response {
            Err(error) if error.is_unreachable() => return self.create_locally(creation, made),
            Err(ClientError::Refused(ErrorCode::BlockAlreadyExists, message)) => {
                if self.made_here(&creation).await? {
                    made.taken()?;
                }
                return Err(ClientError::Refused(ErrorCode::BlockAlreadyExists, message));
            }
            response => response?,
        };
        made.taken()?;
        self.recorded(&creation.keys);
        self.note(std::slice::from_ref(&response));
        self.escrow_created(&creation.keys).await;
        Ok(response)
    }

    /// Makes a block on this device and keeps its creation in the outbox, for the drain to send
    /// in order with what comes after it (projects/be3/guides/blocks/client.md, "Saving and the outbox").
    pub async fn keep_creation(
        &self,
        block: Uuid,
        content_type: Uuid,
        parent: BlockParent,
        metadata: &BlockMetadata,
        owner_only: bool,
    ) -> Result<BlockSummary, ClientError> {
        // A local account refuses a second block under an id it holds, as a server does.
        if self.local && self.refs.summary(block).is_some() {
            return Err(ClientError::Refused(
                ErrorCode::BlockAlreadyExists,
                format!("block {block} already exists"),
            ));
        }
        let (creation, made) = self
            .creation(block, content_type, parent, metadata, owner_only)
            .await?;
        self.create_locally(creation, made)
    }

    async fn creation(
        &self,
        block: Uuid,
        content_type: Uuid,
        parent: BlockParent,
        metadata: &BlockMetadata,
        owner_only: bool,
    ) -> Result<(Creation, MadeRoot<'_>), ClientError> {
        // Failing from here on, the root made for it is let go as `made` drops.
        let (root, placement, made) = self.new_log(block, parent).await?;
        let (key, keys, unchecked) = self
            .new_keys(block, parent, owner_only, (&self.keys, &[]))
            .await?;
        let references = bounded(deduplicated(self.resolve(
            block,
            metadata.references(),
            &[],
        )))?;
        let metadata = self.commits.vault().seal(key, &metadata.encode())?;
        let creation = Creation {
            block,
            content_type,
            parent,
            metadata,
            references,
            key,
            keys,
            owner_only,
            root,
            placement,
            unchecked,
        };
        Ok((creation, made))
    }

    /// The first two entries of a new block's access log, signed by this account: its root,
    /// pinned here before the block's keys are made, which carry it; and the parent record
    /// placing it at `parent` (`placement`). The root and the log kept at it stay in memory
    /// until a server takes the creation or the outbox keeps it, and are let go if neither
    /// does (`MadeRoot`).
    pub(crate) async fn new_log(
        &self,
        block: Uuid,
        parent: BlockParent,
    ) -> Result<(Vec<u8>, Vec<u8>, MadeRoot<'_>), ClientError> {
        use be_block_keys::Entry;
        // A block whose log this device holds is there already, though its summary may be
        // gone (forgotten, or its edits discarded): a second root would write over what the
        // device kept of the real log and set its pin at odds with the root its keys carry,
        // so their seals stop opening. Refused before anything is kept, as the server would.
        if self.keys.holds_log(block) {
            return Err(ClientError::Refused(
                ErrorCode::BlockAlreadyExists,
                format!("block {block} already exists"),
            ));
        }
        let placement = self.placement(parent).await?;
        let me = self.keys.account().into_bytes();
        let root = Entry::root(self.keys.identity(), me, self.block_log(block));
        let placed = self.placed(block, root.hash(), placement);
        self.keys.pin_root(block, root.hash());
        self.keys.keep_made(block, root.hash());
        let made = MadeRoot {
            keys: &self.keys,
            refs: &self.refs,
            block,
            root: root.hash(),
            armed: true,
        };
        Ok((root.encode(), placed, made))
    }

    /// The access log of `block`, as its entries name it.
    pub(crate) fn block_log(&self, block: Uuid) -> be_block_keys::LogId {
        be_block_keys::LogId::Block {
            organization: self.organization.into_bytes(),
            block: block.into_bytes(),
        }
    }

    /// The parent record placing a block made here at `placement`: the entry of its log after its
    /// `root`.
    fn placed(
        &self,
        block: Uuid,
        root: be_block_keys::EntryHash,
        placement: be_block_keys::Placement,
    ) -> Vec<u8> {
        use be_block_keys::{Authority, Entry, Parent, Record};
        Entry::sign(
            self.keys.identity(),
            self.keys.account().into_bytes(),
            self.block_log(block),
            Some(root),
            false,
            Record::Parent(Parent {
                placement,
                authority: Authority::Log,
            }),
        )
        .encode()
    }

    /// Where `parent` is, as a parent record placing a block there names it: under a block,
    /// with the root of its log this device pinned in full (made here, or carried by a trusted
    /// key of it), never one the server serves, so the logs above a block are checked from roots
    /// its own records carry (projects/be3/guides/blocks/keys.md, "Parent records").
    async fn placement(
        &self,
        parent: BlockParent,
    ) -> Result<be_block_keys::Placement, ClientError> {
        use be_block_keys::Placement;
        let above = match parent {
            BlockParent::Root => return Ok(Placement::Top),
            BlockParent::Detached => return Ok(Placement::Detached),
            BlockParent::Block(above) => above,
        };
        // A root not pinned here may come with the keys the server holds for `above`: one that
        // cannot be asked for is not known missing, so the caller waits for a connection
        // rather than find the block locked.
        if !matches!(self.keys.root_pin(above), crate::keys::RootPin::Pinned(_)) && !self.local {
            if !self.is_attached() {
                return Err(ClientError::Disconnected("offline".into()));
            }
            self.refresh_keys(Some(vec![above])).await?;
        }
        match self.keys.root_pin(above) {
            crate::keys::RootPin::Pinned(root) => Ok(Placement::Block {
                block: above.into_bytes(),
                root,
            }),
            crate::keys::RootPin::Conflicting => Err(ClientError::Forged(above)),
            crate::keys::RootPin::Weak(_) | crate::keys::RootPin::Unknown => {
                Err(ClientError::Locked(above))
            }
        }
    }

    /// Refuses (`ClientError::Forged`) unless `block` lies at or under `above` as the signed
    /// parent records place it now: walking up from `block`'s log, checked from the root this
    /// device pinned, through each block's last placement, each log checked from the root the
    /// placement under it names, and `above`'s matching the root this device pinned for it. A
    /// block whose creation waits in the outbox or was set aside lies where this device's own record
    /// placed it.
    /// So a key of `block` is never wrapped under a scope key the server only claims is above it
    /// (projects/be3/guides/blocks/keys.md, "Parent records"). A local account has no server to claim anything.
    pub(crate) async fn signed_below(&self, block: Uuid, above: Uuid) -> Result<(), ClientError> {
        use be_block_keys::Placement;
        if block == above || self.local {
            return Ok(());
        }
        let mut placement = match self.pending_placement(block) {
            Some(placement) => placement,
            None => self.checked_access(block).await?.1.placement(),
        };
        for _ in 0..be_block_keys::MAX_ANCESTRY {
            let Some(Placement::Block { block: up, root }) = placement else {
                break;
            };
            let up = Uuid::from_bytes(up);
            match self.keys.root_pin(up) {
                crate::keys::RootPin::Pinned(pinned) | crate::keys::RootPin::Weak(pinned)
                    if pinned != root =>
                {
                    return Err(ClientError::Forged(block));
                }
                crate::keys::RootPin::Conflicting => return Err(ClientError::Forged(block)),
                _ => {}
            }
            if up == above {
                return Ok(());
            }
            // Nothing in an owner-only block is readable under a scope above it.
            if self
                .keys
                .scope_key(up)
                .is_some_and(|key| self.keys.owner_only_covers(key))
            {
                return Err(ClientError::Forged(block));
            }
            placement = match self.pending_placement(up) {
                Some(placement) => placement,
                None => self.checked_from(up, root).await?.placement(),
            };
        }
        Err(ClientError::Forged(block))
    }

    /// Refuses (`ClientError::Forged`) unless `block`'s last placement, as its log checked from
    /// the root this device pinned (or its pending creation) gives it, is under `parent`: one
    /// step of `signed_below`, for each block a listing names below one already checked.
    pub(crate) async fn placed_under(&self, block: Uuid, parent: Uuid) -> Result<(), ClientError> {
        use be_block_keys::Placement;
        if self.local {
            return Ok(());
        }
        let placement = match self.pending_placement(block) {
            Some(placement) => placement,
            None => self.checked_access(block).await?.1.placement(),
        };
        match placement {
            Some(Placement::Block { block: up, root }) if Uuid::from_bytes(up) == parent => {
                match self.keys.root_pin(parent) {
                    crate::keys::RootPin::Pinned(pinned) | crate::keys::RootPin::Weak(pinned)
                        if pinned != root =>
                    {
                        Err(ClientError::Forged(block))
                    }
                    crate::keys::RootPin::Conflicting => Err(ClientError::Forged(block)),
                    _ => Ok(()),
                }
            }
            _ => Err(ClientError::Forged(block)),
        }
    }

    /// Where the parent record of `block`'s creation, waiting in the outbox or set aside,
    /// places it: none when there is no such creation (`Some(None)` for one whose record does not read).
    fn pending_placement(&self, block: Uuid) -> Option<Option<be_block_keys::Placement>> {
        Some(placement_in(&self.refs.creation_placement(block)?))
    }

    /// The log of `block` checked from `root`, which a parent record placing a block under it
    /// names: refused when this device pinned another root for it, and, as `checked_access`
    /// does, when it stops short of what this device kept of it, so a server cannot serve a
    /// device that saw a block move a log cut short before the move.
    async fn checked_from(
        &self,
        block: Uuid,
        root: be_block_keys::EntryHash,
    ) -> Result<be_block_keys::Checked, ClientError> {
        match self.keys.root_pin(block) {
            crate::keys::RootPin::Pinned(pinned) | crate::keys::RootPin::Weak(pinned)
                if pinned != root =>
            {
                return Err(ClientError::Forged(block));
            }
            crate::keys::RootPin::Conflicting => return Err(ClientError::Forged(block)),
            _ => {}
        }
        Ok(self.checked_rooted(block, root).await?.1)
    }

    /// The chain up to the nearest block above the one `checked` is the log of, as its signed
    /// placements give it now, where `account` holds `level` or above: each block with the head
    /// of its log now (`be_block_keys::Authority::Inherited`). None when no block above gives
    /// it, within `be_block_keys::MAX_ANCESTRY`.
    async fn held_above(
        &self,
        checked: &be_block_keys::Checked,
        account: [u8; 16],
        level: be_block_keys::Level,
    ) -> Result<Option<Vec<be_block_keys::Link>>, ClientError> {
        use be_block_keys::{Link, LogKind, Placement};
        let mut chain = Vec::new();
        let mut placement = checked.placement();
        while chain.len() < be_block_keys::MAX_ANCESTRY {
            let Some(Placement::Block { block: up, root }) = placement else {
                return Ok(None);
            };
            let above = self.checked_from(Uuid::from_bytes(up), root).await?;
            chain.push(Link {
                block: up,
                head: above.head,
            });
            if above.holding(LogKind::Block, account, level).is_some() {
                return Ok(Some(chain));
            }
            placement = above.placement();
        }
        Ok(None)
    }

    /// Whether this account may write `block` as its signed logs show now: Edit or above in the
    /// block's own log, or from outside it (`authority_outside`: administering the organization,
    /// or a block above), never the server's word. The one rule for writing on after the logs
    /// changed: resealing an outdated edit (`reseal`) and rotating a tree a demotion outdated
    /// (`rotate_demoted`). A log that does not check, or is not served, shows nothing. One that
    /// cannot be read for now (`ClientError::is_for_now`) is the error.
    pub(super) async fn may_write_signed(&self, block: Uuid) -> Result<bool, ClientError> {
        use be_block_keys::{Level, LogKind};
        let checked = match self.checked_access(block).await {
            Ok((_, checked)) => checked,
            Err(error) if error.is_for_now() => return Err(error),
            Err(_) => return Ok(false),
        };
        let me = self.account.into_bytes();
        if checked.holding(LogKind::Block, me, Level::Edit).is_some() {
            return Ok(true);
        }
        match self.authority_outside(block, &checked, Level::Edit).await {
            Ok(_) => Ok(true),
            Err(error) if error.is_for_now() => Err(error),
            Err(_) => Ok(false),
        }
    }

    /// Where this account's `level` on the block `checked` is the log of comes from outside
    /// that log: administering the organization, as of its log's head, else the nearest block
    /// above that gives it (`held_above`).
    pub(crate) async fn authority_outside(
        &self,
        block: Uuid,
        checked: &be_block_keys::Checked,
        level: be_block_keys::Level,
    ) -> Result<be_block_keys::Authority, ClientError> {
        use be_block_keys::{Authority, LogKind};
        let me = self.keys.account().into_bytes();
        if let Some(pinned) = self.keys.organization_root() {
            let entries = self.organization_log().await?;
            if let Ok(organization) = be_block_keys::check_log(
                be_block_keys::LogId::Organization(self.organization.into_bytes()),
                pinned,
                &entries,
                &|_| None,
            ) && organization
                .holding(LogKind::Organization, me, level)
                .is_some()
            {
                return Ok(Authority::Organization(organization.head));
            }
        }
        match self.held_above(checked, me, level).await? {
            Some(chain) => Ok(Authority::Inherited(chain)),
            None => Err(ClientError::Refused(
                ErrorCode::PermissionDenied,
                format!("this account does not hold {level:?} on block {block}"),
            )),
        }
    }

    /// The block's access log, root first, once it checks from the root this device pinned
    /// (`KeyBook::root`: from making the block, or carried by a trusted key of it) to its head.
    /// A log rooted anywhere else is the server's, and refused (`ClientError::Forged`). Only the
    /// entries served whole: a reader below Edit is served a proof path, whose other entries
    /// `checked_access` has reduced.
    pub async fn access_log(&self, block: Uuid) -> Result<Vec<be_block_keys::Entry>, ClientError> {
        Ok(self
            .checked_access(block)
            .await?
            .0
            .into_iter()
            .filter_map(|step| match step {
                be_block_keys::Step::Entry(entry) => Some(entry),
                be_block_keys::Step::Reduced(_) => None,
            })
            .collect())
    }

    /// The block's log as `access_log` checks it, and what its records give.
    pub async fn checked_access(
        &self,
        block: Uuid,
    ) -> Result<(Vec<be_block_keys::Step>, be_block_keys::Checked), ClientError> {
        let pinned = match self.keys.root_pin(block) {
            // A weak root checks what the member who sent it says; `root_pin` tells which.
            crate::keys::RootPin::Pinned(root) | crate::keys::RootPin::Weak(root) => root,
            crate::keys::RootPin::Conflicting => return Err(ClientError::Forged(block)),
            crate::keys::RootPin::Unknown => return Err(ClientError::Locked(block)),
        };
        self.checked_rooted(block, pinned).await
    }

    /// The log of `block` checked from `root` as `checked_access` checks it: refused when it
    /// stops short of what this device kept of it (`ClientError::Withheld`), and kept.
    async fn checked_rooted(
        &self,
        block: Uuid,
        pinned: be_block_keys::EntryHash,
    ) -> Result<(Vec<be_block_keys::Step>, be_block_keys::Checked), ClientError> {
        let (taken, resent) = Box::pin(self.checked_rooted_once(block, pinned, true))
            .await
            .map_err(|error| self.stopped(block, error))?;
        if !resent {
            return Ok(taken);
        }
        // Read once more, so what is answered holds what was sent again; only once, sending
        // nothing again, so a server that keeps serving the log short reads no further here.
        Ok(Box::pin(self.checked_rooted_once(block, pinned, false))
            .await?
            .0)
    }

    /// One read of `checked_rooted`, and whether it sent a lowering again that landed
    /// (`answered`, `resend`): only with `resending`, else it leaves any unsure mark for the
    /// next read to answer.
    async fn checked_rooted_once(
        &self,
        block: Uuid,
        pinned: be_block_keys::EntryHash,
        resending: bool,
    ) -> Result<((Vec<be_block_keys::Step>, be_block_keys::Checked), bool), ClientError> {
        let unsure = self.keys.is_unsure(block).filter(|_| resending);
        let read = self.served_access_held(Some(block)).await?;
        // The authority an entry sent again cites is read too, though the log as served cites
        // none: an administrator's revocation in a block they hold nothing in names the
        // organization's log (`authority_outside`).
        let unsent: Vec<be_block_keys::Step> = match unsure {
            Some(_) => unsent_entries(&self.refs.unsent_lowerings(block), block)
                .into_iter()
                .map(be_block_keys::Step::Entry)
                .collect(),
            None => Vec::new(),
        };
        let mut around = match cites(&read.steps) || cites(&unsent) {
            true => self.logs_around(block, &[&read.steps, &unsent]).await?,
            false => Around::default(),
        };
        // Checked on from what this device kept, when the log still reaches it: only the
        // entries after are checked, and those it checked before not hashed again. One cut
        // short is checked whole, and found withheld below.
        let kept = self
            .keys
            .kept_checked(block, pinned)
            .filter(|kept| kept.positions.len() <= read.steps.len());
        let checked = around.check(
            self.organization,
            block,
            pinned,
            kept,
            &read.steps,
            read.trusted,
        )?;
        let taken = self.take_checked(block, read, checked)?;
        let resend = self.answered(block, unsure, &taken.1, |entries| {
            around.follows(self.organization, block, &taken.1, entries)
        });
        let resent = self.resend(resend).await;
        Ok((taken, resent))
    }

    /// Notes that a read of `log` answered, serving it as `served`: when it was unsure of a
    /// lowering this device sent (`KeyBook::sending`) before the read was sent (`unsure`, the
    /// mark it held then), and no newer mark or lowering in flight makes the read too early
    /// (`KeyBook::answers`), the read was sent past every lowering whose write went unanswered,
    /// kept with the log's unsure row (`Refs::unsent_lowerings`). Each the log holds landed. Each it does
    /// not hold never did (or the server withholds it): when it still follows the log as
    /// served (`extends`: its previous entry is the head, and its signer may make it there) it
    /// is answered for sending again (`resend`), and the mark stays until that write settles;
    /// when it does not, it cannot land. Either way, the person is told how it ended, for every
    /// log it lowered (`take_lowerings`), and it leaves those logs' unsure rows. With none
    /// to send again the mark goes, and from now the log is judged by what it serves
    /// (`KeyBook::answered`). A read sent before the mark, or before a newer one, may have been
    /// answered before the append landed, so it settles nothing.
    pub(crate) fn answered(
        &self,
        log: Uuid,
        unsure: Option<u64>,
        served: &be_block_keys::Checked,
        follows: impl Fn(&[be_block_keys::Entry]) -> Option<bool>,
    ) -> Vec<be_block_protocol::Op> {
        let Some(generation) = unsure else {
            return Vec::new();
        };
        let mut unkept = self.unsure_rows.lock().unwrap();
        if !self.keys.answers(log, generation) {
            return Vec::new();
        }
        let (mut resend, mut unknown) = (Vec::new(), Vec::new());
        for sent in self.refs.unsent_lowerings(log) {
            let entries = unsent_entries(std::slice::from_ref(&sent), log);
            // One op lands whole or not at all, in every log it carries records to.
            let landed = entries.iter().all(|entry| served.holds(&entry.hash()));
            match (landed, follows(&entries)) {
                (false, Some(true)) if sent.op.is_some() => {
                    resend.push(sent);
                    continue;
                }
                // Whether it still follows the log is not known, an authority it cites not
                // read this time: it stays for the next read, its mark with it.
                (false, None) => {
                    unknown.push(sent);
                    continue;
                }
                _ => {}
            }
            // Landed, it is awaited in every other log it carries records to, as a write whose
            // answer arrived has it (`appended`), before it leaves their unsure rows: a read
            // of one of them that answers next judges it by what it serves, which must hold
            // it, beside whatever else each awaits. Noted with `unsure_rows` held, so no mark
            // of theirs clears in between.
            if landed {
                for record in &sent.records {
                    if let Some(lowered) = self.keys.appended(record) {
                        self.keep_awaited_held(&mut unkept, lowered);
                    }
                }
            }
            self.tell_lowered(&sent, landed);
            self.forget_unsent(&sent, log);
        }
        if !resend.is_empty() || !unknown.is_empty() {
            // Only what is sent again, or not known yet, stays kept: what landed, or cannot,
            // has nothing to send.
            let kept = resend.iter().chain(&unknown).cloned().collect();
            if let Err(error) = self.refs.set_unsure(log, Some(kept)) {
                tracing::warn!("an access log's unsent lowerings were not kept: {error}");
            }
            return resend.into_iter().filter_map(|sent| sent.op).collect();
        }
        if self.keys.answered(log, generation) && !unkept.contains(&log) {
            self.clear_unsure(log);
        } else if let Err(error) = self.refs.set_unsure(log, Some(Vec::new())) {
            tracing::warn!("an access log's unsent lowerings were not cleared: {error}");
        }
        Vec::new()
    }

    /// Drops `sent`, settled, from the unsure rows of the logs it lowered other than `log`
    /// (which the caller rewrites), with `unsure_rows` held. Each row stays, so its mark is
    /// still answered by a read.
    fn forget_unsent(&self, sent: &SentLowering, log: Uuid) {
        let logs = lowered_logs(&sent.records);
        for other in logs.into_iter().filter(|other| *other != log) {
            let mut unsent = self.refs.unsent_lowerings(other);
            if !unsent.contains(sent) {
                continue;
            }
            unsent.retain(|kept| kept != sent);
            if let Err(error) = self.refs.set_unsure(other, Some(unsent)) {
                tracing::warn!("an access log's unsent lowerings were not kept: {error}");
            }
        }
    }

    /// Sends again `ops`, each carrying a lowering whose write went unanswered and that a read
    /// showed missing (`answered`), each in a write of its own that marks its logs unsure
    /// afresh (`write_appending`): the server answers one it holds already as appended. One
    /// that lands went through, one the server refuses did not, and the person is told either
    /// way, for every log it lowered (`take_lowerings`); one whose answer is lost again stays
    /// kept for the next read. Answers whether any landed, so the caller reads the log again.
    pub(crate) async fn resend(&self, ops: Vec<be_block_protocol::Op>) -> bool {
        let mut landed = false;
        for op in ops {
            match self.write_committing(vec![op.clone()], false).await {
                Ok(Ok(())) => {
                    landed = true;
                    self.tell_lowered(&SentLowering::of(&op), true);
                }
                Ok(Err(refused)) => {
                    tracing::warn!("a lowering sent again was refused: {refused}");
                    self.tell_lowered(&SentLowering::of(&op), false);
                }
                Err(error) => tracing::info!("a lowering sent again went unanswered: {error}"),
            }
        }
        landed
    }

    /// Clears `log`'s unsure mark in the refs, once the key book let it go, with `unsure_rows`
    /// held. One that fails to clear stays marked there, which fails closed: a restart reads
    /// the log again first.
    fn clear_unsure(&self, log: Uuid) {
        if let Err(error) = self.refs.set_unsure(log, None) {
            tracing::warn!("an access log's unsure mark was not cleared: {error}");
        }
    }

    /// `block`'s log as `read` read it, checked as `checked`, taken as `checked_rooted` takes
    /// one: refused when it stops short of what this device kept of it, and kept, so the next
    /// check goes on from it.
    pub(crate) fn take_checked(
        &self,
        block: Uuid,
        read: ServedRead,
        checked: be_block_keys::Checked,
    ) -> Result<(Vec<be_block_keys::Step>, be_block_keys::Checked), ClientError> {
        self.keep_unkept(block);
        // A log short of what an earlier check kept is withheld: nothing acts on it, and what
        // waits on it (a seal to judge, an escrowed key to take) waits for a whole one.
        match self.keys.served(block, &checked) {
            crate::keys::Served::Take if !checked.partial => {
                self.served_checked(block, &read, read.steps.len());
            }
            crate::keys::Served::Take => {}
            // An older answer than one this run already took: that one stands, with its
            // entries, so a record signed on it names the newer head.
            crate::keys::Served::Stale(newer) => {
                let (checked, entries) = *newer;
                return Ok((entries, checked));
            }
            crate::keys::Served::Withheld => return Err(ClientError::Withheld(block)),
        }
        if let Some(kept) = self.keys.note_log(block, &checked, &read.steps, read.begun) {
            let _ = self.refs.keep_log(block, kept);
        }
        self.keep_awaited(block);
        Ok((read.steps, checked))
    }

    /// The block's log as the server serves it to this account: whole to a member with Edit or
    /// above, else a proof path (`be_block_keys::proof_path`).
    async fn served_log(&self, block: Uuid) -> Result<Vec<be_block_keys::Step>, ClientError> {
        self.served_access(Some(block)).await
    }

    /// The access log of `log` (the organization's with none) as the server serves it now, root
    /// first, not yet checked. A whole log read before in this run is asked for after its last
    /// entry, and the entries sent after it must name it as the one before: the device keeps the
    /// prefix, so the server neither sends it again nor can rewrite it unseen. A log sent from its
    /// root (the server no longer holds that entry there, or serves this reader a proof path)
    /// replaces what was held, and a check from the kept state (`Checked::resume`) refuses one
    /// whose prefix was rewritten.
    async fn served_access(
        &self,
        log: Option<Uuid>,
    ) -> Result<Vec<be_block_keys::Step>, ClientError> {
        Ok(self.served_access_held(log).await?.steps)
    }

    /// `served_access`, and how many of the first entries are a prefix this device checked
    /// before: from this run, or kept with the refs from an earlier one (`KeptLog::steps`), so
    /// the first read after a restart names its last entry too, and is sent only those after.
    async fn served_access_held(&self, log: Option<Uuid>) -> Result<ServedRead, ClientError> {
        let id = log.unwrap_or(self.organization);
        let begun = self.keys.marks();
        let cached = self.served_logs.lock().unwrap().get(&id).cloned();
        let held = cached.or_else(|| {
            let steps = self.keys.kept_steps(id)?;
            Some(HeldLog {
                checked: steps.len(),
                steps: Arc::new(steps),
            })
        });
        let held_entry = held.as_ref().and_then(|held| {
            Some(be_block_protocol::HeldEntry {
                place: held.steps.len().checked_sub(1)? as u64,
                hash: held.steps.last()?.hash(),
                root: held.steps.first()?.hash(),
            })
        });
        let page = crate::ask(
            be_block_protocol::read::<be_block_protocol::AccessLogPage, _>(
                &self.connection(),
                Some(self.organization),
                be_block_protocol::Query::Log {
                    log,
                    held: held_entry,
                },
            ),
        )
        .await?;
        let sent = page
            .entries
            .iter()
            .map(|step| be_block_keys::Step::decode(step))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| self.stopped(id, unread(id, error)))?;
        let steps = extended(
            held.as_ref().map(|held| held.steps.as_slice()),
            page.from,
            sent,
        )
        .ok_or(ClientError::Forged(id))?;
        let trusted = match page.from {
            0 => 0,
            _ => held.map_or(0, |held| held.checked),
        };
        let mut served = self.served_logs.lock().unwrap();
        let held = match steps.iter().all(|step| step.entry().is_some()) {
            true => {
                let held = Arc::new(steps.clone());
                served.insert(
                    id,
                    HeldLog {
                        steps: Arc::clone(&held),
                        checked: trusted,
                    },
                    steps.len().max(1),
                );
                Some(held)
            }
            false => {
                served.remove(&id);
                None
            }
        };
        Ok(ServedRead {
            steps,
            trusted,
            begun,
            held,
        })
    }

    /// `log`'s whole log, as `read` read it, checked through its first `checked` entries: a
    /// later read goes on from them without hashing them again. Only the very log `read` holds
    /// is marked, while it is still the one held: another read of `log` may have put another
    /// in its place meanwhile, which no check of `read`'s entries vouches for.
    fn served_checked(&self, log: Uuid, read: &ServedRead, checked: usize) {
        let Some(checked_log) = &read.held else {
            return;
        };
        let mut served = self.served_logs.lock().unwrap();
        let Some(held) = served.get(&log).cloned() else {
            return;
        };
        if Arc::ptr_eq(&held.steps, checked_log)
            && held.checked < checked
            && checked <= held.steps.len()
        {
            let weight = held.steps.len().max(1);
            served.insert(log, HeldLog { checked, ..held }, weight);
        }
    }

    /// The logs a record in `block`'s log may name its authority in, as far as this device is
    /// served them: the organization's, checked from the root this account pinned, and those of
    /// the blocks the `Authority::Inherited` chains in `entries` (the block's log, as served),
    /// and in each log read so, name, at most `be_block_keys::MAX_ANCESTRY` of them. Which block
    /// is above which, and the root each is checked from, come from the parent records alone
    /// (`be_block_keys::answer`), never the server's tree; a log not served is left out.
    async fn logs_around(
        &self,
        block: Uuid,
        entries: &[&[be_block_keys::Step]],
    ) -> Result<Around, ClientError> {
        let mut around = Around {
            kept: Some(Arc::clone(&self.checked_as_of)),
            ..Around::default()
        };
        if let Some(pinned) = self.keys.organization_root() {
            let entries = self.organization_log().await?;
            around.organization = Some((pinned, entries));
        }
        let mut seen = HashSet::from([block]);
        let mut level: Vec<Uuid> = entries
            .iter()
            .flat_map(|entries| named_blocks(entries))
            .filter(|named| seen.insert(*named))
            .collect();
        while !level.is_empty() && around.held.len() < be_block_keys::MAX_ANCESTRY {
            level.truncate(be_block_keys::MAX_ANCESTRY - around.held.len());
            let served =
                futures_util::future::join_all(level.iter().map(|named| self.served_log(*named)))
                    .await;
            let mut next = Vec::new();
            for (named, served) in level.into_iter().zip(served) {
                let served = match served {
                    Ok(served) => served,
                    // A log the server does not serve this reader is left out.
                    Err(error @ ClientError::Refused(..)) if !error.is_for_now() => continue,
                    Err(error) => {
                        around.unread.insert(named, error);
                        continue;
                    }
                };
                next.extend(named_blocks(&served).filter(|named| seen.insert(*named)));
                around.held.insert(named, served);
            }
            level = next;
        }
        Ok(around)
    }

    /// `account`'s keys as this device verified them: from a contact card or a key change.
    pub fn verified_identity(&self, account: Uuid) -> Option<be_block_keys::PublicIdentity> {
        let public = self.keys.contact(account)?;
        let signing = self
            .refs
            .signers(account)
            .into_iter()
            .rev()
            .find(|signer| signer.verified)?;
        Some(be_block_keys::PublicIdentity {
            public,
            signing: be_block_keys::SigningPublic(signing.key),
        })
    }

    /// The grant record `grant` sends: `None` for the standing grant to the server and for
    /// revoking one the log does not name; for anyone inside, an opening (`Record::Opening`).
    /// It names the keys this device verified for `account`, or those the log already names for
    /// it, and where this device's Manage comes from: the block's log, the organization's
    /// (administering it), or a block above.
    async fn signed_grant(
        &self,
        block: Uuid,
        account: Uuid,
        access: Access,
        given: Option<be_block_keys::PublicIdentity>,
    ) -> Result<Option<Vec<u8>>, ClientError> {
        use be_block_keys::{Authority, Grant, LogKind, Opening, Record};
        if self
            .keys
            .server()
            .is_some_and(|(server, _)| server == account)
        {
            return Ok(None);
        }
        let level = grant_level(access);
        let (_, checked) = self.checked_access(block).await?;
        let me = self.keys.account().into_bytes();
        let manages = checked.manager(LogKind::Block, me).is_some();
        let checked = &checked;
        let authority = |own: bool| async move {
            match own || manages {
                true => Ok(Authority::Log),
                false => {
                    self.authority_outside(block, checked, be_block_keys::Level::Manage)
                        .await
                }
            }
        };
        // A proof path (served below Edit) signs only the reader's own grant: it hides what any
        // other record must follow.
        let sign = |record: Record| {
            checked
                .next(self.keys.identity(), me, self.block_log(block), record)
                .map(|entry| entry.encode())
                .ok_or_else(|| {
                    ClientError::Refused(
                        ErrorCode::PermissionDenied,
                        format!("this account is not served the whole log of block {block}"),
                    )
                })
        };
        if account == be_block_graph::ANYONE_INSIDE {
            if level == be_block_keys::Level::None
                && checked.open_inside == be_block_keys::Level::None
            {
                return Ok(None);
            }
            let authority = authority(false).await?;
            return Ok(Some(sign(Record::Opening(Opening { level, authority }))?));
        }
        let named = checked.grants.get(&account.into_bytes()).copied();
        // A revocation of someone the log names nowhere is still recorded while the server holds
        // a grant for them (a contact link's, applied when it was accepted and not yet finished),
        // so finishing the link reads the log alone. A server that cannot say (unreachable, or
        // this device may not list access) is taken as holding none, as before this check.
        let applied = level == be_block_keys::Level::None
            && named.is_none()
            && self.list_access(block).await.is_ok_and(|listed| {
                listed.entries.iter().any(|entry| {
                    entry.account == account
                        && entry.granted.is_some_and(|granted| granted > Access::None)
                })
            });
        if level == be_block_keys::Level::None
            && named.is_none_or(|(named, _)| named == be_block_keys::Level::None)
            && !applied
        {
            return Ok(None);
        }
        let identity = given
            .or_else(|| self.verified_identity(account))
            .or(named.map(|(_, identity)| identity));
        let identity = match identity {
            Some(identity) => identity,
            // A link's grantee this device does not know the keys of yet: nothing names them, and
            // finishing the link finds the server no longer holds the grant.
            None if applied => return Ok(None),
            None => {
                return Err(ClientError::Refused(
                    ErrorCode::NotAContact,
                    "share only with your contacts: send them a contact link first".into(),
                ));
            }
        };
        let own = account.into_bytes() == me && level == be_block_keys::Level::None;
        let authority = authority(own).await?;
        Ok(Some(sign(Record::Grant(Grant {
            grantee: account.into_bytes(),
            identity,
            level,
            authority,
        }))?))
    }

    /// Defines a block's metadata on this device and keeps the change in the outbox: a block
    /// with no content yet gets its metadata set, one with content a commit carrying it, both
    /// sent by the drain in order.
    pub async fn keep_definition(
        &self,
        block: Uuid,
        edit: impl Fn(&mut BlockMetadata),
    ) -> Result<BlockSummary, ClientError> {
        let summary = match self.refs.summary(block) {
            Some(summary) => summary,
            None => self.summary(block).await?,
        };
        let head = self.held_head(block).or(summary.head);
        // As the server refuses it, rather than for the key this account is not given to seal with.
        if !summary.access.can_edit() {
            return Err(ClientError::Refused(
                ErrorCode::PermissionDenied,
                "you may not edit this".to_owned(),
            ));
        }
        let current = match head {
            Some(head) => self.metadata_of(block, head).await?,
            None => self.metadata_of_summary(&summary).await?,
        };
        let mut next = current.clone();
        edit(&mut next);
        let next = current.with_defined(next.defined);
        if next == current {
            return Ok(summary);
        }
        let Some(head) = head else {
            let sealed = self.seal_metadata(block, &next).await?;
            let references = bounded(deduplicated(self.resolve(block, next.references(), &[])))?;
            return self.define_locally(summary, sealed, references);
        };
        let commit = self.load_head(block, head).await?;
        let described = self.resolve(block, current.references(), &[]);
        let mut references = commit.references;
        references.retain(|reference| !described.contains(reference));
        let write = Write::written(commit.manifest, Some(head))
            .described(references, next.derived)
            .defined(next.defined);
        self.seal(block, write).await?;
        Ok(self.refs.summary(block).unwrap_or(summary))
    }

    pub async fn define(
        &self,
        block: Uuid,
        edit: impl Fn(&mut BlockMetadata),
    ) -> Result<BlockSummary, ClientError> {
        // What it goes on may be what does not read.
        self.refs.check_reads(block)?;
        for _ in 0..8 {
            let summary = self.summary(block).await?;
            let head = match self.pending_commits(block).is_empty() {
                true => summary.head,
                false => self.local_head(block).or(summary.head),
            };
            let current = match head {
                Some(head) => self.metadata_of(block, head).await?,
                None => self.metadata_of_summary(&summary).await?,
            };
            let mut next = current.clone();
            edit(&mut next);
            let next = current.with_defined(next.defined);
            if next == current {
                return Ok(summary);
            }
            let Some(head) = head else {
                let sealed = self.seal_metadata(block, &next).await?;
                let references =
                    bounded(deduplicated(self.resolve(block, next.references(), &[])))?;
                if !self.is_attached() || self.refs.has_structural(block) {
                    return self.define_locally(summary, sealed, references);
                }
                let response = crate::ask(be_block_protocol::write::<
                    be_block_protocol::Described,
                    _,
                >(
                    &self.connection(),
                    Some(self.organization),
                    be_block_protocol::Op::Publish {
                        block: block,
                        expected: None,
                        commit: None,
                        references: be_block_protocol::ReferenceChange::between(&[], &references),
                        metadata: sealed.clone(),
                        journal: None,
                    },
                ))
                .await;
                match response {
                    Ok(be_block_protocol::Described::Block(block)) => return Ok(block),
                    // It has content now: its metadata goes in a commit.
                    Ok(be_block_protocol::Described::Rejected(_)) => continue,
                    Err(error) if offline::unreachable(&error) => {
                        return self.define_locally(summary, sealed, references);
                    }
                    Err(error) => return Err(error),
                }
            };
            let commit = self.load_head(block, head).await?;
            let described = self.resolve(block, current.references(), &[]);
            let mut references = commit.references;
            references.retain(|reference| !described.contains(reference));
            let write = Write::written(commit.manifest, Some(head))
                .described(references, next.derived)
                .defined(next.defined);
            let saved = self.write(block, write).await;
            let saved = match saved {
                Err(error)
                    if offline::unreachable(&error) && self.local_head(block) != Some(head) =>
                {
                    return Ok(self.refs.summary(block).unwrap_or(summary));
                }
                saved => saved?,
            };
            if saved.published().is_some() {
                return self.summary(block).await;
            }
        }
        Err(ClientError::Contended)
    }

    /// The metadata of `block`'s head `commit` (`load_head`).
    pub async fn metadata_of(
        &self,
        block: Uuid,
        commit: CommitId,
    ) -> Result<BlockMetadata, ClientError> {
        Ok(BlockMetadata::decode(
            &self.load_head(block, commit).await?.metadata,
        )?)
    }

    pub async fn metadata_of_summary(
        &self,
        summary: &BlockSummary,
    ) -> Result<BlockMetadata, ClientError> {
        self.retrying(|| self.open_metadata(summary)).await
    }

    async fn metadata_at(
        &self,
        block: Uuid,
        expected: Option<CommitId>,
    ) -> Result<BlockMetadata, ClientError> {
        match expected {
            Some(head) => self.base_metadata(block, head).await,
            None => self.metadata_of_summary(&self.summary(block).await?).await,
        }
    }

    /// The metadata of `head`, a commit `block`'s next commit goes on: from the commit when this
    /// device holds it, else from the block's summary when that names `head` and nothing sealed
    /// here since has revised it (its sealed metadata is then the head's own, as its publisher
    /// sealed it), else fetched. A device that knows a block's head only from its summary can
    /// seal on it offline. Of a head the server has let go, those the server names now: a later
    /// head replaced it, so a merge takes the seal on it. Of one it cannot be asked for, none:
    /// what this device last heard may be older than `head`, and the server would take it for
    /// a change when `head` is still the newest.
    async fn base_metadata(
        &self,
        block: Uuid,
        head: CommitId,
    ) -> Result<BlockMetadata, ClientError> {
        if let Some(commit) = self.commits.try_get(head)? {
            self.sealed_in(block, head)?;
            return Ok(BlockMetadata::decode(&commit.metadata)?);
        }
        if self.pending_commits(block).is_empty()
            && let Some(summary) = self.refs.summary(block)
            && summary.head == Some(head)
            && let Ok(metadata) = self.open_metadata(&summary)
        {
            return Ok(metadata);
        }
        match self.metadata_of(block, head).await {
            Err(ClientError::MissingObject(_)) => {
                let summary = self.asked_summary(block).await?;
                self.metadata_of_summary(&self.summary_with_outbox(summary))
                    .await
            }
            read => read,
        }
    }

    pub fn metadata(&self, summary: &BlockSummary) -> Result<BlockMetadata, ClientError> {
        self.open_metadata(summary).map_err(locked)
    }

    /// A summary's metadata, which the server names: refused unless one of the summary's
    /// block's keys sealed it, as for a head (`load_head`).
    fn open_metadata(&self, summary: &BlockSummary) -> Result<BlockMetadata, ClientError> {
        if summary.metadata.is_empty() {
            return Ok(BlockMetadata::default());
        }
        let plain = self.open_for(summary.id, &summary.metadata)?;
        Ok(BlockMetadata::decode(&plain)?)
    }

    async fn seal_metadata(
        &self,
        block: Uuid,
        metadata: &BlockMetadata,
    ) -> Result<Vec<u8>, ClientError> {
        let key = self.sealing_key(block).await?;
        Ok(self.commits.vault().seal(key, &metadata.encode())?)
    }

    pub async fn ensure<C: BlockContent>(
        &self,
        block: Uuid,
        parent: BlockParent,
    ) -> Result<(), ClientError> {
        match self.create_with_id::<C>(block, parent).await {
            Ok(_) => Ok(()),
            Err(ClientError::Refused(ErrorCode::BlockAlreadyExists, _)) => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Whether `block` is there to open: this device knows it as of `content_type`, or the server
    /// has it, as it may one this device holds no summary of (shared with this account, or its
    /// summary forgotten). Refused as `BlockNotFound` if it is nowhere.
    pub async fn find(&self, block: Uuid, content_type: Uuid) -> Result<(), ClientError> {
        let known = self.refs.summary(block);
        if known.is_some_and(|summary| summary.content_type == content_type || !self.is_attached())
        {
            return Ok(());
        }
        self.summary(block).await.map(|_| ())
    }

    pub async fn summary(&self, block: Uuid) -> Result<BlockSummary, ClientError> {
        let known = self.refs.summary(block);
        // The server does not know a block whose creation waits in the outbox, or was refused.
        if self.local || self.uncreated(block) {
            if let Some(summary) = known {
                return Ok(summary);
            }
            // It is there, though what it is does not read: answered as missing, it would be made
            // anew.
            self.refs.check_reads(block)?;
        }
        // A local account holds every block it has: one it does not hold is not there, as a
        // server answers of a block it does not know.
        if self.local {
            return Err(ClientError::Refused(
                ErrorCode::BlockNotFound,
                format!("block {block} is not on this device"),
            ));
        }
        self.server_summary(block).await
    }

    /// What is said of those of `blocks` that are there for this account, each as `summary` has it,
    /// the server asked of all at once.
    pub async fn known_summaries(&self, blocks: &[Uuid]) -> Result<Vec<BlockSummary>, ClientError> {
        let own = |block: &Uuid| self.local || self.uncreated(*block);
        let (own, asked): (Vec<Uuid>, Vec<Uuid>) = blocks.iter().partition(|block| own(block));
        let mut known = match self.read_summaries(&asked).await {
            Err(error) if error.is_unreachable() => {
                let held: Option<Vec<_>> =
                    (asked.iter().map(|block| self.refs.summary(*block))).collect();
                held.ok_or(error)?
            }
            answered => (answered?.into_iter())
                .map(|summary| self.summary_with_outbox(summary))
                .collect(),
        };
        known.extend(own.iter().filter_map(|block| self.refs.summary(*block)));
        Ok(known)
    }

    /// What the server says of a block, asked now.
    async fn asked_summary(
        &self,
        block: Uuid,
    ) -> Result<be_block_protocol::BlockSummary, ClientError> {
        // A block the caller may not know of reads as none, as one that is not there does.
        crate::ask(be_block_protocol::read::<
            Vec<Option<be_block_protocol::BlockSummary>>,
            _,
        >(
            &self.connection(),
            Some(self.organization),
            be_block_protocol::Query::Blocks {
                blocks: vec![block],
                contents: false,
                held: Vec::new(),
            },
        ))
        .await
        .and_then(|mut read| match read.pop() {
            Some(Some(summary)) if read.is_empty() => Ok(summary),
            Some(None) => Err(ClientError::Refused(
                ErrorCode::BlockNotFound,
                format!("block {block} is not there for this account"),
            )),
            _ => Err(ClientError::Unexpected),
        })
    }

    /// What the server says of a block, or offline what this device last heard.
    async fn server_summary(&self, block: Uuid) -> Result<BlockSummary, ClientError> {
        match self.summary_now(block).await {
            Err(error) if error.is_unreachable() => self.refs.summary(block).ok_or(error),
            answered => answered,
        }
    }

    /// What the server says of a block, asked now and kept.
    pub(super) async fn summary_now(&self, block: Uuid) -> Result<BlockSummary, ClientError> {
        // One this device does not know yet may be made here, and taken, before the answer.
        let unknown = self.uncreated(block) || self.refs.summary(block).is_none();
        let response = self.asked_summary(block).await;
        match response {
            Ok(block) => {
                self.note(std::slice::from_ref(&block));
                Ok(self.summary_with_outbox(block))
            }
            Err(ClientError::Refused(code, message)) => {
                if offline::lost_access(code) && !unknown {
                    self.not_there(block);
                }
                Err(ClientError::Refused(code, message))
            }
            Err(error) => Err(error),
        }
    }

    /// The server says `block` is not there for this account: what this device keeps of it is
    /// let go of, its name too once nothing of it waits unsent. Not for one the server had yet to
    /// be told of: made here since it was asked, or before, which the caller looks at as it asks,
    /// since the creation may have been taken by now.
    fn not_there(&self, block: Uuid) {
        if self.uncreated(block) {
            return;
        }
        self.forget_held_histories([block]);
        let _ = self.refs.lose_access(block);
        let _ = self.move_to_unsent(block, None);
        let _ = self.refs.forget(&[block].into());
    }

    /// Reads where each of `blocks`, which left a tree this device follows, went: keeps those
    /// this account may still know of, and lets go of the rest (`not_there`). One the server has
    /// yet to be told of went nowhere, and is not asked for.
    pub async fn follow_out(&self, blocks: &[Uuid]) -> Result<Vec<BlockSummary>, ClientError> {
        let mut blocks = blocks.to_vec();
        blocks.retain(|block| !self.uncreated(*block));
        let found = self.read_summaries(&blocks).await?;
        self.learn(&found).await?;
        let there: std::collections::HashSet<Uuid> =
            found.iter().map(|summary| summary.id).collect();
        for block in blocks {
            if !there.contains(&block) {
                self.not_there(block);
            }
        }
        Ok(found)
    }

    /// Those of `blocks` this device takes this account to view.
    pub fn viewed(&self, blocks: &[Uuid]) -> Vec<Uuid> {
        let viewed = |block: &Uuid| {
            self.refs
                .summary(*block)
                .is_some_and(|summary| summary.access.can_view())
        };
        blocks.iter().copied().filter(viewed).collect()
    }

    /// The blocks beneath `root`, as their summaries here place them.
    pub fn below(&self, root: Uuid) -> std::collections::HashSet<Uuid> {
        self.refs.below(root)
    }

    /// At most `most` of the blocks whose summary here changed since they were last taken, every
    /// one at first (`known_summary` answers what each is now).
    pub fn take_touched(&self, most: usize) -> Vec<Uuid> {
        self.refs.take_touched(most)
    }

    pub fn has_touched(&self) -> bool {
        self.refs.has_touched()
    }

    /// How far this device knows every block in the tree of `entry` (`set_listed_through`), kept
    /// across restarts.
    pub fn listed_through(&self, entry: Uuid) -> Option<crate::refs::ListedThrough> {
        self.refs.listed_through(entry)
    }

    pub fn listed_entries(&self) -> Vec<Uuid> {
        self.refs.listed_entries()
    }

    pub fn listed_count(&self) -> usize {
        self.refs.listed_count()
    }

    /// Notes that this device learned (`learn`) every change to the tree of `entry` through
    /// `through`, or with None that it no longer keeps up with the tree.
    pub fn set_listed_through(
        &self,
        entry: Uuid,
        through: Option<crate::refs::ListedThrough>,
    ) -> Result<(), ClientError> {
        Ok(self.refs.set_listed_through(entry, through)?)
    }

    /// The blocks of `listing`; offline, what this device last heard, and for a local account
    /// what it holds.
    pub async fn list(&self, listing: Listing) -> Result<Vec<BlockSummary>, ClientError> {
        Ok(self.listing(listing).await?.blocks)
    }

    /// The blocks of `listing`, and the organization's sequence the server read them at
    /// (`Listed::sequence`); offline, and for a local account, the newest sequence this device
    /// knows.
    pub async fn listing(&self, listing: Listing) -> Result<Listed, ClientError> {
        let listed = self.listing_read(listing).await?;
        Ok(Listed {
            lacks: self.lacks(listing).await,
            ..listed
        })
    }

    /// Why a block that lies where `listing` lists is missing from it, if one is: its summary does
    /// not read, and no server says it again. A local account's place is in the summary alone, so
    /// it is taken to lie in a block whose content names it, or at the top if none does.
    async fn lacks(&self, listing: Listing) -> Option<Misread> {
        let Listing::Children(parent) = listing else {
            return None;
        };
        let mut lacks = None;
        for (block, place) in self.refs.unsummarized() {
            let place = match place {
                Some(place) => place,
                None => {
                    let named = self.backrefs_here(block).await;
                    let place = (named.first())
                        .map_or(BlockParent::Root, |parent| BlockParent::Block(parent.id));
                    self.refs.place_unsummarized(block, place);
                    place
                }
            };
            if place == parent {
                lacks = lacks.max(self.refs.unread(block));
            }
        }
        lacks
    }

    async fn listing_read(&self, listing: Listing) -> Result<Listed, ClientError> {
        let here = |blocks| Listed {
            sequence: self.refs.newest_sequence(),
            blocks,
            lacks: None,
        };
        if self.local {
            let mut blocks = match listing {
                Listing::References(block) => {
                    let known = self.references_here(block).await;
                    known.map(|(blocks, _)| blocks).unwrap_or_default()
                }
                Listing::Backrefs(block) => self.backrefs_here(block).await,
                Listing::Deleted => self.deleted_here().await,
                _ => self.refs.local_listing(listing),
            };
            blocks.sort_by_key(|summary| summary.id);
            blocks.dedup_by_key(|summary| summary.id);
            return Ok(here(blocks));
        }
        if let Some(block) = about(listing)
            && self.refs.creating(block)
        {
            return Ok(here(self.listed_here(listing, block).await));
        }
        let since = self.sent_since();
        match self.list_online(listing).await {
            Ok((sequence, blocks)) => {
                self.observe(&blocks);
                let blocks = blocks
                    .into_iter()
                    .map(|summary| self.summary_with_outbox(summary))
                    .collect();
                let blocks = self.with_outbox(listing, blocks, since);
                let _ = self.refs.listed(listing, &blocks, sequence);
                Ok(Listed {
                    sequence,
                    blocks,
                    lacks: None,
                })
            }
            Err(error) if error.is_unreachable() => match self.held_listing(listing).await {
                Some((listed, _)) => Ok(listed),
                None => Err(error),
            },
            Err(error) => Err(error),
        }
    }

    /// What this device kept of `listing`, to answer until the server does. None for a listing it
    /// never fetched, unless it is of what a block references and this device knows all of it:
    /// one with blocks missing would show as if they weren't there.
    pub async fn kept_listing(&self, listing: Listing) -> Option<Listed> {
        let (held, whole) = self.held_listing(listing).await?;
        whole.then_some(held)
    }

    /// What this device has of `listing`, as `listing` answers it offline, and whether that is
    /// the listing rather than only a part of it: what a block references from the content it
    /// kept of it and, with no server, the deleted blocks from that of their parents, else the
    /// listing as it last fetched it, as summaries now place its blocks.
    async fn held_listing(&self, listing: Listing) -> Option<(Listed, bool)> {
        let fetched = self.refs.cached_listing(listing);
        let known = match listing {
            Listing::References(block) => self.references_here(block).await,
            Listing::Deleted if !self.is_attached() => Some((self.deleted_here().await, false)),
            _ => None,
        };
        let (blocks, whole) = match known {
            Some((blocks, all)) => (blocks, all || fetched.is_some()),
            None => (fetched?, true),
        };
        let sequence = self.refs.newest_sequence();
        let listed = Listed {
            sequence,
            blocks,
            lacks: None,
        };
        Some((listed, whole))
    }

    /// What this device kept of `block`'s summary, as `summary` answers it offline.
    pub fn kept_summary(&self, block: Uuid) -> Option<BlockSummary> {
        self.refs.summary(block)
    }

    /// The server's answer to `listing`, every page of it (in the order of block ids, each
    /// after the last), with the summaries of each page's `rest` read after it, and the sequence
    /// of the first page. Summaries read after the first page may be newer, so one the listing
    /// would no longer hold is left out (`still_in`). A block's references come in the order
    /// of their ids too: their own order is in the block's content (`content_references`).
    async fn list_online(&self, listing: Listing) -> Result<(u64, Vec<BlockSummary>), ClientError> {
        let mut first_sequence = None;
        let mut after = None;
        // The listing in order: a summary given, or an id whose summary is read below.
        let mut entries: Vec<Result<BlockSummary, Uuid>> = Vec::new();
        loop {
            let page = crate::ask(be_block_protocol::read::<be_block_protocol::Listed, _>(
                &self.connection(),
                Some(self.organization),
                be_block_protocol::Query::List {
                    listing: listing,
                    after: after,
                },
            ))
            .await?;
            let later = first_sequence.is_some();
            first_sequence.get_or_insert(page.sequence);
            entries.extend(
                page.blocks
                    .into_iter()
                    .filter(|summary| !later || still_in(listing, summary))
                    .map(Ok),
            );
            entries.extend(page.rest.into_iter().map(Err));
            match page.next {
                // Pages go in the order of block ids, so each starts past the last.
                Some(next) if after.is_none_or(|after| next > after) => after = Some(next),
                Some(_) => return Err(ClientError::Unexpected),
                None => break,
            }
        }
        let ids: Vec<Uuid> = entries
            .iter()
            .filter_map(|entry| entry.as_ref().err().copied())
            .collect();
        let mut read: HashMap<Uuid, BlockSummary> = self
            .read_summaries(&ids)
            .await?
            .into_iter()
            .filter(|summary| still_in(listing, summary))
            .map(|summary| (summary.id, summary))
            .collect();
        let mut seen = HashSet::new();
        let blocks: Vec<BlockSummary> = entries
            .into_iter()
            .filter_map(|entry| match entry {
                Ok(summary) => Some(summary),
                Err(id) => read.remove(&id),
            })
            .filter(|summary| seen.insert(summary.id))
            .collect();
        Ok((first_sequence.unwrap_or_default(), blocks))
    }

    /// The summaries of `blocks` the server still lets this device know of, read
    /// `MAX_SUMMARIES_ASKED` at a time with every group asked at once, and the rest of a group
    /// asked again when an answer holds only its first.
    pub async fn read_summaries(&self, blocks: &[Uuid]) -> Result<Vec<BlockSummary>, ClientError> {
        self.summaries(blocks, false).await
    }

    async fn summaries(
        &self,
        blocks: &[Uuid],
        follow: bool,
    ) -> Result<Vec<BlockSummary>, ClientError> {
        let ask = |group: &[Uuid]| {
            be_block_protocol::ask::<Vec<Option<be_block_protocol::BlockSummary>>, _>(
                &self.connection(),
                Some(self.organization),
                be_block_protocol::Query::Blocks {
                    blocks: group.to_vec(),
                    contents: false,
                    held: Vec::new(),
                },
                follow,
            )
        };
        let asked: Vec<_> = blocks
            .chunks(be_block_protocol::MAX_SUMMARIES_ASKED)
            .map(|group| (group, ask(group)))
            .collect();
        let mut summaries = Vec::with_capacity(blocks.len());
        for (mut group, mut answer) in asked {
            loop {
                let read = crate::ask(answer).await?;
                if read.is_empty() || read.len() > group.len() {
                    return Err(ClientError::Unexpected);
                }
                group = &group[read.len()..];
                summaries.extend(read.into_iter().flatten());
                if group.is_empty() {
                    break;
                }
                answer = ask(group);
            }
        }
        Ok(summaries)
    }

    /// A listing about a block whose creation waits in the outbox, which the server cannot
    /// answer yet: what this device has. What is in force at the block before it is made is
    /// what is in force at its parent.
    async fn listed_here(&self, listing: Listing, block: Uuid) -> Vec<BlockSummary> {
        if let Some((kept, _)) = self.held_listing(listing).await {
            return self.with_outbox(listing, kept.blocks, self.sent_since());
        }
        let parent = self
            .refs
            .summary(block)
            .and_then(|summary| summary.parent)
            .and_then(|parent| parent.block());
        let blocks = match (listing, parent) {
            (Listing::OpenSettings(_), Some(parent)) => self
                .refs
                .cached_listing(Listing::OpenSettings(parent))
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        self.with_outbox(listing, blocks, self.sent_since())
    }

    /// A summary the server answered, as this device has it: where a move waiting in the
    /// outbox puts the block, and the metadata a waiting definition or commit gives it
    /// (`RefsDb::with_outbox`).
    pub fn summary_with_outbox(&self, summary: BlockSummary) -> BlockSummary {
        self.refs.with_outbox(summary, self.behind())
    }

    /// Marks where the creations and moves the server took stand now: taken before a listing
    /// is asked for, so its answer is laid over with those the drain sends while the request is
    /// out (`with_outbox`).
    pub fn sent_since(&self) -> SentSince {
        SentSince(self.taken.lock().unwrap().next)
    }

    /// A summary the server answered to a read asked for after `since`, as this device has it: as
    /// `summary_with_outbox` lays it over, and where a creation or move the server took since put
    /// the block, which the answer may be from before.
    pub fn summary_since(&self, mut summary: BlockSummary, since: SentSince) -> BlockSummary {
        let taken = self.taken.lock().unwrap();
        let mut last = taken.recent.iter().rev();
        if let Some((.., parent)) =
            last.find(|(number, block, _)| *number >= since.0 && *block == summary.id)
        {
            summary.parent = *parent;
        }
        drop(taken);
        self.summary_with_outbox(summary)
    }

    /// The drain sent `block`'s creation or move, which puts it in `parent`, and the server took
    /// it (`SentSince`).
    pub(crate) fn taken(&self, block: Uuid, parent: Option<BlockParent>) {
        let mut taken = self.taken.lock().unwrap();
        let number = taken.next;
        taken.next += 1;
        taken.recent.push_back((number, block, parent));
        if taken.recent.len() > TAKEN_KEPT {
            taken.recent.pop_front();
        }
    }

    /// All of `block`, which the server never had, was discarded.
    pub(crate) fn gone(&self, block: Uuid) {
        let mut taken = self.taken.lock().unwrap();
        let number = taken.next;
        taken.next += 1;
        taken.discarded.insert(block, number);
    }

    /// Whether `block` was discarded since, and not made again: this device answered for it alone,
    /// so nothing the server says takes back what it answered before.
    pub fn discarded_since(&self, block: Uuid, since: SentSince) -> bool {
        let gone = self.taken.lock().unwrap().discarded.get(&block).copied();
        gone.is_some_and(|number| number >= since.0) && !self.uncreated(block)
    }

    /// A listing the server answered, as this device has it: what a creation or move waiting in
    /// the outbox puts in it or takes out, and where this device has each block whose creation
    /// or move the server took since `since` (`Peer::sent_since`, marked before the listing was
    /// asked for). Calls on one connection are answered in order, so an answer to a request
    /// that went before such a write was read before the server took it, and would otherwise
    /// leave out a block made here or keep one moved away. A creation or move the server
    /// refused was never taken: the answer stands for its block.
    pub fn with_outbox(
        &self,
        listing: Listing,
        mut blocks: Vec<BlockSummary>,
        since: SentSince,
    ) -> Vec<BlockSummary> {
        let sent: HashSet<Uuid> = self
            .taken
            .lock()
            .unwrap()
            .recent
            .iter()
            .filter(|(number, ..)| *number >= since.0)
            .map(|(_, block, _)| *block)
            .collect();
        // Where each block ends up, in the order its last change put it: the listing is
        // filtered once, so a listing of thousands read while thousands of creations wait costs
        // in proportion to the two, not their product.
        let mut placed: HashMap<Uuid, (usize, Option<BlockSummary>)> = HashMap::new();
        let mut order = 0;
        let mut place = |block: Uuid, summary: Option<BlockSummary>| {
            placed.insert(block, (order, summary));
            order += 1;
        };
        for block in sent.into_iter().chain(self.refs.placements()) {
            let Some(summary) = self.refs.summary(block) else {
                continue;
            };
            if let Some(here) = crate::refs::lies_in(listing, &summary) {
                place(block, here.then_some(summary));
            }
        }
        if placed.is_empty() {
            return blocks;
        }
        blocks.retain(|summary| !placed.contains_key(&summary.id));
        let mut joined: Vec<(usize, BlockSummary)> = placed
            .into_values()
            .filter_map(|(order, summary)| Some((order, summary?)))
            .collect();
        joined.sort_unstable_by_key(|(order, _)| *order);
        blocks.extend(joined.into_iter().map(|(_, summary)| summary));
        blocks
    }

    pub async fn remote_head(&self, block: Uuid) -> Result<Option<CommitId>, ClientError> {
        Ok(self.summary(block).await?.head)
    }

    pub async fn newest_head(&self, block: Uuid) -> Result<Option<CommitId>, ClientError> {
        match self.waiting_head(block) {
            Some(head) => Ok(Some(head)),
            None => self.remote_head(block).await,
        }
    }

    /// Anything that asks history a question (`resume`, `common_ancestor`) needs this first, or
    /// an unfetched ancestor looks like a divergence.
    pub async fn fetch_history(&self, head: CommitId) -> Result<(), ClientError> {
        let mut frontier = vec![head];
        let mut seen = std::collections::HashSet::new();
        while let Some(id) = frontier.pop() {
            if !seen.insert(id) {
                continue;
            }
            if !self.try_fetch(id.hash()).await? {
                continue;
            }
            if let Some(commit) = self.commits.try_get(id)? {
                frontier.extend(commit.parents);
            }
        }
        Ok(())
    }

    /// Fetches what this device lacks of `commit` and of its content (every object of its
    /// manifest tree), as much as the server still has, and answers whether it holds it all
    /// now: whether it loads as a merge's base. One the server pruned may be held nowhere.
    pub async fn try_hold(&self, commit: CommitId) -> Result<bool, ClientError> {
        self.try_hold_telling(commit, &|_| {}).await
    }

    /// `try_hold` of what a replica loads of it (`load_content`): a payload left in the store is
    /// fetched as it is read.
    pub async fn try_hold_content(&self, commit: CommitId) -> Result<bool, ClientError> {
        if !self.try_fetch(commit.hash()).await? {
            return Ok(false);
        }
        let held = self.commits.try_get(commit)?;
        let held = held.ok_or(ClientError::MissingObject(commit.hash()))?;
        match self.fetch_content(&held.manifest).await {
            Ok(()) => Ok(true),
            Err(ClientError::MissingObject(_)) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// `try_hold`, which tells `got` the bytes of each object of its content as this device has it.
    pub(super) async fn try_hold_telling(
        &self,
        commit: CommitId,
        got: &(dyn Fn(u64) + Sync),
    ) -> Result<bool, ClientError> {
        if !self.try_fetch(commit.hash()).await? {
            return Ok(false);
        }
        // Fetched but gone at once: the store lost it, which is not the server's pruning.
        let Some(held) = self.commits.try_get(commit)? else {
            return Err(ClientError::MissingObject(commit.hash()));
        };
        let vault = self.commits.vault();
        loop {
            // A level of the tree at a time: the nodes fetched name the next.
            let missing = vault.missing_objects(&held.manifest, 0, u64::MAX)?;
            if missing.is_empty() {
                return Ok(true);
            }
            for some in missing.chunks(transfers::TOLD) {
                self.try_fetch_all(some).await?;
                for hash in some {
                    match vault.store().len(*hash)? {
                        Some(length) => got(length as u64),
                        None => return Ok(false),
                    }
                }
            }
        }
    }

    /// A commit reached by hash from one already checked (a parent, a repository's history):
    /// bound by that hash, whichever key sealed it. A block's head, which the server names,
    /// goes through `load_head`.
    pub async fn load_reached(&self, commit: CommitId) -> Result<Commit, ClientError> {
        self.fetch(&[commit.hash()]).await?;
        self.retrying(|| Ok(self.commits.get(commit)?)).await
    }

    /// `commit` as `block`'s head, which the server names: refused unless one of `block`'s keys
    /// sealed it (`sealed_in`), since the server could name another block's commit, which a
    /// device would show as this block's and write back under this block's key.
    /// A head the commit names of the block's signed log is compared with the one this device
    /// kept (`compare_commit_head`).
    pub async fn load_head(&self, block: Uuid, commit: CommitId) -> Result<Commit, ClientError> {
        let loaded = self.load_reached(commit).await?;
        self.sealed_in(block, commit)?;
        self.compare_commit_head(block, &loaded).await;
        Ok(loaded)
    }

    /// `commit` where this device has it, and one of `block`'s keys sealed it (`sealed_in`).
    pub fn held_commit(&self, block: Uuid, commit: CommitId) -> Option<Commit> {
        let held = self.commits.try_get(commit).ok()??;
        self.sealed_in(block, commit).ok().map(|()| held)
    }

    /// Whether `commit`, held, was sealed under one of `block`'s keys, as this device placed
    /// them (`KeyBook::block_of`); a commit's subtree is sealed under its key.
    pub fn sealed_in(&self, block: Uuid, commit: CommitId) -> Result<(), ClientError> {
        let key = self.commits.vault().sealed_under(commit.hash())?;
        match self.keys.block_of(key) == Some(block) {
            true => Ok(()),
            false => Err(ClientError::Forged(block)),
        }
    }

    /// Each block's summary, the content of its head and its journal: what its session's owner
    /// sequenced since its base, opened, for a reader to apply with the block's type
    /// (`be_block_type_host::Replicas::read_contents`). The journal is the server's, or offline
    /// this device's.
    pub async fn read_contents(
        &self,
        blocks: &[(Uuid, Option<CommitId>)],
    ) -> Result<Vec<BlockRead>, ClientError> {
        match self.read_contents_online(blocks).await {
            Err(ClientError::Disconnected(reason)) => {
                self.read_contents_cached(blocks, reason).await
            }
            read => read,
        }
    }

    async fn read_contents_online(
        &self,
        blocks: &[(Uuid, Option<CommitId>)],
    ) -> Result<Vec<BlockRead>, ClientError> {
        let ask = |group: &[(Uuid, Option<CommitId>)]| {
            let ids: Vec<Uuid> = group.iter().map(|(id, _)| *id).collect();
            let held = group
                .iter()
                .filter_map(|(_, head)| *head)
                .filter(|head| self.holds(*head))
                .collect();
            be_block_protocol::read::<be_block_protocol::Contents, _>(
                &self.connection(),
                Some(self.organization),
                be_block_protocol::Query::Blocks {
                    blocks: ids,
                    contents: true,
                    held: held,
                },
            )
        };
        let asked: Vec<_> = blocks
            .chunks(CONTENTS_BLOCKS)
            .map(|group| (group, ask(group)))
            .collect();
        let mut summaries = Vec::with_capacity(blocks.len());
        for (mut group, mut answer) in asked {
            loop {
                let be_block_protocol::Contents {
                    blocks,
                    objects,
                    journals,
                } = answer.await??;
                // The server answers the first of the blocks asked whose summaries fit in its
                // answer, at least one; the rest are asked for again.
                if blocks.is_empty()
                    || blocks.len() > group.len()
                    || !blocks
                        .iter()
                        .zip(group)
                        .all(|(summary, (id, _))| summary.id == *id)
                    || journals.len() != blocks.len()
                {
                    return Err(ClientError::Unexpected);
                }
                let store = self.commits.vault().store();
                for object in &objects {
                    store.put(object)?;
                }
                self.note(&blocks);
                group = &group[blocks.len()..];
                let blocks = blocks
                    .into_iter()
                    .map(|summary| self.summary_with_outbox(summary));
                summaries.extend(blocks.zip(journals));
                if group.is_empty() {
                    break;
                }
                answer = ask(group);
            }
        }
        futures_util::future::try_join_all(summaries.into_iter().map(
            |(summary, journal)| async move {
                let stored = match summary.head {
                    Some(head) => {
                        let commit = self.load_head(summary.id, head).await?;
                        let stored = self.load_manifest(&commit.manifest).await?;
                        self.read_whole(summary.id, head);
                        Some(stored)
                    }
                    None => None,
                };
                let journal = journal
                    .map(|journal| self.open_journal(summary.id, journal))
                    .transpose();
                Ok(BlockRead {
                    summary,
                    stored,
                    journal,
                })
            },
        ))
        .await
    }

    /// Records that this device has read a block's content at `head` whole, so it can read it
    /// again offline (`held_head`).
    pub fn read_whole(&self, block: Uuid, head: CommitId) {
        if self.holds(head) {
            let _ = self.refs.hold(block, head);
        }
    }

    /// The newest head of a block whose content this device holds whole, for reading it
    /// offline: its own commit while that waits in the outbox, else what the server last said, else
    /// what this device last wrote or read whole. A head the server moved to while this device was
    /// not reading the block is not held.
    pub fn held_head(&self, block: Uuid) -> Option<CommitId> {
        [
            self.waiting_head(block),
            self.known_remote_head(block),
            self.local_head(block),
            self.refs.summary(block).and_then(|summary| summary.head),
            self.refs.held(block),
        ]
        .into_iter()
        .flatten()
        .find(|head| self.holds(*head))
    }

    /// Whether this device holds the content of the commit `head` whole, as far as its disk says.
    pub fn holds(&self, head: CommitId) -> bool {
        self.held_whole(head).unwrap_or(false)
    }

    /// Whether this device holds the content of the commit `head` whole, or why that can't be told.
    pub fn held_whole(&self, head: CommitId) -> Result<bool, ClientError> {
        if self.whole.lock().unwrap().contains(&head) {
            return Ok(true);
        }
        let whole = match self.commits.try_get(head)? {
            Some(commit) => self.commits.vault().holds_all(&commit.manifest)?,
            None => false,
        };
        if whole {
            self.whole.lock().unwrap().insert(head);
        }
        Ok(whole)
    }

    /// `block`'s content as this device has it newest (`current`); none before its first save.
    pub async fn open<C: BlockContent>(&self, block: Uuid) -> Result<Option<C>, ClientError> {
        match self.current(block).await?.stored {
            Some(stored) => Ok(Some(C::from_stored(&stored)?)),
            None => Ok(None),
        }
    }

    /// `block`'s content at `commit`, which the server may have named (`load_head`).
    pub async fn open_commit<C: BlockContent>(
        &self,
        block: Uuid,
        commit: CommitId,
    ) -> Result<C, ClientError> {
        let commit = self.load_head(block, commit).await?;
        Ok(C::from_stored(
            &self.load_manifest(&commit.manifest).await?,
        )?)
    }

    pub async fn save<C: BlockContent>(
        &self,
        block: Uuid,
        content: &C,
        expected: Option<CommitId>,
    ) -> Result<Saved, ClientError> {
        self.write(block, self.content_write(content, expected))
            .await
    }

    pub async fn bookmark<C: BlockContent>(
        &self,
        block: Uuid,
        content: &C,
        expected: Option<CommitId>,
        label: &str,
    ) -> Result<Saved, ClientError> {
        let write = self.content_write(content, expected);
        self.write(block, write.bookmark(label)).await
    }

    pub(crate) fn content_write<'a, C: BlockContent>(
        &self,
        content: &'a C,
        expected: Option<CommitId>,
    ) -> Write<'a> {
        Write::encoded(C::CONTENT_TYPE, content.parts(), expected)
            .described(content.references(), derived_metadata(content))
    }

    /// Seals the write and publishes it, or offline keeps it in the outbox (`Saved::Kept`):
    /// `seal` then `publish_sealed`. `Kept` when the commit waits in the outbox behind what goes
    /// first, or for a log to be read (`ClientError::keeps_waiting`). On `Rejected` it drops the
    /// commit from the outbox, since the caller retries or merges.
    pub async fn write(&self, block: Uuid, write: Write<'_>) -> Result<Saved, ClientError> {
        let before = self.local_head(block);
        let commit = match self.seal(block, write).await? {
            Sealed::Unchanged(head) => return Ok(Saved::Unchanged(head)),
            Sealed::Sealed(commit) => commit,
        };
        if !self.is_attached() && !self.local {
            return Ok(Saved::Kept(commit));
        }
        let saved = match self.publish_sealed(block, commit).await {
            Err(error) if error.keeps_waiting() => return Ok(Saved::Kept(commit)),
            saved => saved?,
        };
        if let Saved::Rejected { .. } = saved {
            self.withdraw(block, commit, before)?;
        }
        Ok(saved)
    }

    async fn prepare_write(
        &self,
        block: Uuid,
        write: &mut Write<'_>,
    ) -> Result<(Manifest, Vec<CommitId>, BlockMetadata), ClientError> {
        let content = std::mem::replace(&mut write.content, Content::Written(Manifest::default()));
        let manifest = match content {
            Content::Encoded(content_type, parts) => {
                self.write_content_kept(block, content_type, parts).await?
            }
            Content::Written(manifest) => self.sealed_for(block, manifest).await?,
        };
        let mut parents = Vec::new();
        if let Some((base, ours)) = write.merging {
            let mut sides = Vec::new();
            for commit in [base, Some(ours), write.expected] {
                sides.push(match commit {
                    Some(commit) => self.metadata_of(block, commit).await?,
                    None => BlockMetadata::default(),
                });
            }
            write.defined = Some(BlockMetadata::merge_defined(&sides[0], &sides[2], &sides[1]).0);
            parents.push(ours);
        }
        let defined = match write.defined.take() {
            Some(defined) => defined,
            None => self.metadata_at(block, write.expected).await?.defined,
        };
        let derived = std::mem::take(&mut write.derived);
        let mut references = self.resolve(block, std::mem::take(&mut write.references), &[]);
        let metadata = BlockMetadata { defined, derived };
        references.extend(self.resolve(block, metadata.references(), &[]));
        write.references = bounded(deduplicated(references))?;
        Ok((manifest, parents, metadata))
    }

    /// Seals `write` as a commit of this device's alone, the base of a merge about to be made
    /// (`shared_journal`): no commit goes on it, so the server is neither sent it nor asked to
    /// hold its objects.
    pub async fn merge_base_of(
        &self,
        block: Uuid,
        mut write: Write<'_>,
    ) -> Result<CommitId, ClientError> {
        let (manifest, _, metadata) = self.prepare_write(block, &mut write).await?;
        let key = self.sealing_key(block).await?;
        let commit = Commit::new(manifest, self.account, self.commit_time(None))
            .with_parent(write.expected)
            .with_references(write.references)
            .with_metadata(metadata.encode());
        Ok(self.commits.put(key, &commit)?)
    }

    /// Seals `write` as a commit no ref names (a merge's unsaved side, `Command::Stash`), and
    /// has the server hold its objects until a commit of `block` publishes, which the merge
    /// naming it as a parent is (`hold`). Offline, the hold waits in the outbox, which names
    /// the objects meanwhile, so no collection removes what only the stash names
    /// (`collect_unnamed`): a part it reuses whose `Written` went.
    pub async fn stash(&self, block: Uuid, mut write: Write<'_>) -> Result<CommitId, ClientError> {
        let (manifest, _, metadata) = self.prepare_write(block, &mut write).await?;
        let key = self.sealing_key(block).await?;
        let parent = write
            .expected
            .and_then(|expected| self.commits.get(expected).ok());
        let commit = Commit::new(manifest, self.account, self.commit_time(parent.as_ref()))
            .with_parent(write.expected)
            .with_references(write.references)
            .with_metadata(metadata.encode())
            .with_kind(match write.bookmark {
                Some(label) => be_block_commit::CommitKind::Bookmark(label),
                None => be_block_commit::CommitKind::Autosave,
            })
            .with_sealed_through(write.sealed_through)
            .with_unanswered(write.unanswered);
        let id = self.commits.put(key, &commit)?;
        let mut objects = vec![id.hash()];
        objects.extend(self.objects_of(&commit.manifest).await?);
        self.hold(block, &objects, be_block_protocol::Hold::UntilCommitted)
            .await?;
        Ok(id)
    }

    pub async fn seal(&self, block: Uuid, mut write: Write<'_>) -> Result<Sealed, ClientError> {
        // Its local edits were discarded: none of them is sealed, so none reaches the server
        // once this account may edit it again (`refs::Dropped`).
        if self.refs.discarded(block) {
            return Err(ClientError::Discarded(block));
        }
        // Its rows would not be written over the one that does not read (`Refs::write`).
        self.refs.check_reads(block)?;
        let discards = self.refs.discards(block);
        // A merge of nothing the head moved on from only brings in what is kept in history: pruned,
        // it would take that with it.
        let brings = (write.merging).filter(|(base, _)| *base != write.expected);
        let mut keeps = write.merging.is_some() && brings.is_none();
        // A write on a commit sealed again since (`reseal`) goes on the one in its place.
        write.expected = write.expected.map(|expected| self.refs.replaced(expected));
        if let Some((_, ours)) = &mut write.merging {
            *ours = self.refs.replaced(*ours);
        }
        let (manifest, extra_parents, metadata) = self.prepare_write(block, &mut write).await?;
        let Write {
            references,
            expected,
            bookmark,
            sealed_through,
            unanswered,
            journal,
            trims,
            journaled,
            whole,
            ..
        } = write;
        // The commit it goes on, to tell a write that changes nothing: unknown when it is not to
        // be had (`base_metadata`), and then the write is sealed all the same.
        let previous = match expected {
            Some(head) => match self.load_head(block, head).await {
                Ok(previous) => Some(previous),
                Err(ClientError::MissingObject(_)) => None,
                Err(error) if offline::unreachable(&error) => None,
                Err(error) => return Err(error),
            },
            None => None,
        };
        let time = self.commit_time(previous.as_ref());
        let encoded = metadata.encode();
        if extra_parents.is_empty()
            && bookmark.is_none()
            && let Some(previous) = &previous
            && previous.manifest == manifest
            && same_blocks(&previous.references, &references)
            && previous.metadata == encoded
            && !self
                .refs
                .leaves_out_a_new_child(block, expected, &references)
        {
            return Ok(Sealed::Unchanged(expected.expect("a previous commit")));
        }
        let mut expected = expected;
        let mut parents: Vec<_> = expected.into_iter().collect();
        let mut listed = references.clone();
        listed.extend(self.resolve(block, self.commits.vault().references(&manifest)?, &[]));
        let listed = deduplicated(listed);
        parents.extend(extra_parents);
        // Nor would the server keep what waits here to be kept, where it is sent this in place of it.
        let goes_on = |commit| expected == Some(commit);
        let alone = brings.is_some() && !self.pending_commits(block).into_iter().any(goes_on);
        for kept in self.kept_by_waiting(block).filter(|_| alone) {
            keeps = true;
            if !parents.contains(&kept) {
                parents.push(kept);
            }
        }
        let pinned = bookmark.is_some() || keeps;
        let kind = match bookmark {
            _ if parents.len() > 1 => be_block_commit::CommitKind::Merge,
            Some(label) => be_block_commit::CommitKind::Bookmark(label),
            None => be_block_commit::CommitKind::Autosave,
        };
        // Into the outbox, judged again before it is sent (`send_pending`).
        let key = self.sealing_key_kept(block).await?;
        let made = Commit::new(manifest, self.account, time)
            .with_kind(kind)
            .with_references(references.clone())
            .with_metadata(encoded)
            .with_sealed_through(sealed_through)
            .with_unanswered(unanswered)
            .with_log_through(self.signed_log_head(block).map(|signed| {
                be_block_commit::LogThrough {
                    size: signed.head.size,
                    root: *signed.head.root.as_bytes(),
                    signature: signed.signature,
                }
            }));
        let sealed = self.commits.vault().seal(key, &metadata.encode())?;
        // A commit it goes on may be sealed again (`reseal`, `restamp`) while this one is made:
        // the refs refuse it then, and it goes on the replacement instead.
        let mut tries = 0;
        let id = loop {
            // What it holds besides itself, and below every parent but the one it goes on, as
            // the parents stand now: one sealed again holds other objects.
            let mut chunks = self.objects_of(&made.manifest).await?;
            let numbered = journal
                .as_ref()
                .and_then(|seal| seal.commit)
                .map(|commit| self.refs.replaced(commit));
            let trimmed = trims
                .as_ref()
                .and_then(|seal| seal.base.commit)
                .or(numbered);
            chunks.extend(self.brought_in(expected, &parents, trimmed).await?);
            let commit = made.clone().with_parents(parents.clone());
            let id = self.commits.put(key, &commit)?;
            let journal = journal
                .as_ref()
                .map(|seal| {
                    Ok::<_, ClientError>(JournalSeal {
                        tag: seal.tag,
                        run: seal.run,
                        base: JournalBase {
                            commit: Some(numbered.unwrap_or(id)),
                            sequence: seal.through,
                            state: self.commits.vault().seal(key, &seal.state)?,
                            parts: seal.parts.clone(),
                        },
                    })
                })
                .transpose()?
                .or_else(|| trims.clone());
            let pending = Pending {
                block,
                commit: id,
                expected,
                parents: parents.clone(),
                chunks,
                time,
                pinned,
                whole,
                references: listed.clone(),
                metadata: sealed.clone(),
                journals: InJournals {
                    seal: journal,
                    journaled,
                    numbered: Vec::new(),
                },
            };
            self.commits.vault().store().sync(&pending.objects())?;
            #[cfg(test)]
            if tries == 0 {
                self.paused_before_queue().await;
            }
            let pushed = match self.refs.discards(block) == discards {
                true => self.refs.push_publish(pending)?,
                false => crate::refs::Pushed::Dropped,
            };
            match pushed {
                crate::refs::Pushed::Queued(_) => break id,
                // Discarded while it was sealed: as if the discard had come first.
                crate::refs::Pushed::Dropped => return Err(ClientError::Discarded(block)),
                crate::refs::Pushed::OnReplaced if tries < 4 => {
                    tries += 1;
                    expected = expected.map(|head| self.refs.replaced(head));
                    for parent in &mut parents {
                        *parent = self.refs.replaced(*parent);
                    }
                }
                // Replaced again at every try: the caller seals the edit again later (a
                // replica's next seal, `seal_failed`).
                crate::refs::Pushed::OnReplaced => return Err(ClientError::Contended),
            }
        };
        if !self.is_attached()
            && let Some(mut summary) = self.refs.summary(block)
        {
            summary.metadata = sealed;
            self.refs.revise(summary)?;
        }
        Ok(Sealed::Sealed(id))
    }

    /// What a commit holds of the commits it brings in besides the one it goes on, `expected`: each
    /// other parent, and `trimmed`, the seal a merge trims the journal to
    /// (`Write::trims_journal_to`, `SealsJournal::commit`), a parent or one below it (seals made
    /// offline above it), so the server keeps it, and the journal's base, as long as the merge.
    /// Each with its objects.
    pub(crate) async fn brought_in(
        &self,
        expected: Option<CommitId>,
        parents: &[CommitId],
        trimmed: Option<CommitId>,
    ) -> Result<Vec<Hash>, ClientError> {
        let brought = parents
            .iter()
            .skip(usize::from(expected.is_some()))
            .copied()
            .chain(trimmed.filter(|seal| !parents.contains(seal)));
        let mut chunks = Vec::new();
        for parent in brought {
            chunks.push(parent.hash());
            chunks.extend(self.objects_of(&self.commits.get(parent)?.manifest).await?);
        }
        Ok(chunks)
    }

    pub async fn publish_sealed(
        &self,
        block: Uuid,
        commit: CommitId,
    ) -> Result<Saved, ClientError> {
        // The outbox's drain may send it first, or at the same time.
        let Some((sequence, pending)) = self.pending_publish(block, commit) else {
            return match self.known_remote_head(block) {
                Some(head) if self.contains(head, commit).await? => Ok(Saved::Published(commit)),
                _ => Err(ClientError::MissingObject(commit.hash())),
            };
        };
        // With no server, what waits ahead of it is settled first, in order, and it is taken
        // if it goes on the head the block has then, or else refused as the server would.
        if self.local {
            self.settle_locally()?;
            return Ok(match self.pending_publish(block, commit) {
                None => Saved::Published(commit),
                Some(_) => Saved::Rejected {
                    head: self.known_remote_head(block),
                },
            });
        }
        // A creation, move or definition of the block waits in the outbox, or a commit of it
        // sealed before this one that this one does not build on (a definition's commit on the
        // same head): the drain sends them in order, and the server refuses this one as stale
        // once they moved its head on, to be merged with them (`Drained::Diverged`). Offline,
        // sending fails as any other does.
        if self.is_attached()
            && (self.refs.has_structural(block)
                || self.refs.creation_set_aside(block)
                || self.refs.goes_on_refused(&pending).is_some()
                || self.beside(block, sequence, commit)?)
        {
            return Ok(Saved::Kept(commit));
        }
        Ok(match self.send_sealed(&pending).await? {
            PublishOutcome::Published(head) => {
                self.settle(block, head)?;
                Saved::Published(head)
            }
            PublishOutcome::Rejected(Some(head)) if self.contains(head, commit).await? => {
                self.settle(block, commit)?;
                Saved::Published(commit)
            }
            PublishOutcome::Rejected(head) => Saved::Rejected { head },
        })
    }

    async fn send_pending(&self, pending: &Pending) -> Result<PublishOutcome, ClientError> {
        if self.local {
            return self.publish_locally(pending);
        }
        let Pending {
            block,
            commit: id,
            expected,
            ref parents,
            ref chunks,
            time,
            pinned,
            whole,
            ref references,
            ref metadata,
            ref journals,
        } = *pending;
        // Sealed offline under a key judged then by what was kept, or not at all: judged again
        // now, and never sent under an epoch the logs show outdated. Refused
        // as the server would refuse it, so the drain seals the edit again (`reseal`) or sets it
        // aside, never loses it.
        let key = self.commits.vault().sealed_under(id.hash())?;
        if self.key_outdated(block, key).await? {
            return Err(ClientError::Outdated(block));
        }
        let previous = match expected.filter(|_| !whole) {
            Some(head) => self.commits.try_get(head)?,
            None => None,
        };
        let made = self.commits.get(id)?;
        // One made by another account, which this device carried the block from (`Peer::carry`),
        // names a head of the log the block had there.
        let log_through = made
            .log_through
            .as_ref()
            .filter(|_| made.author == self.account)
            .map(|head| be_block_protocol::LogHead {
                size: head.size,
                root: be_lib_parts::Hash::from_bytes(head.root),
            });
        let manifest = made.manifest;
        let merging = parents.len() > usize::from(expected.is_some());
        // The server keeps all its head holds and lists: a commit it no longer has in whole is
        // not its head, so it refuses this publish and answers the head to merge with, whatever
        // the change is told from.
        let (held, listed) = match &previous {
            Some(previous) => match self.held_and_listed(block, previous).await {
                Err(ClientError::MissingObject(_)) => (Vec::new(), Vec::new()),
                known => known?,
            },
            None => (Vec::new(), Vec::new()),
        };
        let held = ObjectChange::between(&held, chunks);
        let listed = ReferenceChange::between(&listed, references);
        let mut hashes = vec![id.hash()];
        hashes.extend(held.added.iter().copied());
        let mut carried = match merging {
            true => None,
            false => self.carried(id, &manifest, previous.as_ref())?,
        };
        if carried.is_none() {
            self.push(&hashes).await?;
        }
        let response = loop {
            let publish = |objects| {
                crate::ask(be_block_protocol::write::<
                    be_block_protocol::PublishOutcome,
                    _,
                >(
                    &self.connection(),
                    Some(self.organization),
                    be_block_protocol::Op::Publish {
                        block: block,
                        expected: expected,
                        commit: Some(be_block_protocol::NewCommit {
                            id: id,
                            parents: parents.clone(),
                            held: held.clone(),
                            whole: whole,
                            time: time,
                            pinned: pinned,
                            objects: objects,
                            log_through: log_through,
                        }),
                        references: listed.clone(),
                        metadata: metadata.clone(),
                        journal: journals.seal.clone(),
                    },
                ))
            };
            match carried.take() {
                Some(objects) => match publish(objects).await {
                    Err(ClientError::Refused(ErrorCode::ObjectNotFound, _)) => {
                        self.push(&hashes).await?;
                    }
                    response => break response?,
                },
                None => break publish(Vec::new()).await?,
            }
        };
        if let PublishOutcome::Rejected(Some(head)) = response {
            self.refs.set_remote(block, head, self.behind())?;
        }
        Ok(response)
    }

    fn carried(
        &self,
        commit: CommitId,
        manifest: &Manifest,
        previous: Option<&Commit>,
    ) -> Result<Option<Vec<Vec<u8>>>, ClientError> {
        let vault = self.commits.vault();
        let store = vault.store();
        let sent: HashSet<Hash> = previous
            .and_then(|previous| vault.objects(&previous.manifest).ok())
            .unwrap_or_default()
            .into_iter()
            .collect();
        let mut hashes = vec![commit.hash()];
        hashes.extend(vault.objects_besides(manifest, &sent)?);
        store.sync(&hashes)?;
        let mut room = CARRIED_BYTES;
        let mut carried = Vec::with_capacity(hashes.len());
        for hash in hashes {
            // A part another device held (`hold_part`) is on the server and maybe not here.
            let Some(bytes) = store.get(hash)? else {
                return Ok(None);
            };
            if bytes.len() > room {
                return Ok(None);
            }
            room -= bytes.len();
            carried.push(bytes);
        }
        Ok(Some(carried))
    }

    /// Uploads the objects among `objects` the server lacks and has `block` hold them all: once it
    /// has the block, where that waits to be made.
    pub async fn hold(
        &self,
        block: Uuid,
        objects: &[Hash],
        hold: be_block_protocol::Hold,
    ) -> Result<(), ClientError> {
        if objects.is_empty() {
            return Ok(());
        }
        if self.is_attached() && !self.refs.creating(block) {
            match self.send_hold(block, objects, hold).await {
                Err(error) if offline::unreachable(&error) => {}
                sent => return sent,
            }
        }
        self.hold_later(block, objects, hold)
    }

    async fn send_hold(
        &self,
        block: Uuid,
        objects: &[Hash],
        hold: be_block_protocol::Hold,
    ) -> Result<(), ClientError> {
        self.push(objects).await?;
        be_block_protocol::write::<(), _>(
            &self.connection(),
            Some(self.organization),
            be_block_protocol::Op::HoldObjects {
                block: block,
                objects: objects.to_vec(),
                hold: hold,
            },
        )
        .await??;
        Ok(())
    }

    /// A writer of a part of `block`, sealed under its current key on this device a chunk at a
    /// time as it is written (`Vault::part_writer`). The part it answers can go into content
    /// this device saves as `Part::Reused`, whose drain uploads it; one an operation names is
    /// held for the block first (`hold_part`).
    pub async fn part_writer(
        &self,
        block: Uuid,
    ) -> Result<be_block_store::PartWriter<'_, S>, ClientError> {
        let key = self.sealing_key(block).await?;
        Ok(self.commits.vault().part_writer(key)?)
    }

    /// A writer of `part`'s bytes again, under the key a write of `block`'s content seals with
    /// (as `write` takes it, offline too), when `part` is sealed under another: a part another
    /// block's key sealed, which `block`'s write would reseal whole (`Vault::write`), streamed
    /// through it a piece at a time instead (`read_part`), with the lengths of the pieces to
    /// read it in, its chunks', so each is opened once. None when it is sealed under it.
    #[allow(clippy::type_complexity)]
    pub async fn resealer(
        &self,
        block: Uuid,
        part: be_lib_parts::PartRef,
    ) -> Result<Option<(be_block_store::PartWriter<'_, S>, Vec<u32>)>, ClientError> {
        let key = self.sealing_key_kept(block).await?;
        let vault = self.commits.vault();
        self.fetch(&[part.hash()]).await?;
        if vault.sealed_under(part.hash())? == key {
            return Ok(None);
        }
        let manifest = Manifest {
            content_type: Uuid::nil(),
            root: Some(part),
        };
        self.fetch_nodes(&manifest).await?;
        Ok(Some((vault.part_writer(key)?, vault.chunk_lengths(part)?)))
    }

    /// Uploads `part`, which this device wrote (`part_writer`), and has the server hold it for
    /// `block` until a commit that uses it publishes, so an operation can name it by its ref
    /// and every replica save a commit that reuses it (`host.part-writer` in be-sdk-type-api).
    pub async fn hold_part(
        &self,
        block: Uuid,
        part: be_lib_parts::PartRef,
    ) -> Result<(), ClientError> {
        let objects = self.part_objects(&[part])?;
        self.hold(block, &objects, be_block_protocol::Hold::UntilCommitted)
            .await
    }

    /// Removes from the vault what this device's part writers sealed that nothing here names
    /// (projects/be3/guides/blocks/client.md, "Unnamed parts"): a merge let go of, a writer dropped before
    /// it finished, a part no operation came to name. Kept are the objects of every commit of
    /// each such block this device holds, from its heads (its own, the server's, its summary's,
    /// the one read whole) through their parents, and of every outbox or unsent entry and
    /// journal base, and those an open writer or a part it finished still pins. A block that
    /// keeps edits here (`Refs::keeps_edits`: kept, set aside, or journaled) is passed over,
    /// as an edit may name a part no commit does yet, and so is each of `sealing`, the blocks a
    /// seal may be under way in. Answers how many objects it removed. It runs without
    /// awaiting, and passes over what a writer pinned or another scope claimed while it walked
    /// (`Vault::collect`); a host runs it while idle, so no read or other seal is under way that
    /// has put or found an object and not yet recorded what names it. What waits to be written
    /// goes first: a row on the disk may still name what only the one that waits does not.
    pub fn collect_unnamed(&self, sealing: &HashSet<Uuid>) -> Result<usize, ClientError> {
        Ok(self.commits.vault().collect(|candidates| {
            candidates
                .retain(|block, _| !sealing.contains(block) && !self.refs.keeps_edits(*block));
            let named = self.named_among(candidates)?;
            self.refs.write_waiting()?;
            Ok(named)
        })?)
    }

    /// What names `candidates` (by block) on this device, as `collect_unnamed` keeps it.
    fn named_among(
        &self,
        candidates: &HashMap<Uuid, HashSet<Hash>>,
    ) -> Result<HashSet<Hash>, be_block_store::StoreError> {
        let vault = self.commits.vault();
        let mut marked = HashSet::new();
        if candidates.is_empty() {
            return Ok(marked);
        }
        let mut commits = VecDeque::new();
        let unsent = self
            .refs
            .unsent()
            .into_iter()
            .flat_map(|(_, unsent)| unsent.ops);
        for op in self
            .refs
            .outbox()
            .into_iter()
            .map(|(_, op)| op)
            .chain(unsent)
        {
            match op {
                // A pending commit of a candidate's block is walked below, which finds what its
                // `chunks` list of that block: marking them is defence in depth. Its journal
                // seal's parts and a hold's objects are named by no commit.
                crate::refs::Op::Publish(pending) => {
                    marked.extend(pending.chunks);
                    marked.extend(
                        pending
                            .journals
                            .numbered
                            .iter()
                            .flat_map(|numbered| numbered.base.parts.iter().copied()),
                    );
                    if let Some(journal) = pending.journals.seal {
                        marked.extend(journal.base.parts);
                    }
                    if candidates.contains_key(&pending.block) {
                        commits.push_back(pending.commit);
                    }
                }
                crate::refs::Op::Hold(holding) => marked.extend(holding.objects),
                _ => {}
            }
        }
        for block in candidates.keys() {
            commits.extend(
                [
                    self.refs.head(*block),
                    self.refs.remote(*block),
                    self.refs.summary(*block).and_then(|summary| summary.head),
                    self.refs.held(*block),
                ]
                .into_iter()
                .flatten(),
            );
            if let Some(journal) = self.refs.journal(*block) {
                marked.extend(journal.base.parts);
            }
        }
        // How many candidates nothing marked yet: the walk ends once none is left. It goes a
        // generation at a time from the heads, as what was sealed since the last collection is in
        // the newest commits: all that is behind an older head (the last listing's, say) before
        // the newest one would cost as much as the block's whole history.
        let wanted: HashSet<Hash> = candidates.values().flatten().copied().collect();
        let mut unmarked = wanted
            .iter()
            .filter(|object| !marked.contains(object))
            .count();
        let mut seen = HashSet::new();
        while let Some(commit) = commits.pop_front() {
            if unmarked == 0 {
                break;
            }
            if !seen.insert(commit) {
                continue;
            }
            let Some(held) = self.commits.try_get(commit)? else {
                continue;
            };
            let added = vault.mark(&held.manifest, &mut marked)?;
            unmarked -= added
                .iter()
                .filter(|object| wanted.contains(object))
                .count();
            commits.extend(held.parents);
        }
        Ok(marked)
    }

    /// Every object of `parts`, which this device wrote (`part_writer`) or holds: what a journal's
    /// base names so the server keeps them while it names them (`JournalBase::parts`).
    pub fn part_objects(&self, parts: &[be_lib_parts::PartRef]) -> Result<Vec<Hash>, ClientError> {
        let vault = self.commits.vault();
        let mut objects = Vec::new();
        for part in parts {
            let manifest = be_lib_parts::Manifest {
                content_type: Uuid::nil(),
                root: Some(*part),
            };
            objects.extend(vault.objects(&manifest)?);
        }
        Ok(objects)
    }

    pub fn set_resolver(&self, resolver: Resolver) {
        *self.resolver.lock().unwrap() = Some(resolver);
    }

    pub fn references<C: BlockContent>(&self, block: Uuid, content: &C) -> Vec<Uuid> {
        self.resolve(block, content.references(), &[])
    }

    /// The blocks `references`, named by `block`'s content, are (`Resolver`), beside the
    /// references `block`'s own commit names, `written` (none outside a commit).
    pub fn resolve(&self, block: Uuid, references: Vec<Uuid>, written: &[Uuid]) -> Vec<Uuid> {
        let resolver = self.resolver.lock().unwrap().clone();
        match resolver {
            Some(resolver) => resolver(block, references, written),
            None => references,
        }
    }

    pub async fn manifest(&self, block: Uuid) -> Result<Option<Manifest>, ClientError> {
        let Some(head) = self.remote_head(block).await? else {
            return Ok(None);
        };
        Ok(Some(self.load_head(block, head).await?.manifest))
    }

    pub async fn read_span(
        &self,
        manifest: &Manifest,
        offset: u64,
        length: u64,
    ) -> Result<Vec<u8>, ClientError> {
        self.fetch_range(manifest, offset, length).await?;
        self.retrying(|| Ok(self.commits.vault().read_range(manifest, offset, length)?))
            .await
    }

    /// The block's history the server keeps, or offline the part of it this device holds
    /// (`history_held`), newest first either way. Listed again, it asks only for what changed
    /// since the last listing.
    pub async fn history(&self, block: Uuid) -> Result<Vec<HistoryEntry>, ClientError> {
        let since = self
            .listed_histories
            .lock()
            .unwrap()
            .blocks
            .get(&block)
            .map(|listed| listed.cursor.clone());
        let page = match self.read_history(block, since.clone()).await {
            // What changed after a listing let go meanwhile has nothing to go onto: ask whole.
            Ok(page) if !page.whole => match self.merged_history(block, since, &page) {
                Some(entries) => Ok(entries),
                None => self
                    .read_history(block, None)
                    .await
                    .map(|page| self.take_whole_history(block, page)),
            },
            Ok(page) => Ok(self.take_whole_history(block, page)),
            Err(error) => Err(error),
        };
        match page {
            Err(error) if offline::unreachable(&error) => self.history_held(block),
            Err(error) => {
                // Refused: what was listed is no longer known to stand.
                self.listed_histories.lock().unwrap().blocks.remove(&block);
                Err(error)
            }
            listed => listed,
        }
    }

    pub(super) async fn read_history(
        &self,
        block: Uuid,
        since: Option<Vec<u8>>,
    ) -> Result<be_block_protocol::HistoryPage, ClientError> {
        if !self.is_attached() {
            return Err(ClientError::Disconnected("offline".into()));
        }
        be_block_protocol::read::<be_block_protocol::HistoryPage, _>(
            &self.connection(),
            Some(self.organization),
            be_block_protocol::Query::History { block, since },
        )
        .await
        .map_err(ClientError::from)
        .and_then(|page| page.map_err(ClientError::from))
    }

    /// `block`'s journal as the server has it now, opened. This device keeps none of it.
    pub async fn server_journal(
        &self,
        block: Uuid,
    ) -> Result<Option<be_block_protocol::Journal>, ClientError> {
        if !self.is_attached() {
            return Err(ClientError::Disconnected("offline".into()));
        }
        let journal = be_block_protocol::read::<Option<be_block_protocol::Journal>, _>(
            &self.connection(),
            Some(self.organization),
            be_block_protocol::Query::Journal(block),
        )
        .await??;
        journal
            .map(|journal| self.open_journal(block, journal))
            .transpose()
    }

    /// The history a whole `page` lists, kept to be asked after next.
    fn take_whole_history(
        &self,
        block: Uuid,
        page: be_block_protocol::HistoryPage,
    ) -> Vec<HistoryEntry> {
        let mut entries = page.entries;
        for entry in &mut entries {
            entry.head = page.head == Some(entry.commit);
        }
        self.listed_histories
            .lock()
            .unwrap()
            .keep(block, page.cursor, entries.clone());
        entries
    }

    /// `page`, what changed after the listing read at `since`, laid over that listing if it is
    /// still the one kept, and kept in its place; none if it was let go or replaced meanwhile.
    pub(crate) fn merged_history(
        &self,
        block: Uuid,
        since: Option<Vec<u8>>,
        page: &be_block_protocol::HistoryPage,
    ) -> Option<Vec<HistoryEntry>> {
        let mut listed = self.listed_histories.lock().unwrap();
        let before = listed.blocks.remove(&block)?;
        if since.as_ref() != Some(&before.cursor) {
            return None;
        }
        let mut entries = before.entries;
        entries.retain(|entry| {
            !page.removed.contains(&entry.commit)
                && !page
                    .entries
                    .iter()
                    .any(|added| added.commit == entry.commit)
        });
        let mut merged = page.entries.clone();
        merged.append(&mut entries);
        // Newest first, as the server reads a whole history; the stable sort keeps the later
        // added first where two share a time.
        merged.sort_by(|a, b| b.time.cmp(&a.time));
        for entry in &mut merged {
            entry.head = page.head == Some(entry.commit);
        }
        listed.keep(block, page.cursor.clone(), merged.clone());
        Some(merged)
    }

    /// One page of what changed in the tree of `entry` (`BlockSummary::entry`) after `after`
    /// (`ChangeCursor { changed: since, block: Uuid::max() }` starts), following nothing: what the
    /// connection is told of the tree stays as it was (`changed_since`).
    pub async fn changed_page(
        &self,
        entry: Uuid,
        after: ChangeCursor,
        limit: u32,
    ) -> Result<ChangedPage, ClientError> {
        self.tree_page(entry, after, limit, false).await
    }

    async fn tree_page(
        &self,
        entry: Uuid,
        after: ChangeCursor,
        limit: u32,
        follow: bool,
    ) -> Result<ChangedPage, ClientError> {
        Ok(be_block_protocol::ask::<be_block_protocol::ChangedPage, _>(
            &self.connection(),
            Some(self.organization),
            be_block_protocol::Query::Tree {
                entry: entry,
                after: after,
                limit: limit,
            },
            follow,
        )
        .await??)
    }

    /// Everything that changed after the sequence `since` in the tree of `entry`, every page of
    /// it: the summaries of the blocks in the tree that changed, the blocks that left it, and
    /// the sequence to continue from. The connection follows the entry from then on:
    /// `Event::TreeAdvanced` tells once that its tree changed, and nothing more until it is read
    /// with this again, until `unfollow`. So a tree has one reader with this on a connection: of
    /// two, one would take what the other is to be told of.
    pub async fn changed_since(
        &self,
        entry: Uuid,
        since: u64,
    ) -> Result<(Vec<BlockSummary>, Vec<Uuid>, u64), ClientError> {
        let (mut summaries, mut removed) = (Vec::new(), Vec::new());
        let mut after = ChangeCursor {
            changed: since,
            block: Uuid::max(),
        };
        loop {
            let page = self
                .tree_page(entry, after, be_block_protocol::MAX_CHANGES_PER_PAGE, true)
                .await?;
            summaries.extend(page.summaries);
            removed.extend(page.removed);
            match page.next {
                Some(next) => after = next,
                None => {
                    // Only now: a read left at a page before the last is one the server takes to
                    // be under way, and it tells nothing more of the tree until it is over.
                    self.learn(&summaries).await?;
                    return Ok((summaries, removed, page.sequence));
                }
            }
        }
    }

    /// Reads the summaries of `blocks` and follows them (`Topic::Known`): blocks this device knows
    /// of without following a tree that holds them, as ones known only through a reference, which
    /// names no entry point. The connection hears `Event::KnownChanged` as one changes, and
    /// nothing more of it until it is read again with this. One this account may not know of is
    /// left out, and not followed.
    pub async fn follow_known(&self, blocks: &[Uuid]) -> Result<Vec<BlockSummary>, ClientError> {
        self.summaries(blocks, true).await
    }

    /// Stops following `block` as one this device knows of (`follow_known`).
    pub async fn unfollow_known(&self, block: Uuid) -> Result<(), ClientError> {
        Ok(be_block_protocol::server::client::unfollow(
            &self.connection(),
            Some(self.organization),
            be_block_protocol::Topic::Known(block),
        )
        .await??)
    }

    /// Stops following `entry` (`changed_since`), once no read of it is under way: its next page
    /// would follow it again.
    pub async fn unfollow(&self, entry: Uuid) -> Result<(), ClientError> {
        Ok(be_block_protocol::server::client::unfollow(
            &self.connection(),
            Some(self.organization),
            be_block_protocol::Topic::Tree(entry),
        )
        .await??)
    }

    pub async fn set_parent(&self, block: Uuid, parent: BlockParent) -> Result<(), ClientError> {
        if !self.is_attached()
            || self.refs.has_structural(block)
            || self.refs.creation_set_aside(block)
        {
            return self.move_locally(block, parent);
        }
        let from = match parent {
            BlockParent::Block(_) => self.summary(block).await.ok().and_then(|held| held.parent),
            BlockParent::Root | BlockParent::Detached => None,
        };
        match self.send_parent(block, parent).await {
            Err(error) if offline::unreachable(&error) => self.move_locally(block, parent),
            Err(error) => Err(error),
            Ok(()) => {
                let _ = self.follow_prefixes(block, from, parent).await;
                Ok(())
            }
        }
    }

    pub(crate) async fn send_parent(
        &self,
        block: Uuid,
        parent: BlockParent,
    ) -> Result<(), ClientError> {
        let keys = match parent {
            BlockParent::Detached => KeySet::default(),
            BlockParent::Root | BlockParent::Block(_) => self.rescope(block, parent, false).await?,
        };
        let placement = self.signed_parent(block, parent).await?;
        let mut ops = vec![be_block_protocol::Op::Move {
            block: block,
            parent: parent,
            placement: placement,
        }];
        if !keys.is_empty() {
            ops.push(be_block_protocol::Op::PutKeys(
                be_block_protocol::PutKeys::Rows(keys.clone()),
            ));
        }
        be_block_protocol::write_all::<(), _>(&self.connection(), Some(self.organization), ops)
            .await??;
        self.recorded(&keys);
        Ok(())
    }

    /// The parent record moving `block` to `parent`, the next entry of its log: signed on this
    /// account's Edit or above from the block's own log, else from administering the
    /// organization, else from the nearest block its signed parent records place it under.
    async fn signed_parent(
        &self,
        block: Uuid,
        parent: BlockParent,
    ) -> Result<Vec<u8>, ClientError> {
        use be_block_keys::{Authority, Level, LogKind, Parent, Record};
        let placement = self.placement(parent).await?;
        // A record signed on a log this device never pinned the root of (an administrator's
        // reach through escrow) chains only to the head it names, so the server cannot append
        // it anywhere but the log it served.
        let checked = match self.checked_access(block).await {
            Err(ClientError::Locked(locked)) if locked == block => {
                let entries = self.served_log(block).await?;
                let root = entries
                    .first()
                    .map(be_block_keys::Step::hash)
                    .ok_or(ClientError::Forged(block))?;
                self.checked_from(block, root).await?
            }
            checked => checked?.1,
        };
        let me = self.keys.account().into_bytes();
        let authority = match checked.holding(LogKind::Block, me, Level::Edit) {
            Some(_) => Authority::Log,
            None => self.authority_outside(block, &checked, Level::Edit).await?,
        };
        checked
            .next(
                self.keys.identity(),
                me,
                self.block_log(block),
                Record::Parent(Parent {
                    placement,
                    authority,
                }),
            )
            .map(|entry| entry.encode())
            .ok_or_else(|| {
                ClientError::Refused(
                    ErrorCode::PermissionDenied,
                    format!("this account is not served the whole log of block {block}"),
                )
            })
    }

    fn recorded(&self, keys: &KeySet) {
        let _ = self.refs.add_keys(keys);
        self.keys.record(keys);
        for row in keys.keys.iter().filter(|row| row.kind == KeyKind::Data) {
            self.make_current(row.block, row.id);
        }
    }

    /// Shares `block` with `account`, whose keys this device verified as `identity`: seals it
    /// the block's key and grants `access` by a signed record naming those keys.
    pub async fn share(
        &self,
        block: Uuid,
        account: Uuid,
        access: Access,
        identity: &be_block_keys::PublicIdentity,
    ) -> Result<(), ClientError> {
        self.share_sealed(block, account, access, &identity.public, Some(*identity))
            .await
    }

    async fn share_sealed(
        &self,
        block: Uuid,
        account: Uuid,
        access: Access,
        public: &RecoveryPublic,
        identity: Option<be_block_keys::PublicIdentity>,
    ) -> Result<(), ClientError> {
        let grant = || self.grant_as(block, account, access, identity);
        if !access.can_view() {
            return grant().await;
        }
        // The key goes with the grant, in one write: the grant tells the account's devices at
        // once, and a device that finds no key for the block then shows it locked until
        // something else opens a key; and a refused grant takes the key with it, as a device
        // takes a contact's key without a grant (`KeyBook::sender_may` checks the sender).
        // Not when this device thinks the grant will be refused: a refused grant leaves the
        // block as it was, not made a scope of its own, and one it was wrong about is keyed
        // after.
        match self.summary(block).await?.access.can_manage() {
            true => {
                let sealed = self.share_key(block, account, public).await?;
                let grant = self.grant_op(block, account, access, identity).await?;
                self.write_appending(vec![
                    be_block_protocol::Op::PutKeys(be_block_protocol::PutKeys::Rows(
                        sealed.clone(),
                    )),
                    grant,
                ])
                .await?;
                self.recorded(&sealed);
                Ok(())
            }
            false => {
                grant().await?;
                self.seal_share(block, account, public).await
            }
        }
    }

    pub async fn open_inside(&self, block: Uuid, access: Access) -> Result<(), ClientError> {
        let grant = || self.grant(block, be_block_graph::ANYONE_INSIDE, access);
        if !access.can_view() {
            return grant().await;
        }
        // As `share`. Its author opens a kind of settings while editing it, so editing is the
        // least the server takes.
        let keyed_first = self.summary(block).await?.access.can_edit();
        if !keyed_first {
            grant().await?;
        }
        let keys = self.own_scope(block).await?;
        self.put_keys(keys).await?;
        if keyed_first {
            grant().await?;
        }
        Ok(())
    }

    pub async fn seal_share(
        &self,
        block: Uuid,
        account: Uuid,
        public: &be_block_keys::RecoveryPublic,
    ) -> Result<(), ClientError> {
        let sealed = self.share_key(block, account, public).await?;
        self.put_keys(sealed).await
    }

    /// Makes `block` a scope of its own, which the server then holds, and answers its key sealed
    /// to `account` by `public`, for the caller to send.
    async fn share_key(
        &self,
        block: Uuid,
        account: Uuid,
        public: &be_block_keys::RecoveryPublic,
    ) -> Result<KeySet, ClientError> {
        let keys = self.own_scope(block).await?;
        self.put_keys(keys).await?;
        let scope = self
            .keys
            .scope_key(block)
            .ok_or(ClientError::Locked(block))?;
        Ok(KeySet {
            keys: Vec::new(),
            wrapped: vec![self.keys.seal_to(scope, account, public)?],
        })
    }

    /// Makes `block` a scope of its own and answers its key as a share link hands it over.
    pub async fn offer_scope(
        &self,
        block: Uuid,
        access: Access,
    ) -> Result<crate::ScopeOffer, ClientError> {
        let keys = self.own_scope(block).await?;
        self.put_keys(keys).await?;
        let key = self
            .keys
            .scope_key(block)
            .ok_or(ClientError::Locked(block))?;
        let secret = self
            .keys
            .carried_plain(key)
            .map_err(|_| ClientError::Locked(block))?;
        Ok(crate::ScopeOffer {
            organization: self.organization,
            block,
            access,
            key,
            secret,
        })
    }

    async fn own_scope(&self, block: Uuid) -> Result<KeySet, ClientError> {
        let parent = parent_of(&self.summary(block).await?)?;
        self.rescope(block, parent, true).await
    }

    /// Once the server holds a creation, wraps its scope keys under this device's escrow when
    /// they were made under an earlier one: an escrow key adopted meanwhile (`make_escrow`) was
    /// minted after the creation read which escrow to wrap them under. A creation the server
    /// took before that adoption is in the key work the rotation reads after it; if this fails,
    /// the key stays in that key work for the next `tend`.
    pub(crate) async fn escrow_created(&self, keys: &KeySet) {
        let Some(escrow) = self.keys.escrow() else {
            return;
        };
        let mut late = KeySet::default();
        for row in keys.keys.iter().filter(|row| row.kind == KeyKind::Scope) {
            let wrapped = keys
                .wrapped
                .iter()
                .any(|wrap| wrap.key == row.id && wrap.wrapped_by == WrappedBy::Key(escrow.id));
            if !wrapped && let Ok(Some(wrap)) = self.keys.escrow_wrap_under(row.id, &escrow) {
                late.wrapped.push(wrap);
            }
        }
        let _ = self.put_keys(late).await;
    }

    async fn put_keys(&self, keys: KeySet) -> Result<(), ClientError> {
        if keys.is_empty() {
            return Ok(());
        }
        be_block_protocol::write::<(), _>(
            &self.connection(),
            Some(self.organization),
            be_block_protocol::Op::PutKeys(be_block_protocol::PutKeys::Rows(keys.clone())),
        )
        .await??;
        self.recorded(&keys);
        Ok(())
    }

    async fn rescope(
        &self,
        block: Uuid,
        parent: BlockParent,
        own: bool,
    ) -> Result<KeySet, ClientError> {
        let moved = self.summary(block).await?;
        // Made a scope where it lies, its key goes under the parent's scope only once the signed
        // parent records place it there; a move places it by its own record.
        if own && let BlockParent::Block(above) = parent {
            self.signed_below(block, above).await?;
        }
        let shared = own
            || (moved.scope == Some(block) && matches!(moved.parent, Some(BlockParent::Block(_))));
        let parent_scope = match parent {
            BlockParent::Block(parent) => Some(self.scope_under(parent).await?),
            BlockParent::Root | BlockParent::Detached => None,
        };
        let mut keys = KeySet::default();
        if moved.owner_only {
            return Ok(keys);
        }
        let (scope, under) = match (shared, parent_scope) {
            (false, Some(under)) => under,
            (_, parent_scope) => {
                let parent_scope = parent_scope.map(|(_, key)| key);
                let own = match self.keys.scope_key(block) {
                    Some(own) => own,
                    // It is a scope whose key this device does not open. A key from when it was one
                    // before is no matter: nothing in it is under that now.
                    None if moved.scope == Some(block)
                        && !self.keys.keys_of(block, KeyKind::Scope).is_empty() =>
                    {
                        return Err(ClientError::Locked(block));
                    }
                    None => {
                        let (own, minted) = self.keys.mint_scope(block, parent_scope)?;
                        keys.extend(minted);
                        own
                    }
                };
                if let Some(parent_scope) = parent_scope
                    && !self
                        .keys
                        .wrapped_by(own)
                        .contains(&WrappedBy::Key(parent_scope))
                    && keys.keys.is_empty()
                {
                    keys.wrapped.push(self.keys.wrap(own, parent_scope)?);
                }
                (block, own)
            }
        };
        let wrapped_under = |key: Uuid| self.keys.wrapped_by(key).contains(&WrappedBy::Key(under));
        // Within the scope it was in, what lies below it is wrapped as it was. Into another, each
        // block below is looked at, though the moved one's key is wrapped there already (it was
        // there before): one made below it since is not, and the server checks every one
        // (`keys::Whole::Moved`).
        if moved.scope == Some(scope) && moved.key.is_some_and(wrapped_under) {
            return Ok(keys);
        }
        let mut level = vec![moved];
        while !level.is_empty() {
            let mut below = Vec::new();
            for node in level {
                if node.id != block && (!node.access.can_view() || node.owner_only) {
                    continue;
                }
                // Listed below the moved block: rewrapped under its new scope only if the signed
                // parent records place it there.
                if node.id != block
                    && let BlockParent::Block(listed) = parent_of(&node)?
                {
                    self.placed_under(node.id, listed).await?;
                }
                if node.id != block && node.scope == Some(node.id) {
                    // Not inside a block readable by its author alone, which the walk skips: a
                    // nested scope's key wrapped under one too (a scope moved out of it) is
                    // wrapped under the new scope as well, as the server checks.
                    if let Some(nested) = self.keys.scope_key(node.id)
                        && !wrapped_under(nested)
                    {
                        keys.wrapped.push(self.keys.wrap(nested, under)?);
                    }
                    continue;
                }
                if !node.key.is_some_and(wrapped_under) {
                    for row in self.keys.keys_of(node.id, KeyKind::Data) {
                        let usable = self.keys.trusted(row.id) && !self.keys.unmade(row.id);
                        if usable && !wrapped_under(row.id) {
                            keys.wrapped.push(self.keys.wrap(row.id, under)?);
                        }
                    }
                    let (_, fresh) = self.keys.mint_data(node.id, under)?;
                    keys.extend(fresh);
                }
                below.push(self.children(BlockParent::Block(node.id)));
            }
            level = futures_util::future::try_join_all(below)
                .await?
                .into_iter()
                .flatten()
                .collect();
        }
        Ok(keys)
    }

    pub async fn children(&self, parent: BlockParent) -> Result<Vec<BlockSummary>, ClientError> {
        self.list(Listing::Children(parent)).await
    }

    pub async fn grant(
        &self,
        block: Uuid,
        account: Uuid,
        access: Access,
    ) -> Result<(), ClientError> {
        self.grant_as(block, account, access, None).await
    }

    async fn grant_as(
        &self,
        block: Uuid,
        account: Uuid,
        access: Access,
        identity: Option<be_block_keys::PublicIdentity>,
    ) -> Result<(), ClientError> {
        let grant = self.grant_op(block, account, access, identity).await?;
        self.write_appending(vec![grant]).await?;
        Ok(())
    }

    /// Writes `ops` in one write, noting the access log records they carry
    /// (`be_block_protocol::Op::log_records`). Every write that may append a lowering goes
    /// through here, a person's removal too (`Peer::remove_member`: `Op::DeleteAgent` for an
    /// agent, a member record for anyone else). A new phrase does not
    /// (`contacts::set_recovery_key_in`, `Op::SetRecoveryKey`): what it changes in the logs goes
    /// with a rotation of the account block's keys in the same write, so nothing is sealed
    /// after it under an epoch from before.
    pub(crate) async fn write_appending(
        &self,
        ops: Vec<be_block_protocol::Op>,
    ) -> Result<(), ClientError> {
        Ok(self.write_committing(ops, true).await??)
    }

    /// `write_marked`, each lowering this account signs in `ops` first signed again committing
    /// to the logs below the server says it must (`commit_below`) when `commit`, or once the
    /// server refuses the write for a log below that moved (`ErrorCode::BelowMoved`). A lowering
    /// sent again is sent first as it was, so the server still finds one that landed. Signed
    /// again at most `BELOW_TRIES` times: a log below that keeps moving fails the write as
    /// `BelowMoved` rather than have it spin, and nothing of it lands.
    async fn write_committing(
        &self,
        mut ops: Vec<be_block_protocol::Op>,
        mut commit: bool,
    ) -> Result<Result<(), be_block_protocol::Error>, ClientError> {
        let mut refused = None;
        for _ in 0..BELOW_TRIES {
            if commit {
                self.commit_below(&mut ops).await?;
            }
            match self.write_marked(ops.clone()).await? {
                Err(error) if error.code == ErrorCode::BelowMoved => {
                    refused = Some(error);
                    commit = true;
                }
                written => return Ok(written),
            }
        }
        Ok(Err(refused.unwrap_or_else(|| {
            be_block_protocol::Error::new(ErrorCode::BelowMoved, "the logs below kept moving")
        })))
    }

    /// Signs again each lowering this account signed in `ops`, committing to what the server says
    /// it must (`Query::Below`; projects/be3/guides/blocks/keys.md, "Commitments below"): the logs
    /// below where those it lowers signed on its log's authority, at their heads now. One the
    /// server will not answer for (an entry that follows another of the same write, not the log's
    /// head now) is left as it is, for the write to settle.
    pub(crate) async fn commit_below(
        &self,
        ops: &mut [be_block_protocol::Op],
    ) -> Result<(), ClientError> {
        let me = self.keys.account().into_bytes();
        for op in ops.iter_mut() {
            for record in op.log_records_mut() {
                let Ok(entry) = be_block_keys::Entry::decode(record) else {
                    continue;
                };
                if !entry.outline.lowers || entry.signer != me {
                    continue;
                }
                let kind = match entry.log.kind() {
                    be_block_keys::LogKind::Organization => {
                        be_block_protocol::LogKind::Organization
                    }
                    be_block_keys::LogKind::Block => be_block_protocol::LogKind::Block,
                };
                let asked = be_block_protocol::read::<Vec<be_block_protocol::Below>, _>(
                    &self.connection(),
                    Some(self.organization),
                    be_block_protocol::Query::Below {
                        kind,
                        log: Uuid::from_bytes(entry.log.id()),
                        entry: record.clone(),
                    },
                )
                .await?;
                let Ok(below) = asked else {
                    continue;
                };
                let mut below: Vec<be_block_keys::Below> = below
                    .into_iter()
                    .map(|below| be_block_keys::Below {
                        block: below.block.into_bytes(),
                        head: below.head,
                    })
                    .collect();
                below.sort();
                below.dedup();
                if below != entry.below {
                    *record = entry.committing(self.keys.identity(), below).encode();
                }
            }
        }
        Ok(())
    }

    /// `write_appending`'s write, answered as the server answered it, or an error when it was
    /// not sent or its answer never came. Each op that lowers anyone marks its log unsure
    /// before the write is sent, and is kept with the log's unsure row (`KeyBook::sending`,
    /// `Refs::set_unsure`), so that however the write ends (with no answer, dropped, or the
    /// process stopped while it was out) the next seal reads the log again rather than judge by
    /// one from before the lowering, and the read that answers sends it again if the log does
    /// not hold it (`answered`); a mark that cannot be kept sends nothing. Once the server took
    /// the write its lowerings are awaited (`appended`), once it refused it nothing landed, and
    /// either way they leave the row, and the mark goes with the last; with no answer they stay
    /// until a read answers.
    async fn write_marked(
        &self,
        ops: Vec<be_block_protocol::Op>,
    ) -> Result<Result<(), be_block_protocol::Error>, ClientError> {
        let mut marked = Marked {
            keys: &self.keys,
            marks: Vec::new(),
        };
        for op in &ops {
            for record in op.log_records() {
                let _rows = self.unsure_rows.lock().unwrap();
                let Some(mark) = self.keys.sending(record) else {
                    continue;
                };
                let sent = SentLowering::of(op);
                self.forget_log_reads(mark.log);
                let mut unsent = self.refs.unsent_lowerings(mark.log);
                if !unsent.contains(&sent) {
                    unsent.push(sent.clone());
                }
                marked.marks.push((mark, sent));
                self.refs.set_unsure(mark.log, Some(unsent))?;
            }
        }
        let written = be_block_protocol::write_all::<(), _>(
            &self.connection(),
            Some(self.organization),
            ops.clone(),
        )
        .await;
        if let Ok(Ok(())) = &written {
            for op in &ops {
                self.appended(op);
            }
        }
        let settled = matches!(written, Ok(_));
        // Popped one at a time, so a panic leaves the rest for `Marked` to settle.
        while let Some((mark, sent)) = marked.marks.pop() {
            let unkept = self.unsure_rows.lock().unwrap();
            let mut unsent = self.refs.unsent_lowerings(mark.log);
            if settled {
                unsent.retain(|kept| *kept != sent);
            }
            // Another lowering to the log whose write went unanswered keeps the mark for a read
            // to answer. A lowering awaited only in memory is cleared from the refs by no mark:
            // a restart must still read its log first.
            if self.keys.sent(mark, settled && unsent.is_empty()) && !unkept.contains(&mark.log) {
                self.clear_unsure(mark.log);
            } else if settled && let Err(error) = self.refs.set_unsure(mark.log, Some(unsent)) {
                tracing::warn!("an access log's unsent lowerings were not kept: {error}");
            }
        }
        Ok(written?)
    }

    /// `error`, which a read of `log` ended with: noted when the log stops at what only a newer
    /// build knows (`KeyBook::stopped`), so each key it judges asks for it again until a read
    /// gets past it.
    fn stopped(&self, log: Uuid, error: ClientError) -> ClientError {
        if matches!(error, ClientError::Newer(_)) {
            self.keys.stopped(log);
            self.forget_log_reads(log);
        }
        error
    }

    /// Drops this run's marks that `log` was read for each key (`log_reads`), so the next
    /// `outdated` reads it again.
    fn forget_log_reads(&self, log: Uuid) {
        let mut reads = self.log_reads.lock().unwrap();
        reads.forgets += 1;
        reads.answered.retain(|(_, read)| *read != log);
    }

    /// Notes each access log record `op`, which the server just took, carries
    /// (`KeyBook::appended`): one that lowered anyone has the epochs before it outdated here at
    /// once, and its log read again before each seal until it shows it (`read_logs`), rather
    /// than this device sealing on by the log it read before signing it.
    fn appended(&self, op: &be_block_protocol::Op) {
        for log in op
            .log_records()
            .into_iter()
            .filter_map(|record| self.keys.appended(record))
        {
            self.keep_awaited(log);
        }
    }

    /// Writes again the lowering this device awaits on `log` when the refs did not take it
    /// (`keep_awaited`), at each read of the log, withheld or not, so its unsure row can go.
    pub(crate) fn keep_unkept(&self, log: Uuid) {
        if self.unsure_rows.lock().unwrap().contains(&log) {
            self.keep_awaited(log);
        }
    }

    /// Writes the lowerings this device awaits on `log` (`KeyBook::awaited`) to the refs, or
    /// clears them once a log checked here holds them all, so a restart still withholds a log served
    /// short of it. A lost append (an honest server restored from a backup made before it)
    /// leaves the log withheld here until it is appended again, which fails closed. One the
    /// refs refuse is listed in `unsure_rows`, which keeps the log's unsure row until it is
    /// written (tried again at each read of the log, `take_checked`); once it is, an unsure row
    /// no mark in memory holds goes.
    pub(crate) fn keep_awaited(&self, log: Uuid) {
        let mut unkept = self.unsure_rows.lock().unwrap();
        self.keep_awaited_held(&mut unkept, log);
    }

    /// `keep_awaited`, with `unsure_rows` held as `unkept`. Once written, the log's unsure
    /// row goes when no mark in memory holds it and it keeps no lowering of its own to send.
    fn keep_awaited_held(&self, unkept: &mut HashSet<Uuid>, log: Uuid) {
        match self.refs.set_awaited(log, self.keys.awaited(log)) {
            Ok(()) => {
                if unkept.remove(&log)
                    && self.keys.is_unsure(log).is_none()
                    && self.refs.unsent_lowerings(log).is_empty()
                {
                    self.clear_unsure(log);
                }
            }
            Err(error) => {
                tracing::warn!("an awaited access log entry was not kept: {error}");
                unkept.insert(log);
            }
        }
    }

    /// The op granting `access` to `account`, by the record `signed_grant` signs.
    pub(crate) async fn grant_op(
        &self,
        block: Uuid,
        account: Uuid,
        access: Access,
        identity: Option<be_block_keys::PublicIdentity>,
    ) -> Result<be_block_protocol::Op, ClientError> {
        let signed = self.signed_grant(block, account, access, identity).await?;
        Ok(be_block_protocol::Op::AppendLog(
            be_block_protocol::LogRecord::Grant {
                block,
                account,
                access,
                signed,
            },
        ))
    }

    /// The record granting `access` to `account`, whose keys are `identity`, as `grant` signs
    /// it: for an account this device made the keys of (an agent), sent with its making.
    pub async fn grant_record(
        &self,
        block: Uuid,
        account: Uuid,
        access: Access,
        identity: be_block_keys::PublicIdentity,
    ) -> Result<Vec<u8>, ClientError> {
        self.signed_grant(block, account, access, Some(identity))
            .await?
            .ok_or(ClientError::Unexpected)
    }

    /// Offers ownership of `block`, which this account owns, to `account`, a verified contact
    /// (projects/be3/guides/blocks/keys.md, "Owner records"): seals them the block's key, then sends an owner
    /// record naming the keys this device verified for them, which moves nothing until they
    /// accept it (`accept_ownership`). Offering it to this account withdraws an offer.
    pub async fn transfer(&self, block: Uuid, account: Uuid) -> Result<(), ClientError> {
        use be_block_keys::{Owner, Record};
        let me = self.keys.account().into_bytes();
        let (_, checked) = self.checked_access(block).await?;
        let not_owner = || {
            ClientError::Refused(
                ErrorCode::PermissionDenied,
                format!("this account does not own block {block}, so offers it to no one"),
            )
        };
        if checked.owner != Some(me) {
            return Err(not_owner());
        }
        let identity = match account == self.keys.account() {
            true => self.keys.identity().identity(),
            false => self.verified_identity(account).ok_or_else(|| {
                ClientError::Refused(
                    ErrorCode::NotAContact,
                    "offer ownership only to your contacts: send them a contact link first".into(),
                )
            })?,
        };
        // The block's key goes with the offer, so whom it is offered to can see what they
        // would own before accepting it, and reads it from the moment they do.
        let checked = match account == self.keys.account() {
            true => checked,
            false => {
                self.seal_share(block, account, &identity.public).await?;
                self.checked_access(block).await?.1
            }
        };
        let record = checked
            .next(
                self.keys.identity(),
                me,
                self.block_log(block),
                Record::Owner(Owner {
                    account: account.into_bytes(),
                    identity,
                }),
            )
            .filter(|_| checked.owner == Some(me))
            .ok_or_else(not_owner)?
            .encode();
        self.append_owner(block, record).await
    }

    /// The blocks offered to this account in the organization, not yet accepted or withdrawn.
    pub async fn owner_offers(&self) -> Result<Vec<be_block_protocol::OwnerOffer>, ClientError> {
        Ok(
            be_block_protocol::read::<Vec<be_block_protocol::OwnerOffer>, _>(
                &self.connection(),
                Some(self.organization),
                be_block_protocol::Query::OwnerOffers,
            )
            .await??,
        )
    }

    /// Accepts `block`, which its owner offered this account (`transfer`): an owner record naming
    /// this account with its keys, signed after the head of the block's log, which the offer
    /// must name as they are; ownership moves with it. A block this device never pinned the root
    /// of is checked from the root as served, which the offer then vouches for: it must come from
    /// the block's owner, a contact signing with the key this device verified for them, as a
    /// Join member takes a root its verified granter's record vouches for.
    pub async fn accept_ownership(&self, block: Uuid) -> Result<(), ClientError> {
        use be_block_keys::{Owner, Record};
        let me = self.keys.account().into_bytes();
        let identity = self.keys.identity().identity();
        let (_, checked) = match self.keys.root_pin(block) {
            crate::keys::RootPin::Unknown => {
                let served = self.served_log(block).await?;
                let root = served.first().ok_or(ClientError::Forged(block))?.hash();
                self.checked_rooted(block, root).await?
            }
            _ => self.checked_access(block).await?,
        };
        let vouched = checked.owner.is_some_and(|owner| {
            self.verified_identity(Uuid::from_bytes(owner))
                .is_some_and(|verified| checked.signers.get(&owner) == Some(&verified.signing))
        });
        let record = checked
            .offered
            .filter(|offered| vouched && *offered == (me, identity))
            .and_then(|_| {
                checked.next(
                    self.keys.identity(),
                    me,
                    self.block_log(block),
                    Record::Owner(Owner {
                        account: me,
                        identity,
                    }),
                )
            })
            .ok_or_else(|| {
                ClientError::Refused(
                    ErrorCode::PermissionDenied,
                    format!("block {block} is not offered to this account"),
                )
            })?
            .encode();
        self.append_owner(block, record).await
    }

    async fn append_owner(&self, block: Uuid, signed: Vec<u8>) -> Result<(), ClientError> {
        let op = be_block_protocol::Op::AppendLog(be_block_protocol::LogRecord::Owner {
            block: block,
            signed: signed,
        });
        self.write_appending(vec![op]).await?;
        Ok(())
    }

    pub async fn list_access(&self, block: Uuid) -> Result<AccessList, ClientError> {
        Ok(be_block_protocol::read::<be_block_protocol::AccessList, _>(
            &self.connection(),
            Some(self.organization),
            be_block_protocol::Query::Access(block),
        )
        .await??)
    }

    /// The accounts that may view `block`, with the names they gave the server: what the
    /// server says, which only a contact's card can vouch for.
    pub async fn names(
        &self,
        block: Uuid,
    ) -> Result<Vec<be_block_protocol::AccountName>, ClientError> {
        Ok(
            be_block_protocol::read::<Vec<be_block_protocol::AccountName>, _>(
                &self.connection(),
                Some(self.organization),
                be_block_protocol::Query::Names(block),
            )
            .await??,
        )
    }

    /// Relays `payload`, a message of `block`'s type module, to a participant of its session or
    /// to all, sealed under the block's key and framed apart from what the stack relays of its
    /// own (`forks::Relayed`).
    pub async fn relay(
        &self,
        block: Uuid,
        to: Option<ClientId>,
        payload: &[u8],
    ) -> Result<Answer<()>, ClientError> {
        self.relay_own(block, to, &forks::Relayed::Module(payload.to_vec()))
            .await
    }

    async fn relay_own(
        &self,
        block: Uuid,
        to: Option<ClientId>,
        relayed: &forks::Relayed,
    ) -> Result<Answer<()>, ClientError> {
        let key = self.sealing_key(block).await?;
        let relayed = be_wasm_schema::encode(relayed).expect("a relay always encodes");
        let sealed = self.commits.vault().seal(key, &relayed)?;
        Ok(self.connection().relay(block, to, sealed))
    }

    /// A relay of `block`'s session (`Peer::open_for`): a message of its type module, or one
    /// the stack relays of its own; none for one this build does not know, which is dropped.
    pub fn unseal(
        &self,
        block: Uuid,
        payload: &[u8],
    ) -> Result<Option<forks::Relayed>, ClientError> {
        let plain = self.open_for(block, payload).map_err(locked)?;
        Ok(forks::Relayed::of(&plain))
    }

    /// `sealed` bytes the server hands over as `block`'s (its metadata, a relay of its session,
    /// its journal, a notification about it): refused unless one of `block`'s keys sealed them,
    /// since the server could hand over another block's, which a device would show as this
    /// block's.
    pub fn open_for(&self, block: Uuid, sealed: &[u8]) -> Result<Vec<u8>, ClientError> {
        let key = be_block_store::sealed_key(sealed)?;
        if self.keys.has(key) && self.keys.block_of(key) != Some(block) {
            return Err(ClientError::Forged(block));
        }
        Ok(self.commits.vault().open(sealed)?)
    }

    pub fn first_search_for(&self, key: Uuid) -> bool {
        self.tried.lock().unwrap().insert(key)
    }
}

/// The lowerings `Peer::write_appending` marked before sending (`KeyBook::sending`): a write
/// dropped before its answer (the task aborted, the app quitting) notes each as ended with no
/// answer, so its mark stays for a read to answer.
struct Marked<'a> {
    keys: &'a KeyBook,
    marks: Vec<(crate::keys::Sending, SentLowering)>,
}

impl Drop for Marked<'_> {
    fn drop(&mut self) {
        for (mark, _) in self.marks.drain(..) {
            self.keys.sent(mark, false);
        }
    }
}

pub(crate) fn scope_of(summary: &BlockSummary) -> Result<Uuid, ClientError> {
    summary.scope.ok_or_else(|| unseen(summary.id))
}

pub(crate) fn parent_of(summary: &BlockSummary) -> Result<BlockParent, ClientError> {
    summary.parent.ok_or_else(|| unseen(summary.id))
}

fn unseen(block: Uuid) -> ClientError {
    ClientError::Refused(
        ErrorCode::PermissionDenied,
        format!("block {block} is not readable by this account"),
    )
}

fn locked(error: impl Into<ClientError>) -> ClientError {
    match error.into() {
        ClientError::Store(StoreError::MissingKey(key)) => ClientError::Locked(key),
        other => other,
    }
}

/// Refuses a block's references past what the server keeps (`MAX_REFERENCES`) before anything
/// is sealed or put in the outbox, so a change that could never be sent is never kept.
fn bounded(references: Vec<Uuid>) -> Result<Vec<Uuid>, ClientError> {
    match references.len() <= be_block_protocol::MAX_REFERENCES {
        true => Ok(references),
        false => Err(ClientError::Refused(
            ErrorCode::InvalidRequest,
            format!(
                "a block may reference at most {} blocks, not {}",
                be_block_protocol::MAX_REFERENCES,
                references.len()
            ),
        )),
    }
}

/// Whether two lists of references without repeats name the same blocks. Their order says nothing
/// the content does not: a list a document keeps up to date holds what was added last at its end,
/// and one read anew holds it where it stands.
fn same_blocks(before: &[Uuid], now: &[Uuid]) -> bool {
    before == now
        || before.len() == now.len()
            && before.iter().collect::<HashSet<_>>() == now.iter().collect()
}

fn deduplicated(references: Vec<Uuid>) -> Vec<Uuid> {
    let mut seen = std::collections::HashSet::new();
    references
        .into_iter()
        .filter(|reference| seen.insert(*reference))
        .collect()
}

/// The block a listing is about, which the server must know to answer it.
/// Whether a summary read after its listing's first page still belongs to it, as far as the
/// summary tells: a block the reader may only know exists carries no parent, so it is kept, and
/// no summary names what a block references, so a backref or a reference is kept too.
fn still_in(listing: Listing, summary: &BlockSummary) -> bool {
    let viewed = summary.access.can_view();
    match listing {
        Listing::Children(parent) => !viewed || summary.parent == Some(parent),
        Listing::Deleted => !viewed || (summary.parent.is_some() && !summary.held),
        Listing::Shared | Listing::OpenSettings(_) => viewed,
        Listing::Backrefs(_) | Listing::References(_) => true,
    }
}

fn about(listing: Listing) -> Option<Uuid> {
    match listing {
        Listing::OpenSettings(block)
        | Listing::References(block)
        | Listing::Backrefs(block)
        | Listing::Children(BlockParent::Block(block)) => Some(block),
        Listing::Children(_) | Listing::Shared | Listing::Deleted => None,
    }
}

/// `access` as an access log's level.
fn grant_level(access: Access) -> be_block_keys::Level {
    match access {
        Access::None => be_block_keys::Level::None,
        Access::KnowExists => be_block_keys::Level::KnowExists,
        Access::Join => be_block_keys::Level::Join,
        Access::View => be_block_keys::Level::View,
        Access::Edit => be_block_keys::Level::Edit,
        Access::Manage => be_block_keys::Level::Manage,
    }
}

/// The logs around a block's (`Peer::logs_around`): the organization's, with the root this
/// account pinned, and those of the blocks named, as served.
#[derive(Default)]
struct Around {
    organization: Option<(be_block_keys::EntryHash, Vec<be_block_keys::Step>)>,
    held: HashMap<Uuid, Vec<be_block_keys::Step>>,
    /// The logs named that could not be read this time (the server unreachable, or answering
    /// otherwise than with a refusal), each with why: what follows from one of them is not known
    /// yet.
    unread: HashMap<Uuid, ClientError>,
    /// The peer's logs checked as of a head, which the check takes and adds to.
    kept: Option<Arc<be_block_keys::CheckedAsOf>>,
}

/// An access log as served (`Peer::served_access`): `sent`, the log from its root when `from` is
/// 0, else the entries after `held`, the whole log this device holds, which must be `from` long:
/// every one whole, as only a log served whole is sent so, the first naming its last as the one
/// before. None for a log the server made up otherwise.
pub(crate) fn extended(
    held: Option<&[be_block_keys::Step]>,
    from: u64,
    sent: Vec<be_block_keys::Step>,
) -> Option<Vec<be_block_keys::Step>> {
    if from == 0 {
        return Some(sent);
    }
    let held = held.filter(|held| held.len() as u64 == from)?;
    let head = held.last().map(be_block_keys::Step::hash);
    if sent.iter().any(|step| step.entry().is_none())
        || sent
            .first()
            .is_some_and(|first| first.entry().and_then(|entry| entry.outline.previous) != head)
    {
        return None;
    }
    Some(held.iter().cloned().chain(sent).collect())
}

/// Whether a log names its signers' right outside itself: then the logs around it are read to
/// check it (`Peer::logs_around`).
fn cites(entries: &[be_block_keys::Step]) -> bool {
    entries
        .iter()
        .filter_map(be_block_keys::Step::entry)
        .any(|entry| {
            entry
                .record
                .authority()
                .is_some_and(|authority| *authority != be_block_keys::Authority::Log)
        })
}

/// The blocks a log's whole entries name as where their signers' right comes from: every block
/// on an `Authority::Inherited` chain.
fn named_blocks(entries: &[be_block_keys::Step]) -> impl Iterator<Item = Uuid> + '_ {
    entries
        .iter()
        .filter_map(be_block_keys::Step::entry)
        .flat_map(|entry| match entry.record.authority() {
            Some(be_block_keys::Authority::Inherited(chain)) => chain.clone(),
            _ => Vec::new(),
        })
        .map(|link| Uuid::from_bytes(link.block))
}

/// The entries `sent` carry to `log`'s log, decoded: what a lowering sent again appends there.
fn unsent_entries(sent: &[SentLowering], log: Uuid) -> Vec<be_block_keys::Entry> {
    sent.iter()
        .flat_map(|sent| &sent.records)
        .filter_map(|record| be_block_keys::Entry::decode(record).ok())
        .filter(|entry| entry.log.id() == log.into_bytes())
        .collect()
}

/// Why a step of the log of `id` a server sent does not read: a newer build signed it, or nobody
/// did.
pub(crate) fn unread(id: Uuid, error: be_block_keys::KeyError) -> ClientError {
    match error {
        be_block_keys::KeyError::Newer => ClientError::Newer(id),
        _ => ClientError::Forged(id),
    }
}

/// The logs `records`, an operation's, carry a lowering to, each once: those its write marks unsure
/// (`KeyBook::sending`). One op can lower several: a member record and its revocations in each
/// block, say.
fn lowered_logs(records: &[Vec<u8>]) -> Vec<Uuid> {
    let mut logs = Vec::new();
    for record in records {
        if let Ok(entry) = be_block_keys::Entry::decode(record)
            && entry.outline.lowers
            && !logs.contains(&Uuid::from_bytes(entry.log.id()))
        {
            logs.push(Uuid::from_bytes(entry.log.id()));
        }
    }
    logs
}

impl Around {
    /// Whether `entries` follow `block`'s log as `extends` has it, or none when they do not and
    /// cite an authority that could not be read this time (`unread`): they may once it is.
    fn follows(
        &self,
        organization: Uuid,
        block: Uuid,
        checked: &be_block_keys::Checked,
        entries: &[be_block_keys::Entry],
    ) -> Option<bool> {
        if self.extends(organization, block, checked, entries) {
            return Some(true);
        }
        let steps: Vec<be_block_keys::Step> = entries
            .iter()
            .cloned()
            .map(be_block_keys::Step::Entry)
            .collect();
        match named_blocks(&steps).any(|named| self.unread.contains_key(&named)) {
            true => None,
            false => Some(false),
        }
    }

    /// Whether `entries`, signed for `block`'s log, follow it as `checked` checked it, with the
    /// authority their records name read from here: what an entry sent again must still do
    /// (`Peer::answered`).
    fn extends(
        &self,
        organization: Uuid,
        block: Uuid,
        checked: &be_block_keys::Checked,
        entries: &[be_block_keys::Entry],
    ) -> bool {
        let log = |kind, log| self.log(kind, log);
        let mut logs = be_block_keys::Logs::new(
            organization.into_bytes(),
            self.organization.as_ref().map(|(root, _)| *root),
            &log,
        );
        if let Some(kept) = &self.kept {
            logs = logs.keeping(kept);
        }
        let outside =
            |asked: &be_block_keys::Asked| be_block_keys::answer(&logs, block.into_bytes(), asked);
        checked
            .clone()
            .extend(
                be_block_keys::LogId::Block {
                    organization: organization.into_bytes(),
                    block: block.into_bytes(),
                },
                entries,
                &outside,
            )
            .is_ok()
    }

    fn log(&self, kind: be_block_keys::LogKind, log: [u8; 16]) -> Option<Vec<be_block_keys::Step>> {
        match kind {
            be_block_keys::LogKind::Organization => self
                .organization
                .as_ref()
                .map(|(_, entries)| entries.clone()),
            be_block_keys::LogKind::Block => self.held.get(&Uuid::from_bytes(log)).cloned(),
        }
    }

    /// `block`'s log checked from `pinned`, or on from `kept`, what this device checked of it
    /// before (whose prefix must be what it served then), with the authority its records name
    /// read from here. One that does not check while an authority could not be read for now
    /// (`unread`) is not known to be forged: that is the error.
    fn check(
        &mut self,
        organization: Uuid,
        block: Uuid,
        pinned: be_block_keys::EntryHash,
        kept: Option<be_block_keys::Checked>,
        entries: &[be_block_keys::Step],
        trusted: usize,
    ) -> Result<be_block_keys::Checked, ClientError> {
        let log = |kind, log| self.log(kind, log);
        let mut logs = be_block_keys::Logs::new(
            organization.into_bytes(),
            self.organization.as_ref().map(|(root, _)| *root),
            &log,
        );
        if let Some(kept) = &self.kept {
            logs = logs.keeping(kept);
        }
        let outside =
            |asked: &be_block_keys::Asked| be_block_keys::answer(&logs, block.into_bytes(), asked);
        let checked = kept
            .unwrap_or_else(|| be_block_keys::Checked::unchecked(pinned))
            .resume_trusting(
                be_block_keys::LogId::Block {
                    organization: organization.into_bytes(),
                    block: block.into_bytes(),
                },
                entries,
                trusted,
                &outside,
            );
        checked.map_err(|error| match unread(block, error) {
            ClientError::Forged(_) => self.unknown().unwrap_or(ClientError::Forged(block)),
            newer => newer,
        })
    }

    /// Why an authority named here could not be read for now, if one could not: before any
    /// other, that its log stops at what only a newer build knows.
    fn unknown(&mut self) -> Option<ClientError> {
        let named = self
            .unread
            .iter()
            .filter(|(_, error)| error.is_for_now())
            .max_by_key(|(_, error)| matches!(error, ClientError::Newer(_)))
            .map(|(named, _)| *named)?;
        self.unread.remove(&named)
    }
}

/// The root `Peer::new_log` made for a block, held in memory only: let go when this drops
/// (`KeyBook::forget_made`), unless the outbox keeps the creation (`kept`) or a server takes
/// it (`taken`), which keep the log made with it on the device. Kept before, a creation the
/// server refuses (the block is there already, made by someone else) would leave a log at a
/// root that is not the block's, which the keys its sharer sealed are judged by after a
/// restart.
pub(crate) struct MadeRoot<'a> {
    keys: &'a KeyBook,
    refs: &'a Refs,
    block: Uuid,
    root: be_block_keys::EntryHash,
    armed: bool,
}

impl MadeRoot<'_> {
    /// The outbox keeps the creation: so does the device the log made with it.
    pub(crate) fn kept(mut self) -> Result<(), ClientError> {
        self.armed = false;
        if let Some(kept) = self.keys.kept_log(self.block)
            && kept.head == self.root
        {
            self.refs.keep_log(self.block, kept)?;
        }
        Ok(())
    }

    /// A server took the creation: the root is the block's.
    pub(crate) fn taken(self) -> Result<(), ClientError> {
        self.keys.made_taken(self.block);
        self.kept()
    }

    /// Held on without keeping anything yet: whoever keeps the creation later keeps its log
    /// (`Peer::keep_made_log`) or lets it go (`Peer::forget_made`).
    pub(crate) fn hold(mut self) {
        self.armed = false;
    }
}

impl Drop for MadeRoot<'_> {
    fn drop(&mut self) {
        // Nothing of it was kept on the device: the keys it minted are in memory alone and are
        // not read again, so only the root and the log made with it go.
        if self.armed {
            self.keys.forget_made(self.block, self.root, &[]);
        }
    }
}

/// What `Peer::read_keys` read: how many keys it opened that this device did not hold, and the
/// keys the server holds.
struct KeysRead {
    opened: usize,
    served: HashSet<Uuid>,
}

/// Where the parent record `placed` places its block, or none for one that does not read.
fn placement_in(placed: &[u8]) -> Option<be_block_keys::Placement> {
    match &be_block_keys::Entry::decode(placed).ok()?.record {
        be_block_keys::Record::Parent(parent) => Some(parent.placement),
        _ => None,
    }
}

/// The root a creation made its block's log at (`Peer::new_log`).
pub(crate) fn made_root(creation: &Creation) -> Option<be_block_keys::EntryHash> {
    be_block_keys::Entry::decode(&creation.root)
        .ok()
        .map(|root| root.hash())
}
