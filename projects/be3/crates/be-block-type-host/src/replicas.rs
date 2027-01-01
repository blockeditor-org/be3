use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    sync::Arc,
    time::Instant,
};

use std::sync::Mutex;
use std::sync::PoisonError;

use be_block_client::{Answer, ClientError, Event, Peer, Reconciled, Saved, Sealed, Write};
use be_block_commit::CommitId;
use be_block_content::{Misread, Signer};
use be_block_protocol::{ClientId, ErrorCode, Participant, SessionState};
use be_block_session::Membership;
use be_sdk_type_api::Change;
use be_sdk_type_api::Changed;
use be_sdk_type_api::Description;
use be_sdk_type_api::EditorId;
use be_sdk_type_api::Endpoint;
use be_sdk_type_api::Entries;
use be_sdk_type_api::LoadError;
use be_sdk_type_api::Opening;
use be_sdk_type_api::PlainFile;
use be_sdk_type_api::Publication;
use be_sdk_type_api::PublishOutcome;
use be_sdk_type_api::Recipients;
use be_sdk_type_api::Replaced;
use be_sdk_type_api::ReplicaId;
use be_sdk_type_api::Resume;
use be_sdk_type_api::Status;
use be_sdk_type_api::host::embed::Call;
use be_sdk_type_api::ops::Connection;
use be_sdk_type_api::ops::OpError;
use be_sdk_type_api::ops::OpId;
use be_sdk_type_api::ops::Outcome;
use be_sdk_type_api::replicas::embed as replicas;
use be_sdk_type_api::replicas::embed::Replica;
use be_sdk_type_api::{Reply, Ticket};
use be_sdk_type_guest::editor::FromEditor;
use be_sdk_type_guest::holds::{Holds, This, Took};
use be_wasm_schema::Decode;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use uuid::Uuid;

pub(crate) mod reach;

pub use reach::OUTSIDE_REACH;
use reach::Reach;

use crate::{
    Host,
    merge_base::{Base, Found, Making},
    modules::{self as types, Heard, Modules},
    shown::Shown,
};

pub use be_sdk_type_api::HOST_EDITOR;

/// Why a block whose type no module serves does not open.
const NO_MODULE: &str = "no app here edits this kind of block";

const JOINING_OWNER: ClientId = ClientId::MAX;

pub const EARLY_OPEN: std::time::Duration = std::time::Duration::from_millis(250);

/// Where the next rejoin of a block waits once the server answered it, before the answer
/// reaches its replica (`pause_rejoin`).
type RejoinPause = (Arc<tokio::sync::Notify>, Arc<tokio::sync::Notify>);
static REJOIN_PAUSES: Mutex<Vec<(Uuid, RejoinPause)>> = Mutex::new(Vec::new());

/// Has the next rejoin of `block` stop once the server answered it, telling `paused` and waiting
/// for `resume` before its replica takes the answer: a test's hold on the join, inert unless a
/// test asks for it (projects/be3/decisions/test_hooks_are_ordinary_code.md).
pub fn pause_rejoin(
    block: Uuid,
    paused: Arc<tokio::sync::Notify>,
    resume: Arc<tokio::sync::Notify>,
) {
    let mut pauses = REJOIN_PAUSES.lock().unwrap_or_else(PoisonError::into_inner);
    // A pause no rejoin took is replaced rather than kept beside it.
    pauses.retain(|(held, _)| *held != block);
    pauses.push((block, (paused, resume)));
}

/// Drops the pause `pause_rejoin` set for `block` if no rejoin took it, as a test ends.
pub fn clear_rejoin_pause(block: Uuid) {
    REJOIN_PAUSES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .retain(|(held, _)| *held != block);
}

async fn paused_rejoin(block: Uuid) {
    let pause = {
        let mut pauses = REJOIN_PAUSES.lock().unwrap_or_else(PoisonError::into_inner);
        pauses
            .iter()
            .position(|(paused, _)| *paused == block)
            .map(|at| pauses.remove(at).1)
    };
    if let Some((paused, resume)) = pause {
        paused.notify_one();
        resume.notified().await;
    }
}

/// An entry the server numbered, heard while its block's join was on its way: as it arrived, for
/// this device's journal, and opened, for the replica. The device keeps it only as the replica
/// is told it (`Open::hear`).
struct Parked {
    sealed: be_block_protocol::JournalEntry,
    entry: be_block_protocol::JournalEntry,
}

/// A session the host makes up for a replica outside the server's (offline, or while it joins):
/// `clients`, each an editor, the first holding the lease. Its index is 0, which no session the
/// server answers has (a joiner's own entry is its first at least), and its participants speak
/// the build `start` gives them, the replica's own.
fn made_up(clients: &[ClientId]) -> SessionState {
    SessionState {
        index: 0,
        after: 0,
        participants: clients
            .iter()
            .zip(0..)
            .map(|(client, seat)| Participant {
                client: *client,
                tag: be_lib_parts::Hash::from_bytes([0; 32]),
                may_edit: true,
                claimed: None,
                seat,
            })
            .collect(),
    }
}

fn session_of(client: ClientId) -> SessionState {
    made_up(&[client])
}

/// The client a replica with no session edits as, until it joins one (or always, for a local
/// account's peer, which never joins): a fresh client of its own each time it opens, as a server
/// hands each session one, with the top bit set so no client a server numbers shares it, nor
/// another device's offline edits. Never 0, the sequence library's `LOADED`, whose edits
/// `Sequence::replace` refuses: a text made offline would take no replaced child, file or
/// carried-over edit.
fn unjoined_client() -> ClientId {
    loop {
        let client = Uuid::new_v4().as_u64_pair().0 | 1 << 63;
        if client != JOINING_OWNER {
            break client;
        }
    }
}

/// While a replica joins, a stand-in holds the lease, so it seals nothing yet.
fn joining_session(client: ClientId) -> SessionState {
    made_up(&[JOINING_OWNER, client])
}

/// The server's journal of a block as joining answered it: sealed, and opened.
type ServerJournal = (be_block_protocol::Journal, be_block_protocol::Journal);

type Joined = Result<
    (
        ClientId,
        SessionState,
        Option<CommitId>,
        Option<CommitId>,
        Option<ServerJournal>,
    ),
    ClientError,
>;

/// The client, session and remote head, what commits of the block this device keeps, and the
/// server's journal as of joining, opened.
type Rejoined = Result<
    (
        ClientId,
        SessionState,
        Option<CommitId>,
        Kept,
        Option<ServerJournal>,
    ),
    ClientError,
>;

/// What a replica opens knowing of this device's kept commits: those in the outbox, and the
/// refused ones set aside.
type Kept = (be_sdk_type_api::KeptCommits, Vec<CommitId>);

type Pending<T> = std::pin::Pin<Box<dyn Future<Output = T>>>;

type Waiting = tokio::sync::oneshot::Sender<Outcome>;

type Content = Ticket<Option<Vec<u8>>>;

pub(crate) fn answer_in(
    answered: &mut tokio::sync::oneshot::Receiver<Outcome>,
) -> Option<Result<Outcome, OpError>> {
    match answered.try_recv() {
        Ok(outcome) => Some(Ok(outcome)),
        Err(tokio::sync::oneshot::error::TryRecvError::Closed) => Some(Err(OpError::Canceled)),
        Err(tokio::sync::oneshot::error::TryRecvError::Empty) => None,
    }
}

/// Entries of `block`'s signed log as a replica of the app `app` is handed them: opened, and
/// who signed each as that app's, judged by its arrival (`Peer::verify_entry`); `unknown` where
/// that cannot be told now (offline, or unopened), `redacted` for an entry whose payload is
/// gone, and `bad` for one whose payload opens to no salt. An author that cannot be told of is asked about once a page, not once an entry.
pub(crate) async fn log_items<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    app: &str,
    entries: Vec<be_block_client::LoggedEntry>,
) -> Vec<be_block_content::LogItem> {
    let mut untold = HashSet::new();
    let mut items = Vec::with_capacity(entries.len());
    for logged in entries {
        // An entry an import brought in shows as it was written in its own block, by its
        // author then, and verifies there, if it may be history here at all
        // (`Peer::verify_imported`).
        if logged.imported.is_some() {
            let signer = match peer.verify_imported(block, app, &logged).await {
                Ok(Some(signer)) => signer,
                Ok(None) => Signer::Redacted,
                Err(_) => Signer::Unknown,
            };
            let Some(original) = logged.imported else {
                continue;
            };
            items.push(be_block_content::LogItem {
                seq: logged.entry.seq,
                id: logged.entry.id,
                author: peer.is_now(original.author),
                arrival: original.arrival,
                payload: original.said.map(|said| said.bytes),
                signer,
                imported: Some(be_block_content::LogImport {
                    block: original.block,
                    seq: original.seq,
                    importer: logged.entry.author,
                }),
            });
            continue;
        }
        let entry = logged.entry;
        let signer = match &logged.opened {
            None if entry.payload.is_none() => Signer::Redacted,
            None if logged.malformed => Signer::Bad,
            None => Signer::Unknown,
            Some(_) if untold.contains(&entry.author) => Signer::Unknown,
            Some(said) => match peer
                .verify_entry(
                    block,
                    app,
                    entry.author,
                    entry.id,
                    entry.arrival,
                    said,
                    &entry.signature,
                )
                .await
            {
                Ok(signer) => signer,
                Err(_) => {
                    untold.insert(entry.author);
                    Signer::Unknown
                }
            },
        };
        items.push(be_block_content::LogItem {
            seq: entry.seq,
            id: entry.id,
            author: entry.author,
            arrival: entry.arrival,
            payload: logged.opened.map(|said| said.bytes),
            signer,
            imported: None,
        });
    }
    items
}

/// Sends what the log entries the server now holds announce (`Peer::send_announcements`); an
/// unreachable server leaves them for the next time.
pub async fn send_announcements<H: Host>(peer: &Peer<H::Store>, shared: &Arc<Mutex<H>>) {
    if let Err(error) = peer.send_announcements().await
        && !unreachable(&error)
    {
        H::record(shared, error);
    }
}

/// How many times a block's replica opens again for one commit's missing objects while it still
/// joins (`Replicas::retried`) before that commit is unreadable.
const NOT_YET_OPENINGS: u32 = 3;

/// The openings of a block's replica for a commit's missing object (`Replicas::retried`).
#[derive(Clone, Copy)]
struct Retried {
    commit: CommitId,
    tries: u32,
    /// A join answered before the last of them.
    joined: bool,
}

/// A block whose replica waits for a load's objects (`Replicas::not_yet`).
struct NotYet {
    /// The commit whose load failed.
    commit: CommitId,
    /// The head this device knew as the load began.
    head: Option<CommitId>,
    /// It met a missing object, which a newer head may be without. What else failed it is tried
    /// again on a new head, with the connection, once the account has the block back, or, where
    /// it passes by itself, in a while (`Replicas::load_retries`).
    missing: bool,
    /// This device heard that the account may not view the block (`Replicas::created`).
    lost: bool,
}

/// What moved for a block that waits on a load (`Replicas::read_not_yet`).
#[derive(Clone, Copy)]
enum Moved {
    /// The server told this head (a tree's head, a seal).
    To(CommitId),
    /// As the peer knows the head now.
    Known,
    /// A join answered, telling the head.
    Joined,
    Reconnected,
}

/// A fetch of a holder's seal in flight (`Replicas::fetch_seal`), aborted when let go of: its
/// block closed for good, or the replicas were dropped as the host stops.
struct SealFetch {
    id: u64,
    seal: HeardSeal,
    first_part: bool,
    /// The latest seal heard while it was in flight, fetched once it is done.
    next: Option<HeardSeal>,
    abort: futures_util::future::AbortHandle,
}

/// A head the session's holder sealed, as this device hears of it.
struct HeardSeal {
    commit: CommitId,
    /// Where the server's journal starts from a merge: this device's does too once it holds the
    /// commit, or opened again offline it would be without what the merge brought in.
    starts: Option<(be_block_commit::Run, be_block_protocol::JournalBase)>,
}

impl Drop for SealFetch {
    fn drop(&mut self) {
        self.abort.abort();
    }
}

impl Io {
    /// `items` of `block`'s signed log, heard or read, with its length as `peer` verified it.
    fn logged<S: be_block_store::ObjectStore>(
        peer: &Peer<S>,
        block: Uuid,
        items: Vec<be_block_content::LogItem>,
    ) -> Self {
        Self::Logged {
            block,
            size: peer.log_head(block).map_or(0, |head| head.size),
            items,
            newest: false,
        }
    }
}

fn unreachable(error: &ClientError) -> bool {
    error.is_unreachable()
}

/// Whether the server refused a join as there are as many as there may be.
fn is_full(error: &ClientError) -> bool {
    matches!(
        error,
        ClientError::Refused(be_block_protocol::ErrorCode::OverQuota, _)
    )
}

/// `limit` entries of `block`'s signed log from `from`, or its newest for none. A read that lost
/// a race with another of the log is made again.
async fn read_log<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    from: Option<u64>,
    limit: u32,
) -> Result<be_block_client::LogRead, ClientError> {
    let mut contended = 0;
    loop {
        let read = match from {
            Some(from) => peer.read_log(block, from, limit).await,
            None => peer.read_log_tail(block, limit).await,
        };
        match read {
            Err(ClientError::Contended) if contended < FOLLOW_CONTENDED => contended += 1,
            read => return read,
        }
    }
}

/// The places `items`, read of a log `size` long, are at, from the first up to the first that
/// opens to nothing yet, which is read again once its key may have come: none of a page that holds
/// nothing of a log that does.
pub(crate) fn places(size: u64, items: &[be_block_content::LogItem]) -> Option<(u64, u64)> {
    let (Some(first), Some(last)) = (items.first(), items.last()) else {
        return (size == 0).then_some((0, 0));
    };
    let unopened = items
        .iter()
        .find(|item| item.payload.is_none() && item.signer == Signer::Unknown);
    Some((
        first.seq,
        unopened.map_or(last.seq + 1, |unopened| unopened.seq),
    ))
}

/// Has the open `block`, of the app `app`, hear its signed log on from `from`, following the log
/// (`Peer::read_log`). For none, as where its replica was handed nothing of it, or where more than
/// a page follows, it hears the newest page (`LOG_NEWEST`), or that the log holds none: what lies
/// between is read as its editors page back to it. Ends with `Io::Followed`.
async fn follow_log<H: Host>(
    peer: Arc<Peer<H::Store>>,
    shared: Arc<Mutex<H>>,
    io: UnboundedSender<Io>,
    block: Uuid,
    app: String,
    mut from: Option<u64>,
) {
    let mut newest = from.is_none();
    let again = loop {
        let read = match read_log(&peer, block, from, LOG_NEWEST).await {
            Ok(read) => read,
            Err(error) => break read_again::<H>(&peer, &shared, block, error),
        };
        let size = read.head.size;
        let last = read.entries.last().map(|last| last.entry.seq + 1);
        let more = last.filter(|last| *last < size);
        if more.is_some() && !newest {
            (from, newest) = (None, true);
            continue;
        }
        let items = log_items(&peer, block, &app, read.entries).await;
        if !items.is_empty() || from.is_none() {
            let _ = io.send(Io::Logged {
                block,
                size,
                items,
                newest,
            });
            H::wake();
        }
        // The server caps a page by its bytes too.
        match more {
            Some(last) => from = Some(last),
            None => break false,
        }
    };
    let _ = io.send(Io::Followed { block, again });
    H::wake();
}

/// Answers whether a read of a log that failed is made again after a while
/// (`Replicas::follows_at`), and records why one that is not failed: while disconnected neither, as
/// reconnecting follows every log, and of a held log (`Peer::log_held`) nothing more is to come.
fn read_again<H: Host>(
    peer: &Peer<H::Store>,
    shared: &Arc<Mutex<H>>,
    block: Uuid,
    error: ClientError,
) -> bool {
    let for_now = error.is_for_now() || matches!(error, ClientError::Contended);
    if !for_now && !unreachable(&error) {
        H::record(shared, error);
    }
    for_now && peer.is_attached() && !peer.log_held(block)
}

/// Whether a join of `block` failed as `error` because this account lost it, and this device
/// heard that it did: made again before the account has it back, it would be refused again.
fn access_lost<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    error: &ClientError,
) -> bool {
    matches!(
        error,
        ClientError::Refused(ErrorCode::PermissionDenied | ErrorCode::BlockNotFound, _)
    ) && cannot_join(peer, block)
}

/// What a submission that failed is answered, having been `sent` or not (`Replicas::submit`).
fn failed_submission(error: &ClientError, sent: bool) -> be_sdk_type_api::host::Submitted {
    let why = error.to_string();
    match error {
        // This device keeps none of the block's edits until a join says the account may edit it
        // again, which opens the replica again.
        ClientError::Discarded(_) => be_sdk_type_api::host::Submitted::Unanswered(why),
        // Only the server's word says the order lacks what was sent. A connection that went took
        // the answer with it: the server may have numbered it.
        ClientError::Refused(..) => be_sdk_type_api::host::Submitted::NotTaken(why),
        _ if sent => be_sdk_type_api::host::Submitted::Unanswered(why),
        _ => be_sdk_type_api::host::Submitted::NotTaken(why),
    }
}

/// How many times `read_log` reads a page again that lost a race with another read of the
/// log, before it gives up.
const FOLLOW_CONTENDED: u32 = 3;

/// How many of a log's newest entries are read where this device kept none of it (`follow_log`).
const LOG_NEWEST: u32 = 100;

/// Whether a submission failed as this account may not edit the block: sent again it would be
/// refused again. The server's refusal and a local `OpError::Denied` both arrive as this
/// (`ClientError::from`).
fn denied(error: &ClientError) -> bool {
    matches!(error, ClientError::Refused(ErrorCode::PermissionDenied, _))
}

const PUBLISHING: u8 = 0;
const RELEASED: u8 = 1;
const SETTLED: u8 = 2;

#[derive(Default)]
struct Publishing {
    state: std::sync::atomic::AtomicU8,
    kept: Mutex<Option<CommitId>>,
    /// What the content was saved as in the commit it wrote or found unchanged, for the
    /// replica's answer (`Publication::saved`).
    saved: Mutex<Vec<be_lib_parts::SavedPart>>,
}

impl Publishing {
    /// `part` was saved in `commit`, which this device holds.
    fn learn<S: be_block_store::ObjectStore>(
        &self,
        peer: &Peer<S>,
        commit: CommitId,
        part: &be_lib_parts::Part<'_>,
    ) {
        if let Ok(Some(outline)) = peer.outline_of(commit)
            && let Some(saved) = part.saved_as(&outline)
        {
            *self.saved.lock().unwrap_or_else(PoisonError::into_inner) = saved;
        }
    }

    fn saved(&self) -> Vec<be_lib_parts::SavedPart> {
        std::mem::take(&mut *self.saved.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn keep(&self, commit: CommitId) {
        *self.kept.lock().unwrap_or_else(PoisonError::into_inner) = Some(commit);
    }

    fn kept(&self) -> Option<CommitId> {
        *self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn release(&self) -> bool {
        self.moved(RELEASED)
    }

    fn settle(&self) -> bool {
        self.moved(SETTLED)
    }

    fn moved(&self, to: u8) -> bool {
        use std::sync::atomic::Ordering::SeqCst;
        self.state
            .compare_exchange(PUBLISHING, to, SeqCst, SeqCst)
            .is_ok()
    }
}

struct Unanswered {
    replica: ReplicaId,
    module: usize,
    generation: u64,
    epoch: u64,
    reply: Reply<Result<Publication, String>>,
    publishing: Arc<Publishing>,
    /// What the block was defined as when it asked (`defined`).
    defined: Option<be_block_content::Entries>,
}

/// A submission refused for a key this device does not hold yet (`ClientError::Locked`): its
/// replica keeps waiting for the answer, and it is submitted again once keys arrive (`unlock`).
/// One refused as this account may not edit the block is numbered here instead
/// (`Replicas::submit_here`).
/// A replica opened again since gives its edits again itself, so one held for an earlier
/// opening is dropped: its reply answers `Unanswered`, which the reopened replica ignores as from
/// an earlier opening (its epoch).
pub struct Refused {
    replica: ReplicaId,
    block: Uuid,
    module: usize,
    generation: u64,
    epoch: u64,
    reply: Reply<be_sdk_type_api::host::Submitted>,
    submission: be_block_session::Submission,
}

/// How long an edit waits for a key (`Refused`) before the person is told: a change of keys leaves
/// others' edits waiting for a moment, and one that lasts needs another editor's device.
const KEY_LATE: std::time::Duration = std::time::Duration::from_secs(10);

/// What a block's edits waiting for a key came to (`Replicas::key_waits`).
enum KeyWait {
    /// The person is told at this time, by the modules' clock.
    Until(std::time::Duration),
    Told,
}

/// A message a replica's module sent to its session, refused for a key this device does not
/// hold yet (`ClientError::Locked`: a viewer whose epoch a lowering outdated, while an editor's
/// rotation is under way): relayed again, in order, once keys arrive (`unlock`). Later messages
/// of the replica wait behind it, so the session never hears an older one after a newer (a
/// presence shown again). One whose replica opened again or closed is dropped with it: the
/// opening shows what it holds afresh. At most `HELD_RELAYS` wait for a replica, the oldest let
/// go first: a viewer whose key never arrives (one revoked) holds no more than that.
struct HeldRelay {
    replica: ReplicaId,
    epoch: u64,
    block: Uuid,
    to: Option<ClientId>,
    bytes: Vec<u8>,
}

/// How many of a replica's messages wait for a key at most (`HeldRelay`).
pub(crate) const HELD_RELAYS: usize = 64;

pub enum Answered {
    Load(
        Reply<Result<be_sdk_type_api::Loaded, LoadError>>,
        Result<be_sdk_type_api::Loaded, LoadError>,
    ),
    ReadPart(Reply<Result<Vec<u8>, String>>, Result<Vec<u8>, String>),
    /// A `part-writer.write`, answered once its bytes are sealed.
    Wrote(Reply<()>),
    /// A `part-writer.finish`.
    PutPart(
        Reply<Result<be_lib_parts::PartRef, String>>,
        Result<be_lib_parts::PartRef, String>,
    ),
    Append(
        Reply<Result<be_sdk_type_api::host::Appended, be_sdk_type_api::host::NotAppended>>,
        Result<be_sdk_type_api::host::Appended, be_sdk_type_api::host::NotAppended>,
    ),
    ReadLog(
        Reply<Result<be_block_content::LogPage, String>>,
        Result<be_block_content::LogPage, String>,
    ),
    Stash(Reply<Result<CommitId, String>>, Result<CommitId, String>),
    Resume(Reply<Result<Resume, String>>, Result<Resume, String>),
    Submit(
        Reply<be_sdk_type_api::host::Submitted>,
        be_sdk_type_api::host::Submitted,
        be_block_session::OpId,
    ),
}

impl Answered {
    fn heads(&self) -> bool {
        matches!(self, Answered::Stash(..))
    }

    pub(crate) fn send(self, connection: &mut Connection) {
        match self {
            Answered::Load(reply, result) => reply.send(connection, &result),
            Answered::ReadPart(reply, result) => reply.send(connection, &result),
            Answered::Wrote(reply) => reply.send(connection, &()),
            Answered::PutPart(reply, result) => reply.send(connection, &result),
            Answered::Append(reply, result) => reply.send(connection, &result),
            Answered::ReadLog(reply, result) => reply.send(connection, &result),
            Answered::Stash(reply, result) => reply.send(connection, &result),
            Answered::Resume(reply, result) => reply.send(connection, &result),
            Answered::Submit(reply, submitted, _) => reply.send(connection, &submitted),
        }
    }
}

/// What a replica's `resume-session` comes to (`Replicas::resume_later`).
pub enum Resumed {
    As(Resume),
    /// A merge whose base its module makes first.
    Making {
        making: Making,
        scope: types::Scope,
        ours: CommitId,
        theirs: CommitId,
        unanswered: Vec<(u64, u64)>,
    },
}

/// A base of the merge of `ours` and `theirs` a replica asked to resume with, as its module
/// answered.
pub struct MadeBase {
    replica: ReplicaId,
    generation: u64,
    asked: (usize, OpId),
    base: Base,
    answer: Result<Result<be_sdk_type_api::Written, be_sdk_type_api::Failure>, OpError>,
    reply: Reply<Result<Resume, String>>,
    ours: CommitId,
    theirs: CommitId,
    unanswered: Vec<(u64, u64)>,
}

/// A part writer a replica made (`host.part-writer`): its replica, the feed of its task, and
/// how many bytes fed to it are not sealed yet.
struct PartWriting {
    replica: ReplicaId,
    feed: UnboundedSender<Feed>,
    unsealed: Arc<std::sync::atomic::AtomicUsize>,
}

/// How many bytes a part writer's writes may hold unsealed in the host: a write past it, made
/// before earlier ones were answered, is refused and the writer let go of (`feed_writer`). A
/// write fed with nothing unsealed is taken whatever its size, as a whole put is.
pub(crate) const UNSEALED_WRITES: usize = 8 << 20;

/// How many times in a row the join of a block this device holds nothing of fails for now before
/// its editors, loading till then, are told why (`Replicas::open_later`): about 15 s after the
/// first.
const TOLD_UNOPENED: u8 = 3;

/// How a replica's join came out by `EARLY_OPEN` (`Io::EarlyOpened`): answered, or still going,
/// which the replica, opened without it, takes once it is (`join_later`).
pub enum EarlyJoin {
    Joined(Box<Joined>),
    Late(Pending<Joined>),
}

/// A replica opening beside the host's commands while its join is out (`Replicas::open`): what
/// was asked of it meanwhile, which it takes once it opens.
struct EarlyOpening {
    content_type: Uuid,
    /// Whether the host reads it (`open`'s `reader`).
    reader: bool,
    /// The editors attached meanwhile, each whether it may edit.
    editors: BTreeMap<EditorId, bool>,
    /// What editors sent it meanwhile, in order, each with the app that sent it (none for the
    /// host's own), which reaches it once it opens.
    sent: Vec<(EditorId, Option<String>, Vec<u8>, Instant)>,
    /// Whether an edit is among what they sent.
    edited: bool,
    /// What the session told it meanwhile, in order, which it hears once it opens: the join
    /// answered beside the command loop, so the session's events can come before the loop
    /// takes the open.
    heard: Vec<Told>,
    /// Whether it was closed meanwhile, unless opened again since.
    closing: bool,
}

impl EarlyOpening {
    fn new(content_type: Uuid, reader: bool) -> Self {
        Self {
            content_type,
            reader,
            editors: BTreeMap::new(),
            sent: Vec::new(),
            edited: false,
            heard: Vec::new(),
            closing: false,
        }
    }

    fn sent(&mut self, editor: EditorId, app: Option<String>, bytes: Vec<u8>, at: Instant) {
        self.edited |= matches!(
            FromEditor::decode(&bytes),
            Some(
                FromEditor::Operate { .. } | FromEditor::Gesture { .. } | FromEditor::Append { .. }
            )
        );
        self.sent.push((editor, app, bytes, at));
    }
}

/// A part writer's call, in the order the module made them.
pub(crate) enum Feed {
    Write(Vec<u8>, Reply<()>),
    Finish(Reply<Result<be_lib_parts::PartRef, String>>),
}

/// Where a task answers a replica's calls (`Io::Answer`), as `Replicas::answer_later` does.
struct Answering {
    io: UnboundedSender<Io>,
    replica: ReplicaId,
    module: usize,
    generation: u64,
    epoch: u64,
}

impl Answering {
    fn answer<H: Host>(&self, answer: Answered) {
        let _ = self.io.send(Io::Answer {
            replica: self.replica,
            module: self.module,
            generation: self.generation,
            epoch: self.epoch,
            answer: Box::new(answer),
            published: None,
        });
        H::wake();
    }
}

/// Serves one part writer: seals each write a chunk at a time with a `Peer::part_writer`, so
/// the host holds at most a chunk of it, and at `finish` has the server hold the part for the
/// block (`Peer::hold_part`). A write that fails is answered all the same, and `finish` answers
/// its failure. The feed ending first (the writer dropped, its replica or module gone) lets go
/// of the writer; the chunks it sealed are left to the vault's collection
/// (`Peer::collect_unnamed`). A part it finished stays pinned from that collection in the
/// replica's reach until a commit that names it is sealed (`Reach::named`) or the replica
/// goes. `answer` sends each answer to the module, and `locked` says the block was found
/// locked, as of the `Peer::arrivals` the writer started at. `unsealed` counts down the bytes
/// of each write once it is sealed.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn write_part<S: be_block_store::ObjectStore>(
    peer: Arc<Peer<S>>,
    block: Uuid,
    made_up: bool,
    reach: Arc<Mutex<Reach>>,
    mut fed: UnboundedReceiver<Feed>,
    unsealed: Arc<std::sync::atomic::AtomicUsize>,
    answer: impl Fn(Answered),
    locked: impl FnOnce(u64),
) {
    let arrivals = peer.arrivals();
    let mut writing = match made_up {
        true => Err(ClientError::Disconnected(
            "the server does not have this block yet".to_owned(),
        )),
        false => peer.part_writer(block).await,
    };
    while let Some(feed) = fed.recv().await {
        match feed {
            Feed::Write(bytes, reply) => {
                if let Ok(writer) = &mut writing
                    && let Err(error) = writer.write(&bytes)
                {
                    writing = Err(error.into());
                }
                unsealed.fetch_sub(bytes.len(), std::sync::atomic::Ordering::SeqCst);
                answer(Answered::Wrote(reply));
            }
            Feed::Finish(reply) => {
                // Pinned from collection while `written` lives: the replica keeps it until a
                // commit that names the part is sealed (`Reach::named`), or it goes.
                let put = async {
                    let written = writing?.finish()?;
                    let part = written.part().ok_or_else(|| {
                        ClientError::Encoding("a part needs at least one byte".to_owned())
                    })?;
                    peer.hold_part(block, part).await?;
                    Ok::<_, ClientError>((part, written))
                }
                .await;
                if let Err(ClientError::Locked(_)) = &put {
                    locked(arrivals);
                }
                let result = put
                    .map(|(part, written)| {
                        reach
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .hand_written(part, written);
                        part
                    })
                    .map_err(|error| error.to_string());
                answer(Answered::PutPart(reply, result));
                return;
            }
        }
    }
}

/// A chunk of a file dropped on an editor of a block (`Replicas::write_dropped`), answered once
/// sealed: with none, or with the part the file was written as for the last.
pub struct DroppedChunk {
    pub bytes: Vec<u8>,
    pub last: bool,
    pub answer: Box<dyn FnOnce(Result<Option<be_lib_parts::PartRef>, String>) + Send>,
}

/// Writes a file dropped on an editor of `block` into a part of it from `chunks`, sealed a
/// chunk at a time under the block's key (`Peer::part_writer`), so no more than a chunk of it
/// is held. The part stays pinned from the vault's collection in `reach`, the reach of the
/// block's open replica, as a part its module wrote is (`Reach::hand_written`), until a commit
/// of the block that names it is sealed or the replica goes. A child the editor makes of it
/// reuses it, which reseals it under the child's own key as the child's first content is
/// written (`Vault::write_part`). The feed ending before its last chunk lets go of what it
/// sealed, which the vault's collection takes.
async fn write_dropped<S: be_block_store::ObjectStore>(
    peer: Arc<Peer<S>>,
    block: Uuid,
    reach: Arc<Mutex<Reach>>,
    mut chunks: UnboundedReceiver<DroppedChunk>,
) {
    let mut writer = peer.part_writer(block).await;
    while let Some(chunk) = chunks.recv().await {
        if let Ok(writing) = &mut writer
            && let Err(error) = writing.write(&chunk.bytes)
        {
            writer = Err(error.into());
        }
        if !chunk.last {
            (chunk.answer)(match &writer {
                Ok(_) => Ok(None),
                Err(error) => Err(error.to_string()),
            });
            continue;
        }
        let finished = writer.and_then(|writer| {
            let written = writer.finish()?;
            let part = written.part().ok_or_else(|| {
                ClientError::Encoding("a dropped file needs at least one byte".to_owned())
            })?;
            reach
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .hand_written(part, written);
            Ok(part)
        });
        return (chunk.answer)(finished.map(Some).map_err(|error| error.to_string()));
    }
}

pub enum Io {
    /// A replica opening beside the host's commands (`Replicas::open`) heard its join answered,
    /// or waited `EARLY_OPEN` for it, whichever came first (`Replicas::early_opened`).
    EarlyOpened {
        block: Uuid,
        content_type: Uuid,
        joins_later: bool,
        arrivals: u64,
        early: EarlyJoin,
    },
    /// Entries appended to an open block's signed log, verified (`Replicas::appended`), which is
    /// `size` long as this device knows it.
    Logged {
        block: Uuid,
        size: u64,
        items: Vec<be_block_content::LogItem>,
        /// Whether they are the log's newest, read past what its replica was handed before.
        newest: bool,
    },
    /// Following an open block's signed log ended (`follow_log`), to be made `again` after a
    /// while if it failed for now.
    Followed {
        block: Uuid,
        again: bool,
    },
    Answer {
        replica: ReplicaId,
        module: usize,
        generation: u64,
        epoch: u64,
        answer: Box<Answered>,
        published: Option<CommitId>,
    },
    /// The server refused a submission as this account may not edit the block.
    Denied(Refused),
    /// What the head this device is on makes of the server's, for a replica that asked
    /// (`Replicas::resume_later`).
    Resumed {
        replica: ReplicaId,
        module: usize,
        generation: u64,
        reply: Reply<Result<Resume, String>>,
        resumed: Box<Result<Resumed, String>>,
    },
    /// The base of a merge such a replica makes was made (`Making`).
    MadeBase(Box<MadeBase>),
    /// A merge the replica resumed with could not be made, and the commits that waited for it
    /// were set aside (`Peer::set_uncombined_aside`).
    Uncombined {
        replica: ReplicaId,
        epoch: u64,
    },
    /// A read of the replica's met a key this device does not hold: `arrivals` as the read
    /// started (`Peer::arrivals`), so one that keys arrived during is not taken for locked.
    Locked {
        replica: ReplicaId,
        arrivals: u64,
    },
    /// A load for the replica found its objects not to be had now (`load-error.not-yet`): the
    /// replica waits, and opens again once the block's head moves on from `head` (the one this
    /// device knew as the load began, whatever commit it loaded) or, `failed` for another reason
    /// than a missing object, once the connection comes back or after a while.
    NotYet {
        replica: ReplicaId,
        commit: CommitId,
        head: Option<CommitId>,
        failed: Option<ClientError>,
    },
    /// A load found `commit` gone for good (`Replicas::gone`), sent before the load is answered.
    Gone {
        replica: ReplicaId,
        commit: CommitId,
        /// A join answered, so no newer head is to come. Until one does, the block opens again
        /// with it.
        answered: bool,
    },
    /// A load of the commit `retried` names for the replica's block read after all: the block
    /// starts its count afresh.
    Retried {
        replica: ReplicaId,
        commit: CommitId,
    },
    Published {
        publish: u64,
        result: Result<PublishOutcome, String>,
        published: Option<CommitId>,
        kept: bool,
    },
    Relayed,
    /// A head the session's holder sealed was fetched, as much of it as the server had
    /// (`Replicas::fetch_seal`): `held` is the commit if this device holds what it fetches of it.
    SealFetched {
        block: Uuid,
        id: u64,
        held: Option<CommitId>,
    },
    Left(Uuid),
    Sealed,
    /// A comparison of a head a participant told with the one this device kept ended
    /// (`Replicas::compare_log_head`): how, a fork kept as the block's verdict, which holds its
    /// log (`Peer::log_held`).
    Compared(Result<be_block_client::LogAgreement, ClientError>),
    /// A search for `key`, which relayed messages waited on, answered: how many keys it opened.
    Keyed {
        key: Uuid,
        fetched: Result<usize, ClientError>,
    },
    Joined {
        replica: ReplicaId,
        block: Uuid,
        joined: Box<Joined>,
        /// `Peer::arrivals` as the join started.
        arrivals: u64,
    },
    Rejoined {
        replica: ReplicaId,
        block: Uuid,
        rejoin: u64,
        joined: Box<Rejoined>,
    },
    Claimed {
        claimed: Result<(), ClientError>,
    },
    /// A `read-part` made under a stateless request, read.
    Read {
        module: usize,
        generation: u64,
        request: OpId,
        read: Box<types::PartRead>,
        result: Result<Vec<u8>, ClientError>,
    },
}

/// A merge's answer: the commit to write, which reuses the parts a type that merges by parts
/// kept as they were, and how many conflicts it kept both sides of.
pub struct Merged {
    pub content: be_sdk_type_api::Written,
    pub conflicts: usize,
    /// The parts the type read to merge, in the order it asked.
    pub read: Vec<be_lib_parts::PartRef>,
}

impl Merged {
    pub fn parts(&self) -> be_lib_parts::Part<'_> {
        be_lib_parts::written_parts(&self.content.bytes, &self.content.parts)
    }
}

/// A block's searchable text, as its type answered `search-text` and the host checked it.
#[derive(Debug)]
pub struct Searched {
    pub documents: Vec<be_block_content::SearchDocument>,
    /// The parts the type read, in the order it asked.
    pub read: Vec<be_lib_parts::PartRef>,
}

/// How many entries of a block's signed log one `Replicas::search_log` reads.
pub const LOG_SEARCHED: u32 = 256;

/// What a run of a block's signed log changes in its searchable text (`Replicas::search_log`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LogSearched {
    pub changes: Vec<LogChange>,
    /// The place to go on from.
    pub next: u64,
    /// The log's length as read.
    pub size: u64,
}

/// A change to the searchable document of the entry at `place`: what it says now, none once
/// gone, as of the entry that changed it (when the server took it, and its id).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LogChange {
    pub place: u64,
    pub text: Option<String>,
    pub arrival: i64,
    pub id: Uuid,
}

/// Why `Replicas::search_text` (or `unread`, or `search_log`) has no answer.
#[derive(Debug)]
pub enum NotSearched {
    /// A part could not be read (offline, a key this device lacks): try again later.
    Read(ClientError),
    /// No module has the type, or it failed or broke the request's rules: the message.
    Type(String),
}

impl std::fmt::Display for NotSearched {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read(error) => write!(formatter, "{error}"),
            Self::Type(message) => formatter.write_str(message),
        }
    }
}

/// Where `Replicas::change_now` sent a change: to its module, as an op, or nowhere yet, its
/// replica `withheld`.
enum ChangeSent {
    Sent(usize, OpId),
    /// Kept under its serial (`Replayed::Change::withheld`).
    Withheld(ReplicaId, u64),
    /// An undo spent cancelling a held tentative layer of a `withheld` replica, which had none
    /// of it: made, and sent nowhere.
    Spent,
}

enum Asked {
    Content,
    Seal(Seal),
}

#[derive(Debug)]
enum Seal {
    /// Of what the replica owes.
    Owed,
    /// Of what it holds, already saved too.
    Forced,
}

impl Seal {
    fn asked(force: bool) -> Self {
        match force {
            true => Self::Forced,
            false => Self::Owed,
        }
    }
}

impl Asked {
    fn send(&self, replica: Replica, connection: &mut Connection) -> OpId {
        match self {
            Asked::Content => replica.content(connection).op(),
            Asked::Seal(seal) => {
                let force = !matches!(seal, Seal::Owed);
                replica.seal(connection, force).op()
            }
        }
    }
}

#[derive(Clone)]
pub(crate) enum Replayed {
    Message {
        from: Endpoint,
        bytes: Vec<u8>,
        at: u64,
        /// The serial an editor's message is held under while a tentative gesture holds it
        /// (`Holds`): not a local edit, and kept where it arrived, out of any cut, until the
        /// layer commits and its operation counts, or its gesture ends without it.
        held: Option<u64>,
        /// Its place among the replica's local edits as they entered `Open::replay`
        /// (`Open::numbered`), by which the device keeps it (`refs::OpenEdits::edits`); 0
        /// until then.
        seq: u64,
    },
    Moved {
        head: CommitId,
    },
    Lease {
        session: SessionState,
    },
    /// A membership entry heard while the replica joined: applied to the session the join
    /// answers, and never sent to the replica itself.
    Membership {
        entry: be_block_protocol::MembershipEntry,
    },
    /// The journal starts from a seal (`replica.sealed`), its state opened.
    Sealed {
        commit: CommitId,
        through: u64,
        run: be_block_commit::Run,
        on: Option<CommitId>,
        state: Option<Vec<u8>>,
    },
    /// Entries of the order, opened. Given only to the replica that heard them: one opened
    /// again reads them in the journal.
    Sequenced {
        entries: Vec<be_block_protocol::JournalEntry>,
    },
    /// Entries appended to the block's signed log, verified. Like `Sequenced`, given only to the
    /// replica that heard them: one opened again reads the log afresh.
    Logged {
        size: Option<u64>,
        items: Vec<be_block_content::LogItem>,
    },
    Change {
        change: Change,
        op: Option<OpId>,
        /// The serial its answer waits under in `Open::withheld_answers`, made while its
        /// replica was `withheld`, until it is given.
        withheld: Option<u64>,
        /// As `Message::seq`.
        seq: u64,
    },
}

impl Replayed {
    fn local_edit(&self) -> bool {
        matches!(
            self,
            Replayed::Message {
                from: Endpoint::Editor(_),
                held: None,
                ..
            } | Replayed::Change { .. }
        )
    }

    /// Whether a tentative gesture holds it (`Replayed::Message::held`).
    fn held(&self) -> bool {
        matches!(self, Replayed::Message { held: Some(_), .. })
    }

    fn send(&self, replica: Replica, connection: &mut Connection) -> Option<OpId> {
        match self.clone() {
            Replayed::Change { change, .. } => {
                return Some(replica.change(connection, change).op());
            }
            Replayed::Message {
                from, bytes, at, ..
            } => {
                replica.message(connection, from, bytes, at);
            }
            Replayed::Moved { head } => {
                replica.head_moved(connection, head);
            }
            Replayed::Lease { session } => {
                replica.lease(connection, session);
            }
            Replayed::Membership { .. } => {}
            Replayed::Sealed {
                commit,
                through,
                run,
                on,
                state,
            } => {
                replica.sealed(connection, commit, on, through, run, state);
            }
            Replayed::Sequenced { entries } => {
                replica.sequenced(connection, entries);
            }
            Replayed::Logged { size, items } => {
                replica.logged(connection, size, items);
            }
        }
        None
    }
}

fn resend(
    handle: Replica,
    connection: &mut Connection,
    module: usize,
    replica: ReplicaId,
    replay: &mut [Replayed],
    departed: &BTreeMap<EditorId, bool>,
    asked: Vec<(Asked, Option<Waiting>)>,
    waiting: &mut HashMap<OpId, Waiting>,
    replies: &mut HashMap<(usize, OpId), Waiting>,
    pending: &mut HashMap<(usize, OpId), (ReplicaId, Asked)>,
) {
    // An editor that made an edit kept here and has since detached is attached while its edits
    // are given again, as it could edit when it made them: the replica drops what an editor it
    // does not have sends, and the edit, not journaled yet, would be lost.
    for (editor, editable) in departed {
        handle.attach(connection, *editor, *editable, 0);
    }
    for replayed in replay {
        let sent = replayed.send(handle, connection);
        if let (Replayed::Change { op, .. }, Some(sent)) = (replayed, sent) {
            if let Some(answer) = op.and_then(|op| waiting.remove(&op)) {
                replies.insert((module, sent), answer);
            }
            *op = Some(sent);
        }
    }
    for editor in departed.keys() {
        handle.detach(connection, *editor);
    }
    for (request, answer) in asked {
        let sent = request.send(handle, connection);
        pending.insert((module, sent), (replica, request));
        if let Some(answer) = answer {
            replies.insert((module, sent), answer);
        }
    }
}

/// Whether `change` replaces the content whole, which its replica does by a stash and a reload,
/// not as an edit of the order.
fn is_replacement(change: &Change) -> bool {
    matches!(change, Change::Replace { .. } | Change::FromFile(_))
}

/// Holds the changes `open` keeps to give a `withheld` replica: each sent to the module that
/// stopped goes again as a new op once given, so its answer, if one waits in `waiting`, waits
/// under a serial meanwhile (`Replayed::Change::withheld`), and the old op is forgotten, so it
/// never names another reply.
fn hold_changes(open: &mut Open, waiting: &mut HashMap<OpId, Waiting>) {
    for replayed in &mut open.replay {
        if let Replayed::Change {
            op: op @ Some(_),
            withheld,
            ..
        } = replayed
        {
            let answer = op.take().and_then(|sent| waiting.remove(&sent));
            if withheld.is_none() {
                open.withheld_serial += 1;
                *withheld = Some(open.withheld_serial);
            }
            if let (Some(answer), Some(serial)) = (answer, *withheld) {
                open.withheld_answers.insert(serial, answer);
            }
        }
    }
}

/// Owes each change made while `open` was `withheld` its answer, under the op `resend` gave it
/// as. An answer whose change was cut from `replay` meanwhile is dropped, answering nothing.
fn answer_withheld(replies: &mut HashMap<(usize, OpId), Waiting>, module: usize, open: &mut Open) {
    let mut answers = std::mem::take(&mut open.withheld_answers);
    for replayed in &mut open.replay {
        if let Replayed::Change {
            op: Some(op),
            withheld,
            ..
        } = replayed
            && let Some(serial) = withheld.take()
            && let Some(answer) = answers.remove(&serial)
        {
            replies.insert((module, *op), answer);
        }
    }
}

/// Whether an editor's frame is an operation, which its replica counts as the editor's.
fn operates(bytes: &[u8]) -> bool {
    matches!(FromEditor::decode(bytes), Some(FromEditor::Operate { .. }))
}

/// Uncounts the editors' operations nothing opened after a replica that ended holds, as they
/// could not be kept: the local edits it was sent past the `held` ones its journal or seals hold,
/// the last of those in its replay (which a status already cut to what its seals did not hold).
pub(crate) fn untaken(
    forwarded: &mut HashMap<(Uuid, EditorId), u64>,
    block: Uuid,
    (sent, held): (u64, u64),
    replay: &[Replayed],
) {
    let mut untaken = sent.saturating_sub(held);
    for replayed in replay.iter().rev() {
        if untaken == 0 {
            break;
        }
        if !replayed.local_edit() {
            continue;
        }
        untaken -= 1;
        if let Replayed::Message {
            from: Endpoint::Editor(editor),
            bytes,
            ..
        } = replayed
            && operates(bytes)
            && let Some(count) = forwarded.get_mut(&(block, *editor))
        {
            *count = count.saturating_sub(1);
        }
    }
}

/// How many of `editor`'s operations a replica holds as the editor is attached to it: all it sent,
/// less those in `replay`, which the replica is given only after.
pub(crate) fn acknowledged(
    forwarded: &HashMap<(Uuid, EditorId), u64>,
    block: Uuid,
    replay: &[Replayed],
    editor: EditorId,
) -> u64 {
    let replayed = replay
        .iter()
        .filter(|replayed| {
            matches!(replayed, Replayed::Message { from: Endpoint::Editor(from), bytes, .. }
                if *from == editor && operates(bytes))
        })
        .count() as u64;
    forwarded
        .get(&(block, editor))
        .copied()
        .unwrap_or_default()
        .saturating_sub(replayed)
}

struct Open {
    block: Uuid,
    module: usize,
    handle: Replica,
    content_type: Uuid,
    /// The tag of its sessions (`Modules::tag`).
    tag: be_sdk_type_api::SessionTag,
    client: ClientId,
    /// The account this device signs in as (`opening.account`).
    account: Uuid,
    editors: BTreeMap<EditorId, bool>,
    status: Status,
    session: SessionState,
    reader: bool,
    publishing: usize,
    /// Submissions sent to the server and not yet answered: a join's answer waits for them
    /// (`settling`), so the entries they make reach the replica it opens before its edits are
    /// given again.
    submitting: usize,
    /// Submissions the server answered that its order holds while a join was on its way, which
    /// may have been answered before (`rejoined`).
    held_joining: Vec<be_block_session::OpId>,
    moved: Vec<CommitId>,
    /// What the outbox sent, or the server refused of it, while a publish is unanswered: the
    /// answer may be that the publish waits there, which the replica hears first.
    drained: Vec<(bool, Vec<CommitId>)>,
    published: Vec<CommitId>,
    /// The head the replica opened at or was last told moved to: news of a block whose head is
    /// still this (another device renamed or shared it) moves nothing.
    heard: Option<CommitId>,
    replay: Vec<Replayed>,
    /// Which of its editors' messages tentative gestures hold, followed as its replica follows
    /// them.
    holds: Holds,
    /// Editors that detached while `replay` holds edits of theirs, and whether they could edit:
    /// what a replica opened again is given their edits as (`resend`).
    departed: BTreeMap<EditorId, bool>,
    closing: bool,
    reopen: bool,
    epoch: u64,
    /// What this device shows in the session: each opening of the replica starts showing it
    /// (`opening.shown`), so its first `Shown` holds it.
    shown: Shown,
    joining: bool,
    rejoining: Option<u64>,
    /// How many times keys had arrived as its rejoin began (`Peer::arrivals`).
    rejoin_arrivals: u64,
    /// Its join failed for a key this device does not hold: it is made again once keys arrive
    /// (`Replicas::unlocked`).
    join_locked: bool,
    /// Whether its made-up session held nothing past its head as its join began: what it took
    /// while the join was on its way is then sealed before the answer is taken (`rejoined`).
    joined_settled: bool,
    /// A seal its join's answer waits for, of what its made-up session took meanwhile.
    sealed_joining: bool,
    /// Whether a seal of what its made-up session held past its head was asked as its join began
    /// (`reconnect`): the join's answer waits until one holds its journaled edits, as for
    /// `sealed_joining`, since opening on the server's journal would drop them.
    sealed_before_joining: bool,
    /// Its local edits were discarded and no join has said since that this account may edit
    /// it (`Peer::discarded`): its editors attach read-only, as nothing they made would be kept.
    marked: bool,
    /// What it holds was discarded (`Replicas::let_go_of_discarded`).
    discarded: bool,
    made_up: bool,
    /// The last opening of the replica in a session the host made up, once a join opened it
    /// again: what that one numbered is no number of the server's order.
    made_up_until: Option<u64>,
    /// The parts its module may read and reuse (`reach`).
    reach: Arc<Mutex<Reach>>,
    early: Vec<Replayed>,
    /// The server's entries heard while a join was on its way (`Parked`): the join's answer may
    /// hold them, or come before them.
    parked: Vec<Parked>,
    /// Opened again after its module restarted, in a live session, and given none of its local
    /// edits until its rejoin opens it on the server's journal (`Replicas::restart`): the
    /// edits it is sent meanwhile are kept in `replay` and counted as sent, as those it holds
    /// are, but reach its module only with them. Given one now, the replica would submit it,
    /// and the opening on the server's journal, which then holds it, would be given it again
    /// from `replay`.
    withheld: bool,
    /// The answers owed for the changes made while `withheld`, by their serial
    /// (`Replayed::Change::withheld`): each waits on the op the change goes as once it is
    /// given, and one whose change is cut from `replay` before then is dropped with it.
    withheld_answers: HashMap<u64, Waiting>,
    /// The serial of the last change made while `withheld`.
    withheld_serial: u64,
    /// How many local edits (`Replayed::local_edit`) were sent its module since the replica
    /// was opened or opened again, which the module counts too: those past what its status
    /// says it took (`Status::taken`) a status does not yet reflect.
    sent: u64,
    /// How many of those the session's order holds, as its last status said
    /// (`Status::journaled_taken`): a replica opened again on the journal is given only those
    /// past it.
    journaled_taken: u64,
    /// What its submissions name it (`opening.origin`), kept across its reopenings, so one
    /// opened again finds its own edits in the order.
    origin: u64,
    /// What the local edits of `replay` are numbered (`opening.numbering`): one opened again goes
    /// on from it.
    numbering: be_block_session::Numbering,
    /// The last local edit submitted to the server online, which it may hold though the
    /// replica never heard so (`refs::OpenEdits::submitted_through`).
    submitted_through: u64,
    /// The last local edit this device keeps, and up to where it keeps them as submitted: one
    /// kept as not submitted is kept again before it goes (`Open::owes_keep`).
    kept_last: u64,
    kept_submitted_through: u64,
    /// Whether this device keeps the run its edits are numbered in (`Numbering::next_run`) and
    /// the positions they are kept with (`positions`): until it does none goes anywhere. After a
    /// crash the next opening would number others so, or carry them from another commit.
    run_kept: bool,
    /// What its replica's local edits became as it carried them onto `positions`, oldest first,
    /// while `replay` holds them (`opening.carried`).
    carried: Vec<be_block_client::KeptCarried>,
    /// The positions its local edits were made on (`OpenEdits::positions`): those they were kept
    /// with, or those of the replica open now once it loaded.
    positions: be_block_session::Positions,
    /// Why keeping its edits last failed, until they are kept (`Owing::keep_error`).
    keep_error: Option<String>,
    /// The last number of the order this device heard for the block, from the journal it
    /// opened on and each entry since: an entry past the next means one was lost, and the
    /// replica rejoins to read them again. None until it is known.
    heard_through: Option<u64>,
    /// Up to where in the block's signed log its replica was handed the entries, whatever this
    /// device kept beyond (`Open::handed`): following it goes on from there. None while nothing
    /// was.
    log_through: Option<u64>,
    /// The head the server last told, which it opens again on if it turns out not to read what
    /// it loaded before.
    newer: Option<CommitId>,
    /// Keys arrived for a read that lacked one, and it could not open again then (`read_again`): it
    /// does if it turns out to have loaded without.
    keyed: bool,
    /// When following its log, which failed for now, is tried again.
    log_retry: be_sdk_type_guest::Retry,
    /// Whether `replay`'s local edits or the counts beside them changed since they were kept
    /// on the device (`Replicas::keep_edits`).
    edits_changed: bool,
    /// What came of moves and replacements, told once a keep wrote it (`Replicas::keep_what_came_of`).
    told_once_kept: Vec<(Waiting, Outcome)>,
    #[cfg(test)]
    failing_keep: bool,
    /// The last `Replayed::seq` given (`numbered`).
    next_seq: u64,
    /// The seqs of the local edits the device keeps for it, after the first keep since it
    /// opened (`keeping`), which writes them all afresh; each keep after writes only what
    /// changed.
    kept_seqs: Option<std::collections::BTreeSet<u64>>,
    /// A flush answered while it held edits no seal took (`Replicas::flushed`): it is asked to
    /// seal once it owes one it can make.
    flush_owed: bool,
    /// It rejoins to leave a commit set aside or taken back (`Replicas::leave_refused`), and its
    /// module has yet to say what it holds on the server's head: edits a seal taken back held
    /// owe another, though its module last said that it is clean.
    leaving: bool,
    reporting: Option<CommitId>,
    /// Its last host events (the order's entries told it and what became of each, its joins,
    /// its submissions' answers), newest last, at most `TRACED`: said under its module's own
    /// once an edit it submitted has waited for its number (`Owing::heard`), so a stuck
    /// submission names where its entry went without a log in its path.
    trace: std::collections::VecDeque<String>,
    /// A join's answer held while the replica settles (`Replicas::settling`), handled once it
    /// has.
    held: Option<Io>,
    /// Why its last publish failed, if it did: what a host stuck owing a seal names.
    publish_error: Option<String>,
    /// What the block was defined as when the server was asked for what it refused last
    /// (`PublishOutcome::Refused`), as far as this device could read it, until it takes something:
    /// defined otherwise it may take that too (`Replicas::described_anew`).
    refused_defined: Option<Option<be_block_content::Entries>>,
}

/// What keeping an open replica's edits writes (`Open::keeping`).
struct Keeping {
    kept: be_block_client::OpenEdits,
    added: Vec<(u64, be_block_client::KeptEdit)>,
    gone: Vec<u64>,
    replace: bool,
    carried: Vec<be_block_client::KeptCarried>,
    /// The seqs kept once it is written.
    now: std::collections::BTreeSet<u64>,
}

/// How many of its last events an open replica keeps for a stuck submission (`Open::trace`).
const TRACED: usize = 32;

impl Open {
    /// Whether it has local edits to submit once it joined.
    fn edits_to_give(&self) -> bool {
        self.joining && self.replay.iter().any(Replayed::local_edit)
    }

    /// Its replica was handed the entries at `places` of its signed log: with `newest`, as the
    /// newest there are, whatever it lacks before them.
    fn handed(&mut self, places: Option<(u64, u64)>, newest: bool) {
        let Some((start, end)) = places else {
            return;
        };
        if newest || start <= self.log_through.unwrap_or(0) {
            self.log_through = Some(end.max(self.log_through.unwrap_or(0)));
        }
    }

    /// Notes an event in its trace (`trace`) at the modules' clock `now`, dropping the oldest
    /// past `TRACED`.
    fn note(&mut self, now: u64, what: impl FnOnce() -> String) {
        if self.trace.len() == TRACED {
            self.trace.pop_front();
        }
        self.trace.push_back(format!("{now} {}", what()));
    }

    /// Keeps `sealed`, which the replica is about to be told, in this device's journal, so it
    /// opens on it offline and numbers after it. The journal holds just what the replica was
    /// told: ahead of it or behind it, what the device numbers offline would come back to the
    /// replica past a gap, or as an entry it applied already, and never be taken.
    fn hear<H: Host>(
        &mut self,
        (peer, shared): Ctx<'_, H>,
        tag: be_lib_parts::Hash,
        sealed: be_block_protocol::JournalEntry,
    ) {
        let sequence = sealed.sequence;
        if let Err(error) = peer.heard_entry(self.block, tag, sealed) {
            H::record(shared, error);
        }
        self.heard_through = Some(sequence);
    }

    /// Hears what of `parked` goes on from the order the replica is on, and answers it opened,
    /// to tell the replica, and whether it stopped where one was lost: the replica then joins
    /// afresh, as one that hears an entry past a gap does.
    fn hear_parked<H: Host>(
        &mut self,
        ctx: Ctx<'_, H>,
        tag: be_lib_parts::Hash,
        parked: Vec<Parked>,
    ) -> (Vec<be_block_protocol::JournalEntry>, bool) {
        let mut ordered = Vec::new();
        for Parked { sealed, entry } in parked {
            match self.heard_through {
                Some(through) if entry.sequence <= through => continue,
                Some(through) if entry.sequence > through + 1 => return (ordered, true),
                _ => {}
            }
            self.hear(ctx, tag, sealed);
            ordered.push(entry);
        }
        (ordered, false)
    }

    /// `replayed`, entering `replay`, with the next seq if it is a message or a change.
    fn numbered(&mut self, mut replayed: Replayed) -> Replayed {
        if let Replayed::Message { seq, .. } | Replayed::Change { seq, .. } = &mut replayed {
            self.next_seq += 1;
            *seq = self.next_seq;
        }
        replayed
    }

    /// What a replica opened now in place of its own is told of its positions
    /// (`opening.kept-on`): nothing while that never loaded and no edit is given again.
    fn kept_on(&self) -> Option<be_block_session::Positions> {
        let given = |replayed: &Replayed| replayed.local_edit() || replayed.held();
        (self.status.undo.is_some() || self.replay.iter().any(given)).then_some(self.positions)
    }

    /// What keeping its edits now writes: those the device does not keep yet, and those it
    /// keeps that are gone, or all of them for the first keep since it opened. Only the edits
    /// written are copied. `online`, each counts as submitted, as it is before long.
    fn keeping(&self, online: bool) -> Keeping {
        let held = self.kept_seqs.as_ref();
        let (kept, added, now, carried) = kept_edits(self, held, online);
        let (gone, replace) = match held {
            None => (Vec::new(), true),
            Some(held) => (held.difference(&now).copied().collect(), false),
        };
        Keeping {
            kept,
            added,
            gone,
            replace,
            carried,
            now,
        }
    }

    /// Keeps its edits now (`keeping`), answering how many it wrote. Should the device keep none
    /// of them any more (discarded, expired or forgotten since the last keep while it stayed
    /// open), they are kept whole at once; should keeping fail, the next keep writes them whole,
    /// as what the device kept may have gone meanwhile.
    async fn keep<S: be_block_store::ObjectStore>(
        &mut self,
        peer: &Peer<S>,
    ) -> Result<usize, ClientError> {
        #[cfg(test)]
        if self.failing_keep {
            return Err(ClientError::Store(be_block_store::StoreError::Io(
                std::io::Error::other("a test"),
            )));
        }
        let mut kept = self.keep_once(peer).await;
        if matches!(kept, Err(ClientError::NothingKept(_))) {
            self.kept_seqs = None;
            kept = self.keep_once(peer).await;
        }
        if kept.is_err() {
            self.kept_seqs = None;
        }
        kept
    }

    async fn keep_once<S: be_block_store::ObjectStore>(
        &mut self,
        peer: &Peer<S>,
    ) -> Result<usize, ClientError> {
        let Keeping {
            kept,
            added,
            gone,
            replace,
            carried,
            now,
        } = self.keeping(!self.made_up && peer.is_attached());
        let through = kept.submitted_through;
        let owed = self.owes_keep(through);
        let last = kept.numbering.number(now.len() as u64);
        let written = added.len();
        peer.keep_open_edits(self.block, kept, added, gone, replace, carried)
            .await?;
        if owed {
            peer.write_waiting()?;
        }
        self.kept_seqs = Some(now);
        self.kept_last = last;
        self.kept_submitted_through = through;
        self.run_kept = true;
        for (answer, outcome) in self.told_once_kept.drain(..) {
            let _ = answer.send(outcome);
        }
        Ok(written)
    }

    /// Whether its edits are to be kept, and written at once, before one through `through` goes
    /// anywhere: this device keeps some of them as edits the server cannot hold, or not the run
    /// they are of.
    fn owes_keep(&self, through: u64) -> bool {
        !self.run_kept || self.kept_submitted_through < self.kept_last.min(through)
    }

    /// Those of `carried` it would give a replica opened again (`opening.carried`).
    fn carried(&self) -> Vec<be_sdk_type_api::CarriedEdit> {
        self.still_carried()
            .map(|carried| be_sdk_type_api::CarriedEdit {
                through: carried.through,
                operation: carried.operation.clone(),
            })
            .collect()
    }

    fn still_carried(&self) -> impl Iterator<Item = &be_block_client::KeptCarried> {
        let gone = self.numbering.number(0);
        self.carried
            .iter()
            .filter(move |carried| carried.through > gone)
    }

    /// Whether it holds a local edit its replica has not taken: one sent and not yet in a
    /// status.
    fn unreported(&self) -> bool {
        self.sent > self.status.taken
    }

    /// Whether it may hold edits that no commit this device keeps or the server has holds.
    fn unsealed(&self) -> bool {
        !self.status.clean || self.unreported() || self.leaving
    }

    /// How many local edits `replay` holds, the last ones sent: those before them were dropped.
    fn kept_edits(&self) -> u64 {
        let kept = self.replay.iter().filter(|replayed| replayed.local_edit());
        kept.count() as u64
    }

    /// Gives its module again the local edits it holds, as one opened again counts them
    /// from none: those it took before are in what it opens from or in its journal.
    fn resent(&mut self) {
        self.sent = self.kept_edits();
        self.status.taken = 0;
        self.journaled_taken = 0;
    }

    /// Drops what a clean status covers from what would be given a replica opened again: up to
    /// and including the last local edit it took (`Status::taken`), keeping what came after,
    /// which it may not reflect. Once it took them all there is nothing to give again, and what
    /// came between (heads, leases, peers' messages) is had afresh by whatever opens it again.
    fn reported_clean(&mut self, taken: u64) {
        let local = self.kept_edits();
        // The replay holds the last `local` edits sent: those before it were dropped already.
        let covered = taken.saturating_sub(self.sent.saturating_sub(local));
        // What is kept changes only if something is dropped.
        self.edits_changed |= covered > 0 && local > 0;
        if covered >= local {
            self.numbering.give_up(local);
            // What tentative gestures hold stays, where it arrived, until they end.
            self.replay.retain(Replayed::held);
            if self.replay.is_empty() {
                self.departed.clear();
            }
            return;
        }
        self.numbering.give_up(covered);
        let mut seen = 0;
        let cut = match covered {
            0 => 0,
            _ => self
                .replay
                .iter()
                .position(|replayed| {
                    seen += u64::from(replayed.local_edit());
                    seen == covered
                })
                .map_or(0, |at| at + 1),
        };
        let mut at = 0;
        self.replay.retain(|replayed| {
            at += 1;
            at > cut || replayed.held()
        });
    }

    /// Takes what a message, an undo or an editor leaving did to the tentative gestures
    /// (`Holds`): drops the held messages let go, and puts the held operations that count now
    /// at the end of `replay` as local edits, in the order they arrived, as its replica counts
    /// them there. How many that is.
    fn took(&mut self, took: &Took) -> u64 {
        if took.released.is_empty() {
            return 0;
        }
        let mut counted: Vec<Replayed> = Vec::new();
        self.replay.retain(|replayed| match replayed {
            Replayed::Message {
                held: Some(serial), ..
            } if took.released.contains(serial) => {
                if took.counted.contains(serial) {
                    let mut replayed = replayed.clone();
                    if let Replayed::Message { held, .. } = &mut replayed {
                        *held = None;
                    }
                    counted.push(replayed);
                }
                false
            }
            _ => true,
        });
        self.edits_changed = true;
        let count = counted.len() as u64;
        // A local edit now, at the end: numbered there, as it is kept in that order.
        let counted: Vec<Replayed> = counted
            .into_iter()
            .map(|replayed| self.numbered(replayed))
            .collect();
        self.replay.extend(counted);
        count
    }
}

/// An open block that owes a seal, and what its seal may be waiting on: what a host names when
/// it stays busy sealing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owing {
    pub block: Uuid,
    pub content_type: Uuid,
    /// Why its last publish failed, if it did.
    pub publish_error: Option<String>,
    pub journaled: bool,
    /// Whether its module reports all its edits committed (`Status::clean`).
    pub clean: bool,
    /// Whether its module says it owes a seal (`Status::owes_seal`).
    pub owes_seal: bool,
    /// Whether its module holds the lease, without which it seals nothing (`Status::holder`).
    pub holder: bool,
    /// Whether its module says it diverged from the order (`Status::diverged`).
    pub diverged: bool,
    /// What its module says keeps its edits out of the journal (`Status::unjournaled`).
    pub unjournaled: Option<be_sdk_type_api::Unjournaled>,
    /// The modules' clock as the host last counted (`Modules::now`), which the timers in
    /// `unjournaled` read on.
    pub now: u64,
    /// Whether an editor sent it something its module has not reported on yet.
    pub unreported: bool,
    /// Publishes of it not yet answered.
    pub publishing: usize,
    pub joining: bool,
    /// Whether it leaves a commit set aside or taken back, so what it holds is not known yet
    /// (`Replicas::leave_refused`).
    pub leaving: bool,
    /// While its rejoin's answer is held because no seal can take the journaled edits it would
    /// lose (`settling`), how many there are.
    pub rejoin_held: Option<u64>,
    pub closing: bool,
    /// Why keeping its edits on this device last failed (`Replicas::keep_edits`), if it did.
    pub keep_error: Option<String>,
    /// The host's last events for it (`Open::trace`), while its module says a submission is
    /// stuck (`Unjournaled::recent`); none otherwise.
    pub heard: Vec<String>,
}

impl Owing {
    /// A block sent edits before it opened (`EarlyOpening::edited`), which wait in memory for it.
    fn opening(block: Uuid, opening: &EarlyOpening, now: u64) -> Self {
        Self {
            block,
            content_type: opening.content_type,
            publish_error: None,
            journaled: false,
            clean: true,
            owes_seal: false,
            holder: false,
            diverged: false,
            unjournaled: None,
            now,
            unreported: true,
            publishing: 0,
            joining: true,
            leaving: false,
            rejoin_held: None,
            closing: opening.closing,
            keep_error: None,
            heard: Vec::new(),
        }
    }

    fn of(open: &Open, now: u64) -> Self {
        Self {
            block: open.block,
            content_type: open.content_type,
            publish_error: open.publish_error.clone(),
            journaled: open.status.journaled,
            clean: open.status.clean,
            owes_seal: open.status.owes_seal,
            holder: open.status.holder,
            diverged: open.status.diverged,
            unjournaled: open.status.unjournaled.clone(),
            now,
            unreported: open.unreported(),
            publishing: open.publishing,
            joining: open.joining,
            leaving: open.leaving,
            rejoin_held: rejoin_held(open)
                .then(|| open.status.journaled_taken - open.status.sealed_taken),
            closing: open.closing,
            keep_error: open.keep_error.clone(),
            heard: match open
                .status
                .unjournaled
                .as_ref()
                .is_some_and(|held| !held.recent.is_empty())
            {
                true => open.trace.iter().cloned().collect(),
                false => Vec::new(),
            },
        }
    }
}

/// What keeps a replica's edits out of the journal (`Unjournaled`), in words, with each timer
/// read against the modules' clock `now`.
fn unjournaled(held: &be_sdk_type_api::Unjournaled, now: u64) -> String {
    let mut what = Vec::new();
    if !held.loaded {
        what.push("not loaded".to_owned());
    }
    if held.pending > 0 {
        what.push(format!("{} submitted, not yet numbered", held.pending));
    }
    if held.unsent > 0 {
        what.push(format!("{} not yet submitted", held.unsent));
    }
    if held.putting {
        what.push("a part being put".to_owned());
    }
    for (timer, at) in [
        ("put retry", held.put_retry_at),
        ("merge retry", held.merge_retry_at),
        ("seal retry", held.seal_retry_at),
    ] {
        if let Some(at) = at {
            what.push(match at.checked_sub(now) {
                Some(left) => format!("{timer} in {left} ms"),
                None => format!("{timer} due {} ms ago", now - at),
            });
        }
    }
    if held.merge_failures > 0 {
        what.push(format!("{} merge failure(s)", held.merge_failures));
    }
    let mut said = format!("out of the journal: {}", what.join(", "));
    // What the replica heard while its submission waited (`Unjournaled::recent`), a line each.
    for line in &held.recent {
        said.push_str("\n    ");
        said.push_str(line);
    }
    said
}

impl std::fmt::Display for Owing {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{} of type {} (clean: {}, owes a seal: {}, holds the lease: {}, diverged: {}, journaled: {}{}, unreported: {}, publishes unanswered: {}, joining: {}{}, leaving a refused commit: {}, closing: {}, last publish failed: {:?}, last keep failed: {:?})",
            self.block,
            self.content_type,
            self.clean,
            self.owes_seal,
            self.holder,
            self.diverged,
            self.journaled,
            self.unjournaled
                .as_ref()
                .map_or_else(String::new, |held| format!(
                    ", {}{}",
                    unjournaled(held, self.now),
                    self.heard
                        .iter()
                        .map(|line| format!("\n    host: {line}"))
                        .collect::<String>()
                )),
            self.unreported,
            self.publishing,
            self.joining,
            self.rejoin_held.map_or_else(String::new, |edits| format!(
                " (rejoin held: a seal cannot take {edits} journaled edit(s))"
            )),
            self.leaving,
            self.closing,
            self.publish_error,
            self.keep_error
        )
    }
}

/// How many commits sealed here `Replicas` remembers per block.
const SEALED_REMEMBERED: usize = 16;

/// The most keys `Replicas::searched` holds before it starts over.
const MOST_SEARCHED_KEYS: usize = 4096;

/// What the host tells the replicas of a block: a session's event, or the head the server holds.
#[derive(Clone)]
enum Told {
    Event(Event),
    Head { block: Uuid, head: CommitId },
}

/// The session state past which a test has a block's replica restart its order, which each of
/// its openings carries (`opening.restart-limit`). Outside tests it holds nothing, and every
/// replica restarts at its type's own limit.
#[derive(Default)]
pub(crate) struct RestartLimits {
    #[cfg(test)]
    limits: HashMap<Uuid, u64>,
}

impl RestartLimits {
    /// Has `block`'s replicas, from their next opening, restart past `bytes` of session state.
    #[cfg(test)]
    pub(crate) fn lower(&mut self, block: Uuid, bytes: u64) {
        self.limits.insert(block, bytes);
    }

    fn of(&self, block: Uuid) -> Option<u64> {
        #[cfg(test)]
        return self.limits.get(&block).copied();
        #[cfg(not(test))]
        {
            let _ = block;
            None
        }
    }
}

pub struct Replicas<H: Host> {
    pub modules: Modules,
    /// Per block and editor, how many operations the editor sent its replicas, kept across
    /// replicas reopened under it until it detaches: what a reopened replica is told of the
    /// editor's operations it holds (`acknowledged`).
    forwarded: HashMap<(Uuid, EditorId), u64>,
    /// A flush answered while commands sent before it still waited their turn (`flushed`):
    /// until they have run (`lane_settled`), a block clean now may yet owe what they edit.
    flush_waits: bool,
    answers: UnboundedReceiver<Io>,
    open: HashMap<ReplicaId, Open>,
    blocks: HashMap<Uuid, ReplicaId>,
    next: ReplicaId,
    io: UnboundedSender<Io>,
    handles: HashMap<(usize, OpId), ReplicaId>,
    contents: HashMap<(usize, OpId), (ReplicaId, Content)>,
    replies: HashMap<(usize, OpId), Waiting>,
    asked: HashMap<(usize, OpId), (ReplicaId, Asked)>,
    scopes: HashMap<(usize, OpId), types::Scope>,
    /// The part writers replicas made (`host.part-writer`), by the writer's op: each feeds a
    /// task of its own that holds its `Peer::part_writer` (`write_part`).
    writers: HashMap<(usize, OpId), PartWriting>,
    /// Files dropped on editors of open blocks being written into parts of them, by the writer
    /// the asker numbered, each fed to a task of its own (`write_dropped`).
    dropping: HashMap<u64, (Uuid, UnboundedSender<DroppedChunk>)>,
    pending: Vec<Io>,
    relaying: usize,
    /// Parts of blocks' stored forms read for their replicas (`Call::ReadPart`) and not
    /// answered yet: an editor's range read, such as a blob's payload left in the store, waits
    /// on one, so the replicas have yet to settle (`unsettled`).
    reading_parts: usize,
    /// Per block, the holder's seal being fetched (`Io::SealFetched`) and the latest one heard
    /// meanwhile, fetched next: one fetch in flight a block, however fast its seals come.
    seal_fetches: HashMap<Uuid, SealFetch>,
    seal_fetch_ids: u64,
    /// Per block, the seal its last fetch held: heard again, it is not fetched again.
    seals_held: HashMap<Uuid, CommitId>,
    left: usize,
    /// The blocks whose sessions those leaves are leaving, each with how many.
    left_blocks: HashMap<Uuid, usize>,
    /// Per block, what was told behind a relayed message whose key is being searched for.
    unsealing: HashMap<Uuid, VecDeque<Told>>,
    /// Keys a search is on its way for, which relayed messages wait on.
    searching: HashSet<Uuid>,
    /// Keys a search answered for since a search last opened any or this device last
    /// reconnected or keys arrived (`unlock`): a message still sealed with one is let go.
    searched: HashSet<Uuid>,
    /// Per block not open yet, what this device shows in its session as its replica opens
    /// (`show_on_opening`, and `FromEditor::ShowPresence` till then).
    showing: HashMap<Uuid, Shown>,
    /// Blocks a read or a submission here found locked (`H::set_locked`), until keys arrive
    /// (`unlock`).
    locked: HashSet<Uuid>,
    /// Blocks whose replica's load found a commit's objects not to be had now (a head another
    /// device replaced, which the server dropped, or a lost connection): opened again once the
    /// head moves on or the connection comes back (`read_not_yet`), never called unreadable for
    /// it. A load that is no opening (a merge's sides, a reload, a restart's commits) recovers
    /// the same way: opening again loads afresh from the head then. So is one whose opening's
    /// load failed otherwise without its content being at fault, after a while too if that may
    /// pass by itself (`load_retries`: a store that could not be read, a server that is busy),
    /// and once the account has the block back (`created`).
    not_yet: HashMap<Uuid, NotYet>,
    /// The commit whose missing object last opened a block's replica again (`read_not_yet`),
    /// and how many times it did. Missing again once a join answered (a commit no head
    /// replaced, which opening again would only load again), it is gone for good and the load is
    /// unreadable. While the replica still joins it waits on the join, which may tell a newer
    /// head; after `NOT_YET_OPENINGS` the load is unreadable till that answers, so the wait is
    /// bounded. One slot per block: the bound relies on an opening loading the head first, so a
    /// block misses one commit at a time.
    retried: HashMap<Uuid, Retried>,
    /// When a block in `not_yet` whose load failed for now is opened again (`load_due`), and how
    /// often it failed since one last went through.
    load_retries: HashMap<Uuid, be_sdk_type_guest::Retry>,
    /// The commit a block's last load found gone for good, though no opening may read it: a
    /// journal that rests on it, or names it, is opened without its entries on the head
    /// (`openable`), and no blank is written over the block for it (`take_status`).
    gone: HashMap<Uuid, CommitId>,
    /// The server's head that a block diverged from as what waits of it was last sent, which the
    /// server did not have whole (`settle_outbox`).
    pub(crate) unheld: HashMap<Uuid, CommitId>,
    /// Submissions refused for a missing key, submitted again once keys arrive (`unlock`).
    refused: Vec<Refused>,
    /// The blocks with edits among `refused`.
    key_waits: HashMap<Uuid, KeyWait>,
    /// How many of the order's entries the replicas dropped as heard already
    /// (`entries_dropped`).
    dropped: u64,
    /// Relays refused for a missing key, relayed again once keys arrive (`unlock`).
    held_relays: Vec<HeldRelay>,
    /// How many relays to come are refused as for a missing key, so a test can hold some.
    #[cfg(test)]
    pub(crate) failing_relays: usize,
    /// What each relay handed to the peer carried, in order.
    #[cfg(test)]
    pub(crate) relayed_bytes: Vec<Vec<u8>>,
    /// How many searches for keys relayed messages started.
    #[cfg(test)]
    key_searches: usize,
    /// Holds back the idle pass's `keep_edits`, so a test can stop the host between handling a
    /// submission and keeping its edits, as a crash there would.
    #[cfg(test)]
    pub(crate) hold_kept_edits: bool,
    /// How many local edits `keep_edits` sealed and wrote, so a test can tell each is kept
    /// once.
    #[cfg(test)]
    pub(crate) edits_kept: usize,
    /// While true, a replica's load of its head waits to be answered, so a test can give a
    /// reopened replica edits before it loads, or stop the host then, as a crash would.
    #[cfg(test)]
    pub(crate) loads_held: Arc<tokio::sync::watch::Sender<bool>>,
    /// While true, the join a replica opens beside waits, so a test can have it open early.
    #[cfg(test)]
    pub(crate) joins_held: Arc<tokio::sync::watch::Sender<bool>>,
    /// How many seals to come fail as a store write refused for a missing key would
    /// (`ClientError::Locked` from `Peer::seal`), so a test can make a seal really fail.
    #[cfg(test)]
    pub(crate) failing_seals: usize,
    /// What the next submission fails as before it is sent, if it does.
    #[cfg(test)]
    pub(crate) failing_submit: Option<ClientError>,
    /// Told as the next submission is about to be sent, in a pass that then never ends: a test
    /// lets go of the replicas there, as a crash would.
    #[cfg(test)]
    pub(crate) stuck_submit: Option<tokio::sync::oneshot::Sender<()>>,
    /// What every join, first or again, fails as while it is set, once the connection is in the
    /// block's session: as one whose journal does not open does.
    #[cfg(test)]
    pub(crate) failing_joins: Option<fn() -> ClientError>,
    /// What every load a replica asks for fails as while it is set.
    #[cfg(test)]
    pub(crate) failing_loads: Option<fn() -> ClientError>,
    /// How many times the connection was asked to leave a block's session.
    #[cfg(test)]
    pub(crate) sessions_left: usize,
    /// Each opening of a replica, as `(block, kept_on, through of each carried)`.
    #[cfg(test)]
    pub(crate) openings: Vec<(Uuid, Option<be_block_session::Positions>, Vec<u64>)>,
    /// The session state past which tests have each block's replica restart its order
    /// (`opening.restart-limit`), so a test of a restart builds kilobytes, not megabytes.
    pub(crate) restart_limits: RestartLimits,
    /// Blocks `open` gives up on with this reason, as one whose join the server refused would.
    #[cfg(test)]
    pub(crate) refuse_opening: HashMap<Uuid, String>,
    /// Blocks `start` once finds kept edits of that stopped opening since `open` checked them.
    #[cfg(test)]
    pub(crate) kept_stop_opening: HashSet<Uuid>,
    /// What peers' relayed messages said, unsealed.
    #[cfg(test)]
    heard_from_peers: Vec<Vec<u8>>,
    /// The order's entries handed to replicas, by block and number, in order.
    #[cfg(test)]
    entries_given: Vec<(Uuid, u64)>,
    leaving: Vec<Uuid>,
    rejoins: u64,
    /// Holds every join's answer, as a replica still settling holds its own (`settling`), until
    /// let go: a test's window between a join and its answer.
    #[cfg(test)]
    holding_rejoins: bool,
    /// Which calls the modules make from here on are held, and how many (`hold_calls`), and
    /// those held, by module and replica, until let go (`release_calls`): a test's stand-in for
    /// a call still on its way from a module that runs apart.
    #[cfg(test)]
    holding_calls: Option<(HeldCall, usize)>,
    #[cfg(test)]
    held_calls: Vec<(usize, ReplicaId, Call)>,
    /// Blocks opened here while their creation waited in the outbox, or that this account may not
    /// view: they join their session once it is sent, or the account may (`created`).
    uncreated: HashSet<Uuid>,
    /// Blocks this device holds nothing of to open, whose join failed for now while it was
    /// connected, or which this account may not view: the host opens each again when due
    /// (`take_openings_due`), after a while or once it is there for the account to view, until it
    /// opens, fails for good or closes.
    unopened: HashMap<Uuid, be_sdk_type_guest::Retry>,
    /// Blocks this device holds nothing of to open, asked for while it connects for the first time
    /// (`Host::connecting`): opened again once that attempt ends, as their editors still load.
    unlinked: HashSet<Uuid>,
    /// Blocks whose replica opens beside the host's commands while its join is out (`open`).
    opening: HashMap<Uuid, EarlyOpening>,
    /// How many early opens (`Io::EarlyOpened`) were sent and not yet taken: the host is not
    /// settled while one is, as nothing else says what it will do.
    early_sent: Arc<std::sync::atomic::AtomicUsize>,
    /// Replicas whose join answer waits for them to settle (`Open::held`).
    holding: HashSet<ReplicaId>,
    publishes: HashMap<u64, Unanswered>,
    published: u64,
    /// Whether what is published is kept here rather than waited for (`keep_all_later`).
    keeping: bool,
    kept: bool,
    changed: bool,
    /// The newest commits each block's replicas sealed here, published or kept, across
    /// reopens: a seal the server tells of that is one of them is not fetched again.
    sealed: HashMap<Uuid, VecDeque<CommitId>>,
    pub handled: u64,
    /// How many heads replicas were told moved, for tests.
    #[cfg(test)]
    pub(crate) heads_told: usize,
    host: std::marker::PhantomData<fn() -> H>,
}

/// The kind of call a test holds (`Replicas::hold_calls`).
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(crate) enum HeldCall {
    Submit,
    Publish,
}

pub type Ctx<'a, H> = (&'a Arc<Peer<<H as Host>::Store>>, &'a Arc<Mutex<H>>);

/// That a side of a merge does not read, as its type said.
fn unread(misread: Misread) -> ClientError {
    be_block_content::ContentError::of("content to merge", misread).into()
}

impl<H: Host> Replicas<H> {
    pub fn new(modules: Modules) -> Self {
        let (io, answers) = unbounded_channel();
        Self {
            modules,
            answers,
            open: HashMap::new(),
            blocks: HashMap::new(),
            next: 0,
            io,
            handles: HashMap::new(),
            contents: HashMap::new(),
            replies: HashMap::new(),
            asked: HashMap::new(),
            scopes: HashMap::new(),
            writers: HashMap::new(),
            pending: Vec::new(),
            relaying: 0,
            reading_parts: 0,
            seal_fetches: HashMap::new(),
            seal_fetch_ids: 0,
            seals_held: HashMap::new(),
            left: 0,
            left_blocks: HashMap::new(),
            unsealing: HashMap::new(),
            searching: HashSet::new(),
            dropping: HashMap::new(),
            searched: HashSet::new(),
            showing: HashMap::new(),
            locked: HashSet::new(),
            not_yet: HashMap::new(),
            retried: HashMap::new(),
            load_retries: HashMap::new(),
            gone: HashMap::new(),
            unheld: HashMap::new(),
            refused: Vec::new(),
            key_waits: HashMap::new(),
            dropped: 0,
            held_relays: Vec::new(),
            #[cfg(test)]
            failing_relays: 0,
            #[cfg(test)]
            relayed_bytes: Vec::new(),
            forwarded: HashMap::new(),
            #[cfg(test)]
            key_searches: 0,
            #[cfg(test)]
            hold_kept_edits: false,
            #[cfg(test)]
            edits_kept: 0,
            #[cfg(test)]
            loads_held: Arc::new(tokio::sync::watch::Sender::new(false)),
            #[cfg(test)]
            joins_held: Arc::new(tokio::sync::watch::Sender::new(false)),
            flush_waits: false,
            #[cfg(test)]
            failing_seals: 0,
            #[cfg(test)]
            failing_submit: None,
            #[cfg(test)]
            stuck_submit: None,
            #[cfg(test)]
            failing_joins: None,
            #[cfg(test)]
            failing_loads: None,
            #[cfg(test)]
            sessions_left: 0,
            #[cfg(test)]
            openings: Vec::new(),
            restart_limits: RestartLimits::default(),
            #[cfg(test)]
            refuse_opening: HashMap::new(),
            #[cfg(test)]
            kept_stop_opening: HashSet::new(),
            #[cfg(test)]
            heard_from_peers: Vec::new(),
            #[cfg(test)]
            entries_given: Vec::new(),
            leaving: Vec::new(),
            rejoins: 0,
            #[cfg(test)]
            holding_rejoins: false,
            #[cfg(test)]
            holding_calls: None,
            #[cfg(test)]
            held_calls: Vec::new(),
            uncreated: HashSet::new(),
            unopened: HashMap::new(),
            unlinked: HashSet::new(),
            opening: HashMap::new(),
            early_sent: Arc::default(),
            holding: HashSet::new(),
            publishes: HashMap::new(),
            published: 0,
            keeping: false,
            kept: false,
            changed: false,
            sealed: HashMap::new(),
            handled: 0,
            #[cfg(test)]
            heads_told: 0,
            host: std::marker::PhantomData,
        }
    }

    pub fn relaying(&self) -> bool {
        self.relaying > 0
    }

    /// Why the type modules and their replicas have yet to settle: the modules' own reasons
    /// (`Modules::unsettled`), and parts read for a replica that have yet to be answered.
    pub fn unsettled(&self) -> Vec<String> {
        let mut reasons = self.modules.unsettled();
        if self.early_sent.load(std::sync::atomic::Ordering::SeqCst) > 0 {
            reasons.push("a replica's open came out and waits to be taken".to_owned());
        }
        if self.reading_parts > 0 {
            reasons.push(format!(
                "{} part read(s) for replicas wait on the store",
                self.reading_parts
            ));
        }
        reasons
    }

    /// Whether a head the session's holder sealed is still being fetched (`Io::SealFetched`).
    pub fn fetching_seals(&self) -> bool {
        !self.seal_fetches.is_empty()
    }

    /// Fetches a seal of `block`'s holder: the commit and its content, or for a type that loads
    /// its first part alone (`be_block_content::Loads::FirstPart`) the commit, whose manifest
    /// names the parts, since its content may be far larger than what it reads. A merge on a seal
    /// pruned before its parts were read starts from what it sealed (`Peer::at_hand`).
    ///
    /// One that fails, offline or refused, is not tried again: what needs the commit is an
    /// offline edit's merge, and `Peer::reconcile` fetches its base itself (`Peer::try_hold`)
    /// once the device is back online, as much as the server still has.
    fn fetch_seal(
        &mut self,
        (peer, shared): Ctx<'_, H>,
        block: Uuid,
        seal: HeardSeal,
        first_part: bool,
    ) {
        let commit = seal.commit;
        self.seal_fetch_ids += 1;
        let id = self.seal_fetch_ids;
        let holding = Arc::clone(peer);
        let (fetch, abort) = futures_util::future::abortable(async move {
            match first_part {
                true => holding.try_fetch(commit.hash()).await,
                false => holding.try_hold(commit).await,
            }
        });
        let (io, shared) = (self.io.clone(), Arc::clone(shared));
        H::spawn(async move {
            // Let go of (`SealFetch`): its block closed or the replicas stopped, and the peer
            // it holds is let go of with it.
            let Ok(fetched) = fetch.await else {
                return;
            };
            let held = match fetched {
                Ok(held) => held,
                Err(error) => {
                    if !unreachable(&error) {
                        H::record(&shared, error);
                    }
                    false
                }
            };
            let held = held.then_some(commit);
            let _ = io.send(Io::SealFetched { block, id, held });
            H::wake();
        });
        let fetch = SealFetch {
            id,
            seal,
            first_part,
            next: None,
            abort,
        };
        self.seal_fetches.insert(block, fetch);
    }

    pub fn leaving(&self) -> bool {
        self.left > 0
    }

    /// Whether `block`'s replica was asked to close and has yet to go (`Open::closing`).
    pub fn is_closing(&self, block: Uuid) -> bool {
        self.replica_of(block).is_some_and(|(_, open)| open.closing)
    }

    /// Whether `block`'s replica was told to close and is on its way out: it takes no change more,
    /// and a block opened meanwhile opens only once it went. One whose module stopped for good
    /// never goes, and refuses what it is asked.
    pub fn is_going(&self, block: Uuid) -> bool {
        self.replica_of(block).is_some_and(|(_, open)| {
            open.closing && !open.joining && !self.modules.has_stopped(open.module)
        })
    }

    /// Whether `block` has a replica or is opening one. The connection is in a block's session
    /// once, whichever join took it there, so one answered for a replica that went leaves the
    /// session only where no other needs it.
    fn held_open(&self, block: Uuid) -> bool {
        self.blocks.contains_key(&block) || self.opening.contains_key(&block)
    }

    /// Whether a replica of `block` is about to leave its session, or leaving it.
    pub fn is_leaving(&self, block: Uuid) -> bool {
        self.left_blocks.contains_key(&block) || self.leaving.contains(&block)
    }

    fn leave(&mut self, shared: &Arc<Mutex<H>>, peer: &Peer<H::Store>, block: Uuid) {
        let left = peer.connection().leave_session(block);
        self.left += 1;
        #[cfg(test)]
        {
            self.sessions_left += 1;
        }
        *self.left_blocks.entry(block).or_insert(0) += 1;
        H::leaving(shared, true);
        let io = self.io.clone();
        H::spawn(async move {
            let _ = left.await;
            let _ = io.send(Io::Left(block));
            H::wake();
        });
    }

    fn relay(
        &mut self,
        shared: &Arc<Mutex<H>>,
        sent: Result<impl Future<Output = Result<(), ClientError>> + 'static, ClientError>,
    ) {
        let answer = match sent {
            Ok(answer) => answer,
            // What is relayed is of use only now, so while nothing can be sealed it is let go.
            Err(error) if error.keeps_waiting() => return,
            Err(error) => return H::record(shared, error),
        };
        self.relaying += 1;
        let shared = Arc::clone(shared);
        let io = self.io.clone();
        H::spawn(async move {
            if let Err(error) = answer.await
                && !unreachable(&error)
            {
                H::record(&shared, error);
            }
            let _ = io.send(Io::Relayed);
            H::wake();
        });
    }

    /// Relays `bytes`, a message of `replica`'s module, to its session (`to`, or all), unless
    /// one of its messages already waits for a key (`HeldRelay`), behind which it waits. One
    /// refused for a missing key waits for keys to arrive (`unlock`), or goes again at once if
    /// they arrived as it was refused.
    async fn relay_held(
        &mut self,
        (peer, shared): Ctx<'_, H>,
        replica: ReplicaId,
        block: Uuid,
        to: Option<ClientId>,
        bytes: Vec<u8>,
    ) {
        let Some(epoch) = self.open.get(&replica).map(|open| open.epoch) else {
            return;
        };
        let held = HeldRelay {
            replica,
            epoch,
            block,
            to,
            bytes,
        };
        if self
            .held_relays
            .iter()
            .any(|waits| waits.replica == replica && waits.epoch == epoch)
        {
            self.hold_relay(shared, held);
            return;
        }
        let arrivals = peer.arrivals();
        match self.relayed(peer, block, to, &held.bytes).await {
            Err(ClientError::Locked(_)) => {
                self.hold_relay(shared, held);
                if peer.arrivals() != arrivals {
                    // Keys arrived while it was refused, after `unlock` ran: it goes again.
                    Box::pin(self.relay_again((peer, shared))).await;
                }
            }
            sent => self.relay(shared, sent),
        }
    }

    /// Holds `held` behind its replica's other messages waiting for a key, letting go of the
    /// oldest of them past `HELD_RELAYS`, recorded.
    fn hold_relay(&mut self, shared: &Arc<Mutex<H>>, held: HeldRelay) {
        let (replica, block) = (held.replica, held.block);
        self.held_relays.push(held);
        let waiting = self
            .held_relays
            .iter()
            .filter(|waits| waits.replica == replica)
            .count();
        if waiting > HELD_RELAYS
            && let Some(oldest) = self
                .held_relays
                .iter()
                .position(|waits| waits.replica == replica)
        {
            self.held_relays.remove(oldest);
            H::record(shared, ClientError::Locked(block));
        }
    }

    /// `Peer::relay`, or for a test one refused as for a missing key (`failing_relays`), each
    /// relayed noted (`relayed_bytes`).
    async fn relayed(
        &mut self,
        peer: &Arc<Peer<H::Store>>,
        block: Uuid,
        to: Option<ClientId>,
        bytes: &[u8],
    ) -> Result<Answer<()>, ClientError> {
        #[cfg(test)]
        if let Some(left) = self.failing_relays.checked_sub(1) {
            self.failing_relays = left;
            return Err(ClientError::Locked(block));
        }
        #[cfg(test)]
        self.relayed_bytes.push(bytes.to_vec());
        peer.relay(block, to, bytes).await
    }

    /// Relays again, in order, what was refused for a missing key (`HeldRelay`), once keys
    /// arrived. A replica's messages stop at the first refused again, which with those after it
    /// waits for the next keys; one whose replica opened again or closed is dropped.
    async fn relay_again(&mut self, (peer, shared): Ctx<'_, H>) {
        let mut stopped = HashSet::new();
        for held in std::mem::take(&mut self.held_relays) {
            if self.open.get(&held.replica).map(|open| open.epoch) != Some(held.epoch) {
                continue;
            }
            if stopped.contains(&held.replica) {
                self.held_relays.push(held);
                continue;
            }
            match self.relayed(peer, held.block, held.to, &held.bytes).await {
                Err(ClientError::Locked(_)) => {
                    stopped.insert(held.replica);
                    self.held_relays.push(held);
                }
                sent => self.relay(shared, sent),
            }
        }
    }

    /// Tells the participants of `block`'s session (`to`, or all) the head of its signed log
    /// this device kept (`Peer::tell_log_head`; projects/be3/guides/blocks/keys.md, "Forks").
    fn tell_log_head((peer, shared): Ctx<'_, H>, block: Uuid, to: Option<ClientId>) {
        let (peer, shared) = (Arc::clone(peer), Arc::clone(shared));
        H::spawn(async move {
            let told = match peer.tell_log_head(block, to).await {
                Ok(Some(answer)) => answer.await,
                Ok(None) => Ok(()),
                Err(error) => Err(error),
            };
            if let Err(error) = told
                && !error.keeps_waiting()
            {
                H::record(&shared, error);
            }
        });
    }

    /// Compares a head of `block`'s signed log a participant told this device, signed, with
    /// the head it kept (`Peer::compare_log_head`), which keeps a fork it finds as the block's
    /// verdict, answered as `Io::Compared`.
    fn compare_log_head(
        &self,
        peer: &Arc<Peer<H::Store>>,
        block: Uuid,
        signed: be_block_client::SignedLogHead,
    ) {
        let (peer, io) = (Arc::clone(peer), self.io.clone());
        H::spawn(async move {
            let via = be_block_client::HeadVia::Session;
            let compared = peer.compare_log_head(block, signed, via).await;
            let _ = io.send(Io::Compared(compared));
            H::wake();
        });
    }

    /// How many local edits the block's replica would be given again were it opened again now.
    #[cfg(test)]
    pub(crate) fn replayed_edits(&self, block: Uuid) -> usize {
        self.replica_of(block).map_or(0, |(_, open)| {
            open.replay
                .iter()
                .filter(|replayed| replayed.local_edit())
                .count()
        })
    }

    /// Puts `block`'s replica in a rejoin whose answer came back after its first seal, with
    /// the order holding `journaled` local edits of which a seal holds `sealed`, and whether a
    /// seal would take the rest: the answer, an error, waits for the next `pump`. It sets
    /// `Open::journaled_taken` too, as a status saying so would.
    #[cfg(test)]
    pub(crate) fn rejoined_after_a_seal(
        &mut self,
        block: Uuid,
        journaled: u64,
        sealed: u64,
        owes_seal: bool,
    ) {
        let rejoin = self.rejoins;
        let Some(&replica) = self.blocks.get(&block) else {
            return;
        };
        let Some(open) = self.open.get_mut(&replica) else {
            return;
        };
        open.joining = true;
        open.note(self.modules.now(), || {
            format!("joins as it reconnects (rejoin {rejoin})")
        });
        open.rejoining = Some(rejoin);
        open.joined_settled = true;
        open.sealed_joining = true;
        open.status.journaled_taken = journaled;
        open.journaled_taken = journaled;
        open.status.sealed_taken = sealed;
        open.status.clean = journaled == sealed;
        open.status.owes_seal = owes_seal;
        self.pending.push(Io::Rejoined {
            replica,
            block,
            rejoin,
            joined: Box::new(Err(ClientError::TimedOut("a test's rejoin"))),
        });
    }

    /// Holds `block`'s replica's next rejoin as one whose seal it has yet to report holds it
    /// (`settling`): until its status reports another head.
    #[cfg(test)]
    pub(crate) fn hold_until_reported(&mut self, block: Uuid) {
        let Some(&replica) = self.blocks.get(&block) else {
            return;
        };
        if let Some(open) = self.open.get_mut(&replica) {
            open.reporting = open.status.head;
        }
    }

    /// The last number of `block`'s order its replica heard (`Open::heard_through`).
    #[cfg(test)]
    pub(crate) fn heard_through_of(&self, block: Uuid) -> Option<u64> {
        self.replica_of(block)?.1.heard_through
    }

    /// Says what `block`'s replica's status says of whether a seal would take what it owes, as
    /// a report from its module would.
    #[cfg(test)]
    pub(crate) fn set_owes_seal(&mut self, block: Uuid, owes_seal: bool) {
        if let Some(replica) = self.blocks.get(&block)
            && let Some(open) = self.open.get_mut(replica)
        {
            open.status.owes_seal = owes_seal;
        }
    }

    /// Leaves `block`'s replica as a seal does that it asked for now and the server refused.
    #[cfg(test)]
    pub(crate) fn refuse_a_seal(&mut self, peer: &Peer<H::Store>, block: Uuid) {
        if let Some(replica) = self.blocks.get(&block)
            && let Some(open) = self.open.get_mut(replica)
        {
            open.refused_defined = Some(defined(peer, block));
        }
    }

    /// Whether a seal of `block` is asked of its module and not yet answered.
    #[cfg(test)]
    pub(crate) fn seal_asked(&self, block: Uuid) -> bool {
        self.asked.values().any(|(replica, asked)| {
            matches!(asked, Asked::Seal(_))
                && self
                    .open
                    .get(replica)
                    .is_some_and(|open| open.block == block)
        })
    }

    /// Waits for an answer to a join or a rejoin and keeps it, with what came before it, for the
    /// next `pump`, which handles them before what the modules said meanwhile.
    #[cfg(test)]
    pub(crate) async fn join_answered(&mut self) {
        while let Some(io) = self.answers.recv().await {
            let joined = matches!(io, Io::Joined { .. } | Io::Rejoined { .. });
            self.pending.push(io);
            if joined {
                return;
            }
        }
    }

    pub async fn woken(&mut self) {
        if self.modules.kept() {
            return;
        }
        let notified = std::pin::pin!(self.modules.notified());
        let answered = std::pin::pin!(self.answers.recv());
        if let futures_util::future::Either::Right((Some(io), _)) =
            futures_util::future::select(notified, answered).await
        {
            self.pending.push(io);
        }
    }

    pub async fn pump(&mut self, ctx: Ctx<'_, H>) -> bool {
        self.drain(ctx).await;
        self.take_changed()
    }

    /// Whether what the modules said changed anything since this was last asked. A wait on
    /// one module's answer (`ask`, a seal, a search read) handles all they say meanwhile, so a
    /// caller that waited after its `pump` asks this before it settles, or the change goes
    /// unseen until something else wakes it.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Why each type module that stopped for good since this was last asked stopped, for the
    /// host to tell the person.
    pub fn take_stopped_modules(&mut self) -> Vec<String> {
        self.modules.take_stopped()
    }

    async fn drain(&mut self, ctx: Ctx<'_, H>) {
        loop {
            while let Ok(io) = self.answers.try_recv() {
                self.pending.push(io);
            }
            let answers = std::mem::take(&mut self.pending);
            let heard = self.modules.take();
            for module in self.modules.take_restarted() {
                self.restart(ctx, module).await;
                self.changed = true;
            }
            if answers.is_empty() && heard.is_empty() {
                self.keeping = self.keeping();
                // A restart settles the replicas it reopened (`settling`).
                self.release_held(ctx);
                #[cfg(test)]
                if self.hold_kept_edits {
                    return self.counted(ctx);
                }
                self.keep_edits(ctx.0).await;
                // What is not yet kept, and why, as keeping left it.
                self.counted(ctx);
                return;
            }
            self.handled += (answers.len() + heard.len()) as u64;
            for io in answers {
                match io {
                    Io::EarlyOpened {
                        block,
                        content_type,
                        joins_later,
                        arrivals,
                        early,
                    } => {
                        let _ = self
                            .early_opened(ctx, block, content_type, joins_later, arrivals, early)
                            .await;
                    }
                    Io::Denied(refused) => {
                        if let Some(open) = self.open.get_mut(&refused.replica) {
                            open.submitting = open.submitting.saturating_sub(1);
                        }
                        self.submit_here(ctx, refused).await;
                    }
                    io => self.answered(ctx, io),
                }
            }
            for block in std::mem::take(&mut self.leaving) {
                self.leave(ctx.1, ctx.0, block);
            }
            for (module, heard) in heard {
                self.changed |= self.heard_from(ctx, module, heard).await;
            }
            self.release_held(ctx);
        }
    }

    pub async fn ask<T: for<'any> Decode<'any>>(
        &mut self,
        ctx: Ctx<'_, H>,
        module: usize,
        call: impl FnOnce(&mut Connection) -> be_sdk_type_api::Ticket<T>,
    ) -> Result<T, OpError> {
        let Some((ticket, answered)) = self.ask_later(module, call) else {
            return Err(OpError::Canceled);
        };
        self.wait(ctx, ticket, answered).await
    }

    /// `ask` for a stateless request that may `read-part`: of the parts `scope` allows only.
    /// Answers the scope back, holding what was read and the first read that failed. A scope
    /// left behind by a wait that was dropped goes when its request completes or its module
    /// restarts.
    pub async fn ask_reading<T: for<'any> Decode<'any>>(
        &mut self,
        ctx: Ctx<'_, H>,
        module: usize,
        scope: types::Scope,
        call: impl FnOnce(&mut Connection) -> be_sdk_type_api::Ticket<T>,
    ) -> (Result<T, OpError>, types::Scope) {
        let Some((ticket, answered)) = self.ask_later(module, call) else {
            return (Err(OpError::Canceled), scope);
        };
        let key = (module, ticket.op());
        self.scopes.insert(key, scope);
        let answer = self.wait(ctx, ticket, answered).await;
        (answer, self.scopes.remove(&key).unwrap_or_default())
    }

    async fn wait<T: for<'any> Decode<'any>>(
        &mut self,
        ctx: Ctx<'_, H>,
        ticket: be_sdk_type_api::Ticket<T>,
        answered: tokio::sync::oneshot::Receiver<Outcome>,
    ) -> Result<T, OpError> {
        self.wait_for(ctx, answered)
            .await
            .and_then(|outcome| ticket.decode(outcome))
    }

    /// Drives the replicas until `answered` is answered, and answers its outcome.
    async fn wait_for(
        &mut self,
        ctx: Ctx<'_, H>,
        mut answered: tokio::sync::oneshot::Receiver<Outcome>,
    ) -> Result<Outcome, OpError> {
        let (_, shared) = ctx;
        loop {
            self.drain(ctx).await;
            if let Some(outcome) = answer_in(&mut answered) {
                H::asking(shared, Vec::new());
                return outcome;
            }
            H::asking(shared, self.asking());
            self.woken().await;
        }
    }

    /// What is asked of the modules and not yet answered, by block.
    pub(crate) fn asking(&self) -> Vec<String> {
        self.asked
            .values()
            .map(|(replica, asked)| {
                let block = self.open.get(replica).map(|open| open.block);
                let what = match asked {
                    Asked::Content => "its content".to_owned(),
                    Asked::Seal(seal) => format!("a seal ({seal:?})"),
                };
                match block {
                    Some(block) => format!("{block}: {what}"),
                    None => format!("a closed replica: {what}"),
                }
            })
            .collect()
    }

    fn ask_later<T: for<'any> Decode<'any>>(
        &mut self,
        module: usize,
        call: impl FnOnce(&mut Connection) -> be_sdk_type_api::Ticket<T>,
    ) -> Option<(
        be_sdk_type_api::Ticket<T>,
        tokio::sync::oneshot::Receiver<Outcome>,
    )> {
        let ticket = self.modules.call(module, call)?;
        let (answer, answered) = tokio::sync::oneshot::channel();
        self.replies.insert((module, ticket.op()), answer);
        Some((ticket, answered))
    }

    /// The tag of the sessions of blocks of `content_type`, as joining names it.
    fn tag_of(&self, content_type: Uuid) -> Option<be_lib_parts::Hash> {
        let tag = self.modules.tag(content_type)?;
        Some(be_lib_parts::Hash::from_bytes(tag.0))
    }

    /// Whether a module on this device has the type, whether or not it runs.
    pub fn has_module(&self, content_type: Uuid) -> bool {
        self.modules.module_of(content_type).is_some()
    }

    pub fn is_open(&self, block: Uuid) -> bool {
        self.blocks.contains_key(&block)
    }

    /// Whether `block`'s replica is joining its session beside the command loop (`open_beside`)
    /// and not yet open: it is in the session as soon as the join is answered, before the loop
    /// takes the open, so what the session says meanwhile is its own.
    pub fn is_opening(&self, block: Uuid) -> bool {
        self.opening
            .get(&block)
            .is_some_and(|opening| !opening.closing)
    }

    /// When the next of the blocks whose join failed for now is to be opened again.
    pub fn opens_at(&self) -> Option<std::time::Duration> {
        let soonest = self.unopened.values().filter_map(|retry| retry.at()).min();
        soonest.map(std::time::Duration::from_millis)
    }

    /// The blocks whose join failed for now that are due to be opened again (`open_beside`), and
    /// those that were nowhere, or that this account might not view, and are there now, and those
    /// asked for while the device connected for the first time, once it did or could not.
    pub fn take_openings_due(&mut self, (peer, shared): Ctx<'_, H>) -> Vec<Uuid> {
        let now = self.modules.clock().now().as_millis() as u64;
        for (block, retry) in &mut self.unopened {
            let waits = retry.at().is_none() && !self.opening.contains_key(block);
            if waits && peer.known_summary(*block).is_some() && !cannot_join(peer, *block) {
                retry.hasten(now);
            }
        }
        let mut due: Vec<Uuid> = (self.unopened.iter_mut())
            .filter_map(|(block, retry)| retry.take_due(now).then_some(*block))
            .collect();
        if !self.unlinked.is_empty() && !H::connecting(shared) {
            due.extend(self.unlinked.drain());
        }
        due
    }

    /// Has the host open `block`, whose join failed for now with `why`, again after a while
    /// (`opens_at`). Not while disconnected: reconnecting opens what the host wants. The answer
    /// `open` gives, which its editors show until it opens: that it is not here while
    /// disconnected, but nothing while the device connects for the first time, else why once it
    /// failed `TOLD_UNOPENED` times in a row.
    fn open_later(
        &mut self,
        (peer, shared): Ctx<'_, H>,
        block: Uuid,
        why: String,
    ) -> Result<(), String> {
        if !peer.is_attached() {
            if H::connecting(shared) {
                self.unlinked.insert(block);
                return Ok(());
            }
            return Err(be_block_content::NOT_HERE_YET.to_owned());
        }
        let now = self.modules.clock().now().as_millis() as u64;
        let retry = self.unopened.entry(block).or_default();
        retry.failed(now);
        match retry.failures() < TOLD_UNOPENED {
            true => Ok(()),
            false => Err(why),
        }
    }

    pub fn open_blocks(&self) -> Vec<Uuid> {
        self.blocks.keys().copied().collect()
    }

    /// The op of `block`'s open replica on its module, which the module makes calls under.
    #[cfg(test)]
    pub(crate) fn replica_op(&self, block: Uuid) -> Option<OpId> {
        let (replica, _) = self.replica_of(block)?;
        self.handles
            .iter()
            .find_map(|((_, op), of)| (*of == replica).then_some(*op))
    }

    /// The reach of `block`'s open replica (`Open::reach`): what holds a part written for it
    /// beside its module's (`write_dropped`).
    pub(crate) fn reach(&self, block: Uuid) -> Option<Arc<Mutex<Reach>>> {
        let (_, open) = self.replica_of(block)?;
        Some(Arc::clone(&open.reach))
    }

    /// Writes the next chunk of a file dropped on an editor of `block`, which `writer` numbers,
    /// into a part of the block (`write_dropped`): its first starts the part, and its last
    /// answers it, pinned in the block's open replica's reach. A block with no open replica
    /// holds nothing that would keep the part, so its chunks are refused; so are those of a
    /// writer whose block's replica went meanwhile.
    pub fn write_dropped(
        &mut self,
        peer: &Arc<Peer<H::Store>>,
        block: Uuid,
        writer: u64,
        chunk: DroppedChunk,
    ) {
        self.dropping
            .retain(|_, (block, feed)| self.blocks.contains_key(block) && !feed.is_closed());
        let feed = match self.dropping.get(&writer) {
            Some((held, feed)) if *held == block => feed.clone(),
            Some(_) => {
                return (chunk.answer)(Err("a writer writes one block's part".to_owned()));
            }
            None => {
                let Some(reach) = self.reach(block) else {
                    return (chunk.answer)(Err(
                        "a dropped file is written only for an open block".to_owned()
                    ));
                };
                let (feed, fed) = unbounded_channel();
                H::spawn(write_dropped(Arc::clone(peer), block, reach, fed));
                self.dropping.insert(writer, (block, feed.clone()));
                feed
            }
        };
        if chunk.last {
            self.dropping.remove(&writer);
        }
        if let Err(refused) = feed.send(chunk) {
            (refused.0.answer)(Err("the dropped file's writer stopped".to_owned()));
        }
    }

    /// How many part writers are open, each holding a task.
    #[cfg(test)]
    pub(crate) fn writing(&self) -> usize {
        self.writers.len()
    }

    fn replica_of(&self, block: Uuid) -> Option<(ReplicaId, &Open)> {
        let replica = *self.blocks.get(&block)?;
        Some((replica, self.open.get(&replica)?))
    }

    /// Opens `block`'s replica, or says why it gave up: no module serves the type, or opening
    /// failed. A block waiting for a key, or out of reach with nothing here to read yet, has not
    /// given up, though one whose join keeps failing says why while it is tried on (`open_later`). A replica that joins its session waits for the join or `EARLY_OPEN`, whichever
    /// comes first, and has opened as this returns: `open_beside` opens it beside the host's
    /// other work instead.
    pub async fn open(
        &mut self,
        ctx: Ctx<'_, H>,
        block: Uuid,
        content_type: Uuid,
        reader: bool,
    ) -> Result<(), String> {
        self.open_beside(ctx, block, content_type, reader).await?;
        // Until it opened, on a pass of its own if the first sent it through again: what else
        // comes meanwhile waits for the next drain, as it did while a join was awaited here.
        while self.opening.contains_key(&block) {
            let Some(io) = self.answers.recv().await else {
                break;
            };
            match io {
                Io::EarlyOpened {
                    block: opened,
                    content_type,
                    joins_later,
                    arrivals,
                    early,
                } if opened == block => {
                    self.early_opened(ctx, block, content_type, joins_later, arrivals, early)
                        .await?;
                }
                io => self.pending.push(io),
            }
        }
        Ok(())
    }

    /// Opens `block`'s replica as `open` does, but one that joins its session opens beside the
    /// host's other work: it answers at once, and the replica opens on its join, or on what this
    /// device holds once `EARLY_OPEN` passes with the join still out, as the host drains what
    /// came (`pump`). Editors attached meanwhile are attached as it opens, and what they sent it meanwhile reaches it, or they are told why it did not;
    /// one closed meanwhile closes. A join that never comes so holds up nothing else.
    pub async fn open_beside(
        &mut self,
        (peer, shared): Ctx<'_, H>,
        block: Uuid,
        content_type: Uuid,
        reader: bool,
    ) -> Result<(), String> {
        if let Some(replica) = self.blocks.get(&block).copied() {
            let Some(open) = self.open.get_mut(&replica) else {
                return Ok(());
            };
            // One told to close goes, and the block opens again once it went (`completed`). One
            // that joins has yet to be told (`close_if_asked`), and stays, unless what it holds was
            // discarded.
            if open.closing && (!open.joining || open.discarded) {
                open.reopen = true;
                open.reader |= reader;
                return Ok(());
            }
            open.closing = false;
            if reader && !open.reader {
                open.reader = true;
                self.attach_now(replica, HOST_EDITOR, true);
                // An editor opened it first: it may have said what it holds already, and says it
                // again only as it changes.
                self.ask_content(replica);
            }
            return Ok(());
        }
        if let Some(opening) = self.opening.get_mut(&block) {
            opening.closing = false;
            opening.reader |= reader;
            return Ok(());
        }
        #[cfg(test)]
        if let Some(reason) = self.refuse_opening.get(&block) {
            return Err(reason.clone());
        }
        if self.modules.kind(content_type).await.is_none() {
            return Err(NO_MODULE.to_owned());
        }
        if let Some(misread) = peer.unread(block) {
            self.unopened.remove(&block);
            let status = Status {
                unreadable: Some("what this device alone keeps of it does not read".to_owned()),
                misread: Some(misread),
                ..Status::default()
            };
            H::status(shared, block, &status, false);
            return Err(be_block_content::unopened(status.misread, false).to_owned());
        }
        let arrivals = peer.arrivals();
        // Edits this device kept of the block that do not open while its key is not here stay
        // kept, and the block waits for keys as one whose content is locked does: opened
        // without them, the replica's next kept edits would write over them. Ones that do not
        // open otherwise (unreadable, or under a key that has not come though the block's
        // has) are set aside, never sent, and the block opens under a fresh origin.
        if let Some((kept, Err(error))) = peer.open_edits(block) {
            let content_opens = match error {
                ClientError::Locked(_) => match peer.holds_key(block).await {
                    Ok(holds) => holds,
                    // Whether the key is here cannot be told: neither locked nor opened, so
                    // the kept edits stay as they are.
                    Err(error) if error.is_unreachable() => {
                        return self.open_later((peer, shared), block, error.to_string());
                    }
                    Err(_) => false,
                },
                _ => true,
            };
            if !content_opens {
                if peer.arrivals() == arrivals {
                    self.lock(shared, block);
                    return Ok(());
                }
                return Box::pin(self.open_beside((peer, shared), block, content_type, reader))
                    .await;
            }
            if let Err(error) = peer.set_aside_open_edits(block) {
                let reason = error.to_string();
                H::record(shared, error);
                return Err(reason);
            }
            eprintln!("the edits kept of block {block} do not read: {error}");
            H::tell(peer, shared, block, |named| match kept.edits.len() {
                1 => format!(
                    "A change to {named} kept on this device can't be read, so it was not sent."
                ),
                count => format!(
                    "{count} changes to {named} kept on this device can't be read, so they were not sent."
                ),
            });
        }
        // That the account may not view it is the server's to say, not what was kept of it.
        let hidden = cannot_join(peer, block) && !peer.uncreated(block);
        let unsaid = match hidden && peer.is_attached() {
            true => (peer.summary(block).await.err()).filter(ClientError::is_for_now),
            false => None,
        };
        let known = peer
            .known_summary(block)
            .is_some_and(|summary| summary.content_type == content_type);
        // What this device numbered offline is in its journal alone, which joining would replace
        // with the server's: as a block made offline does, it opens on that journal, seals it,
        // and joins once a drain sent the seal (`created`).
        let joins_later = cannot_join(peer, block) || numbered_here(peer, block);
        let tag = self.tag_of(content_type);
        let joined = if known && peer.is_attached() && !joins_later {
            // It opens beside the host's commands, which go on meanwhile: on its join, or, once
            // `EARLY_OPEN` passes with the join still out, on what this device holds
            // (`early_opened`).
            let joining = joining(peer, block, tag);
            #[cfg(test)]
            let joining: Pending<Joined> = {
                let mut held = self.joins_held.subscribe();
                Box::pin(async move {
                    let _ = held.wait_for(|held| !*held).await;
                    joining.await
                })
            };
            let waited = self.modules.clock().sleep(EARLY_OPEN);
            self.opening
                .insert(block, EarlyOpening::new(content_type, reader));
            let (io, sent) = (self.io.clone(), Arc::clone(&self.early_sent));
            H::spawn(async move {
                let early = match futures_util::future::select(joining, waited).await {
                    futures_util::future::Either::Left((joined, _)) => {
                        EarlyJoin::Joined(Box::new(joined))
                    }
                    futures_util::future::Either::Right((_, joining)) => EarlyJoin::Late(joining),
                };
                sent.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let _ = io.send(Io::EarlyOpened {
                    block,
                    content_type,
                    joins_later,
                    arrivals,
                    early,
                });
                H::wake();
            });
            return Ok(());
        } else {
            async {
                if let Some(error) = unsaid {
                    return Err(error);
                }
                peer.find(block, content_type).await?;
                // Until the drain sends its creation the server does not know the block, and
                // without access to it the server refuses its session: it opens as offline does
                // and joins once that changes (`created`).
                if !peer.is_attached() || joins_later {
                    let client = unjoined_client();
                    return Ok((client, session_of(client), None, true, None));
                }
                let tag = tag.ok_or(ClientError::Unexpected)?;
                let (client, session, head, journal) = entered(peer, block, tag, false).await?;
                Ok::<_, ClientError>((client, session, head, false, journal))
            }
            .await
        };
        self.finish_open(
            (peer, shared),
            block,
            content_type,
            reader,
            joins_later,
            arrivals,
            joined,
        )
        .await
    }

    /// Takes an early open (`Io::EarlyOpened`) of `block`'s replica, which `open` started
    /// beside the host's commands: it opens on its join, or, still joining, on what this device
    /// holds and joins once it is answered (`join_later`). The editors attached meanwhile are
    /// attached, or told it will not open; one closed meanwhile closes.
    async fn early_opened(
        &mut self,
        (peer, shared): Ctx<'_, H>,
        block: Uuid,
        content_type: Uuid,
        joins_later: bool,
        arrivals: u64,
        early: EarlyJoin,
    ) -> Result<(), String> {
        self.early_sent
            .fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
        let Some(opening) = self.opening.remove(&block) else {
            return Ok(());
        };
        let reader = opening.reader;
        let opened = match early {
            EarlyJoin::Joined(joined) => {
                let joined = joined.map(|(client, session, head, _, journal)| {
                    (client, session, head, false, journal)
                });
                self.finish_open(
                    (peer, shared),
                    block,
                    content_type,
                    reader,
                    joins_later,
                    arrivals,
                    joined,
                )
                .await
            }
            EarlyJoin::Late(joining) => {
                let head = known_head_of(peer, block);
                let (journal, journal_kept, load_at, sealed_head) =
                    match loads_made_up(peer, block, head) {
                        Ok(loads) => loads,
                        // What this device holds does not open: it opens on its join.
                        Err(_) => {
                            self.opening.insert(block, opening);
                            let (io, sent) = (self.io.clone(), Arc::clone(&self.early_sent));
                            H::spawn(async move {
                                let early = EarlyJoin::Joined(Box::new(joining.await));
                                sent.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                                let _ = io.send(Io::EarlyOpened {
                                    block,
                                    content_type,
                                    joins_later,
                                    arrivals,
                                    early,
                                });
                                H::wake();
                            });
                            return Ok(());
                        }
                    };
                let client = unjoined_client();
                match self.start(
                    peer,
                    block,
                    content_type,
                    reader,
                    client,
                    joining_session(client),
                    load_at,
                    journal,
                    journal_kept,
                    sealed_head,
                    false,
                ) {
                    Some(replica) => {
                        self.tell_past(replica, load_at, head);
                        self.tell_marked(shared, replica);
                        self.join_later(replica, block, joining, arrivals);
                        Ok(())
                    }
                    None => {
                        self.unstarted((peer, shared), block, content_type, reader)
                            .await
                    }
                }
            }
        };
        match &opened {
            Ok(()) => {
                for told in opening.heard {
                    self.told((peer, shared), told);
                }
                for (editor, editable) in opening.editors {
                    self.attach(block, editor, editable);
                }
                for (editor, app, bytes, at) in opening.sent {
                    match app {
                        Some(app) => self.relay_from_app(shared, block, editor, &app, bytes, at),
                        None => self.relay_from_editor(block, editor, bytes, at),
                    }
                }
            }
            // Told it will not open rather than left loading (be_lib_ready::Pending::Failed).
            Err(reason) => {
                let failed = be_sdk_type_guest::editor::ToEditor::Failed(reason.clone()).encode();
                for editor in opening.editors.keys() {
                    H::to_editor(shared, block, *editor, failed.clone());
                }
            }
        }
        if opening.closing {
            self.close(block);
        }
        self.changed = true;
        opened
    }

    /// The rest of `open` once its join came out as `joined` (or none was made, offline).
    #[allow(clippy::too_many_arguments)]
    async fn finish_open(
        &mut self,
        (peer, shared): Ctx<'_, H>,
        block: Uuid,
        content_type: Uuid,
        reader: bool,
        joins_later: bool,
        arrivals: u64,
        joined: Result<
            (
                ClientId,
                SessionState,
                Option<CommitId>,
                bool,
                Option<ServerJournal>,
            ),
            ClientError,
        >,
    ) -> Result<(), String> {
        #[cfg(test)]
        let joined = match self.failing_joins {
            Some(failing) if joined.as_ref().is_ok_and(|(.., offline, _)| !offline) => {
                Err(failing())
            }
            _ => joined,
        };
        let why = joined.as_ref().err().map(ToString::to_string);
        let joined = match joined {
            // Refused for the sessions the connection is in already, it opens all the same where
            // this device holds it, and joins once there is room.
            Err(error)
                if (error.is_for_now() && peer.known_summary(block).is_some())
                    || (is_full(&error) && peer.held_head(block).is_some()) =>
            {
                if !unreachable(&error) {
                    H::record_sync(shared, error);
                }
                let client = unjoined_client();
                Ok((client, session_of(client), None, true, None))
            }
            joined => joined,
        };
        let (client, session, head, offline, journal) = match joined {
            Ok((client, _, _, true, _)) => {
                if joins_later {
                    self.uncreated.insert(block);
                }
                let head = known_head_of(peer, block);
                // Known without a head, it may have one by now, which the join would have told:
                // connected, it is not shown as an empty block.
                let hidden = cannot_join(peer, block) && !peer.uncreated(block);
                let may_hold_more = head.is_some()
                    || (hidden || why.is_some() && peer.is_attached())
                        && peer.sealed_journal(block).is_none()
                        && peer.open_edits(block).is_none();
                if may_hold_more && peer.held_head(block).is_none() {
                    // A local account's blocks are nowhere else, and it has no join to come.
                    if let Some(head) = head.filter(|_| peer.is_local()) {
                        let held = peer.held_whole(head);
                        let gone = held.is_ok();
                        let why = (held.err()).unwrap_or(ClientError::MissingObject(head.hash()));
                        let status = Status {
                            head: Some(head),
                            unreadable: Some(why.to_string()),
                            misread: why.misread(),
                            gone,
                            ..Status::default()
                        };
                        H::status(shared, block, &status, false);
                        return Err(be_block_content::unopened(status.misread, gone).to_owned());
                    }
                    // It opens once the account may view it (`take_openings_due`). Of one the server
                    // did not answer for, nothing is said.
                    if cannot_join(peer, block) && why.is_none() {
                        let hidden = !peer.uncreated(block) && !peer.is_attached();
                        if hidden && H::connecting(shared) {
                            self.unlinked.insert(block);
                            return Ok(());
                        }
                        self.unopened
                            .insert(block, be_sdk_type_guest::Retry::default());
                        return match peer.uncreated(block) {
                            true => Ok(()),
                            false => Err(be_block_content::NOWHERE.to_owned()),
                        };
                    }
                    // Nothing to read: the block opens once its join succeeds, and meanwhile
                    // takes no edits it could never journal or publish.
                    if why.is_some() || !peer.is_attached() {
                        return self.open_later((peer, shared), block, why.unwrap_or_default());
                    }
                    self.unopened.remove(&block);
                    return Ok(());
                }
                (client, session_of(client), head, true, None)
            }
            Ok(joined) => joined,
            Err(ClientError::Locked(_)) if peer.arrivals() == arrivals => {
                self.lock(shared, block);
                return Ok(());
            }
            // Defensive: keys arrived while it opened, after `unlock` ran, so it opens again.
            // `keys_changed` runs on the worker's loop, which this open holds, so the count
            // does not move while it runs today.
            Err(ClientError::Locked(_)) => {
                return Box::pin(self.open_beside((peer, shared), block, content_type, reader))
                    .await;
            }
            // Nothing is kept here to open from: it opens once its join succeeds, and is loading
            // till then.
            Err(error) if error.is_for_now() => {
                let why = error.to_string();
                H::record_sync(shared, error);
                return self.open_later((peer, shared), block, why);
            }
            // Nowhere, or nowhere this account may open it: nothing is made of it, and it opens once
            // this device learns that it may (`take_openings_due`).
            Err(
                error @ ClientError::Refused(
                    ErrorCode::BlockNotFound | ErrorCode::PermissionDenied,
                    _,
                ),
            ) => {
                // This device still knew it as one to open, and would open it again at once:
                // asked for, its summary goes, or says what became of it.
                if peer.known_summary(block).is_some() && !cannot_join(peer, block) {
                    let _ = peer.summary(block).await;
                    if peer.known_summary(block).is_some() && !cannot_join(peer, block) {
                        return self.open_later((peer, shared), block, error.to_string());
                    }
                }
                self.unopened
                    .insert(block, be_sdk_type_guest::Retry::default());
                let there = peer.known_summary(block);
                if there.is_none_or(|summary| !summary.access.can_know_exists()) {
                    let status = Status {
                        unreadable: Some(error.to_string()),
                        gone: true,
                        ..Status::default()
                    };
                    H::status(shared, block, &status, false);
                }
                return Err(be_block_content::NOWHERE.to_owned());
            }
            Err(error) => {
                self.unopened.remove(&block);
                let reason = error.to_string();
                H::record(shared, error);
                return Err(reason);
            }
        };
        let remote = head;
        let head = match offline {
            true => head,
            false => ahead(peer, block).or(head),
        };
        let loads = match offline {
            true => loads_made_up(peer, block, head),
            false => {
                if let Err(error) = mirror(peer, block, journal.as_ref(), head) {
                    H::record(shared, error);
                }
                let server = journal.map(|(_, opened)| opened);
                journal_for(peer, block, server, true, head)
            }
        };
        let (journal, journal_kept, load_at, sealed_head) = match loads {
            Ok(loads) => loads,
            Err(error) => {
                if !offline {
                    self.leave(shared, peer, block);
                }
                self.uncreated.remove(&block);
                if matches!(error, ClientError::Locked(_)) {
                    self.lock(shared, block);
                    return Ok(());
                }
                let reason = error.to_string();
                H::record(shared, error);
                return Err(reason);
            }
        };
        let Some(replica) = self.start(
            peer,
            block,
            content_type,
            reader,
            client,
            session,
            load_at,
            journal,
            journal_kept,
            sealed_head,
            offline,
        ) else {
            return self
                .unstarted((peer, shared), block, content_type, reader)
                .await;
        };
        self.tell_marked(shared, replica);
        if offline {
            self.tell_past(replica, load_at, head);
            if !joins_later {
                self.join_failed(peer, replica, false);
            }
            return Ok(());
        }
        Self::tell_log_head((peer, shared), block, None);
        // Told against what it loaded, not `head`: opened on the server's journal, it starts at
        // that journal's base, which may predate the head (one the outbox published while the
        // journal's holder was away), and only hearing of the head merges it in.
        // Nor may it hold what waits in the outbox past that base (`head`).
        let heads = [remote, H::known_head(shared, block), head];
        for moved in distinct(&heads) {
            if Some(moved) != load_at {
                self.moved(replica, moved, false);
            }
        }
        Ok(())
    }

    /// Tells `replica`, opened in a made-up session on `load_at`, its journal's base, of the head
    /// this device wrote past it with no replica open: it merges it in.
    fn tell_past(&mut self, replica: ReplicaId, load_at: Option<CommitId>, head: Option<CommitId>) {
        if let Some(head) = head.filter(|head| Some(*head) != load_at) {
            self.moved(replica, head, false);
        }
    }

    /// Answers `open` when `start` opened no replica of `block`: one is open already, no
    /// module here serves the type, or its kept edits stopped opening since `open` checked
    /// them, which it opens again to sort out as it does any (waiting for their keys, or
    /// setting them aside); that open finds them failing, so it does not come back here (or
    /// sets them aside, so start opens).
    async fn unstarted(
        &mut self,
        (peer, shared): Ctx<'_, H>,
        block: Uuid,
        content_type: Uuid,
        reader: bool,
    ) -> Result<(), String> {
        if self.blocks.contains_key(&block) {
            return Ok(());
        }
        if self.modules.module_of(content_type).is_none() {
            return Err(NO_MODULE.to_owned());
        }
        Box::pin(self.open_beside((peer, shared), block, content_type, reader)).await
    }

    #[allow(clippy::too_many_arguments)]
    fn start(
        &mut self,
        peer: &Arc<Peer<H::Store>>,
        block: Uuid,
        content_type: Uuid,
        reader: bool,
        client: ClientId,
        session: SessionState,
        head: Option<CommitId>,
        journal: Option<be_block_protocol::Journal>,
        journal_kept: bool,
        sealed_head: Option<be_sdk_type_api::SealedHead>,
        offline: bool,
    ) -> Option<ReplicaId> {
        if self.blocks.contains_key(&block) {
            return None;
        }
        let module = self.modules.module_of(content_type)?;
        #[cfg(test)]
        if self.kept_stop_opening.remove(&block) {
            return None;
        }
        self.unopened.remove(&block);
        self.next += 1;
        let replica = self.next;
        let joining = session.has(JOINING_OWNER);
        let tag = self.modules.tag(content_type)?;
        let Openable {
            loads: (journal, journal_kept, head, sealed_head),
            starts_over,
        } = openable(
            peer,
            block,
            tag,
            self.gone.get(&block).copied(),
            (journal, journal_kept, head, sealed_head),
        );
        let mut session = session;
        if session.index == 0 {
            for participant in &mut session.participants {
                participant.tag = be_lib_parts::Hash::from_bytes(tag.0);
            }
        }
        let kept = kept_commits(peer, block);
        // Local edits no journal held when the host last stopped: given again under the same
        // origin, so those the server's order holds are found there.
        let (recovered, recovered_edits, carried) = match peer.open_edits(block) {
            Some((recovered, Ok((edits, carried)))) => (Some(recovered), Some(edits), carried),
            // They stopped opening since `open` looked: it opens again once they do.
            Some((_, Err(_))) => return None,
            None => (None, None, Vec::new()),
        };
        let recovered_any = recovered.is_some();
        let origin = recovered.as_ref().map_or_else(
            || Uuid::new_v4().as_u64_pair().0,
            |recovered| recovered.origin,
        );
        let submitted_through = recovered
            .as_ref()
            .map_or(0, |recovered| recovered.submitted_through);
        let positions = recovered.as_ref().map_or_else(
            || be_block_session::Positions {
                commit: head,
                restarts: 0,
            },
            |recovered| recovered.positions,
        );
        // Made up while joining or offline: not yet in the server's order.
        let made_up = joining || offline;
        // A local account's peer never joins.
        let before_join = joining || (offline && !peer.is_local());
        let opening_journal = journal.clone().filter(|_| !before_join);
        let replay: Vec<Replayed> = recovered_edits
            .unwrap_or_default()
            .into_iter()
            .map(|edit| match edit {
                be_block_client::KeptEdit::Frame { editor, bytes } => Replayed::Message {
                    from: Endpoint::Editor(editor),
                    bytes,
                    at: 0,
                    held: None,
                    seq: 0,
                },
                be_block_client::KeptEdit::Change(change) => Replayed::Change {
                    change: api_change(change),
                    op: None,
                    withheld: None,
                    seq: 0,
                },
            })
            .collect();
        // Numbered afresh: the first keep since it opened writes them all again.
        let mut next_seq = 0;
        let replay: Vec<Replayed> = replay
            .into_iter()
            .map(|mut replayed| {
                if let Replayed::Message { seq, .. } | Replayed::Change { seq, .. } = &mut replayed
                {
                    next_seq += 1;
                    *seq = next_seq;
                }
                replayed
            })
            .collect();
        let departed: BTreeMap<EditorId, bool> = replay
            .iter()
            .filter_map(|replayed| match replayed {
                Replayed::Message {
                    from: Endpoint::Editor(editor),
                    ..
                } => Some((*editor, true)),
                _ => None,
            })
            .collect();
        let sent = replay.len() as u64;
        let numbering = recovered.map_or_else(Default::default, |recovered| {
            recovered.numbering.next_run(sent)
        });
        let kept_last = numbering.number(sent);
        let opening = Opening {
            block,
            content_type,
            account: peer.account(),
            client,
            tag,
            origin,
            numbering: numbering.clone(),
            kept_on: (sent > 0).then_some(positions),
            kept_submitted: submitted_through,
            carried: carried
                .iter()
                .map(|carried| be_sdk_type_api::CarriedEdit {
                    through: carried.through,
                    operation: carried.operation.clone(),
                })
                .collect(),
            head,
            unanswered: unanswered_on(peer, head),
            session: session.clone(),
            journal,
            starts_over,
            first_run: peer.first_run(),
            journal_kept,
            commits_kept: kept.0,
            refused_commits: kept.1,
            server_head: beside(peer.known_remote_head(block), head, self.gone.get(&block)),
            sealed_head,
            epoch: 0,
            shown: self
                .showing
                .get(&block)
                .map(Shown::told)
                .unwrap_or_default(),
            restart_limit: self.restart_limits.of(block),
        };
        let mut replay = replay;
        let (replies, pending) = (&mut self.replies, &mut self.asked);
        #[cfg(test)]
        note_opening(&mut self.openings, &opening);
        let handle = self.modules.call(module, |connection| {
            let handle = Replica::new(connection, opening);
            resend(
                handle,
                connection,
                module,
                replica,
                &mut replay,
                &departed,
                Vec::new(),
                &mut HashMap::new(),
                replies,
                pending,
            );
            handle.all_resent(connection);
            handle
        })?;
        self.blocks.insert(block, replica);
        self.handles.insert((module, handle.op()), replica);
        let shown = self.showing.remove(&block).unwrap_or_default();
        self.open.insert(
            replica,
            Open {
                block,
                module,
                handle,
                content_type,
                tag,
                client,
                account: peer.account(),
                editors: BTreeMap::new(),
                status: Status {
                    head,
                    positions,
                    ..Status::default()
                },
                session,
                reader,
                publishing: 0,
                submitting: 0,
                held_joining: Vec::new(),
                moved: Vec::new(),
                drained: Vec::new(),
                published: Vec::new(),
                heard: head,
                replay,
                holds: Holds::default(),
                // Editors whose kept edits are given again never attached in this run: a replica
                // opened again is given their edits as these were (`resend`).
                departed,
                closing: false,
                reopen: false,
                epoch: 0,
                shown,
                joining,
                rejoining: None,
                rejoin_arrivals: 0,
                join_locked: false,
                joined_settled: false,
                marked: peer.discarded(block),
                discarded: false,
                sealed_joining: false,
                sealed_before_joining: false,
                made_up,
                made_up_until: None,
                reach: Arc::default(),
                early: Vec::new(),
                parked: Vec::new(),
                withheld: false,
                withheld_answers: HashMap::new(),
                withheld_serial: 0,
                sent,
                journaled_taken: 0,
                origin,
                numbering,
                submitted_through,
                kept_last,
                kept_submitted_through: submitted_through,
                // None before the first were in one.
                run_kept: !recovered_any,
                carried,
                positions,
                keep_error: None,
                heard_through: journal_through(opening_journal.as_ref()),
                log_through: None,
                newer: None,
                keyed: false,
                log_retry: be_sdk_type_guest::Retry::default(),
                trace: std::collections::VecDeque::new(),
                // A block opened for the first time on this device keeps its origin at once.
                edits_changed: !recovered_any,
                told_once_kept: Vec::new(),
                #[cfg(test)]
                failing_keep: false,
                next_seq,
                kept_seqs: None,
                // Opened while a flush waits on commands sent before it (`flush_waits`), as an
                // import in the lane does: those may edit it too.
                flush_owed: self.flush_waits,
                leaving: false,
                reporting: None,
                held: None,
                publish_error: None,
                refused_defined: None,
            },
        );
        if reader {
            self.attach_now(replica, HOST_EDITOR, true);
        }
        Some(replica)
    }

    fn join_later(
        &mut self,
        replica: ReplicaId,
        block: Uuid,
        joining: Pending<Joined>,
        arrivals: u64,
    ) {
        let io = self.io.clone();
        H::spawn(async move {
            let joined = joining.await;
            let _ = io.send(Io::Joined {
                replica,
                block,
                joined: Box::new(joined),
                arrivals,
            });
            H::wake();
        });
    }

    pub fn joining(&self) -> bool {
        self.open.values().any(|open| open.joining)
    }

    /// The restarts of the order `block`'s edits would be kept under now, and the last local edit
    /// each of those carried over it holds.
    #[cfg(test)]
    pub(crate) fn carried_of(&self, block: Uuid) -> Option<(u64, Vec<u64>)> {
        let open = self.open.get(self.blocks.get(&block)?)?;
        let carried = open.carried().into_iter().map(|carried| carried.through);
        Some((open.positions.restarts, carried.collect()))
    }

    /// Holds every join's answer from here on, until `hold_rejoins(false)` lets them go on the
    /// next pump.
    #[cfg(test)]
    pub(crate) fn hold_rejoins(&mut self, holding: bool) {
        self.holding_rejoins = holding;
    }

    /// Holds the next `count` calls of the kind `which` the modules make, until `release_calls`.
    #[cfg(test)]
    pub(crate) fn hold_calls(&mut self, which: HeldCall, count: usize) {
        self.holding_calls = Some((which, count));
    }

    /// How many calls are held (`hold_calls`).
    #[cfg(test)]
    pub(crate) fn held_calls(&self) -> usize {
        self.held_calls.len()
    }

    /// Hands on the calls held (`hold_calls`) as the host hears them now, after whatever
    /// happened to their replicas meanwhile.
    #[cfg(test)]
    pub(crate) async fn release_calls(&mut self, ctx: Ctx<'_, H>) {
        for (module, replica, call) in std::mem::take(&mut self.held_calls) {
            Box::pin(self.act(ctx, module, replica, call)).await;
        }
    }

    /// Of `block`'s open replica: how many of its own publishes are unanswered, and why its
    /// last one failed; and how many publishes of any replica are unanswered.
    #[cfg(test)]
    pub(crate) fn publishing_of(&self, block: Uuid) -> Option<(usize, Option<String>, usize)> {
        let open = self.open.get(self.blocks.get(&block)?)?;
        Some((
            open.publishing,
            open.publish_error.clone(),
            self.publishes.len(),
        ))
    }

    /// Whether a join's answer for `block`'s replica is held (`hold`).
    #[cfg(test)]
    pub(crate) fn rejoin_parked(&self, block: Uuid) -> bool {
        self.blocks
            .get(&block)
            .and_then(|replica| self.open.get(replica))
            .is_some_and(|open| open.held.is_some())
    }

    /// Loses the first of the entries that wait for `block`'s join, as one the connection
    /// dropped.
    #[cfg(test)]
    pub(crate) fn lose_a_parked_entry(&mut self, block: Uuid) {
        if let Some(open) = self
            .blocks
            .get(&block)
            .and_then(|replica| self.open.get_mut(replica))
        {
            open.parked.remove(0);
        }
    }

    /// How many of the server's entries wait for `block`'s join to be answered (`Open::parked`).
    #[cfg(test)]
    pub(crate) fn entries_parked(&self, block: Uuid) -> usize {
        self.replica_of(block)
            .map_or(0, |(_, open)| open.parked.len())
    }

    /// Of `block`'s open replica: how many of its submissions are unanswered, the restarts of
    /// the order it reported, and the last local edit it submitted online.
    #[cfg(test)]
    pub(crate) fn submissions_of(&self, block: Uuid) -> Option<(usize, u64, u64)> {
        let open = self.open.get(self.blocks.get(&block)?)?;
        Some((
            open.submitting,
            open.status.positions.restarts,
            open.submitted_through,
        ))
    }

    fn joined(
        &mut self,
        (peer, shared): Ctx<'_, H>,
        replica: ReplicaId,
        block: Uuid,
        joined: Joined,
        arrivals: u64,
    ) {
        let Some(open) = self.open.get_mut(&replica) else {
            if joined.is_ok() && !self.held_open(block) {
                self.leaving.push(block);
            }
            return;
        };
        if !open.joining || open.rejoining.is_some() {
            return;
        }
        if self.settling(replica) {
            return self.hold(
                replica,
                Io::Joined {
                    replica,
                    block,
                    joined: Box::new(joined),
                    arrivals,
                },
            );
        }
        let Some(open) = self.open.get_mut(&replica) else {
            return;
        };
        let block = open.block;
        let entered = joined.is_ok();
        #[cfg(test)]
        let joined = match self.failing_joins {
            Some(failing) => Err(failing()),
            None => joined,
        };
        let edited = open.replay.iter().any(Replayed::local_edit);
        let joined = joined.and_then(|(client, session, head, ahead, journal)| {
            let from = match edited || ahead.is_some() {
                true => open.status.head,
                false => head,
            };
            let server = journal.as_ref().map(|(_, opened)| opened.clone());
            let loads = journal_for(peer, block, server, true, from)?;
            Ok((client, session, head, ahead, journal, from, loads))
        });
        let (client, session, head, ahead, journal, from, loads) = match joined {
            Ok(joined) => joined,
            // The connection went: `disconnected` makes up a session.
            Err(error) if unreachable(&error) && !peer.is_attached() => return,
            Err(error) => {
                let lost_access = access_lost(peer, block, &error);
                let locked = matches!(error, ClientError::Locked(_));
                let keyed = locked && peer.arrivals() != arrivals;
                if locked && !keyed {
                    open.join_locked = true;
                    self.locked.insert(block);
                    H::set_locked(shared, block, true);
                } else if lost_access {
                    // Said once, and until the person puts it away, as nothing tries again.
                    H::record(shared, error);
                } else if !locked {
                    H::record_sync(shared, error);
                }
                open.joining = false;
                open.note(self.modules.now(), || {
                    "its join failed: a made-up session".to_owned()
                });
                self.make_up_session(replica);
                if entered {
                    self.leave(shared, peer, block);
                }
                if !locked {
                    self.join_failed(peer, replica, lost_access);
                }
                self.close_if_asked(replica);
                // Keys arrived while it joined, after `unlock` ran: it joins again.
                if keyed {
                    self.unlocked((peer, shared), block, true);
                }
                return;
            }
        };
        // What this device numbered offline while the join was on its way is in its journal
        // alone, which joining would replace, and the server's order would number this device's
        // next edits as its own: as a block opened on such a journal does, it stays in its
        // made-up session, seals it, and joins once a drain sent the seal (`created`).
        if numbered_here(peer, block) {
            open.joining = false;
            open.note(self.modules.now(), || {
                "joins later: this device numbered offline while the join was on its way".to_owned()
            });
            self.make_up_session(replica);
            self.uncreated.insert(block);
            return;
        }
        open.joining = false;
        let parked = std::mem::take(&mut open.parked);
        let parked_count = parked.len();
        open.note(self.modules.now(), || {
            format!("joined, {parked_count} parked")
        });
        let mut session = session;
        let early: Vec<Replayed> = std::mem::take(&mut open.early)
            .into_iter()
            .filter(|replayed| match replayed {
                // Heard after the membership the join answered, or before it and skipped.
                Replayed::Membership { entry } => {
                    session.apply(entry);
                    false
                }
                Replayed::Lease { .. } => false,
                _ => true,
            })
            .collect();
        let past = from;
        open.marked = peer.discarded(block);
        if let Err(error) = mirror(peer, block, journal.as_ref(), from) {
            H::record(shared, error);
        }
        let server_journal = journal.as_ref().map(|(_, opened)| {
            format!(
                "base {} with {} entries",
                opened.base.sequence,
                opened.entries.len()
            )
        });
        open.reported_clean(open.journaled_taken);
        let opened_through = journal_through(loads.0.as_ref());
        let kept = loads.1;
        open.note(self.modules.now(), || {
            format!(
                "opened through {opened_through:?} (the server's journal: {}; numbered \
                 offline: {kept})",
                server_journal.as_deref().unwrap_or("none")
            )
        });
        let from = loads.2;
        let commits_kept = match ahead.is_some() {
            true => (be_sdk_type_api::KeptCommits::Outbox, Vec::new()),
            false => (be_sdk_type_api::KeptCommits::None, Vec::new()),
        };
        let lost = self.reopen_joined(
            (peer, shared),
            replica,
            client,
            session,
            head,
            loads,
            commits_kept,
            parked,
        );
        Self::tell_log_head((peer, shared), block, None);
        self.tell_marked(shared, replica);
        for replayed in early {
            self.replay(replica, replayed);
        }
        let heads = [head, H::known_head(shared, block), ahead, past];
        for moved in distinct(&heads) {
            if Some(moved) != from {
                self.moved(replica, moved, false);
            }
        }
        // The join told the head: a load it was waiting on reads again on it.
        self.read_not_yet(peer, Some(block), Moved::Joined);
        if lost {
            let rejoin = self.rejoins;
            return self.rejoin(peer, replica, rejoin);
        }
        self.close_if_asked(replica);
    }

    #[allow(clippy::too_many_arguments)]
    fn reopen_joined(
        &mut self,
        (peer, shared): Ctx<'_, H>,
        replica: ReplicaId,
        client: ClientId,
        session: SessionState,
        server_head: Option<CommitId>,
        loads: Loads,
        commits_kept: Kept,
        parked: Vec<Parked>,
    ) -> bool {
        self.wait_no_more(shared, replica);
        let Some(open) = self.open.get_mut(&replica) else {
            return false;
        };
        open.client = client;
        open.session = session.clone();
        let tag = open.tag;
        let gone = self.gone.get(&open.block).copied();
        let Openable {
            loads: (journal, journal_kept, head, sealed_head),
            starts_over,
        } = openable(peer, open.block, tag, gone, loads);
        open.heard_through = journal_through(journal.as_ref());
        // After `mirror` made this device's journal the join's: they go on from it there too.
        let (ordered, lost) = open.hear_parked(
            (peer, shared),
            be_lib_parts::Hash::from_bytes(tag.0),
            parked,
        );
        if std::mem::take(&mut open.made_up) {
            open.made_up_until = Some(open.epoch);
        }
        open.epoch += 1;
        open.publishing = 0;
        open.moved.clear();
        open.drained.clear();
        open.published.clear();
        open.heard = head;
        open.reporting = None;
        open.status.head = head;
        open.replay
            .retain(|replayed| replayed.local_edit() || replayed.held());
        open.resent();
        let (module, handle) = (open.module, open.handle);
        let opening = Opening {
            block: open.block,
            content_type: open.content_type,
            account: open.account,
            client,
            tag,
            origin: open.origin,
            numbering: open.numbering.clone(),
            kept_on: open.kept_on(),
            kept_submitted: open.submitted_through,
            carried: open.carried(),
            head,
            unanswered: unanswered_on(peer, head),
            session,
            journal,
            starts_over,
            first_run: peer.first_run(),
            journal_kept,
            commits_kept: commits_kept.0,
            refused_commits: commits_kept.1,
            server_head: beside(server_head, head, gone.as_ref()),
            sealed_head,
            epoch: open.epoch,
            shown: open.shown.told(),
            restart_limit: self.restart_limits.of(open.block),
        };
        let editors: Vec<(EditorId, bool, u64)> = open
            .editors
            .iter()
            .map(|(editor, editable)| {
                let held = acknowledged(&self.forwarded, open.block, &open.replay, *editor);
                (*editor, *editable && !open.marked, held)
            })
            .collect();
        let mut asked = Vec::new();
        let mut waiting = HashMap::new();
        for key in self
            .asked
            .iter()
            .filter(|(_, (to, _))| *to == replica)
            .map(|(key, _)| *key)
            .collect::<Vec<_>>()
        {
            if let Some((_, request)) = self.asked.remove(&key) {
                asked.push((request, self.replies.remove(&key)));
            }
        }
        for replayed in &open.replay {
            if let Replayed::Change { op: Some(op), .. } = replayed
                && let Some(answer) = self.replies.remove(&(module, *op))
            {
                waiting.insert(*op, answer);
            }
        }
        // Opened on the server's journal, it is given every local edit kept.
        open.withheld = false;
        let (replies, pending, replay, departed) = (
            &mut self.replies,
            &mut self.asked,
            &mut open.replay,
            &open.departed,
        );
        #[cfg(test)]
        note_opening(&mut self.openings, &opening);
        self.modules.call(module, |connection| {
            handle.reopen(connection, opening);
            for &(editor, editable, held) in &editors {
                handle.attach(connection, editor, editable, held);
            }
            // What the order numbered while the join was on its way, its own submissions among
            // it, before its edits are given again: those it holds are not made twice.
            if !ordered.is_empty() {
                handle.sequenced(connection, ordered);
            }
            resend(
                handle,
                connection,
                module,
                replica,
                replay,
                departed,
                asked,
                &mut waiting,
                replies,
                pending,
            );
            for &(editor, ..) in &editors {
                handle.resent(connection, editor);
            }
            handle.all_resent(connection);
        });
        answer_withheld(&mut self.replies, module, open);
        lost
    }

    /// Tells the host whether the replica's editors are attached read-only as its block is
    /// marked (`H::set_marked`), once they are attached as it says.
    fn tell_marked(&self, shared: &Arc<Mutex<H>>, replica: ReplicaId) {
        if let Some(open) = self.open.get(&replica) {
            H::set_marked(shared, open.block, open.marked);
        }
    }

    fn make_up_session(&mut self, replica: ReplicaId) {
        let Some(open) = self.open.get_mut(&replica) else {
            return;
        };
        open.made_up = true;
        // Without the lease it owed no seal of what this device numbered. It has it now, and has
        // yet to say what it owes.
        open.status.clean &= open.status.holder;
        // The server's order, which its made-up session does not take.
        open.parked.clear();
        let tag = be_lib_parts::Hash::from_bytes(open.tag.0);
        let mut session = session_of(open.client);
        for participant in &mut session.participants {
            participant.tag = tag;
        }
        open.session = session.clone();
        self.with_replica(replica, |handle, connection| {
            handle.lease(connection, session);
        });
    }

    fn close_if_asked(&mut self, replica: ReplicaId) {
        let Some(open) = self.open.get(&replica) else {
            return;
        };
        if open.closing && !open.joining {
            self.drop_replica(replica);
        }
    }

    /// Has `replica` close. Its resource is dropped once, however often this is asked, so one
    /// opened again since, which forgot it, is told as well.
    fn drop_replica(&mut self, replica: ReplicaId) {
        self.with_replica(replica, |handle, connection| {
            handle.resource_drop(connection);
            handle.close(connection);
        });
    }

    fn attach_now(&mut self, replica: ReplicaId, editor: EditorId, editable: bool) {
        let Some(open) = self.open.get_mut(&replica) else {
            return;
        };
        let new = open.editors.insert(editor, editable).is_none();
        open.departed.remove(&editor);
        // This replica was given already whatever the host kept of the editor's edits, so it
        // holds all the editor sent; a `withheld` one is yet to be given them.
        let given = !open.withheld;
        let still_to_give = match given {
            true => &[],
            false => open.replay.as_slice(),
        };
        let held = acknowledged(&self.forwarded, open.block, still_to_give, editor);
        let (module, handle) = (open.module, open.handle);
        let editable = editable && !open.marked;
        self.modules.call(module, |connection| {
            handle.attach(connection, editor, editable, held);
            if new && given {
                handle.resent(connection, editor);
            }
        });
    }

    /// Asks the replica for the content the host reads, which `Host::content` takes.
    fn ask_content(&mut self, replica: ReplicaId) {
        let Some(open) = self.open.get(&replica) else {
            return;
        };
        let (module, handle) = (open.module, open.handle);
        if let Some(ticket) = self
            .modules
            .call(module, |connection| handle.content(connection))
        {
            self.contents
                .insert((module, ticket.op()), (replica, ticket));
        }
    }

    fn with_replica(&mut self, replica: ReplicaId, call: impl FnOnce(Replica, &mut Connection)) {
        if let Some(open) = self.open.get(&replica) {
            let (module, handle) = (open.module, open.handle);
            self.modules
                .call(module, |connection| call(handle, connection));
        }
    }

    /// Gives a `withheld` replica the local edits kept for it once no join will open it on the
    /// server's journal (its rejoin failed, or the device went offline): as a module restarted
    /// offline is given them.
    fn give_withheld(&mut self, replica: ReplicaId) {
        let Some(open) = self.open.get_mut(&replica) else {
            return;
        };
        if !std::mem::take(&mut open.withheld) {
            return;
        }
        let (module, handle) = (open.module, open.handle);
        let mut waiting = HashMap::new();
        let (replies, pending, replay, departed) = (
            &mut self.replies,
            &mut self.asked,
            &mut open.replay,
            &open.departed,
        );
        let editors = &open.editors;
        self.modules.call(module, |connection| {
            resend(
                handle,
                connection,
                module,
                replica,
                replay,
                departed,
                Vec::new(),
                &mut waiting,
                replies,
                pending,
            );
            for editor in editors.keys() {
                handle.resent(connection, *editor);
            }
            handle.all_resent(connection);
        });
        answer_withheld(&mut self.replies, module, open);
    }

    /// Sends `replayed` to the replica's module without keeping it to give again.
    fn send_only(&mut self, replica: ReplicaId, replayed: &Replayed) {
        let Some(open) = self.open.get(&replica) else {
            return;
        };
        // What ends a gesture is had from `replay`, which the gesture's end already changed.
        if open.withheld {
            return;
        }
        let (module, handle) = (open.module, open.handle);
        self.modules.call(module, |connection| {
            replayed.send(handle, connection);
        });
    }

    fn replay(&mut self, replica: ReplicaId, replayed: Replayed) {
        let Some(open) = self.open.get_mut(&replica) else {
            return;
        };
        #[cfg(test)]
        if let Replayed::Moved { .. } = replayed {
            self.heads_told += 1;
        }
        #[cfg(test)]
        if let Replayed::Sequenced { entries } = &replayed {
            let block = open.block;
            self.entries_given
                .extend(entries.iter().map(|entry| (block, entry.sequence)));
        }
        if !matches!(
            replayed,
            Replayed::Sequenced { .. } | Replayed::Logged { .. }
        ) {
            open.edits_changed |= replayed.local_edit();
            let numbered = open.numbered(replayed.clone());
            open.replay.push(numbered);
        }
        let (module, handle) = (open.module, open.handle);
        if open.withheld && (replayed.local_edit() || replayed.held()) {
            open.sent += u64::from(replayed.local_edit());
            return;
        }
        let sent = self
            .modules
            .call(module, |connection| {
                replayed.send(handle, connection);
            })
            .is_some();
        // Counted once its module has it, as `change_now` counts a change (`Open::sent`).
        if sent
            && replayed.local_edit()
            && let Some(open) = self.open.get_mut(&replica)
        {
            open.sent += 1;
        }
    }

    /// Attaches `editor` to `block`'s replica. One attached while the replica closes (its last
    /// editor left a moment before) has the block opened again once it closed, and follows the
    /// replica opened in its place, rather than one that is going.
    pub fn attach(&mut self, block: Uuid, editor: EditorId, editable: bool) {
        if let Some(opening) = self.opening.get_mut(&block) {
            opening.editors.insert(editor, editable);
            return;
        }
        let Some((replica, open)) = self.replica_of(block) else {
            return;
        };
        if open.editors.get(&editor) == Some(&editable) {
            return;
        }
        if open.closing
            && let Some(open) = self.open.get_mut(&replica)
        {
            open.reopen = true;
            open.editors.insert(editor, editable);
            return;
        }
        self.attach_now(replica, editor, editable);
    }

    pub fn detach(&mut self, block: Uuid, editor: EditorId) -> bool {
        self.forwarded.remove(&(block, editor));
        if let Some(showing) = self.showing.get_mut(&block) {
            showing.leave(editor);
        }
        if let Some(opening) = self.opening.get_mut(&block) {
            opening.editors.remove(&editor);
            opening.sent.retain(|(from, _, bytes, _)| {
                let shows = || {
                    matches!(
                        FromEditor::decode(bytes),
                        Some(FromEditor::ShowPresence { .. })
                    )
                };
                *from != editor || !shows()
            });
            return opening.editors.is_empty();
        }
        let Some(replica) = self.blocks.get(&block).copied() else {
            return false;
        };
        let Some(open) = self.open.get_mut(&replica) else {
            return false;
        };
        if !open.editors.contains_key(&editor) {
            return open.editors.is_empty();
        }
        let at = self.modules.clock().now().as_millis() as u64;
        for kind in open.shown.leave(editor) {
            self.show(replica, editor, kind, at);
        }
        let Some(open) = self.open.get_mut(&replica) else {
            return false;
        };
        let Some(editable) = open.editors.remove(&editor) else {
            return open.editors.is_empty();
        };
        // Its open tentative gesture is cancelled, as its replica cancels it.
        let took = open.holds.detach(editor);
        open.sent += open.took(&took);
        let kept = open.replay.iter().any(|replayed| {
            matches!(replayed, Replayed::Message { from: Endpoint::Editor(from), .. } if *from == editor)
        });
        if kept {
            open.departed.insert(editor, editable);
        }
        let idle = open.editors.is_empty();
        self.with_replica(replica, |handle, connection| {
            handle.detach(connection, editor);
        });
        idle
    }

    /// What an app's editor sends its block's replica. Only the app whose module serves the
    /// block's type writes in its signed log: the host signs each entry as that app
    /// (`be_block_client::Said::hash`), so an `Append` from any other app's editor is answered
    /// `Appended` with an error and goes no further. The module is sent the message as the host
    /// read it, so what it acts on is what the host checked; one the host cannot read goes no
    /// further.
    pub fn relay_from_app(
        &mut self,
        shared: &Arc<Mutex<H>>,
        block: Uuid,
        editor: EditorId,
        app: &str,
        bytes: Vec<u8>,
        at: Instant,
    ) {
        if let Some(opening) = self.opening.get_mut(&block) {
            opening.sent(editor, Some(app.to_owned()), bytes, at);
            return;
        }
        let Some(message) = FromEditor::decode(&bytes) else {
            return;
        };
        if let FromEditor::Append { token, .. } = &message
            && let Some((_, open)) = self.replica_of(block)
            && self.modules.name(open.module) != app
        {
            let refused = be_sdk_type_guest::editor::ToEditor::Appended {
                token: *token,
                result: Err(be_block_content::LogNotAppended {
                    id: None,
                    why: format!(
                        "only {} writes in this block's log",
                        self.modules.name(open.module)
                    ),
                }),
            };
            H::to_editor(shared, block, editor, refused.encode());
            return;
        }
        self.relay_from_editor(block, editor, message.encode(), at);
    }

    /// What an editor the host trusts sends its block's replica: the host's own, or one an app
    /// sent through `relay_from_app`.
    pub fn relay_from_editor(
        &mut self,
        block: Uuid,
        editor: EditorId,
        bytes: Vec<u8>,
        at: Instant,
    ) {
        if let Some(opening) = self.opening.get_mut(&block) {
            opening.sent(editor, None, bytes, at);
            return;
        }
        let Some(replica) = self.blocks.get(&block).copied() else {
            if let Some(FromEditor::ShowPresence { kind, value }) = FromEditor::decode(&bytes) {
                self.showing
                    .entry(block)
                    .or_default()
                    .say(editor, kind, value);
            }
            return;
        };
        let Some(open) = self.open.get(&replica) else {
            return;
        };
        self.modules.tick_at(open.module, at);
        if operates(&bytes) {
            *self.forwarded.entry((block, editor)).or_default() += 1;
        }
        let at = self.modules.millis_at(at);
        let Some(open) = self.open.get_mut(&replica) else {
            return;
        };
        let message = FromEditor::decode(&bytes);
        if let Some(FromEditor::ShowPresence { kind, value }) = message {
            open.shown.say(editor, kind, value);
            self.show(replica, editor, kind, at);
            return;
        }
        let took = open.holds.message(editor, message.as_ref());
        // Its module took the held operations that count now when it was sent them.
        open.sent += open.took(&took);
        let replayed = Replayed::Message {
            from: Endpoint::Editor(editor),
            bytes,
            at,
            held: match took.this {
                This::Held(serial) => Some(serial),
                This::Counted | This::Ended => None,
            },
            seq: 0,
        };
        // A commit or cancel that ends its gesture goes to the module, and is kept nowhere.
        match took.this {
            This::Ended => self.send_only(replica, &replayed),
            This::Counted | This::Held(_) => self.replay(replica, replayed),
        }
    }

    /// Has the replica show what its editors show of `kind`, now that `editor` changed it.
    fn show(&mut self, replica: ReplicaId, editor: EditorId, kind: Uuid, at: u64) {
        let Some(open) = self.open.get(&replica) else {
            return;
        };
        let value = open.shown.of(kind).cloned();
        let shown = Replayed::Message {
            from: Endpoint::Editor(editor),
            bytes: FromEditor::ShowPresence { kind, value }.encode(),
            at,
            held: None,
            seq: 0,
        };
        self.replay(replica, shown);
    }

    /// What `editor` shows in `block`'s session once its replica opens, for a block not open
    /// yet: the replica opens showing it (`opening.shown`), so what it first tells the clients
    /// in the session already holds it. Once open, `FromEditor::ShowPresence` changes it.
    pub fn show_on_opening(&mut self, block: Uuid, editor: EditorId, shown: Entries) {
        if !self.blocks.contains_key(&block) {
            let showing = self.showing.entry(block).or_default();
            for (kind, value) in shown {
                showing.say(editor, kind, Some(value));
            }
        }
    }

    pub fn send_as_host(&mut self, block: Uuid, message: &FromEditor, at: Instant) {
        if let Some((replica, open)) = self.replica_of(block)
            && !open.editors.contains_key(&HOST_EDITOR)
        {
            self.attach_now(replica, HOST_EDITOR, true);
        }
        self.relay_from_editor(block, HOST_EDITOR, message.encode(), at);
    }

    pub fn close(&mut self, block: Uuid) {
        self.unopened.remove(&block);
        self.not_yet.remove(&block);
        self.retried.remove(&block);
        self.load_retries.remove(&block);
        self.gone.remove(&block);
        if let Some(opening) = self.opening.get_mut(&block) {
            opening.closing = true;
            return;
        }
        let Some(replica) = self.blocks.get(&block).copied() else {
            return;
        };
        let Some(open) = self.open.get_mut(&replica) else {
            return;
        };
        if std::mem::replace(&mut open.closing, true) {
            return;
        }
        if open.joining {
            return self.let_go_if_held(replica);
        }
        self.drop_replica(replica);
    }

    /// A rejoin held for journaled edits no seal would take (`rejoin_held`) may hold until a
    /// status says one would: closing (or reopening) its block hands its answer back, and the
    /// join is let go of (`rejoined`). The answer goes back through the io channel, not `pending`,
    /// so the loop wakes for it (`woken`): nothing else would after a close.
    fn let_go_if_held(&mut self, replica: ReplicaId) {
        let Some(open) = self.open.get_mut(&replica) else {
            return;
        };
        if !rejoin_held(open) {
            return;
        }
        if let Some(io) = open.held.take() {
            self.holding.remove(&replica);
            let _ = self.io.send(io);
            H::wake();
        }
    }

    fn lock(&mut self, shared: &Arc<Mutex<H>>, block: Uuid) {
        self.locked.insert(block);
        H::set_locked(shared, block, true);
    }

    /// Keys arrived: kept edits set aside that read now are told so, and that they were not
    /// sent (`Peer::read_set_aside`). They never are: what they were made on may be gone.
    pub fn read_set_aside(&self, peer: &Peer<H::Store>, shared: &Arc<Mutex<H>>) {
        for (block, count) in peer.read_set_aside() {
            H::tell(peer, shared, block, |named| match count {
                1 => format!(
                    "A change to {named} that this device could not read before reads now, but was not sent."
                ),
                count => format!(
                    "{count} changes to {named} that this device could not read before read now, but were not sent."
                ),
            });
        }
    }

    /// The block's local edits were discarded with its unsent edits (`Peer::discard_unsent`):
    /// its open replica closes, and one opened next starts afresh under a new origin.
    pub fn stop_keeping(&mut self, block: Uuid) {
        self.close(block);
    }

    /// What waited of the block was discarded, or all of it (`Peer::discard_unsent`): its open replica
    /// closes, and opens again if the block `goes_on`. What it still saves meanwhile is dropped as
    /// what it holds is, and only once it is gone is the block edited again (`Peer::replica_gone`).
    pub fn let_go_of_discarded(&mut self, peer: &Peer<H::Store>, block: Uuid, goes_on: bool) {
        match self.replica_of(block) {
            // Closed by its last editor a moment before, it opens for none.
            Some((_, open)) if open.closing => {}
            Some(_) if goes_on => self.reopen(block),
            _ if goes_on => {}
            _ => self.close(block),
        }
        let replica = self.blocks.get(&block);
        match replica.and_then(|replica| self.open.get_mut(replica)) {
            Some(open) => open.discarded = true,
            None => peer.replica_gone(block),
        }
    }

    /// Keys this account may open arrived (`Event::KeysChanged`, after `Peer::keys_changed`):
    /// every block found locked is no longer, an open one reads again (`read_again`), a
    /// submission refused for a missing key is submitted again (`resubmit`), and relayed
    /// messages search for their keys again, and a module's messages refused for a missing key
    /// are relayed again (`relay_again`). Answers the locked blocks that are not open, for
    /// the host to open again if it still wants them.
    pub async fn unlock(&mut self, (peer, shared): Ctx<'_, H>) -> Vec<Uuid> {
        self.searched.clear();
        let mut closed = Vec::new();
        for block in std::mem::take(&mut self.locked) {
            H::set_locked(shared, block, false);
            match self.blocks.contains_key(&block) {
                true => {
                    let join_locked = self
                        .replica_of(block)
                        .is_some_and(|(_, open)| open.join_locked);
                    self.unlocked((peer, shared), block, join_locked);
                }
                false => closed.push(block),
            }
        }
        self.resubmit((peer, shared)).await;
        self.keys_came(shared);
        self.relay_again((peer, shared)).await;
        closed
    }

    /// Keys arrived for `block`, which was found locked and is open: it reads again, and a join
    /// that failed for the missing key (`join_locked`) is made again if its replica stays open.
    fn unlocked(&mut self, ctx: Ctx<'_, H>, block: Uuid, join_locked: bool) {
        if self.read_again(block) {
            return;
        }
        if let Some(open) = self.blocks.get(&block).and_then(|it| self.open.get_mut(it)) {
            if open.status.unreadable.is_some() && !open.closing {
                return self.reopen(block);
            }
            open.keyed = true;
        }
        if join_locked {
            self.rejoin_block(ctx, block);
        }
    }

    /// Opens a replica again to read what a missing key kept from it, if that loses nothing:
    /// every edit it holds is journaled (`journal_for` replays it as it opens again) or it
    /// holds none, and it either never joined its session or holds nothing unsealed. Opening
    /// again drops the instance, so any other keeps it instead, and its next read asks for the
    /// key again. One the host is closing stays closed. Whether it opens again.
    fn read_again(&mut self, block: Uuid) -> bool {
        let Some((_, open)) = self.replica_of(block) else {
            return false;
        };
        let durable = !open.unreported() && (open.status.clean || open.status.journaled);
        let settled = open.status.clean
            && !open.status.owes_seal
            && !open.replay.iter().any(Replayed::local_edit);
        let again = !open.closing && durable && (open.made_up || settled);
        if again {
            self.reopen(block);
        }
        again
    }

    pub fn reopen(&mut self, block: Uuid) {
        let Some(replica) = self.blocks.get(&block).copied() else {
            return;
        };
        let Some(open) = self.open.get_mut(&replica) else {
            return;
        };
        open.reopen = true;
        if std::mem::replace(&mut open.closing, true) {
            return;
        }
        if open.joining {
            return self.let_go_if_held(replica);
        }
        self.drop_replica(replica);
    }

    pub fn moved_here(&mut self, block: Uuid, head: CommitId) {
        if let Some(replica) = self.blocks.get(&block).copied() {
            self.moved(replica, head, true);
        }
    }

    fn moved(&mut self, replica: ReplicaId, head: CommitId, from_this_device: bool) {
        let Some(open) = self.open.get_mut(&replica) else {
            return;
        };
        if open.publishing > 0 && !from_this_device {
            open.moved.push(head);
            return;
        }
        open.heard = Some(head);
        if let Some(index) = open.published.iter().position(|held| *held == head) {
            open.published.drain(..=index);
            return;
        }
        self.replay(replica, Replayed::Moved { head });
    }

    /// Sends `change` to `block`'s replica and keeps it to give again, answering the module and
    /// the op it went as, or, while the replica is `withheld`, only keeps it: `Withheld`.
    fn change_now(&mut self, block: Uuid, change: Change) -> Option<ChangeSent> {
        let (replica, open) = self.replica_of(block)?;
        let (module, handle, withheld) = (open.module, open.handle, open.withheld);
        let undo = matches!(change, Change::Undo);
        let replayed = Replayed::Change {
            change,
            op: None,
            withheld: None,
            seq: 0,
        };
        let op = match withheld {
            true => None,
            false => Some(
                self.modules
                    .call(module, |connection| replayed.send(handle, connection))
                    .flatten()?,
            ),
        };
        let open = self.open.get_mut(&replica)?;
        // An undo while a tentative layer is held cancels the layer, as its replica does once
        // its module has it, and is spent on it: neither counted nor kept (`Holds::undo`), so a
        // module given the edits again, the layer's not among them, never undoes the edit
        // before it. A replica `withheld` was given none of the layer, so it is sent nothing.
        if undo {
            let took = open.holds.undo();
            open.took(&took);
            if took.undone {
                return Some(match op {
                    Some(op) => ChangeSent::Sent(module, op),
                    None => ChangeSent::Spent,
                });
            }
        }
        open.sent += 1;
        open.edits_changed = true;
        let serial = match op {
            Some(_) => None,
            None => {
                open.withheld_serial += 1;
                Some(open.withheld_serial)
            }
        };
        let replayed = match replayed {
            Replayed::Change { change, .. } => Replayed::Change {
                change,
                op,
                withheld: serial,
                seq: 0,
            },
            replayed => replayed,
        };
        let replayed = open.numbered(replayed);
        open.replay.push(replayed);
        Some(match op {
            Some(op) => ChangeSent::Sent(module, op),
            None => ChangeSent::Withheld(replica, open.withheld_serial),
        })
    }

    /// Sends `change` to `block`'s replica, and answers what it came to once the replica says
    /// (`Changed`), which the pump delivers: a caller that awaits it holds up nothing else. None
    /// when the block has no replica to send it to; a replica whose module restarts is sent it
    /// again and answers then.
    pub fn change_answered(
        &mut self,
        block: Uuid,
        change: Change,
    ) -> Option<impl Future<Output = Option<Changed>> + use<H>> {
        let answered = self.change_owed(block, change)?;
        Some(async move {
            let outcome = answered.await.ok()?;
            Some(outcome.decode().unwrap_or(Changed::Unsure))
        })
    }

    /// Sends `change` as `change_now` does, and the receiver its answer comes to, once its
    /// replica answers the op it goes as.
    fn change_owed(
        &mut self,
        block: Uuid,
        change: Change,
    ) -> Option<tokio::sync::oneshot::Receiver<Outcome>> {
        let sent = self.change_now(block, change)?;
        let (answer, answered) = tokio::sync::oneshot::channel();
        match sent {
            ChangeSent::Sent(module, op) => {
                self.replies.insert((module, op), answer);
            }
            ChangeSent::Withheld(replica, serial) => {
                self.open
                    .get_mut(&replica)?
                    .withheld_answers
                    .insert(serial, answer);
            }
            ChangeSent::Spent => {
                let _ = answer.send(Outcome::returned(&Changed::Made));
            }
        }
        Some(answered)
    }

    /// Whether `block`'s replica found its head's objects not to be had now and waits to open
    /// again (`not_yet`): what reads or changes the block from the host (an export, the `be`
    /// command line, a restore) fails at once rather than read default content or wait.
    pub fn not_yet(&self, block: Uuid) -> bool {
        self.not_yet.contains_key(&block)
    }

    #[cfg(test)]
    pub(crate) fn fail_keeps(&mut self, block: Uuid, failing: bool) {
        let (replica, _) = self.replica_of(block).expect("the block is open");
        let open = self.open.get_mut(&replica);
        open.expect("it is open").failing_keep = failing;
    }

    /// How many of the order's entries its replicas dropped as heard already, each numbered at
    /// or before the last the replica heard: a test reads it to see that none of this device's
    /// own came back under a number its replica held (`joined`'s `numbered_here`).
    pub fn entries_dropped(&self) -> u64 {
        self.dropped
    }

    /// Every block whose replica is open and has joined its session: what a test waits for
    /// before it takes the connection away.
    pub fn joined_blocks(&self) -> std::collections::HashSet<Uuid> {
        self.open
            .values()
            .filter(|open| !open.joining && !open.made_up)
            .map(|open| open.block)
            .collect()
    }

    /// Every block whose replica waits so (`not_yet`).
    pub fn not_yet_blocks(&self) -> std::collections::HashSet<Uuid> {
        self.not_yet.keys().copied().collect()
    }

    pub async fn content(&mut self, ctx: Ctx<'_, H>, block: Uuid) -> Option<Vec<u8>> {
        let (replica, open) = self.replica_of(block)?;
        let (module, handle) = (open.module, open.handle);
        let (ticket, answered) = self.ask_later(module, |connection| handle.content(connection))?;
        self.asked
            .insert((module, ticket.op()), (replica, Asked::Content));
        self.wait(ctx, ticket, answered).await.ok().flatten()
    }

    /// Replaces all `block` holds with `bytes`, an older version of it when it `restores`
    /// (`Change::Replace`), and answers what that came to once the server has it.
    pub fn replace(
        &mut self,
        block: Uuid,
        bytes: Vec<u8>,
        restores: bool,
    ) -> impl Future<Output = Changed> + use<H> {
        let replaced = self.change_answered(block, Change::Replace { bytes, restores });
        async move {
            match replaced {
                Some(replaced) => replaced.await.unwrap_or(Changed::Unsure),
                None => Changed::Not,
            }
        }
    }

    /// `seal_later`, driving the replicas until that is done: for a caller with nothing else to do
    /// meanwhile, as a seal waits for the server.
    pub async fn seal(&mut self, ctx: Ctx<'_, H>, block: Uuid, force: bool) {
        if let Some(answered) = self.seal_answered(block, Seal::asked(force)) {
            let _ = self.wait_for(ctx, answered).await;
        }
    }

    /// Asks `block`'s replica for `seal`, and answers once that is done, to be awaited beside what
    /// drives the replicas.
    fn sealed(&mut self, block: Uuid, seal: Seal) -> impl Future<Output = ()> + use<H> {
        let answered = self.seal_answered(block, seal);
        async move {
            if let Some(answered) = answered {
                let _ = answered.await;
            }
        }
    }

    fn seal_answered(
        &mut self,
        block: Uuid,
        seal: Seal,
    ) -> Option<tokio::sync::oneshot::Receiver<Outcome>> {
        let key = self.ask_seal(block, seal)?;
        let (answer, answered) = tokio::sync::oneshot::channel();
        self.replies.insert(key, answer);
        Some(answered)
    }

    pub fn seal_later(&mut self, block: Uuid, force: bool) {
        self.ask_seal(block, Seal::asked(force));
    }

    fn ask_seal(&mut self, block: Uuid, seal: Seal) -> Option<(usize, OpId)> {
        if !self.ready_to_seal(block) {
            return None;
        }
        let (replica, open) = self.replica_of(block)?;
        let (module, handle) = (open.module, open.handle);
        let asked = Asked::Seal(seal);
        let op = (self.modules).call(module, |connection| asked.send(handle, connection))?;
        self.asked.insert((module, op), (replica, asked));
        Some((module, op))
    }

    /// Asks for the seal `block`'s replica owes, if it is not on its way: for what runs every pass
    /// of the loop. Asked again meanwhile, or while it owes none (its commits wait for the
    /// drain, its seal for a timer), its module would wake the loop every pass.
    pub fn seal_owed(&mut self, block: Uuid) {
        let Some((replica, open)) = self.replica_of(block) else {
            return;
        };
        let sealing = open.publishing > 0
            || self
                .asked
                .values()
                .any(|(asked, ask)| *asked == replica && matches!(ask, Asked::Seal(_)));
        if open.status.owes_seal && !sealing {
            self.seal_later(block, false);
        }
    }

    fn ready_to_seal(&mut self, block: Uuid) -> bool {
        if let Some((replica, open)) = self.replica_of(block)
            && open.joining
            && open.session.has(JOINING_OWNER)
        {
            if open.status.clean {
                return false;
            }
            self.make_up_session(replica);
        }
        true
    }

    /// Has every open block's replica seal what it owes, and answers once all did (`sealed`).
    pub fn seal_all(&mut self) -> impl Future<Output = ()> + use<H> {
        let blocks = self.open_blocks().into_iter();
        let sealing: Vec<_> = blocks.map(|block| self.sealed(block, Seal::Owed)).collect();
        async move {
            for sealed in sealing {
                sealed.await;
            }
        }
    }

    /// Has every open block's replica seal what it owes, and what is published until all have
    /// answered (`keeping`) kept on this device rather than waited for from the server. The host
    /// goes on meanwhile: one module may take long to answer, or stop.
    pub fn keep_all_later(&mut self) {
        self.keeping = true;
        self.release();
        for block in self.open_blocks() {
            self.seal_later(block, false);
        }
    }

    /// Whether a replica has yet to answer the seal `keep_all_later` asked it for.
    pub fn keeping(&self) -> bool {
        self.keeping && self.sealing()
    }

    fn sealing(&self) -> bool {
        (self.asked.values()).any(|(_, asked)| matches!(asked, Asked::Seal(_)))
    }

    /// `keep_all_later`, waiting for the answers: what a host that ends does.
    pub async fn keep_all(&mut self, ctx: Ctx<'_, H>) {
        self.keep_all_later();
        loop {
            self.drain(ctx).await;
            if !self.keeping {
                H::asking(ctx.1, Vec::new());
                return;
            }
            H::asking(ctx.1, self.asking());
            self.woken().await;
        }
    }

    /// Keeps on the device each open block's local edits no journal holds yet, as they changed,
    /// so a replica opened after the host stops is given them again (`refs::OpenEdits`).
    pub(crate) async fn keep_edits(&mut self, peer: &Arc<Peer<H::Store>>) {
        for open in self.open.values_mut() {
            if !std::mem::take(&mut open.edits_changed) {
                continue;
            }
            // Kept at the next pass: this one could not seal them (no key yet) or write.
            match open.keep(peer).await {
                Ok(_written) => {
                    #[cfg(test)]
                    {
                        self.edits_kept += _written;
                    }
                    open.keep_error = None;
                }
                Err(error) => {
                    open.edits_changed = true;
                    open.keep_error = Some(error.to_string());
                }
            }
        }
    }

    /// Whether the order lacks a local edit sent to a replica in a live session, which it may have
    /// yet to load, to submit or to be told the number of, or one joining its session has local
    /// edits to submit once it has, or one still opening (`EarlyOpening`) was sent some: a seal
    /// now would leave them out. A replica whose head is not
    /// to be had yet (`not_yet`) may never load, so nothing waits for it.
    pub fn ordering(&self) -> bool {
        self.opening.values().any(|opening| opening.edited)
            || self.open.values().any(|open| self.is_ordering(open))
    }

    /// How many edits each open block's replica was sent, for `unanswered`.
    pub fn sent(&self) -> HashMap<ReplicaId, u64> {
        (self.open.iter())
            .map(|(replica, open)| (*replica, open.sent))
            .collect()
    }

    /// Whether `ordering` waits for the server itself, not for a module, over an edit that was
    /// among the `sent`: it has yet to answer a submission, or the join such an edit is given after.
    pub fn unanswered(&self, sent: &HashMap<ReplicaId, u64>) -> bool {
        self.opening.values().any(|opening| opening.edited)
            || self.open.iter().any(|(replica, open)| {
                let earlier = sent.get(replica);
                open.edits_to_give()
                    || (open.submitting > 0
                        && self.is_ordering(open)
                        && earlier.is_some_and(|sent| open.status.journaled_taken < *sent))
            })
    }

    fn is_ordering(&self, open: &Open) -> bool {
        open.edits_to_give()
            || (!open.made_up
                && !open.joining
                && open.sent > open.status.journaled_taken
                && !self.not_yet(open.block)
                && !open.status.incompatible
                && !open.status.diverged)
    }

    pub fn reported(&self) -> bool {
        self.open.values().all(|open| open.reporting.is_none())
    }

    /// The server holds every commit this device kept of `block`, or with `refused` refused
    /// the `commits` listed (`refused`): its replica tells its editors what they sent is held, or will not be.
    pub fn drained(&mut self, ctx: Ctx<'_, H>, block: Uuid, refused: bool, commits: Vec<CommitId>) {
        if let Some(replica) = self.blocks.get(&block).copied()
            && let Some(open) = self.open.get_mut(&replica)
        {
            open.drained.push((refused, commits));
            self.told_once_published(replica);
            self.leave_refused(ctx, replica);
            self.counted(ctx);
        }
    }

    /// A replica on a commit that was set aside as the server refused it rejoins, and so opens
    /// again on the server's head (`rejoined`), which what is typed next goes on: with what the
    /// session numbered since and what it was not given yet, when it is in the server's session.
    /// In one the host made up, it seals what it holds first: that goes on the refused commit,
    /// so goes aside with it. One that waits to join does so as it joins. Until its module says
    /// what it holds there, it counts as unsealed (`Open::leaving`).
    fn leave_refused(&mut self, ctx: Ctx<'_, H>, replica: ReplicaId) {
        let Some(open) = self.open.get(&replica) else {
            return;
        };
        let (block, made_up) = (open.block, open.made_up);
        let left = open
            .status
            .head
            .is_some_and(|head| ctx.0.left_aside(block, head));
        if !left || !ctx.0.is_attached() || open.closing {
            return;
        }
        if !open.joining {
            match made_up {
                true => self.rejoin_block(ctx, block),
                false => self.rejoin(ctx.0, replica, self.rejoins),
            }
        }
        if let Some(open) = self.open.get_mut(&replica) {
            open.leaving = open.joining;
        }
    }

    /// The server refused entries this device appended to `block`'s log as the outbox drained:
    /// its replica hears every refused entry the device keeps (`Peer::refused_entries`).
    pub fn not_appended(&mut self, (peer, _): Ctx<'_, H>, block: Uuid) {
        if let Some(replica) = self.blocks.get(&block).copied() {
            let entries = peer.refused_entries(block);
            self.with_replica(replica, |handle, connection| {
                handle.refused(connection, entries);
            });
        }
    }

    /// A flush answers while open blocks may still hold edits no seal took: one whose edits
    /// wait for their place in the order, or whose module has yet to report on them, owes
    /// nothing it can seal yet; one whose module does not hold the lease leaves its edits to
    /// the holder's seal, and owes that seal itself if the lease comes to it; and with commands
    /// sent before the flush still waiting their turn (`waiting`), any block may be edited yet.
    /// Each is asked once it owes a seal it can make, rather than at its next quiet spell.
    pub fn flushed(&mut self, waiting: bool) {
        self.flush_waits |= waiting;
        for open in self.open.values_mut() {
            open.flush_owed = waiting || open.unsealed() || !open.status.holder;
        }
    }

    /// The commands a flush answered ahead of have run (`flushed`): a block they left clean,
    /// and holding the lease, owes the flush nothing more.
    pub fn lane_settled(&mut self) {
        if !std::mem::take(&mut self.flush_waits) {
            return;
        }
        let replicas: Vec<ReplicaId> = self.open.keys().copied().collect();
        for replica in replicas {
            self.seal_flushed(replica);
        }
    }

    /// Asks `replica` to seal once a flush answered with its edits unsealed (`flushed`) and it
    /// now owes a seal it can make, with none on its way. Its status reports drive this, so it
    /// asks once, not every pass.
    fn seal_flushed(&mut self, replica: ReplicaId) {
        let sealing = self
            .asked
            .values()
            .any(|(asked, ask)| *asked == replica && matches!(ask, Asked::Seal(_)));
        let Some(open) = self.open.get_mut(&replica) else {
            return;
        };
        if !open.flush_owed {
            return;
        }
        // Settled only once it is clean and holds the lease. One that does not hold it keeps its
        // mark until a later flush, so should the lease come to it, it seals what it then owes at
        // once.
        if !open.unsealed() && open.status.holder && !self.flush_waits {
            open.flush_owed = false;
            return;
        }
        if !open.status.owes_seal || !open.status.holder || open.publishing > 0 || sealing {
            return;
        }
        // The mark stays while the seal is asked: an ask that is never sent, or one the module
        // passes over (a reload started meanwhile), is asked again at the next status or once
        // the ask ends (`completed`), until a status says it is clean.
        let block = open.block;
        self.seal_later(block, false);
    }

    /// Whether this device kept a commit since `take_kept`.
    pub fn has_kept(&self) -> bool {
        self.kept
    }

    pub fn take_kept(&mut self) -> bool {
        std::mem::take(&mut self.kept)
    }

    fn release(&mut self) {
        if !self.keeping {
            return;
        }
        let ready: Vec<(u64, CommitId)> = self
            .publishes
            .iter()
            .filter_map(|(publish, unanswered)| Some((*publish, unanswered.publishing.kept()?)))
            .collect();
        for (publish, commit) in ready {
            if !self.publishes[&publish].publishing.release() {
                continue;
            }
            if let Some(unanswered) = self.publishes.remove(&publish) {
                self.kept = true;
                self.answer_publish(unanswered, Ok(PublishOutcome::Kept(commit)), None);
            }
        }
    }

    fn sealed_here(&mut self, block: Uuid, head: CommitId) {
        let sealed = self.sealed.entry(block).or_default();
        if !sealed.contains(&head) {
            sealed.push_back(head);
        }
        while sealed.len() > SEALED_REMEMBERED {
            sealed.pop_front();
        }
    }

    fn answer_publish(
        &mut self,
        unanswered: Unanswered,
        result: Result<PublishOutcome, String>,
        published: Option<CommitId>,
    ) {
        let Unanswered {
            replica,
            module,
            generation,
            epoch,
            reply,
            publishing,
            defined,
        } = unanswered;
        let delivered = self.modules.generation(module) == generation;
        if delivered {
            let answer = result.clone().map(|outcome| Publication {
                saved: match outcome {
                    PublishOutcome::Published(_) | PublishOutcome::Kept(_) => publishing.saved(),
                    PublishOutcome::Rejected(_) | PublishOutcome::Refused => Vec::new(),
                },
                outcome,
            });
            self.modules
                .call(module, |connection| reply.send(connection, &answer));
        }
        if let Ok(PublishOutcome::Published(head) | PublishOutcome::Kept(head)) = result
            && let Some(block) = self.open.get(&replica).map(|open| open.block)
        {
            self.sealed_here(block, head);
        }
        let Some(open) = self.open.get_mut(&replica) else {
            return;
        };
        // An earlier opening's publish neither fails nor clears this one's.
        if open.epoch != epoch {
            return;
        }
        open.publish_error = match &result {
            Err(why) => Some(why.clone()),
            Ok(PublishOutcome::Refused) => Some("the server refused it".to_owned()),
            Ok(_) => None,
        };
        open.refused_defined = match &result {
            Ok(PublishOutcome::Refused) => Some(defined),
            _ => None,
        };
        if delivered
            && let Ok(PublishOutcome::Published(head) | PublishOutcome::Kept(head)) = result
            && open.status.head != Some(head)
        {
            open.reporting = Some(head);
        }
        open.publishing = open.publishing.saturating_sub(1);
        if let Some(head) = published {
            open.published.push(head);
        }
        self.told_once_published(replica);
    }

    /// Tells `replica` what waited for the answers to its publishes, once it has them all.
    fn told_once_published(&mut self, replica: ReplicaId) {
        let Some(open) = self.open.get_mut(&replica) else {
            return;
        };
        if open.publishing > 0 {
            return;
        }
        let drained = std::mem::take(&mut open.drained);
        let moved = std::mem::take(&mut open.moved);
        for (refused, commits) in drained {
            self.with_replica(replica, |handle, connection| {
                handle.drained(connection, refused, commits);
            });
        }
        for head in moved {
            self.moved(replica, head, false);
        }
    }

    /// Merges three stored forms of a block (none is the type's default) as its type does:
    /// by parts, loading only each side's first part, for a type that merges by parts, and
    /// otherwise over whole bytes. None when the type has no module or the merge failed; a side
    /// that does not read is an error (`ClientError::misread`).
    pub async fn merge(
        &mut self,
        ctx: Ctx<'_, H>,
        content_type: Uuid,
        sides: [Option<&be_lib_parts::Manifest>; 3],
    ) -> Result<Option<Merged>, ClientError> {
        let peer = ctx.0;
        let Some(kind) = self.modules.kind(content_type).await else {
            return Ok(None);
        };
        let Some(module) = self.modules.module_of(content_type) else {
            return Ok(None);
        };
        if kind.merges_parts {
            let mut loaded = Vec::new();
            for side in sides {
                loaded.push(match side {
                    Some(manifest) => Some(kind.load(peer, manifest).await?),
                    None => None,
                });
            }
            let scope = types::Scope::of(loaded.iter().flatten());
            let [base, ours, theirs]: [_; 3] = loaded.try_into().unwrap_or_default();
            let (answer, mut scope) = self
                .ask_reading(ctx, module, scope, |connection| {
                    replicas::merge_parts(connection, content_type, base, ours, theirs)
                })
                .await;
            if let Some(failed) = scope.take_failure() {
                return Err(failed);
            }
            return Ok(match answer {
                Ok(Ok(merged)) if scope.admits(&merged.content) => Some(Merged {
                    content: merged.content,
                    conflicts: merged.conflicts as usize,
                    read: scope.read().to_vec(),
                }),
                Ok(Err(be_sdk_type_api::Failure::Unread { misread, .. })) => {
                    return Err(unread(misread));
                }
                _ => None,
            });
        }
        let mut bytes = Vec::new();
        for side in sides {
            bytes.push(match side {
                Some(manifest) => Some(peer.read_manifest(manifest).await?),
                None => None,
            });
        }
        let [base, ours, theirs]: [_; 3] = bytes.try_into().unwrap_or_default();
        let merged = match self
            .ask(ctx, module, |connection| {
                replicas::merge3(connection, content_type, base, ours, theirs)
            })
            .await
        {
            Ok(Ok(merged)) => merged,
            Ok(Err(be_sdk_type_api::Failure::Unread { misread, .. })) => {
                return Err(unread(misread));
            }
            _ => return Ok(None),
        };
        let Some(description) = self.describe(ctx, content_type, &merged.bytes).await else {
            return Ok(None);
        };
        Ok(Some(Merged {
            content: be_sdk_type_api::Written {
                bytes: merged.bytes,
                parts: Vec::new(),
                references: description.references,
                derived: description.derived,
            },
            conflicts: merged.conflicts as usize,
            read: Vec::new(),
        }))
    }

    /// A commit's searchable text (`be_block_content::BlockContent::search_text`), as the indexer can
    /// trust it whatever the type answered: only the documents `keys` names (none for every
    /// one), each key once, a `source` only if it is a part of this commit, and no body for a
    /// document whose source is in `indexed`, the hashes of parts whose text the index holds
    /// (those that are parts of this commit). The type is handed the commit as it loads it and
    /// reads only parts of it.
    pub async fn search_text(
        &mut self,
        ctx: Ctx<'_, H>,
        content_type: Uuid,
        manifest: &be_lib_parts::Manifest,
        keys: Option<Vec<String>>,
        indexed: &[[u8; 32]],
    ) -> Result<Searched, NotSearched> {
        let peer = ctx.0;
        let no_module =
            || NotSearched::Type(format!("no type module has the block type {content_type}"));
        let kind = self
            .modules
            .kind(content_type)
            .await
            .ok_or_else(no_module)?;
        let module = self.modules.module_of(content_type).ok_or_else(no_module)?;
        let content = kind.load(peer, manifest).await.map_err(NotSearched::Read)?;
        let scope = types::Scope::of([&content]);
        let asked = keys.clone();
        let indexed = scope.with_hashes(indexed);
        let wire_indexed = indexed.iter().copied().map(Into::into).collect();
        let (answer, mut scope) = self
            .ask_reading(ctx, module, scope, |connection| {
                replicas::search_text(connection, content_type, content, asked, wire_indexed)
            })
            .await;
        if let Some(failed) = scope.take_failure() {
            return Err(NotSearched::Read(failed));
        }
        let documents = match answer {
            Ok(Ok(documents)) => documents,
            Ok(Err(
                be_sdk_type_api::Failure::Malformed(error)
                | be_sdk_type_api::Failure::Unread { why: error, .. },
            )) => {
                return Err(NotSearched::Type(error));
            }
            Ok(Err(be_sdk_type_api::Failure::UnknownType)) => return Err(no_module()),
            Err(error) => {
                return Err(NotSearched::Type(format!(
                    "the type module answered: {error}"
                )));
            }
        };
        let keys: Option<HashSet<String>> = keys.map(|keys| keys.into_iter().collect());
        let indexed: HashSet<be_lib_parts::PartRef> = indexed.iter().copied().collect();
        let mut seen = HashSet::new();
        let mut kept = Vec::with_capacity(documents.len());
        for mut document in documents {
            if keys
                .as_ref()
                .is_some_and(|keys| !keys.contains(&document.key))
            {
                continue;
            }
            if !seen.insert(document.key.clone()) {
                return Err(NotSearched::Type(format!(
                    "the type answered the document {:?} twice",
                    document.key
                )));
            }
            // A body is kept though its source is indexed: a document of an unchanged part
            // whose key is new (a text's seam beside a part that changed) needs it.
            let source = document.source.filter(|source| scope.allows(*source));
            if document.body.is_none() && !source.is_some_and(|source| indexed.contains(&source)) {
                return Err(NotSearched::Type(format!(
                    "the type answered no text for the document {:?}",
                    document.key
                )));
            }
            document.source = source.map(Into::into);
            kept.push(document);
        }
        Ok(Searched {
            documents: kept,
            read: scope.read().to_vec(),
        })
    }

    /// Each block's place in the account's layers of the reads kind `content_type` counts from
    /// (`reads`, each a layer's content bytes, lowest first): `be_block_content::Unread::places`,
    /// in bytes only the type reads.
    pub async fn places(
        &mut self,
        ctx: Ctx<'_, H>,
        content_type: Uuid,
        reads: Vec<Vec<u8>>,
    ) -> Result<Vec<be_sdk_type_api::BlockPlace>, NotSearched> {
        let no_module =
            || NotSearched::Type(format!("no type module has the block type {content_type}"));
        self.modules
            .kind(content_type)
            .await
            .ok_or_else(no_module)?;
        let module = self.modules.module_of(content_type).ok_or_else(no_module)?;
        match self
            .ask(ctx, module, |connection| {
                replicas::places(connection, content_type, reads)
            })
            .await
        {
            Ok(Ok(places)) => Ok(places),
            Ok(Err(
                be_sdk_type_api::Failure::Malformed(error)
                | be_sdk_type_api::Failure::Unread { why: error, .. },
            )) => Err(NotSearched::Type(error)),
            Ok(Err(be_sdk_type_api::Failure::UnknownType)) => Err(no_module()),
            Err(error) => Err(NotSearched::Type(format!(
                "the type module answered: {error}"
            ))),
        }
    }

    /// How many things in `block` the account has not read, by its place (`places`; none: the
    /// type's default place): `be_block_content::Unread`. Its type counts its commit's
    /// `content`, as the type loads it (`Kind::load`), which a caller reads beforehand, away
    /// from the replicas, and, for a type with a signed log, the log's latest entries
    /// (`be_block_content::UNREAD_ENTRIES`), read and verified here, so one signed as nobody's
    /// is told so (`Bad`).
    pub async fn unread(
        &mut self,
        ctx: Ctx<'_, H>,
        block: Uuid,
        content_type: Uuid,
        content: be_sdk_type_api::Loaded,
        place: Option<Vec<u8>>,
        account: Uuid,
    ) -> Result<u32, NotSearched> {
        let no_module =
            || NotSearched::Type(format!("no type module has the block type {content_type}"));
        let kind = self
            .modules
            .kind(content_type)
            .await
            .ok_or_else(no_module)?;
        let module = self.modules.module_of(content_type).ok_or_else(no_module)?;
        let log = match kind.log {
            true => {
                let app = self.modules.name(module).to_owned();
                let tail = ctx
                    .0
                    .read_log_tail(block, be_block_content::UNREAD_ENTRIES)
                    .await
                    .map_err(NotSearched::Read)?;
                log_items(ctx.0, block, &app, tail.entries).await
            }
            false => Vec::new(),
        };
        let scope = types::Scope::of([&content]);
        let (answer, mut scope) = self
            .ask_reading(ctx, module, scope, |connection| {
                replicas::unread(connection, content_type, content, place, log, account)
            })
            .await;
        if let Some(failed) = scope.take_failure() {
            return Err(NotSearched::Read(failed));
        }
        match answer {
            Ok(Ok(count)) => Ok(count),
            Ok(Err(
                be_sdk_type_api::Failure::Malformed(error)
                | be_sdk_type_api::Failure::Unread { why: error, .. },
            )) => Err(NotSearched::Type(error)),
            Ok(Err(be_sdk_type_api::Failure::UnknownType)) => Err(no_module()),
            Err(error) => Err(NotSearched::Type(format!(
                "the type module answered: {error}"
            ))),
        }
    }

    /// What `block`'s signed log changes in its searchable text from the place `from`, at most
    /// `LOG_SEARCHED` entries at a time: each change its type names (`LogFold::search`), as of
    /// the entry that made it, and where to go on from. A change to another entry's document
    /// is kept only when that entry has the same author, so nobody changes what someone else
    /// wrote, and never brings back the text of a redacted one; a redacted entry's document
    /// goes, whoever redacted it, and an entry signed as nobody's (`Bad`) changes nothing. Read
    /// as `Peer::read_log` reads, so it follows the log.
    pub async fn search_log(
        &mut self,
        ctx: Ctx<'_, H>,
        block: Uuid,
        content_type: Uuid,
        from: u64,
    ) -> Result<LogSearched, NotSearched> {
        let no_module =
            || NotSearched::Type(format!("no type module has the block type {content_type}"));
        let kind = self
            .modules
            .kind(content_type)
            .await
            .ok_or_else(no_module)?;
        if !kind.log {
            return Ok(LogSearched {
                changes: Vec::new(),
                next: from,
                size: 0,
            });
        }
        let peer = Arc::clone(ctx.0);
        let read = peer
            .read_log(block, from, LOG_SEARCHED)
            .await
            .map_err(NotSearched::Read)?;
        let next = read
            .entries
            .last()
            .map_or(from, |logged| logged.entry.seq + 1);
        let entries: HashMap<u64, (Uuid, i64, Uuid, bool)> = read
            .entries
            .iter()
            .map(|logged| {
                (
                    logged.entry.seq,
                    (
                        logged.entry.author,
                        logged.entry.arrival,
                        logged.entry.id,
                        logged.entry.payload.is_none(),
                    ),
                )
            })
            .collect();
        // An entry whose payload is gone says nothing any more: its document goes, whoever
        // redacted it.
        let redacted: Vec<LogChange> = read
            .entries
            .iter()
            .filter(|logged| logged.entry.payload.is_none())
            .map(|logged| LogChange {
                place: logged.entry.seq,
                text: None,
                arrival: logged.entry.arrival,
                id: logged.entry.id,
            })
            .collect();
        let size = read.head.size;
        let module = self.modules.module_of(content_type).ok_or_else(no_module)?;
        let app = self.modules.name(module).to_owned();
        // Verified, so an entry signed as nobody's (`Bad`) changes nothing.
        let items: Vec<be_block_content::LogItem> = log_items(&peer, block, &app, read.entries)
            .await
            .into_iter()
            .filter(|item| item.signer != Signer::Bad)
            .collect();
        // Imported history is searched apart, by its places in the block it was written in, so
        // none of it changes the block's own documents nor theirs it.
        let mut history = HashMap::new();
        let (own, imported): (Vec<_>, Vec<_>) =
            items.into_iter().partition(|item| item.imported.is_none());
        let imported: Vec<be_block_content::LogItem> = imported
            .into_iter()
            .filter_map(|item| {
                let original = item.imported?;
                history.insert(
                    original.seq,
                    (item.seq, item.author, item.payload.is_none()),
                );
                Some(be_block_content::LogItem {
                    seq: original.seq,
                    ..item
                })
            })
            .collect();
        let own_authors: HashMap<u64, Uuid> =
            own.iter().map(|item| (item.seq, item.author)).collect();
        let mut changes = redacted;
        // The entries outside the page a change names, read once each.
        let mut named_elsewhere: HashMap<u64, Option<(Uuid, bool, bool)>> = HashMap::new();
        for (seq, change) in self.searched(ctx, module, content_type, own).await? {
            let Some(author) = own_authors.get(&seq).copied() else {
                continue;
            };
            let Some((_, arrival, id, _)) = entries.get(&seq).copied() else {
                continue;
            };
            // The entry whose document it changes: its author, whether it is redacted, which no
            // edit brings back, and whether it is imported history, which none of the block's
            // own entries names.
            let named = match entries.get(&change.place) {
                Some((named, _, _, gone)) => {
                    Some((*named, *gone, history_place(&history, change.place)))
                }
                None => match named_elsewhere.get(&change.place) {
                    Some(named) => *named,
                    None => {
                        let named =
                            peer.read_log(block, change.place, 1)
                                .await
                                .ok()
                                .and_then(|read| {
                                    read.entries.first().map(|logged| {
                                        (
                                            logged.entry.author,
                                            logged.entry.payload.is_none(),
                                            logged.imported.is_some(),
                                        )
                                    })
                                });
                        named_elsewhere.insert(change.place, named);
                        named
                    }
                },
            };
            let kept = named.is_some_and(|(named, gone, imported)| {
                !imported && named == author && (!gone || change.text.is_none())
            });
            if kept {
                changes.push(LogChange {
                    place: change.place,
                    text: change.text,
                    arrival,
                    id,
                });
            }
        }
        if !imported.is_empty() {
            for (seq, change) in self.searched(ctx, module, content_type, imported).await? {
                let (Some((source, author, _)), Some((place, named, gone))) = (
                    history.get(&seq).copied(),
                    history.get(&change.place).copied(),
                ) else {
                    continue;
                };
                let Some((_, arrival, id, _)) = entries.get(&source).copied() else {
                    continue;
                };
                if named == author && (!gone || change.text.is_none()) {
                    changes.push(LogChange {
                        place,
                        text: change.text,
                        arrival,
                        id,
                    });
                }
            }
        }
        Ok(LogSearched {
            changes,
            next,
            size,
        })
    }

    /// What the type says `items` change in its searchable text (`LogFold::search`), each
    /// change with the place of the entry that makes it.
    async fn searched(
        &mut self,
        ctx: Ctx<'_, H>,
        module: usize,
        content_type: Uuid,
        items: Vec<be_block_content::LogItem>,
    ) -> Result<Vec<(u64, be_block_content::LogSearch)>, NotSearched> {
        let (answer, _) = self
            .ask_reading(ctx, module, types::Scope::of([]), |connection| {
                replicas::search_log(connection, content_type, items)
            })
            .await;
        match answer {
            Ok(Ok(searched)) => Ok(searched),
            Ok(Err(
                be_sdk_type_api::Failure::Malformed(error)
                | be_sdk_type_api::Failure::Unread { why: error, .. },
            )) => Err(NotSearched::Type(error)),
            Ok(Err(be_sdk_type_api::Failure::UnknownType)) => Err(NotSearched::Type(format!(
                "no type module has the block type {content_type}"
            ))),
            Err(error) => Err(NotSearched::Type(format!(
                "the type module answered: {error}"
            ))),
        }
    }

    /// Merges a block the drain found diverged (`Drained::Diverged`) and publishes the merge:
    /// the server's head after it, or none when nothing reached the server (no type merges the
    /// block, or the merge waits in the outbox for a drain this asks for: `Saved::Kept`, or one
    /// the server refused, which the drain alone settles).
    pub async fn merge_diverged(
        &mut self,
        (peer, shared): Ctx<'_, H>,
        block: Uuid,
        remote: Option<CommitId>,
    ) -> Result<Option<CommitId>, ClientError> {
        let Some(content_type) = peer
            .known_summary(block)
            .map(|summary| summary.content_type)
        else {
            return Ok(None);
        };
        let mut remote = remote;
        for _ in 0..4 {
            let reconciled = match peer.reconcile(block, remote).await {
                Err(ClientError::Refused(..) | ClientError::Outdated(_)) => {
                    self.kept = true;
                    return Ok(None);
                }
                reconciled => reconciled?,
            };
            let (base, entries, ours, theirs) = match reconciled {
                Reconciled::Done => return Ok(peer.known_remote_head(block)),
                Reconciled::Uncombined => {
                    peer.set_uncombined_aside(block).await?;
                    self.uncombined((peer, shared), block);
                    return Ok(None);
                }
                Reconciled::Merge {
                    base,
                    shared: entries,
                    ours,
                    theirs,
                } => (base, entries, ours, theirs),
            };
            let base = match entries {
                None => base,
                Some(entries) => {
                    let base = Base {
                        block,
                        content_type,
                        on: base,
                    };
                    let Some(replays) = self.replays(content_type).await else {
                        return Ok(None);
                    };
                    let replayed = self
                        .base_of((peer, shared), replays, base, (ours, theirs), &entries)
                        .await;
                    match replayed {
                        Ok(Some(base)) => base,
                        Err(ClientError::Contended) => {
                            remote = peer.remote_head(block).await?;
                            continue;
                        }
                        Err(error) => return Err(error),
                        Ok(None) => {
                            peer.set_uncombined_aside(block).await?;
                            self.uncombined((peer, shared), block);
                            return Ok(None);
                        }
                    }
                }
            };
            let mut manifests = Vec::new();
            for commit in [base, Some(ours), Some(theirs)] {
                manifests.push(match commit {
                    Some(commit) => Some(peer.load_head(block, commit).await?.manifest),
                    None => None,
                });
            }
            let sides = [&manifests[0], &manifests[1], &manifests[2]].map(Option::as_ref);
            let Some(merged) = self.merge((peer, shared), content_type, sides).await? else {
                return Ok(None);
            };
            let conflicts = merged.conflicts;
            let saved = peer
                .write(
                    block,
                    Write::encoded(content_type, merged.parts(), Some(theirs))
                        .described(
                            merged.content.references.clone(),
                            merged.content.derived.clone(),
                        )
                        .merging(base, ours)
                        .trims_journal_to(peer.waiting_journal_seal(block, ours))
                        .journaled(peer.waits_journaled(block, ours)),
                )
                .await;
            let saved = match saved {
                // Sealed, it waits in the outbox: sealing answers neither.
                Err(ClientError::Refused(..) | ClientError::Outdated(_)) => Saved::Kept(ours),
                saved => saved?,
            };
            if conflicts > 0 && !matches!(saved, Saved::Rejected { .. }) {
                H::conflict(
                    shared,
                    block,
                    crate::Conflict {
                        ours,
                        theirs,
                        count: conflicts,
                    },
                );
            }
            // The merge names the parts it reuses, as a seal of the replica's would: the pins
            // its replica's reach holds on them can go.
            if saved.published().is_some()
                && let Some((_, open)) = self.replica_of(block)
            {
                open.reach
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .named(reach::reused(&merged.content.parts));
            }
            match saved {
                // The open replica is told of the merge as of a head this device wrote
                // (`moved_here`): it holds the commits merged, kept here, which the server's
                // head it was told before does not, and no one else tells it of this one.
                Saved::Published(head) | Saved::Unchanged(head) => {
                    self.moved_here(block, head);
                    remote = Some(head);
                }
                // The merge waits in the outbox behind what goes first, and the server does not
                // have it: the next drain sends them in order.
                Saved::Kept(_) => {
                    self.kept = true;
                    return Ok(None);
                }
                Saved::Rejected { head } => remote = head,
            }
        }
        Err(ClientError::Contended)
    }

    /// What replays entries of `content_type`: its kind, its module and the tag of its formats.
    /// None while no module serves it, and what waits for a merge goes on waiting.
    async fn replays(
        &mut self,
        content_type: Uuid,
    ) -> Option<(types::Kind, usize, be_lib_parts::Hash)> {
        let kind = self.modules.kind(content_type).await?;
        let module = self.modules.module_of(content_type)?;
        Some((kind, module, self.tag_of(content_type)?))
    }

    /// The base of a merge of `sides`, which both hold `base` and `shared`, which may be nothing;
    /// none where this device cannot tell it.
    async fn base_of(
        &mut self,
        ctx: Ctx<'_, H>,
        (kind, module, tag): (types::Kind, usize, be_lib_parts::Hash),
        base: Base,
        sides: (CommitId, CommitId),
        shared: &be_block_store::SharedEntries,
    ) -> Result<Option<Option<CommitId>>, ClientError> {
        let peer = ctx.0;
        let (making, scope) = match base.found(peer, &kind, tag, sides, shared).await? {
            Found::Made(making, scope) => (making, scope),
            Found::Held(base) => return Ok(Some(base)),
            Found::Unknown => return Ok(None),
        };
        // Edits go on from the last commit that holds just the ones before them.
        let base = making.base;
        let (answer, scope) = self
            .ask_reading(ctx, module, scope, |connection| making.ask(connection))
            .await;
        Ok(base.keep(peer, answer, scope).await?.map(Some))
    }

    /// The commits of `block` that waited were set aside
    /// (`Peer::set_uncombined_aside`): its replica leaves them too, and opens again on the server's
    /// head.
    fn uncombined(&mut self, ctx: Ctx<'_, H>, block: Uuid) {
        self.drained(ctx, block, true, unsent_commits(ctx.0, block));
        self.rejoin_block(ctx, block);
    }

    /// The type of a folder called `name`, if one claims it.
    pub async fn folder(&mut self, ctx: Ctx<'_, H>, name: &str) -> Option<Uuid> {
        for (module, claim) in self.modules.claim_requests(name, &[], true) {
            let claimed = self.ask(ctx, module, |connection| claim.call(connection));
            if let Ok(Some(folder)) = claimed.await {
                return Some(folder);
            }
        }
        None
    }

    pub async fn describe(
        &mut self,
        ctx: Ctx<'_, H>,
        content_type: Uuid,
        bytes: &[u8],
    ) -> Option<Description> {
        let module = self.modules.module_of(content_type)?;
        let bytes = bytes.to_vec();
        match self
            .ask(ctx, module, |connection| {
                replicas::describe(connection, content_type, bytes)
            })
            .await
        {
            Ok(Ok(description)) => Some(description),
            _ => None,
        }
    }

    pub async fn to_file(
        &mut self,
        ctx: Ctx<'_, H>,
        content_type: Uuid,
        bytes: Vec<u8>,
    ) -> Result<Option<PlainFile>, String> {
        let module = self
            .modules
            .module_of(content_type)
            .ok_or_else(|| format!("no type module has the block type {content_type}"))?;
        match self
            .ask(ctx, module, |connection| {
                replicas::to_file(connection, content_type, bytes)
            })
            .await
        {
            Ok(Ok(file)) => Ok(file),
            Ok(Err(
                be_sdk_type_api::Failure::Malformed(error)
                | be_sdk_type_api::Failure::Unread { why: error, .. },
            )) => Err(error),
            Ok(Err(be_sdk_type_api::Failure::UnknownType)) => {
                Err(format!("no type module has the block type {content_type}"))
            }
            Err(error) => Err(format!("the type module answered: {error}")),
        }
    }

    /// The type that takes a file named `name` the host stored as `part` (one dropped on or picked
    /// for an editor), by its name and `first` bytes (`CLAIMED_BYTES` of them), the types that take
    /// any file last, or `kind` where the file was chosen for one, which claims it so too unless it
    /// claims none; and the block's first content made of it, the part reused, where the type keeps
    /// a file's bytes in the store (`of-stored-file`), else none: it is made of the whole file
    /// (`Change::FromFile`).
    pub async fn of_stored_file(
        &mut self,
        ctx: Ctx<'_, H>,
        name: &str,
        first: &[u8],
        part: be_lib_parts::PartRef,
        kind: Option<Uuid>,
    ) -> Result<(Uuid, Option<be_lib_parts::WrittenContent>), String> {
        let chosen = match kind {
            Some(kind) => {
                let module = self.modules.module_of(kind);
                Some((module.ok_or("No app here has this kind of block.")?, kind))
            }
            None => None,
        };
        let claims = match kind {
            Some(kind) => {
                self.modules.kind(kind).await.map(|kind| kind.plain)
                    == Some(be_sdk_type_api::Plain::File)
            }
            None => true,
        };
        let mut claimed = chosen.filter(|_| !claims);
        if claimed.is_none() {
            for (module, claim) in self.modules.claim_requests(name, first, false) {
                if chosen.is_some_and(|(of, _)| of != module) {
                    continue;
                }
                if let Ok(Some(content_type)) = self
                    .ask(ctx, module, |connection| claim.call(connection))
                    .await
                    && kind.is_none_or(|kind| kind == content_type)
                {
                    claimed = Some((module, content_type));
                    break;
                }
            }
        }
        let (module, content_type) = claimed.ok_or_else(|| match kind {
            Some(_) => format!("{name} can't be read as this kind of block."),
            None => format!("No block type takes {name}."),
        })?;
        let answered = self.ask(ctx, module, |connection| {
            replicas::of_stored_file(connection, content_type, name.to_owned(), part)
        });
        match answered.await {
            Ok(Ok(stored)) => Ok((content_type, stored)),
            Ok(Err(
                be_sdk_type_api::Failure::Malformed(error)
                | be_sdk_type_api::Failure::Unread { why: error, .. },
            )) => Err(error),
            Ok(Err(be_sdk_type_api::Failure::UnknownType)) => {
                Err(format!("no type module has the block type {content_type}"))
            }
            Err(error) => Err(format!("the type module answered: {error}")),
        }
    }

    pub async fn apply(
        &mut self,
        ctx: Ctx<'_, H>,
        content_type: Uuid,
        bytes: Option<Vec<u8>>,
        client: ClientId,
        change: Change,
    ) -> Result<Option<Vec<u8>>, String> {
        let module = self
            .modules
            .module_of(content_type)
            .ok_or_else(|| format!("no type module has the block type {content_type}"))?;
        match self
            .ask(ctx, module, |connection| {
                replicas::apply(connection, content_type, bytes, client, change)
            })
            .await
        {
            Ok(Ok(bytes)) => Ok(bytes),
            Ok(Err(
                be_sdk_type_api::Failure::Malformed(error)
                | be_sdk_type_api::Failure::Unread { why: error, .. },
            )) => Err(error),
            Ok(Err(be_sdk_type_api::Failure::UnknownType)) => {
                Err(format!("no type module has the block type {content_type}"))
            }
            Err(error) => Err(format!("the type module answered: {error}")),
        }
    }

    /// Whether the block's open replica holds nothing unsealed: clean, owing no seal, and
    /// reported on every local edit it was sent, which its last status may predate.
    pub fn settled(&self, block: Uuid) -> bool {
        self.replica_of(block).is_none_or(|(_, open)| {
            open.status.clean && !open.status.owes_seal && !open.unreported()
        })
    }

    pub fn status(&self, block: Uuid) -> Option<Status> {
        self.replica_of(block).map(|(_, open)| open.status.clone())
    }

    pub fn session(&self, block: Uuid) -> Option<(ClientId, &SessionState)> {
        self.replica_of(block)
            .map(|(_, open)| (open.client, &open.session))
    }

    /// The participants of `block`'s session that may hold its lease: those with edit access
    /// that run the build the session speaks (`Membership::holder`), in the order they joined.
    pub fn editors(&self, block: Uuid) -> Vec<ClientId> {
        let Some((_, open)) = self.replica_of(block) else {
            return Vec::new();
        };
        let session = &open.session;
        session
            .participants
            .iter()
            .filter(|participant| participant.may_edit && session.speaks(participant.client))
            .map(|participant| participant.client)
            .collect()
    }

    /// Who holds the lease of `block`'s session, by its membership.
    pub fn holder(&self, block: Uuid) -> Option<ClientId> {
        self.replica_of(block)
            .and_then(|(_, open)| open.session.holder())
    }

    pub fn claim(&mut self, block: Uuid) {
        if let Some((replica, _)) = self.replica_of(block) {
            self.with_replica(replica, |handle, connection| {
                handle.claim(connection);
            });
        }
    }

    /// Whether what peers sent about `block` waits for keys to unseal it.
    #[cfg(test)]
    pub(crate) fn waits_for_keys(&self, block: Uuid) -> bool {
        self.unsealing.contains_key(&block)
    }

    /// What waits for a key to be relayed, in order (`HeldRelay`).
    #[cfg(test)]
    pub(crate) fn held_relays(&self) -> Vec<Vec<u8>> {
        self.held_relays
            .iter()
            .map(|held| held.bytes.clone())
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn key_searches(&self) -> usize {
        self.key_searches
    }

    #[cfg(test)]
    pub(crate) fn heard_from_peers(&self) -> &[Vec<u8>] {
        &self.heard_from_peers
    }

    /// The numbers of the order's entries of `block` handed to its replica, in order.
    #[cfg(test)]
    pub(crate) fn entries_given(&self, block: Uuid) -> Vec<u64> {
        self.entries_given
            .iter()
            .filter(|(of, _)| *of == block)
            .map(|(_, sequence)| *sequence)
            .collect()
    }

    /// Takes what the session told this device about an open block. A relayed message sealed
    /// with a key this device does not hold waits, with the events behind it, for one search for
    /// that key: a peer seals with a block's key as soon as it has it, and a search started
    /// elsewhere (`Peer::learn`) may answer only after the message arrived. Once a search for its
    /// key has answered, a message still sealed with it is let go and recorded.
    pub fn heard(&mut self, ctx: Ctx<'_, H>, event: &Event) {
        self.told(ctx, Told::Event(event.clone()));
    }

    /// Takes the head the server holds of `block`, read from its tree (`Query::Tree`): one
    /// another connection published, unless it is the head the replica has, published or was
    /// told already, which is no news.
    pub fn heard_head(&mut self, ctx: Ctx<'_, H>, block: Uuid, head: CommitId) {
        self.told(ctx, Told::Head { block, head });
    }

    fn told(&mut self, (peer, shared): Ctx<'_, H>, told: Told) {
        match &told {
            Told::Head { block, head }
            | Told::Event(Event::Sealed {
                block,
                commit: head,
                ..
            }) => {
                self.read_not_yet(peer, Some(*block), Moved::To(*head));
                self.read_newer(*block, *head);
            }
            _ => {}
        }
        let block = match &told {
            Told::Event(
                Event::Membership { block, .. }
                | Event::Sealed { block, .. }
                | Event::Relayed { block, .. }
                | Event::Sequenced { block, .. },
            )
            | Told::Head { block, .. } => block,
            Told::Event(Event::Appended(appended)) => {
                return self.appended(peer, appended.clone());
            }
            Told::Event(Event::Redacted(redacted)) => {
                return self.redacted(peer, redacted);
            }
            Told::Event(_) => return,
        };
        if let Some(opening) = self.opening.get_mut(block) {
            opening.heard.push(told);
            return;
        }
        if let Some(waiting) = self.unsealing.get_mut(block) {
            waiting.push_back(told);
            return;
        }
        let event = match told {
            Told::Head { block, head } => return self.moved_head(block, head),
            Told::Event(event) => event,
        };
        let event = &event;
        match event {
            Event::Membership { block, entry } => {
                let Some(replica) = self.blocks.get(block).copied() else {
                    return;
                };
                let Some(open) = self.open.get_mut(&replica) else {
                    return;
                };
                if open.joining {
                    return open.early.push(Replayed::Membership {
                        entry: entry.clone(),
                    });
                }
                // A session the host made up hears nothing of the server's.
                if open.made_up {
                    return;
                }
                if !open.session.apply(entry) {
                    // One was lost: the replica hears the membership afresh on joining again.
                    if entry.index > open.session.index + 1 {
                        let rejoin = self.rejoins;
                        self.rejoin(peer, replica, rejoin);
                    }
                    return;
                }
                // Another participant joined after this device: it is told the head this
                // device kept, as the others were when this device joined.
                if matches!(entry.change, be_block_protocol::MembershipChange::Joined(_))
                    && entry.client != open.client
                {
                    Self::tell_log_head((peer, shared), *block, Some(entry.client));
                }
                let replayed = Replayed::Lease {
                    session: open.session.clone(),
                };
                self.replay(replica, replayed);
            }
            Event::Sealed {
                block,
                commit,
                through,
                run,
                head,
                on,
                state,
            } => {
                // What this device writes offline goes on what its replica shows.
                if let Err(error) = peer.heard_head(*block, *head) {
                    H::record(shared, error);
                }
                let Some(replica) = self.blocks.get(block).copied() else {
                    return;
                };
                let Some(open) = self.open.get(&replica) else {
                    return;
                };
                // A session the host made up takes only its own seals.
                if open.made_up && !open.joining {
                    return;
                }
                let sealed_state = state;
                let state = match state.as_ref().filter(|state| !state.is_empty()) {
                    Some(state) => match peer.open_for(*block, state) {
                        Ok(state) => Some(state),
                        Err(ClientError::Store(be_block_store::StoreError::MissingKey(key)))
                            if !self.searched.contains(&key) =>
                        {
                            return self.wait_for_key(peer, *block, key, event.clone());
                        }
                        // Without it the replica cannot follow the order on from the seal: it
                        // joins again, and opens on the journal once it reads.
                        Err(error) => {
                            H::record(shared, error);
                            return self.rejoin_block((peer, shared), *block);
                        }
                    },
                    None => state.clone(),
                };
                // A replica following the holder takes its seal as its head by id alone, and
                // the server prunes that head once a publish replaces it: this device fetches it
                // now, so what it seals on it offline merges against it (`Peer::reconcile`). Its
                // own seals it holds already, and one its last fetch held it fetched.
                let own = open.published.contains(commit)
                    || self
                        .sealed
                        .get(block)
                        .is_some_and(|sealed| sealed.contains(commit))
                    || self.seals_held.get(block) == Some(commit)
                    || peer.pending_commits(*block).contains(commit);
                if !own {
                    let parts = state
                        .as_ref()
                        .and_then(|state| be_sdk_type_guest::wire::BaseState::decode(state)?.part);
                    let seal = HeardSeal {
                        commit: *commit,
                        starts: sealed_state
                            .as_ref()
                            .zip(peer.part_objects(&Vec::from_iter(parts)).ok())
                            .map(|(state, parts)| {
                                let base = be_block_protocol::JournalBase {
                                    commit: Some(*commit),
                                    sequence: *through,
                                    state: state.clone(),
                                    parts,
                                };
                                (*run, base)
                            }),
                    };
                    match self.seal_fetches.get_mut(block) {
                        Some(fetch) if fetch.seal.commit != *commit => fetch.next = Some(seal),
                        Some(_) => {}
                        None => {
                            let first_part = crate::modules::kind_of(open.content_type)
                                .is_some_and(|kind| kind.first_part);
                            self.fetch_seal((peer, shared), *block, seal, first_part);
                        }
                    }
                }
                let now = self.modules.now();
                let Some(open) = self.open.get_mut(&replica) else {
                    return;
                };
                let (heard_through, joining) = (open.heard_through, open.joining);
                open.note(now, || {
                    format!(
                        "sealed {commit} through {through} in run {run:?} (heard through \
                         {heard_through:?}{})",
                        if joining { ", joining" } else { "" }
                    )
                });
                let replayed = Replayed::Sealed {
                    commit: *commit,
                    through: *through,
                    run: *run,
                    on: *on,
                    state,
                };
                if open.joining {
                    return open.early.push(replayed);
                }
                self.replay(replica, replayed);
            }
            Event::Relayed {
                block,
                from,
                payload,
                ..
            } => {
                let Some(replica) = self.blocks.get(block).copied() else {
                    return;
                };
                let bytes = match peer.unseal(*block, payload) {
                    Ok(Some(be_block_client::Relayed::Module(bytes))) => bytes,
                    Ok(Some(be_block_client::Relayed::LogHead(signed))) => {
                        return self.compare_log_head(peer, *block, signed);
                    }
                    Ok(None) => return,
                    Err(ClientError::Locked(key)) if !self.searched.contains(&key) => {
                        self.unsealing
                            .insert(*block, VecDeque::from([Told::Event(event.clone())]));
                        if self.searching.insert(key) {
                            #[cfg(test)]
                            {
                                self.key_searches += 1;
                            }
                            let (peer, io) = (Arc::clone(peer), self.io.clone());
                            H::spawn(async move {
                                let fetched = peer.refresh_keys(None).await;
                                let _ = io.send(Io::Keyed { key, fetched });
                                H::wake();
                            });
                        }
                        return;
                    }
                    Err(error) => return H::record(shared, error),
                };
                #[cfg(test)]
                self.heard_from_peers.push(bytes.clone());
                let replayed = Replayed::Message {
                    from: Endpoint::Peer(*from),
                    bytes,
                    at: self.modules.now(),
                    held: None,
                    seq: 0,
                };
                if let Some(open) = self.open.get_mut(&replica)
                    && open.joining
                {
                    return open.early.push(replayed);
                }
                self.replay(replica, replayed);
            }
            Event::Sequenced { block, entry } => {
                let Some(replica) = self.blocks.get(block).copied() else {
                    return;
                };
                let now = self.modules.now();
                let named = format!(
                    "seq {} (origin {}, base {})",
                    entry.sequence, entry.origin, entry.base
                );
                // A made-up session takes only its own order: what a join it let go of was sent
                // before the leave reached the server is not its.
                if let Some(open) = self.open.get_mut(&replica)
                    && open.made_up
                    && !open.joining
                {
                    return open.note(now, || format!("{named} dropped: a made-up session's"));
                }
                if let Some(open) = self.open.get_mut(&replica)
                    && !open.joining
                {
                    match open.heard_through {
                        // One was lost: the replica reads them again on joining afresh.
                        Some(through) if entry.sequence > through + 1 => {
                            open.note(now, || format!("{named} past {through}: rejoins"));
                            let rejoin = self.rejoins;
                            return self.rejoin(peer, replica, rejoin);
                        }
                        Some(through) if entry.sequence <= through => {
                            self.dropped += 1;
                            return open
                                .note(now, || format!("{named} dropped: heard through {through}"));
                        }
                        _ => {}
                    }
                }
                let tag = self.open.get(&replica).map(|open| open.tag);
                let Some(tag) = tag else {
                    return;
                };
                let tag = be_lib_parts::Hash::from_bytes(tag.0);
                let (sequence, origin, base) = (entry.sequence, entry.origin, entry.base);
                // Heard only once it opens: one that waits for its key is told again once the key
                // arrives (`unsealing`), and counted heard already it would be passed over then,
                // leaving the replica a gap in the order that holds back every entry after it.
                let sealed = entry.clone();
                let entry = match peer.open_entry(*block, entry.clone()) {
                    Ok(entry) => entry,
                    Err(ClientError::Locked(key)) if !self.searched.contains(&key) => {
                        if let Some(open) = self.open.get_mut(&replica) {
                            open.note(now, || format!("{named} waits for its key"));
                        }
                        return self.wait_for_key(peer, *block, key, event.clone());
                    }
                    // Not heard: the next entry finds one lost, and the replica joins afresh.
                    Err(error) => {
                        if let Some(open) = self.open.get_mut(&replica) {
                            open.note(now, || format!("{named} unread: {error}"));
                        }
                        return H::record(shared, error);
                    }
                };
                let Some(open) = self.open.get_mut(&replica) else {
                    return;
                };
                if open.joining {
                    // Rejoining the server's order it was in, the replica takes its own entry that
                    // continues that order now as well as after reopening: the rejoin's answer
                    // waits for it to settle (`settling`), which may take this very entry (its
                    // own restart, which it seals nothing before), and
                    // parked here it would wait for the answer in turn. An entry names no order
                    // or run of it, so the same order is told by what only it numbers this way:
                    // this replica's own submission, made on the last entry it heard and
                    // numbered next. A server that started its order afresh would have to have
                    // numbered exactly as many entries this device never heard, and then this
                    // submission based past them, for one of its entries to pass.
                    let continues = open.rejoining.is_some()
                        && !open.made_up
                        && origin == open.origin
                        && open
                            .heard_through
                            .is_some_and(|through| base == through && sequence == through + 1);
                    open.parked.push(Parked {
                        sealed: sealed.clone(),
                        entry: entry.clone(),
                    });
                    if !continues {
                        return open.note(now, || format!("{named} parked: it joins"));
                    }
                    open.note(now, || format!("{named} told while it joins"));
                } else {
                    open.note(now, || format!("{named} told"));
                }
                open.hear((peer, shared), tag, sealed);
                let replayed = Replayed::Sequenced {
                    entries: vec![entry],
                };
                self.replay(replica, replayed);
            }
            _ => {}
        }
    }

    /// Has `event`, and what is told of `block` after it, wait for the key it is sealed under.
    fn wait_for_key(&mut self, peer: &Arc<Peer<H::Store>>, block: Uuid, key: Uuid, event: Event) {
        self.unsealing
            .insert(block, VecDeque::from([Told::Event(event)]));
        if self.searching.insert(key) {
            #[cfg(test)]
            {
                self.key_searches += 1;
            }
            let (peer, io) = (Arc::clone(peer), self.io.clone());
            H::spawn(async move {
                let fetched = peer.refresh_keys(None).await;
                let _ = io.send(Io::Keyed { key, fetched });
                H::wake();
            });
        }
    }

    /// Follows the signed log of each open block of a type with one again, as the device
    /// connects: a follow ends with the connection it was made on, and one a replica's editors
    /// asked for offline was never made. Each reads on from what its replica was handed
    /// (`Open::handed`), not from the head this device kept, which a read whose entries reached
    /// no replica moves too, so what was appended meanwhile (this device's own entries the outbox
    /// drained among them) reaches the replica as appends told do.
    pub fn follow_logs(&mut self, ctx: Ctx<'_, H>) {
        for open in self.open.values() {
            if crate::kind_of(open.content_type).is_some_and(|kind| kind.log) {
                self.follow(ctx, open);
            }
        }
    }

    fn follow(&self, (peer, shared): Ctx<'_, H>, open: &Open) {
        let app = self.modules.name(open.module).to_owned();
        let (peer, io, shared) = (Arc::clone(peer), self.io.clone(), Arc::clone(shared));
        H::spawn(follow_log::<H>(
            peer,
            shared,
            io,
            open.block,
            app,
            open.log_through,
        ));
    }

    /// Edits of `block` wait for a key from now on, unless they already do.
    fn key_awaited(&mut self, block: Uuid) {
        let late = KeyWait::Until(self.modules.clock().now() + KEY_LATE);
        self.key_waits.entry(block).or_insert(late);
    }

    /// When the person is next told of edits that wait for a key: offline, not before the
    /// connection is back, which may bring it.
    pub fn keys_late_at(&self, peer: &Peer<H::Store>) -> Option<std::time::Duration> {
        let waits = self.key_waits.values().filter(|_| peer.is_attached());
        let until = waits.filter_map(|wait| match wait {
            KeyWait::Until(at) => Some(*at),
            KeyWait::Told => None,
        });
        until.min()
    }

    /// Has the person told of the blocks whose edits have waited for a key too long
    /// (`keys_late_at`), once of each wait.
    pub fn keys_late(&mut self, (peer, shared): Ctx<'_, H>) {
        let now = self.modules.clock().now();
        if self.keys_late_at(peer).is_none_or(|at| at > now) {
            return;
        }
        let mut late = Vec::new();
        for (block, wait) in &mut self.key_waits {
            if matches!(wait, KeyWait::Until(at) if *at <= now) {
                *wait = KeyWait::Told;
                late.push(*block);
            }
        }
        H::keys_late(peer, shared, &late);
    }

    /// `replica` ends or opens again: what waits for a key as it was open goes with that. The opening
    /// in its place shows what it holds afresh (`HeldRelay`), and gives its edits again (`Refused`).
    fn wait_no_more(&mut self, shared: &Arc<Mutex<H>>, replica: ReplicaId) {
        self.held_relays.retain(|held| held.replica != replica);
        self.refused.retain(|refused| refused.replica != replica);
        self.keys_came(shared);
    }

    /// Lets go of the waits of the blocks none of whose edits are among `refused` any more.
    fn keys_came(&mut self, shared: &Arc<Mutex<H>>) {
        let refused = &self.refused;
        let over = self
            .key_waits
            .extract_if(|block, _| !refused.iter().any(|refused| refused.block == *block));
        for (block, wait) in over {
            if let KeyWait::Told = wait {
                H::key_came(shared, block);
            }
        }
    }

    /// When the next of the blocks whose load failed for now is to be opened again.
    pub fn loads_at(&self) -> Option<std::time::Duration> {
        let soonest = self.load_retries.values().filter_map(|retry| retry.at());
        soonest.min().map(std::time::Duration::from_millis)
    }

    /// Opens again the blocks whose load failed for now that are due (`loads_at`).
    pub fn load_due(&mut self) {
        let now = self.modules.clock().now().as_millis() as u64;
        let due: Vec<Uuid> = (self.load_retries.iter_mut())
            .filter_map(|(block, retry)| retry.take_due(now).then_some(*block))
            .collect();
        for block in due {
            if self.not_yet.remove(&block).is_some() {
                self.reopen(block);
            }
        }
    }

    /// When the next of the logs whose following failed for now is to be followed again.
    pub fn follows_at(&self) -> Option<std::time::Duration> {
        let soonest = self.open.values().filter_map(|open| open.log_retry.at());
        soonest.min().map(std::time::Duration::from_millis)
    }

    /// Follows the logs that are due again (`follows_at`).
    pub fn follow_due(&mut self, ctx: Ctx<'_, H>) {
        let now = self.modules.clock().now().as_millis() as u64;
        let due: Vec<ReplicaId> = self
            .open
            .iter_mut()
            .filter_map(|(replica, open)| open.log_retry.take_due(now).then_some(*replica))
            .collect();
        for replica in due {
            self.follow(ctx, &self.open[&replica]);
        }
    }

    /// Has `block`, whose load failed with `error`, opened again after a while (`loads_at`) if the
    /// error may pass by itself. Its editors, loading till then, are told why once it failed so
    /// `TOLD_UNOPENED` times in a row, or at once for an error that will not pass.
    fn load_failed(
        &mut self,
        shared: &Arc<Mutex<H>>,
        replica: ReplicaId,
        block: Uuid,
        error: &ClientError,
    ) {
        let store_io = matches!(error, ClientError::Store(be_block_store::StoreError::Io(_)));
        if error.is_for_now() || store_io {
            let now = self.modules.clock().now().as_millis() as u64;
            let retry = self.load_retries.entry(block).or_default();
            retry.failed(now);
            if retry.failures() < TOLD_UNOPENED {
                return;
            }
        } else {
            self.load_retries.remove(&block);
        }
        let failed = be_sdk_type_guest::editor::ToEditor::Failed(error.to_string()).encode();
        for editor in self.open[&replica].editors.keys() {
            H::to_editor(shared, block, *editor, failed.clone());
        }
    }

    /// Takes the server's word that an entry of a block's signed log was redacted: what this
    /// device kept of it loses its payload (`Peer::redacted`), and the replica of an open block
    /// hears the entry as it is now, so its editors show it redacted.
    fn redacted(&mut self, peer: &Arc<Peer<H::Store>>, redacted: &be_block_protocol::Redacted) {
        let block = redacted.block;
        let module = self
            .blocks
            .get(&block)
            .and_then(|replica| self.open.get(replica))
            .map(|open| open.module);
        let app = module.map(|module| self.modules.name(module).to_owned());
        let (peer, io, redacted) = (Arc::clone(peer), self.io.clone(), redacted.clone());
        H::spawn(async move {
            let Ok(Some(entry)) = peer.redacted(&redacted).await else {
                return;
            };
            let Some(app) = app else {
                return;
            };
            let items = log_items(&peer, block, &app, vec![entry]).await;
            if !items.is_empty() {
                let _ = io.send(Io::logged(&peer, block, items));
                H::wake();
            }
        });
    }

    /// Takes an append to the signed log of an open block (`Peer::logged`, which proves it
    /// extends the head this device holds) and hands the replica the entries it verified, as
    /// the app that wrote them.
    fn appended(&mut self, peer: &Arc<Peer<H::Store>>, appended: be_block_protocol::Appended) {
        let block = appended.block;
        let Some(module) = self
            .blocks
            .get(&block)
            .and_then(|replica| self.open.get(replica))
            .map(|open| open.module)
        else {
            return;
        };
        let app = self.modules.name(module).to_owned();
        let (peer, io) = (Arc::clone(peer), self.io.clone());
        H::spawn(async move {
            let items = match peer.logged(appended).await {
                Ok(taken) => log_items(&peer, block, &app, taken).await,
                Err(_) => return,
            };
            if !items.is_empty() {
                let _ = io.send(Io::logged(&peer, block, items));
                H::wake();
            }
        });
    }

    /// Opens `block` again if its replica does not read what it loaded, now that the server told
    /// another head: that one may read.
    fn read_newer(&mut self, block: Uuid, head: CommitId) {
        let Some(open) = self.blocks.get(&block).and_then(|it| self.open.get_mut(it)) else {
            return;
        };
        // One closing as it opens again does so on the head known then.
        if open.closing || open.status.head == Some(head) {
            return;
        }
        open.newer = Some(head);
        if open.status.unreadable.is_some() {
            self.reopen(block);
        }
    }

    fn moved_head(&mut self, block: Uuid, head: CommitId) {
        let Some(replica) = self.blocks.get(&block).copied() else {
            return;
        };
        if let Some(open) = self.open.get_mut(&replica) {
            // A change that left the head as the replica has it, or as it published or was
            // already told it, is no news of the head.
            if open.heard == Some(head)
                || open.published.contains(&head)
                || open.moved.contains(&head)
            {
                return;
            }
            if open.joining {
                open.heard = Some(head);
                return open.early.push(Replayed::Moved { head });
            }
        }
        self.moved(replica, head, false);
    }

    /// The host fell behind what the server sent: every replica that is not joining joins its
    /// session again and opens again on the journal, so none misses an entry of the order.
    pub fn resynchronize(&mut self, (peer, _): Ctx<'_, H>) {
        // A search that ended as the connection dropped answered nothing, and the server may
        // have keys now that it lacked: what is relayed from here on is searched for again.
        self.searched.clear();
        self.rejoins += 1;
        let rejoin = self.rejoins;
        for replica in self
            .open
            .iter()
            .filter(|(_, open)| !open.joining)
            .map(|(replica, _)| *replica)
            .collect::<Vec<_>>()
        {
            self.rejoin(peer, replica, rejoin);
        }
    }

    fn claimed(&mut self, shared: &Arc<Mutex<H>>, claimed: Result<(), ClientError>) {
        match claimed {
            Ok(()) => {}
            Err(error) if unreachable(&error) => {}
            // Only an editor may hold a block's lease; a viewer's claim changes nothing.
            Err(ClientError::Refused(ErrorCode::PermissionDenied, _)) => {}
            Err(error) => H::record(shared, error),
        }
    }

    fn answered(&mut self, (peer, shared): Ctx<'_, H>, io: Io) {
        match io {
            Io::Resumed {
                replica,
                module,
                generation,
                reply,
                resumed,
            } => {
                if self.modules.generation(module) == generation {
                    self.resumed((replica, module), reply, *resumed);
                }
            }
            Io::MadeBase(made) => self.made_base(peer, *made),
            Io::Uncombined { replica, epoch } => {
                if let Some(open) = self.open.get(&replica).filter(|open| open.epoch == epoch) {
                    self.uncombined((peer, shared), open.block);
                }
            }
            Io::Answer {
                replica,
                module,
                generation,
                epoch,
                answer,
                published,
            } => {
                let heads = answer.heads();
                let submitted = match &*answer {
                    Answered::Submit(_, outcome, id) => {
                        let held = matches!(outcome, be_sdk_type_api::host::Submitted::Held);
                        Some((format!("{outcome:?}"), held.then_some(*id)))
                    }
                    _ => None,
                };
                if matches!(*answer, Answered::ReadPart(..)) {
                    self.reading_parts -= 1;
                }
                let delivered = self.modules.generation(module) == generation;
                let logged = match &*answer {
                    Answered::ReadLog(_, Ok(page)) if delivered => {
                        page.size.and_then(|size| places(size, &page.items))
                    }
                    _ => None,
                };
                if delivered {
                    self.modules
                        .call(module, |connection| answer.send(connection));
                }
                let Some(open) = self.open.get_mut(&replica) else {
                    return;
                };
                // Read while its replica was handed something else, it may leave a gap between,
                // which following on from there closes.
                let newest = open.log_through.is_none();
                open.handed(logged, newest);
                if let Some((outcome, held)) = submitted {
                    open.submitting = open.submitting.saturating_sub(1);
                    if open.joining {
                        open.held_joining.extend(held);
                    }
                    open.note(self.modules.now(), || format!("answered: {outcome}"));
                }
                if open.epoch != epoch {
                    return;
                }
                if delivered
                    && let Some(head) = published
                    && open.status.head != Some(head)
                {
                    open.reporting = Some(head);
                }
                if heads {
                    open.publishing = open.publishing.saturating_sub(1);
                }
                if let Some(head) = published {
                    open.published.push(head);
                    let block = open.block;
                    self.sealed_here(block, head);
                }
                self.told_once_published(replica);
            }
            Io::NotYet {
                replica,
                commit,
                head,
                failed,
            } => {
                if let Some(open) = self.open.get(&replica) {
                    let (block, newer) = (open.block, open.newer);
                    // Disconnected, it waits for the connection alone.
                    let waits = (failed.as_ref())
                        .is_some_and(|error| error.is_unreachable() && !peer.is_attached());
                    // One that loaded goes on with what it holds: its module tries the merge or
                    // the reload again.
                    if failed.is_some() && !waits && open.status.undo.is_some() {
                        return;
                    }
                    self.not_yet.insert(
                        block,
                        NotYet {
                            commit,
                            head,
                            missing: failed.is_none(),
                            lost: cannot_join(peer, block),
                        },
                    );
                    if let Some(error) = failed.filter(|_| !waits) {
                        self.load_failed(shared, replica, block, &error);
                    }
                    // The head may have moved on while it read.
                    let moved = newer.map_or(Moved::Known, Moved::To);
                    self.read_not_yet(peer, Some(block), moved);
                }
            }
            Io::Gone {
                replica,
                commit,
                answered,
            } => {
                if let Some(block) = self.open.get(&replica).map(|open| open.block) {
                    self.gone.insert(block, commit);
                    if !answered {
                        let waiting = NotYet {
                            commit,
                            head: peer.known_remote_head(block),
                            missing: true,
                            lost: cannot_join(peer, block),
                        };
                        self.not_yet.insert(block, waiting);
                    }
                }
            }
            Io::Retried { replica, commit } => {
                if let Some(block) = self.open.get(&replica).map(|open| open.block) {
                    self.load_retries.remove(&block);
                    self.retried
                        .extract_if(|of, retried| *of == block && retried.commit == commit)
                        .for_each(drop);
                }
            }
            Io::Locked { replica, arrivals } => {
                if let Some(block) = self.open.get(&replica).map(|open| open.block) {
                    match peer.arrivals() == arrivals {
                        true => self.lock(shared, block),
                        // Keys arrived while it read, after `unlock` ran: it reads again.
                        false => self.unlocked((peer, shared), block, false),
                    }
                }
            }
            Io::Published {
                publish,
                result,
                published,
                kept,
            } => {
                self.kept |= kept;
                if let Some(unanswered) = self.publishes.remove(&publish) {
                    self.answer_publish(unanswered, result, published);
                }
            }
            Io::Read {
                module,
                generation,
                request,
                read,
                result,
            } => {
                if self.modules.generation(module) == generation {
                    let mut gone = types::Scope::default();
                    let scope = self.scopes.get_mut(&(module, request)).unwrap_or(&mut gone);
                    self.modules
                        .call(module, |connection| scope.answer(connection, *read, result));
                }
            }
            Io::Logged {
                block,
                size,
                items,
                newest,
            } => {
                if let Some(replica) = self.blocks.get(&block).copied() {
                    if let Some(open) = self.open.get_mut(&replica) {
                        open.handed(places(size, &items), newest);
                    }
                    let size = Some(size);
                    self.replay(replica, Replayed::Logged { size, items });
                }
            }
            Io::Followed { block, again } => {
                let now = self.modules.clock().now().as_millis() as u64;
                if let Some(replica) = self.blocks.get(&block).copied()
                    && let Some(open) = self.open.get_mut(&replica)
                {
                    let lasted = open.log_retry.failures() > 0;
                    match again {
                        true => open.log_retry.failed(now),
                        false => open.log_retry = be_sdk_type_guest::Retry::default(),
                    }
                    // A failure that a first retry did not pass is told, until one does.
                    let size = peer
                        .log_head(block)
                        .map(|head| head.size)
                        .filter(|_| !again);
                    if lasted && (again || size.is_some()) {
                        let items = Vec::new();
                        self.replay(replica, Replayed::Logged { size, items });
                    }
                }
            }
            Io::Relayed => self.relaying -= 1,
            Io::SealFetched { block, id, held } => {
                // One let go of whose block opened again answers nothing of the fetch now.
                if self
                    .seal_fetches
                    .get(&block)
                    .is_none_or(|fetch| fetch.id != id)
                {
                    return;
                }
                let Some(mut fetch) = self.seal_fetches.remove(&block) else {
                    return;
                };
                if let Some(held) = held {
                    self.seals_held.insert(block, held);
                    let (_, open) = self.replica_of(block).unzip();
                    if let Some(open) = open.filter(|open| !open.made_up)
                        && let Some((run, base)) = fetch.seal.starts.take()
                        && !fetch.first_part
                    {
                        let tag = be_lib_parts::Hash::from_bytes(open.tag.0);
                        if let Err(error) = peer.follow_journal(block, tag, run, base) {
                            H::record(shared, error);
                        }
                    }
                }
                let (next, first_part) = (fetch.next.take(), fetch.first_part);
                if let Some(next) = next.filter(|next| Some(next.commit) != held) {
                    self.fetch_seal((peer, shared), block, next, first_part);
                }
            }
            Io::Left(block) => {
                self.left -= 1;
                if let Some(count) = self.left_blocks.get_mut(&block) {
                    *count -= 1;
                    if *count == 0 {
                        self.left_blocks.remove(&block);
                    }
                }
                H::leaving(shared, self.left > 0);
            }
            Io::Sealed => self.release(),
            // Woken all the same, so whoever waits on the replicas looks again.
            Io::Compared(Ok(_)) => {}
            Io::Compared(Err(error)) if unreachable(&error) => {}
            Io::Compared(Err(error)) => H::record(shared, error),
            Io::Keyed { key, fetched } => {
                self.searching.remove(&key);
                match fetched {
                    // Keys it opened may open what earlier searches could not.
                    Ok(opened) if opened > 0 => self.searched.clear(),
                    Ok(_) => {}
                    Err(error) if unreachable(&error) => {}
                    Err(error) => H::record(shared, error),
                }
                // Keys peers name that this device cannot get, forged ones too, are kept only
                // up to a bound: past it, they are searched for again.
                if self.searched.len() >= MOST_SEARCHED_KEYS {
                    self.searched.clear();
                }
                self.searched.insert(key);
                // Each waiting message is unsealed now, let go, or waits again for its own key.
                for (_, waiting) in std::mem::take(&mut self.unsealing) {
                    for told in waiting {
                        self.told((peer, shared), told);
                    }
                }
            }
            Io::Joined {
                replica,
                block,
                joined,
                arrivals,
            } => self.joined((peer, shared), replica, block, *joined, arrivals),
            Io::Rejoined {
                replica,
                block,
                rejoin,
                joined,
            } => self.rejoined((peer, shared), replica, block, rejoin, *joined),
            Io::Claimed { claimed } => self.claimed(shared, claimed),
            // Taken in the next drain, which awaits them (`early_opened`, `submit_here`).
            io @ (Io::EarlyOpened { .. } | Io::Denied(_)) => self.pending.push(io),
        }
    }

    pub fn disconnected(&mut self) {
        self.unopened.clear();
        let replicas: Vec<ReplicaId> = self.open.keys().copied().collect();
        for replica in replicas {
            let Some(open) = self.open.get_mut(&replica) else {
                continue;
            };
            let joining = std::mem::replace(&mut open.joining, false);
            open.rejoining = None;
            open.held = None;
            // A head it was answered that comes to its module only with the order (a merge's
            // reload) went with the connection: the rejoin a reconnect makes opens it afresh.
            open.reporting = None;
            open.early.clear();
            let block = open.block;
            self.make_up_session(replica);
            // No join will open it on the server's journal now: a replica opened again after
            // its module restarted is given the edits it waited for, as one restarted offline is.
            self.give_withheld(replica);
            // Reconnecting reopens the replica from its head, so what it owns is committed here
            // first, rather than at its next pause.
            self.seal_later(block, false);
            if joining {
                self.close_if_asked(replica);
            }
        }
    }

    /// Has `replica`'s join, which failed, made again. One that failed as this account
    /// `lost_access` (`access_lost`) waits in a made-up session until the account has the block
    /// back (`created`). Any other the replica asks for after a while (`Call::Rejoin`), its wait
    /// growing until a join opens it again. Nothing while disconnected: reconnecting joins. Not
    /// for one that failed for a missing key, which `unlocked` makes again.
    fn join_failed(&mut self, peer: &Peer<H::Store>, replica: ReplicaId, lost_access: bool) {
        let Some(open) = self.open.get(&replica) else {
            return;
        };
        let (block, made_up) = (open.block, open.made_up);
        if !peer.is_attached() {
            return;
        }
        if lost_access {
            if !made_up {
                self.make_up_session(replica);
            }
            self.uncreated.insert(block);
            return;
        }
        self.with_replica(replica, |handle, connection| {
            handle.rejoin_failed(connection);
        });
    }

    /// Whether `block`'s replica left the server's session, as the server refused its edit or its
    /// join for lost access (`submit_here`), to join again once the outbox was sent (`created`). A
    /// host that sends none is to let go of the replica: it would go on alone.
    pub fn joins_once_sent(&self, block: Uuid) -> bool {
        self.uncreated.contains(&block)
    }

    /// Joins `block`'s session again, as a reconnect does for every replica: what it holds past
    /// its head is sealed first, and the join drops any claim it made (a host that stops hosting
    /// gives the lease up so, projects/be3/guides/blocks/hosted.md, "Who hosts"). Nothing while it is joining, or
    /// while it closes: leaving drops the claim too, and a join started on a replica that is
    /// going would hold up its close, and so its block opening again.
    pub fn rejoin_block(&mut self, (peer, _): Ctx<'_, H>, block: Uuid) {
        let Some(replica) = self.blocks.get(&block).copied() else {
            return;
        };
        let Some(open) = self.open.get(&replica) else {
            return;
        };
        if open.joining || open.closing || self.uncreated.contains(&block) {
            return;
        }
        let unsealed = !open.status.clean || open.unreported();
        self.rejoins += 1;
        let rejoin = self.rejoins;
        if unsealed {
            self.seal_later(block, false);
        }
        self.rejoin(peer, replica, rejoin);
    }

    /// Has each replica the server refused a seal of ask again where the block's metadata, which
    /// the server bounds with the seal's, changed since: that of a block with nothing saved
    /// changes without its head moving, which would have it ask by itself.
    pub(crate) fn described_anew(&mut self, ctx: Ctx<'_, H>) {
        let anew = self.open.values_mut().filter_map(|open| {
            let refused = open.refused_defined.as_ref()?;
            let known = defined(ctx.0, open.block);
            (known.is_some() && known != *refused).then(|| {
                open.refused_defined = None;
                open.block
            })
        });
        for block in anew.collect::<Vec<_>>() {
            self.rejoin_block(ctx, block);
        }
    }

    /// Opens again the replicas of `block` (or of every block) whose load found its objects not
    /// to be had (`not_yet`). One that met a missing object waits only while what it loaded is
    /// the head it knew and its join has yet to answer, which may tell a newer one: it opens
    /// again once the head moved on (to `Moved::To`, or as the peer knows it) or the join
    /// answered (`Moved::Joined`), and at once otherwise, as what it loaded is no longer the
    /// head or the server said it is. One whose load failed otherwise opens again once the head
    /// moved on. Every block waiting opens again on `Moved::Reconnected`,
    /// whichever way it met its load: that opening counts toward no `retried`, as a connection
    /// that came back is no sign the commit is gone. Each other opening counts toward the
    /// commit's `retried`, and a commit missing again is gone for good once a join answered, or
    /// unreadable till then after `NOT_YET_OPENINGS` openings while it joins, so every wait is
    /// bounded.
    fn read_not_yet(&mut self, peer: &Peer<H::Store>, block: Option<Uuid>, moved: Moved) {
        let mut ready = Vec::new();
        for (of, waiting) in &mut self.not_yet {
            if block.is_some_and(|block| block != *of) {
                continue;
            }
            let head = match moved {
                Moved::To(head) => Some(head),
                Moved::Known | Moved::Joined => peer.known_remote_head(*of),
                Moved::Reconnected => {
                    ready.push((*of, None));
                    continue;
                }
            };
            if !waiting.missing {
                if head != waiting.head {
                    ready.push((*of, None));
                }
                continue;
            }
            let joining = self
                .blocks
                .get(of)
                .and_then(|replica| self.open.get(replica))
                .is_some_and(|open| open.joining);
            let waits = joining
                && head == waiting.head
                && head == Some(waiting.commit)
                && !matches!(moved, Moved::Joined);
            if !waits {
                ready.push((*of, Some(waiting.commit)));
            }
        }
        for (block, commit) in ready {
            self.not_yet.remove(&block);
            if let Some(commit) = commit {
                let before = (self.retried.get(&block)).filter(|retried| retried.commit == commit);
                let retried = Retried {
                    commit,
                    tries: before.map_or(1, |retried| retried.tries + 1),
                    joined: matches!(moved, Moved::Joined)
                        || before.is_some_and(|retried| retried.joined),
                };
                self.retried.insert(block, retried);
            }
            self.reopen(block);
        }
    }

    pub fn reconnect(&mut self, (peer, shared): Ctx<'_, H>) {
        // No key could come meanwhile: what waited for one is given again as each rejoins, and
        // waits anew if it has not come, or if the join fails for it (`rejoined`).
        for (block, wait) in std::mem::take(&mut self.key_waits) {
            if let KeyWait::Told = wait {
                H::key_came(shared, block);
            }
        }
        self.read_not_yet(peer, None, Moved::Reconnected);
        self.rejoins += 1;
        let rejoin = self.rejoins;
        // One whose creation the drain has not sent yet joins once it has (`created`).
        let replicas: Vec<ReplicaId> = self
            .open
            .iter()
            .filter(|(_, open)| {
                !self.uncreated.contains(&open.block) || !cannot_join(peer, open.block)
            })
            .map(|(replica, _)| *replica)
            .collect();
        for replica in replicas {
            let Some(open) = self.open.get(&replica) else {
                continue;
            };
            let block = open.block;
            let unsealed = !open.status.clean || open.unreported();
            self.uncreated.remove(&block);
            // Rejoining reopens it on its head, so what it holds past that head is committed here
            // first, as on disconnecting: one opened offline holds what it replayed from this
            // device's journal, and one the worker opened as the outbox drained may hold what it
            // sequenced since. The answer waits for that seal (`settling`).
            if unsealed {
                self.seal_later(block, false);
            }
            self.rejoin(peer, replica, rejoin);
        }
    }

    /// Whether `replica`'s head is moving past the one it last reported: a seal is asked of it,
    /// on its way, or answered and not yet reported. Reopened from `status.head` meanwhile, it
    /// would lose what that seal holds beyond the edits `replay` gives again (what it replayed
    /// from its journal, or sequenced for a follower): neither that head's journal nor `replay`
    /// holds them (`Open::reported_clean`).
    ///
    /// A rejoin whose seal `reconnect` asked as it began (`sealed_before_joining`), or that
    /// sealed once, and still holds journaled edits no seal holds, which a seal cannot take now
    /// (`owes_seal` is false: a restart is on its way, its seal backs off, or a merge cannot read
    /// its parts), is settling too: its answer stays held, asking nothing, until a status says a
    /// seal would take them (`rejoined`), or its block closes. A replica in its made-up session
    /// never diverges (the session speaks its own build), and its seal goes to the outbox
    /// without merging (`merge_diverged` merges it once a drain sends it), so neither holds a
    /// rejoin.
    fn settling(&self, replica: ReplicaId) -> bool {
        #[cfg(test)]
        if self.holding_rejoins {
            return true;
        }
        self.open.get(&replica).is_some_and(|open| {
            open.publishing > 0
                || open.submitting > 0
                || open.reporting.is_some()
                || (rejoin_held(open) && !open.closing)
        }) || self
            .asked
            .values()
            .any(|(asked, ask)| *asked == replica && matches!(ask, Asked::Seal(_)))
    }

    /// Holds a join's answer until `replica` has settled (`settling`).
    fn hold(&mut self, replica: ReplicaId, io: Io) {
        if let Some(open) = self.open.get_mut(&replica) {
            open.held = Some(io);
            self.holding.insert(replica);
        }
    }

    /// Handles the join answers held for replicas that have settled since.
    fn release_held(&mut self, ctx: Ctx<'_, H>) {
        if self.holding.is_empty() {
            return;
        }
        let settled: Vec<ReplicaId> = self
            .holding
            .iter()
            .copied()
            .filter(|replica| !self.settling(*replica))
            .collect();
        for replica in settled {
            self.holding.remove(&replica);
            if let Some(io) = self
                .open
                .get_mut(&replica)
                .and_then(|open| open.held.take())
            {
                self.answered(ctx, io);
            }
        }
    }

    /// Replicas opened while their block's creation waited in the outbox join their sessions
    /// once the server has taken it (after a drain). As on reconnecting, a replica first seals
    /// what it owns in its made-up session, so it joins owning nothing: one with edits is sealed
    /// and joins after a later drain sends that. So do those of a block this account lost, once
    /// this device hears that it may view it again.
    pub fn created(&mut self, (peer, _): Ctx<'_, H>) {
        if !peer.is_attached() {
            return;
        }
        let regained = |(block, waiting): (&Uuid, &mut NotYet)| {
            let lost = cannot_join(peer, *block);
            (std::mem::replace(&mut waiting.lost, lost) && !lost).then_some(*block)
        };
        let regained: Vec<Uuid> = self.not_yet.iter_mut().filter_map(regained).collect();
        for block in regained {
            self.not_yet.remove(&block);
            self.reopen(block);
        }
        let sent: Vec<Uuid> = self
            .uncreated
            .iter()
            .copied()
            .filter(|block| !cannot_join(peer, *block))
            .collect();
        for block in sent {
            let Some((replica, open)) = self.replica_of(block) else {
                self.uncreated.remove(&block);
                continue;
            };
            if !open.status.clean || !peer.pending_commits(block).is_empty() {
                self.seal_owed(block);
                continue;
            }
            self.uncreated.remove(&block);
            let rejoin = self.rejoins;
            self.rejoin(peer, replica, rejoin);
        }
    }

    fn rejoin(&mut self, peer: &Arc<Peer<H::Store>>, replica: ReplicaId, rejoin: u64) {
        let Some(open) = self.open.get_mut(&replica) else {
            return;
        };
        open.joining = true;
        let heard_through = open.heard_through;
        open.note(self.modules.now(), || {
            format!("rejoins (rejoin {rejoin}, heard through {heard_through:?})")
        });
        open.rejoining = Some(rejoin);
        open.rejoin_arrivals = peer.arrivals();
        open.join_locked = false;
        open.joined_settled = open.made_up
            && open.status.clean
            && !open.unreported()
            && peer.pending_commits(open.block).is_empty();
        open.sealed_joining = false;
        open.sealed_before_joining =
            open.made_up && (!open.status.clean || open.unreported()) && !open.joined_settled;
        open.held = None;
        open.early.clear();
        open.parked.clear();
        open.held_joining.clear();
        let block = open.block;
        let stays = !open.made_up;
        let tag = be_lib_parts::Hash::from_bytes(open.tag.0);
        let peer = Arc::clone(peer);
        let io = self.io.clone();
        H::spawn(async move {
            let joined = async {
                let (client, session, head, journal) = entered(&peer, block, tag, stays).await?;
                Ok::<_, ClientError>((client, session, head, kept_commits(&peer, block), journal))
            }
            .await;
            paused_rejoin(block).await;
            let _ = io.send(Io::Rejoined {
                replica,
                block,
                rejoin,
                joined: Box::new(joined),
            });
            H::wake();
        });
    }

    fn rejoined(
        &mut self,
        (peer, shared): Ctx<'_, H>,
        replica: ReplicaId,
        block: Uuid,
        rejoin: u64,
        joined: Rejoined,
    ) {
        let Some(open) = self.open.get_mut(&replica) else {
            if joined.is_ok() && !self.held_open(block) {
                self.leaving.push(block);
            }
            return;
        };
        if open.rejoining != Some(rejoin) {
            return;
        }
        // What its made-up session took while the join was on its way, after `created` asked a
        // seal of what it held, is committed here first. Reopening gives again only the local
        // edits its order does not hold (it cuts `replay` by `journaled_taken`), and the
        // server's journal holds none of its made-up session's: those journaled and unsealed
        // would be lost. The answer comes back here once the seal is answered, and another is
        // asked only while some are left and a seal would take them; while none would, the
        // answer stays held (`settling`). An edit it has not submitted (it waits for the order to
        // number the one before) is not journaled: `replay` gives it again, and no seal commits
        // it, so asking again for it would never end. A join whose seal `reconnect` asked as it
        // began (`sealed_before_joining`) waits alike while that seal failed and backs off.
        //
        // Without the lease (`joining_session`) it seals nothing of what this device numbered.
        if open.session.has(JOINING_OWNER) && numbered_here(peer, block) {
            self.make_up_session(replica);
        }
        // Nor does it join while an edit this device numbered is in its journal alone, which its
        // module may not have said yet: the server's order numbers from its own, so the replica
        // would pass over what that numbers next, this device's and others' (`numbered_here`,
        // as in `joined`). It is sealed first, and joins once a drain sent the seal.
        let Some(open) = self.open.get_mut(&replica) else {
            return;
        };
        let numbered =
            open.made_up && (!open.status.clean || open.unreported()) && numbered_here(peer, block);
        let unsealed = numbered && open.status.owes_seal
            || match open.sealed_joining || open.sealed_before_joining {
                false => open.joined_settled && (!open.status.clean || open.unreported()),
                true => journaled_unsealed(open) && open.status.owes_seal,
            };
        if unsealed {
            open.sealed_joining |= open.joined_settled || numbered;
            self.seal_later(block, false);
        }
        let closing = self.open.get(&replica).is_some_and(|open| open.closing);
        if self.settling(replica) || numbered && !closing {
            return self.hold(
                replica,
                Io::Rejoined {
                    replica,
                    block,
                    rejoin,
                    joined: Box::new(joined),
                },
            );
        }
        let Some(open) = self.open.get_mut(&replica) else {
            return;
        };
        // An edit's answer may be taken before its entry is heard. Opened on a journal the server
        // read before it numbered that one, the replica would be given the edit again, and the
        // order would hold it twice: it joins again, on a journal that holds it.
        if let Ok((.., journal)) = &joined {
            let read = journal.iter().flat_map(|(_, opened)| &opened.entries);
            let heard = open.parked.iter().map(|parked| &parked.entry);
            let known: HashSet<_> = (read.chain(heard))
                .map(|entry| (entry.origin, entry.counter))
                .collect();
            let missed = |id: &be_block_session::OpId| !known.contains(&(id.origin, id.counter));
            if open.held_joining.iter().any(missed) {
                let rejoin = self.rejoins;
                return self.rejoin(peer, replica, rejoin);
            }
        }
        let letting_go = open.closing && (rejoin_held(open) || numbered);
        open.joining = false;
        open.rejoining = None;
        let early = std::mem::take(&mut open.early);
        let parked = std::mem::take(&mut open.parked);
        let parked_count = parked.len();
        open.note(self.modules.now(), || {
            format!("rejoined, {parked_count} parked")
        });
        // Closed (or reopened) while its rejoin was held (`rejoin_held`): it lets go of the join
        // rather than open again on the server's journal, which would lose the journaled edits
        // no seal holds, and ends, leaving the session (`ended`): the replica seals as it closes,
        // so the commit it leaves holds them (a hold for a seal backing off, or a reload on its
        // way). Its seal goes to the outbox, and `merge_diverged` merges it once a drain sends it
        // (projects/be3/decisions/journaled_edits_reach_the_outbox_before_a_join.md). What the session said
        // meanwhile is not its own.
        if letting_go {
            // It seals as it closes: what it waited for since its module restarted goes first.
            self.give_withheld(replica);
            return self.close_if_asked(replica);
        }
        // What its made-up session sealed while the join was on its way is a commit the server
        // lacks until a drain sends it, whatever the seal counts: the server's journal reaches
        // it only once it holds it (`journal_for`), a seal of only server-numbered entries
        // being marked as counting the server's order (`server_numbered`), any other as made
        // offline. As `created` asks, the replica joins once a drain sent that, and lets go of
        // this join meanwhile. Commits it held before joining are its head, which the replica
        // reconciles with on reopening.
        if open.made_up && open.sealed_joining && !peer.pending_commits(block).is_empty() {
            // The connection joined: it leaves, so it holds no lease nor hears the session. What
            // was parked is the server's order, not its made-up session's.
            self.leave(shared, peer, block);
            self.uncreated.insert(block);
            for replayed in early {
                self.replay(replica, replayed);
            }
            self.close_if_asked(replica);
            return;
        }
        let entered = joined.is_ok() && open.made_up;
        #[cfg(test)]
        let joined = match self.failing_joins {
            Some(failing) => Err(failing()),
            None => joined,
        };
        // One set aside is no commit to go on: it opens on the server's head.
        let on = match &joined {
            Ok((_, _, head, _, _))
                if open
                    .status
                    .head
                    .is_some_and(|on| peer.left_aside(block, on)) =>
            {
                *head
            }
            _ => open.status.head,
        };
        let joined = joined.and_then(|(client, session, head, commits_kept, journal)| {
            // Only ever on the server's order: `on` holds all this device numbered.
            let loads = match journal.as_ref() {
                Some((_, opened)) => journal_for(peer, block, Some(opened.clone()), true, on)?,
                None => (None, false, on, None),
            };
            Ok((client, session, head, commits_kept, journal, loads))
        });
        let (client, session, head, commits_kept, journal, loads) = match joined {
            Ok(joined) => joined,
            Err(error) => {
                let lost_access = access_lost(peer, block, &error);
                let locked = matches!(error, ClientError::Locked(_));
                let keyed = locked && peer.arrivals() != open.rejoin_arrivals;
                if locked && !keyed {
                    open.join_locked = true;
                    self.locked.insert(block);
                    H::set_locked(shared, block, true);
                } else if lost_access {
                    // Said once, and until the person puts it away, as nothing tries again.
                    H::record(shared, error);
                } else if !locked {
                    H::record_sync(shared, error);
                }
                open.leaving = false;
                // Still in the session it rejoined, it takes what was parked. A made-up one takes
                // only its own order.
                let (ordered, lost) = match open.made_up {
                    true => (Vec::new(), false),
                    false => {
                        let tag = open.tag;
                        open.hear_parked(
                            (peer, shared),
                            be_lib_parts::Hash::from_bytes(tag.0),
                            parked,
                        )
                    }
                };
                self.give_withheld(replica);
                if locked && !keyed && self.refused.iter().any(|held| held.block == block) {
                    self.key_awaited(block);
                }
                if !ordered.is_empty() {
                    self.replay(replica, Replayed::Sequenced { entries: ordered });
                }
                for replayed in early {
                    self.replay(replica, replayed);
                }
                if lost {
                    let rejoin = self.rejoins;
                    return self.rejoin(peer, replica, rejoin);
                }
                if entered {
                    self.leave(shared, peer, block);
                }
                if !locked {
                    self.join_failed(peer, replica, lost_access);
                }
                self.close_if_asked(replica);
                // As in `joined`.
                if keyed {
                    self.unlocked((peer, shared), block, true);
                }
                return;
            }
        };
        let mut session = session;
        let early: Vec<Replayed> = early
            .into_iter()
            .filter(|replayed| match replayed {
                Replayed::Membership { entry } => {
                    session.apply(entry);
                    false
                }
                Replayed::Lease { .. } => false,
                _ => true,
            })
            .collect();
        // The join answered whether this account may edit it (`Peer::join_session`).
        open.marked = peer.discarded(block);
        let mirrored = match journal.as_ref() {
            Some(_) => mirror(peer, block, journal.as_ref(), on),
            None => mirror_afresh(peer, block, on),
        };
        if let Err(error) = mirrored {
            H::record(shared, error);
        }
        open.reported_clean(open.journaled_taken);
        let known = loads.2;
        let lost = self.reopen_joined(
            (peer, shared),
            replica,
            client,
            session,
            head,
            loads,
            commits_kept,
            parked,
        );
        Self::tell_log_head((peer, shared), block, None);
        self.tell_marked(shared, replica);
        for replayed in early {
            self.replay(replica, replayed);
        }
        // The server's head, and what this replica was on, which may wait in the outbox past the
        // journal's base it opened on.
        let heads = [head, on];
        for moved in distinct(&heads) {
            if Some(moved) != known {
                self.moved(replica, moved, false);
            }
        }
        // The join told the head: a load it was waiting on reads again on it.
        self.read_not_yet(peer, Some(block), Moved::Joined);
        if lost {
            let rejoin = self.rejoins;
            return self.rejoin(peer, replica, rejoin);
        }
        self.close_if_asked(replica);
    }

    /// Opens every replica of `module` again after it restarted, on this device's journal, and
    /// joins a live session again so the replica takes the server's journal: this device keeps
    /// only what it heard, which another device's seals never trimmed.
    pub async fn restart(&mut self, (peer, shared): Ctx<'_, H>, module: usize) {
        let restarted: Vec<ReplicaId> = self
            .open
            .iter()
            .filter(|(_, open)| open.module == module)
            .map(|(replica, _)| *replica)
            .collect();
        self.handles.retain(|(from, _), _| *from != module);
        self.contents.retain(|(from, _), _| *from != module);
        self.scopes.retain(|(from, _), _| *from != module);
        self.writers.retain(|(from, _), _| *from != module);
        let mut waiting: HashMap<OpId, Waiting> = HashMap::new();
        for key in self
            .replies
            .keys()
            .filter(|(from, _)| *from == module)
            .copied()
            .collect::<Vec<_>>()
        {
            if let Some(answer) = self.replies.remove(&key) {
                waiting.insert(key.1, answer);
            }
        }
        let mut asked: HashMap<ReplicaId, Vec<(Asked, Option<Waiting>)>> = HashMap::new();
        for key in self
            .asked
            .keys()
            .filter(|(from, _)| *from == module)
            .copied()
            .collect::<Vec<_>>()
        {
            if let Some((replica, request)) = self.asked.remove(&key) {
                asked
                    .entry(replica)
                    .or_default()
                    .push((request, waiting.remove(&key.1)));
            }
        }
        for replica in restarted {
            self.wait_no_more(shared, replica);
            let Some(open) = self.open.get_mut(&replica) else {
                continue;
            };
            let tag = open.tag;
            open.epoch += 1;
            open.publishing = 0;
            open.moved.clear();
            open.drained.clear();
            // Its old module will never report the head it was answered.
            open.reporting = None;
            open.reported_clean(open.journaled_taken);
            let on = open.status.head;
            // In a live session it numbers nothing here before it rejoined.
            let (journal, journal_kept, head, sealed_head) = match open.made_up || open.joining {
                true => match loads_made_up(peer, open.block, on) {
                    Ok(loads) => loads,
                    // Its journal does not open: it ends, given nothing to number, and opens
                    // again as any block does whose journal waits for a key.
                    Err(error) => {
                        H::record(shared, error);
                        open.reopen = true;
                        open.closing = true;
                        open.joining = false;
                        open.withheld = true;
                        (None, false, on, None)
                    }
                },
                // It opens on the server's journal once it rejoined, given nothing before.
                false => journal_for(peer, open.block, None, false, on)
                    .unwrap_or((None, false, on, None)),
            };
            open.resent();
            let kept = kept_commits(peer, open.block);
            let (journal, starts_over) = replayable(journal, tag, head);
            let opening = Opening {
                block: open.block,
                content_type: open.content_type,
                account: open.account,
                client: open.client,
                tag,
                origin: open.origin,
                numbering: open.numbering.clone(),
                kept_on: open.kept_on(),
                kept_submitted: open.submitted_through,
                carried: open.carried(),
                head,
                unanswered: unanswered_on(peer, head),
                session: open.session.clone(),
                // A module restarted offline replays this device's journal, nothing lost.
                journal: journal.map(|journal| be_block_protocol::Journal {
                    lost: false,
                    ..journal
                }),
                starts_over,
                first_run: peer.first_run(),
                journal_kept,
                commits_kept: kept.0,
                refused_commits: kept.1,
                server_head: beside(
                    peer.known_remote_head(open.block),
                    head,
                    self.gone.get(&open.block),
                ),
                sealed_head,
                epoch: open.epoch,
                shown: open.shown.told(),
                restart_limit: self.restart_limits.of(open.block),
            };
            let editors: Vec<(EditorId, bool, u64)> = open
                .editors
                .iter()
                .map(|(editor, editable)| {
                    let held = acknowledged(&self.forwarded, open.block, &open.replay, *editor);
                    (*editor, *editable && !open.marked, held)
                })
                .collect();
            let closing = open.closing && !open.joining;
            let asked = asked.remove(&replica).unwrap_or_default();
            // In a live session it is opened again on the server's journal once it rejoined,
            // and only then given its edits: one still on its way to the server when the
            // module stopped would otherwise be made again before the order shows it.
            let rejoins = !open.made_up && !open.joining;
            // Stopped again while a rejoin after its last restart is on its way, it waits for that
            // rejoin as it did, which gives it everything once it is answered.
            open.withheld |= rejoins;
            let withheld = open.withheld;
            if withheld {
                hold_changes(open, &mut waiting);
            }
            let mut none = Vec::new();
            let (replies, pending, replay, departed) = (
                &mut self.replies,
                &mut self.asked,
                match withheld {
                    true => &mut none,
                    false => &mut open.replay,
                },
                &open.departed,
            );
            #[cfg(test)]
            note_opening(&mut self.openings, &opening);
            let Some(handle) = self.modules.call(module, |connection| {
                let handle = Replica::new(connection, opening);
                for &(editor, editable, held) in &editors {
                    handle.attach(connection, editor, editable, held);
                }
                resend(
                    handle,
                    connection,
                    module,
                    replica,
                    replay,
                    departed,
                    asked,
                    &mut waiting,
                    replies,
                    pending,
                );
                if !withheld {
                    for &(editor, ..) in &editors {
                        handle.resent(connection, editor);
                    }
                    handle.all_resent(connection);
                }
                if closing {
                    handle.resource_drop(connection);
                }
                handle
            }) else {
                continue;
            };
            open.handle = handle;
            let past = open.made_up && head != on;
            if !withheld {
                answer_withheld(&mut self.replies, module, open);
            }
            self.handles.insert((module, handle.op()), replica);
            if past {
                self.tell_past(replica, head, on);
            }
            if rejoins {
                let rejoin = self.rejoins;
                self.rejoin(peer, replica, rejoin);
            }
        }
    }

    /// Takes a status the replica's module reported.
    async fn take_status(
        &mut self,
        (peer, shared): Ctx<'_, H>,
        replica: ReplicaId,
        status: Status,
    ) -> bool {
        let Some(open) = self.open.get_mut(&replica) else {
            return false;
        };
        let (block, content_type) = (open.block, open.content_type);
        // Made before the replica was opened again: it says nothing of this opening.
        if status.epoch != open.epoch {
            return false;
        }
        if open.reporting.is_some() && open.status.head != status.head {
            open.reporting = None;
        }
        // What its head holds of the local edits sent it is not given again: every one it took
        // once it is clean, and before that what its seals held (`Status::sealed_taken`). A
        // status the module made before it took the edits sent since covers none of those.
        if status.head.is_some() {
            open.reported_clean(status.sealed_taken);
        }
        open.journaled_taken = status.journaled_taken;
        let misread = |status: &Status| status.unreadable.is_some() || status.misread.is_some();
        let became_misread = misread(&status) && !misread(&open.status);
        if status.unreadable.is_some()
            && !open.closing
            && (std::mem::take(&mut open.keyed)
                || (open.newer.take()).is_some_and(|newer| Some(newer) != status.head))
        {
            self.reopen(block);
            return true;
        }
        open.status = status.clone();
        // It loaded, or never will: from here its module says what it holds.
        if !open.joining && (status.undo.is_some() || status.unreadable.is_some()) {
            open.leaving = false;
        }
        // A block this device holds as its own is reset when it does not open for damage. One that
        // opens never is: the rest of it reads, and what is damaged is written over as it is set.
        // What a newer build wrote stays: the devices share it, and the person is told this one
        // needs an update.
        //
        // A commit gone for good says nothing of the content's format: the block is no more reset
        // for it than for a lost connection. It opens again on its head while that is another
        // commit, and stays unreadable otherwise.
        let unhad = status.unreadable.is_some() && status.misread.is_none();
        let gone = (self.gone.get(&block).copied()).filter(|_| unhad);
        if became_misread && unhad {
            if gone.is_some() && opens_past(peer, block, gone).is_some() {
                self.not_yet.remove(&block);
                self.reopen(block);
                return true;
            }
        } else if became_misread
            && H::owned(shared, block)
            && let Some(kind) = types::kind_of(content_type)
        {
            if status.misread == Some(Misread::Newer) {
                H::newer_notice();
            } else if status.unreadable.is_some() && !kind.frozen {
                match reset::<H>(peer, block, &kind, status.head).await {
                    // It opens on the head another device left, or on that without a journal that
                    // needs the commit that does not open.
                    Ok(false) => {
                        self.gone.extend(status.head.map(|head| (block, head)));
                        self.reopen(block);
                        return true;
                    }
                    Ok(true) => {
                        if let Some(open) = self.open.get_mut(&replica) {
                            open.reopen = true;
                            open.closing = true;
                        }
                        self.drop_replica(replica);
                        return true;
                    }
                    Err(error) => H::record(shared, error),
                }
            }
        }
        self.seal_flushed(replica);
        self.leave_refused((peer, shared), replica);
        let behind = (status.head).is_some_and(|head| peer.superseded(block, head));
        H::status(shared, block, &status, behind);
        self.counted((peer, shared));
        true
    }

    /// Counts `block` as opened as often as it may be for `commit` before a join answers.
    #[cfg(test)]
    pub(crate) fn opened_enough(&mut self, block: Uuid, commit: CommitId) {
        let retried = Retried {
            commit,
            tries: NOT_YET_OPENINGS,
            joined: false,
        };
        self.retried.insert(block, retried);
    }

    /// Takes `status` as the block's replica reporting it with this opening's epoch, as a
    /// module that made it earlier would.
    #[cfg(test)]
    pub(crate) async fn report(&mut self, ctx: Ctx<'_, H>, block: Uuid, status: Status) {
        let Some((replica, open)) = self.replica_of(block) else {
            return;
        };
        let status = Status {
            epoch: open.epoch,
            ..status
        };
        self.take_status(ctx, replica, status).await;
    }

    async fn heard_from(&mut self, ctx: Ctx<'_, H>, module: usize, heard: Heard) -> bool {
        match heard {
            Heard::Hello(types) => {
                self.modules.hello(module, types).await;
                H::wake();
                false
            }
            Heard::Canceled { op } => {
                // A writer dropped before it finished: its task ends with its feed, letting go
                // of what it wrote.
                self.writers.remove(&(module, op));
                self.refuse(module, op);
                false
            }
            Heard::Completed { op, outcome } => self.completed(ctx, module, op, outcome).await,
            Heard::Call {
                op,
                parent: Some(parent),
                call,
            } if self.scopes.contains_key(&(module, parent)) => {
                let Some(scope) = self.scopes.get_mut(&(module, parent)) else {
                    return false;
                };
                let under = self
                    .modules
                    .call(module, |connection| scope.take(connection, op, call));
                match under {
                    Some(types::Under::Read(read)) => {
                        let (peer, generation, io) = (
                            Arc::clone(ctx.0),
                            self.modules.generation(module),
                            self.io.clone(),
                        );
                        H::spawn(async move {
                            let result = read.read(&peer).await;
                            let _ = io.send(Io::Read {
                                module,
                                generation,
                                request: parent,
                                read: Box::new(read),
                                result,
                            });
                            H::wake();
                        });
                    }
                    // Its scopes hold no block, so nothing reaches past what they were handed.
                    Some(types::Under::Check(read)) => {
                        self.modules
                            .call(module, |connection| read.refuse(connection));
                    }
                    Some(types::Under::Error(message)) => {
                        H::report(ctx.1, format!("a type module: {message}"));
                    }
                    Some(types::Under::Answered) | None => {}
                }
                false
            }
            Heard::Call {
                op,
                parent: Some(parent),
                call,
            } if self.writers.contains_key(&(module, parent)) => {
                self.feed_writer(module, parent, op, call);
                false
            }
            Heard::Call { op, parent, call } => {
                let replica = parent
                    .and_then(|parent| self.handles.get(&(module, parent)).copied())
                    .filter(|replica| self.open.contains_key(replica));
                match replica {
                    Some(replica) => self.act(ctx, module, replica, call).await,
                    None => {
                        if let Call::Error { message, .. } = call {
                            H::report(ctx.1, format!("a type module: {message}"));
                        }
                        self.refuse(module, op);
                        false
                    }
                }
            }
        }
    }

    /// A call on a part writer (`writers`), handed to its task in order; anything else made
    /// under a writer is refused. A writer whose replica ended takes nothing more, nor one
    /// written to past `UNSEALED_WRITES` without waiting for its writes: its task ends with
    /// what it was fed, and every later call on it is refused.
    fn feed_writer(&mut self, module: usize, writer: OpId, op: OpId, call: Call) {
        use std::sync::atomic::Ordering::SeqCst;
        let fed = match self.writers.get(&(module, writer)) {
            Some(writing) if self.open.contains_key(&writing.replica) => match call {
                Call::PartWriterWrite { bytes, reply, .. } => {
                    let unsealed = writing.unsealed.load(SeqCst);
                    (unsealed == 0 || unsealed + bytes.len() <= UNSEALED_WRITES) && {
                        writing.unsealed.fetch_add(bytes.len(), SeqCst);
                        writing.feed.send(Feed::Write(bytes, reply)).is_ok()
                    }
                }
                Call::PartWriterFinish { reply, .. } => {
                    let fed = writing.feed.send(Feed::Finish(reply)).is_ok();
                    self.writers.remove(&(module, writer));
                    fed
                }
                _ => false,
            },
            _ => false,
        };
        if !fed {
            self.writers.remove(&(module, writer));
            self.refuse(module, op);
        }
    }

    fn refuse(&mut self, module: usize, op: OpId) {
        self.modules.call(module, |connection| {
            connection.complete(op, Outcome::Err(OpError::Canceled));
        });
    }

    /// Keeps, before its asker hears, what the part of a move asked as `op` came to: a replica
    /// opened again has lost the step, and would refuse the part, or make it otherwise, while the
    /// move's other container went on from the answer. So is a replacement that was not made, or may
    /// not have been: given again, it would be made after all, over what was typed since.
    async fn keep_what_came_of(
        &mut self,
        peer: &Peer<H::Store>,
        module: usize,
        op: OpId,
        (answer, outcome): (Waiting, Outcome),
    ) -> Option<(Waiting, Outcome)> {
        let open = self.open.values_mut().find_map(|open| {
            if open.module != module {
                return None;
            }
            let (replayed, seq) = open.replay.iter_mut().find_map(|replayed| match replayed {
                Replayed::Change {
                    op: Some(at), seq, ..
                } if *at == op => {
                    let seq = *seq;
                    Some((replayed, seq))
                }
                _ => None,
            })?;
            let Replayed::Change { change, .. } = replayed else {
                return None;
            };
            let answered = match &outcome {
                Outcome::Ok(bytes) => be_wasm_schema::decode(bytes).ok(),
                Outcome::Err(_) => None,
            };
            match (change, answered) {
                (Change::Move { made, .. }, Some(Changed::Moved(operations))) => {
                    *made = Some(operations);
                }
                // What stands in its place does nothing, and keeps the count of what is given.
                (change, answered)
                    if is_replacement(change) && !matches!(answered, Some(Changed::Made)) =>
                {
                    *replayed = Replayed::Message {
                        from: Endpoint::Editor(HOST_EDITOR),
                        bytes: Vec::new(),
                        at: 0,
                        held: None,
                        seq,
                    };
                }
                _ => return None,
            }
            // Written over the request kept meanwhile.
            if let Some(kept) = &mut open.kept_seqs {
                kept.remove(&seq);
            }
            Some(open)
        });
        let Some(open) = open else {
            return Some((answer, outcome));
        };
        open.told_once_kept.push((answer, outcome));
        // One that fails is tried again at the next pass (`keep_edits`).
        open.edits_changed = open.keep(peer).await.is_err();
        None
    }

    async fn completed(
        &mut self,
        (peer, shared): Ctx<'_, H>,
        module: usize,
        op: OpId,
        outcome: Outcome,
    ) -> bool {
        // A seal asked of it ended: one a flush left owing may be asked again now
        // (`seal_flushed`), as no status need follow an ask that sealed nothing.
        if let Some((replica, Asked::Seal(_))) = self.asked.remove(&(module, op)) {
            self.seal_flushed(replica);
        }
        if let Some(answer) = self.replies.remove(&(module, op)) {
            let told = self
                .keep_what_came_of(peer, module, op, (answer, outcome))
                .await;
            let Some((answer, outcome)) = told else {
                return false;
            };
            // Its asker takes the scope back, unless it stopped waiting.
            if answer.send(outcome).is_err() {
                self.scopes.remove(&(module, op));
            }
            return false;
        }
        self.scopes.remove(&(module, op));
        if let Some((replica, ticket)) = self.contents.remove(&(module, op)) {
            let (Some(open), Ok(Some(bytes))) = (self.open.get(&replica), ticket.decode(outcome))
            else {
                return false;
            };
            H::content(shared, open.block, open.content_type, bytes);
            return true;
        }
        let Some(replica) = self.handles.remove(&(module, op)) else {
            return false;
        };
        let Some(mut open) = self.open.remove(&replica) else {
            return false;
        };
        // What opens after it holds the local edits the order holds, as a reopen counts them
        // (`Open::reported_clean`).
        let held = open.journaled_taken.max(open.status.sealed_taken);
        let sent = open.sent;
        // Kept on the device only as far as nothing holds them: none, once it ended clean.
        open.reported_clean(held);
        if open.discarded {
            // Its editors do not send again what was discarded, and the last of what it saved was
            // dropped: what opens after it is edited on.
            peer.replica_gone(open.block);
            H::set_marked(shared, open.block, peer.discarded(open.block));
        } else if open.keep(peer).await.is_err() {
            // What is kept, whatever opens after it is given again, so it stays counted.
            untaken(&mut self.forwarded, open.block, (sent, held), &open.replay);
        }
        self.asked.retain(|_, (to, _)| *to != replica);
        self.wait_no_more(shared, replica);
        // Its writers end with it (the connection cancels them as its children too).
        self.writers.retain(|_, writing| writing.replica != replica);
        self.blocks.remove(&open.block);
        // Wanted again, or since it was told to close, which it is once however soon its join
        // began (`open_beside`).
        let again = open.reopen || !open.closing;
        // Ended for good, it waits on no load; one opened in its place keeps what it missed.
        if !again {
            self.not_yet.remove(&open.block);
            self.retried.remove(&open.block);
            self.load_retries.remove(&open.block);
            self.gone.remove(&open.block);
            // Let go of, so it holds the peer no longer.
            self.seal_fetches.remove(&open.block);
            self.seals_held.remove(&open.block);
        }
        if !open.joining {
            self.leave(shared, peer, open.block);
        }
        if again {
            let block = open.block;
            self.showing.insert(block, open.shown);
            // The editors it had follow the replica opened in its place, or hear why none did.
            let editors = open
                .editors
                .iter()
                .filter(|(editor, _)| **editor != HOST_EDITOR)
                .map(|(editor, editable)| (*editor, *editable));
            match self
                .open_beside((peer, shared), block, open.content_type, open.reader)
                .await
            {
                // Editors attached to a block that opened no replica (it waits for keys or a
                // connection) hear nothing until one opens.
                Ok(()) => {
                    for (editor, editable) in editors {
                        self.attach(block, editor, editable);
                    }
                }
                Err(reason) => {
                    let failed = be_sdk_type_guest::editor::ToEditor::Failed(reason).encode();
                    for (editor, _) in editors {
                        H::to_editor(shared, block, editor, failed.clone());
                    }
                }
            }
            // What the ended replica held is gone unless one opened in its place (it may wait
            // for keys or a connection, or have failed), and either way it is no longer counted.
            if !self.blocks.contains_key(&block) {
                H::released(shared, block);
            }
            self.counted((peer, shared));
            return true;
        }
        H::released(shared, open.block);
        self.counted((peer, shared));
        true
    }

    fn answer_later(
        &self,
        replica: ReplicaId,
        module: usize,
        task: impl Future<Output = (Answered, Option<CommitId>)> + 'static,
    ) {
        let epoch = self.open.get(&replica).map_or(0, |open| open.epoch);
        let generation = self.modules.generation(module);
        let io = self.io.clone();
        H::spawn(async move {
            let (answer, published) = task.await;
            let _ = io.send(Io::Answer {
                replica,
                module,
                generation,
                epoch,
                answer: Box::new(answer),
                published,
            });
            H::wake();
        });
    }

    /// Answers a `resume-session` with what `task` ends with: at once, or for a merge whose base
    /// its module makes first, once it did (`Io::Resumed`).
    fn resume_later(
        &self,
        replica: ReplicaId,
        module: usize,
        reply: Reply<Result<Resume, String>>,
        task: impl Future<Output = Result<Resumed, String>> + 'static,
    ) {
        let io = self.io.clone();
        let generation = self.modules.generation(module);
        H::spawn(async move {
            let _ = io.send(Io::Resumed {
                replica,
                module,
                generation,
                reply,
                resumed: Box::new(task.await),
            });
            H::wake();
        });
    }

    fn resumed(
        &mut self,
        (replica, module): (ReplicaId, usize),
        reply: Reply<Result<Resume, String>>,
        resumed: Result<Resumed, String>,
    ) {
        let (making, scope, ours, theirs, unanswered) = match resumed {
            Ok(Resumed::Making {
                making,
                scope,
                ours,
                theirs,
                unanswered,
            }) => (making, scope, ours, theirs, unanswered),
            Ok(Resumed::As(resume)) => {
                let answer = Answered::Resume(reply, Ok(resume));
                return self.answer_later(replica, module, async move { (answer, None) });
            }
            Err(error) => {
                let answer = Answered::Resume(reply, Err(error));
                return self.answer_later(replica, module, async move { (answer, None) });
            }
        };
        let base = making.base;
        let Some((ticket, answered)) = self.ask_later(module, |connection| making.ask(connection))
        else {
            return;
        };
        let asked = (module, ticket.op());
        self.scopes.insert(asked, scope);
        let io = self.io.clone();
        let generation = self.modules.generation(module);
        H::spawn(async move {
            let answer = match answered.await {
                Ok(outcome) => ticket.decode(outcome),
                Err(_) => Err(OpError::Canceled),
            };
            let _ = io.send(Io::MadeBase(Box::new(MadeBase {
                replica,
                generation,
                asked,
                base,
                answer,
                reply,
                ours,
                theirs,
                unanswered,
            })));
            H::wake();
        });
    }

    /// The base of a merge a replica resumes with was made: keeps it, and answers the merge.
    fn made_base(&mut self, peer: &Arc<Peer<H::Store>>, made: MadeBase) {
        let MadeBase {
            replica,
            generation,
            asked,
            base,
            answer,
            reply,
            ours,
            theirs,
            unanswered,
        } = made;
        let scope = self.scopes.remove(&asked).unwrap_or_default();
        if self.modules.generation(asked.0) != generation {
            return;
        }
        let peer = Arc::clone(peer);
        let io = self.io.clone();
        let epoch = self.open.get(&replica).map_or(0, |open| open.epoch);
        self.answer_later(replica, asked.0, async move {
            let resumed = async {
                if let Some(base) = base.keep(&peer, answer, scope).await? {
                    return Ok(Resume::Merge {
                        base: Some(base),
                        ours,
                        theirs,
                        unanswered,
                    });
                }
                if peer.set_uncombined_aside(base.block).await? {
                    let _ = io.send(Io::Uncombined { replica, epoch });
                }
                Ok(Resume::Uncombined { theirs })
            };
            let resumed = resumed
                .await
                .map_err(|error: ClientError| error.to_string());
            (Answered::Resume(reply, resumed), None)
        });
    }

    /// Hands a replica's submission to the block's order (`Peer::submit`), answering the replica
    /// once the server numbered it, or at once when offline or when it fails. The answer says who
    /// sends its edits next:
    ///
    /// - `Held`, `Kept`: no one. The server's order holds them, or this device's own, whose seal
    ///   the outbox takes.
    /// - `NotTaken` (the server refused it for now, or it failed before it was sent): the replica, the
    ///   same submission again, once it hears a seal, its timer fires or the device goes offline.
    /// - `Unanswered` (the connection went before the answer, or before now with the edits sent
    ///   (`Open::submitted_through`), or the block's edits were discarded): the opening the next
    ///   join makes, unless the order it joins holds them.
    /// - None, as its replica opened again since: that opening, which was given its edits.
    ///
    /// One refused as this account may not edit the block is numbered here and answered `Kept`
    /// (`submit_here`).
    ///
    /// One refused for a key this device does not hold yet (a share's grant reached it before the
    /// key, or before the contact that sealed it) is held unanswered and the block taken for
    /// locked, until keys arrive (`unlock`) and the host submits it again: the session is fine, so
    /// nothing would open the replica again to give it again. Keys that arrived while it was
    /// refused submit it again at once.
    #[allow(clippy::too_many_arguments)]
    async fn submit(
        &mut self,
        (peer, shared): Ctx<'_, H>,
        module: usize,
        replica: ReplicaId,
        reply: Reply<be_sdk_type_api::host::Submitted>,
        submission: be_block_session::Submission,
    ) {
        let Some((block, tag, made_up)) = self
            .open
            .get(&replica)
            .map(|open| (open.block, open.tag, open.made_up))
        else {
            return;
        };
        let tag = be_lib_parts::Hash::from_bytes(tag.0);
        let arrivals = peer.arrivals();
        let online = !made_up && peer.is_attached();
        let submitted = be_sdk_type_guest::wire::Submitted::decode(&submission.payload);
        let through = submitted.map_or(0, |submitted| submitted.through);
        let sent_before = self
            .open
            .get(&replica)
            .map_or(0, |open| open.submitted_through);
        if online
            && let Some(open) = self.open.get_mut(&replica)
            && through > open.submitted_through
        {
            open.submitted_through = through;
            open.edits_changed |= through > open.kept_submitted_through;
        }
        let mut kept = Ok(());
        if let Some(open) = self.open.get_mut(&replica)
            && open.owes_keep(through)
        {
            kept = open.keep(peer).await.map(|_| ());
            open.edits_changed &= kept.is_err();
        }
        #[cfg(test)]
        if let Some(stuck) = self.stuck_submit.take() {
            let _ = stuck.send(());
            std::future::pending::<()>().await;
        }
        #[cfg(test)]
        if let Some(failing) = self.failing_submit.take() {
            kept = Err(failing);
        }
        let submitted = match kept {
            Ok(()) => peer.submit(block, tag, submission.clone(), online).await,
            Err(error) => Err(error),
        };
        // It never went: opened again, the replica is not told that it may have.
        if submitted.is_err()
            && let Some(open) = self.open.get_mut(&replica)
            && open.submitted_through != sent_before
        {
            open.submitted_through = sent_before;
            open.edits_changed = true;
        }
        match submitted {
            Ok(be_block_client::peer::Submitted::Server(answer)) => {
                self.relaying += 1;
                let now = self.modules.now();
                if let Some(open) = self.open.get_mut(&replica) {
                    open.submitting += 1;
                    open.note(now, || {
                        format!(
                            "submitted {} (base {}) to the server",
                            submission.id.counter, submission.base
                        )
                    });
                }
                let (shared, io, id) = (Arc::clone(shared), self.io.clone(), submission.id);
                let generation = self.modules.generation(module);
                let epoch = self.open.get(&replica).map_or(0, |open| open.epoch);
                H::spawn(async move {
                    let answered = match answer.await {
                        Ok(()) => Ok(be_sdk_type_api::host::Submitted::Held),
                        Err(error) if denied(&error) => Err(error),
                        Err(error) => {
                            let answered = failed_submission(&error, true);
                            if !unreachable(&error) {
                                H::record_sync(&shared, error);
                            }
                            Ok(answered)
                        }
                    };
                    let _ = io.send(Io::Relayed);
                    let _ = io.send(match answered {
                        Ok(answered) => Io::Answer {
                            replica,
                            module,
                            generation,
                            epoch,
                            answer: Box::new(Answered::Submit(reply, answered, id)),
                            published: None,
                        },
                        Err(_) => Io::Denied(Refused {
                            replica,
                            block,
                            module,
                            generation,
                            epoch,
                            reply,
                            submission,
                        }),
                    });
                    H::wake();
                });
            }
            // Numbered in this device's own order: the replica hears it at once.
            Ok(be_block_client::peer::Submitted::Offline(entry)) => {
                self.replay(
                    replica,
                    Replayed::Sequenced {
                        entries: vec![entry],
                    },
                );
                self.modules.call(module, |connection| {
                    reply.send(connection, &be_sdk_type_api::host::Submitted::Kept)
                });
            }
            Err(error) if online && denied(&error) => {
                let Some(epoch) = self.open.get(&replica).map(|open| open.epoch) else {
                    return;
                };
                let generation = self.modules.generation(module);
                let refused = Refused {
                    replica,
                    block,
                    module,
                    generation,
                    epoch,
                    reply,
                    submission,
                };
                Box::pin(self.submit_here((peer, shared), refused)).await;
            }
            Err(ClientError::Locked(_)) => {
                let Some(epoch) = self.open.get(&replica).map(|open| open.epoch) else {
                    return;
                };
                self.key_awaited(block);
                self.refused.push(Refused {
                    replica,
                    block,
                    module,
                    generation: self.modules.generation(module),
                    epoch,
                    reply,
                    submission,
                });
                match peer.arrivals() == arrivals {
                    true => self.lock(shared, block),
                    // Keys arrived while it was refused, after `unlock` ran: it goes again.
                    false => {
                        Box::pin(self.resubmit((peer, shared))).await;
                        self.keys_came(shared);
                    }
                }
            }
            Err(error) => {
                let unsent = failed_submission(&error, false);
                if !unreachable(&error) {
                    H::record_sync(shared, error);
                }
                self.modules
                    .call(module, |connection| reply.send(connection, &unsent));
            }
        }
    }

    /// Numbers in this device's own order what the server refuses as this account may not edit
    /// the block, as it numbers what is typed offline: its replica goes on in a made-up session
    /// and seals it, the drain sets that seal aside among the unsent edits, and the replica joins
    /// again on the server's order (`created`).
    async fn submit_here(&mut self, (peer, shared): Ctx<'_, H>, refused: Refused) {
        let Refused {
            replica,
            block,
            module,
            generation,
            epoch,
            reply,
            submission,
        } = refused;
        if self.modules.generation(module) != generation {
            return;
        }
        let Some(open) = self
            .open
            .get_mut(&replica)
            .filter(|open| open.epoch == epoch)
        else {
            return;
        };
        // The server's word is that its order lacks it (`Open::submitted_through`).
        if let Some(submitted) = be_sdk_type_guest::wire::Submitted::decode(&submission.payload) {
            let before = submitted.first.saturating_sub(1);
            open.submitted_through = open.submitted_through.min(before);
            open.edits_changed = true;
        }
        let joining = open.joining;
        if !open.made_up {
            self.make_up_session(replica);
            // A join on its way has the seal made first (`rejoined`).
            if !joining {
                self.leave(shared, peer, block);
                self.uncreated.insert(block);
            }
        }
        self.submit((peer, shared), module, replica, reply, submission)
            .await;
        self.seal_later(block, false);
    }

    /// Submits again what was refused for a missing key (`Refused`), once keys arrived. One
    /// whose replica opened again since is let go unanswered, as that opening gave its edits
    /// again; one whose replica or module is gone is dropped with it.
    async fn resubmit(&mut self, ctx: Ctx<'_, H>) {
        for refused in std::mem::take(&mut self.refused) {
            if self.modules.generation(refused.module) != refused.generation {
                continue;
            }
            // One whose replica opened again is dropped: the reopening gave its edits again, and
            // the dropped reply answers `Unanswered`, which the reopened replica ignores as from
            // an earlier opening (its epoch).
            if self.open.get(&refused.replica).map(|open| open.epoch) == Some(refused.epoch) {
                self.submit(
                    ctx,
                    refused.module,
                    refused.replica,
                    refused.reply,
                    refused.submission,
                )
                .await;
            }
        }
    }

    async fn act(
        &mut self,
        (peer, shared): Ctx<'_, H>,
        module: usize,
        replica: ReplicaId,
        call: Call,
    ) -> bool {
        let Some((block, content_type, tag, made_up, joining, reach)) =
            self.open.get(&replica).map(|open| {
                (
                    open.block,
                    open.content_type,
                    be_lib_parts::Hash::from_bytes(open.tag.0),
                    open.made_up,
                    open.joining,
                    Arc::clone(&open.reach),
                )
            })
        else {
            return false;
        };
        match call {
            Call::Clock { .. } | Call::SleepUntil { .. } | Call::InStepAt { .. } => false,
            Call::Send { to, bytes, .. } => {
                match to {
                    // Only to an editor attached now: one attached for its kept edits alone
                    // (`Open::departed`), or detached since the replica wrote, takes nothing.
                    Recipients::One(Endpoint::Editor(editor))
                        if editor == HOST_EDITOR
                            || self
                                .open
                                .get(&replica)
                                .is_some_and(|open| open.editors.contains_key(&editor)) =>
                    {
                        H::to_editor(shared, block, editor, bytes)
                    }
                    Recipients::One(Endpoint::Editor(_)) => false,
                    Recipients::One(Endpoint::Host) => false,
                    _ if made_up => false,
                    Recipients::One(Endpoint::Peer(client)) => {
                        self.relay_held((peer, shared), replica, block, Some(client), bytes)
                            .await;
                        false
                    }
                    Recipients::Peers => {
                        self.relay_held((peer, shared), replica, block, None, bytes)
                            .await;
                        false
                    }
                }
            }
            #[cfg(test)]
            call if self.holding_calls.is_some_and(|(which, count)| {
                count > 0
                    && match which {
                        HeldCall::Submit => matches!(call, Call::Submit { .. }),
                        HeldCall::Publish => matches!(call, Call::Publish { .. }),
                    }
            }) =>
            {
                if let Some((_, count)) = &mut self.holding_calls {
                    *count -= 1;
                }
                self.held_calls.push((module, replica, call));
                false
            }
            Call::Submit {
                reply,
                epoch,
                submission,
            } => {
                // Operations made by the replica before this opening, and heard only after it:
                // the opening gave its edits again (`reopen_joined`, `restart`), so this one
                // submits them, under its own counters. Sent as well, they would land twice. Its
                // dropped reply answers an earlier epoch, which the replica passes over. Its
                // other entries go: no opening makes them again, as a stash kept in history
                // (`Entry::Keep`) after a replacement from elsewhere dropped its edits.
                if self
                    .open
                    .get(&replica)
                    .is_some_and(|open| open.epoch != epoch)
                    && be_sdk_type_guest::wire::Submitted::decode(&submission.payload).is_some_and(
                        |submitted| {
                            matches!(
                                submitted.entry,
                                be_sdk_type_guest::wire::Entry::Operation(_)
                            )
                        },
                    )
                {
                    return false;
                }
                let submission = be_block_session::Submission {
                    id: be_block_session::OpId {
                        origin: submission.origin,
                        counter: submission.counter,
                    },
                    base: submission.base,
                    barrier: submission.barrier,
                    payload: submission.payload,
                };
                self.submit((peer, shared), module, replica, reply, submission)
                    .await;
                false
            }
            Call::KeepCarried {
                epoch,
                positions,
                carried,
                ..
            } => {
                // The positions with what the edits are on them, never one without the other.
                // The opening after this one carries what it holds itself.
                if let Some(open) = self.open.get_mut(&replica)
                    && open.epoch == epoch
                {
                    open.run_kept &= open.positions == positions;
                    open.positions = positions;
                    open.carried = carried
                        .into_iter()
                        .map(|carried| be_block_client::KeptCarried {
                            through: carried.through,
                            operation: carried.operation,
                        })
                        .collect();
                    open.edits_changed = true;
                }
                false
            }
            Call::RebaseJournal { epoch, journal, .. } => {
                // Asked by an earlier opening, whose numbers may be of another order than this
                // one's: this one asks again if it still has to. Or of a block that was discarded,
                // whose journal went with it.
                if self
                    .open
                    .get(&replica)
                    .is_some_and(|open| open.epoch != epoch || open.discarded)
                {
                    return false;
                }
                // A base must never name a part without its objects: the server would let them
                // go. Not rebased, the journal stays where it was until the next seal.
                let run = journal.run;
                let base = match journal_base(peer, journal) {
                    Ok(base) => base,
                    Err(error) => {
                        let shared = Arc::clone(shared);
                        H::spawn(async move { H::record(&shared, error) });
                        return false;
                    }
                };
                if let Err(error) = peer.rebase_journal(block, tag, run, base.clone()).await {
                    if !unreachable(&error) {
                        H::record(shared, error);
                    }
                    return false;
                }
                // The server's journal takes it from the lease holder alone, which it checks
                // itself; one the module made in a session the host made up (offline, or while
                // joining) is kept on this device only.
                if !made_up && peer.is_attached() {
                    let peer = Arc::clone(peer);
                    let trimmed = async move {
                        // Refused, it leaves the journal to the next seal.
                        peer.trim_journal(block, tag, run, base).await?;
                        Ok(())
                    };
                    self.relay(shared, Ok(trimmed));
                }
                false
            }
            Call::Rejoin { epoch, .. } => {
                // One asked by an earlier opening was answered by the one after it.
                if self
                    .open
                    .get(&replica)
                    .is_some_and(|open| open.epoch == epoch)
                {
                    self.rejoin_block((peer, shared), block);
                }
                false
            }
            Call::Load {
                reply,
                commit,
                first_part,
            } => {
                // The head this device knows as it loads, which the wait for a missing object
                // waits to move on from; and whether this commit's missing object opened the
                // replica again already and a join has answered since (or it opened as many
                // times as it may), which makes it unreadable now.
                let known = peer.known_remote_head(block);
                let tried = self
                    .retried
                    .get(&block)
                    .filter(|retried| retried.commit == commit);
                let given_up = tried.is_some_and(|retried| {
                    !joining || retried.joined || retried.tries >= NOT_YET_OPENINGS
                });
                let answered =
                    peer.is_local() || !made_up || tried.is_some_and(|retried| retried.joined);
                let tried = tried.is_some() || self.load_retries.contains_key(&block);
                let peer = Arc::clone(peer);
                let io = self.io.clone();
                #[cfg(test)]
                let mut loads_held = self.loads_held.subscribe();
                #[cfg(test)]
                let failing = self.failing_loads;
                self.answer_later(replica, module, async move {
                    #[cfg(test)]
                    let _ = loads_held.wait_for(|held| !*held).await;
                    let arrivals = peer.arrivals();
                    let read = async {
                        let loaded = peer.load_head(block, commit).await?;
                        let read = match first_part {
                            true => peer.load_first_part(&loaded.manifest).await,
                            false => peer.load_manifest(&loaded.manifest).await,
                        };
                        // A replacement's commit, or a stash, is no head of the block.
                        let head = loaded.sealed_through.is_some()
                            || loaded.kind == be_block_commit::CommitKind::Merge
                            || peer.is_known_head(block, commit);
                        if read.is_ok() && !first_part && head {
                            peer.read_whole(block, commit);
                        }
                        read
                    }
                    .await;
                    #[cfg(test)]
                    let read = failing.map_or(read, |failing| Err(failing()));
                    if let Err(ClientError::Locked(_)) = &read {
                        let _ = io.send(Io::Locked { replica, arrivals });
                    }
                    // What is not to be had now is no fault of the content: the replica waits
                    // and opens again, rather than be called unreadable (and, held, reset).
                    // A locked read has its own way back (`Io::Locked`, `unlock`).
                    let result = read.map(be_sdk_type_api::Loaded::of).map_err(|error| {
                        let why = error.to_string();
                        let failed = match error {
                            ClientError::MissingObject(_) if given_up => {
                                let _ = io.send(Io::Gone {
                                    replica,
                                    commit,
                                    answered,
                                });
                                return match answered {
                                    true => LoadError::Gone(why),
                                    false => LoadError::Unhad(why),
                                };
                            }
                            ClientError::MissingObject(_) => None,
                            ClientError::Locked(_) => return LoadError::Unhad(why),
                            error => match error.misread() {
                                Some(misread) => return LoadError::Unreadable { why, misread },
                                None => Some(error),
                            },
                        };
                        let _ = io.send(Io::NotYet {
                            replica,
                            commit,
                            head: known,
                            failed,
                        });
                        LoadError::NotYet(why)
                    });
                    if tried && result.is_ok() {
                        let _ = io.send(Io::Retried { replica, commit });
                    }
                    if let Ok(loaded) = &result {
                        reach
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .hand(loaded.parts.iter().map(|part| part.part.into()));
                    }
                    (Answered::Load(reply, result), None)
                });
                false
            }
            Call::ReadPart { reply, part, range } => {
                self.reading_parts += 1;
                let peer = Arc::clone(peer);
                let io = self.io.clone();
                self.answer_later(replica, module, async move {
                    let arrivals = peer.arrivals();
                    let part = part.into();
                    let read = match reach::reaches(&reach, &peer, block, part).await {
                        Ok(true) => Some(peer.read_part(part, range.offset, range.length).await),
                        Ok(false) => None,
                        Err(error) => Some(Err(error)),
                    };
                    if let Some(Err(ClientError::Locked(_))) = &read {
                        let _ = io.send(Io::Locked { replica, arrivals });
                    }
                    let result = match read {
                        Some(read) => read.map_err(|error| error.to_string()),
                        None => Err(OUTSIDE_REACH.to_owned()),
                    };
                    (Answered::ReadPart(reply, result), None)
                });
                false
            }
            Call::Append {
                reply,
                bytes,
                along,
            } => {
                let peer = Arc::clone(peer);
                let app = self.modules.name(module).to_owned();
                let io = self.io.clone();
                self.answer_later(replica, module, async move {
                    let appended = match peer.append(block, &app, &bytes, along).await {
                        Ok(be_block_client::Appended::Logged { id, seq, arrival }) => {
                            // A server tells the log's followers of it, this device among them
                            // (`Event::Appended`); a local account has none to.
                            if peer.is_local()
                                && let Ok(read) = peer.read_log(block, seq, 1).await
                            {
                                let items = log_items(&peer, block, &app, read.entries).await;
                                let _ = io.send(Io::logged(&peer, block, items));
                            }
                            Ok(be_sdk_type_api::host::Appended {
                                id,
                                place: Some(be_sdk_type_api::host::LogPlace { seq, arrival }),
                            })
                        }
                        Ok(be_block_client::Appended::Kept { id }) => {
                            Ok(be_sdk_type_api::host::Appended { id, place: None })
                        }
                        Ok(be_block_client::Appended::Refused { id, why, .. }) => {
                            Err(be_sdk_type_api::host::NotAppended { id: Some(id), why })
                        }
                        Err(error) => Err(be_sdk_type_api::host::NotAppended {
                            id: None,
                            why: error.to_string(),
                        }),
                    };
                    (Answered::Append(reply, appended), None)
                });
                false
            }
            Call::LetGoRefused { id, .. } => {
                // One the device could not let go of shows again when the block opens again.
                let _ = peer.let_go_refused(block, id);
                false
            }
            Call::ReadLog { reply, from, limit } => {
                let peer = Arc::clone(peer);
                let app = self.modules.name(module).to_owned();
                let (io, shared) = (self.io.clone(), Arc::clone(shared));
                self.answer_later(replica, module, async move {
                    // The newest as this device kept them at once, then what is past them, as
                    // what is appended later comes; from before them where it kept fewer than
                    // asked for or no key it holds opens one.
                    let kept = match from {
                        Some(_) => None,
                        None => peer.kept_log_tail(block, limit),
                    };
                    let is_kept = kept.is_some();
                    let read = match kept {
                        Some(kept) => Ok(kept),
                        None => read_log(&peer, block, from, limit).await,
                    };
                    let (size, items) = match read {
                        Ok(read) => {
                            let items = log_items(&peer, block, &app, read.entries).await;
                            (Some(read.head.size), items)
                        }
                        // Its editors hear what it holds as it can be read (`follow_log`).
                        Err(error) if from.is_none() => {
                            let again = read_again::<H>(&peer, &shared, block, error);
                            let _ = io.send(Io::Followed { block, again });
                            (None, Vec::new())
                        }
                        Err(error) => {
                            return (Answered::ReadLog(reply, Err(error.to_string())), None);
                        }
                    };
                    let (start, end) = size
                        .and_then(|size| places(size, &items))
                        .unwrap_or_default();
                    let whole = start == 0 || items.len() as u64 >= u64::from(limit);
                    if from.is_none() && (is_kept || size.is_some_and(|size| end < size)) {
                        H::spawn(follow_log::<H>(
                            Arc::clone(&peer),
                            Arc::clone(&shared),
                            io,
                            block,
                            app,
                            (whole || !is_kept).then_some(end),
                        ));
                    }
                    let read = Ok(be_block_content::LogPage {
                        size,
                        items,
                        kept: peer.kept_entries(block),
                        refused: peer.refused_entries(block),
                    });
                    (Answered::ReadLog(reply, read), None)
                });
                false
            }
            Call::PartWriterNew { resource } => {
                let (feed, fed) = unbounded_channel();
                let unsealed = Arc::default();
                let answer = Answering {
                    io: self.io.clone(),
                    replica,
                    module,
                    generation: self.modules.generation(module),
                    epoch: self.open.get(&replica).map_or(0, |open| open.epoch),
                };
                let locked = {
                    let io = self.io.clone();
                    move |arrivals| {
                        let _ = io.send(Io::Locked { replica, arrivals });
                    }
                };
                H::spawn(write_part(
                    Arc::clone(peer),
                    block,
                    made_up,
                    reach,
                    fed,
                    Arc::clone(&unsealed),
                    move |answered| answer.answer::<H>(answered),
                    locked,
                ));
                self.writers.insert(
                    (module, resource.op()),
                    PartWriting {
                        replica,
                        feed,
                        unsealed,
                    },
                );
                false
            }
            // A writer's methods have the writer as their parent (`feed_writer`).
            Call::PartWriterWrite { .. } | Call::PartWriterFinish { .. } => false,
            Call::Publish {
                reply,
                epoch,
                expected,
                merging,
                content,
                journal,
                numbered,
                counts,
                unanswered,
            } => {
                let Some(open) = self.open.get_mut(&replica) else {
                    return false;
                };
                // Asked in a session the host made up, and heard only after a join opened the
                // replica again: its numbers are none of the server's order, whose journal would
                // start past entries it never numbered, and every replica wait for those. The
                // join went ahead with all that opening's journal held in a commit, and gave this
                // one its other edits again: a merge of its own is all that is dropped, which
                // this one makes. Its reply answers an earlier epoch, as an operation's does
                // (`Submit`).
                if open.made_up_until.is_some_and(|last| epoch <= last) {
                    return false;
                }
                // A base must never name a part without its objects: the server would let them go.
                let (run, through) = (journal.run, journal.sequence);
                let expected = held_under(peer, block, expected, run);
                let listed = |journal: be_sdk_type_api::JournalStart| {
                    Ok::<_, ClientError>((journal.run, journal_base(peer, journal)?))
                };
                let bases = listed(journal)
                    .and_then(|journal| Ok((journal, numbered.map(listed).transpose()?)));
                let seals = counts.then(|| sealed_in(peer, block, made_up, through, run));
                let shared = Arc::clone(shared);
                // Asked by an earlier opening, and heard only after this one: still published,
                // as it holds what that opening sealed, but answered as that opening's, which
                // this one neither waits for nor reports (`answer_publish`). Not counted in
                // `publishing`, it does not hold this opening's own seal back: the two may race,
                // and the loser is rejected and merges, which is safe if wasted, and was so
                // before as well.
                let current = open.epoch == epoch;
                if current {
                    open.publishing += 1;
                }
                let local = made_up || self.keeping || !peer.pending_commits(block).is_empty();
                // The server's journal starts from a seal of its session as the seal wins the
                // head. One made in a session the host made up starts it only where the server
                // numbered every entry it holds (the connection dropped before the holder sealed
                // them): left in the journal, they would be applied again under the head that
                // holds them. Where this device numbered more of what a merge holds, it starts
                // from the commit the merge goes over that holds just the server's.
                let seals_journal = bases.as_ref().ok().and_then(|(journal, numbered)| {
                    let (run, base) = [Some(journal), numbered.as_ref()]
                        .into_iter()
                        .flatten()
                        .find(|(_, base)| !made_up || server_numbered(peer, block, base.sequence))?
                        .clone();
                    Some(be_block_client::SealsJournal {
                        tag,
                        run,
                        commit: base.commit,
                        through: base.sequence,
                        state: base.state,
                        parts: base.parts,
                    })
                });
                // A merge holds the order this opening is in, and commits that wait by
                // themselves. One an earlier opening asked for may be of an order made up here.
                let journaled = match &seals {
                    Some(seals) => bases.is_ok() && !seals.offline,
                    None => current && !made_up,
                };
                let publishing = Arc::new(Publishing::default());
                self.published += 1;
                let publish = self.published;
                self.publishes.insert(
                    publish,
                    Unanswered {
                        replica,
                        module,
                        generation: self.modules.generation(module),
                        epoch,
                        reply,
                        publishing: Arc::clone(&publishing),
                        defined: defined(peer, block),
                    },
                );
                #[cfg(test)]
                let failing = match self.failing_seals.checked_sub(1) {
                    Some(left) => {
                        self.failing_seals = left;
                        true
                    }
                    None => false,
                };
                #[cfg(not(test))]
                let failing = false;
                let peer = Arc::clone(peer);
                let io = self.io.clone();
                H::spawn(async move {
                    let sealed = io.clone();
                    let part = be_lib_parts::written_parts(&content.bytes, &content.parts);
                    let mut write = Write::encoded(
                        content_type,
                        be_lib_parts::written_parts(&content.bytes, &content.parts),
                        expected,
                    )
                    .described(content.references, content.derived)
                    .sealed_through(seals)
                    .unanswered(unanswered)
                    .journaled(journaled)
                    .seals_journal(seals_journal);
                    if let Some(merging) = merging {
                        write = write.merging(merging.base, merging.ours);
                    }
                    let (reached, base) = match bases {
                        Ok(((_, base), _)) => {
                            let reached =
                                reach::reaches_all(&reach, &peer, block, &content.parts).await;
                            (reached, Some(base))
                        }
                        Err(error) => (Err(error), None),
                    };
                    let mut saved = match reached {
                        Ok(true) if failing => Some(Err(ClientError::Locked(block))),
                        Ok(true) => Some(
                            commit::<H>(
                                &peer,
                                block,
                                write,
                                &part,
                                local,
                                &publishing,
                                move || {
                                    let _ = sealed.send(Io::Sealed);
                                },
                            )
                            .await,
                        ),
                        Ok(false) => None,
                        Err(error) => Some(Err(error)),
                    };
                    // A commit names the parts it reuses now, so their writers' pins can go.
                    if let Some(Ok(saved)) = &saved
                        && saved.published().is_some()
                    {
                        reach
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .named(reach::reused(&content.parts));
                    }
                    let base = |head| be_block_protocol::JournalBase {
                        commit: Some(head),
                        ..base.clone().expect("a commit is saved with its base")
                    };
                    // With nothing to commit, the server's journal is trimmed with no new commit,
                    // and one it does not take leaves the seal unmade, as a commit's does: rejected
                    // for the head the server has, which the replica merges with if it is another.
                    if let Some(Ok(Saved::Unchanged(head))) = saved
                        && !made_up
                        && !peer.pending_commits(block).contains(&head)
                    {
                        match peer.trim_journal(block, tag, run, base(head)).await {
                            Ok(true) => {}
                            Ok(false) => {
                                let head = peer.known_remote_head(block);
                                saved = Some(Ok(Saved::Rejected { head }));
                            }
                            Err(error) if unreachable(&error) => {}
                            Err(error) => saved = Some(Err(error)),
                        }
                    }
                    if let Some(Ok(
                        Saved::Published(head) | Saved::Kept(head) | Saved::Unchanged(head),
                    )) = saved
                    {
                        match peer.rebase_journal(block, tag, run, base(head)).await {
                            Err(error) if !unreachable(&error) => H::record(&shared, error),
                            _ => {}
                        }
                    }
                    let kept = publishing
                        .kept()
                        .is_some_and(|commit| peer.pending_commits(block).contains(&commit));
                    let (result, published) = match saved {
                        None => (Err(OUTSIDE_REACH.to_owned()), None),
                        Some(Ok(Saved::Published(head))) => {
                            (Ok(PublishOutcome::Published(head)), Some(head))
                        }
                        // Kept in the outbox, or nothing to seal on a head that waits there.
                        Some(Ok(Saved::Kept(head) | Saved::Unchanged(head)))
                            if peer.pending_commits(block).contains(&head) =>
                        {
                            (Ok(PublishOutcome::Kept(head)), None)
                        }
                        // Kept, and a drain has sent it since; or nothing to seal.
                        Some(Ok(Saved::Kept(head) | Saved::Unchanged(head))) => {
                            (Ok(PublishOutcome::Published(head)), None)
                        }
                        Some(Ok(Saved::Rejected { head })) => {
                            (Ok(PublishOutcome::Rejected(head)), None)
                        }
                        // Nothing was kept of it (`Peer::take_back_refused`).
                        Some(Err(ClientError::Refused(code, why)))
                            if !kept && peer.never_taken(code) =>
                        {
                            eprintln!("be-host: the server does not take {block} as it is: {why}");
                            H::not_taken(&peer, &shared, block, code);
                            (Ok(PublishOutcome::Refused), None)
                        }
                        Some(Err(error)) => (Err(error.to_string()), None),
                    };
                    let _ = io.send(Io::Published {
                        publish,
                        result,
                        published,
                        kept,
                    });
                    H::wake();
                });
                false
            }
            Call::Stash {
                reply,
                parent,
                content,
                before_restoring,
                sealed_through,
                run,
                unanswered,
            } => {
                if let Some(open) = self.open.get_mut(&replica) {
                    open.publishing += 1;
                }
                let sealed =
                    sealed_through.map(|through| sealed_in(peer, block, made_up, through, run));
                let parent = held_under(peer, block, parent, run);
                let peer = Arc::clone(peer);
                self.answer_later(replica, module, async move {
                    let stashed =
                        match reach::reaches_all(&reach, &peer, block, &content.parts).await {
                            Ok(true) => {
                                let mut write = Write::encoded(
                                    content_type,
                                    be_lib_parts::written_parts(&content.bytes, &content.parts),
                                    parent,
                                )
                                .described(content.references, content.derived)
                                .sealed_through(sealed)
                                .unanswered(unanswered);
                                if before_restoring {
                                    write = write.bookmark("Before restoring");
                                }
                                peer.stash(block, write)
                                    .await
                                    .map_err(|error| error.to_string())
                            }
                            Ok(false) => Err(OUTSIDE_REACH.to_owned()),
                            Err(error) => Err(error.to_string()),
                        };
                    (Answered::Stash(reply, stashed), None)
                });
                false
            }
            Call::ResumeSession {
                reply,
                local,
                on,
                replaced,
                sealed,
                run,
                remote: named,
            } => {
                let peer = Arc::clone(peer);
                let kind = crate::modules::kind_of(content_type);
                let io = self.io.clone();
                let epoch = self.open.get(&replica).map_or(0, |open| open.epoch);
                self.resume_later(replica, module, reply, async move {
                    let uncombined = async |theirs| {
                        if peer.set_uncombined_aside(block).await? {
                            let _ = io.send(Io::Uncombined { replica, epoch });
                        }
                        Ok(Resumed::As(Resume::Uncombined { theirs }))
                    };
                    let resumed = async {
                        // Commits this device kept that the server has yet to take (a definition
                        // the worker wrote beside the replica) go on top of the server's head:
                        // the replica reconciles with them, as it opens on them, or it would
                        // seal beside them and the server would refuse one side.
                        let remote = match peer.is_attached() && !joining {
                            _ if named.is_some() => named,
                            true => peer.newest_head(block).await?,
                            false => match known_head_of(&peer, block) {
                                Some(head) => Some(head),
                                None => peer.remote_head(block).await?,
                            },
                        };
                        let first_part = kind.as_ref().is_some_and(|kind| kind.first_part);
                        let order = Order {
                            local,
                            on,
                            replaced,
                            run,
                        };
                        let (resumed, shared) =
                            relates(&peer, block, order, remote, named.is_some(), first_part)
                                .await?;
                        if let Resume::Merge {
                            base,
                            ours,
                            theirs,
                            ref unanswered,
                        } = resumed
                            && let Some((counts, shared)) = shared
                        {
                            let unanswered = unanswered.clone();
                            let base = Base {
                                block,
                                content_type,
                                on: base,
                            };
                            let kind = kind.ok_or(ClientError::Unexpected)?;
                            let sides = (counts, theirs);
                            let found = match base.found(&peer, &kind, tag, sides, &shared).await {
                                Err(ClientError::Contended) => {
                                    return Ok(Resumed::As(Resume::Moved));
                                }
                                found => found?,
                            };
                            return match found {
                                Found::Made(making, scope) => Ok(Resumed::Making {
                                    making,
                                    scope,
                                    ours,
                                    theirs,
                                    unanswered,
                                }),
                                Found::Held(base) => Ok(Resumed::As(Resume::Merge {
                                    base,
                                    ours,
                                    theirs,
                                    unanswered,
                                })),
                                Found::Unknown => uncombined(theirs).await,
                            };
                        }
                        if let Resume::Uncombined { theirs } = resumed {
                            return uncombined(theirs).await;
                        }
                        let resumed = match named {
                            // A seal named is one the replica asks about.
                            Some(_) => Ok(resumed),
                            None => sealed_here(
                                &peer,
                                block,
                                made_up,
                                (local, on, sealed, run),
                                resumed,
                            ),
                        }?;
                        Ok(Resumed::As(resumed))
                    };
                    resumed
                        .await
                        .map_err(|error: ClientError| error.to_string())
                });
                false
            }
            Call::Claim { .. } => {
                if !peer.is_attached() || made_up {
                    return false;
                }
                let claiming = peer.connection().claim(block);
                let io = self.io.clone();
                H::spawn(async move {
                    let claimed = claiming.await;
                    let _ = io.send(Io::Claimed { claimed });
                    H::wake();
                });
                false
            }
            Call::ReportStatus { status, .. } => {
                self.take_status((peer, shared), replica, status).await
            }
            Call::Described { description, .. } => {
                let reader = self.open.get(&replica).is_some_and(|open| open.reader);
                let references = peer.resolve(block, description.references.clone(), &[]);
                H::described(shared, block, references, description);
                if reader {
                    self.ask_content(replica);
                }
                true
            }
            Call::Conflict {
                ours,
                theirs,
                count,
                ..
            } => {
                H::conflict(
                    shared,
                    block,
                    crate::Conflict {
                        ours,
                        theirs,
                        count: count as usize,
                    },
                );
                true
            }
            Call::Error { message, .. } => {
                H::report(shared, format!("{block}: {message}"));
                false
            }
        }
    }

    /// How many open replicas have edits not yet committed, how many owe a seal, and how many
    /// hold edits that are not yet durable: not yet kept on this device, in a journal or in its
    /// kept edits (`refs::OpenEdits`). A kept edit survives a restart, so it is only waiting for
    /// the server and its commit.
    pub fn counts(&self) -> (Vec<Owing>, Vec<Owing>, Vec<Owing>) {
        let now = self.modules.now();
        let unsealed = self
            .open
            .values()
            .filter(|open| open.unsealed())
            .map(|open| Owing::of(open, now))
            .collect();
        let owing = self
            .open
            .values()
            .filter(|open| open.status.owes_seal)
            .map(|open| Owing::of(open, now))
            .collect();
        let undurable = self
            .open
            .values()
            // Not yet kept on this device: neither a journal holds them nor are they written in
            // its kept edits (`keep_edits`, or ahead of a submission), which a crash survives.
            .filter(|open| {
                open.edits_changed
                    && (open.unreported() || (!open.status.clean && !open.status.journaled))
            })
            .map(|open| Owing::of(open, now))
            .chain(
                self.opening
                    .iter()
                    .filter(|(_, opening)| opening.edited)
                    .map(|(block, opening)| Owing::opening(*block, opening, now)),
            )
            .collect();
        (unsealed, owing, undurable)
    }

    /// How many open replicas hold edits this device keeps and has yet to write
    /// (`Peer::write_waiting`), and the server does not hold: a crash now would lose them.
    pub fn unwritten(&self, peer: &Peer<H::Store>) -> usize {
        let edits = self.open.values().filter(|open| {
            let ordered = open.status.journaled && !open.made_up && peer.is_attached();
            open.unreported() || (!open.status.clean && !ordered)
        });
        edits.filter(|open| peer.edits_wait(open.block)).count()
    }

    /// Tells the host how many replicas hold what (`counts`, `unwritten`).
    pub fn counted(&self, (peer, shared): Ctx<'_, H>) {
        let (unsealed, owing, undurable) = self.counts();
        H::counted(shared, unsealed, owing, undurable, || self.unwritten(peer));
    }
}

/// Whether `block`'s replica stays out of its session: the server does not have the block yet
/// (`Peer::uncreated`), or this account may not view it. It joins once that changes (`created`).
fn cannot_join<S: be_block_store::ObjectStore>(peer: &Peer<S>, block: Uuid) -> bool {
    peer.uncreated(block)
        || peer
            .known_summary(block)
            .is_some_and(|summary| !summary.access.can_view())
}

/// Whether this device's journal of `block` holds entries it numbered offline, which the
/// server lacks.
fn numbered_here<S: be_block_store::ObjectStore>(peer: &Peer<S>, block: Uuid) -> bool {
    peer.sealed_journal(block)
        .is_some_and(|journal| journal.entries.iter().any(|entry| entry.received.is_none()))
}

/// How far `head`, which this device holds as a replica opens on it, holds edits the server never
/// answered, by their origin.
fn unanswered_on<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    head: Option<CommitId>,
) -> Vec<(u64, u64)> {
    let held = head.and_then(|head| peer.commits().unanswered(head).ok());
    let held = held.into_iter().flatten();
    held.map(|edits| (edits.origin, edits.through)).collect()
}

/// Where a seal of `block` through `sequence` stands in its order, made in a session the host
/// made up (`made_up`) or in the server's. A made-up session numbers on
/// from the server's order its device kept: a seal of only what the server numbered counts the
/// server's order, and a journal the server answers later is found to reach it (`journal_for`),
/// rather than merged with it as a head holding none of its entries.
pub(crate) fn sealed_in<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    made_up: bool,
    sequence: u64,
    run: be_block_commit::Run,
) -> be_block_commit::SealedThrough {
    let offline = made_up && !server_numbered(peer, block, sequence);
    be_block_commit::SealedThrough {
        run: match offline {
            true => be_block_commit::Run {
                order: peer.own_order(block),
                ..run
            },
            false => run,
        },
        sequence,
        offline,
    }
}

/// The commit a seal or a stash of `run` made on `on` goes on from: where this device heard of `on`
/// and the connection dropped before it was read, nothing tells how it defines the block, so the
/// one this device's journal goes on from. `on` is then a seal past it of that run, which holds
/// nothing but entries of the journal.
fn held_under<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    on: Option<CommitId>,
    run: be_block_commit::Run,
) -> Option<CommitId> {
    let lacks = |commit| matches!(peer.commits().has(commit), Ok(false));
    if peer.is_attached() || !on.is_some_and(lacks) {
        return on;
    }
    let journal = peer
        .sealed_journal(block)
        .filter(|journal| journal.run == run);
    (journal.and_then(|journal| journal.base.commit))
        .filter(|base| !lacks(*base))
        .or(on)
}

/// Whether this device's journal of `block` holds every entry of its order past its base through
/// `through` as the server numbered them, on a base that adds nothing to that order: one the server
/// holds, or a seal of the order itself. A seal through there counts the server's order, though
/// made in a session the host made up.
fn server_numbered<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    through: u64,
) -> bool {
    let Some(journal) = peer.sealed_journal(block) else {
        return false;
    };
    // A seal through before the journal's base reaches none of its entries, and one on a base
    // this device's own order reached counts that order: the server's entry of that number is
    // another one.
    if through < journal.base.sequence || peer.base_numbered_here(block) {
        return false;
    }
    // A base the server lacks (a seal still in the outbox) may hold what its order does not, unless
    // it is itself a seal through there of that order: the entries past it are the server's then.
    let counts = be_block_commit::SealedThrough {
        run: journal.run,
        sequence: journal.base.sequence,
        offline: false,
    };
    let foreign = |base: CommitId| {
        peer.pending_commits(block).contains(&base)
            && (peer.commits().get(base)).map_or(true, |base| base.sealed_through != Some(counts))
    };
    if journal.base.commit.is_some_and(foreign) {
        return false;
    }
    through <= numbered_by_server(&journal)
}

/// Joins `block`'s session, for a replica that shows before it has (`Replicas::open`).
fn joining<S: be_block_store::ObjectStore + 'static>(
    peer: &Arc<Peer<S>>,
    block: Uuid,
    tag: Option<be_lib_parts::Hash>,
) -> Pending<Joined> {
    let peer = Arc::clone(peer);
    Box::pin(async move {
        let tag = tag.ok_or(ClientError::Unexpected)?;
        let (client, session, head, journal) = entered(&peer, block, tag, false).await?;
        Ok((client, session, head, ahead(&peer, block), journal))
    })
}

/// Joins `block`'s session and reads what a replica opens on in it: its head, which its listing
/// tells the next changes of from here on, and its journal, opened. If those cannot be read, no
/// replica takes part, and the connection leaves again: held on, it would keep the session's
/// lease. Not if one took part already (`stays`).
async fn entered<S: be_block_store::ObjectStore + 'static>(
    peer: &Peer<S>,
    block: Uuid,
    tag: be_lib_parts::Hash,
    stays: bool,
) -> Result<
    (
        ClientId,
        SessionState,
        Option<CommitId>,
        Option<ServerJournal>,
    ),
    ClientError,
> {
    // The one that joins: a reconnect's own join is on another.
    let connection = peer.connection();
    let (client, session, journal) = peer.join_session(block, tag).await?;
    let read = async {
        let head = peer.remote_head(block).await?;
        // The head may be a seal of the journal (`journal_for`), which needs the commit here.
        if let Some(head) = head {
            fetched_for_join(peer, head).await?;
        }
        let journal = match journal {
            Some(journal) => Some(journal),
            None => started_from_mirror(peer, block, tag, client, &session, head).await,
        };
        Ok((head, opened(peer, block, journal).await?))
    }
    .await;
    match read {
        Ok((head, journal)) => Ok((client, session, head, journal)),
        Err(error) => {
            if !stays {
                let _ = connection.leave_session(block).await;
            }
            Err(error)
        }
    }
}

/// The commits of `heads`, each once, in their order: a replica is told of each.
fn distinct(heads: &[Option<CommitId>]) -> Vec<CommitId> {
    let mut told = Vec::new();
    for head in heads.iter().flatten() {
        if !told.contains(head) {
            told.push(*head);
        }
    }
    told
}

/// What `block` is defined as (`BlockMetadata::defined`), as this device knows it. What is derived
/// of its content is left out: known while a seal of this device's waits, the metadata is that
/// seal's, which derives another, and defines the same.
fn defined<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
) -> Option<be_block_content::Entries> {
    let known = peer.known_summary(block)?;
    Some(peer.metadata(&known).ok()?.defined)
}

fn known_head_of<S: be_block_store::ObjectStore>(peer: &Peer<S>, block: Uuid) -> Option<CommitId> {
    peer.held_head(block)
        .or_else(|| peer.local_head(block))
        .or_else(|| peer.known_remote_head(block))
        .or_else(|| peer.known_summary(block).and_then(|summary| summary.head))
}

async fn commit<H: Host>(
    peer: &Peer<H::Store>,
    block: Uuid,
    write: Write<'_>,
    part: &be_lib_parts::Part<'_>,
    local: bool,
    publishing: &Publishing,
    sealed: impl FnOnce(),
) -> Result<Saved, ClientError> {
    let (before, on) = (peer.local_head(block), write.expected());
    // A seal that fails (`Contended`, when what it goes on was sealed again at every try) is
    // answered as failed: the replica keeps the edit unsaved and seals again on its retry timer
    // (`seal_failed`).
    let sealed_as = match (peer.seal(block, write).await, on) {
        // A replica closing with edits that were discarded lets go of them, rather than wait on a
        // seal.
        (Err(ClientError::Discarded(_)), Some(on)) => Sealed::Unchanged(on),
        (sealed, _) => sealed?,
    };
    let commit = match sealed_as {
        Sealed::Unchanged(head) => {
            publishing.learn(peer, head, part);
            return Ok(Saved::Unchanged(head));
        }
        Sealed::Sealed(commit) => commit,
    };
    publishing.learn(peer, commit, part);
    publishing.keep(commit);
    sealed();
    if local || !peer.is_attached() {
        return Ok(Saved::Kept(commit));
    }
    let saved = peer.publish_sealed(block, commit).await;
    if !publishing.settle() {
        return Ok(Saved::Kept(commit));
    }
    if peer.take_back_refused(block, commit, &saved)? {
        // One that was not sent goes on a commit set aside, which its replica is leaving
        // (`leave_refused`).
        return saved.map(|_| Saved::Rejected {
            head: peer.known_remote_head(block),
        });
    }
    match saved {
        Ok(Saved::Rejected { head }) => {
            peer.withdraw(block, commit, before)?;
            Ok(Saved::Rejected { head })
        }
        Err(error) if error.keeps_waiting() => Ok(Saved::Kept(commit)),
        saved => saved,
    }
}

fn ahead<S: be_block_store::ObjectStore>(peer: &Peer<S>, block: Uuid) -> Option<CommitId> {
    match peer.pending_commits(block).is_empty() {
        true => None,
        false => peer.local_head(block),
    }
}

/// Writes a blank over `damaged`, the head of `block` that does not open. False when the block's
/// head is another commit, which is left as it is: it may open.
async fn reset<H: Host>(
    peer: &Peer<H::Store>,
    block: Uuid,
    kind: &types::Kind,
    damaged: Option<CommitId>,
) -> Result<bool, ClientError> {
    // All a block the server lacks has is this device's: nothing else to reset to, and its
    // creation is not set aside.
    if !peer.uncreated(block) {
        // What this device kept of the block and has not sent is set aside among the unsent edits,
        // to be restored or discarded, before the blank is written, rather than waiting ahead of
        // it to be merged into it.
        let head = peer.remote_head(block).await?;
        if !peer.pending_commits(block).is_empty() {
            peer.move_to_unsent(block, None)?;
            if let Some(head) = head {
                peer.remember(block, head)?;
            }
        }
        if head != damaged {
            return Ok(false);
        }
    }
    let blank = be_block_client::NewContent {
        parts: kind.blank.clone().into(),
        references: kind.described.references.clone(),
        derived: kind.described.derived.clone(),
    };
    let saved = peer
        .reset(block, kind.content_type, damaged, &blank)
        .await?;
    if let Saved::Rejected { .. } = saved {
        return Ok(false);
    }
    H::reset_notice();
    Ok(true)
}

/// The commits of `block` the server refused that this device set aside in the unsent area, and
/// those each was sealed again in the place of, which are what a replica kept.
pub(crate) fn unsent_commits<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
) -> Vec<CommitId> {
    peer.unsent()
        .into_iter()
        .filter(|unsent| unsent.block == block)
        .flat_map(|unsent| unsent.commits)
        .flat_map(|commit| as_kept(peer, commit))
        .collect()
}

/// `commit` and those it was sealed again in the place of (`Peer::resealed_as`).
pub(crate) fn as_kept<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    commit: CommitId,
) -> Vec<CommitId> {
    let mut commits = peer.resealed_as(commit);
    commits.push(commit);
    commits
}

/// Whether this device keeps commits of `block` the server lacks, in the outbox, and the commits
/// the server refused that it holds set aside in the unsent area.
fn kept_commits<S: be_block_store::ObjectStore>(peer: &Peer<S>, block: Uuid) -> Kept {
    let refused = unsent_commits(peer, block);
    let kept = match peer.pending_commits(block).is_empty() {
        true => be_sdk_type_api::KeptCommits::None,
        false => be_sdk_type_api::KeptCommits::Outbox,
    };
    (kept, refused)
}

/// What a replica opening at `head` loads: the journal, whether it is this device's (holding
/// entries the server lacks), the commit to load it on, and the sealed head to take after.
pub type Loads = (
    Option<be_block_protocol::Journal>,
    bool,
    Option<CommitId>,
    Option<be_sdk_type_api::SealedHead>,
);

/// What a replica opening at `head` loads, in the first of these that holds:
/// - The journal is on `head`: that journal on `head`.
/// - The server's journal, or this device's holding entries only this device numbered: that
///   journal on its own base, which the replica opens on because the order goes on from there
///   (it hears of `head` after, and its holder merges it in). When `head`'s history holds a seal
///   of entries the journal holds, the server's (`CommitStore::sealed_on`), or this device's made
///   on that base (`CommitStore::sealed_offline_on`), that seal is the sealed head the replica
///   takes once it replayed as far: it then merges `head` in from the seal, not from the base, so
///   no entry both hold counts twice. The server's journal is still under such a seal when its
///   holder stopped before the server trimmed it, and when the seal waits in this device's
///   outbox. A seal of the server's order counts only through what the server numbered of the
///   journal: this device's own entry of a later number is another one.
/// - This device's journal otherwise, when `head` itself is such a seal; on any other commit it
///   is passed over, as the server has every entry it holds.
///
/// Online, the server's journal is the order: with none, the order starts afresh at its head,
/// so this device's journal is passed over too, unless it holds edits only this device
/// numbered, which a replica opened on it seals.
///
/// It fails when this device's journal cannot be opened (a key it lacks) or `head`'s history
/// cannot be read: opened as if there were none, the replica would lose the edits the journal
/// alone holds, or count them twice.
pub fn journal_for<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    server: Option<be_block_protocol::Journal>,
    online: bool,
    head: Option<CommitId>,
) -> Result<Loads, ClientError> {
    let from_server = server.is_some();
    let journal = match server {
        Some(journal) => Some(journal),
        None if online && !numbered_here(peer, block) => None,
        None => peer.local_journal(block)?,
    };
    let Some(journal) = journal else {
        return Ok((None, false, head, None));
    };
    // Numbered offline: the server lacks what it holds.
    let kept = !from_server && journal.entries.iter().any(|entry| entry.received.is_none());
    let stays = from_server || kept || !online && peer.keeps_submitted(block);
    let base = journal.base.commit;
    if base == head {
        return Ok((Some(journal), kept, head, None));
    }
    let Some(ahead) = head else {
        return Ok(match stays {
            true => (Some(journal), kept, base, None),
            false => (None, false, head, None),
        });
    };
    // A seal of another run of the order counts its sequences there.
    let run = journal.run;
    let commits = peer.commits();
    // The server's journal holds none of what this device numbered.
    let offline = |wanted: &dyn Fn(&be_block_commit::SealedThrough) -> bool| match from_server {
        true => Ok(None),
        false => commits.sealed_offline_on(ahead, base, peer.own_order(block), wanted),
    };
    let last = journal_through(Some(&journal));
    // This device's order, sealed past all its journal holds: the journal has nothing to add.
    if offline(&|seal| seal.run.number == run.number && Some(seal.sequence) > last)?.is_some() {
        return Ok((None, false, head, None));
    }
    let reach = match from_server || !peer.base_numbered_here(block) {
        true => numbered_by_server(&journal),
        false => journal.base.sequence,
    };
    let ordered = commits.sealed_on(ahead, base, run, |through| {
        through > journal.base.sequence && through <= reach
    })?;
    let sealed = match ordered {
        Some(sealed) => Some(sealed),
        None => {
            offline(&|seal| seal.run.number == run.number && seal.sequence > journal.base.sequence)?
                .map(|(seal, held)| (seal, held.sequence))
        }
    }
    .filter(|(seal, _)| stays || *seal == ahead);
    if sealed.is_none() && !stays {
        return Ok((None, false, head, None));
    }
    let sealed = sealed.map(|(commit, through)| be_sdk_type_api::SealedHead { commit, through });
    Ok((Some(journal), kept, base, sealed))
}

/// Makes this device's copy of `block`'s order the server's journal as joining answered it, or
/// starts it afresh at `head` when the server holds none (`mirror_afresh`), before a replica is
/// opened on it. However a replica joined, its first join or a rejoin, the device
/// then numbers what the replica submits offline after what it opened on: a device with no
/// copy would start its own order at 0, behind the replica, which would take its entries for
/// ones it applied and never hear them. A copy that already matches is not written again.
fn mirror<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    server: Option<&ServerJournal>,
    head: Option<CommitId>,
) -> Result<(), ClientError> {
    match server {
        Some((sealed, _)) if !kept_already(peer, block, sealed) => peer.keep_journal(block, sealed),
        Some(_) => Ok(()),
        // Holding what only this device numbered, it is left for the replica opened on it to seal.
        None if numbered_here(peer, block) => Ok(()),
        None => mirror_afresh(peer, block, head),
    }
}

/// Whether this device's journal of `block` is `server`'s already: in the same run, on the same
/// base, holding the same entries.
fn kept_already<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    server: &be_block_protocol::Journal,
) -> bool {
    let numbered = |journal: &be_block_protocol::Journal| {
        journal
            .entries
            .iter()
            .map(|entry| (entry.sequence, entry.origin, entry.counter))
            .collect::<Vec<_>>()
    };
    !peer.base_numbered_here(block)
        && peer.sealed_journal(block).is_some_and(|kept| {
            kept.tag == server.tag
                && kept.run == server.run
                && kept.base.commit == server.base.commit
                && kept.base.sequence == server.base.sequence
                && numbered(&kept) == numbered(server)
        })
}

/// What a replica opening at `head` in a session the host makes up loads (`journal_for`): this
/// device's journal, or none, and then this device's order starts afresh there too
/// (`mirror_afresh`), so it numbers what the replica submits after what the replica opened on.
/// Every opening in a made-up session goes through here: opening offline, a join not answered
/// yet, and a module restarted. A journal that cannot be opened now fails the opening and is
/// left as it is: it may hold edits nothing else does.
fn loads_made_up<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    head: Option<CommitId>,
) -> Result<Loads, ClientError> {
    let loads = journal_for(peer, block, None, false, head)?;
    if loads.0.is_none() {
        mirror_afresh(peer, block, head)?;
    }
    Ok(loads)
}

/// Starts this device's copy of the order afresh at `head` when the server holds no journal, or
/// a replica opens offline on `head` past the copy, which is on another commit, so what it hears
/// or numbers next is not kept beside an order that ended.
fn mirror_afresh<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    head: Option<CommitId>,
) -> Result<(), ClientError> {
    let Some(mut mirror) = peer.sealed_journal(block) else {
        peer.begin_journal(block, head);
        return Ok(());
    };
    mirror.run = peer.first_run();
    mirror.base = be_block_protocol::JournalBase {
        commit: head,
        sequence: 0,
        state: Vec::new(),
        parts: Vec::new(),
    };
    mirror.entries.clear();
    peer.keep_journal(block, &mirror)
}

/// For a server with no journal of `block`: when this device's journal is on the server's head
/// and the replica joining holds the lease, the server's journal starts from it, so the order
/// goes on with the session state this device sealed (what an editor shown that content numbers
/// its next edit by). Its entries were all sealed by then or heard from an order that ended.
async fn started_from_mirror<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    tag: be_lib_parts::Hash,
    client: ClientId,
    session: &SessionState,
    head: Option<CommitId>,
) -> Option<be_block_protocol::Journal> {
    if !session.is_holder(client) {
        return None;
    }
    let mirror = peer.local_journal(block).ok()??;
    if mirror.tag != tag
        || mirror.base.commit != head
        || (mirror.base.sequence == 0 && mirror.base.state.is_empty())
        || mirror.entries.iter().any(|entry| entry.received.is_none())
    {
        return None;
    }
    // An order the server holds no journal of starts there, whatever this device's was.
    let run = peer.first_run();
    peer.trim_journal(block, tag, run, mirror.base)
        .await
        .ok()?
        .then_some(())?;
    let sealed = peer.sealed_journal(block)?;
    Some(be_block_protocol::Journal {
        run,
        entries: Vec::new(),
        ..sealed
    })
}

/// Fetches `head`'s history, so `journal_for` can tell a seal of the journal from a head to
/// merge. A head whose key this device lacks yet is opened as before, unread; any other failure
/// fails the join, which is tried again, rather than take a seal for a head to merge.
async fn fetched_for_join<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    head: CommitId,
) -> Result<(), ClientError> {
    match peer.fetch_history(head).await {
        Ok(())
        | Err(ClientError::Locked(_))
        | Err(ClientError::Store(be_block_store::StoreError::MissingKey(_))) => Ok(()),
        Err(error) => Err(error),
    }
}

/// Where a replica is that asks how its order relates to a head (`host.resume-session`).
#[derive(Clone, Copy)]
pub(crate) struct Order {
    pub(crate) local: Option<CommitId>,
    pub(crate) on: Option<CommitId>,
    pub(crate) replaced: Option<Replaced>,
    pub(crate) run: be_block_commit::Run,
}

/// How `local`, the commit `on` a replica of `block` is on or a stash made on it, relates to
/// `remote`, and the entries to replay on a merge's base, with the commit of this side that holds
/// them. Of a seal it `named`, the replica asks only whether that holds the commit it is on, and
/// merges nothing: there are none. Of a type that loads by its `first_part`, what a base lacks is
/// fetched as it is read.
pub(crate) async fn relates<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    Order {
        local,
        on,
        replaced,
        run,
    }: Order,
    remote: Option<CommitId>,
    named: bool,
    first_part: bool,
) -> Result<(Resume, Option<(CommitId, be_block_store::SharedEntries)>), ClientError> {
    use be_block_store::{Descent, MergeBase};
    for head in [remote, local].into_iter().flatten() {
        peer.fetch_history(head).await?;
    }
    // Of a stash the server took no more than of what it was made on.
    let mut left = on.and_then(|on| peer.left_head(block, on));
    // And of a head that waits here itself, of what it was made on, which `on` may have come
    // after: not where `local` is known to lack that, as it is older.
    if let (Some(remote), Some(local)) = (remote, local)
        && let Some(under) = peer
            .left_head(block, remote)
            .filter(|under| *under != remote)
        && peer.commits().is_ancestor(under, local)? != Descent::No
    {
        left = Some(under);
    }
    let (mut resume, shared) = crate::resume::resume(peer.commits(), local, remote, left)?;
    let mut shared = local.zip(shared);
    if let (Some(theirs), Some(ours)) = (remote, local)
        && matches!(resume, Resume::Merge { .. } | Resume::FastForward { .. })
        && let Some((base, entries)) =
            replacement_base(peer, block, on, replaced, run, theirs, left).await?
    {
        resume = Resume::Merge {
            base: Some(base),
            ours,
            theirs,
            unanswered: crate::resume::unanswered(peer.commits(), [local, remote])?,
        };
        shared = replaced.map(|replaced| replaced.by).zip(entries);
    }
    if named {
        return Ok((resume, None));
    }
    // The content of a base held here only in part may be gone.
    if let (
        Resume::Merge {
            base: base @ Some(_),
            theirs,
            ..
        },
        None,
    ) = (&mut resume, &shared)
        && !first_part
        && let Some(on) = *base
    {
        match peer.at_hand(MergeBase::Base(on)).await? {
            Some(MergeBase::Replayed { on, shared }) => {
                *base = on;
                return Ok((resume, local.zip(Some(shared))));
            }
            Some(_) => {}
            None => {
                let theirs = *theirs;
                return Ok((Resume::Uncombined { theirs }, None));
            }
        }
    }
    Ok((resume, shared))
}

/// What a merge with `theirs` starts from where that lacks the entry that `replaced` the content
/// outright last, with the entries to replay on it. The replacement may have been made on a later
/// head than the order goes on from, `on`, and what the order holds past it holds that head too.
/// None where that says no more than the order does.
async fn replacement_base<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    on: Option<CommitId>,
    replaced: Option<Replaced>,
    run: be_block_commit::Run,
    theirs: CommitId,
    left: Option<CommitId>,
) -> Result<Option<(CommitId, Option<be_block_store::SharedEntries>)>, ClientError> {
    use be_block_store::{Descent, MergeBase};
    let Some(replaced) = replaced else {
        return Ok(None);
    };
    let by = replaced.by;
    let commits = peer.commits();
    let counted = commits.counted(theirs, run.order)?;
    peer.fetch_history(by).await?;
    let unanswered = commits.unanswered(theirs)?;
    if counted.is_some_and(|counted| counted >= (run.number, replaced.sequence))
        || unanswered
            .iter()
            .any(|edits| edits.origin == replaced.origin && edits.through >= replaced.edit)
    {
        return Ok(None);
    }
    // It may have been made on a later head than `on`, and `theirs` is later still, though the
    // server may have thinned away what says so.
    let mut left = left;
    if let Some(from) = (commits.try_get(by)?).and_then(|commit| commit.ordered?.from)
        && peer.left_head(block, from) == Some(from)
        && match left {
            Some(left) => commits.is_ancestor(left, from)? == Descent::Yes,
            None => true,
        }
    {
        left = Some(from);
    }
    let base = match commits.common_ancestor(by, theirs, left)? {
        MergeBase::Base(base) => base,
        MergeBase::Behind => theirs,
        MergeBase::Replayed {
            on: Some(on),
            shared,
        } => return Ok(Some((on, Some(shared)))),
        _ => return Ok(None),
    };
    let older = match on {
        Some(on) => commits.is_ancestor(base, on)? == Descent::Yes,
        None => false,
    };
    Ok((!older).then_some((base, None)))
}

/// What the replica of `block` on `local`, which holds its order through `sealed` in its run
/// `run`, is told of a head that holds all of `local`: of the seals of that order in the head's
/// history past `sealed`, the one that holds the most (`Resume::Sealed`), which it takes once it
/// applied as far. It then asks again, and merges what the head holds past the seal from
/// there: merged from `local`, what both hold would count twice.
///
/// In a session made up here, `made_up`, the server's numbers end where this device's begin:
/// a seal past there holds entries this replica never hears, and none of its own of those numbers.
fn sealed_here<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    made_up: bool,
    (local, on, sealed, run): (
        Option<CommitId>,
        Option<CommitId>,
        u64,
        be_block_commit::Run,
    ),
    resume: be_block_session::Resume,
) -> Result<be_block_session::Resume, ClientError> {
    use be_block_session::Resume;
    let head = match resume {
        Resume::FastForward { to, .. } => to,
        Resume::Merge {
            base, ours, theirs, ..
        } if base == Some(ours) => theirs,
        resume => return Ok(resume),
    };
    let reach = match made_up {
        false => Some(u64::MAX),
        true => server_reach(peer, block),
    };
    let ordered = match reach {
        Some(reach) => peer.commits().sealed_on(head, on, run, |through| {
            through > sealed && through <= reach
        })?,
        None => None,
    };
    if let Some((commit, through)) = ordered {
        return Ok(Resume::Sealed {
            commit,
            through,
            numbered_here: false,
        });
    }
    if !made_up {
        return Ok(resume);
    }
    let own = peer.own_order(block);
    let numbered_here = peer.commits().sealed_offline_on(head, local, own, |seal| {
        seal.run.number == run.number && seal.sequence > sealed
    })?;
    Ok(match numbered_here {
        Some((commit, seal)) => Resume::Sealed {
            commit,
            through: seal.sequence,
            numbered_here: true,
        },
        None => resume,
    })
}

/// The last number of this device's journal of `block` through which the server numbered every
/// entry; none without a journal, or where this device numbered its base.
fn server_reach<S: be_block_store::ObjectStore>(peer: &Peer<S>, block: Uuid) -> Option<u64> {
    let journal = peer.sealed_journal(block)?;
    (!peer.base_numbered_here(block)).then(|| numbered_by_server(&journal))
}

/// The last number of `journal`, whose base is in the server's order, through which the server
/// numbered every entry.
fn numbered_by_server(journal: &be_block_protocol::Journal) -> u64 {
    let base = journal.base.sequence;
    journal
        .entries
        .iter()
        .zip(base + 1..)
        .take_while(|(entry, next)| entry.sequence == *next && entry.received.is_some())
        .last()
        .map_or(base, |(entry, _)| entry.sequence)
}

/// The last number of the order `journal` holds: its last entry's, or its base's.
fn journal_through(journal: Option<&be_block_protocol::Journal>) -> Option<u64> {
    let journal = journal?;
    Some(
        journal
            .entries
            .last()
            .map_or(journal.base.sequence, |entry| entry.sequence),
    )
}

/// What the device keeps of `open`'s local edits no journal holds yet (`refs::OpenEdits`): each,
/// in the order given, so one opened again numbers them as this one did, and what those carried
/// over a restart became.
fn kept_edits(
    open: &Open,
    held: Option<&std::collections::BTreeSet<u64>>,
    online: bool,
) -> (
    be_block_client::OpenEdits,
    Vec<(u64, be_block_client::KeptEdit)>,
    std::collections::BTreeSet<u64>,
    Vec<be_block_client::KeptCarried>,
) {
    let mut now = std::collections::BTreeSet::new();
    let edits = open
        .replay
        .iter()
        .filter(|replayed| match replayed {
            Replayed::Message {
                from: Endpoint::Editor(_),
                held: None,
                seq,
                ..
            }
            | Replayed::Change { seq, .. } => {
                now.insert(*seq);
                held.is_none_or(|held| !held.contains(seq))
            }
            _ => false,
        })
        .filter_map(|replayed| match replayed {
            // A held message is not kept: a tentative gesture a crash interrupts leaves nothing.
            Replayed::Message {
                from: Endpoint::Editor(editor),
                bytes,
                held: None,
                seq,
                ..
            } => Some((
                *seq,
                be_block_client::KeptEdit::Frame {
                    editor: *editor,
                    bytes: bytes.clone(),
                },
            )),
            Replayed::Change { change, seq, .. } => {
                Some((*seq, be_block_client::KeptEdit::Change(kept_change(change))))
            }
            _ => None,
        })
        .collect();
    let kept = be_block_client::OpenEdits {
        origin: open.origin,
        numbering: open.numbering.clone(),
        submitted_through: match online {
            true => open.numbering.number(now.len() as u64),
            false => open.submitted_through,
        },
        positions: open.positions,
        edits: Default::default(),
        carried: Vec::new(),
    };
    let carried = open.still_carried().cloned().collect();
    (kept, edits, now, carried)
}

fn kept_change(change: &Change) -> be_block_client::KeptChange {
    use be_block_client::KeptChange;
    match change.clone() {
        Change::Child(change) => KeptChange::Child(change),
        Change::Move {
            of,
            step,
            into,
            made,
        } => KeptChange::Move {
            of,
            step,
            into,
            made,
        },
        Change::FromFile(file) => KeptChange::FromFile {
            name: file.name,
            bytes: file.bytes,
        },
        Change::Replace { bytes, restores } => KeptChange::Replace { bytes, restores },
        Change::Undo => KeptChange::Undo,
        Change::Redo => KeptChange::Redo,
    }
}

/// The change `kept` asked.
fn api_change(kept: be_block_client::KeptChange) -> Change {
    use be_block_client::KeptChange;
    use be_sdk_type_api::FileChange;
    match kept {
        KeptChange::Child(change) => Change::Child(change),
        KeptChange::Move {
            of,
            step,
            into,
            made,
        } => Change::Move {
            of,
            step,
            into,
            made,
        },
        KeptChange::FromFile { name, bytes } => Change::FromFile(FileChange { name, bytes }),
        KeptChange::Replace { bytes, restores } => Change::Replace { bytes, restores },
        KeptChange::Undo => Change::Undo,
        KeptChange::Redo => Change::Redo,
    }
}

/// Opens the server's journal as joining answered it, keeping it sealed too, once the keys it is
/// sealed under are fetched. One that does not open fails the join: a replica opened as if there
/// were none would lack its entries.
async fn opened<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    journal: Option<be_block_protocol::Journal>,
) -> Result<Option<ServerJournal>, ClientError> {
    let Some(sealed) = journal else {
        return Ok(None);
    };
    let journal = match peer.open_journal(block, sealed.clone()) {
        Err(ClientError::Locked(_)) => {
            peer.refresh_keys(None).await?;
            peer.open_journal(block, sealed.clone())?
        }
        journal => journal?,
    };
    Ok(Some((sealed, journal)))
}

/// Whether the order holds local edits of `open` that no seal holds: what reopening it on its
/// head would lose.
fn journaled_unsealed(open: &Open) -> bool {
    open.status.journaled_taken > open.status.sealed_taken
}

/// Whether `open`'s rejoin, which sealed once, holds its answer: journaled edits no seal holds
/// are left, and no seal would take them now (`settling`).
fn rejoin_held(open: &Open) -> bool {
    open.rejoining.is_some()
        && (open.sealed_joining || open.sealed_before_joining)
        && journaled_unsealed(open)
        && !open.status.owes_seal
}

/// The head `block` opens on without the commit `gone`, which is nowhere to be found: none when
/// it is the head itself.
fn opens_past<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    gone: Option<CommitId>,
) -> Option<CommitId> {
    known_head_of(peer, block).filter(|head| Some(*head) != gone)
}

/// The server's head as a replica opening on `head` is told of it, to read what `head` adds over it:
/// `head` itself where the content of the server's is `gone`, as it would not open for that.
fn beside(
    server: Option<CommitId>,
    head: Option<CommitId>,
    gone: Option<&CommitId>,
) -> Option<CommitId> {
    match server {
        Some(server) if Some(&server) == gone => head,
        server => server,
    }
}

/// Whether a replica cannot open on `journal` without `commit`: its base, or one a reload in it
/// names.
fn needs(journal: &be_block_protocol::Journal, commit: CommitId) -> bool {
    use be_sdk_type_guest::wire::{Entry, Submitted};
    journal.base.commit == Some(commit) || journal.entries.iter().any(|entry| {
        matches!(
            Submitted::decode(&entry.payload),
            Some(Submitted { entry: Entry::Reload { commit: named, .. }, .. }) if named == commit
        )
    })
}

/// What a replica opens on (`openable`).
struct Openable {
    loads: Loads,
    /// Its journal is without its entries, which this build cannot replay: the holder starts the
    /// order over (`Opening::starts_over`).
    starts_over: bool,
}

/// What `loads` opens a replica on once a load of `block` found the commit `gone` gone for good:
/// a journal that needs it is opened without its entries on the head, as one of other formats
/// is, and the replica tells the edits they made are lost. As they are otherwise.
fn openable<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    block: Uuid,
    tag: be_sdk_type_api::SessionTag,
    gone: Option<CommitId>,
    loads: Loads,
) -> Openable {
    let (journal, kept, head, sealed_head) = loads;
    match (journal, gone) {
        (Some(journal), Some(commit)) if needs(&journal, commit) => {
            let head = opens_past(peer, block, gone).or(head);
            Openable {
                loads: (Some(emptied(journal, tag, head)), false, head, None),
                starts_over: true,
            }
        }
        (journal, _) => {
            let head = match gone.is_some() && head == gone {
                true => opens_past(peer, block, gone).or(head),
                false => head,
            };
            let (journal, starts_over) = replayable(journal, tag, head);
            Openable {
                loads: (journal, kept, head, sealed_head),
                starts_over,
            }
        }
    }
}

/// An opened journal as a replica of this module takes it: as it is when the module wrote it;
/// otherwise with neither its entries nor its session's state, which this build cannot read
/// (`emptied`), for its holder to start over (`Opening::starts_over`, the second).
fn replayable(
    journal: Option<be_block_protocol::Journal>,
    tag: be_sdk_type_api::SessionTag,
    head: Option<CommitId>,
) -> (Option<be_block_protocol::Journal>, bool) {
    match journal {
        Some(journal) if journal.tag.as_bytes() != &tag.0 => {
            (Some(emptied(journal, tag, head)), true)
        }
        journal => (journal, false),
    }
}

/// `journal` with none of its entries, on `head` at the order's last number, as the build
/// `tag`'s. Its holder starts it over there even when it held no entries: with the session's
/// state gone the replica makes its identities anew, and what it typed under the order's name
/// would land nowhere on a device that read that state.
fn emptied(
    journal: be_block_protocol::Journal,
    tag: be_sdk_type_api::SessionTag,
    head: Option<CommitId>,
) -> be_block_protocol::Journal {
    let last = journal
        .entries
        .last()
        .map_or(journal.base.sequence, |entry| entry.sequence);
    let drops = !journal.entries.is_empty();
    // How often it restarted stays, and whose edits it holds: the session state is what the
    // head's content starts without.
    let state = be_sdk_type_guest::wire::BaseState::decode(&journal.base.state).unwrap_or_default();
    let state = be_sdk_type_guest::wire::BaseState {
        content: Vec::new(),
        part: None,
        ..state
    };
    be_block_protocol::Journal {
        tag: be_lib_parts::Hash::from_bytes(tag.0),
        run: journal.run,
        base: be_block_protocol::JournalBase {
            commit: head,
            sequence: last,
            state: state.encode(),
            parts: Vec::new(),
        },
        entries: Vec::new(),
        lost: journal.lost || drops,
    }
}

/// Notes what `opening` tells a replica (`Replicas::openings`).
#[cfg(test)]
fn note_opening(
    openings: &mut Vec<(Uuid, Option<be_block_session::Positions>, Vec<u64>)>,
    opening: &Opening,
) {
    openings.push((
        opening.block,
        opening.kept_on,
        opening
            .carried
            .iter()
            .map(|carried| carried.through)
            .collect(),
    ));
}

/// Whether the entry at `seq` of a page is imported history (`history`, by place in the block
/// it was written in, with its place here).
fn history_place(history: &HashMap<u64, (u64, Uuid, bool)>, seq: u64) -> bool {
    history.values().any(|(place, ..)| *place == seq)
}

/// The base of the journal a replica starts, with the objects of the parts its state names, which
/// the server keeps while the base names them. Fails when this device cannot list one (its
/// objects are not here): the base is then not sent, since one naming a part without its
/// objects would let the server collect them.
fn journal_base<S: be_block_store::ObjectStore>(
    peer: &Peer<S>,
    journal: be_sdk_type_api::JournalStart,
) -> Result<be_block_protocol::JournalBase, ClientError> {
    let parts: Vec<be_lib_parts::PartRef> = journal
        .parts
        .into_iter()
        .map(be_lib_parts::PartRef::from)
        .collect();
    Ok(be_block_protocol::JournalBase {
        commit: journal.commit,
        sequence: journal.sequence,
        state: journal.state,
        parts: peer.part_objects(&parts)?,
    })
}
