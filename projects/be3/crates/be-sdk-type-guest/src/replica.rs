use std::any::Any;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use be_block_commit::{CommitId, MergeResult, Run, Unanswered};
use be_block_content::{
    BlockMove, Landed, LiveEdit, Merge, Misread, MoveStep, Settling,
    history::{GestureId, GestureKind, Stepped},
    unopened,
};
use be_block_protocol::{ClientId, Journal, SessionState};
use be_block_session::Membership;
use be_block_session::{OpId, Payload, Positions, Resume, SessionMessage, SessionOp, Submission};
use be_lib_parts::{Hash, PartRef};
use be_sdk_type_api::LostEdits;
use be_sdk_type_api::{
    CarriedEdit, Change, EditorId, Endpoint, FileChange, JournalStart, LoadError, Merging,
    Recipients, Replaced, ReplicaId, SessionTag, Status, UndoState, Unjournaled, Written,
};
use uuid::Uuid;

mod held;
mod past;

use crate::holds::{Holds, This, Took};
use crate::lacking::{Carried, EditorAsk, Lacking};
use crate::{
    FromFileFn, Recorder,
    editor::{EditorOperation, FromEditor, Gesture, PeerMessage, PeerPresence, Snapshot, ToEditor},
    effect::{Answer, Effect, HeadEvent, RequestId, Token},
    wire::{self, Count, Entry, Submitted},
};

/// The lease holder commits once its session has gone this long with no edits: a natural
/// pause, which is the state retention prefers to keep.
pub const QUIET_INTERVAL: u64 = 30_000;

/// How long a replica waits before it tries again what failed (`Retry`), doubling up to
/// `RETRY_CEILING`.
const RETRY_INTERVAL: u64 = 5_000;
pub(crate) const RETRY_CEILING: u64 = 60_000;

/// When what failed is tried again, and how often it failed since it last went through.
#[derive(Clone, Copy, Default)]
pub struct Retry {
    at: Option<u64>,
    failures: u8,
}

impl Retry {
    /// When it is tried again, on the clock `failed` is told the time of.
    pub fn at(&self) -> Option<u64> {
        self.at
    }

    /// How often it failed since it last went through.
    pub fn failures(&self) -> u8 {
        self.failures
    }

    /// Has it tried again at once: what it failed for has passed.
    pub fn hasten(&mut self, now: u64) {
        self.at = Some(now);
    }

    pub fn failed(&mut self, now: u64) {
        let wait = (RETRY_INTERVAL << self.failures.min(4)).min(RETRY_CEILING);
        self.failures = self.failures.saturating_add(1);
        self.at = Some(now + wait);
    }

    /// Whether its time has come, which it then waits for no more.
    pub fn take_due(&mut self, now: u64) -> bool {
        self.at.take_if(|at| now >= *at).is_some()
    }

    fn settled(&mut self) {
        *self = Self::default();
    }
}

/// How long the first wait is before a part that could not be read is read again; it doubles up
/// to `READ_RETRY_CEILING`. The order waits behind it: every replica applies the entry, so none
/// skips it for a read that failed here.
const READ_RETRY_CEILING: u64 = 60_000;
const READ_RETRY_INTERVAL: u64 = 1_000;

/// How many times a replica opening on a journal reads a part it names before it gives the
/// part up (about a minute, doubling from `READ_RETRY_INTERVAL`): one its base's state goes by
/// then opens on the commit with the journal's edits lost (`loaded`).
const JOURNAL_PART_TRIES: u32 = 7;

/// The longest part an entry may name: one longer is passed over by every replica alike, unread.
const LARGEST_PART: u64 = 64 * LARGEST_RELAYED_OPERATION as u64;

/// The lease holder commits at most this long after the first edit since its last commit, while
/// edits go on, which bounds what a restore point misses and what a reader replays.
pub const COMMIT_INTERVAL: u64 = 5 * 60_000;

/// The lease holder commits once the order since its last commit passes this, so replaying a
/// journal stays well under a second.
pub const JOURNAL_BYTES: usize = 1024 * 1024;

/// The holder restarts its session at a commit once the session state passes this and outgrows
/// the visible content: tombstones and positions kept for concurrent edits, which a reload from
/// the commit drops. It waits for a seal it makes alone, so few edits need carrying over, until
/// the state passes `RESTART_CEILING` times this.
pub const RESTART_STATE_BYTES: usize = 1024 * 1024;

/// How far past `RESTART_STATE_BYTES` session state grows before a holder with others in the
/// session restarts anyway.
pub const RESTART_CEILING: usize = 4;

/// How long a replica asked to close waits for the order to bring back what it submitted before
/// it seals and goes.
pub(crate) const CLOSING_PATIENCE: u64 = 5_000;

/// How long a replica keeps the bytes it was read from for a first editor
/// (`Replica::stored_form`), in milliseconds: an editor comes as its block opens, or the block is
/// read in the background.
pub(crate) const STORED_FORM_KEPT: u64 = 5_000;

/// How long a submission waits for its number before the replica's status says what it heard
/// meanwhile (`Unjournaled::recent`): far past a server's answer, short of drive's `synced`.
pub(crate) const STUCK: u64 = 10_000;

/// How many of its last events a replica keeps for that (`Replica::trace`).
const TRACED: usize = 32;

/// The kind of a host's answer, as a replica's trace names it.
fn input_kind(input: &Input) -> &'static str {
    match input {
        Input::Read { .. } => "read",
        Input::PartRead { .. } => "part read",
        Input::PartPut { .. } => "part put",
        Input::Appended { .. } => "appended",
        Input::LogRead { .. } => "log read",
        Input::Submitted { .. } => "submitted",
        Input::Sequenced(_) => "sequenced",
        _ => "other",
    }
}

const JOURNAL_LIMIT: usize = 1024;
/// An operation whose bytes pass this goes by the part they were put as (`Payload::Part`).
pub(crate) const LARGEST_RELAYED_OPERATION: usize = 1024 * 1024;
/// How many operations a replica keeps of the order since its last seal, to apply again on top of
/// a reload: past this a reload applies what it kept.
const LOG_LIMIT: usize = 65_536;
/// The clients the entries a restart carries are made under (`carried_from_seal`): both top bits
/// set, with the entry's number below them. Participants are numbered far below this. A client
/// drawn at random with its top bit set (a LiveText editor's, `unjoined_client`, `merge_client`)
/// has both set one time in four, and then names a carried one only if its low 62 bits equal an
/// entry's number, which is negligible.
const CARRIED_CLIENTS: u64 = 0b11 << 62;

/// How many contents shown before a reload a replica keeps for its editors' late edits
/// (`Replica::shown_before`).
const SHOWN_BEFORE_KEPT: usize = 4;

const DROPPED_UNKEPT: &str =
    "What was typed before couldn't be saved to the history yet. Try again.";
const DIVERGED: &str = "the session runs a different version of this block's type";
pub(crate) const UNCERTAIN_EDIT: &str = "an edit kept while this device was away may have \
     been sent already and was not sent again: the session no longer records whether it landed";
pub(crate) const STALE_EDIT: &str = "an edit was not sent, or only in part: it changed what this device \
     no longer has";

pub(crate) struct Opened {
    pub(crate) replica: ReplicaId,
    pub(crate) content_type: Uuid,
    pub(crate) client: ClientId,
    pub(crate) tag: SessionTag,
    pub(crate) origin: u64,
    pub(crate) numbering: be_block_session::Numbering,
    pub(crate) kept_on: Option<Positions>,
    pub(crate) kept_submitted: u64,
    pub(crate) unanswered: Vec<(u64, u64)>,
    pub(crate) carried: Vec<CarriedEdit>,
    pub(crate) head: Option<CommitId>,
    pub(crate) session: SessionState,
    pub(crate) journal: Option<Journal>,
    pub(crate) starts_over: bool,
    pub(crate) first_run: Run,
    pub(crate) sealed_head: Option<be_sdk_type_api::SealedHead>,
    pub(crate) lost_edits: Option<LostEdits>,
    pub(crate) journal_kept: bool,
    pub(crate) commits_kept: be_sdk_type_api::KeptCommits,
    pub(crate) refused_commits: Vec<CommitId>,
    pub(crate) server_head: Option<CommitId>,
    pub(crate) epoch: u64,
    /// What the device shows in the session as it opens (`opening.shown`).
    pub(crate) shown: BTreeMap<Uuid, Vec<u8>>,
    /// The session state a test lowered a restart to (`opening.restart-limit`).
    pub(crate) restart_limit: Option<u64>,
    pub(crate) account: Uuid,
    pub(crate) from_file: Option<FromFileFn>,
    /// The type's merge by parts (`MergeParts`), as a `PartsMerge<C>` for its content, if it
    /// merges by parts.
    pub(crate) parts_merge: Option<std::rc::Rc<dyn std::any::Any>>,
    /// The type's fold of its signed log (`LogFold`), as a `Fold<C>`, if it has a log that what
    /// its content shows folds (`LogFold::FOLDS`).
    pub(crate) fold: Option<std::rc::Rc<dyn std::any::Any>>,
    /// Whether the type has a signed log (`type-info.log`).
    pub(crate) log: bool,
    pub(crate) now: u64,
}

/// How a type folds an entry of its signed log into what it shows (`LogFold::fold`).
pub(crate) type Fold<C> = fn(&mut C, &be_block_content::LogItem);

/// The entries of its log a replica of a type whose content folds it reads at a time
/// (`Replica::read_on`).
const LOG_OPENED: u32 = 256;

pub(crate) trait AnyReplica {
    fn start(&mut self, out: &mut Vec<Effect>);

    fn input(&mut self, now: u64, input: Input, out: &mut Vec<Effect>);

    fn tick(&mut self, now: u64, out: &mut Vec<Effect>);

    fn wake_at(&self) -> Option<u64>;

    /// The soonest of `wake_at`'s timers that keep the block in step with the server: not a
    /// read's retry.
    fn in_step_at(&self) -> Option<u64>;

    fn released(&self) -> bool;

    /// What the server lacks of the edits made here, for the block's next replica, with the
    /// calls made for editors under `epoch` the host has not answered yet.
    fn carry(&mut self, epoch: u64) -> Carried;

    /// The host's answer to a call a replica of the block before this one made under `epoch`:
    /// one made for an editor is handed on to it (`asked_before`), and a part read fills the
    /// editor's range read it was made for (`ranges_before`). Any other goes on purpose: this
    /// replica made its own calls for what it needs as it opened.
    fn late(&mut self, now: u64, epoch: u64, input: Input, out: &mut Vec<Effect>);

    fn adopt(&mut self, carried: Carried);
}

/// How the host answered a submission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Outcome {
    Held,
    Kept,
    /// The server refused it for now: the order lacks it.
    NotTaken(String),
    /// Nothing says whether the order holds it.
    Unanswered(String),
}

pub(crate) enum Input {
    Message {
        from: Endpoint,
        bytes: Vec<u8>,
        /// The modules' clock as the host relayed it: an editor's edit is recorded for undo as
        /// made then, however long it waits as a job (a replica still loading the block).
        at: u64,
    },
    Attach {
        editor: EditorId,
        editable: bool,
        /// How many of the editor's operations the opened content holds (`attach`).
        acknowledged: u64,
    },
    /// What the host kept of an editor's edits was given again (`resent`).
    Resent {
        editor: EditorId,
    },
    /// Every edit the host kept was (`all_resent`).
    AllResent,
    Detach {
        editor: EditorId,
    },
    Head(HeadEvent),
    Lease {
        session: SessionState,
    },
    /// The journal starts from a seal now.
    Sealed(HeardSeal),
    /// The order numbered these, in order.
    Sequenced(Vec<SessionOp>),
    Read {
        token: Token,
        result: Result<be_block_content::Stored, LoadError>,
    },
    PartRead {
        token: Token,
        result: Result<Vec<u8>, String>,
    },
    PartPut {
        token: Token,
        result: Result<be_block_content::PartRef, String>,
    },
    /// Where an entry appended to the block's signed log went (`host.append`).
    Appended {
        token: Token,
        result: Result<be_block_content::LogAppended, be_block_content::LogNotAppended>,
    },
    /// A run of the block's signed log read (`host.read-log`): its length and the entries.
    LogRead {
        token: Token,
        result: Result<be_block_content::LogPage, String>,
    },
    /// Entries appended to the block's signed log (`replica.logged`).
    Logged {
        size: Option<u64>,
        items: Vec<be_block_content::LogItem>,
    },
    /// Every entry this device appended that the server refused and keeps (`replica.refused`).
    Refused(Vec<be_block_content::RefusedEntry>),
    Resumed {
        token: Token,
        result: Result<Resume, String>,
    },
    /// The host's answer to the submission `counter`.
    Submitted {
        counter: u64,
        outcome: Outcome,
    },
    Drained {
        refused: bool,
        commits: Vec<CommitId>,
    },
    Close,
    Claim,
    RejoinFailed,
    Change {
        id: RequestId,
        change: Change,
    },
    Content {
        id: RequestId,
    },
    Seal {
        id: RequestId,
        force: bool,
    },
}

enum Journaled<Op> {
    Edited {
        operation: Op,
        unsettled: u64,
    },
    Applied(Op),
    Beneath {
        operation: Op,
        unsettled: u64,
        local: Vec<Op>,
    },
    /// A local edit made beneath the tentative layer's `above` edits, which stay on top.
    Under {
        operation: Op,
        unsettled: u64,
        above: u64,
    },
    /// What shows unsettled is `local` now, with no edit beneath: a peer's layer left or was
    /// laid again.
    Relaid {
        unsettled: u64,
        local: Vec<Op>,
    },
    Replaced,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Sealing {
    Due,
    Rekey,
    Once,
}

enum Job<C> {
    Input(Input),
    /// A peer's message, decoded (none when this build cannot read it).
    Heard {
        from: ClientId,
        message: Option<SessionMessage>,
    },
    /// The next entry of the order, held back while the parts it names are read.
    Ordered(SessionOp),
    Seal {
        sealing: Sealing,
        reply: Option<RequestId>,
    },
    Reconcile,
    Replace {
        content: C,
        /// `Change::Replace::restores`.
        restores: bool,
        reply: Option<RequestId>,
    },
    /// A part this replica put for one of its operations was answered: what waited behind it
    /// is submitted.
    Unblocked,
    Release,
}

impl<C> Job<C> {
    /// Whether the entry is a restart or a replacement.
    fn reloads(op: &SessionOp) -> bool {
        matches!(
            Submitted::decode(&op.payload),
            Some(Submitted {
                entry: Entry::Reload { .. },
                ..
            })
        )
    }

    /// Whether the job may run while a seal is on its way: the order goes on meanwhile, and so
    /// does what editors do. A reload does not: it reads its commit, which is a wait of its own,
    /// so it and what comes after it wait for the seal to land.
    fn passes_a_seal(&self) -> bool {
        if let Job::Ordered(op) = self {
            return !Self::reloads(op);
        }
        matches!(
            self,
            Job::Heard { .. }
                | Job::Unblocked
                | Job::Input(
                    Input::Message {
                        from: Endpoint::Editor(_),
                        ..
                    } | Input::Attach { .. }
                        | Input::Resent { .. }
                        | Input::AllResent
                        | Input::Logged { .. }
                        | Input::Detach { .. }
                        | Input::Content { .. }
                        | Input::Lease { .. }
                        | Input::Change {
                            change: Change::Child(_)
                                | Change::Move { .. }
                                | Change::Undo
                                | Change::Redo,
                            ..
                        }
                )
        )
    }
}

/// A part a replica puts: for an editor that asked, or the bytes of one of its own operations
/// too large to submit inline, by their hash.
#[derive(Clone, Copy)]
enum Putting {
    Editor {
        editor: EditorId,
        token: u64,
    },
    Operation(Hash),
    /// A session state a journal's base goes by (`journal_state`), by the hash of its bytes.
    State(Hash),
}

/// An operation too large to submit inline, as the part its bytes are put as.
#[derive(Clone, Copy)]
enum Upload {
    Putting,
    Put(PartRef),
}

/// A range read, answered once every piece is.
pub(crate) struct RangeRead {
    reader: Reader,
    pieces: Vec<Piece>,
}

impl RangeRead {
    fn done(&self) -> bool {
        !self
            .pieces
            .iter()
            .any(|piece| matches!(piece, Piece::Waiting(_)))
    }

    /// Takes the answer to the part read `token`.
    fn fill(&mut self, token: Token, result: &Result<Vec<u8>, String>) {
        for piece in &mut self.pieces {
            if matches!(piece, Piece::Waiting(waiting) if *waiting == token) {
                *piece = match result {
                    Ok(bytes) => Piece::Ready(bytes.clone()),
                    Err(error) => Piece::Failed(error.clone()),
                };
            }
        }
    }

    /// The bytes read, or why a piece could not be: once `done`.
    fn bytes(self) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        let mut failed = None;
        for piece in self.pieces {
            match piece {
                Piece::Ready(piece) => bytes.extend(piece),
                Piece::Failed(error) => failed = Some(error),
                Piece::Waiting(_) => {}
            }
        }
        match failed {
            Some(error) => Err(error),
            None => Ok(bytes),
        }
    }

    fn editor(&self) -> Option<EditorId> {
        match self.reader {
            Reader::Editor { editor, .. } => Some(editor),
            Reader::Content(_) => None,
        }
    }
}

#[derive(Clone, Copy)]
enum Reader {
    Editor { editor: EditorId, token: u64 },
    Content(RequestId),
}

enum Piece {
    Ready(Vec<u8>),
    Waiting(Token),
    Failed(String),
}

enum Slot<C> {
    Waiting(Token),
    Ready(C),
}

/// A reload waiting to be submitted until the part its state goes by is put
/// (`Replica::submit_reloads`).
struct PendingReload {
    commit: CommitId,
    /// `Entry::Reload::replaced`.
    replaced: Option<CommitId>,
    /// Its `BaseState`, encoded.
    state: Vec<u8>,
    reply: Option<RequestId>,
    through: u64,
    /// `Submitted::first`.
    first: u64,
}

/// What this replica submitted that has not come back numbered.
struct Sent<C: LiveEdit> {
    id: OpId,
    /// The operation it submitted, none for a reload or a stash to keep.
    operation: Option<C::Op>,
    /// The local edits it holds (`Submitted::first`, `Submitted::through`).
    first: u64,
    through: u64,
    payload: Payload,
    entry: Entry,
    /// Whether it last went to the server, not to its device's own order.
    went: bool,
    /// `Submitted::unanswered`.
    unanswered: Option<Run>,
    /// How far this replica had applied the order as it made a reload, which is what that is
    /// made on wherever it is numbered.
    made_on: Option<u64>,
    /// A replacement's request, answered once it lands.
    reply: Option<RequestId>,
    /// When it was submitted, on the replica's clock: one still not numbered `STUCK` after it
    /// has the replica's recent events said with its status (`Unjournaled::recent`).
    submitted_at: u64,
    /// How many seals it had heard as it last went (`Replica::seals_heard`).
    seals_heard: u64,
    /// Due while the order does not hold it, as it was refused for now or failed before it was
    /// sent: it goes again (`Replica::submit_not_taken`).
    not_taken: Retry,
}

impl<C: LiveEdit> Sent<C> {
    /// Whether it is a local edit, a replacement too.
    fn is_edit(&self) -> bool {
        let replaces = |entry: &Entry| {
            matches!(
                entry,
                Entry::Reload {
                    replaced: Some(_),
                    ..
                }
            )
        };
        self.operation.is_some() || replaces(&self.entry)
    }
}

/// Local edits waiting to be submitted, as one operation.
struct Unsent<Op> {
    operation: Op,
    /// A bound on its size.
    size: usize,
    /// How many edits it absorbed.
    weight: u64,
    /// The local edits it holds, by their numbers.
    first: u64,
    through: u64,
}

/// An edit of the tentative layer: made in an open tentative gesture, or one that committed and
/// waits for the rest, shown but not sent (projects/be3/guides/type_modules.md, Tentative gestures).
struct Held<Op> {
    gesture: GestureId,
    /// The serial its message is held under (`Holds`), which numbers it once the layer commits.
    serial: u64,
    operation: Op,
}

/// A seal another replica published (`replica.sealed`), or one found in a head's history.
#[derive(Clone)]
pub(crate) struct HeardSeal {
    pub(crate) head: CommitId,
    /// The last number of the order it holds.
    pub(crate) through: u64,
    /// The run of the order the number is in.
    pub(crate) run: Run,
    /// The head it was published over: a replica on that one holds what the seal does already.
    pub(crate) on: Option<CommitId>,
    /// The `BaseState` the journal starts from with it, unless the journal was on `on` before.
    pub(crate) state: Option<Vec<u8>>,
}

/// An operation the order applied since the last seal, kept to apply again on top of a reload.
struct Logged<Op> {
    sequence: u64,
    operation: Op,
    /// Who made it, and the last of that replica's local edits it holds.
    origin: u64,
    through: u64,
}

/// What a replacement dropped that no commit holds, until it is kept in history.
struct Dropped<C> {
    /// The replacement's number.
    by: u64,
    content: C,
    /// The last of this replica's local edits it holds, when the order never had it: this replica
    /// keeps it then, and the host those edits until the order says so by the `Entry::Keep`
    /// (`report`). Otherwise the holder keeps it, whoever that is by then.
    own: Option<u64>,
    /// The `Entry::Keep` on its way for it.
    keep: Option<OpId>,
}

enum Then {
    /// `stored` is what the commit opened on was read as.
    Load {
        stored: Option<be_block_content::Stored>,
    },
    /// The commit the edits kept across a stop were made on (`Opened::kept_on`).
    KeptOn,
    /// The commits the reloads in the journal opened on name (`load`).
    ReloadCommits { commits: Vec<CommitId> },
    Reload {
        op: SessionOp,
        commit: CommitId,
        replaced: Option<CommitId>,
        state: Vec<u8>,
        /// `Submitted::first`.
        first: u64,
        /// The edits it holds, where it is `Submitted::unanswered`.
        unanswered: Option<Unanswered>,
    },
    /// The content of a seal this replica takes whole (`take_heard_seal`).
    Sealed(HeardSeal),
    FastForwardMerge {
        from: Option<CommitId>,
        to: CommitId,
    },
    Merge {
        base: Option<CommitId>,
        ours: CommitId,
        theirs: CommitId,
        unsealed: bool,
    },
}

enum AfterPublish<C> {
    Seal {
        /// Sealed next, on this one: what this device numbered past a `Boundary`.
        rest: Option<Sealing>,
        retry: bool,
        reply: Option<RequestId>,
        /// The stash this seal keeps as its second parent.
        kept: Option<CommitId>,
        /// The order it holds, and the session state as of it.
        through: u64,
        state: Vec<u8>,
    },
    /// The holder merged a head moved from elsewhere into what it holds: a seal like any other,
    /// whose session state keeps the identities of what the merge left as it was
    /// (be-block-model's `spliced`), so an edit made before the merge and numbered after it lands.
    /// `onto` is the head merged into.
    Merged {
        onto: CommitId,
        value: C,
        through: u64,
        /// What the server numbered of it, when this device numbered the rest: the stash that
        /// holds just that, and the session state then. The server's journal starts from there,
        /// as it numbers other entries past it.
        numbered: Option<Numbered>,
    },
}

/// A commit holding just what the server numbered (`Boundary`): how far, and the session state.
#[derive(Clone)]
struct Numbered {
    commit: CommitId,
    through: u64,
    state: Vec<u8>,
}

/// What a replica held through an entry a commit is to hold by itself: the last the server
/// numbered, before it applied one only its device did, and each its device numbered though the
/// server had been sent it (`unanswered`). A seal holding both could be told apart from neither
/// order: the server's journal, which still holds the first, would be replayed and the seal merged
/// in on top, counting them twice. Sealed by itself, the server's part trims that journal, and what
/// the device numbered is sealed on it.
struct Boundary<C> {
    through: u64,
    content: C,
    /// The edits it adds, where the server was sent them (`Submitted::unanswered`).
    unanswered: Option<Unanswered>,
}

/// What a replica stashes of what it holds: the order through `sealed_through` and nothing else,
/// or its own edits besides, of which the server was sent those `unanswered` says.
struct Holding<C> {
    content: C,
    sealed_through: Option<u64>,
    unanswered: Option<Unanswered>,
}

/// What a holder kept of its order past its last seal before a merge (`stash_ordered`): the stash,
/// which stands for that order as a seal does, and the number it holds through.
struct Ordered {
    commit: CommitId,
    through: u64,
    /// The one of just the server's order, where this device numbered more.
    numbered: Option<Numbered>,
}

enum AfterStash<C> {
    Merge {
        value: C,
        expected: CommitId,
        base: Option<CommitId>,
        conflicts: Option<usize>,
        through: u64,
    },
    /// The server's order, before a merge (`Ordered`): it then asks how the head relates to
    /// that.
    Ordered { through: u64 },
    /// What this replica held, its order through `through`, kept before its replacement as
    /// "before restoring" when it `restores`: the replacement is stashed on top of it.
    Unsaved {
        /// What is stashed next, each on the one before.
        rest: VecDeque<Holding<C>>,
        content: C,
        restores: bool,
        through: u64,
        /// The first local edit it lacks.
        first: u64,
        reply: Option<RequestId>,
    },
    /// The replacement, stashed: the order takes it as a barrier.
    Replacement {
        replaced: CommitId,
        /// The order `replaced` holds.
        through: u64,
        /// The first local edit it lacks.
        first: u64,
        state: Vec<u8>,
        reply: Option<RequestId>,
    },
    /// What the replacement `by` dropped (`Replica::dropped`).
    Dropped { by: u64 },
}

/// A type's merge by parts, over the three contents, reading what it needs with the reader.
pub(crate) type PartsMerge<C> =
    fn(
        C,
        C,
        C,
        be_block_content::PartReader,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<MergeResult<C>, String>>>>;

/// The part reads an asynchronous merge asked for, and what answered them.
#[derive(Default)]
struct MergeReads {
    next: u64,
    asked: Vec<(u64, PartRef, u64, u64)>,
    answered: BTreeMap<u64, Result<Vec<u8>, String>>,
    /// The waker each pending read was last polled with: a combinator that polls only the
    /// children woken needs it woken when the answer comes.
    wakers: BTreeMap<u64, std::task::Waker>,
}

/// A part read of a merge that is out: the merge's own id for it, and how often it was tried.
struct MergeRead {
    id: u64,
    part: PartRef,
    offset: u64,
    length: u64,
    tries: u8,
}

/// What a merge goes on to do once it has merged.
enum MergeThen<C> {
    /// The head moved to `to` while this holder had work the server lacks: ours is what it
    /// confirmed.
    FastForward {
        from: Option<CommitId>,
        to: CommitId,
        through: u64,
    },
    Resume {
        base: Option<CommitId>,
        ours: CommitId,
        theirs: CommitId,
        unsealed: bool,
        ours_content: C,
        through: u64,
    },
}

/// How often a part read of a merge is tried before the merge gives up and reports it.
const MERGE_READ_TRIES: u8 = 3;

enum Wait<C> {
    /// Whether a seal heard is news on this replica's head, or one the head holds already.
    Judged {
        token: Token,
        seal: HeardSeal,
    },
    /// A merge by parts, polled again as the parts it asked for arrive: it never resolves
    /// without them.
    Merging {
        merge: std::pin::Pin<Box<dyn std::future::Future<Output = Result<MergeResult<C>, String>>>>,
        reads: std::rc::Rc<std::cell::RefCell<MergeReads>>,
        reading: BTreeMap<Token, MergeRead>,
        then: MergeThen<C>,
    },
    Reads {
        slots: Vec<Slot<C>>,
        then: Then,
    },
    Resume {
        token: Token,
    },
    Publish {
        token: Token,
        expected: Option<CommitId>,
        then: AfterPublish<C>,
    },
    Stash {
        token: Token,
        then: AfterStash<C>,
    },
    /// The content just loaded, while the parts its journal's operations name are read.
    Payloads {
        loaded: ReadContent<C>,
    },
    /// A seal, while the part its session state goes by is put (`journal_state`): what it
    /// publishes once it is.
    StatePut {
        hash: Hash,
        expected: Option<CommitId>,
        merging: Option<Merging>,
        content: Written,
        then: AfterPublish<C>,
    },
}

#[derive(Default)]
struct Reported {
    status: Option<Status>,
}

/// What a replica hands the one opened again in its place, of what its content's positions name.
struct Before<C: LiveEdit, H> {
    positions: Positions,
    /// What it had confirmed, which the edits it took are given again on.
    content: C,
    /// What it showed.
    visible: C,
    /// Its last local edit. What an editor sent after that was made on what the editor was shown.
    through: u64,
    /// As `Replica::before_restart`.
    before_restart: Option<(u64, Positions, C)>,
    /// The reloads its editors were shown, and what they showed before each.
    reloads: u64,
    shown_reloads: BTreeMap<EditorId, u64>,
    shown_before: BTreeMap<u64, MadeOn<C>>,
    past: past::Past<C, H>,
}

/// The content a replica opened on, and the stored form it was decoded from, to be kept for a first
/// editor (`Replica::stored_form`).
struct ReadContent<C> {
    content: C,
    stored: Option<be_block_content::Stored>,
}

/// Content edits were made on, with those made on it since, which each is carried from.
struct MadeOn<C> {
    content: C,
    /// Its positions are not those of what is visible now, so that an edit made on it may name
    /// other text there: each is carried over, not only one that would be lost.
    renumbered: bool,
    /// How often what is visible had changed (`Replica::changes`) when both last held the same.
    in_step: Option<u64>,
}

/// The edits the host gives a replica again.
struct Given<C> {
    /// What they were made on (`opening.kept-on`), when they may name positions.
    on: Option<MadeOn<C>>,
    /// The last of them when the replica before this one says; otherwise they end as the host says
    /// (`all_resent`).
    through: u64,
}

pub(crate) struct Replica<C: LiveEdit, H> {
    id: ReplicaId,
    content_type: Uuid,
    client: ClientId,
    tag: SessionTag,
    /// What this replica's submissions name it, kept across its reopenings.
    origin: u64,
    from_file: Option<FromFileFn>,
    parts_merge: Option<PartsMerge<C>>,
    fold: Option<Fold<C>>,
    /// Whether the type has a signed log, folded or not.
    has_log: bool,
    /// The entries of the block's signed log this replica heard or read, by place, each id once
    /// at its first place, folded onto what it describes.
    signed_log: crate::editor::HeldLog,
    /// What it describes with a type's log: the content as last described, with the log's
    /// entries before the place it names folded onto it, which the log's next entries fold onto
    /// in turn while the content stays as it is.
    folded: Option<(C, u64)>,
    /// Entries of the log heard or read since it last described.
    log_grew: bool,
    /// The log's length as last read.
    log_size: u64,
    /// Whether this replica read its log yet, which follows it.
    log_read: bool,
    /// Appends an editor asked for, by the token of the call: the editor and its token.
    appends: BTreeMap<Token, (EditorId, u64)>,
    /// Reads of the log, by the token of the call: the editor and its token, or none for the
    /// replica's own as it opens.
    log_reads: BTreeMap<Token, Option<(EditorId, u64)>>,
    /// Calls replicas of the block before this one made for editors, by the epoch and token
    /// they were made under, whose answers this one hands on (`late`, `Carried::asks`).
    asked_before: BTreeMap<(u64, Token), EditorAsk>,
    state: SessionState,
    /// The order applied so far.
    confirmed: C,
    /// `confirmed` with this replica's own edits not yet numbered on top.
    visible: C,
    /// What it submitted that has not come back numbered, in order.
    pending: VecDeque<Sent<C>>,
    unsent: VecDeque<Unsent<C::Op>>,
    /// The tentative layer: every open tentative gesture's edits, in the order made, shown on
    /// top of `unsent` and never submitted until the last of them ends.
    tentative: Vec<Held<C::Op>>,
    /// `visible` without the layer, while it holds edits, once something needed it: what an
    /// ordinary edit's undo step is recorded against, and what is stashed or read.
    beneath: Option<C>,
    /// Which editor messages the open tentative gestures hold, followed as the host follows them.
    holds: Holds,
    /// How this replica's tentative layer reaches its peers (`SessionMessage::Held`).
    told: held::Told,
    /// Each peer's tentative layer previewed here, by client: shown in this order above this
    /// replica's own unconfirmed edits and beneath its own tentative layer, never written.
    peer_layers: held::PeerLayers<C::Op>,
    /// The peers whose layer was too large to show here, and which: none of it shows, nor of an
    /// earlier one, until a newer layer.
    unpreviewed: BTreeMap<ClientId, u64>,
    /// The peers asked for their layer whole (`SessionMessage::HeldAgain`), and which layer.
    asked_layers: BTreeMap<ClientId, u64>,
    /// The open tentative gestures this replica ended itself (an edit of theirs did not carry
    /// over a restart, a replacement took what they moved): their edits are dropped until their
    /// editors end them.
    voided: BTreeSet<GestureId>,
    /// The held message being taken, and its gesture.
    held_now: Option<(GestureId, u64)>,
    /// The undo being taken cancelled the layer, which is all it does.
    undo_spent: bool,
    in_flight: u64,
    /// How many seals it heard: one after a submission went trimmed the journal that had no room
    /// for it, whichever of the seal and the refusal is heard first.
    seals_heard: u64,
    covered: bool,
    /// The last sequence number of the order applied.
    applied: u64,
    /// Entries numbered past `applied + 1`, until those before them arrive.
    ahead: BTreeMap<u64, SessionOp>,
    log: VecDeque<Logged<C::Op>>,
    /// The head, and the sequence of the order it holds, with the session state as of it.
    base: Option<CommitId>,
    sealed: u64,
    sealed_state: Vec<u8>,
    /// Each origin's highest `through` the order holds, and the sequence holding it: carried in
    /// the journal's base and in reloads (`wire::BaseState`), so a replica opened again knows its
    /// own edits after the entries that held them were trimmed.
    origins: BTreeMap<u64, (u64, Count)>,
    /// What `origins` had before each change since the seal, with the sequence that changed it:
    /// a journal that starts there has them as of then (`origins_at`).
    origins_before: Vec<(u64, u64, Option<(u64, Count)>)>,
    /// Each origin's highest `through` in an entry the order passed over (below a barrier):
    /// a peer's layer committing as those edits leaves, as one the order holds does.
    passed_origins: BTreeMap<u64, u64>,
    /// How far the heads being merged hold edits the server never answered, by their origin
    /// (`Resume::Merge`): once merged the order holds them as if it had numbered them, and passes
    /// over a copy that comes.
    merging_unanswered: Vec<(u64, u64)>,
    /// The seals heard and not taken yet, in the order they came: past what this replica
    /// applied, or while the state's part or the content of the first is read.
    heard_seals: VecDeque<HeardSeal>,
    /// The last of `heard_seals` was the answer of a resume: taken, the holder asks again, as the
    /// head may hold more than the seal.
    resuming_past_seal: bool,
    /// The content of a heard seal that could not be read.
    seal_read_retry: Retry,
    /// Asks to be opened again on the server's journal, from the first (`rejoin`, or a join the
    /// host made that failed) until it is.
    rejoin_retry: Retry,
    /// It neither submits nor seals until it is opened again (`rejoin`).
    rejoining: bool,
    /// The head this replica last published, whose content it holds.
    published: Option<CommitId>,
    /// A head moved while something held back taking it (`reconcile_held_back`).
    reconcile_after: bool,
    /// The last entry applied that the server numbered; entries only this device numbered
    /// come after it, never before.
    server_through: u64,
    /// The stash that holds the server's order past the last seal, while a merge goes from it.
    ordered: Option<Ordered>,
    /// What is sealed first, each by itself, oldest first: the unsealed entries the server
    /// numbered, as they stood when the first only this device numbered came after them, and each
    /// of those whose edits the server was sent (`Boundary`).
    boundaries: VecDeque<Boundary<C>>,
    /// Stashes the order kept, which the holder's seals take as second parents, oldest first.
    keep: Vec<CommitId>,
    /// The restarts this holder submitted that have not come back: it seals none meanwhile.
    reloading: Vec<OpId>,
    /// Reloads waiting for the part their state goes by (`submit_reloads`): seals wait for
    /// them as for those in `reloading`.
    reloads_putting: VecDeque<PendingReload>,
    /// While a journal is opened (`load`, `loaded`): the commits its reloads name, loaded afresh,
    /// which a restart replayed carries what came after its seal onto (`carried_from_seal`), and a
    /// replacement replaces the content with. Those other than the journal's base are read before
    /// replay (`journal_reload_commits`); the base, the content opened on, is added in `loaded`.
    reload_commits: BTreeMap<CommitId, C>,
    /// The content opened on, while the commits its journal's reloads name are read.
    opened_content: Option<ReadContent<C>>,
    /// The stored form `visible` was decoded from, for the first editor to decode too rather than
    /// have it all encoded again, and until when it waits for one: none once an editor has it or
    /// `visible` is anything but what it holds.
    stored_form: Option<(be_block_content::Stored, u64)>,
    /// The last barrier applied.
    replaced_at: u64,
    dropped: Vec<Dropped<C>>,
    /// When keeping what was dropped is tried again, once that failed.
    dropped_retry: Retry,
    /// The counter of this replica's last submission, from a random start: ids never repeat.
    counter: u64,
    /// What earlier openings carried over a restart of the local edits this one is given again,
    /// oldest first (`opening.carried`): each is made in place of those it holds, which were
    /// made on content the restart replaced.
    carried: VecDeque<CarriedEdit>,
    /// The last local edit one made so holds.
    carried_through: u64,
    /// The most local edits (`Submitted::through`) of this replica's origin the order holds.
    own_through: u64,
    /// Own entries the order numbered since the last seal, with what each holds of the local
    /// edits: how many the head holds once a seal holds them.
    own_numbered: VecDeque<(u64, u64)>,
    presence: BTreeMap<(ClientId, Uuid), Vec<u8>>,
    /// The peers whose presence has arrived in full (`SessionMessage::Shown`), whatever it
    /// holds.
    heard: BTreeSet<ClientId>,
    shown: BTreeMap<Uuid, Vec<u8>>,
    presence_changed: bool,
    channel: Vec<PeerMessage>,
    incompatible: bool,
    diverged: bool,
    unreadable: Option<String>,
    /// `Status::misread`.
    misread: Option<Misread>,
    /// `Status::gone`.
    gone: bool,
    /// The opening's read was not to be had yet (`LoadError::NotYet`): the replica stays
    /// unopened and runs its jobs as an unreadable one does, on no content, until the host
    /// closes it and opens another once the head moves or the connection comes back.
    not_yet: bool,
    history: H,
    /// What undos, redos, moves and cancelled undo groups edited, by the number of the local edit
    /// each was, while the host may give that again: made once more then, not worked out from
    /// steps that hold it already.
    stepped: BTreeMap<u64, Stepped<C::Op>>,
    /// The last local edit that `history` holds from the replica before this one, which made it.
    history_through: u64,
    /// The last of this device's edits the order held as `history` began: it holds none of those.
    history_from: u64,
    editors: BTreeMap<EditorId, bool>,
    acknowledged: BTreeMap<EditorId, u64>,
    /// Editors attached that wait for `resent` before they are sent their snapshot, and
    /// nothing of the content until then.
    holding: BTreeSet<EditorId>,
    /// The hash of the snapshot each editor was told last, encoded, while nothing told it
    /// since changed what it shows: a replica opened again in this one's place (`carry`) does
    /// not tell an editor a snapshot it holds already.
    snapshots_shown: BTreeMap<EditorId, be_lib_parts::Hash>,
    /// How many times other content (a merge, a head, a restart; not a replacement) landed with
    /// editors attached since the replica opened: each editor's snapshot names it, and each
    /// says once it was shown one (`FromEditor::Shown`).
    reloads: u64,
    /// The reloads each editor said it was shown, from its snapshot on attaching: an edit it
    /// sends while that is behind `reloads` was made on what it showed before.
    shown_reloads: BTreeMap<EditorId, u64>,
    /// What the editors showed before each reload, by the reloads before it, with the edits
    /// made on it since, while an editor has not said it was shown a later one: what an edit
    /// of theirs made on it is carried from (`carried_from`). Only those some editor
    /// may still be showing are kept (`prune_shown`); none after a replacement, which drops
    /// them.
    shown_before: BTreeMap<u64, MadeOn<C>>,
    /// `shown_reloads` of the replica before this one, until its editors are attached here.
    shown_then: BTreeMap<EditorId, u64>,
    /// How often what is visible changed.
    changes: u64,
    /// Editors said to have fallen further behind than `shown_before` reaches, each once.
    fell_behind: BTreeSet<EditorId>,
    projected: Settling<C>,
    landed: Vec<(Landed<C::Op>, Option<EditorId>)>,
    resnapshot: bool,
    /// What the content describes itself as may have changed since the host was last told.
    described: bool,
    /// Whether this step sends an editor the content, which then waits for nothing more: what
    /// the content describes itself as is told a step later (`describe`).
    showing: bool,
    jobs: VecDeque<Job<C>>,
    waiting: Option<Wait<C>>,
    tokens: Token,
    now: u64,
    /// Its last events (submits, their answers, the order's entries, leases, answers for an
    /// earlier opening), newest last, at most `TRACED`: said with its status only once an edit
    /// it submitted has waited `STUCK` for its number (`Unjournaled::recent`), which is how a
    /// stuck submission names what it waited on without a log in its path.
    trace: VecDeque<String>,
    owes_since: Option<u64>,
    last_edit: Option<u64>,
    /// When this replica made the first edit no seal holds yet: a holder's pause is timed from
    /// it, not from when the order brought the edit back.
    edited_since: Option<u64>,
    opened_journal: Option<Journal>,
    /// The seal made on the head it opened at, which the server took before the journal was
    /// trimmed (`opening.sealed-head`): taken once the journal is replayed.
    sealed_head: Option<be_sdk_type_api::SealedHead>,
    /// The part of an operation whose put failed.
    put_retry: Retry,
    /// A merge that could not read its parts or be published.
    merge_retry: Retry,
    /// A holder's seal that failed (its block's key not on this device while offline, say).
    seal_retry: Retry,
    /// A start over the server's journal is not heard to have taken (`start_over`).
    start_over_retry: Retry,
    /// The order's last number in a seal the server refused for good: no other is made until
    /// the order goes past it, as it would hold the same.
    seal_refused_at: Option<u64>,
    /// The head the merge refused there went into: nor is it made into that one again.
    merge_refused_onto: Option<CommitId>,
    /// `Status::uncombined`, until a seal is taken.
    uncombined: bool,
    /// The bytes of the order since the last seal.
    ordered_bytes: usize,
    restarted_at: Option<CommitId>,
    lost_edits: Option<LostEdits>,
    /// The order a holder it follows started over, without entries this replica had applied
    /// (`Carried::lost_edits`).
    order_dropped: bool,
    /// The run of the order it is in. A new one starts as the session starts over, which may use
    /// its numbers again (`restarted`), and as it merges in a head, which no number brings in: of
    /// two seals of an order, the one of the later run, or of one run the one of the later
    /// number, holds all the other does.
    run: Run,
    /// The name of the order it opened on, when it cannot go on in it: the journal holds what this
    /// replica could not read (edits of other formats, a part or a commit gone). Its holder starts
    /// the order over from its head (`start_over`), and it is none once a seal says it took.
    starts_over: Option<u64>,
    /// The run of the server's order it left as it started that over in no session: where what the
    /// server was sent may be numbered (`sent_in`).
    left_run: Option<Run>,
    /// How many local edits, counted across openings, the head holds.
    sealed_taken: u64,
    /// How many local edits (an editor's messages, the host's changes) this replica has taken
    /// since it opened, applied or dropped, which its status reports (`Status::taken`): the
    /// host keeps each one it sent past that count to give again should the replica reopen.
    taken: u64,
    /// How the local edits it takes are numbered across its openings (`opening.numbering`).
    numbering: be_block_session::Numbering,
    /// What the content's positions are counted from (`status.positions`,
    /// `wire::BaseState::positions`).
    positions: Positions,
    /// A commit it is on that waits in this device's outbox, where the server's journal is not.
    head_kept: Option<CommitId>,
    /// Whether the server has it since, heard before this replica was loaded.
    head_sent: bool,
    /// The last such, sent or not, which the session's order goes on beside until this replica is
    /// on another or the order starts from it.
    head_beside: Option<CommitId>,
    /// The last replacement the order holds past the seal.
    replaced_by: Option<Replaced>,
    /// The last head another's seal made of the order that this replica took as its own unread,
    /// so this device may not hold it.
    head_unread: Option<CommitId>,
    /// What the edits this replica is given again were made on (`opening.kept-on`).
    kept_on: Option<Positions>,
    /// The commit of that loaded afresh, when no replica before this one holds its content.
    kept_content: Option<C>,
    /// The replica before this one, until this one loaded.
    before: Option<Before<C, H>>,
    given: Option<Given<C>>,
    /// Until the host gave this replica every edit it kept (`all_resent`).
    resending: bool,
    /// Its editors were told of a `STALE_EDIT`, which is said once.
    told_stale: bool,
    /// What this replica had confirmed before it last restarted, and its positions, while an edit
    /// made on that, the last of them numbered this, is not in the order: the host may not have
    /// heard yet what became of them.
    before_restart: Option<(u64, Positions, C)>,
    /// Whether the host is to be told what the edits not yet numbered are on `positions`
    /// (`tell_carried`).
    untold: bool,
    /// The last local edit the server was sent of this origin, by an earlier opening
    /// (`opening.kept-submitted`) or this one, and how far a base that no longer names the origin
    /// leaves its edits possibly sent.
    kept_submitted: u64,
    uncertain_through: u64,
    /// `Opening::unanswered`, until it loaded.
    opened_unanswered: Vec<(u64, u64)>,
    /// Whether a base this replica took was full and did not name its origin: aged out of it.
    aged_out: bool,
    /// Whether the journal opened on holds an entry of this origin: how far the order holds its
    /// edits is known exactly then, whatever the base names.
    own_in_journal: bool,
    /// The first local edit that replaces the content and has not landed yet: none taken since
    /// counts as in the order until it lands or fails.
    replacing_from: Option<u64>,
    /// Which opening this is (`Opened::epoch`), said with every status.
    epoch: u64,
    sealing: bool,
    /// The last head this replica was told of while another held the lease, left to that
    /// holder: taken once the lease comes here, should the holder not have taken it first.
    unheld_head: Option<CommitId>,
    closing: Option<u64>,
    loaded: bool,
    released: bool,
    reported: Reported,
    ranges: Vec<RangeRead>,
    /// Editors' range reads a replica of the block before this one made, by the epoch their
    /// part reads were made under, filling from those answers (`late`, `Carried::ranges`).
    ranges_before: Vec<(u64, RangeRead)>,
    /// Parts this replica asked the host to put, by the token of the call.
    puts: BTreeMap<Token, Putting>,
    /// This replica's operations too large to submit inline, by the hash of their bytes.
    uploads: HashMap<Hash, Upload>,
    /// Session states too large for a journal's base to carry inline, by the hash of their
    /// bytes, as the parts they are put as (`journal_state`): those a seal or a rebase waits
    /// for, and the last seal's, which a rebase on it names again.
    state_parts: HashMap<Hash, Upload>,
    /// A rebase of the journal waiting for the part its state goes by, by the state's hash.
    rebase_putting: Option<Hash>,
    /// The bytes of operations sent by their part that this replica put or read, until it has
    /// applied them and nothing pending names them.
    payloads: HashMap<PartRef, Vec<u8>>,
    /// Payload parts being read, by the token of the call.
    reading: BTreeMap<Token, PartRef>,
    /// Reads of parts that failed, how often, and when each is tried again.
    read_failures: HashMap<PartRef, u32>,
    read_retry: HashMap<PartRef, u64>,
    /// What the server lacks of the edits made here (`ToEditor::Lacking`).
    lacking: Lacking,
    /// The journal opened on is this device's own, numbered offline (`opening.journal-kept`).
    journal_kept: bool,
    /// What commits of the block this device keeps (`opening.commits-kept`).
    commits_kept: be_sdk_type_api::KeptCommits,
    /// The refused commits this device holds (`opening.refused-commits`).
    refused_commits: Vec<CommitId>,
    /// The server's head as this device last heard it, read beside `base` on opening when
    /// commits are kept (`opening.server-head`), until the content's own is loaded.
    server_head: Option<Option<CommitId>>,
    /// The account this device signs in as (`opening.account`): what it added is what a
    /// restart shows as still sending.
    account: Uuid,
    /// The session state past which a seal restarts the order, when a test lowered it
    /// (`opening.restart-limit`); `restart_limit()` otherwise.
    restart_limit: Option<usize>,
    out: Vec<Effect>,
}

impl<C, H> AnyReplica for Replica<C, H>
where
    C: LiveEdit + Merge + Clone + Default,
    H: Recorder<C>,
{
    fn start(&mut self, out: &mut Vec<Effect>) {
        // The clients already in the session it opens in never join it as this replica sees
        // it (`adopt`): each is told what this one shows as of now, `Shown` after it, as a
        // joiner is. In a made-up session the host sends nothing to peers, and the replica
        // opened again once the join answers tells them then.
        let present: Vec<ClientId> = self
            .state
            .clients()
            .into_iter()
            .filter(|client| *client != self.client)
            .collect();
        for client in present {
            self.show_presence_to(client);
        }
        match (self.base, self.server_head) {
            // What the commits kept add over the server's head is read with them.
            (Some(head), Some(server)) => {
                self.read(vec![Some(head), server], Then::Load { stored: None })
            }
            (Some(head), None) => self.read(vec![Some(head)], Then::Load { stored: None }),
            (None, _) => self.load(ReadContent {
                content: C::default(),
                stored: None,
            }),
        }
        self.run(out);
    }

    fn input(&mut self, now: u64, input: Input, out: &mut Vec<Effect>) {
        self.now = self.now.max(now);
        match input {
            Input::Read { token, result } => self.answer_read(token, result),
            Input::PartRead { token, result } => self.answer_part_read(token, result),
            Input::PartPut { token, result } => self.answer_part_put(token, result),
            Input::Appended { token, result } => {
                if let Some((editor, token)) = self.appends.remove(&token) {
                    self.tell_editor(editor, &ToEditor::Appended { token, result });
                }
            }
            Input::LogRead { token, result } => self.answer_log_read(token, result),
            // While the replica loads, or jobs wait, what is logged waits behind them: the
            // editors attached meanwhile are attached by a job, and would not hear it.
            Input::Logged { .. } if !self.loaded || !self.jobs.is_empty() => {
                self.jobs.push_back(Job::Input(input));
            }
            Input::Logged { size, items } => self.logged(size, items),
            Input::Refused(entries) => {
                let editors: Vec<EditorId> = self.editors.keys().copied().collect();
                for editor in editors {
                    self.tell_editor(editor, &ToEditor::Refused(entries.clone()));
                }
            }
            Input::Resumed { token, result } => self.answer_resume(token, result),
            Input::Message {
                from: Endpoint::Peer(from),
                bytes,
                ..
            } => self.jobs.push_back(Job::Heard {
                from,
                message: wire::decode(&bytes),
            }),
            Input::Sequenced(ops) => {
                self.note(|| {
                    let entries: Vec<String> = ops
                        .iter()
                        .map(|op| format!("{}:{}.{}", op.sequence, op.id.origin, op.id.counter))
                        .collect();
                    format!("sequenced {}", entries.join(" "))
                });
                for op in ops {
                    self.jobs.push_back(Job::Ordered(op));
                }
            }
            // Asked for at once, whatever waits: a replica that could not read what it opened on
            // may read what the join brings. One that asked itself asks again already.
            Input::RejoinFailed => {
                if self.rejoin_retry.at.is_none() {
                    self.rejoin_retry.failed(self.now);
                }
            }
            Input::Submitted { counter, outcome } => {
                self.note(|| format!("answered {counter}: {outcome:?}"));
                self.answer_submitted(counter, outcome)
            }
            Input::Drained { refused, commits } => {
                self.lacking.drained(refused, &commits);
                if let Some(head) = self.head_kept.take_if(|head| commits.contains(head)) {
                    self.head_sent = !refused && self.base == Some(head);
                    self.tell_head_sent();
                }
            }
            Input::Head(
                event @ (HeadEvent::Published { .. }
                | HeadEvent::Rejected { .. }
                | HeadEvent::Refused { .. }
                | HeadEvent::Stashed { .. }
                | HeadEvent::Failed { .. }),
            ) => self.answer_head(event),
            input => self.jobs.push_back(Job::Input(input)),
        }
        self.run(out);
    }

    fn tick(&mut self, now: u64, out: &mut Vec<Effect>) {
        self.now = self.now.max(now);
        let due: Vec<PartRef> = self
            .read_retry
            .iter()
            .filter(|(_, at)| self.now >= **at)
            .map(|(part, _)| *part)
            .collect();
        for part in due {
            self.read_retry.remove(&part);
        }
        self.stored_form.take_if(|(_, until)| self.now >= *until);
        self.resume_load();
        if self.put_retry.take_due(self.now) {
            self.flush();
        }
        if self.start_over_retry.take_due(self.now) {
            self.start_over();
        }
        // Read again as the jobs run (`run`).
        self.seal_read_retry.take_due(self.now);
        self.submit_not_taken(false);
        if self.rejoin_retry.take_due(self.now) {
            self.ask_rejoin();
        }
        if self.merge_retry.take_due(self.now) {
            // The holder reconciles; any other replica leaves that to the holder.
            if self.is_holder() {
                self.jobs.push_back(Job::Reconcile);
            }
        }
        self.dropped_retry.take_due(self.now);
        let due = self.commit_at().is_some_and(|at| self.now >= at);
        if due && !self.sealing {
            self.sealing = true;
            self.jobs.push_back(Job::Seal {
                sealing: Sealing::Due,
                reply: None,
            });
        }
        self.run(out);
        // Not left for a wake at the time this one came (`wake_at`), which the host has seen to.
        self.describe();
        out.append(&mut self.out);
    }

    fn wake_at(&self) -> Option<u64> {
        self.in_step_at()
            .into_iter()
            .chain(self.read_retry.values().copied())
            .chain(self.stored_form.as_ref().map(|(_, until)| *until))
            // Once a submission is stuck its status says what the replica heard (`recent`),
            // which a wake then reports, as nothing else may happen to report it.
            .chain(self.stuck_at().filter(|at| *at > self.now))
            .chain(self.describes().then_some(self.now))
            .min()
    }

    fn in_step_at(&self) -> Option<u64> {
        let seal = match self.sealing {
            true => None,
            false => self.commit_at(),
        };
        seal.into_iter()
            .chain(self.put_retry.at)
            .chain(self.start_over_retry.at)
            .chain(self.merge_retry.at)
            .chain(self.seal_read_retry.at)
            .chain(self.dropped_retry.at)
            .chain(self.pending.iter().filter_map(|sent| sent.not_taken.at))
            .chain(self.rejoin_retry.at)
            .chain(self.closing.map(|since| since + CLOSING_PATIENCE))
            .min()
    }

    fn released(&self) -> bool {
        self.released
    }

    fn carry(&mut self, epoch: u64) -> Carried {
        let reads = std::mem::take(&mut self.log_reads)
            .into_iter()
            .filter_map(|(call, read)| {
                let (editor, token) = read?;
                Some((call, EditorAsk::LogRead { editor, token }))
            });
        let puts = std::mem::take(&mut self.puts)
            .into_iter()
            .filter_map(|(call, put)| match put {
                Putting::Editor { editor, token } => {
                    Some((call, EditorAsk::PartPut { editor, token }))
                }
                // The replica's own, put again when it next goes out: an operation's by `flush`,
                // a session state's by the next seal (`journal_state`).
                Putting::Operation(_) | Putting::State(_) => None,
            });
        let appends = std::mem::take(&mut self.appends)
            .into_iter()
            .map(|(call, (editor, token))| (call, EditorAsk::Append { editor, token }));
        // A detaching editor drops what it asked (`Input::Detach`), which bounds what carries.
        let asks = std::mem::take(&mut self.asked_before)
            .into_iter()
            .map(|((epoch, call), ask)| (epoch, call, ask))
            .chain(
                reads
                    .chain(puts)
                    .chain(appends)
                    .map(|(call, ask)| (epoch, call, ask)),
            )
            .collect();
        // A content request's range goes: the host asks the next replica again. A detaching
        // editor drops its own (`Input::Detach`).
        let ranges = std::mem::take(&mut self.ranges_before)
            .into_iter()
            .chain(
                std::mem::take(&mut self.ranges)
                    .into_iter()
                    .map(|range| (epoch, range)),
            )
            .filter(|(_, range)| range.editor().is_some())
            .collect();
        let before = match self.loaded {
            true => {
                let mut history = std::mem::take(&mut self.history);
                history.drop_layer();
                let through = self.edit_number().max(self.history_through);
                let mut shown_reloads = std::mem::take(&mut self.shown_then);
                shown_reloads.append(&mut self.shown_reloads);
                Some(Before {
                    positions: self.positions,
                    content: std::mem::take(&mut self.confirmed),
                    visible: std::mem::take(&mut self.visible),
                    // Yet to be given them all, it says of where they end what it was told.
                    through: self.given.as_ref().map_or(through, |given| given.through),
                    before_restart: self.before_restart.take(),
                    reloads: self.reloads,
                    shown_reloads,
                    shown_before: std::mem::take(&mut self.shown_before),
                    past: past::Past {
                        history,
                        stepped: std::mem::take(&mut self.stepped),
                        from: self.history_from,
                        through,
                        order: self.run.order,
                        applied: self.applied,
                        own: self.own_through,
                    },
                })
            }
            false => self.before.take(),
        };
        Carried {
            snapshots_shown: std::mem::take(&mut self.snapshots_shown),
            editor_calls: crate::lacking::EditorCalls { asks, ranges },
            lost_edits: self.order_dropped,
            before: before.map(|before| Box::new(before) as Box<dyn Any>),
            ..self.lacking.carry()
        }
    }

    fn late(&mut self, now: u64, epoch: u64, input: Input, out: &mut Vec<Effect>) {
        self.now = self.now.max(now);
        self.note(|| format!("answered for epoch {epoch}: {}", input_kind(&input)));
        // A part read is made for a range, never carried as an ask, so it fills ranges alone.
        if let Input::PartRead { token, result } = &input {
            self.part_read_late(epoch, *token, result);
            return self.run(out);
        }
        let call = match &input {
            Input::LogRead { token, .. }
            | Input::PartPut { token, .. }
            | Input::Appended { token, .. } => *token,
            _ => return,
        };
        match (self.asked_before.remove(&(epoch, call)), input) {
            // Only the editor takes the page: this replica read the log afresh, and a page read
            // before it opened may hold what a redaction since took out.
            (Some(EditorAsk::LogRead { editor, token }), Input::LogRead { result, .. }) => {
                self.tell_editor(editor, &ToEditor::LogRead { token, result });
            }
            (Some(EditorAsk::PartPut { editor, token }), Input::PartPut { result, .. }) => {
                self.tell_editor(editor, &ToEditor::PartPut { token, result });
            }
            (Some(EditorAsk::Append { editor, token }), Input::Appended { result, .. }) => {
                self.tell_editor(editor, &ToEditor::Appended { token, result });
            }
            (ask, _) => debug_assert!(
                ask.is_none(),
                "a call carried as {ask:?} was answered as another kind"
            ),
        }
        self.run(out);
    }

    fn adopt(&mut self, mut carried: Carried) {
        self.snapshots_shown = std::mem::take(&mut carried.snapshots_shown);
        if carried.lost_edits && self.lost_edits.is_none() {
            let journal = self.opened_journal.as_ref();
            self.lost_edits = Some(LostEdits {
                since: journal.map_or(self.base, |journal| journal.base.commit),
            });
        }
        self.before = carried
            .before
            .take()
            .and_then(|before| before.downcast().ok())
            .map(|before| *before);
        let calls = std::mem::take(&mut carried.editor_calls);
        self.ranges_before = calls.ranges;
        self.asked_before = calls
            .asks
            .into_iter()
            .map(|(epoch, call, ask)| ((epoch, call), ask))
            .collect();
        self.lacking.adopt(carried);
        self.lacking
            .opened_with(self.commits_kept, &self.refused_commits);
    }
}

impl<C, H> Replica<C, H>
where
    C: LiveEdit + Merge + Clone + Default,
    H: Recorder<C>,
{
    pub(crate) fn new(opened: Opened) -> Self {
        let empty = C::default();
        let journal = opened.journal.as_ref();
        let run = journal.map_or(opened.first_run, |journal| journal.run);
        let kept = opened.commits_kept == be_sdk_type_api::KeptCommits::Outbox;
        let on_head = journal.is_none_or(|journal| journal.base.commit == opened.head);
        let head_kept = opened.head.filter(|_| kept && on_head);
        Self {
            id: opened.replica,
            content_type: opened.content_type,
            client: opened.client,
            tag: opened.tag,
            origin: opened.origin,
            from_file: opened.from_file,
            parts_merge: opened.parts_merge.as_ref().and_then(|merge| {
                let merge = merge.downcast_ref::<PartsMerge<C>>().copied();
                debug_assert!(merge.is_some(), "a merge by parts of another content type");
                merge
            }),
            fold: opened.fold.as_ref().and_then(|fold| {
                let fold = fold.downcast_ref::<Fold<C>>().copied();
                debug_assert!(fold.is_some(), "a fold of another content type");
                fold
            }),
            signed_log: crate::editor::HeldLog::default(),
            folded: None,
            has_log: opened.log,
            log_grew: false,
            log_size: 0,
            log_read: false,
            appends: BTreeMap::new(),
            log_reads: BTreeMap::new(),
            asked_before: BTreeMap::new(),
            state: opened.session,
            projected: Settling::new(empty.clone(), Vec::new()),
            sealed_state: Vec::new(),
            origins: BTreeMap::new(),
            origins_before: Vec::new(),
            passed_origins: BTreeMap::new(),
            merging_unanswered: Vec::new(),
            visible: empty.clone(),
            confirmed: empty,
            pending: VecDeque::new(),
            unsent: VecDeque::new(),
            tentative: Vec::new(),
            beneath: None,
            holds: Holds::default(),
            told: held::Told::default(),
            peer_layers: BTreeMap::new(),
            unpreviewed: BTreeMap::new(),
            asked_layers: BTreeMap::new(),
            voided: BTreeSet::new(),
            held_now: None,
            undo_spent: false,
            in_flight: 0,
            seals_heard: 0,
            covered: true,
            applied: 0,
            ahead: BTreeMap::new(),
            log: VecDeque::new(),
            base: opened.head,
            sealed: 0,
            heard_seals: VecDeque::new(),
            resuming_past_seal: false,
            seal_read_retry: Retry::default(),
            rejoin_retry: Retry::default(),
            rejoining: false,
            published: None,
            reconcile_after: false,
            server_through: 0,
            ordered: None,
            boundaries: VecDeque::new(),
            keep: Vec::new(),
            reloading: Vec::new(),
            reloads_putting: VecDeque::new(),
            reload_commits: BTreeMap::new(),
            opened_content: None,
            stored_form: None,
            replaced_at: 0,
            dropped: Vec::new(),
            dropped_retry: Retry::default(),
            // Leaves room for 2^48 submissions after it.
            counter: Uuid::new_v4().as_u64_pair().0 >> 16,
            carried: opened.carried.into(),
            carried_through: 0,
            own_through: 0,
            own_numbered: VecDeque::new(),
            presence: BTreeMap::new(),
            heard: BTreeSet::new(),
            shown: opened.shown,
            presence_changed: false,
            channel: Vec::new(),
            incompatible: false,
            diverged: false,
            unreadable: None,
            misread: None,
            gone: false,
            not_yet: false,
            history: H::default(),
            stepped: BTreeMap::new(),
            history_through: 0,
            history_from: 0,
            editors: BTreeMap::new(),
            acknowledged: BTreeMap::new(),
            holding: BTreeSet::new(),
            snapshots_shown: BTreeMap::new(),
            // Past those of any opening its editors were shown by before.
            reloads: opened.epoch << 32,
            shown_reloads: BTreeMap::new(),
            shown_before: BTreeMap::new(),
            shown_then: BTreeMap::new(),
            changes: 0,
            fell_behind: BTreeSet::new(),
            landed: Vec::new(),
            resnapshot: false,
            described: false,
            showing: false,
            jobs: VecDeque::new(),
            waiting: None,
            tokens: 0,
            now: opened.now,
            trace: VecDeque::new(),
            owes_since: None,
            last_edit: None,
            edited_since: None,
            order_dropped: false,
            run,
            starts_over: opened.starts_over.then_some(run.order),
            left_run: None,
            opened_journal: opened.journal,
            sealed_head: opened.sealed_head,
            put_retry: Retry::default(),
            merge_retry: Retry::default(),
            seal_retry: Retry::default(),
            start_over_retry: Retry::default(),
            seal_refused_at: None,
            merge_refused_onto: None,
            uncombined: false,
            ordered_bytes: 0,
            restarted_at: None,
            lost_edits: opened.lost_edits,
            taken: 0,
            sealed_taken: 0,
            numbering: opened.numbering,
            positions: Positions {
                commit: opened.head,
                restarts: 0,
            },
            head_kept,
            head_sent: false,
            head_beside: head_kept,
            head_unread: None,
            replaced_by: None,
            kept_on: opened.kept_on,
            kept_content: None,
            before: None,
            given: None,
            resending: true,
            told_stale: false,
            before_restart: None,
            untold: false,
            kept_submitted: opened.kept_submitted,
            opened_unanswered: opened.unanswered,
            uncertain_through: 0,
            aged_out: false,
            own_in_journal: false,
            replacing_from: None,
            epoch: opened.epoch,
            sealing: false,
            unheld_head: None,
            closing: None,
            loaded: false,
            released: false,
            reported: Reported::default(),
            ranges: Vec::new(),
            ranges_before: Vec::new(),
            puts: BTreeMap::new(),
            uploads: HashMap::new(),
            state_parts: HashMap::new(),
            rebase_putting: None,
            payloads: HashMap::new(),
            reading: BTreeMap::new(),
            read_failures: HashMap::new(),
            read_retry: HashMap::new(),
            lacking: Lacking::default(),
            journal_kept: opened.journal_kept,
            commits_kept: opened.commits_kept,
            refused_commits: opened.refused_commits,
            server_head: (opened.commits_kept == be_sdk_type_api::KeptCommits::Outbox
                && opened.server_head != opened.head)
                .then_some(opened.server_head),
            account: opened.account,
            restart_limit: opened
                .restart_limit
                .map(|limit| usize::try_from(limit).unwrap_or(usize::MAX)),
            out: Vec::new(),
        }
    }

    fn run(&mut self, out: &mut Vec<Effect>) {
        loop {
            // A seal that came due as the order brought work back starts now: the host ticks
            // only when its clock moves.
            if !self.sealing
                && self.seal_would_settle()
                && self.commit_at().is_some_and(|at| self.now >= at)
            {
                self.sealing = true;
                self.jobs.push_back(Job::Seal {
                    sealing: Sealing::Due,
                    reply: None,
                });
            }
            self.flush_editors();
            if self.released {
                break;
            }
            if self.loaded {
                self.take_heard_seal();
                self.keep_dropped();
            }
            if self.rejoins() {
                self.answer_seals();
            }
            if self.closing.is_some() && self.waiting.is_none() && self.settled_to_close() {
                self.closing = None;
                self.jobs.push_front(Job::Release);
                self.jobs.push_front(Job::Seal {
                    sealing: Sealing::Due,
                    reply: None,
                });
            }
            let Some(job) = self.jobs.front() else {
                break;
            };
            if self.waiting.is_some() && !(self.sealing_out() && job.passes_a_seal()) {
                break;
            }
            // The order's next entry waits for the parts it names, and so does all that came
            // after it.
            if let Job::Ordered(op) = job {
                if self.awaits_heard_seal() {
                    // Asked to close behind it, it waits no longer than for its own edits.
                    let mut waiting = self.jobs.iter();
                    if waiting.any(|job| matches!(job, Job::Input(Input::Close))) {
                        self.closing.get_or_insert(self.now);
                    }
                    break;
                }
                let missing = self.missing_parts(op);
                if !missing.is_empty() {
                    let backing_off = missing
                        .iter()
                        .any(|part| self.read_retry.contains_key(part));
                    if !backing_off {
                        for part in missing {
                            self.read_payload(part);
                        }
                    }
                    break;
                }
            }
            let Some(job) = self.jobs.pop_front() else {
                break;
            };
            self.job(job);
        }
        self.tell_layer();
        self.prune_payloads();
        self.tell_lacking();
        self.tell_carried();
        self.report();
        out.append(&mut self.out);
    }

    /// Answers the seals asked of a replica that waits to be opened again, which seals nothing:
    /// the host opens it once they are answered, and what the order brings before them may wait
    /// for a seal this replica takes no more (`awaits_heard_seal`).
    fn answer_seals(&mut self) {
        let mut asked = Vec::new();
        self.jobs.retain(|job| match job {
            Job::Input(Input::Seal { id, .. })
            | Job::Seal {
                reply: Some(id), ..
            } => {
                asked.push(*id);
                false
            }
            _ => true,
        });
        for id in asked {
            self.reply(id, Answer::Sealed);
        }
    }

    /// Whether a replica asked to close may seal and go: the order brought back what it
    /// submitted, or it waited long enough, or is to be opened again and does neither until then.
    fn settled_to_close(&self) -> bool {
        let settled = self.unreadable.is_some()
            || !self.loaded
            || self.diverged
            || self.rejoins()
            || (self.jobs.is_empty()
                && self.pending.is_empty()
                && self.unsent.is_empty()
                && !self.owes_dropped()
                && self.reloading.is_empty()
                && self.reloads_putting.is_empty());
        settled
            || self
                .closing
                .is_some_and(|since| self.now >= since + CLOSING_PATIENCE)
    }

    /// The part an entry needs before it applies (`needed_part`) that this replica has yet to
    /// read.
    fn missing_parts(&self, op: &SessionOp) -> Vec<PartRef> {
        let Some(part) = Submitted::decode(&op.payload)
            .and_then(|submitted| needed_part(op.base, op.floor, &submitted.entry))
        else {
            return Vec::new();
        };
        if op.sequence <= self.applied || self.payloads.contains_key(&part) {
            return Vec::new();
        }
        vec![part]
    }

    /// Whether it waits for a seal, or a stash of what a replacement replaces, which the order and
    /// the editors go on beside (`passes_a_seal`).
    fn sealing_out(&self) -> bool {
        matches!(
            self.waiting,
            Some(
                Wait::Publish {
                    then: AfterPublish::Seal { .. },
                    ..
                } | Wait::StatePut {
                    then: AfterPublish::Seal { .. },
                    ..
                } | Wait::Stash {
                    then: AfterStash::Unsaved { .. }
                        | AfterStash::Replacement { .. }
                        | AfterStash::Dropped { .. },
                    ..
                }
            )
        )
    }

    fn putting(&self) -> bool {
        self.uploads
            .values()
            .any(|upload| matches!(upload, Upload::Putting))
    }

    /// What an operation encoded as `bytes` goes as: the bytes, or for one too large to relay
    /// the part they were put as. None until that part is put, which this starts.
    fn payload_of(&mut self, bytes: Vec<u8>) -> Option<Payload> {
        if bytes.len() <= largest_inline() {
            return Some(Payload::Inline(bytes));
        }
        let hash = Hash::of(&bytes);
        match self.uploads.get(&hash) {
            Some(Upload::Put(part)) => {
                let part = *part;
                self.uploads.remove(&hash);
                self.payloads.insert(part, bytes);
                Some(Payload::Part(part))
            }
            Some(Upload::Putting) => None,
            None => {
                let token = self.token();
                self.out.push(Effect::PutPart {
                    replica: self.id,
                    token,
                    bytes,
                });
                self.puts.insert(token, Putting::Operation(hash));
                self.uploads.insert(hash, Upload::Putting);
                None
            }
        }
    }

    /// The operation `payload` carries, once its bytes are here.
    fn operation(&self, payload: &Payload) -> Option<C::Op> {
        let bytes = match payload {
            Payload::Inline(bytes) => bytes,
            Payload::Part(part) => self.payloads.get(part)?,
        };
        C::decode_operation(bytes).ok()
    }

    fn read_payload(&mut self, part: PartRef) {
        if self.reading.values().any(|reading| *reading == part) {
            return;
        }
        let token = self.token();
        self.out.push(Effect::ReadPart {
            replica: self.id,
            token,
            part,
            offset: 0,
            length: part.length(),
        });
        self.reading.insert(token, part);
    }

    fn answer_payload(&mut self, part: PartRef, result: Result<Vec<u8>, String>) {
        match result {
            Ok(bytes) => {
                self.payloads.insert(part, bytes);
                self.read_failures.remove(&part);
            }
            Err(error) => {
                let failures = self.read_failures.entry(part).or_default();
                *failures += 1;
                let failures = *failures;
                if failures == 3 {
                    self.error(format!("an operation's part could not be read: {error}"));
                }
                let wait = (READ_RETRY_INTERVAL << (failures - 1).min(6)).min(READ_RETRY_CEILING);
                self.read_retry.insert(part, self.now + wait);
            }
        }
        self.resume_load();
    }

    /// Opening goes on once no part it reads is on its way: with what it still lacks read
    /// again, or with what comes after the parts (`load`).
    fn resume_load(&mut self) {
        if self.reading.is_empty()
            && let Some(Wait::Payloads { .. }) = &self.waiting
            && let Some(Wait::Payloads { loaded }) = self.waiting.take()
        {
            self.load(loaded);
        }
    }

    /// Drops the bytes of payload parts once nothing waiting or pending names them. Nothing
    /// goes while the replica waits: what it waits for may apply them.
    fn prune_payloads(&mut self) {
        if self.payloads.is_empty() || self.waiting.is_some() {
            return;
        }
        let mut named: HashSet<PartRef> = self.reading.values().copied().collect();
        named.extend(self.pending.iter().filter_map(|sent| sent.payload.part()));
        for job in &self.jobs {
            if let Job::Ordered(op) = job
                && let Some(part) =
                    Submitted::decode(&op.payload).and_then(|submitted| submitted.entry.part())
            {
                named.insert(part);
            }
        }
        self.payloads.retain(|part, _| named.contains(part));
    }

    fn put_answered(&mut self, hash: Hash, result: Result<PartRef, String>) {
        match result {
            Ok(part) => {
                self.put_retry.failures = 0;
                self.uploads.insert(hash, Upload::Put(part));
                self.jobs.push_back(Job::Unblocked);
            }
            Err(error) => {
                self.uploads.remove(&hash);
                self.error(format!(
                    "an edit too large to submit inline could not be put: {error}"
                ));
                // Kept, and put again after a while, when it next goes out.
                if !self.unsent.is_empty() || !self.reloads_putting.is_empty() {
                    self.put_retry.failed(self.now);
                }
            }
        }
    }

    /// When the holder commits what it owes: after a quiet spell, at most `COMMIT_INTERVAL`
    /// after it started owing, or at once when the order grew past `JOURNAL_BYTES`.
    fn commit_at(&self) -> Option<u64> {
        // No due seal while a merge cannot be made or published: it would publish on the old base
        // and be rejected at each tick until the merge's timer fires. The work stays in the
        // journal. Nor one the server refused as it stands (`refused`).
        if self.merge_retry.failures > 0
            || self.owes_dropped()
            || self.rejoins()
            || self.seal_refused_at == Some(self.applied)
        {
            return None;
        }
        let since = self.owes_since?;
        // A seal that failed is tried again on its own timer, not at each pause.
        if let Some(at) = self.seal_retry.at {
            return Some(at);
        }
        if self.ordered_bytes >= JOURNAL_BYTES || !self.keep.is_empty() {
            return Some(since);
        }
        let quiet = self.last_edit.map_or(since, |edited| edited.max(since)) + QUIET_INTERVAL;
        Some(quiet.min(since + COMMIT_INTERVAL))
    }

    fn alone(&self) -> bool {
        self.state
            .clients()
            .iter()
            .all(|participant| *participant == self.client)
    }

    fn is_holder(&self) -> bool {
        self.state.is_holder(self.client)
    }

    /// Notes that the order holds `origin`'s local edits through `through` at `at`, which this
    /// replica learned from the entry `sequence`.
    fn note_origin(&mut self, origin: u64, through: u64, at: Count, sequence: u64) {
        let noted = self.origins.get(&origin).copied();
        if noted.is_none_or(|(held, _)| through >= held) {
            self.origins_before.push((sequence, origin, noted));
            self.origins.insert(origin, (through, at));
        }
    }

    /// The run of the server's order that may hold what the server was sent and never answered.
    fn sent_in(&self) -> Run {
        self.left_run.unwrap_or(self.run)
    }

    /// Notes that a commit holds edits the server never answered, how far by their origin, which
    /// the order holds so from `at` on.
    fn hold_unanswered(&mut self, unanswered: &[(u64, u64)], at: u64) {
        for (origin, through) in unanswered.iter().copied() {
            self.note_origin(origin, through, (self.run.number, at), at);
            if origin == self.origin {
                self.own_through = self.own_through.max(through);
            }
        }
    }

    /// How far the order held each origin's local edits through `sequence`, no earlier than the
    /// seal.
    fn origins_at(&self, sequence: u64) -> BTreeMap<u64, (u64, Count)> {
        let mut origins = self.origins.clone();
        for (at, origin, before) in self.origins_before.iter().rev() {
            if *at > sequence {
                match before {
                    Some(before) => origins.insert(*origin, *before),
                    None => origins.remove(origin),
                };
            }
        }
        origins
    }

    /// Whether every replica passes over `entry` of `origin` (`held_by`).
    fn holds_already(&self, origin: u64, edits: (u64, u64), entry: &Entry) -> bool {
        held_by(&self.origins, origin, edits, entry)
    }

    /// Whether some local edit through `through` waits here to be sent or numbered.
    fn waits_from(&self, through: u64) -> bool {
        let sent = self.pending.iter().filter(|sent| sent.operation.is_some());
        sent.map(|sent| sent.first)
            .chain(self.unsent.iter().map(|unsent| unsent.first))
            .any(|first| first <= through)
    }

    /// The session started over (`restarts`), which starts a new run.
    fn restarted(&mut self) {
        self.positions.restarts += 1;
        self.run.number += 1;
    }

    /// Asks the host to open this replica again on the server's journal, which holds what it is
    /// to go on from: it neither submits nor seals until then. Nothing in a session the host made
    /// up, which joins the server's as it can.
    fn rejoin(&mut self) {
        if self.state.is_made_up() {
            return;
        }
        self.rejoining = true;
        self.ask_rejoin();
    }

    /// Asks the host to join the session again, and again after a while until it opens this
    /// replica on what the join answers.
    fn ask_rejoin(&mut self) {
        self.out.push(Effect::Rejoin {
            replica: self.id,
            epoch: self.epoch,
        });
        self.rejoin_retry.failed(self.now);
    }

    /// Whether it waits to be opened again (`rejoin`).
    fn rejoins(&self) -> bool {
        self.rejoining
    }

    /// The holder starts the order over from its head, without what the journal holds that it
    /// could not read, under a name no order had: a seal of the one before that waits on a device
    /// away is then merged, not taken for held by its number. Tried again on each head it
    /// publishes, and on a timer, until the server's journal is heard to start there: the server
    /// takes no such trim once its head moved, and one may not reach it, or the device not have
    /// the base's parts at hand to send it. What is typed waits meanwhile (`flush`).
    fn start_over(&mut self) {
        let Some(left) = self.starts_over else {
            return;
        };
        if !self.is_holder() || self.rejoins() {
            return;
        }
        if self.run.order == left {
            self.left_run = self.state.is_made_up().then_some(self.run);
            self.run = Run {
                order: Uuid::new_v4().as_u64_pair().0,
                number: 0,
            };
        }
        self.rebase_journal();
        // On no commit, or in a session the host made up, no server is asked.
        if self.base.is_some() && !self.state.is_made_up() {
            self.start_over_retry.failed(self.now);
        }
    }

    /// `content`, the type's session state, with how far the order holds each origin as of
    /// `sequence`, and `unanswered`: the most recently numbered `BaseState::KEPT_ORIGINS` of them.
    fn base_state(
        &self,
        content: Vec<u8>,
        part: Option<PartRef>,
        sequence: u64,
        unanswered: &[(u64, u64)],
    ) -> Vec<u8> {
        let mut origins = self.origins_at(sequence);
        for (origin, held) in unanswered {
            let noted = origins.entry(*origin).or_default();
            *noted = (*noted).max((*held, (self.run.number, sequence)));
        }
        let mut origins: Vec<(u64, u64, Count)> = origins
            .into_iter()
            .map(|(origin, (through, at))| (origin, through, at))
            .collect();
        origins.sort_by_key(|(origin, _, at)| std::cmp::Reverse((*at, *origin)));
        origins.truncate(crate::wire::BaseState::KEPT_ORIGINS);
        crate::wire::BaseState {
            content,
            part,
            origins,
            positions: self.positions,
        }
        .encode()
    }

    /// Takes the origins a base or reload of `commit` carries, this replica's own included, and
    /// what its positions are counted from, and answers the type's session state in it; none when
    /// it does not decode.
    /// `at_most` is the sequence the state is had at.
    fn adopt_base_state(
        &mut self,
        bytes: &[u8],
        at_most: u64,
        commit: Option<CommitId>,
    ) -> Option<Vec<u8>> {
        let state = crate::wire::BaseState::decode(bytes)?;
        let before = self.positions;
        self.positions = Positions {
            commit: match state.content.is_empty() && state.part.is_none() {
                true => commit,
                false => state.positions.commit,
            },
            restarts: self.positions.restarts.max(state.positions.restarts),
        };
        self.untold |= self.positions != before;
        let full = state.origins.len() >= crate::wire::BaseState::KEPT_ORIGINS;
        self.aged_out = full
            && !state
                .origins
                .iter()
                .any(|(origin, ..)| *origin == self.origin);
        for (origin, through, at) in state.origins {
            self.note_origin(origin, through, at, at_most);
            if origin == self.origin {
                self.own_through = self.own_through.max(through);
            }
        }
        match state.part {
            // Read before the journal was replayed (`journal_parts`).
            Some(part) => self.payloads.get(&part).cloned(),
            None => Some(state.content),
        }
    }

    /// The base state a journal starts from with `state`, the session state as of `sequence`,
    /// and the parts it names: a state too large to carry inline goes by the part it is put as,
    /// as a reload's does. While that part is put, the hash of the state it waits for.
    fn journal_state(
        &mut self,
        state: Vec<u8>,
        sequence: u64,
        unanswered: &[(u64, u64)],
    ) -> Result<(Vec<u8>, Vec<PartRef>), Hash> {
        if state.len() <= largest_inline() {
            return Ok((
                self.base_state(state, None, sequence, unanswered),
                Vec::new(),
            ));
        }
        let hash = Hash::of(&state);
        match self.state_parts.get(&hash) {
            Some(Upload::Put(part)) => {
                let part = *part;
                Ok((
                    self.base_state(Vec::new(), Some(part), sequence, unanswered),
                    vec![part],
                ))
            }
            Some(Upload::Putting) => Err(hash),
            None => {
                let token = self.token();
                self.out.push(Effect::PutPart {
                    replica: self.id,
                    token,
                    bytes: state,
                });
                self.puts.insert(token, Putting::State(hash));
                self.state_parts.insert(hash, Upload::Putting);
                Err(hash)
            }
        }
    }

    /// The part a journal's state goes by was put, or could not be: the seal or rebase that
    /// waited for it goes on, or is tried again later.
    fn state_put(&mut self, hash: Hash, result: Result<PartRef, String>) {
        let waits =
            matches!(&self.waiting, Some(Wait::StatePut { hash: waits, .. }) if *waits == hash);
        let rebase = self.rebase_putting == Some(hash);
        match result {
            Ok(part) => {
                self.state_parts.insert(hash, Upload::Put(part));
                if waits
                    && let Some(Wait::StatePut {
                        expected,
                        merging,
                        content,
                        then,
                        ..
                    }) = self.waiting.take()
                {
                    self.publish(expected, merging, content, then);
                }
                if rebase && !self.released {
                    self.rebase_putting = None;
                    self.rebase_journal();
                }
            }
            Err(error) => {
                self.state_parts.remove(&hash);
                self.error(format!(
                    "a session state too large to carry inline could not be put: {error}"
                ));
                // The seal is tried again on its timer; the next seal rebases the journal.
                if waits && let Some(Wait::StatePut { then, .. }) = self.waiting.take() {
                    self.publish_failed(then);
                }
                if rebase {
                    self.rebase_putting = None;
                }
            }
        }
        self.prune_state_parts();
    }

    /// Keeps only the state parts something waits for, and the last seal's.
    fn prune_state_parts(&mut self) {
        // What waits may go by more than the one it waits for.
        if matches!(&self.waiting, Some(Wait::StatePut { .. })) {
            return;
        }
        let sealed = Hash::of(&self.sealed_state);
        let rebase = self.rebase_putting;
        self.state_parts
            .retain(|hash, _| Some(*hash) == rebase || *hash == sealed);
    }

    /// Starts the journal from this holder's base: its last commit, the sequence it holds, and
    /// the session state as of it.
    fn rebase_journal(&mut self) {
        let (state, parts) = match self.journal_state(self.sealed_state.clone(), self.sealed, &[]) {
            Ok(base) => base,
            Err(hash) => {
                self.rebase_putting = Some(hash);
                return;
            }
        };
        self.rebase_putting = None;
        self.out.push(Effect::Rebase {
            replica: self.id,
            epoch: self.epoch,
            journal: JournalStart {
                commit: self.base,
                sequence: self.sealed,
                state,
                run: self.run,
                parts,
            },
        });
    }

    /// Counts a local edit as taken as its job runs (`taken`), with the held operations of a
    /// tentative layer that commits as it does, before it (`Holds`). A message a tentative
    /// gesture holds is not a local edit.
    fn take(&mut self, job: &Job<C>) -> (bool, Took) {
        let took = match job {
            Job::Input(Input::Message {
                from: Endpoint::Editor(editor),
                bytes,
                ..
            }) => self
                .holds
                .message(*editor, FromEditor::decode(bytes).as_ref()),
            Job::Input(Input::Change {
                change: Change::Undo,
                ..
            }) => self.holds.undo(),
            Job::Input(Input::Detach { editor }) => self.holds.detach(*editor),
            _ => Took::default(),
        };
        let local = took.this == This::Counted
            && matches!(
                job,
                Job::Input(
                    Input::Message {
                        from: Endpoint::Editor(_),
                        ..
                    } | Input::Change { .. }
                )
            );
        self.taken += took.counted.len() as u64 + u64::from(local);
        (local, took)
    }

    /// The number of the local edit just taken.
    fn edit_number(&self) -> u64 {
        self.numbering.number(self.taken)
    }

    fn job(&mut self, job: Job<C>) {
        let base = self.taken;
        let (local, took) = self.take(&job);
        self.follow(&job, took, base);
        self.run_job(job, local);
        self.held_now = None;
        self.undo_spent = false;
    }

    /// Does what a job did to the tentative gestures (`take`), before the job itself runs, and
    /// whatever its editor may: their ends, their beginnings, and the layer committing. `base`
    /// is how many local edits were taken before it, after which a committing layer's come.
    fn follow(&mut self, job: &Job<C>, took: Took, base: u64) {
        if let (
            This::Held(serial),
            Some(gesture),
            Job::Input(Input::Message {
                from: Endpoint::Editor(_),
                ..
            }),
        ) = (took.this, took.gesture, job)
        {
            self.held_now = Some((gesture, serial));
        }
        if matches!(
            job,
            Job::Input(Input::Change {
                change: Change::Undo,
                ..
            })
        ) && took.undone
        {
            // Undo while the layer is held cancels all of it, as Escape would, and is spent.
            // The open gestures stay open in `Holds`, voided, until their editors end them
            // (`Holds::undo`), but hold nothing: the history no longer holds a layer, so a
            // second undo or a redo meanwhile is an ordinary one.
            let _ = self.history.undo(&self.visible);
            self.undo_spent = true;
            for gesture in took.voided {
                if self.voided.insert(gesture) {
                    self.gesture_ended(gesture);
                }
            }
            if !std::mem::take(&mut self.tentative).is_empty() {
                self.layer_changed();
                self.rebuild_visible();
            }
            return;
        }
        let layer = base + took.counted.len() as u64;
        if took.settled && self.numbering.number(layer) <= self.history_through {
            // The history holds the layer's step from when it settled before.
            for held in &self.tentative {
                self.history.void(held.gesture);
            }
        }
        let mut dropped = false;
        for (gesture, committed) in &took.ended {
            self.voided.remove(gesture);
            match committed {
                true => self.history.commit(*gesture),
                false => {
                    // A tentative gesture's edits were never written: they leave the layer.
                    let _ = self.history.cancel(&self.visible, *gesture);
                    let before = self.tentative.len();
                    self.tentative.retain(|held| held.gesture != *gesture);
                    dropped |= self.tentative.len() != before;
                }
            }
        }
        if dropped {
            self.layer_changed();
        }
        if took.settled {
            self.commit_layer(base, &took.counted, dropped);
        } else if dropped {
            self.rebuild_visible();
        }
        if let Some(gesture) = took.opened {
            // An undo group open under its name commits first.
            self.history.commit(gesture);
            self.history.begin(gesture, GestureKind::Tentative);
        }
    }

    /// The last open tentative gesture ended: the edits of those that committed leave the
    /// layer, in the order made, for the end of the ordinary path, taken after the first `base`
    /// in the order of `counted`. They stay where they show, so are not applied again unless
    /// some cannot go (the order holds them already, or they were kept across a stop that
    /// outdated them).
    fn commit_layer(&mut self, base: u64, counted: &[u64], mut rebuild: bool) {
        let whole = self.layer_to_tell();
        let layer = std::mem::take(&mut self.tentative);
        self.beneath = None;
        let mut queued = false;
        let mut through = None;
        for Held {
            serial, operation, ..
        } in layer
        {
            let rank = counted.iter().position(|counted| *counted == serial);
            debug_assert!(
                rank.is_some(),
                "a held edit its layer's commit does not count"
            );
            let Some(rank) = rank else {
                rebuild = true;
                continue;
            };
            let number = self.numbering.number(base + 1 + rank as u64);
            if number <= self.own_through {
                rebuild = true;
                continue;
            }
            if number <= self.uncertain_through {
                self.lacking.add_dropped(C::encode_operation(&operation));
                self.error(UNCERTAIN_EDIT);
                rebuild = true;
                continue;
            }
            let operation = match self.carried_over(number) {
                None => operation,
                Some(carried) => {
                    rebuild = true;
                    let carried = carried.and_then(|carried| self.given_again(carried));
                    match carried {
                        Some(carried) => carried,
                        None => continue,
                    }
                }
            };
            let last = number.max(self.carried_through);
            self.queue(operation, number, last);
            queued = true;
            through = Some(last);
        }
        self.tell_layer_committed(whole, through);
        if rebuild {
            self.rebuild_visible();
        }
        if queued {
            // The host is told of the content without the layer, which holds these from now on.
            self.described = true;
            self.edited_since.get_or_insert(self.now);
            self.last_edit = Some(self.now);
            self.flush();
        }
    }

    /// An edit made at `at` in the open tentative gesture `gesture`, its message held under
    /// `serial`: shown on top, told to the other editors, and kept in the layer.
    fn hold(
        &mut self,
        gesture: GestureId,
        serial: u64,
        operation: C::Op,
        origin: Option<EditorId>,
        record: bool,
        at: u64,
    ) -> bool {
        if self.diverged {
            self.error(DIVERGED);
            return false;
        }
        // Its gesture ended here: what it moved is gone, so the edit applies as nothing. Its
        // editor, told the gesture ended, lets the edit go itself (`EditorMirror`).
        if self.voided.contains(&gesture) {
            return false;
        }
        if record {
            let own = (!self.peer_layers.is_empty()).then(|| self.own_visible());
            self.history.record(
                own.as_ref().unwrap_or(&self.visible),
                &operation,
                origin,
                Some(gesture.id),
                at,
            );
        }
        if !self.layered() {
            self.beneath = Some(self.visible.clone());
        }
        self.visible.apply(&operation);
        let unsettled = self.unsettled() + 1;
        self.journal(
            Journaled::Edited {
                operation: operation.clone(),
                unsettled,
            },
            origin,
        );
        if self.tentative.is_empty() {
            self.start_layer();
        }
        self.tentative.push(Held {
            gesture,
            serial,
            operation,
        });
        self.tell_held_edit();
        true
    }

    /// Ends the open tentative gesture `gesture` here: its edits could not be kept. It stays
    /// open, dropping what it edits, until its editor, told, ends it. A gesture that committed
    /// and waits for the rest only loses its edits.
    fn void(&mut self, gesture: GestureId) {
        self.history.void(gesture);
        let before = self.tentative.len();
        self.tentative.retain(|held| held.gesture != gesture);
        if self.tentative.len() != before {
            self.layer_changed();
        }
        if self.holds.open().contains(&gesture) && self.voided.insert(gesture) {
            self.gesture_ended(gesture);
        }
    }

    /// Drops every undo step: the content was replaced. The open tentative gestures stay open,
    /// to end as their editors end them, but the layer is gone with what it moved.
    fn clear_history(&mut self) {
        self.history.clear();
        self.history_through = 0;
        let open = self.holds.open().to_vec();
        for gesture in &open {
            self.history.begin(*gesture, GestureKind::Tentative);
        }
        let held = !std::mem::take(&mut self.tentative).is_empty();
        for gesture in open {
            if self.voided.insert(gesture) {
                self.gesture_ended(gesture);
            }
        }
        if held {
            self.layer_changed();
            self.rebuild_visible();
        }
    }

    /// Tells the editor of `gesture` this replica ended it, keeping none of its edits: after
    /// what landed before, so the editor knows the edits of the gesture still unanswered are
    /// dropped (`EditorMirror`). Editors are told what landed at the end of every job, so
    /// this matters for a gesture ended within a job after an edit of it landed there (a
    /// restart whose carrying drops it, a replacement), not for an undo's.
    fn gesture_ended(&mut self, gesture: GestureId) {
        let Some(editor) = gesture.editor else {
            return;
        };
        if self.editors.contains_key(&editor) {
            self.flush_landed();
            self.tell_editor(
                editor,
                &ToEditor::GestureEnded {
                    id: gesture.id,
                    cancelled: true,
                },
            );
        }
    }

    /// Tells the editor of the undo group `gesture` that an undo or redo committed it: its
    /// edits are a step of their own, and later ones are recorded outside it.
    fn group_committed(&mut self, gesture: GestureId) {
        let Some(editor) = gesture.editor else {
            return;
        };
        if self.editors.contains_key(&editor) {
            self.tell_editor(
                editor,
                &ToEditor::GestureEnded {
                    id: gesture.id,
                    cancelled: false,
                },
            );
        }
    }

    /// The content without the tentative layer: what is stashed, read or described, and what
    /// an ordinary edit made beneath the layer is recorded against.
    fn unheld(&mut self) -> &C {
        if !self.layered() {
            return &self.visible;
        }
        if self.beneath.is_none() {
            self.beneath = Some(self.layer_free());
        }
        self.beneath.as_ref().unwrap_or(&self.visible)
    }

    /// `confirmed` with this replica's own edits on top, but not the tentative layer.
    fn layer_free(&self) -> C {
        let mut content = self.confirmed.clone();
        for sent in &self.pending {
            if let Some(operation) = &sent.operation {
                content.apply(operation);
            }
        }
        for unsent in &self.unsent {
            content.apply(&unsent.operation);
        }
        content
    }

    fn run_job(&mut self, job: Job<C>, local: bool) {
        if self.unreadable.is_some() || self.not_yet {
            return self.job_while_unreadable(job);
        }
        if local
            && let Some(given) = &self.given
            && self.edit_number() > given.through
        {
            self.given = None;
        }
        // Given again after a reopening, and the order holds it already: it is not made twice,
        // but later ones were made on it.
        if local && self.edit_number() <= self.own_through {
            self.given_in_order(&job);
            return self.job_already_ordered(job);
        }
        if local && self.edit_number() <= self.uncertain_through {
            return self.job_uncertain(job);
        }
        if local && let Some(carried) = self.carried_over(self.edit_number()) {
            self.job_already_ordered(job);
            if let Some(operation) = carried
                && let Some(operation) = self.given_again(operation)
            {
                self.record_and_edit(operation, None, None, self.now);
            }
            return;
        }
        match job {
            Job::Input(input) => self.handle(input),
            Job::Heard { from, message, .. } => self.heard(from, message),
            Job::Ordered(op) => self.ordered(op),
            Job::Seal { sealing, reply } => self.seal(sealing, reply),
            Job::Reconcile => self.reconcile(),
            Job::Replace {
                content,
                restores,
                reply,
            } => self.replace(content, restores, reply),
            Job::Unblocked => self.flush(),
            Job::Release => self.release(),
        }
    }

    /// What the local edit `number`, given again, became as an earlier opening carried it over a
    /// restart (`carried`), none if none did: made with the first of those it holds, and nothing
    /// for the rest.
    fn carried_over(&mut self, number: u64) -> Option<Option<C::Op>> {
        if number <= self.carried_through {
            return Some(None);
        }
        while let Some(passed) = self
            .carried
            .pop_front_if(|carried| carried.through < number || carried.through <= self.own_through)
        {
            self.given_passed(&passed.operation);
        }
        let carried = self.carried.pop_front()?;
        self.carried_through = carried.through;
        Some(
            carried
                .operation
                .and_then(|operation| C::decode_operation(&operation).ok()),
        )
    }

    /// A local edit the order may hold already: it is dropped, its editor told, and a change
    /// answered so.
    fn job_uncertain(&mut self, job: Job<C>) {
        match job {
            Job::Input(Input::Message {
                from: Endpoint::Editor(editor),
                bytes,
                at,
            }) => match FromEditor::decode(&bytes) {
                Some(FromEditor::Operate { operation, .. }) => {
                    *self.acknowledged.entry(editor).or_default() += 1;
                    self.lacking.add_dropped(operation);
                    self.error(UNCERTAIN_EDIT);
                }
                Some(FromEditor::Gesture { .. } | FromEditor::Break) | None => {}
                Some(message) => self.handle_editor(editor, message, at),
            },
            Job::Input(Input::Change { id, .. }) => self.reply(id, Answer::Unsure),
            _ => {}
        }
    }

    /// A local edit the order already holds, given again: its editor counts it, a change is
    /// answered, and nothing is applied.
    fn job_already_ordered(&mut self, job: Job<C>) {
        match job {
            Job::Input(Input::Message {
                from: Endpoint::Editor(editor),
                bytes,
                at,
            }) => match FromEditor::decode(&bytes) {
                Some(FromEditor::Operate { .. }) => {
                    *self.acknowledged.entry(editor).or_default() += 1;
                }
                Some(FromEditor::Gesture { .. } | FromEditor::Break) | None => {}
                Some(message) => self.handle_editor(editor, message, at),
            },
            Job::Input(Input::Change { id, .. }) => self.reply(id, Answer::Changed(true)),
            _ => {}
        }
    }

    fn job_while_unreadable(&mut self, job: Job<C>) {
        match job {
            Job::Input(Input::Close) | Job::Release => self.release(),
            // Editors still come and go, and each is told the content will not open
            // (`snapshot_to`).
            Job::Input(
                input @ (Input::Attach { .. }
                | Input::Resent { .. }
                | Input::AllResent
                | Input::Detach { .. }),
            ) if !self.released => self.handle(input),
            Job::Input(Input::Change { id, .. }) => self.reply(id, Answer::Changed(false)),
            Job::Input(Input::Content { id }) | Job::Input(Input::Seal { id, .. }) => {
                self.reply(id, Answer::Unknown);
            }
            Job::Seal {
                reply: Some(id), ..
            }
            | Job::Replace {
                reply: Some(id), ..
            } => self.reply(id, Answer::Unknown),
            _ => {}
        }
        self.replace_settled();
    }

    fn release(&mut self) {
        if self.released {
            return;
        }
        // An entry it heard past one it lacks is the journal's alone.
        let whole = self.ahead.is_empty() && !self.rejoins();
        if self.loaded && self.is_holder() && self.alone() && self.is_clean() && whole {
            // The last one out restarts the session for free: whoever opens next loads the
            // commit afresh and the order starts over.
            // It counts as a restart, and keeps how far the order holds each origin's edits.
            self.restarted();
            let state = self.base_state(Vec::new(), None, self.sealed, &[]);
            self.out.push(Effect::Rebase {
                replica: self.id,
                epoch: self.epoch,
                journal: JournalStart {
                    commit: self.base,
                    sequence: 0,
                    state,
                    run: self.run,
                    parts: Vec::new(),
                },
            });
        }
        self.describe();
        self.out.push(Effect::Release { replica: self.id });
        self.released = true;
        for sent in std::mem::take(&mut self.pending) {
            if let Some(id) = sent.reply {
                self.reply(id, Answer::Unsure);
            }
        }
        for job in std::mem::take(&mut self.jobs) {
            self.take(&job);
            self.job_while_unreadable(job);
        }
    }

    fn handle(&mut self, input: Input) {
        match input {
            Input::Message {
                from: Endpoint::Editor(editor),
                bytes,
                at,
            } => {
                if let Some(message) = FromEditor::decode(&bytes) {
                    self.handle_editor(editor, message, at);
                }
                self.reported.status = None;
            }
            Input::Message {
                from: Endpoint::Host | Endpoint::Peer(_),
                ..
            } => {}
            Input::Attach {
                editor,
                editable,
                acknowledged,
            } => self.attach(editor, editable, acknowledged),
            Input::Resent { editor } => self.resent(editor),
            Input::AllResent => self.all_resent(),
            Input::Detach { editor } => {
                self.editors.remove(&editor);
                // Its open undo groups were written as they were made: each is kept as one
                // step. Its tentative gestures were cancelled as the detach was taken.
                self.history.commit_groups_of(editor);
                // What it asked is answered to no one, and carries to no next replica.
                self.log_reads
                    .retain(|_, read| read.is_none_or(|(asker, _)| asker != editor));
                self.appends.retain(|_, (asker, _)| *asker != editor);
                self.puts.retain(|_, put| {
                    !matches!(put, Putting::Editor { editor: asker, .. } if *asker == editor)
                });
                self.asked_before.retain(|_, ask| ask.editor() != editor);
                self.ranges.retain(|range| range.editor() != Some(editor));
                self.ranges_before
                    .retain(|(_, range)| range.editor() != Some(editor));
                self.acknowledged.remove(&editor);
                self.holding.remove(&editor);
                self.snapshots_shown.remove(&editor);
                self.shown_reloads.remove(&editor);
                self.fell_behind.remove(&editor);
                self.prune_shown();
                self.lacking.unfollow(editor);
            }
            Input::Head(HeadEvent::Moved { head }) => self.moved(head),
            Input::Logged { size, items } => self.logged(size, items),
            Input::Head(_)
            | Input::Read { .. }
            | Input::PartRead { .. }
            | Input::PartPut { .. }
            | Input::Appended { .. }
            | Input::LogRead { .. }
            | Input::Refused(_)
            | Input::RejoinFailed
            | Input::Resumed { .. }
            | Input::Submitted { .. }
            | Input::Sequenced(_)
            | Input::Drained { .. } => {}
            Input::Lease { session } => {
                self.note(|| "lease".to_owned());
                self.adopt(session);
                // A new lease is a new chance for a failed seal, and for a merge that failed: it
                // may have gone to a session this device has left, and what it brings in would be
                // missing from what is shown until its timer.
                self.seal_retry.settled();
                self.dropped_retry.at = None;
                if self.merge_retry.at.take().is_some() {
                    self.jobs.push_back(Job::Reconcile);
                }
                self.seal_refused_at = None;
                if self.state.is_made_up() {
                    self.drop_restarts();
                    // This device numbers it now, what the server never answered too.
                    let sent_in = self.sent_in();
                    for sent in self.pending.iter_mut().filter(|sent| sent.is_edit()) {
                        if std::mem::take(&mut sent.went) && sent.not_taken.at.is_none() {
                            sent.unanswered = Some(sent_in);
                            sent.not_taken.at = Some(self.now);
                        }
                    }
                    self.submit_not_taken(true);
                }
                self.flush();
            }
            Input::Sealed(seal) => {
                // The order it started over is the server's now.
                if seal.run.order == self.run.order {
                    self.starts_over.take_if(|left| *left != seal.run.order);
                }
                self.seals_heard += 1;
                self.heard_seals.push_back(seal);
                self.resuming_past_seal = false;
                self.take_heard_seal();
                self.submit_not_taken(false);
                self.flush();
            }
            Input::Claim => self.claim(),
            Input::Close => {
                self.closing.get_or_insert(self.now);
            }
            Input::Change { id, change } => self.change(id, change),
            Input::Content { id } => match C::LOADS {
                be_block_content::Loads::Whole => {
                    let bytes = self.unheld().encode();
                    self.reply(id, Answer::Content(bytes));
                }
                be_block_content::Loads::FirstPart => {
                    self.read_range(Reader::Content(id), 0, u64::MAX)
                }
            },
            Input::Seal { id, force } => self.jobs.push_front(Job::Seal {
                sealing: match force {
                    true => Sealing::Rekey,
                    false => Sealing::Due,
                },
                reply: Some(id),
            }),
        }
    }

    fn heard(&mut self, from: ClientId, message: Option<SessionMessage>) {
        let Some(message) = message else {
            self.incompatible = true;
            return;
        };
        match message {
            SessionMessage::Presence { kind, value } => {
                if from == self.client {
                    return;
                }
                let changed = match value {
                    Some(value) => self.presence.insert((from, kind), value.clone()) != Some(value),
                    None => self.presence.remove(&(from, kind)).is_some(),
                };
                self.presence_changed |= changed;
            }
            SessionMessage::Shown => {
                if from != self.client {
                    self.presence_changed |= self.heard.insert(from);
                }
            }
            SessionMessage::Channel { channel, payload } => {
                if from != self.client {
                    self.channel.push(PeerMessage {
                        from,
                        channel,
                        payload,
                    });
                }
            }
            SessionMessage::Held {
                layer,
                origin,
                from: start,
                to,
                operations,
                commits_through,
            } => self.heard_held(
                from,
                held::HeardHeld {
                    layer,
                    origin,
                    from: start,
                    to,
                    operations,
                    commits_through,
                },
            ),
            SessionMessage::HeldAgain => {
                if from != self.client {
                    self.answer_held_again(from);
                }
            }
        }
    }

    /// Takes a seal heard once this replica applied as far as it holds. One made on this
    /// replica's head holds what the replica does, so only the head's id changes. Any other
    /// brings in a head this replica never had (a merge): its content is read, under the
    /// session state it carries, unless this replica's head holds it already.
    ///
    /// One of another order says nothing of what this replica holds: that order's holder started
    /// it over without what this one had, or reads what this one could not. Nor does any while
    /// this replica cannot go on in the order it opened on. It opens again on the server's
    /// journal, which the holder can read.
    fn take_heard_seal(&mut self) {
        if self.rejoins() {
            return;
        }
        while let Some(seal) = self.heard_seals.front() {
            if seal.run.order != self.run.order || self.starts_over.is_some() {
                if self.state.is_made_up() {
                    // It compares with the head itself.
                    self.heard_seals.clear();
                    self.jobs.push_back(Job::Reconcile);
                    return;
                }
                self.order_dropped = self.starts_over.is_none() && self.applied > self.sealed;
                return self.rejoin();
            }
            // A seal of an earlier run counts numbers there: they name other entries here.
            let (run, sealed) = (self.run.number, self.sealed);
            let passed = seal.run.number < run || (seal.run.number == run && seal.through < sealed);
            if passed || self.published == Some(seal.head) {
                self.heard_seals.pop_front();
                continue;
            }
            if seal.through > self.applied || !self.holds_as_sealed(seal) {
                break;
            }
            let (head, through) = (seal.head, seal.through);
            self.heard_seals.pop_front();
            self.settle_at(head, through);
            self.head_unread = Some(head);
            if self.heard_seals.is_empty()
                && std::mem::take(&mut self.resuming_past_seal)
                && self.is_holder()
            {
                self.jobs.push_back(Job::Reconcile);
            }
        }
        let Some(seal) = self.heard_seals.front() else {
            return;
        };
        if seal.through > self.applied {
            return;
        }
        if self.waiting.is_some() || self.seal_read_retry.at.is_some() {
            return;
        }
        let part = seal
            .state
            .as_ref()
            .and_then(|state| crate::wire::BaseState::decode(state)?.part)
            .filter(|part| part.length() <= LARGEST_PART && !self.payloads.contains_key(part));
        if let Some(part) = part {
            // Read again on its timer when that fails; every answer comes back here (`run`).
            if !self.read_retry.contains_key(&part) {
                self.read_payload(part);
            }
            return;
        }
        let Some(seal) = self.heard_seals.pop_front() else {
            return;
        };
        if self.base == Some(seal.head) {
            return self.take_whole(seal);
        }
        let token = self.token();
        self.out.push(Effect::Resume {
            replica: self.id,
            token,
            local: self.base,
            on: self.base,
            replaced: None,
            sealed: self.sealed,
            run: self.run,
            remote: Some(seal.head),
        });
        self.waiting = Some(Wait::Judged { token, seal });
    }

    /// Whether this replica holds what `seal` does, identities and all: it was made on this
    /// replica's head in the run it is in, and a merge would have started another.
    fn holds_as_sealed(&self, seal: &HeardSeal) -> bool {
        seal.run == self.run && (seal.on == self.base || Some(seal.head) == self.base)
    }

    /// Reads the content of `seal`, which brings in a head this replica never had. One that comes
    /// without its session state is not for a replica on another head, and under one that a
    /// reload this replica applied came after, what it holds is not that reload's content with
    /// the head merged in: it opens again on the journal, which says both.
    fn take_whole(&mut self, seal: HeardSeal) {
        if seal.state.is_none() || self.replaced_at > seal.through {
            self.heard_seals.push_front(seal);
            return self.rejoin();
        }
        self.read(vec![Some(seal.head)], Then::Sealed(seal));
    }

    /// Whether `seal`, brought in from elsewhere, is news here: this replica's head is in its
    /// history. One this replica's head holds already is passed over, and one beside it is left
    /// to the merge of what this device keeps, which the replica opens again on.
    fn answer_judged(&mut self, seal: HeardSeal, result: Result<Resume, String>) {
        match result {
            Ok(Resume::FastForward { .. }) => self.take_whole(seal),
            Ok(resume) => {
                let on = self.base;
                self.note(|| format!("passed a seal {:?} over on {on:?}: {resume:?}", seal.head));
            }
            Err(error) => self.seal_unread(seal, error),
        }
    }

    /// Whether it left the session, which waits to be taken in behind what it waits for.
    fn session_ended(&self) -> bool {
        (self.jobs.iter())
            .any(|job| matches!(job, Job::Input(Input::Lease { session }) if session.is_made_up()))
    }

    /// A heard seal's content could not be read: tried again on a timer, as the order goes on
    /// from it. Once another was heard, the server let go of this one as that replaced it: the
    /// replica opens again on its journal, which starts from the newest, and what came after
    /// waits. In a session of this device's own no other is heard, and the replica compares with
    /// the head itself.
    fn seal_unread(&mut self, seal: HeardSeal, error: String) {
        self.error(error);
        if self.state.is_made_up() || self.session_ended() {
            self.heard_seals.clear();
            self.jobs.push_back(Job::Reconcile);
            return;
        }
        self.heard_seals.push_front(seal);
        // So may another seal.
        let behind = |job: &Job<C>| matches!(job, Job::Input(Input::Sealed(_)));
        if self.heard_seals.len() > 1 || self.jobs.iter().any(behind) {
            return self.rejoin();
        }
        self.seal_read_retry.failed(self.now);
    }

    /// Whether the order waits for a seal heard, whose content is still read: what it numbers
    /// after a merge landed is applied to the merge, so a seal that holds it holds the merge.
    fn awaits_heard_seal(&self) -> bool {
        self.heard_seals
            .front()
            .is_some_and(|seal| seal.through <= self.applied)
    }

    /// The content becomes `content`, `head`'s, which holds the order through `through`, with
    /// what was numbered after that applied again on top, but for what `content` holds of it: the
    /// edits of the origins `held` through the number there, one of which the order may number as
    /// a merge that holds it unanswered is on its way.
    fn take_sealed(
        &mut self,
        head: CommitId,
        through: u64,
        held: &[(u64, u64)],
        state: Vec<u8>,
        content: C,
    ) {
        let shown = self.leave_shown(false);
        let mut content = content;
        self.log.retain(|logged| {
            let holds =
                |(origin, held): &(u64, u64)| *origin == logged.origin && logged.through <= *held;
            logged.sequence <= through || !held.iter().any(holds)
        });
        for logged in self.log.iter().filter(|logged| logged.sequence > through) {
            content.apply(&logged.operation);
        }
        self.confirmed = content;
        self.misread = self.confirmed.misread();
        self.settle_at(head, through);
        self.sealed_state = state;
        self.merge_retry.settled();
        self.landed_anew(shown, false);
    }

    /// What every reload does before it lands: peers' layers, made on what it replaces, leave
    /// until their holders, reloaded too, tell them whole again. Answers what the editors
    /// show, which their edits sent before they are shown the reload are made on
    /// (`carried_from`); nothing for a replacement, which drops those.
    fn leave_shown(&mut self, replaces: bool) -> Option<C> {
        self.peer_layers.clear();
        self.asked_layers.clear();
        self.unpreviewed.clear();
        if !self.tentative.is_empty() {
            self.layer_changed();
        }
        (!replaces && !self.editors.is_empty()).then(|| self.visible.clone())
    }

    /// Shows the reload that landed, over what the editors showed before (`leave_shown`).
    fn landed_anew(&mut self, shown: Option<C>, renumbered: bool) {
        if let Some(content) = shown {
            let shown = MadeOn {
                content,
                renumbered,
                in_step: None,
            };
            self.shown_before.insert(self.reloads, shown);
            self.reloads += 1;
            self.prune_shown();
        }
        self.seal_if_owed();
        self.rebuild_visible();
        self.cover_if_settled();
        self.take_heard_seal();
        // The next edit goes while a seal is out too (`passes_a_seal`): left until the seal
        // lands, it would wait for the next edit to come.
        if self.waiting.is_none() || self.sealing_out() {
            self.flush();
        }
    }

    /// What `op` holds. One the server numbered while the head here waits in the outbox is in an
    /// order that lacks the head: sealed on that before it is sent, it is marked as what the
    /// server was sent is, and sealed by itself.
    fn submitted(&self, op: &SessionOp) -> Option<Submitted> {
        let submitted = Submitted::decode(&op.payload)?;
        let beside = op.received.is_some() && self.head_kept.is_some();
        Some(Submitted {
            unanswered: submitted.unanswered.or(beside.then_some(self.run)),
            ..submitted
        })
    }

    /// Notes who numbered `op`, about to be applied, and keeps what the server's order left when
    /// this device's own begins after it (`Boundary`).
    fn note_numbering(&mut self, op: &SessionOp, unanswered: bool) {
        if op.received.is_some() {
            self.server_through = op.sequence;
            return;
        }
        // A seal past what it applied of the server's order counts entries it did not hear, not
        // those this device numbers from here.
        if !std::mem::take(&mut self.heard_seals).is_empty() {
            self.jobs.push_back(Job::Reconcile);
        }
        let bounds = unanswered || self.applied == self.server_through;
        let last = self.boundaries.back().map(|boundary| boundary.through);
        // On a head this device may not hold, a seal says by itself what the server numbered.
        let unread = last.is_none() && self.base.is_some() && self.base == self.head_unread;
        if bounds && (unread || self.applied > last.unwrap_or(self.sealed)) {
            self.bound(None);
        }
    }

    /// Has a commit hold what it applied so far, before what comes after: the last entry by itself
    /// where the server was sent the edits it holds.
    fn bound(&mut self, unanswered: Option<Unanswered>) {
        self.boundaries.push_back(Boundary {
            through: self.applied,
            content: self.confirmed.clone(),
            unanswered,
        });
    }

    /// What the commit that holds the order through `through` adds of what the server was sent.
    fn unanswered_at(&self, through: u64) -> Option<Unanswered> {
        let mut boundaries = self.boundaries.iter();
        boundaries
            .find(|boundary| boundary.through == through)?
            .unanswered
    }

    /// The head, a seal or a reload's commit, holds the order through `sequence`, and with it
    /// what the order held of this replica's edits there.
    fn sealed_at(&mut self, sequence: u64) {
        self.sealed_taken = self.sealed_taken.max(self.own_through_at(sequence));
        self.own_numbered.retain(|(at, _)| *at > sequence);
        self.origins_before.retain(|(at, ..)| *at > sequence);
        if sequence == self.applied {
            self.sealed_state = self.confirmed.session_state();
        }
        self.sealed = sequence;
        // The holder that sealed this keeps what a replacement before it dropped (`keep_dropped`).
        let holder = self.is_holder();
        (self.dropped).retain(|dropped| dropped.own.is_some() || holder || dropped.by > sequence);
    }

    /// The head holds the order through `sequence` (`sealed_at`): forgets what it kept to apply
    /// on top of a reload before it.
    fn settle_at(&mut self, head: CommitId, sequence: u64) {
        self.sealed_at(sequence);
        self.base = Some(head);
        self.ordered = None;
        self.replaced_by = (self.replaced_by).filter(|replaced| replaced.sequence > sequence);
        self.boundaries
            .retain(|boundary| boundary.through > sequence);
        while self
            .log
            .front()
            .is_some_and(|logged| logged.sequence <= sequence)
        {
            self.log.pop_front();
        }
        self.ordered_bytes = 0;
    }

    fn reply(&mut self, id: RequestId, reply: Answer) {
        self.out.push(Effect::Answer { id, answer: reply });
    }

    fn error(&mut self, message: impl Into<String>) {
        self.out.push(Effect::Error {
            replica: self.id,
            message: message.into(),
        });
    }

    fn token(&mut self) -> Token {
        self.tokens += 1;
        self.tokens
    }

    fn written(&self, content: &C) -> Written {
        crate::written(content)
    }

    fn read(&mut self, commits: Vec<Option<CommitId>>, then: Then) {
        let slots = commits
            .into_iter()
            .map(|commit| match commit {
                Some(commit) => {
                    let token = self.token();
                    self.out.push(Effect::Load {
                        replica: self.id,
                        token,
                        commit,
                        first_part: C::LOADS == be_block_content::Loads::FirstPart,
                    });
                    Slot::Waiting(token)
                }
                None => Slot::Ready(C::default()),
            })
            .collect();
        self.waiting = Some(Wait::Reads { slots, then });
        self.finish_reads();
    }

    fn answer_read(&mut self, token: Token, result: Result<be_block_content::Stored, LoadError>) {
        // Not to be had now: an opening stops waiting on the read and stays unopened
        // (`not_yet`), loading nothing, as the host opens another replica once the head moves or
        // the connection comes back. Its jobs go on as an unreadable one's do, on no content:
        // one asked to close closes rather than wait behind a read no one will answer. Anything
        // else fails as it would.
        let opening = matches!(
            &self.waiting,
            Some(Wait::Reads {
                then: Then::Load { .. } | Then::ReloadCommits { .. } | Then::KeptOn,
                slots,
            }) if slots.iter().any(|slot| matches!(slot, Slot::Waiting(waiting) if *waiting == token))
        );
        if opening && matches!(result, Err(LoadError::NotYet(_))) {
            self.waiting.take();
            self.opened_content.take();
            self.reload_commits.clear();
            self.not_yet = true;
            return;
        }
        let Some(Wait::Reads { slots, then }) = &mut self.waiting else {
            return;
        };
        let Some((index, slot)) = slots
            .iter_mut()
            .enumerate()
            .find(|(_, slot)| matches!(slot, Slot::Waiting(waiting) if *waiting == token))
        else {
            return;
        };
        let gone = matches!(result, Err(LoadError::Gone(_)));
        let decoded = match result {
            Ok(stored) => match C::from_stored(&stored) {
                Ok(content) => {
                    // The first read is of the commit opened on; what is read beside it is not
                    // shown. A type that loads only its first part has little to encode.
                    if let Then::Load { stored: kept } = then
                        && index == 0
                        && C::LOADS == be_block_content::Loads::Whole
                    {
                        *kept = Some(stored);
                    }
                    Ok(content)
                }
                Err(error) => Err((error.to_string(), Some(error.misread()))),
            },
            Err(LoadError::Unreadable { why, misread }) => Err((why, Some(misread))),
            Err(LoadError::NotYet(why) | LoadError::Unhad(why) | LoadError::Gone(why)) => {
                Err((why, None))
            }
        };
        match decoded {
            Ok(content) => {
                *slot = Slot::Ready(content);
                self.finish_reads();
            }
            Err((error, misread)) => {
                let Some(Wait::Reads { then, .. }) = self.waiting.take() else {
                    return;
                };
                match then {
                    // A replica that cannot read a restart's commit does not open, rather than
                    // replay what came after the restart wrongly.
                    Then::Load { .. } | Then::ReloadCommits { .. } => {
                        self.opened_content = None;
                        self.unreadable = Some(error);
                        self.misread = misread;
                        self.gone = gone;
                        // Its editors are told it will not open rather than left loading.
                        self.resnapshot = true;
                    }
                    Then::KeptOn => self.kept_read(C::default()),
                    Then::Sealed(seal) => self.seal_unread(seal, error),
                    Then::FastForwardMerge { .. } | Then::Merge { .. } => self.merge_failed(error),
                    Then::Reload { .. } => self.error(error),
                }
            }
        }
    }

    fn finish_reads(&mut self) {
        let Some(Wait::Reads { slots, .. }) = &self.waiting else {
            return;
        };
        if slots.iter().any(|slot| matches!(slot, Slot::Waiting(_))) {
            return;
        }
        let Some(Wait::Reads { slots, then }) = self.waiting.take() else {
            return;
        };
        let contents = slots
            .into_iter()
            .filter_map(|slot| match slot {
                Slot::Ready(content) => Some(content),
                Slot::Waiting(_) => None,
            })
            .collect();
        self.after_reads(then, contents);
    }

    fn after_reads(&mut self, then: Then, contents: Vec<C>) {
        let mut contents = contents.into_iter();
        let mut next = || contents.next().unwrap_or_default();
        match then {
            Then::Load { stored } => {
                let loaded = next();
                if self.server_head.take().is_some() {
                    // Opened after a restart with commits still in the outbox: what they add
                    // over the server's head is still sending, unless an earlier replica's
                    // edits were carried, which say so themselves.
                    let unsent: Vec<Vec<u8>> = loaded
                        .unsent_over(&next(), self.account)
                        .iter()
                        .map(C::encode_operation)
                        .collect();
                    if let Some(tip) = self.base {
                        self.lacking.kept_unsent(unsent, tip);
                    }
                }
                self.load(ReadContent {
                    content: loaded,
                    stored,
                })
            }
            Then::ReloadCommits { commits } => {
                for commit in commits {
                    self.reload_commits.insert(commit, next());
                }
                if let Some(loaded) = self.opened_content.take() {
                    self.load(loaded);
                }
            }
            Then::KeptOn => self.kept_read(next()),
            Then::Reload {
                op,
                commit,
                replaced,
                state,
                first,
                unanswered,
            } => self.reloaded(op, commit, replaced, state, (first, unanswered), next()),
            Then::Sealed(seal) => {
                let mut content = next();
                self.seal_read_retry.settled();
                self.run = seal.run;
                let state = seal.state.as_deref();
                let origins = state.and_then(crate::wire::BaseState::decode);
                let origins = origins.map(|state| state.origins).unwrap_or_default();
                let held: Vec<_> = origins.iter().map(|(of, held, _)| (*of, *held)).collect();
                match state.map(|state| self.adopt_base_state(state, seal.through, Some(seal.head)))
                {
                    Some(Some(state)) if !state.is_empty() => {
                        if content.adopt_session_state(&state).is_err() {
                            self.incompatible = true;
                        }
                    }
                    Some(None) => self.incompatible = true,
                    Some(Some(_)) | None => {}
                }
                let state = content.session_state();
                self.head_beside = None;
                self.take_sealed(seal.head, seal.through, &held, state, content);
            }
            Then::FastForwardMerge { from, to } => {
                let ancestor = next();
                let theirs = next();
                let through = self.applied;
                let ours = self.confirmed.clone();
                self.merging(
                    MergeThen::FastForward { from, to, through },
                    ancestor,
                    ours,
                    theirs,
                );
            }
            Then::Merge {
                base,
                ours,
                theirs,
                unsealed,
            } => {
                let ancestor = next();
                let ours_content = match unsealed {
                    true => self.confirmed.clone(),
                    false => next(),
                };
                let theirs_content = next();
                let through = self.applied;
                self.merging(
                    MergeThen::Resume {
                        base,
                        ours,
                        theirs,
                        unsealed,
                        ours_content: ours_content.clone(),
                        through,
                    },
                    ancestor,
                    ours_content,
                    theirs_content,
                );
            }
        }
    }

    fn merging(&mut self, then: MergeThen<C>, base: C, ours: C, theirs: C) {
        let Some(merge) = self.parts_merge else {
            let result = C::merge3(&base, &ours, &theirs);
            return self.merged(then, result);
        };
        let reads = std::rc::Rc::new(std::cell::RefCell::new(MergeReads::default()));
        let reader = {
            let reads = std::rc::Rc::clone(&reads);
            be_block_content::PartReader::new(move |part, offset, length| {
                let id = {
                    let mut asked = reads.borrow_mut();
                    asked.next += 1;
                    let id = asked.next;
                    asked.asked.push((id, part, offset, length));
                    id
                };
                let reads = std::rc::Rc::clone(&reads);
                Box::pin(std::future::poll_fn(move |context| {
                    let mut reads = reads.borrow_mut();
                    match reads.answered.remove(&id) {
                        Some(answer) => {
                            reads.wakers.remove(&id);
                            std::task::Poll::Ready(answer)
                        }
                        None => {
                            reads.wakers.insert(id, context.waker().clone());
                            std::task::Poll::Pending
                        }
                    }
                }))
            })
        };
        self.waiting = Some(Wait::Merging {
            merge: merge(base, ours, theirs, reader),
            reads,
            reading: BTreeMap::new(),
            then,
        });
        self.poll_merge();
    }

    /// Polls the merge out, asking the host for the parts it asked for since.
    fn poll_merge(&mut self) {
        let Some(Wait::Merging {
            mut merge,
            reads,
            mut reading,
            then,
        }) = self.waiting.take()
        else {
            return;
        };
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        match merge.as_mut().poll(&mut context) {
            std::task::Poll::Ready(Ok(result)) => self.merged(then, result),
            std::task::Poll::Ready(Err(error)) => self.merge_failed(error),
            std::task::Poll::Pending => {
                let asked = std::mem::take(&mut reads.borrow_mut().asked);
                if asked.is_empty() && reading.is_empty() {
                    // It waits for something that is not a part read, which nothing here will
                    // answer: report it rather than wait for ever, with the jobs behind it.
                    return self.error(
                        "a merge by parts waited for something other than a part read".to_owned(),
                    );
                }
                for (id, part, offset, length) in asked {
                    let read = MergeRead {
                        id,
                        part,
                        offset,
                        length,
                        tries: 1,
                    };
                    self.ask_part(&mut reading, read);
                }
                self.waiting = Some(Wait::Merging {
                    merge,
                    reads,
                    reading,
                    then,
                });
            }
        }
    }

    fn ask_part(&mut self, reading: &mut BTreeMap<Token, MergeRead>, read: MergeRead) {
        let token = self.token();
        self.out.push(Effect::ReadPart {
            replica: self.id,
            token,
            part: read.part,
            offset: read.offset,
            length: read.length,
        });
        reading.insert(token, read);
    }

    /// A seal that failed leaves the work unsealed, journaled, and is tried again on a timer that
    /// doubles up to a ceiling: until then the replica owes no seal (`seal_would_settle`), or a
    /// host that seals what is owed on every frame would fail it on every frame. Once the time
    /// passes, `seal_retry.at` stays set until a seal settles or fails again: `commit_at` makes
    /// the retry due, and `sealing` keeps a second one from starting while it is on its way.
    fn seal_failed(&mut self) {
        self.seal_retry.failed(self.now);
    }

    /// A merge that could not have its parts, or be published, is dropped, so the replica goes
    /// on, and tried again on a timer that doubles up to a ceiling (a `Job::Reconcile`): it
    /// resolves only with its parts, and is done only once it is published. The failure is
    /// reported once, not at each try.
    fn merge_failed(&mut self, error: String) {
        if self.merge_retry.failures == 0 {
            self.error(error);
        }
        self.merge_waits();
    }

    /// The merge is made again on its timer.
    fn merge_waits(&mut self) {
        self.merge_retry.failed(self.now);
    }

    /// A part the merge asked for was read, or could not be: a read that failed is tried again,
    /// and the merge that cannot have it is reported rather than resolved without it.
    fn answer_merge_read(&mut self, token: Token, result: &Result<Vec<u8>, String>) -> bool {
        let Some(Wait::Merging { reading, .. }) = &mut self.waiting else {
            return false;
        };
        let Some(read) = reading.remove(&token) else {
            return false;
        };
        if result.is_err() && read.tries < MERGE_READ_TRIES {
            let again = MergeRead {
                tries: read.tries + 1,
                ..read
            };
            let token = self.token();
            self.out.push(Effect::ReadPart {
                replica: self.id,
                token,
                part: again.part,
                offset: again.offset,
                length: again.length,
            });
            if let Some(Wait::Merging { reading, .. }) = &mut self.waiting {
                reading.insert(token, again);
            }
            return true;
        }
        if let Some(Wait::Merging { reads, .. }) = &self.waiting {
            let waker = {
                let mut reads = reads.borrow_mut();
                reads.answered.insert(read.id, result.clone());
                reads.wakers.remove(&read.id)
            };
            if let Some(waker) = waker {
                waker.wake();
            }
        }
        self.poll_merge();
        true
    }

    /// What a finished merge goes on to do.
    fn merged(&mut self, then: MergeThen<C>, result: MergeResult<C>) {
        match then {
            MergeThen::FastForward { from, to, through } => match result {
                // The head holds all this replica does past none of its own.
                MergeResult::Clean(value)
                    if !self.has_unsealed_work()
                        || (self.keep.is_empty() && self.ordered_whole(through)) =>
                {
                    let content = self.written(&value);
                    self.publish(
                        Some(to),
                        None,
                        content,
                        AfterPublish::Merged {
                            onto: to,
                            value,
                            through,
                            numbered: None,
                        },
                    );
                }
                result => {
                    let (value, conflicts) = match result {
                        MergeResult::Clean(value) => (value, None),
                        MergeResult::Conflicted { value, conflicts } => (value, Some(conflicts)),
                    };
                    let ours = self.written(&self.confirmed);
                    self.stash_ours(
                        from,
                        ours,
                        through,
                        AfterStash::Merge {
                            value,
                            expected: to,
                            base: from,
                            conflicts,
                            through,
                        },
                    );
                }
            },
            MergeThen::Resume {
                base,
                ours,
                theirs,
                unsealed,
                ours_content,
                through,
            } => {
                let (value, conflicts) = match result {
                    MergeResult::Clean(value) => (value, None),
                    MergeResult::Conflicted { value, conflicts } => (value, Some(conflicts)),
                };
                match unsealed {
                    true => {
                        let content = self.written(&ours_content);
                        self.stash_ours(
                            Some(ours),
                            content,
                            through,
                            AfterStash::Merge {
                                value,
                                expected: theirs,
                                base,
                                conflicts,
                                through,
                            },
                        );
                    }
                    false => {
                        if let Some(count) = conflicts {
                            self.conflict(ours, theirs, count);
                        }
                        let content = self.written(&value);
                        self.publish(
                            Some(theirs),
                            Some(Merging { base, ours }),
                            content,
                            AfterPublish::Merged {
                                onto: theirs,
                                value,
                                through,
                                numbered: None,
                            },
                        );
                    }
                }
            }
        }
    }

    fn conflict(&mut self, ours: CommitId, theirs: CommitId, count: usize) {
        self.out.push(Effect::Conflict {
            replica: self.id,
            ours,
            theirs,
            count,
        });
    }

    fn publish(
        &mut self,
        expected: Option<CommitId>,
        merging: Option<Merging>,
        content: Written,
        then: AfterPublish<C>,
    ) {
        // A seal holds the order through what it applied when it began, and the journal starts
        // from it with the session state as of then once it wins the head: a state too large to
        // carry inline is put first, and the seal waits for it.
        let (through, state, merges, numbered) = match &then {
            AfterPublish::Seal { through, state, .. } => (*through, state.clone(), false, None),
            AfterPublish::Merged {
                value,
                through,
                numbered,
                ..
            } => (*through, value.session_state(), true, numbered.clone()),
        };
        let numbered = numbered
            .map(|numbered| {
                let (state, parts) = self.journal_state(numbered.state, numbered.through, &[])?;
                Ok(JournalStart {
                    commit: Some(numbered.commit),
                    sequence: numbered.through,
                    state,
                    run: self.run,
                    parts,
                })
            })
            .transpose();
        // A merge starts a new run, which this replica is in once it lands.
        let run = Run {
            number: self.run.number + u64::from(merges),
            ..self.run
        };
        let merged = match merges {
            true => self.merging_unanswered.clone(),
            false => Vec::new(),
        };
        let unanswered = self.unanswered_at(through).filter(|_| !merges);
        let journal = self
            .journal_state(state, through, &merged)
            .map(|(state, parts)| JournalStart {
                commit: None,
                sequence: through,
                state,
                run,
                parts,
            });
        let (journal, numbered) = match journal.and_then(|journal| Ok((journal, numbered?))) {
            Ok(bases) => bases,
            // It waits as a publish does, so nothing else starts meanwhile.
            Err(hash) => {
                self.waiting = Some(Wait::StatePut {
                    hash,
                    expected,
                    merging,
                    content,
                    then,
                });
                return;
            }
        };
        let token = self.token();
        self.out.push(Effect::Publish {
            replica: self.id,
            epoch: self.epoch,
            token,
            expected,
            merging,
            content,
            journal,
            numbered,
            counts: !merges,
            unanswered,
        });
        self.waiting = Some(Wait::Publish {
            token,
            expected,
            then,
        });
    }

    fn stash(&mut self, parent: Option<CommitId>, content: Written, then: AfterStash<C>) {
        self.stash_through(parent, content, (None, None), then);
    }

    /// Through what number this holder's order is to be stashed next before a merge
    /// (`stash_ordered`): what the server numbered, and each entry that holds what it was sent
    /// (`Boundary`).
    fn unsealed_order(&self) -> Option<u64> {
        let stashed = self.ordered.as_ref().map(|ordered| ordered.through);
        let stashed = stashed.unwrap_or(self.sealed);
        let mut bounds = self.boundaries.iter().map(|boundary| boundary.through);
        let whole = (!self.numbered_past_order()).then_some(self.applied);
        bounds
            .find(|through| *through > stashed)
            .or(whole.filter(|through| *through > stashed))
    }

    /// Whether it holds entries only this device numbered, which no seal does.
    fn numbered_past_order(&self) -> bool {
        self.applied > self.sealed.max(self.server_through)
    }

    /// Whether the stash of the server's order (`ordered`) is all it holds through `through`.
    fn ordered_whole(&self, through: u64) -> bool {
        let ordered = self.ordered.as_ref();
        ordered.is_some_and(|ordered| ordered.through == through)
    }

    /// Stashes the order through `through` before a merge (`unsealed_order`), by itself and marked
    /// as a seal is. The host tells by its number what of it another head holds, wherever that head
    /// has it from (`CommitStore::common_ancestor`), and so does whoever opens on the journal
    /// that still holds its entries (`journal_for`): merged in on top, they would count twice.
    fn stash_ordered(&mut self, through: u64) {
        let mut boundaries = self.boundaries.iter();
        let content = match boundaries.find(|boundary| boundary.through == through) {
            Some(boundary) => self.written(&boundary.content),
            None => self.written(&self.confirmed),
        };
        let on = self.ordered.as_ref().map(|ordered| ordered.commit);
        self.stash_through(
            on.or(self.base),
            content,
            (Some(through), self.unanswered_at(through)),
            AfterStash::Ordered { through },
        );
    }

    /// Stashes what this holder holds past the commit it is on, `parent`, before a merge over it:
    /// `ours`, which holds the order through `through`, marked as a seal is. The stash of the
    /// server's order is it when that is all it holds.
    fn stash_ours(
        &mut self,
        parent: Option<CommitId>,
        ours: Written,
        through: u64,
        then: AfterStash<C>,
    ) {
        let ordered = self.ordered.as_ref();
        match ordered.filter(|ordered| ordered.through == through) {
            Some(ordered) => self.stashed(then, ordered.commit),
            None => self.stash_through(parent, ours, (Some(through), None), then),
        }
    }

    fn stash_through(
        &mut self,
        parent: Option<CommitId>,
        content: Written,
        (sealed_through, unanswered): (Option<u64>, Option<Unanswered>),
        then: AfterStash<C>,
    ) {
        let token = self.token();
        let before_restoring = matches!(
            &then,
            AfterStash::Unsaved { rest, restores: true, .. } if rest.is_empty()
        );
        self.out.push(Effect::Stash {
            replica: self.id,
            token,
            parent,
            content,
            before_restoring,
            sealed_through,
            run: self.run,
            unanswered,
        });
        self.waiting = Some(Wait::Stash { token, then });
    }

    fn answer_resume(&mut self, token: Token, result: Result<Resume, String>) {
        match &self.waiting {
            Some(Wait::Resume { token: waiting }) if *waiting == token => {}
            Some(Wait::Judged {
                token: waiting,
                seal,
            }) if *waiting == token => {
                let seal = seal.clone();
                self.waiting = None;
                return self.answer_judged(seal, result);
            }
            _ => return,
        }
        self.waiting = None;
        let resume = match result {
            Ok(resume) => resume,
            Err(error) => return self.merge_failed(error),
        };
        let unsealed = self.has_unsealed_work();
        // A resume that needs no merge settles any merge that was failing.
        let merges = matches!(
            resume,
            Resume::Merge { .. } | Resume::FastForward { .. } | Resume::Moved
        );
        if !merges {
            self.merge_retry.settled();
        }
        match resume {
            Resume::Empty | Resume::UpToDate | Resume::Publish { .. } => {}
            Resume::Moved => self.merge_waits(),
            Resume::Uncombined { theirs } => {
                self.merge_refused(self.applied, theirs);
                self.uncombined = true;
            }
            // Asked for again as the head was heard of: refused for good, it would be the same.
            Resume::FastForward { to: onto, .. } | Resume::Merge { theirs: onto, .. }
                if self.seal_refused_at == Some(self.applied)
                    && self.merge_refused_onto == Some(onto) => {}
            // Answered as the session ended, a seal past the server's entries it holds says
            // nothing of those this device numbered since: it asks again.
            Resume::Sealed {
                through,
                numbered_here: false,
                ..
            } if self.numbered_past_order() && through > self.server_through => {
                self.jobs.push_front(Job::Reconcile);
            }
            Resume::Sealed {
                commit, through, ..
            } => {
                self.heard_seals.push_back(HeardSeal {
                    head: commit,
                    through,
                    run: self.run,
                    on: self.base,
                    state: None,
                });
                self.resuming_past_seal = true;
                self.take_heard_seal();
            }

            // What the server ordered goes in a stash of its own first, and so does each entry it
            // was sent, which the host then compares with the head.
            Resume::FastForward { .. } | Resume::Merge { .. }
                if let Some(through) = self.unsealed_order() =>
            {
                self.stash_ordered(through);
            }
            // The head is made into what the order holds by a merge into it, unsealed work or
            // none: loaded as it is, everything in it would be new, and what the order numbers
            // after it (edits on their way here, and peers') would name nothing in it.
            Resume::FastForward { to, unanswered } => {
                self.merging_unanswered = unanswered;
                let ordered = self.ordered.as_ref().map(|ordered| ordered.commit);
                let from = ordered.or(self.base);
                self.read(vec![from, Some(to)], Then::FastForwardMerge { from, to });
            }
            Resume::Merge {
                base,
                ours,
                theirs,
                unanswered,
            } => {
                self.merging_unanswered = unanswered;
                let commits = match unsealed {
                    true => vec![base, Some(theirs)],
                    false => vec![base, Some(ours), Some(theirs)],
                };
                self.read(
                    commits,
                    Then::Merge {
                        base,
                        ours,
                        theirs,
                        unsealed,
                    },
                );
            }
        }
    }

    fn answer_head(&mut self, event: HeadEvent) {
        let answered = match (&event, &self.waiting) {
            (
                HeadEvent::Published { token, .. }
                | HeadEvent::Rejected { token, .. }
                | HeadEvent::Refused { token, .. }
                | HeadEvent::Failed { token, .. },
                Some(Wait::Publish { token: waiting, .. }),
            )
            | (
                HeadEvent::Stashed { token, .. } | HeadEvent::Failed { token, .. },
                Some(Wait::Stash { token: waiting, .. }),
            ) => token == waiting,
            _ => false,
        };
        if !answered {
            return;
        }
        self.answer_wait(event);
        self.replace_settled();
    }

    fn answer_wait(&mut self, event: HeadEvent) {
        match (self.waiting.take(), event) {
            (
                Some(Wait::Publish { then, .. }),
                HeadEvent::Published {
                    head, held, saved, ..
                },
            ) => {
                // The next save hands back what this one saved and has not changed since.
                let mut then = then;
                match &mut then {
                    AfterPublish::Seal { .. } => {
                        self.confirmed.saved(&saved);
                        self.visible.saved(&saved);
                    }
                    AfterPublish::Merged { value, .. } => value.saved(&saved),
                }
                self.published(then, head, held);
            }
            (Some(Wait::Publish { then, expected, .. }), HeadEvent::Rejected { head, .. }) => {
                self.rejected(then, head == expected);
            }
            (Some(Wait::Stash { then, .. }), HeadEvent::Stashed { commit, .. }) => {
                self.stashed(then, commit);
            }
            (Some(Wait::Publish { then, .. }), HeadEvent::Refused { .. }) => {
                self.refused(then);
            }
            (waiting, HeadEvent::Failed { error, .. }) => {
                let reply = match waiting {
                    Some(
                        Wait::Publish {
                            then: AfterPublish::Merged { .. },
                            ..
                        }
                        | Wait::Stash {
                            then: AfterStash::Merge { .. } | AfterStash::Ordered { .. },
                            ..
                        },
                    ) => return self.merge_failed(error),
                    Some(Wait::Publish { then, .. }) => {
                        self.publish_failed(then);
                        None
                    }
                    Some(Wait::Stash {
                        then:
                            AfterStash::Unsaved { reply, .. } | AfterStash::Replacement { reply, .. },
                        ..
                    }) => reply.map(|id| (id, Answer::Changed(false))),
                    Some(Wait::Stash {
                        then: AfterStash::Dropped { .. },
                        ..
                    }) => {
                        self.dropped_retry.failed(self.now);
                        if self.dropped_retry.failures() > 1 {
                            return;
                        }
                        None
                    }
                    _ => None,
                };
                if let Some((id, reply)) = reply {
                    self.reply(id, reply);
                }
                self.error(error);
            }
            _ => {}
        }
    }

    /// A publish that failed, or could not have the part its state goes by: a seal and a merge
    /// are each made again on their timer. The stash a seal keeps may not be on this device, as
    /// one another made before the connection dropped: the edits are sealed without it.
    fn publish_failed(&mut self, then: AfterPublish<C>) {
        match then {
            AfterPublish::Seal {
                kept: Some(_),
                retry,
                reply,
                ..
            } if self.applied > self.sealed => match self.boundaries.is_empty() {
                true => self.seal_applied(None, retry, reply),
                // Edited since, it has more to seal first.
                false => self.seal(if retry { Sealing::Due } else { Sealing::Once }, reply),
            },
            AfterPublish::Seal { reply, .. } => {
                self.sealing = false;
                self.seal_failed();
                if let Some(id) = reply {
                    self.reply(id, Answer::Sealed);
                }
            }
            AfterPublish::Merged { .. } => self.merge_waits(),
        }
    }

    /// Seals are heard in the order the server took them: those heard before `own`, which this
    /// replica published as they waited, are older than that.
    fn drop_seals_before(&mut self, own: CommitId) {
        let heard = |job: &Job<C>| match job {
            Job::Input(Input::Sealed(seal)) => Some(seal.head),
            _ => None,
        };
        if self.jobs.iter().any(|job| heard(job) == Some(own)) {
            self.heard_seals.clear();
            let mut before = true;
            self.jobs.retain(|job| {
                let head = heard(job);
                before &= head != Some(own);
                !before || head.is_none()
            });
        }
    }

    fn published(&mut self, then: AfterPublish<C>, head: CommitId, held: bool) {
        self.published = Some(head);
        self.drop_seals_before(head);
        match then {
            AfterPublish::Seal {
                rest,
                reply,
                kept,
                through,
                state,
                ..
            } => {
                self.sealing = rest.is_some();
                self.seal_retry.settled();
                self.seal_refused_at = None;
                self.uncombined = false;
                if let Some(kept) = kept {
                    self.keep.retain(|commit| *commit != kept);
                }
                self.settle_at(head, through);
                self.sealed_state = state;
                self.prune_state_parts();
                self.lacking.sealed(through, held, head);
                // What came after the seal still owes one, timed from now.
                self.owes_since = (self.applied > through).then_some(self.now);
                if self.unsent.is_empty() && self.pending.is_empty() {
                    self.edited_since = None;
                }
                // The journal starts from the seal: the publish carried its base, which the
                // server took as the head moved and every replica hears (`Input::Sealed`).
                if let Some(sealing) = rest {
                    self.jobs.push_front(Job::Seal { sealing, reply });
                } else if let Some(id) = reply {
                    self.reply(id, Answer::Sealed);
                }
                // The restart names the seal (its base) and carries its state: every replica
                // carries what the order numbered after the seal over it (`carried_from_seal`),
                // so it goes on whatever seal it came due on.
                if rest.is_none() && self.restart_due() {
                    let state = self.sealed_state.clone();
                    let first = self.entry_through() + 1;
                    self.submit_reload(head, None, state, None, through, first);
                }
            }
            // The order waited for it (`sealing_out`), so it holds all this replica applied.
            AfterPublish::Merged { value, through, .. } => {
                self.merge_retry.settled();
                self.seal_refused_at = None;
                self.uncombined = false;
                let state = value.session_state();
                self.run.number += 1;
                let unanswered = std::mem::take(&mut self.merging_unanswered);
                self.hold_unanswered(&unanswered, through);
                self.head_kept = (!held).then_some(head);
                self.head_beside = self.head_kept;
                self.take_sealed(head, through, &unanswered, state, value);
                self.lacking.sealed(through, held, head);
                self.prune_state_parts();
                self.owes_since = None;
                if self.unsent.is_empty() && self.pending.is_empty() {
                    self.edited_since = None;
                }
            }
        }
        self.start_over();
    }

    /// The most of this replica's local edits the order holds through `sequence`.
    fn own_through_at(&self, sequence: u64) -> u64 {
        self.own_numbered
            .iter()
            .filter(|(at, _)| *at <= sequence)
            .map(|(_, through)| *through)
            .max()
            .unwrap_or(0)
    }

    /// The server will never take what was published. The order holds every edit in it, so
    /// nothing is lost: a seal, and the merge its rejection asks for, is made again when the order holds more, which may make the content one the server
    /// takes.
    fn refused(&mut self, then: AfterPublish<C>) {
        match then {
            AfterPublish::Seal {
                rest,
                reply,
                through,
                ..
            } => {
                self.sealing = false;
                // A boundary's seal would be made again from any number the order is at.
                self.seal_refused_at = Some(rest.map_or(through, |_| self.applied));
                if let Some(id) = reply {
                    self.reply(id, Answer::Sealed);
                }
            }
            AfterPublish::Merged { onto, through, .. } => {
                self.merge_refused(through, onto);
            }
        }
    }

    /// No merge into `onto` of the order through `through` is ever made: neither it nor a seal is
    /// tried again until the order goes past that, or another head comes.
    fn merge_refused(&mut self, through: u64, onto: CommitId) {
        self.merge_retry.settled();
        self.seal_refused_at = Some(through);
        self.merge_refused_onto = Some(onto);
    }

    /// The server took no head: `behind` when that is not for another head's sake, but as the
    /// order numbered a barrier past what the publish holds. That entry is on its way here, and
    /// made again before it lands the publish would be refused again.
    fn rejected(&mut self, then: AfterPublish<C>, behind: bool) {
        match then {
            _ if behind => self.publish_failed(then),
            AfterPublish::Seal {
                retry: true, reply, ..
            } if self.merge_retry.failures == 0 => {
                self.jobs.push_front(Job::Seal {
                    sealing: Sealing::Once,
                    reply,
                });
                self.jobs.push_front(Job::Reconcile);
            }
            // A rejected seal does not retry the merge at once while one could not read its parts:
            // that waits for its timer, and the work stays unsealed meanwhile.
            AfterPublish::Seal { reply, .. } => {
                self.sealing = false;
                if let Some(id) = reply {
                    self.reply(id, Answer::Sealed);
                }
            }
            // The head moved again under the merge: merge once more.
            AfterPublish::Merged { .. } => self.jobs.push_front(Job::Reconcile),
        }
    }

    fn stashed(&mut self, then: AfterStash<C>, commit: CommitId) {
        match then {
            AfterStash::Merge {
                value,
                expected,
                base,
                conflicts,
                through,
            } => {
                if let Some(count) = conflicts {
                    self.conflict(commit, expected, count);
                }
                // The stash of the server's order, when this one goes on it.
                let numbered = self
                    .ordered
                    .as_ref()
                    .and_then(|ordered| ordered.numbered.clone());
                let content = self.written(&value);
                self.publish(
                    Some(expected),
                    Some(Merging { base, ours: commit }),
                    content,
                    AfterPublish::Merged {
                        onto: expected,
                        value,
                        through,
                        numbered,
                    },
                );
            }
            AfterStash::Ordered { through } => {
                let mut numbered = self.ordered.take().and_then(|ordered| ordered.numbered);
                if let Some(boundary) = self.boundaries.front()
                    && boundary.through == through
                    && boundary.unanswered.is_none()
                {
                    numbered = Some(Numbered {
                        commit,
                        through,
                        state: boundary.content.session_state(),
                    });
                }
                self.ordered = Some(Ordered {
                    commit,
                    through,
                    numbered,
                });
                self.jobs.push_front(Job::Reconcile);
            }
            AfterStash::Unsaved {
                mut rest,
                content,
                restores,
                through,
                first,
                reply,
            } => {
                if let Some(next) = rest.pop_front() {
                    let then = AfterStash::Unsaved {
                        rest,
                        content,
                        restores,
                        through,
                        first,
                        reply,
                    };
                    return self.stash_holding(Some(commit), next, then);
                }
                let state = content.session_state();
                let written = self.written(&content);
                self.stash(
                    Some(commit),
                    written,
                    AfterStash::Replacement {
                        replaced: commit,
                        through,
                        first,
                        state,
                        reply,
                    },
                );
            }
            AfterStash::Replacement {
                replaced,
                through,
                first,
                state,
                reply,
            } => self.submit_reload(commit, Some(replaced), state, reply, through, first),
            AfterStash::Dropped { by } => {
                self.dropped_retry.settled();
                self.submit_keep(commit, by);
            }
        }
    }

    /// Takes the content just read once the parts its journal's operations name are read too.
    fn load(&mut self, opened: ReadContent<C>) {
        let unread = self.journal_parts();
        if unread.is_empty() {
            let commits = self.journal_reload_commits();
            if commits.is_empty() {
                if let Some(commit) = self.kept_on_unread() {
                    self.opened_content = Some(opened);
                    return self.read(vec![Some(commit)], Then::KeptOn);
                }
                return self.loaded(opened);
            }
            self.opened_content = Some(opened);
            return self.read(
                commits.iter().copied().map(Some).collect(),
                Then::ReloadCommits { commits },
            );
        }
        // One that failed is read again on its timer (`tick`).
        for part in unread {
            if !self.read_retry.contains_key(&part) {
                self.read_payload(part);
            }
        }
        self.waiting = Some(Wait::Payloads { loaded: opened });
    }

    /// The parts the journal opened on names that are not read yet, nor given up after
    /// `JOURNAL_PART_TRIES`: its base's state, when it goes by one, and its entries'.
    fn journal_parts(&self) -> Vec<PartRef> {
        let journal = self
            .opened_journal
            .iter()
            .filter(|journal| journal.base.commit == self.base);
        let base = journal
            .clone()
            .filter_map(|journal| crate::wire::BaseState::decode(&journal.base.state)?.part);
        journal
            .flat_map(|journal| {
                journal
                    .entries
                    .iter()
                    .filter(|entry| entry.sequence > journal.base.sequence)
            })
            .filter_map(replayed_part)
            .chain(base.filter(|part| part.length() <= LARGEST_PART))
            .filter(|part| {
                !self.payloads.contains_key(part)
                    && self.read_failures.get(part).copied().unwrap_or(0) < JOURNAL_PART_TRIES
            })
            .collect()
    }

    /// Whether a part `journal` needs is one this replica gave up reading (`JOURNAL_PART_TRIES`):
    /// its base's state, an operation's, or a restart's state. One longer than `LARGEST_PART`
    /// is not: every replica passes its entry over unread alike.
    fn journal_part_lost(&self, journal: &Journal) -> bool {
        let lost = |part: &PartRef| !self.payloads.contains_key(part);
        let base = crate::wire::BaseState::decode(&journal.base.state).and_then(|state| state.part);
        base.is_some_and(|part| lost(&part))
            || journal
                .entries
                .iter()
                .filter(|entry| entry.sequence > journal.base.sequence)
                .filter_map(replayed_part)
                .any(|part| lost(&part))
    }

    /// The commits the reloads in the journal opened on name that are not read yet: its base,
    /// which a restart on it names, is the content opened on (`loaded`), and a restart from
    /// before it is superseded (`superseded`).
    fn journal_reload_commits(&self) -> Vec<CommitId> {
        let mut commits: Vec<CommitId> = self
            .opened_journal
            .iter()
            .filter(|journal| journal.base.commit == self.base)
            .flat_map(|journal| {
                let sealed = journal.base.sequence;
                journal.entries.iter().map(move |entry| (sealed, entry))
            })
            .filter_map(
                |(sealed, entry)| match Submitted::decode(&entry.payload)?.entry {
                    Entry::Reload {
                        replaced, commit, ..
                    } if replaced.is_some() || sealed < entry.base => Some(commit),
                    _ => None,
                },
            )
            .filter(|commit| {
                Some(*commit) != self.base && !self.reload_commits.contains_key(commit)
            })
            .collect();
        commits.sort();
        commits.dedup();
        commits
    }

    /// The commit the edits given again were made on, still to be read: none if the replica
    /// before this one hands it over, this one opens on it, or they name no positions.
    fn kept_on_unread(&self) -> Option<CommitId> {
        let kept_on = self.kept_on.filter(|_| C::names_positions())?;
        let held = self.kept_content.is_some()
            || self.before.as_ref().is_some_and(|before| {
                let restarted = before.before_restart.as_ref();
                before.positions == kept_on
                    || restarted.is_some_and(|(_, positions, _)| *positions == kept_on)
            });
        kept_on
            .commit
            .filter(|commit| !held && Some(*commit) != self.base)
    }

    /// Takes that commit, loaded afresh: nothing for one that is gone, on which edits that name
    /// positions name none.
    fn kept_read(&mut self, content: C) {
        self.kept_content = Some(content);
        if let Some(loaded) = self.opened_content.take() {
            self.load(loaded);
        }
    }

    fn loaded(
        &mut self,
        ReadContent {
            content,
            mut stored,
        }: ReadContent<C>,
    ) {
        let on_base = |kept_on: Positions| kept_on.commit == self.base;
        if C::names_positions() && self.kept_content.is_none() && self.kept_on.is_some_and(on_base)
        {
            self.kept_content = Some(content.clone());
        }
        self.confirmed = content;
        self.sealed_state = self.confirmed.session_state();
        let journal = self
            .opened_journal
            .take()
            .filter(|journal| journal.base.commit == self.base);
        let sealed_head = self.sealed_head.take();
        // A part the journal needs that could not be read for good (its base's state, an
        // operation's, a restart's state): replaying without it would hold other content than
        // the participants, so what the journal holds is lost, as edits of other formats are.
        // The replica opens on the commit after the journal, its editors are told, and a
        // holder starts the journal over from it (below): a start over by the holder alone,
        // as for those, which tells no participant to drop what it applied.
        let journal = match journal {
            Some(journal) if self.journal_part_lost(&journal) => {
                self.error(
                    "a part the journal names could not be read: edits since the last commit \
                     were lost",
                );
                let last = journal
                    .entries
                    .last()
                    .map_or(journal.base.sequence, |entry| entry.sequence)
                    .max(journal.base.sequence);
                // How often it started over stays, and whose edits it holds.
                let _ = self.adopt_base_state(&journal.base.state, last, None);
                self.positions.commit = self.base;
                self.starts_over = Some(self.run.order);
                self.applied = last;
                self.sealed = last;
                self.lost_edits = Some(LostEdits { since: self.base });
                None
            }
            journal => journal,
        };
        let at = (journal.as_ref()).map_or(self.applied, |journal| journal.base.sequence);
        let unanswered = std::mem::take(&mut self.opened_unanswered);
        self.hold_unanswered(&unanswered, at);
        if let Some(journal) = journal {
            // The base afresh is kept for a reload in the journal that names it.
            let reload_of_base = journal.entries.iter().any(|entry| {
                matches!(
                    Submitted::decode(&entry.payload),
                    Some(Submitted {
                        entry: Entry::Reload { commit, .. },
                        ..
                    }) if Some(commit) == self.base
                )
            });
            if reload_of_base && let Some(base) = self.base {
                self.reload_commits.insert(base, self.confirmed.clone());
            }
            match self.adopt_base_state(
                &journal.base.state,
                journal.base.sequence,
                journal.base.commit,
            ) {
                Some(state) if !state.is_empty() => {
                    if self.confirmed.adopt_session_state(&state).is_err() {
                        self.incompatible = true;
                    }
                    self.sealed_state = state;
                }
                Some(_) => {}
                None => self.incompatible = true,
            }
            self.starts_over.take_if(|_| self.incompatible);
            self.applied = journal.base.sequence;
            self.sealed = journal.base.sequence;
            for entry in journal.entries {
                if entry.sequence <= self.applied {
                    self.passed_over(
                        OpId {
                            origin: entry.origin,
                            counter: entry.counter,
                        },
                        entry.sequence,
                    );
                    continue;
                }
                stored = None;
                let op = SessionOp {
                    id: OpId {
                        origin: entry.origin,
                        counter: entry.counter,
                    },
                    sequence: entry.sequence,
                    base: entry.base,
                    floor: entry.floor,
                    received: entry.received,
                    payload: entry.payload,
                };
                self.replay_entry(op);
                if let Some(sealed) = sealed_head.as_ref()
                    && sealed.through == self.applied
                {
                    // What the seal holds replayed onto the commit it was made on: the seal is
                    // the head from here on.
                    self.settle_at(sealed.commit, sealed.through);
                }
            }
        }
        self.reload_commits.clear();
        // The order's base names only its most recent origins: one aged out of it may hold what
        // this origin submitted though no entry says so. Sent again, it could land twice.
        if self.aged_out && !self.own_in_journal && self.kept_submitted > self.own_through {
            self.uncertain_through = self.kept_submitted;
        }
        self.visible = self.confirmed.clone();
        self.projected = Settling::new(self.visible.clone(), Vec::new());
        self.loaded = true;
        self.misread = self.confirmed.misread();
        self.stored_form = stored
            .filter(|_| self.misread.is_none() && !self.incompatible)
            .map(|stored| (stored, self.now + STORED_FORM_KEPT));
        self.described = true;
        // A type whose content folds its log reads it, which follows the log from now on.
        self.read_on();
        self.check_build();
        self.start_over();
        self.carry_given();
        self.tell_head_sent();
    }

    /// The server's journal starts from a head as it takes one from its session's holder: one that
    /// waited on this device is told as it is sent, or whoever joined before that would stay on the
    /// one it went over.
    fn tell_head_sent(&mut self) {
        if !self.loaded || !std::mem::take(&mut self.head_sent) {
            return;
        }
        // The server's order is on it now. What this device numbered past it is not.
        if !self.state.is_made_up() {
            self.boundaries.clear();
        }
        if self.is_holder() {
            self.head_beside = None;
            self.rebase_journal();
        }
    }

    /// Takes over the steps of the replica before this one, whose content counted from
    /// `positions`, unless they name positions this content counts otherwise, or the order started
    /// over or replaced the content since. The steps are made anew then as the edits are given
    /// again, if all are; else only what its undos edited is kept, for those given again.
    fn take_past(&mut self, past: past::Past<C, H>, positions: Positions) {
        let goes_on = self.starts_over.is_none()
            && past.order == self.run.order
            && past.applied >= self.replaced_at
            && (positions == self.positions || !C::names_positions());
        if goes_on {
            self.history = past.history;
            self.history_from = past.from;
            self.history_through = past.through;
            self.stepped = past.stepped;
        } else if self.own_through.max(past.own) > past.from {
            self.history_through = past.stepped.keys().next_back().copied().unwrap_or(0);
            self.stepped = past.stepped;
        }
    }

    /// Whether the local edit just taken is one the replica before this one took: `history` holds
    /// what it did.
    fn in_history(&self) -> bool {
        self.edit_number() <= self.history_through
    }

    /// What `step` does to the history edits, or what it edited when the replica before this one
    /// did it.
    fn step(
        &mut self,
        step: impl FnOnce(&mut Self) -> Option<Stepped<C::Op>>,
    ) -> Option<Stepped<C::Op>> {
        let number = self.edit_number();
        if self.in_history() {
            let mut stepped = self.stepped.get(&number).cloned()?;
            let operations = std::mem::take(&mut stepped.operations).into_iter();
            stepped.operations = operations
                .filter_map(|operation| self.given_again(operation))
                .collect();
            return Some(stepped);
        }
        self.unheld();
        let stepped = step(self)?;
        // Its editors are told once that their groups ended.
        let again = Stepped {
            committed: Vec::new(),
            ..stepped.clone()
        };
        self.stepped.insert(number, again);
        Some(stepped)
    }

    /// `step`, by the history on what it records edits of.
    fn step_back(&mut self, step: impl FnOnce(&mut H, &C) -> Stepped<C::Op>) -> Stepped<C::Op> {
        self.step(|replica| {
            let content = beneath_layers(&replica.beneath, replica.layered(), &replica.visible);
            Some(step(&mut replica.history, content))
        })
        .unwrap_or_default()
    }

    /// Applies an entry of the journal opened on, as the order applies it: an operation, or a
    /// stash to keep. A reload in it was made of commits this replica would read; it opens on
    /// the head the journal's holder sealed instead, and the next seal holds it.
    fn replay_entry(&mut self, op: SessionOp) {
        let submitted = self.submitted(&op);
        let alone = submitted.as_ref().and_then(|sent| sent.unanswered);
        self.note_numbering(&op, alone.is_some());
        let sequence = op.sequence;
        let mine = op.id.origin == self.origin;
        self.ordered_bytes += ordered_bytes(&op);
        let mut alone = None;
        match submitted {
            Some(Submitted {
                first,
                through,
                unanswered,
                entry,
            }) => {
                let passed = below_floor(op.base, op.floor, &entry)
                    || self.holds_already(op.id.origin, (first, through), &entry);
                if !passed {
                    alone = held_unanswered(unanswered, op.id.origin, through);
                    self.note_origin(op.id.origin, through, (self.run.number, sequence), sequence);
                    if mine {
                        self.own_through = self.own_through.max(through);
                        self.own_numbered.push_back((sequence, through));
                    }
                }
                if mine {
                    self.own_in_journal = true;
                }
                match entry {
                    _ if passed => {}
                    Entry::Operation(payload) => {
                        if let Some(operation) = self.operation(&payload) {
                            let bytes = match &payload {
                                Payload::Inline(bytes) => bytes.clone(),
                                Payload::Part(_) => Vec::new(),
                            };
                            if mine {
                                match self.journal_kept {
                                    true => self.lacking.add_replayed(bytes, sequence),
                                    false => self.lacking.journaled(&bytes, Some(sequence)),
                                }
                                // This replica's own, made before it opened again: undo steps
                                // back through it, as through one made here.
                                self.history.record(
                                    &self.confirmed,
                                    &operation,
                                    None,
                                    None,
                                    self.now,
                                );
                            }
                            self.confirmed.apply(&operation);
                            self.log_operation(sequence, operation, op.id.origin, through);
                        } else if payload
                            .part()
                            .is_none_or(|part| part.length() <= LARGEST_PART)
                        {
                            self.lock_unknown();
                        }
                    }
                    Entry::Reload {
                        commit,
                        replaced: None,
                        state,
                    } => self.replay_restart(commit, state, op.base, sequence),
                    Entry::Reload {
                        commit,
                        replaced: Some(replaced),
                        state,
                    } => {
                        let lacks = self.replaced_lacks(op.id.origin, first, op.base);
                        let before = lacks.then(|| self.confirmed.clone());
                        let edit = (op.id.origin, through);
                        self.replay_replacement(commit, replaced, state, sequence, edit);
                        if let Some(content) = before {
                            self.dropped.push(Dropped {
                                by: sequence,
                                content,
                                own: None,
                                keep: None,
                            });
                        }
                    }
                    Entry::Keep { commit, dropped_by } => {
                        self.dropped_kept(dropped_by, mine);
                        self.keep_stash(commit);
                    }
                }
            }
            None => self.incompatible = true,
        }
        self.applied = sequence;
        if alone.is_some() {
            self.bound(alone);
        }
    }

    /// Replays a restart as applying it does (`reloaded`): what the order numbered after its
    /// seal, `through`, carries from the commit it names under the state it carries onto that
    /// commit afresh, whatever seal the journal starts from.
    fn replay_restart(&mut self, commit: CommitId, state: Payload, through: u64, sequence: u64) {
        if self.superseded(commit, through) {
            // As `restart_superseded`.
            self.restarted();
            self.replaced_at = sequence;
            return;
        }
        let Some((fresh, at_seal)) = self.replayed_reload(commit, state, sequence) else {
            return;
        };
        self.restarted();
        self.positions.commit = Some(commit);
        let (carried, any) = self.carried_from_seal(at_seal, fresh, through, sequence);
        self.confirmed = carried;
        // Where it leaves the replica, as `reloaded` leaves it: on the commit, with undo stopped
        // there, and sealed through it unless it carried something no commit holds yet.
        self.base = Some(commit);
        self.boundaries.clear();
        self.ordered = None;
        self.replaced_by = None;
        self.replaced_at = sequence;
        self.history.restart();
        self.restarted_at = Some(commit);
        if !any {
            self.sealed_at(sequence);
            self.sealed_state = self.confirmed.session_state();
        }
        self.log.clear();
    }

    /// Replays a replacement as applying it does (`reloaded`).
    fn replay_replacement(
        &mut self,
        commit: CommitId,
        replaced: CommitId,
        state: Payload,
        sequence: u64,
        (origin, edit): (u64, u64),
    ) {
        if let Some((_, content)) = self.replayed_reload(commit, state, sequence) {
            self.confirmed = content;
        }
        self.ordered = None;
        self.replaced_by = Some(Replaced {
            by: commit,
            sequence,
            origin,
            edit,
        });
        self.replaced_at = sequence;
        self.history.clear();
        self.lacking.replaced();
        self.keep_stash(replaced);
    }

    /// The content of the commit a reload in the journal names, afresh and under the session
    /// state the reload carries.
    fn replayed_reload(
        &mut self,
        commit: CommitId,
        state: Payload,
        sequence: u64,
    ) -> Option<(C, C)> {
        let Some(fresh) = self.reload_commits.get(&commit).cloned() else {
            // Read before replay (`journal_reload_commits`), or the replica did not open.
            self.incompatible = true;
            return None;
        };
        let state = match state {
            Payload::Inline(bytes) => bytes,
            Payload::Part(part) => self.payloads.get(&part).cloned().unwrap_or_default(),
        };
        let mut content = fresh.clone();
        match self.adopt_base_state(&state, sequence, Some(commit)) {
            Some(state) if !state.is_empty() => {
                if content.adopt_session_state(&state).is_err() {
                    self.incompatible = true;
                }
            }
            Some(_) => {}
            None => self.incompatible = true,
        }
        Some((fresh, content))
    }

    /// The order keeps what the replacement `by` dropped, `mine` with this replica's own edits.
    fn dropped_kept(&mut self, by: u64, mine: bool) {
        (self.dropped).retain(|dropped| dropped.by != by || (dropped.own.is_some() && !mine));
        self.reconcile_held_back();
    }

    /// Whether the order numbered something past `base`, what a replacement of `origin`'s says its
    /// stash holds, that neither that stash nor a seal does. The stash holds the edits `origin`
    /// made before its `first` too, numbered since or not.
    fn replaced_lacks(&self, origin: u64, first: u64, base: u64) -> bool {
        let held = base.max(self.sealed);
        self.replaced_at > held
            || (self.log.iter()).any(|logged| {
                logged.sequence > held && (logged.origin != origin || logged.through >= first)
            })
    }

    /// Whether edits of this replica's that a replacement dropped are yet to be in the order by the
    /// stash that keeps them.
    fn keeps_own(&self) -> bool {
        self.dropped.iter().any(|dropped| dropped.own.is_some())
    }

    /// Whether something dropped is this replica's to keep.
    ///
    /// The journal alone holds it until the `Entry::Keep` for it is numbered, so nothing trims that
    /// before. Refused, as by a full journal, that one waits for a seal, which goes first then.
    fn owes_dropped(&self) -> bool {
        let refused = |keep: OpId| {
            let mut sent = self.pending.iter();
            sent.any(|sent| sent.id == keep && sent.not_taken.failures() > 0)
        };
        self.dropped_now()
            .any(|dropped| !dropped.keep.is_some_and(refused))
    }

    /// What was dropped that is this replica's to keep now. Of those with own edits only the first:
    /// the others go one after another behind it, as each counts what came before it.
    fn dropped_now(&self) -> impl Iterator<Item = &Dropped<C>> {
        let holder = self.is_holder();
        let own = (self.dropped.iter()).find(|dropped| dropped.own.is_some());
        let own = own.map(|dropped| dropped.by);
        (self.dropped.iter()).filter(move |dropped| match dropped.own {
            Some(_) => own == Some(dropped.by),
            None => holder,
        })
    }

    /// Stashes the first of what was dropped that is this replica's to keep and has no stash.
    fn keep_dropped(&mut self) {
        if self.waiting.is_some() || self.dropped_retry.at.is_some() {
            return;
        }
        let Some(dropped) = self.dropped_now().find(|dropped| dropped.keep.is_none()) else {
            return;
        };
        let (by, content) = (dropped.by, self.written(&dropped.content));
        self.stash(self.base, content, AfterStash::Dropped { by });
    }

    /// The next seal keeps `commit` in history.
    fn keep_stash(&mut self, commit: CommitId) {
        if !self.keep.contains(&commit) {
            self.keep.push(commit);
        }
    }

    fn log_operation(&mut self, sequence: u64, operation: C::Op, origin: u64, through: u64) {
        if self.log.len() >= LOG_LIMIT {
            self.log.pop_front();
        }
        self.log.push_back(Logged {
            sequence,
            operation,
            origin,
            through,
        });
    }

    /// Whether the session speaks this build: one that does not refuses to edit or seal, and
    /// the server refuses its submissions.
    fn check_build(&mut self) {
        if self
            .state
            .tag()
            .is_some_and(|tag| *tag.as_bytes() != self.tag.0)
        {
            self.incompatible = true;
            self.diverged = true;
        }
    }

    /// An entry numbered at or before what this replica applied, which it passes over: one it
    /// applied comes again, as a replay does. One of its own edits still waiting to be
    /// numbered never does: the order that numbered it is behind the replica's, and the edit
    /// would wait for good, so it says so.
    fn passed_over(&mut self, id: OpId, sequence: u64) {
        if id.origin == self.origin && self.pending.iter().any(|sent| sent.id == id) {
            self.error(format!(
                "its own submission {} came back numbered {sequence}, behind the {} it applied",
                id.counter, self.applied
            ));
        }
    }

    /// The order's next entry: applied in order, held when it arrives early.
    fn ordered(&mut self, op: SessionOp) {
        if op.sequence <= self.applied {
            let applied = self.applied;
            self.note(|| format!("passed over {} (applied {applied})", op.sequence));
            return self.passed_over(op.id, op.sequence);
        }
        if op.sequence > self.applied + 1 {
            let applied = self.applied;
            self.note(|| format!("ahead {} (applied {applied})", op.sequence));
            self.ahead.insert(op.sequence, op);
            return;
        }
        self.apply_entry(op);
        while self.waiting.is_none()
            && let Some(next) = self.ahead.remove(&(self.applied + 1))
        {
            self.apply_entry(next);
        }
        // The next edit goes while a seal is out too (`passes_a_seal`): left until the seal
        // lands, it would wait for the next edit to come.
        if self.waiting.is_none() || self.sealing_out() {
            self.flush();
        }
    }

    fn apply_entry(&mut self, op: SessionOp) {
        let submitted = self.submitted(&op);
        let alone = submitted.as_ref().and_then(|sent| sent.unanswered);
        self.note_numbering(&op, alone.is_some());
        let mine = op.id.origin == self.origin;
        self.ordered_bytes += ordered_bytes(&op);
        // Another's edit counts from when it arrived; this replica's own from when it was made.
        if !mine {
            self.last_edit = Some(self.now);
        }
        let Some(Submitted {
            first,
            through,
            unanswered,
            entry,
        }) = submitted
        else {
            self.incompatible = true;
            return self.passed(&op, mine);
        };
        if self.holds_already(op.id.origin, (first, through), &entry) {
            self.applied = op.sequence;
            self.drop_reached_layers();
            // Of what this one sent, the order lacks what the earlier copy did not hold: opened
            // again, it is given that alone. It stays among what the order lacks until then.
            if mine && self.pending.iter().any(|sent| sent.id == op.id) {
                self.rejoin();
            }
            return self.take_heard_seal();
        }
        let passed = below_floor(op.base, op.floor, &entry);
        match passed {
            false => self.note_origin(
                op.id.origin,
                through,
                (self.run.number, op.sequence),
                op.sequence,
            ),
            // What a peer's layer was to go out as is gone with it.
            true => self.passed_over_origin(op.id.origin, through),
        }
        if mine {
            if !passed {
                // Sent by an earlier opening, and holding edits this one was given again.
                if !self.pending.iter().any(|sent| sent.id == op.id) && self.waits_from(through) {
                    self.rejoin();
                }
                self.own_through = self.own_through.max(through);
                self.own_numbered.push_back((op.sequence, through));
            }
            self.lacking.numbered(op.id.counter, op.sequence);
        }
        match entry {
            Entry::Operation(payload) => {
                let alone = held_unanswered(unanswered.filter(|_| !passed), op.id.origin, through);
                self.apply_operation(op, mine, payload, (!passed).then_some(through));
                if alone.is_some() {
                    self.bound(alone);
                }
                // The edit may have brought what does not read, or taken away the last of it.
                self.misread = self.confirmed.misread();
            }
            Entry::Reload {
                commit,
                replaced,
                state,
            } => {
                if replaced.is_none() && self.superseded(commit, op.base) {
                    return self.restart_superseded(&op);
                }
                // Read before the entry was let through (`missing_parts`). One longer than
                // `LARGEST_PART` (64 MiB) is passed through unread, so every replica reloads it
                // with no state alike: its identities are new, and what was on its way names
                // nothing in it.
                let state = match state {
                    Payload::Inline(bytes) => bytes,
                    Payload::Part(part) => self.payloads.get(&part).cloned().unwrap_or_default(),
                };
                self.read(
                    vec![Some(commit)],
                    Then::Reload {
                        unanswered: held_unanswered(unanswered, op.id.origin, through),
                        op,
                        commit,
                        replaced,
                        state,
                        first,
                    },
                );
            }
            Entry::Keep { commit, dropped_by } => {
                if mine {
                    self.forget_sent(op.id);
                }
                self.dropped_kept(dropped_by, mine);
                self.keep_stash(commit);
                self.applied = op.sequence;
                self.drop_reached_layers();
                self.take_heard_seal();
                self.seal_if_owed();
            }
        }
    }

    /// Whether what came after `commit`, which holds the order through `through`, leaves a restart
    /// from it nothing to start over: this replica is on a later seal, or the order took a
    /// replacement since, which starting over from before it would take back.
    fn superseded(&self, commit: CommitId, through: u64) -> bool {
        self.base != Some(commit) && self.sealed >= through
            || (self.replaced_by).is_some_and(|replaced| replaced.sequence > through)
    }

    /// `op` restarts the session from a seal another came after before the order had it (its
    /// holder lost the lease), or a replacement did: starting over from that one would drop what
    /// came between, so the content stays, and only what every replica counts of a restart is
    /// done. Edits on their way were made before it and are passed over, so each goes again.
    fn restart_superseded(&mut self, op: &SessionOp) {
        let positions = self.positions;
        self.restarted();
        self.applied = op.sequence;
        self.replaced_at = op.sequence;
        if op.id.origin == self.origin {
            self.forget_sent(op.id);
        }
        self.carry_pending(self.confirmed.clone(), positions);
        self.restart_settled(op.id);
        self.rebuild_visible();
        self.cover_if_settled();
        self.take_heard_seal();
    }

    /// The order passed over `op`: every replica does alike. One of this replica's own is gone.
    fn passed(&mut self, op: &SessionOp, mine: bool) {
        self.applied = op.sequence;
        // A peer's layer that the order holds through earlier entries leaves, even when this
        // one is passed over.
        self.drop_reached_layers();
        if mine && let Some(sent) = self.forget_sent(op.id) {
            self.lacking.dropped(op.id.counter);
            if let Some(id) = sent.reply {
                self.reply(id, Answer::Changed(false));
            }
            self.in_flight = 0;
            self.rebuild_visible();
            self.cover_if_settled();
        }
        self.take_heard_seal();
    }

    /// Forgets what this replica submitted as `id`, which came back numbered.
    fn forget_sent(&mut self, id: OpId) -> Option<Sent<C>> {
        let at = self.pending.iter().position(|sent| sent.id == id)?;
        self.pending.remove(at)
    }

    /// The order holds an operation this build does not know, which this replica cannot apply. The
    /// journal keeps it for a build that does, so this replica no longer edits, nor seals the
    /// content that lacks it: a seal would trim it from the journal.
    fn lock_unknown(&mut self) {
        self.incompatible = true;
        self.diverged = true;
    }

    /// `through` is the last of its maker's local edits it holds, or none when it is passed over.
    fn apply_operation(
        &mut self,
        op: SessionOp,
        mine: bool,
        payload: Payload,
        through: Option<u64>,
    ) {
        let id = op.id;
        let sequence = op.sequence;
        let readable = payload
            .part()
            .is_none_or(|part| part.length() <= LARGEST_PART);
        let operation = through
            .filter(|_| readable)
            .and_then(|through| Some((self.operation(&payload)?, through)));
        let Some((operation, through)) = operation else {
            if through.is_some() && readable {
                self.lock_unknown();
            }
            return self.passed(&op, mine);
        };
        self.applied = sequence;
        self.log_operation(sequence, operation.clone(), id.origin, through);
        if mine && let Some(sent) = self.forget_sent(id) {
            let unchanged = sent.operation.as_ref().is_some_and(|submitted| {
                C::encode_operation(submitted) == C::encode_operation(&operation)
            });
            self.confirmed.apply(&operation);
            self.in_flight = 0;
            if !unchanged {
                self.rebuild_visible();
            }
            self.cover_if_settled();
            return self.take_heard_seal();
        }
        if mine {
            // Made by an earlier opening of this replica: the order holds it, and now the
            // content shows it.
            let bytes = match &payload {
                Payload::Inline(bytes) => bytes.clone(),
                Payload::Part(_) => Vec::new(),
            };
            self.lacking.journaled(&bytes, Some(sequence));
        }
        if self.pending.is_empty() && self.unsent.is_empty() && !self.layered() {
            self.confirmed.apply(&operation);
            self.visible.apply(&operation);
            self.journal(Journaled::Applied(operation), None);
            return self.take_heard_seal();
        }
        // Another's edit, numbered before this replica's own: it goes beneath them. A peer's
        // layer that it commits leaves in the same landing.
        let unsettled = self.unsettled();
        let leaving = self.reached_layers();
        if !self.covered {
            self.confirmed.apply(&operation);
            self.peer_layers
                .retain(|client, _| !leaving.contains(client));
            self.rebuild_visible();
            return self.take_heard_seal();
        }
        self.peer_layers
            .retain(|client, _| !leaving.contains(client));
        // The layers stay on top.
        let local = self.unsettled_edits();
        self.beneath = None;
        match leaving.is_empty() {
            true => {
                self.visible.apply_beneath(
                    &mut self.confirmed,
                    &operation,
                    &local,
                    &mut Vec::new(),
                );
            }
            false => {
                self.confirmed.apply(&operation);
                self.visible = self.composed();
            }
        }
        self.journal(
            Journaled::Beneath {
                operation,
                unsettled,
                local,
            },
            None,
        );
        self.take_heard_seal();
    }

    /// A replacement or a restart landed: the content becomes `content`, outright, or for a
    /// restart with what the order numbered after its base carried onto it.
    fn reloaded(
        &mut self,
        op: SessionOp,
        commit: CommitId,
        replaced: Option<CommitId>,
        state: Vec<u8>,
        (first, unanswered): (u64, Option<Unanswered>),
        content: C,
    ) {
        let mut content = content;
        let restart = replaced.is_none();
        let mine = op.id.origin == self.origin;
        let shown = self.leave_shown(!restart);
        // A restart's state is its seal's, which the content it loads afresh does not take: it
        // is what the entries numbered after the seal were made on (`carried_from_seal`).
        let mut at_seal = None;
        match self.adopt_base_state(&state, op.sequence, Some(commit)) {
            Some(state) if restart => {
                let mut old = content.clone();
                if old.adopt_session_state(&state).is_err() {
                    self.incompatible = true;
                }
                at_seal = Some(old);
            }
            Some(state) if !state.is_empty() => {
                if content.adopt_session_state(&state).is_err() {
                    self.incompatible = true;
                }
            }
            Some(_) => {}
            None => self.incompatible = true,
        }
        let sent = match mine {
            true => self.forget_sent(op.id),
            false => None,
        };
        if restart {
            self.boundaries.clear();
        }
        self.ordered = None;
        let before = std::mem::take(&mut self.confirmed);
        // What the order numbered after the restart's seal (its base), which its commit does not
        // hold, goes on top of it, carried from what it was made on; every replica does alike.
        let mut carried = false;
        if let Some(at_seal) = at_seal {
            (content, carried) = self.carried_from_seal(at_seal, content, op.base, op.sequence);
        }
        self.applied = op.sequence;
        self.confirmed = content;
        self.misread = self.confirmed.misread();
        let lacks = !restart && self.replaced_lacks(op.id.origin, first, op.base);
        self.replaced_at = op.sequence;
        if restart {
            let positions = self.positions;
            self.restarted();
            self.positions.commit = Some(commit);
            let given = self.given.as_mut().and_then(|given| given.on.as_mut());
            for shown in self.shown_before.values_mut().chain(given) {
                shown.renumbered = true;
            }
            self.carry_pending(before, positions);
            self.history.restart();
            self.restarted_at = Some(commit);
            self.log.clear();
            self.base = Some(commit);
            self.replaced_by = None;
            if !carried {
                self.sealed = op.sequence;
                self.sealed_state = self.confirmed.session_state();
                self.own_numbered.retain(|(at, _)| *at > op.sequence);
                // The head holds the order through here: the journal starts from it.
                if self.is_holder() {
                    self.rebase_journal();
                }
            }
            self.restart_settled(op.id);
        } else {
            // What the stash of what was replaced lacks is dropped with that, and kept in history
            // (`dropped`). The tentative layer was never written, so is not kept.
            let own = (self.pending.iter())
                .filter(|sent| sent.operation.is_some())
                .map(|sent| sent.through)
                .chain(self.unsent.iter().map(|unsent| unsent.through))
                .any(|through| !mine || through >= first);
            if own || lacks {
                let content = match own {
                    true => self.unheld().clone(),
                    false => before,
                };
                self.dropped.push(Dropped {
                    by: op.sequence,
                    content,
                    own: own.then(|| self.edit_number()),
                    keep: None,
                });
            }
            self.replaced_by = Some(Replaced {
                by: commit,
                sequence: op.sequence,
                origin: op.id.origin,
                edit: first - 1,
            });
            self.clear_history();
            self.drop_unconfirmed();
            self.lacking.replaced();
            self.resnapshot = true;
            // It drops what was made on the content it replaced.
            self.shown_before.clear();
            if let Some(replaced) = replaced {
                self.keep_stash(replaced);
            }
        }
        if let Some(unanswered) = unanswered {
            self.bound(Some(unanswered));
        }
        self.replace_settled();
        // A barrier landed: what was refused for being beneath it goes now.
        if self.merge_retry.at.take().is_some() && self.is_holder() {
            self.jobs.push_back(Job::Reconcile);
        }
        if let Some(id) = sent.and_then(|sent| sent.reply) {
            self.reply(id, Answer::Changed(true));
        }
        self.landed_anew(shown, restart);
    }

    /// A restart of this holder's landed, or never will.
    fn restart_settled(&mut self, id: OpId) {
        self.reloading.retain(|restart| *restart != id);
        self.reconcile_held_back();
    }

    fn restarting(&self) -> bool {
        !self.reloading.is_empty()
            || self
                .reloads_putting
                .iter()
                .any(|reload| reload.replaced.is_none())
    }

    /// Reconciles with a head that moved while a restart or what a replacement dropped held that
    /// back (`reconcile`), once neither does.
    fn reconcile_held_back(&mut self) {
        if self.reconcile_after && !self.restarting() && !self.owes_dropped() {
            self.reconcile_after = false;
            self.jobs.push_back(Job::Reconcile);
        }
    }

    /// Lets go of restarts on their way as the connection went: the order this device numbers
    /// now would never bring them, and they would hold back its seals until it is back. The
    /// holder restarts again once a seal finds it due.
    fn drop_restarts(&mut self) {
        self.pending
            .retain(|sent| !matches!(sent.entry, Entry::Reload { replaced: None, .. }));
        self.reloads_putting
            .retain(|reload| reload.replaced.is_some());
        self.reloading.clear();
        self.reconcile_held_back();
    }

    /// `carried_from_seal`, of what this replica applied after the seal (`through`) and before
    /// `until`.
    fn carried_from_seal(&self, at_seal: C, fresh: C, through: u64, until: u64) -> (C, bool) {
        // The log reaches back to the seal: no seal lands between it and the restart, and one
        // the log outgrew there would drop entries on every replica alike.
        debug_assert!(
            self.log.len() < LOG_LIMIT
                || self
                    .log
                    .front()
                    .is_some_and(|logged| logged.sequence <= through),
            "the log covers what came after the restart's seal"
        );
        let numbered = self
            .log
            .iter()
            .filter(|logged| logged.sequence > through && logged.sequence < until)
            .map(|logged| (logged.sequence, &logged.operation));
        carried_from_seal(numbered, at_seal, fresh)
    }

    /// A stash the order keeps, or a reload, is sealed at once: what it changed reaches the
    /// head without waiting for a pause.
    fn seal_if_owed(&mut self) {
        let queued = self.jobs.iter().any(|job| matches!(job, Job::Seal { .. }));
        if self.is_holder() && self.owes() && !queued && !self.sealing {
            self.sealing = true;
            self.jobs.push_back(Job::Seal {
                sealing: Sealing::Due,
                reply: None,
            });
        }
    }

    fn drop_unconfirmed(&mut self) {
        let reloads: Vec<Sent<C>> = std::mem::take(&mut self.pending)
            .into_iter()
            .filter(|sent| sent.operation.is_none())
            .collect();
        self.pending = reloads.into();
        self.unsent.clear();
        self.carried.clear();
        self.in_flight = 0;
        self.covered = true;
    }

    /// Whether it holds nothing the order lacks: no edit unsent or waiting, no seal
    /// owed, and no replacement queued or on its way (`replacing_from`), which is an edit too,
    /// though its stash and reload are not sent yet.
    fn is_clean(&self) -> bool {
        self.pending.is_empty()
            && self.unsent.is_empty()
            && self.replacing_from.is_none()
            && !self.owes_dropped()
            && !self.owes()
    }

    /// Whether the holder owes a seal: the order went past its last seal, or a stash waits to
    /// be kept.
    fn owes(&self) -> bool {
        self.loaded && self.is_holder() && (self.applied > self.sealed || !self.keep.is_empty())
    }

    /// Whether a seal now would leave this holder owing less: no merge waiting for parts it
    /// could not read, no restart of its own on its way, and no retry waiting.
    fn seal_would_settle(&self) -> bool {
        self.owes()
            && !self.diverged
            && !self.owes_dropped()
            && self.merge_retry.failures == 0
            && self.reloading.is_empty()
            && self.reloads_putting.is_empty()
            && self.seal_retry.at.is_none_or(|at| self.now >= at)
            && self.seal_refused_at != Some(self.applied)
    }

    fn has_unsealed_work(&self) -> bool {
        self.applied > self.sealed || !self.keep.is_empty()
    }

    /// How many of this replica's own edits show on top of what the order applied: those in
    /// flight, those unsent, and the tentative layer's.
    fn unsettled(&self) -> u64 {
        self.in_flight
            + self.tentative.len() as u64
            + self.peer_edits() as u64
            + self.unsent.iter().map(|unsent| unsent.weight).sum::<u64>()
    }

    fn cover_if_settled(&mut self) {
        if self.unsettled() == 0 {
            self.covered = true;
        }
    }

    fn journal(&mut self, entry: Journaled<C::Op>, origin: Option<EditorId>) {
        self.stored_form = None;
        self.described = true;
        self.changes += 1;
        let replaced = matches!(entry, Journaled::Replaced);
        if self.landed.len() >= JOURNAL_LIMIT || replaced {
            let adds = matches!(
                entry,
                Journaled::Edited { unsettled, .. } | Journaled::Under { unsettled, .. }
                    if unsettled > 0
            );
            self.covered = self.unsettled() == 0 && !adds;
            self.reproject();
            return;
        }
        if self.editors.is_empty() {
            return;
        }
        let landed = match entry {
            Journaled::Edited {
                operation,
                unsettled,
            } => Landed::On {
                operation,
                unsettled,
            },
            Journaled::Applied(operation) => Landed::On {
                operation,
                unsettled: 0,
            },
            Journaled::Beneath {
                operation,
                unsettled,
                local,
            } => Landed::Beneath {
                operation,
                unsettled,
                local,
            },
            Journaled::Under {
                operation,
                unsettled,
                above,
            } => Landed::Under {
                operation,
                unsettled,
                above,
            },
            Journaled::Relaid { unsettled, local } => Landed::Relaid { unsettled, local },
            Journaled::Replaced => return,
        };
        let kept = (!self.resnapshot).then(|| landed.clone());
        if !self.projected.land(landed) {
            return self.reproject();
        }
        if let Some(landed) = kept {
            self.landed.push((landed, origin));
        }
    }

    fn reproject(&mut self) {
        self.landed.clear();
        self.resnapshot = true;
        if !self.editors.is_empty() {
            self.projected = Settling::new(self.visible.clone(), Vec::new());
        }
    }

    fn replace_visible(&mut self, visible: C) {
        self.visible = visible;
        self.journal(Journaled::Replaced, None);
    }

    fn edit(&mut self, operation: C::Op, origin: Option<EditorId>) -> bool {
        if self.visible.refuses(&operation) {
            return false;
        }
        self.edited_since.get_or_insert(self.now);
        self.last_edit = Some(self.now);
        if self.diverged {
            self.error(DIVERGED);
            return false;
        }
        // Made while a tentative layer is held, here or by a peer: it goes beneath the
        // layers, which stay on top.
        if self.layered() {
            // The editors are told it lands beneath the layer, unless what they show does not
            // follow this replica's own edits one by one (`covered`), when they are shown it
            // afresh.
            if !self.covered {
                self.queue(operation, self.edit_number(), self.edits_through());
                self.rebuild_visible();
                self.flush();
                return true;
            }
            let above: Vec<C::Op> = self.layer_edits();
            let mut beneath = match self.beneath.take() {
                Some(beneath) => beneath,
                None => self.layer_free(),
            };
            self.visible
                .apply_beneath(&mut beneath, &operation, &above, &mut Vec::new());
            self.beneath = Some(beneath);
            let unsettled = self.unsettled() + 1;
            self.journal(
                Journaled::Under {
                    operation: operation.clone(),
                    unsettled,
                    above: above.len() as u64,
                },
                origin,
            );
            self.queue(operation, self.edit_number(), self.edits_through());
            self.flush();
            return true;
        }
        self.visible.apply(&operation);
        let unsettled = self.unsettled() + 1;
        self.journal(
            Journaled::Edited {
                operation: operation.clone(),
                unsettled,
            },
            origin,
        );
        self.queue(operation, self.edit_number(), self.edits_through());
        self.flush();
        true
    }

    /// The last local edit that what is made now holds: the one just taken, or the last of those
    /// what it became as it was carried over a restart holds.
    fn edits_through(&self) -> u64 {
        self.edit_number().max(self.carried_through)
    }

    /// Queues `operation`, the local edits `first` through `through`, to submit.
    fn queue(&mut self, operation: C::Op, first: u64, through: u64) {
        let payload = C::encode_operation(&operation);
        let size = payload.len();
        self.lacking.add(payload);
        let oversized = size > LARGEST_RELAYED_OPERATION;
        let leftover = match self.unsent.back_mut() {
            // One the server was sent is numbered here by itself (`Submitted::unanswered`).
            Some(last)
                if !oversized
                    && last.size + size <= LARGEST_RELAYED_OPERATION
                    && last.through > self.kept_submitted =>
            {
                let leftover = C::absorb_operation(&mut last.operation, operation);
                if leftover.is_none() {
                    // An upper bound: absorbing can shrink `last` (a later put replaces an
                    // earlier one), so a long burst starts a new operation sooner than its
                    // real size needs.
                    last.size += size;
                    last.weight += 1;
                    last.through = through;
                }
                leftover
            }
            _ => Some(operation),
        };
        self.unsent.extend(leftover.map(|operation| Unsent {
            operation,
            size,
            weight: 1,
            first,
            through,
        }));
    }

    /// Submits the next operation waiting, once nothing of this replica's is in flight: what is
    /// typed meanwhile is absorbed into one edit (projects/be3/decisions/a_replica_keeps_one_edit_in_flight.md).
    fn flush(&mut self) {
        if !self.released {
            self.submit_reloads();
        }
        // A put that failed goes again on its timer (`tick`), whatever asks meanwhile.
        // Of an order about to be started over, the server may hold a submission it then drops,
        // or number one it does. (None is told that it was on a block with no commit.)
        if !self.loaded
            || self.released
            || (self.starts_over.is_some() && self.base.is_some() && !self.state.is_made_up())
            || self.rejoins()
            || self.put_retry.at.is_some()
            || self.diverged
            || self.putting()
            // Numbered, it would count those before it as held (`Submitted::through`).
            || self.pending.iter().any(Sent::is_edit)
            || self.keeps_own()
            || self.replacing()
        {
            return;
        }
        let Some(unsent) = self.unsent.front() else {
            return;
        };
        let unanswered = self.may_be_numbered(unsent.through);
        // The join on its way says whether the server's order holds it.
        if unanswered.is_some() && !self.is_holder() {
            return;
        }
        let operation = C::encode_operation(&unsent.operation);
        let Some(payload) = self.payload_of(operation) else {
            return;
        };
        let Some(Unsent {
            operation,
            weight,
            through,
            ..
        }) = self.unsent.pop_front()
        else {
            return;
        };
        self.in_flight = weight;
        let entry = Entry::Operation(payload.clone());
        // With those before it that came to nothing, or were lost as the device stopped, but not
        // those an entry on its way counts already.
        let counted = self.pending.iter().map(|sent| sent.through).max();
        let held = self.own_through.max(self.numbering.number(0));
        let first = held.max(counted.unwrap_or_default()) + 1;
        let submission = self.submission((first, through), unanswered, entry.clone());
        self.lacking.submitted(submission.id.counter, weight);
        self.pending.push_back(Sent {
            submitted_at: self.now,
            seals_heard: self.seals_heard,
            not_taken: Retry::default(),
            id: submission.id,
            operation: Some(operation),
            first,
            through,
            payload,
            entry,
            went: !self.state.is_made_up(),
            unanswered,
            made_on: None,
            reply: None,
        });
        if !self.state.is_made_up() {
            self.kept_submitted = self.kept_submitted.max(through);
        }
        self.note_submitted();
        self.out.push(Effect::Submit {
            replica: self.id,
            epoch: self.epoch,
            submission,
        });
    }

    /// `Submitted::unanswered` of the local edits through `through`, as this device numbers them.
    fn may_be_numbered(&self, through: u64) -> Option<Run> {
        let sent = self.state.is_made_up() && through <= self.kept_submitted;
        sent.then(|| self.sent_in())
    }

    /// A submission of `entry`, holding the local edits `first` through `through`, based on what
    /// this replica applied.
    fn submission(
        &mut self,
        (first, through): (u64, u64),
        unanswered: Option<Run>,
        entry: Entry,
    ) -> Submission {
        self.counter += 1;
        Submission {
            id: OpId {
                origin: self.origin,
                counter: self.counter,
            },
            base: self.applied,
            barrier: false,
            payload: Submitted {
                first,
                through,
                unanswered,
                entry,
            }
            .encode(),
        }
    }

    /// The local edits a reload submitted now holds (`Submitted::through`): those a replacement on
    /// its way counts as in the order, otherwise those the order holds already. Never edits still
    /// unsent: a replica opened again after a crash would take them as ordered and not send them.
    fn entry_through(&self) -> u64 {
        match self.replacing_from {
            Some(from) => self.numbering.number(from),
            None => self.own_through.max(self.numbering.number(0)),
        }
    }

    /// Submits the stash `commit` of what the replacement `by` dropped, unless another's came first.
    fn submit_keep(&mut self, commit: CommitId, by: u64) {
        let Some(at) = self.dropped.iter().position(|dropped| dropped.by == by) else {
            return;
        };
        // Those of this replica's dropped before it are in the order: they are kept in turn.
        let own = self.dropped[at].own;
        let through = own.unwrap_or(self.own_through.max(self.numbering.number(0)));
        let entry = Entry::Keep {
            commit,
            dropped_by: by,
        };
        let submission = self.submission((through + 1, through), None, entry.clone());
        let id = submission.id;
        self.pending.push_back(Sent {
            submitted_at: self.now,
            seals_heard: self.seals_heard,
            not_taken: Retry::default(),
            id,
            operation: None,
            first: through + 1,
            through,
            payload: Payload::Inline(Vec::new()),
            entry,
            went: !self.state.is_made_up(),
            unanswered: None,
            made_on: None,
            reply: None,
        });
        self.note_submitted();
        self.out.push(Effect::Submit {
            replica: self.id,
            epoch: self.epoch,
            submission,
        });
        self.dropped[at].keep = Some(id);
    }

    /// Submits a reload to `commit`: a restart from the seal that holds the order through
    /// `through`, or a replacement made on what this replica had applied by then.
    fn submit_reload(
        &mut self,
        commit: CommitId,
        replaced: Option<CommitId>,
        state: Vec<u8>,
        reply: Option<RequestId>,
        through: u64,
        first: u64,
    ) {
        let reload = PendingReload {
            commit,
            replaced,
            state: self.base_state(state, None, self.applied, &[]),
            reply,
            through,
            first,
        };
        self.reloads_putting.push_back(reload);
        self.submit_reloads();
    }

    /// Submits the reloads waiting, in order, each once its state can go: inline, or by the
    /// part it is put as (`payload_of`), which the replica waits for, sealing nothing, as for a
    /// reload on its way.
    fn submit_reloads(&mut self) {
        while let Some(reload) = self.reloads_putting.front() {
            // Sent as the session ended, it would be numbered before the edits it holds. And made
            // on what the order does not hold yet, it would bring that in a second time.
            let beside = self.head_beside.is_some_and(|head| self.base == Some(head));
            if self.put_retry.at.is_some()
                || self.session_ended()
                || beside && !self.state.is_made_up()
            {
                return;
            }
            let Some(state) = self.payload_of(reload.state.clone()) else {
                return;
            };
            let Some(reload) = self.reloads_putting.pop_front() else {
                return;
            };
            self.submit_reload_entry(reload, state);
        }
    }

    fn submit_reload_entry(&mut self, reload: PendingReload, state: Payload) {
        let PendingReload {
            commit,
            replaced,
            reply,
            through,
            first,
            ..
        } = reload;
        let entry = Entry::Reload {
            commit,
            replaced,
            state: state.clone(),
        };
        let (local, unanswered) = match replaced {
            // An edit too, by its own number: the one before `first`.
            Some(_) => (first - 1, self.may_be_numbered(first - 1)),
            None => (self.entry_through(), None),
        };
        self.counter += 1;
        let submission = Submission {
            id: OpId {
                origin: self.origin,
                counter: self.counter,
            },
            base: through,
            barrier: true,
            payload: Submitted {
                first,
                through: local,
                unanswered,
                entry: entry.clone(),
            }
            .encode(),
        };
        if replaced.is_some() && !self.state.is_made_up() {
            self.kept_submitted = self.kept_submitted.max(local);
        }
        let id = submission.id;
        if replaced.is_none() {
            self.reloading.push(id);
        }
        self.pending.push_back(Sent {
            submitted_at: self.now,
            seals_heard: self.seals_heard,
            not_taken: Retry::default(),
            id,
            operation: None,
            first,
            through: local,
            // The part its state went by, kept until it lands (`prune_payloads`).
            payload: state,
            entry,
            went: !self.state.is_made_up(),
            unanswered,
            made_on: Some(through),
            reply,
        });
        self.note_submitted();
        self.out.push(Effect::Submit {
            replica: self.id,
            epoch: self.epoch,
            submission,
        });
    }

    /// Submits again, each under its id, what the order did not take (`Sent::not_taken`): what
    /// went before the last seal heard, as that seal trimmed the journal, which may have been
    /// full, and what waited its time, as nothing else may tell that its cause passed (a write to
    /// the device or the server's store that failed, say); or, `at_once`, all of it.
    fn submit_not_taken(&mut self, at_once: bool) {
        for sent in &mut self.pending {
            let sealed = sent.seals_heard < self.seals_heard;
            if !sent
                .not_taken
                .at
                .is_some_and(|at| at_once || sealed || self.now >= at)
            {
                continue;
            }
            sent.not_taken.at = None;
            sent.seals_heard = self.seals_heard;
            let submission = Submission {
                id: sent.id,
                base: sent.made_on.unwrap_or(self.applied),
                barrier: sent.made_on.is_some(),
                payload: Submitted {
                    first: sent.first,
                    through: sent.through,
                    unanswered: sent.unanswered,
                    entry: sent.entry.clone(),
                }
                .encode(),
            };
            self.out.push(Effect::Submit {
                replica: self.id,
                epoch: self.epoch,
                submission,
            });
        }
    }

    /// How the host answered the submission `counter`.
    fn answer_submitted(&mut self, counter: u64, outcome: Outcome) {
        // A change waiting on what it submitted (a replacement) is answered once the server holds
        // it: a host that waits for the answer may be what would hand this replica the order.
        let sent = (self.pending.iter_mut()).find(|sent| sent.id.counter == counter);
        let taken = match outcome {
            Outcome::Held | Outcome::Kept => Some(true),
            Outcome::NotTaken(_) => Some(false),
            Outcome::Unanswered(_) => None,
        };
        if let Some(taken) = taken
            && let Some(id) = sent.and_then(|sent| sent.reply.take())
        {
            self.reply(id, Answer::Changed(taken));
        }
        // A restart that never reached the order would hold seals back for good (`reloading`):
        // it is let go, as a replacement the server refused is, which its asker was told. Should
        // the server have numbered it after all, it lands as any reload does. A stash to keep, and
        // a replacement never answered, go the way an edit does, below.
        if !matches!(outcome, Outcome::Held | Outcome::Kept)
            && let Some(at) = self.pending.iter().position(|sent| {
                let restart = matches!(sent.entry, Entry::Reload { replaced: None, .. });
                let refused = sent.made_on.is_some() && matches!(outcome, Outcome::NotTaken(_));
                sent.id.counter == counter && (restart || refused)
            })
            && let Some(sent) = self.pending.remove(at)
        {
            let (Outcome::NotTaken(error) | Outcome::Unanswered(error)) = outcome else {
                return;
            };
            self.restart_settled(sent.id);
            self.replace_settled();
            self.error(format!("a reload did not reach the session: {error}"));
            self.jobs.push_back(Job::Unblocked);
            return;
        }
        match outcome {
            Outcome::Held => self.lacking.held(counter),
            Outcome::Kept => {}
            Outcome::NotTaken(error) => {
                if let Some(sent) = self
                    .pending
                    .iter_mut()
                    .find(|sent| sent.id.counter == counter)
                {
                    sent.not_taken.failed(self.now);
                }
                self.error(format!("an edit did not reach the session: {error}"));
                self.submit_not_taken(false);
                self.reconcile_held_back();
            }
            // Numbered by this device since.
            Outcome::Unanswered(_)
                if (self.pending.iter())
                    .any(|sent| sent.id.counter == counter && sent.unanswered.is_some()) => {}
            // The order may hold it: this device numbers it once it is in no session (`Lease`), or
            // the host opens the replica again once it is back in one, giving it again what this
            // one had not had numbered. (One refused for a
            // key not on the device yet is held by the host, which submits it again once the
            // key arrives.)
            Outcome::Unanswered(error) => {
                // A stash to keep goes again after a while, as the order may hold it twice, or it
                // would hold back every seal. That is no failure, which would let a seal go first
                // (`owes_dropped`).
                if let Some(sent) = self.pending.iter_mut().find(|sent| {
                    sent.id.counter == counter && matches!(sent.entry, Entry::Keep { .. })
                }) {
                    sent.not_taken.at = Some(self.now + RETRY_INTERVAL);
                }
                self.error(format!("an edit did not reach the session: {error}"));
            }
        }
    }

    /// Records `operation`, made at `at` in its editor's gesture `gesture` or outside any, for
    /// undo against the content it is applied to, beneath any tentative layer, and makes it.
    fn record_and_edit(
        &mut self,
        operation: C::Op,
        origin: Option<EditorId>,
        gesture: Option<u64>,
        at: u64,
    ) -> bool {
        self.unheld();
        let content = beneath_layers(&self.beneath, self.layered(), &self.visible);
        if !self.in_history() {
            self.history
                .record(content, &operation, origin, gesture, at);
        }
        self.edit(operation, origin)
    }

    /// Takes the blocks of the move `of` in (`into`) or lets them go, or takes back or makes again
    /// what the move edited here (`History::step_move`), by the operations answered: none if the
    /// type refuses. `made` is what a replica before this one answered.
    fn step_move(
        &mut self,
        of: BlockMove,
        step: MoveStep,
        into: bool,
        made: Option<Vec<Vec<u8>>>,
    ) -> Option<Vec<C::Op>> {
        let undone = step == MoveStep::Undone;
        let content = beneath_layers(&self.beneath, self.layered(), &self.visible);
        if step != MoveStep::Made
            && let Some(operations) =
                self.history
                    .step_move(content, of.id, undone, &of.leaving(into))
        {
            return Some(operations);
        }
        // It has no step of it here: another replica of the block made its part.
        let operations = match made {
            Some(made) => made
                .iter()
                .map(|operation| C::decode_operation(operation).ok())
                .collect::<Option<_>>()?,
            None => {
                let mut after = self.visible.clone();
                let mut operations = Vec::new();
                for change in of.changes(into) {
                    for operation in after.child_operations(change, self.client)? {
                        after.apply(&operation);
                        operations.push(operation);
                    }
                }
                operations
            }
        };
        if !undone
            && self
                .visible
                .refuses_child(&operations, &of.leaving(into))
                .is_none()
        {
            let mut content = content.clone();
            for operation in &operations {
                self.history.record_move(&content, operation, of.clone());
                content.apply(operation);
            }
        }
        Some(operations)
    }

    /// Handles what `editor` sent, relayed at `at`: never later than this replica's clock, as
    /// a relay ticks the module to its stamp before its input (`GuestReplica::message`).
    fn handle_editor(&mut self, editor: EditorId, message: FromEditor, at: u64) {
        let Some(&editable) = self.editors.get(&editor) else {
            return;
        };
        match message {
            FromEditor::Operate {
                gesture,
                operation: bytes,
            } => {
                // Counted taken or refused, as the host counts what it relays (`attach`).
                *self.acknowledged.entry(editor).or_default() += 1;
                // Made in a gesture this replica ended: its editor, told, lets it go itself.
                let voided = self
                    .held_now
                    .is_some_and(|(gesture, _)| self.voided.contains(&gesture));
                // The host's own edits are no one's to undo (`HOST_EDITOR`).
                let shown = self.shown_reloads.get(&editor).copied();
                let took = editable
                    && C::decode_operation(&bytes).is_ok_and(|operation| {
                        let operation = match editor {
                            be_sdk_type_api::HOST_EDITOR => {
                                self.made_on_what_the_host_reads(operation)
                            }
                            _ if self.given.is_some() => self.given_again(operation),
                            _ => self.carried_from(shown, operation),
                        };
                        let Some(operation) =
                            operation.filter(|operation| !self.visible.refuses(operation))
                        else {
                            return false;
                        };
                        match (editor, self.held_now) {
                            // Made in its editor's open tentative gesture: held in the layer.
                            (_, Some((gesture, serial))) => self.hold(
                                gesture,
                                serial,
                                operation,
                                Some(editor),
                                editor != be_sdk_type_api::HOST_EDITOR,
                                at,
                            ),
                            (be_sdk_type_api::HOST_EDITOR, None) => {
                                self.edit(operation, Some(editor))
                            }
                            _ => self.record_and_edit(operation, Some(editor), gesture, at),
                        }
                    });
                if !took {
                    let shown = shown.and_then(|shown| self.shown_before.get_mut(&shown));
                    let given = self.given.as_mut().and_then(|given| given.on.as_mut());
                    for on in shown.into_iter().chain(given) {
                        on.in_step = None;
                    }
                }
                // A refused operation never lands as the editor's, so it is told what holds
                // now: otherwise it would take a later one landing as its own for this one.
                if !took && !voided && !self.holding.contains(&editor) {
                    self.snapshot_to(editor);
                }
            }
            // Given again, it says what an earlier replica showed: the one before this one said
            // what its editors show, and none after a stop counted the reloads as this one does.
            FromEditor::Shown { .. } if self.resending => {}
            FromEditor::Shown { reloads } => {
                self.shown_reloads.insert(editor, reloads);
                self.fell_behind.remove(&editor);
                self.prune_shown();
            }
            FromEditor::FollowLacking => self.lacking.follow(editor),
            FromEditor::DismissLacking(id) => self.lacking.dismiss(id),
            FromEditor::Gesture { id, gesture: phase } if editable => {
                let gesture = GestureId {
                    editor: Some(editor),
                    id,
                };
                let operations = match phase {
                    // `follow` opened it, and ends a tentative gesture a message ends.
                    Gesture::BeginTentative => Vec::new(),
                    Gesture::Begin | Gesture::BeginMove(_) | Gesture::Commit
                        if self.in_history() =>
                    {
                        Vec::new()
                    }
                    Gesture::Begin | Gesture::BeginMove(_) => {
                        // One already open under this name commits first, as a commit would.
                        self.history.commit(gesture);
                        let moved = match phase {
                            Gesture::BeginMove(moved) => Some(moved),
                            _ => None,
                        };
                        self.history.begin(gesture, GestureKind::Group(moved));
                        Vec::new()
                    }
                    Gesture::Commit => {
                        self.history.commit(gesture);
                        Vec::new()
                    }
                    Gesture::Cancel => {
                        let cancelled = self.step_back(|history, content| Stepped {
                            operations: history.cancel(content, gesture),
                            ..Stepped::default()
                        });
                        cancelled.operations
                    }
                };
                for operation in operations {
                    self.edit(operation, None);
                }
            }
            FromEditor::Break if editable => {
                if !self.in_history() {
                    self.history.split(Some(editor));
                }
            }
            FromEditor::ShowPresence { kind, value } => self.set_presence(kind, value),
            FromEditor::SendToPeers {
                to,
                channel,
                payload,
            } => self.send(to, &SessionMessage::Channel { channel, payload }),
            FromEditor::Resend => self.snapshot_to(editor),
            FromEditor::Read {
                token,
                offset,
                length,
            } => self.read_range(Reader::Editor { editor, token }, offset, length),
            FromEditor::PutPart { token, bytes } if editable => {
                let put = self.token();
                self.out.push(Effect::PutPart {
                    replica: self.id,
                    token: put,
                    bytes,
                });
                self.puts.insert(put, Putting::Editor { editor, token });
            }
            FromEditor::Append {
                token,
                bytes,
                along,
            } if editable && self.has_log => {
                let call = self.token();
                self.out.push(Effect::Append {
                    replica: self.id,
                    token: call,
                    bytes,
                    along,
                });
                self.appends.insert(call, (editor, token));
            }
            FromEditor::Append { token, .. } => self.tell_editor(
                editor,
                &ToEditor::Appended {
                    token,
                    result: Err(be_block_content::LogNotAppended {
                        id: None,
                        why: match self.has_log {
                            true => "the editor is attached read-only".to_owned(),
                            false => "this type keeps no log".to_owned(),
                        },
                    }),
                },
            ),
            FromEditor::LetGoRefused { id } if editable && self.has_log => {
                self.out.push(Effect::LetGoRefused {
                    replica: self.id,
                    id,
                });
            }
            FromEditor::LetGoRefused { .. } => {}
            FromEditor::ReadLog { token, from, limit } if self.has_log => {
                let call = self.token();
                self.out.push(Effect::ReadLog {
                    replica: self.id,
                    token: call,
                    from,
                    limit,
                });
                self.log_reads.insert(call, Some((editor, token)));
            }
            FromEditor::ReadLog { token, .. } => self.tell_editor(
                editor,
                &ToEditor::LogRead {
                    token,
                    result: Err("this type keeps no log".to_owned()),
                },
            ),
            FromEditor::PutPart { token, .. } => self.tell_editor(
                editor,
                &ToEditor::PartPut {
                    token,
                    result: Err("the editor is attached read-only".to_owned()),
                },
            ),
            FromEditor::Gesture { .. } | FromEditor::Break => {}
        }
    }

    /// Keeps entries of the log heard or read, each id once at its first place, and has the
    /// description fold them; answers those it had not, or now tells better. A type whose
    /// content folds nothing of its log keeps none of it: each editor keeps its own.
    fn take_log(
        &mut self,
        items: Vec<be_block_content::LogItem>,
    ) -> Vec<be_block_content::LogItem> {
        if self.fold.is_none() {
            return items;
        }
        let mut fresh = Vec::new();
        for item in items {
            let seq = item.seq;
            match self.signed_log.take(item) {
                crate::editor::Taken::Held => continue,
                // A repeat's place may be the one the fold waits on.
                crate::editor::Taken::Skipped => {
                    self.log_grew = true;
                    continue;
                }
                crate::editor::Taken::New => self.log_grew = true,
                // Folded already as it was told then, or at a later place: the fold starts over.
                crate::editor::Taken::Changed | crate::editor::Taken::Moved => {
                    self.described = true
                }
            }
            fresh.extend(self.signed_log.items.get(&seq).cloned());
        }
        fresh
    }

    /// Entries appended to the log, or that it holds none or cannot be read now, which every
    /// editor hears.
    fn logged(&mut self, size: Option<u64>, items: Vec<be_block_content::LogItem>) {
        let read_none = items.is_empty();
        self.log_size = self.log_size.max(size.unwrap_or(0));
        let fresh = self.take_log(items);
        self.read_on();
        if fresh.is_empty() && !read_none {
            return;
        }
        let editors: Vec<EditorId> = self.editors.keys().copied().collect();
        for editor in editors {
            let items = fresh.clone();
            self.tell_editor(editor, &ToEditor::Logged { size, items });
        }
    }

    #[allow(clippy::single_match)] // the arm left out says, in a comment, why nothing is done
    fn answer_log_read(&mut self, token: Token, result: Result<be_block_content::LogPage, String>) {
        let reader = self.log_reads.remove(&token).flatten();
        if let Ok(page) = &result {
            self.log_size = self.log_size.max(page.size.unwrap_or(0));
            self.take_log(page.items.clone());
            // The replica's own read goes on from where it held up to, a page at a time, while
            // the server answers more; one that failed, or answered nothing, is not tried
            // again until the replica hears an entry, or opens again.
            if reader.is_none() && !page.items.is_empty() {
                self.read_on();
            }
        }
        match (reader, result) {
            (Some((editor, token)), result) => {
                self.tell_editor(editor, &ToEditor::LogRead { token, result });
            }
            // The replica's own read as it opens fails when the host is stopping, restarting
            // its module, or offline with nothing kept: it describes the content without the
            // log until it hears entries, and reads again as it next opens.
            (None, _) => {}
        }
    }

    /// Has a type whose content folds its log read it on from the first place it lacks, a page
    /// at a time, while the log is longer than what it holds from its start (it heard entries
    /// past a gap, or has read only the first pages), so its description folds it whole. One
    /// read at a time.
    fn read_on(&mut self) {
        if self.fold.is_none() || !self.loaded || self.log_reads.values().any(Option::is_none) {
            return;
        }
        let mut from = self.folded.as_ref().map_or(0, |(_, through)| *through);
        while self.signed_log.holds(from) {
            from += 1;
        }
        let heard = self
            .signed_log
            .items
            .last_key_value()
            .map_or(0, |(seq, _)| seq + 1);
        // The first read is made whatever the log holds: it is what follows the log.
        if self.log_read && from >= self.log_size.max(heard) {
            return;
        }
        self.log_read = true;
        let token = self.token();
        self.out.push(Effect::ReadLog {
            replica: self.id,
            token,
            from: Some(from),
            limit: LOG_OPENED,
        });
        self.log_reads.insert(token, None);
    }

    fn answer_part_put(&mut self, put: Token, result: Result<be_block_content::PartRef, String>) {
        match self.puts.remove(&put) {
            Some(Putting::Editor { editor, token }) => {
                self.tell_editor(editor, &ToEditor::PartPut { token, result });
            }
            Some(Putting::Operation(hash)) => self.put_answered(hash, result),
            Some(Putting::State(hash)) => self.state_put(hash, result),
            None => {}
        }
    }

    /// Reads `length` bytes of the visible content's stored form from `offset`: the bytes it
    /// holds, and the parts it left in the store through `read-part`. An editor of a type that
    /// loads only its first part reads the rest this way.
    fn read_range(&mut self, reader: Reader, offset: u64, length: u64) {
        let end = offset.saturating_add(length);
        let mut planned = Vec::new();
        let parts = self.visible.parts();
        let mut at = 0;
        let mut leaves = vec![&parts];
        while let Some(part) = leaves.pop() {
            let start = at;
            let stop = start + part.length();
            if let be_block_content::Part::Node { parts, .. } = part {
                if stop > offset && start < end {
                    leaves.extend(parts.iter().rev());
                } else {
                    at = stop;
                }
                continue;
            }
            at = stop;
            if stop <= offset || start >= end {
                continue;
            }
            let from = offset.max(start) - start;
            let to = end.min(stop) - start;
            match part {
                be_block_content::Part::Bytes(bytes) => {
                    let from = usize::try_from(from).unwrap_or(usize::MAX);
                    let to = usize::try_from(to).unwrap_or(usize::MAX);
                    planned.push(Err(bytes[from..to].to_vec()));
                }
                be_block_content::Part::Reused(part) => {
                    let held = self.visible.reused_bytes(*part);
                    let span = usize::try_from(from).ok().zip(usize::try_from(to).ok());
                    match held
                        .as_deref()
                        .zip(span)
                        .and_then(|(held, (from, to))| held.get(from..to))
                    {
                        Some(bytes) => planned.push(Err(bytes.to_vec())),
                        None => planned.push(Ok((*part, from, to - from))),
                    }
                }
                be_block_content::Part::Node { .. } => {}
            }
        }
        drop(parts);
        let mut pieces = Vec::with_capacity(planned.len());
        for plan in planned {
            match plan {
                Err(bytes) => pieces.push(Piece::Ready(bytes)),
                Ok((part, offset, length)) => {
                    let read = self.token();
                    self.out.push(Effect::ReadPart {
                        replica: self.id,
                        token: read,
                        part,
                        offset,
                        length,
                    });
                    pieces.push(Piece::Waiting(read));
                }
            }
        }
        self.ranges.push(RangeRead { reader, pieces });
        self.finish_ranges();
    }

    fn answer_part_read(&mut self, token: Token, result: Result<Vec<u8>, String>) {
        if self.answer_merge_read(token, &result) {
            return;
        }
        if let Some(part) = self.reading.remove(&token) {
            return self.answer_payload(part, result);
        }
        for range in &mut self.ranges {
            range.fill(token, &result);
        }
        self.finish_ranges();
    }

    /// A part read a replica of the block before this one made under `epoch`, for an editor's
    /// range read it carried (`ranges_before`). A range is planned once, so every part read it
    /// waits on was made under the one epoch it carries.
    fn part_read_late(&mut self, epoch: u64, token: Token, result: &Result<Vec<u8>, String>) {
        for (made, range) in &mut self.ranges_before {
            if *made == epoch {
                range.fill(token, result);
            }
        }
        let (done, waiting) = std::mem::take(&mut self.ranges_before)
            .into_iter()
            .partition(|(_, range)| range.done());
        self.ranges_before = waiting;
        for (_, range) in done {
            if let Reader::Editor { editor, token } = range.reader {
                self.tell_editor(
                    editor,
                    &ToEditor::Range {
                        token,
                        result: range.bytes(),
                    },
                );
            }
        }
    }

    fn finish_ranges(&mut self) {
        let (done, waiting) = std::mem::take(&mut self.ranges)
            .into_iter()
            .partition(RangeRead::done);
        self.ranges = waiting;
        for range in done {
            let reader = range.reader;
            match (reader, range.bytes()) {
                (Reader::Editor { editor, token }, result) => {
                    self.tell_editor(editor, &ToEditor::Range { token, result });
                }
                (Reader::Content(id), Ok(bytes)) => self.reply(id, Answer::Content(bytes)),
                (Reader::Content(id), Err(error)) => {
                    self.error(error);
                    self.reply(id, Answer::Unknown);
                }
            }
        }
    }

    fn change(&mut self, id: RequestId, change: Change) {
        match change {
            Change::Child(change) => {
                let leaving = change.leaving();
                let Some(operations) = self.visible.child_operations(change, self.client) else {
                    return self.reply(id, Answer::Changed(false));
                };
                if let Some(why) = self.visible.refuses_child(&operations, leaving.as_slice()) {
                    return self.reply(id, Answer::Locked(why));
                }
                for operation in operations {
                    self.record_and_edit(operation, None, None, self.now);
                }
                self.reply(id, Answer::Changed(true));
            }
            Change::Move {
                of,
                step,
                into,
                made,
            } => {
                let mut locked = None;
                let leaving = of.leaving(into);
                let moved = self.step(|replica| {
                    let operations = replica.step_move(of, step, into, made)?;
                    locked = replica.visible.refuses_child(&operations, &leaving);
                    locked.is_none().then(|| Stepped {
                        operations,
                        ..Stepped::default()
                    })
                });
                let answer = match moved {
                    Some(Stepped { operations, .. }) => {
                        let encoded = operations.iter().map(C::encode_operation).collect();
                        for operation in operations {
                            self.edit(operation, None);
                        }
                        Answer::Moved(encoded)
                    }
                    None => locked.map_or(Answer::Changed(false), Answer::Locked),
                };
                self.reply(id, answer);
            }
            Change::FromFile(FileChange { name, bytes }) => {
                let current = self.unheld().encode();
                let content = self
                    .from_file
                    .and_then(|from_file| from_file(Some(&current), &name, bytes, self.client))
                    .and_then(|bytes| C::decode(&bytes).ok());
                self.replace_with(id, content, false);
            }
            Change::Replace { bytes, restores } => {
                let content = C::decode(&bytes).ok();
                self.replace_with(id, content, restores);
            }
            // The undo cancelled the tentative layer as it was taken (`follow`).
            Change::Undo if self.undo_spent => self.reply(id, Answer::Changed(true)),
            Change::Undo => {
                let stepped = self.step_back(|history, content| history.undo(content));
                self.step_history(id, stepped);
            }
            Change::Redo => {
                let stepped = self.step_back(|history, content| history.redo(content));
                self.step_history(id, stepped);
            }
        }
    }

    fn step_history(&mut self, id: RequestId, stepped: Stepped<C::Op>) {
        let changed = stepped.changed();
        for gesture in stepped.committed {
            self.group_committed(gesture);
        }
        for operation in stepped.operations {
            self.edit(operation, None);
        }
        self.reply(
            id,
            match stepped.moved {
                Some(moved) => Answer::Moves(moved),
                None => Answer::Changed(changed),
            },
        );
    }

    fn replace_with(&mut self, id: RequestId, content: Option<C>, restores: bool) {
        let Some(content) = content else {
            return self.reply(id, Answer::Changed(false));
        };
        self.replacing_from.get_or_insert(self.taken);
        self.jobs.push_front(Job::Replace {
            content,
            restores,
            reply: Some(id),
        });
    }

    /// Lets go of `replacing_from` once no replacement is queued or on its way.
    fn replace_settled(&mut self) {
        let mut sent = self.pending.iter();
        if !self.replacing() && !sent.any(|sent| sent.is_edit() && sent.made_on.is_some()) {
            self.replacing_from = None;
        }
    }

    /// Whether a replacement asked for has yet to go to the order.
    fn replacing(&self) -> bool {
        let stashing = matches!(
            &self.waiting,
            Some(Wait::Stash {
                then: AfterStash::Unsaved { .. } | AfterStash::Replacement { .. },
                ..
            })
        );
        let mut jobs = self.jobs.iter();
        let mut putting = self.reloads_putting.iter();
        stashing
            || jobs.any(|job| matches!(job, Job::Replace { .. }))
            || putting.any(|reload| reload.replaced.is_some())
    }

    fn attach(&mut self, editor: EditorId, editable: bool, acknowledged: u64) {
        let first = self.editors.is_empty();
        if self.editors.insert(editor, editable).is_some() {
            return;
        }
        self.acknowledged.insert(editor, acknowledged);
        // The host's own editor is shown nothing and says nothing: its edits are made on what the
        // replica holds when it sends them.
        if editor != be_sdk_type_api::HOST_EDITOR {
            let shown = self.shown_then.remove(&editor);
            self.shown_reloads
                .insert(editor, shown.unwrap_or(self.reloads));
        }
        // Its snapshot waits for `resent`, after what the host gives again of its edits.
        self.holding.insert(editor);
        if first {
            self.covered = self.unsettled() == 0;
            self.reproject();
        }
        if !self.presence.is_empty() || !self.heard.is_empty() {
            let presence = self.peer_presence();
            self.tell_editor(editor, &presence);
        }
    }

    /// The host gave this replica again what `editor` sent before it was opened (`resent`):
    /// the editor's snapshot holds all of it now, as `applied` counts.
    fn resent(&mut self, editor: EditorId) {
        if !self.holding.remove(&editor) || !self.editors.contains_key(&editor) {
            return;
        }
        if self.shown_nothing(editor) {
            return;
        }
        // Opened again in place of a replica that told the editor this snapshot (its block's
        // session joined once its creation was sent), it shows it already.
        let snapshot = ToEditor::Snapshot(self.snapshot_for(editor));
        let bytes = snapshot.encode();
        if self.snapshots_shown.get(&editor) != Some(&be_lib_parts::Hash::of(&bytes)) {
            self.send_editor(editor, &snapshot, bytes);
        }
    }

    /// Whether `editor` is sent no snapshot: the host's own is shown nothing, one of content that
    /// could not be read is told so instead, and one of a replica not opened yet is told nothing,
    /// as the replica opened next tells it.
    fn shown_nothing(&mut self, editor: EditorId) -> bool {
        if editor == be_sdk_type_api::HOST_EDITOR {
            return true;
        }
        if self.unreadable.is_some() {
            let failed = ToEditor::Failed(unopened(self.misread, self.gone).to_owned());
            self.tell_editor(editor, &failed);
            return true;
        }
        self.not_yet
    }

    /// The editors that follow the content, each shown it by a snapshot already: not one still
    /// held (`attach`), which is sent everything at once in its snapshot, nor the host's own.
    fn following(&self) -> Vec<EditorId> {
        self.editors
            .keys()
            .copied()
            .filter(|editor| {
                *editor != be_sdk_type_api::HOST_EDITOR && !self.holding.contains(editor)
            })
            .collect()
    }

    fn snapshot_to(&mut self, editor: EditorId) {
        self.holding.remove(&editor);
        if self.shown_nothing(editor) {
            return;
        }
        let snapshot = self.snapshot_for(editor);
        self.tell_editor(editor, &ToEditor::Snapshot(snapshot));
    }

    fn snapshot_for(&mut self, editor: EditorId) -> Snapshot {
        let stored = self.stored_form.take().map(|(stored, _)| stored);
        let applied = self.acknowledged.get(&editor).copied().unwrap_or_default();
        let settled = self.projected.settled();
        debug_assert!(
            stored.as_ref().is_none_or(|stored| C::from_stored(stored)
                .is_ok_and(|content| content.encode() == settled.encode())),
            "the stored form is what is shown"
        );
        let bytes = stored.map_or_else(|| settled.encode(), |stored| stored.bytes);
        Snapshot {
            content_type: self.content_type,
            bytes,
            session: settled.session_state(),
            unsettled: self
                .projected
                .unsettled()
                .iter()
                .map(|operation| C::encode_operation(operation).into())
                .collect(),
            applied,
            reloads: self.reloads,
        }
    }

    /// Tells the editors following `ToEditor::Lacking` what changed: edits the order numbered,
    /// or the server holds, since it last told them.
    fn tell_lacking(&mut self) {
        for (editor, message) in self.lacking.messages() {
            self.tell_editor(editor, &message);
        }
    }

    fn tell_editor(&mut self, editor: EditorId, message: &ToEditor) {
        let bytes = message.encode();
        self.send_editor(editor, message, bytes);
    }

    /// Sends `message`, encoded as `bytes`, to `editor`.
    fn send_editor(&mut self, editor: EditorId, message: &ToEditor, bytes: Vec<u8>) {
        match message {
            ToEditor::Snapshot(_) => {
                self.showing = true;
                self.snapshots_shown
                    .insert(editor, be_lib_parts::Hash::of(&bytes));
            }
            ToEditor::Operations(_) => {
                self.snapshots_shown.remove(&editor);
            }
            _ => {}
        }
        self.out.push(Effect::Send {
            replica: self.id,
            to: Recipients::One(Endpoint::Editor(editor)),
            bytes,
        });
    }

    fn peer_presence(&self) -> ToEditor {
        let participants = &self.state.participants;
        let shown = participants.iter().flat_map(|participant| {
            let client = participant.client;
            let shown = self
                .presence
                .iter()
                .filter(move |((from, _), _)| *from == client);
            shown.map(move |((_, kind), value)| PeerPresence {
                client,
                seat: participant.seat,
                kind: *kind,
                value: value.clone(),
            })
        });
        ToEditor::Presence {
            peers: shown.collect(),
            heard: self.heard.iter().copied().collect(),
        }
    }

    fn flush_editors(&mut self) {
        let editors: Vec<EditorId> = self.editors.keys().copied().collect();
        if std::mem::take(&mut self.resnapshot) {
            self.landed.clear();
            for editor in self.following() {
                self.snapshot_to(editor);
            }
        }
        self.flush_landed();
        if std::mem::take(&mut self.presence_changed) && !editors.is_empty() {
            let presence = self.peer_presence();
            for editor in &editors {
                self.tell_editor(*editor, &presence);
            }
        }
        let channel = std::mem::take(&mut self.channel);
        if !channel.is_empty() {
            for editor in &editors {
                self.tell_editor(*editor, &ToEditor::PeerMessages(channel.clone()));
            }
        }
    }

    /// Tells the editors shown content what landed since.
    fn flush_landed(&mut self) {
        let landed = std::mem::take(&mut self.landed);
        if landed.is_empty() {
            return;
        }
        let shown = self.following();
        if shown.is_empty() {
            return;
        }
        let encoded: Vec<(Landed<Vec<u8>>, Option<EditorId>)> = landed
            .iter()
            .map(|(landed, origin)| (landed.map(C::encode_operation), *origin))
            .collect();
        for editor in &shown {
            let operations = encoded
                .iter()
                .map(|(landed, origin)| EditorOperation {
                    landed: landed.clone(),
                    mine: *origin == Some(*editor),
                })
                .collect();
            self.tell_editor(*editor, &ToEditor::Operations(operations));
        }
    }

    /// What keeps edits out of the journal (`Status::unjournaled`), with the timers it waits on.
    fn unjournaled(&self) -> Unjournaled {
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        Unjournaled {
            loaded: self.loaded,
            pending: count(self.pending.len()),
            unsent: count(self.unsent.len()),
            putting: self.putting(),
            put_retry_at: self.put_retry.at,
            merge_retry_at: self.merge_retry.at,
            seal_retry_at: self.seal_retry.at,
            merge_failures: self.merge_retry.failures,
            recent: match self.stuck_at().is_some_and(|at| at <= self.now) {
                true => self.recent(),
                false => Vec::new(),
            },
        }
    }

    /// When the oldest submission still not numbered counts as stuck (`STUCK` after it went).
    fn stuck_at(&self) -> Option<u64> {
        self.pending.front().map(|sent| sent.submitted_at + STUCK)
    }

    /// Its last events (`trace`), then where its order stands.
    fn recent(&self) -> Vec<String> {
        let mut recent: Vec<String> = self.trace.iter().cloned().collect();
        let pending: Vec<String> = self
            .pending
            .iter()
            .map(|sent| format!("{}@{}", sent.id.counter, sent.submitted_at))
            .collect();
        recent.push(format!(
            "now {}, epoch {}, applied {}, ahead {:?}, waiting {}, pending [{}]",
            self.now,
            self.epoch,
            self.applied,
            self.ahead.keys().collect::<Vec<_>>(),
            self.waiting.is_some(),
            pending.join(" ")
        ));
        recent
    }

    /// Notes an event in its trace (`trace`), dropping the oldest past `TRACED`.
    fn note(&mut self, what: impl FnOnce() -> String) {
        if self.trace.len() == TRACED {
            self.trace.pop_front();
        }
        let line = format!("{} {}", self.now, what());
        self.trace.push_back(line);
    }

    /// Notes the submission it just made (`pending`'s newest) in its trace.
    fn note_submitted(&mut self) {
        let Some(sent) = self.pending.back() else {
            return;
        };
        let line = format!("submitted {} epoch {}", sent.id.counter, self.epoch);
        self.note(|| line);
    }

    fn report(&mut self) {
        let clean = self.loaded && self.is_clean();
        // Before it loaded it submits nothing: what it took waits to be applied, and goes with
        // it if it is released.
        let unconfirmed = !self.pending.is_empty()
            || !self.unsent.is_empty()
            || self.keeps_own()
            || (!self.loaded && self.taken > 0);
        let ordered = match self.replacing_from {
            Some(from) => from.saturating_sub(1),
            None => self.taken,
        };
        // What the order holds of the local edits: all of them once nothing waits, otherwise as
        // far as its own entries came back.
        let journaled_taken = match unconfirmed {
            false => ordered,
            true => self.numbering.taken(self.own_through).min(ordered),
        };
        // The host gives none of those again.
        let kept_from = self.numbering.number(journaled_taken) + 1;
        self.stepped = self.stepped.split_off(&kept_from);
        let sealed_taken = match clean {
            true => ordered,
            // All the order holds is in the last seal, whichever replica learned of that.
            false if !self.has_unsealed_work() => journaled_taken,
            false => self.numbering.taken(self.sealed_taken).min(journaled_taken),
        };
        let undo = (self.loaded && !self.released).then(|| UndoState {
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
            restarted_at: self.restarted_at.filter(|_| self.history.stopped()),
            lost_edits: self.lost_edits,
        });
        let status = Status {
            head: self.base,
            holder: self.is_holder(),
            positions: self.positions,
            clean: self.is_clean() && !unconfirmed,
            journaled: !unconfirmed,
            unjournaled: unconfirmed.then(|| self.unjournaled()),
            owes_seal: self.loaded && self.seal_would_settle(),
            taken: self.taken,
            sealed_taken,
            journaled_taken: journaled_taken.max(sealed_taken),
            epoch: self.epoch,
            incompatible: self.incompatible,
            diverged: self.diverged,
            unreadable: self.unreadable.clone(),
            misread: self.misread,
            gone: self.gone,
            uncombined: self.uncombined,
            undo,
        };
        // Since when there is work to seal, whether or not a seal now would settle it: a seal
        // that waits on a merge or a retry is still timed from then.
        self.owes_since = match self.owes() {
            true => self
                .owes_since
                .or(Some(self.edited_since.unwrap_or(self.now).min(self.now))),
            false => None,
        };
        if self.reported.status.as_ref() != Some(&status) {
            self.reported.status = Some(status.clone());
            self.out.push(Effect::Status {
                replica: self.id,
                status,
            });
        }
        if !std::mem::take(&mut self.showing) {
            self.describe();
        }
    }

    /// Whether the host is still to be told what the content describes itself as.
    fn describes(&self) -> bool {
        self.loaded && !self.released && (self.described || self.log_grew)
    }

    /// Tells the host what the content describes itself as (its name, its search text, what it
    /// refers to), if that may have changed.
    fn describe(&mut self) {
        if !self.describes() {
            return;
        }
        let changed = std::mem::take(&mut self.described);
        self.log_grew = false;
        let description = match self.fold {
            // What the content shows with its log folded onto it, in the log's order: the
            // run of entries from its start this replica holds, up to the first it lacks
            // (stepping over the places of an id served again),
            // and each signed as nobody's (`Bad`) left out. Content changed folds again from
            // the start; entries that follow on fold onto what was folded.
            Some(fold) => {
                if changed || self.folded.is_none() {
                    self.folded = Some((self.unheld().clone(), 0));
                }
                let (folded, through) = self.folded.as_mut().expect("folded is kept above");
                let from = *through;
                while self.signed_log.holds(*through) {
                    if let Some(item) = self.signed_log.items.get(&*through)
                        && item.signer != be_block_content::Signer::Bad
                    {
                        fold(folded, item);
                    }
                    *through += 1;
                }
                if !changed && *through == from {
                    return;
                }
                crate::describe(folded)
            }
            None => crate::describe(self.unheld()),
        };
        self.out.push(Effect::Described {
            replica: self.id,
            description,
        });
    }

    fn set_presence(&mut self, kind: Uuid, value: Option<Vec<u8>>) {
        let unchanged = match &value {
            Some(value) => self.shown.get(&kind) == Some(value),
            None => !self.shown.contains_key(&kind),
        };
        if unchanged {
            return;
        }
        match &value {
            Some(value) => self.shown.insert(kind, value.clone()),
            None => self.shown.remove(&kind),
        };
        self.broadcast(&SessionMessage::Presence { kind, value });
    }

    fn show_presence_to(&mut self, client: ClientId) {
        let shown: Vec<(Uuid, Vec<u8>)> = self
            .shown
            .iter()
            .map(|(kind, value)| (*kind, value.clone()))
            .collect();
        for (kind, value) in shown {
            self.send(
                Some(client),
                &SessionMessage::Presence {
                    kind,
                    value: Some(value),
                },
            );
        }
        self.send(Some(client), &SessionMessage::Shown);
    }

    fn broadcast(&mut self, message: &SessionMessage) {
        self.send(None, message);
    }

    fn send(&mut self, to: Option<ClientId>, message: &SessionMessage) {
        self.out.push(Effect::Send {
            replica: self.id,
            to: match to {
                Some(client) => Recipients::One(Endpoint::Peer(client)),
                None => Recipients::Peers,
            },
            bytes: wire::encode(message),
        });
    }

    /// Shows what is confirmed with this replica's own edits on top: what it submitted that has
    /// not come back, then what it has not submitted, then the tentative layer.
    fn rebuild_visible(&mut self) {
        let mut visible = self.confirmed.clone();
        for sent in &self.pending {
            if let Some(operation) = &sent.operation {
                visible.apply(operation);
            }
        }
        for unsent in &self.unsent {
            visible.apply(&unsent.operation);
        }
        self.beneath = None;
        if self.layered() {
            self.beneath = Some(visible.clone());
            self.apply_layers(&mut visible);
        }
        self.replace_visible(visible);
    }

    fn adopt(&mut self, state: SessionState) {
        let known: BTreeSet<ClientId> = self.state.clients().into_iter().collect();
        let joined: Vec<ClientId> = state
            .clients()
            .into_iter()
            .filter(|client| *client != self.client && !known.contains(client))
            .collect();
        // A layer whose holder left, or may no longer edit, leaves with it.
        let gone: BTreeSet<ClientId> = self
            .peer_layers
            .keys()
            .map(|(client, _)| *client)
            .filter(|client| !held::may_hold(&state, *client))
            .collect();
        for client in gone {
            self.drop_peer_layer(client);
        }
        self.asked_layers
            .retain(|client, _| held::may_hold(&state, *client));
        self.unpreviewed
            .retain(|client, _| held::may_hold(&state, *client));
        self.forget_answered(&state);
        let told = self.presence.len() + self.heard.len();
        self.presence.retain(|(client, _), _| state.has(*client));
        self.heard.retain(|client| state.has(*client));
        // What one who joins showed already is told now that it has a seat.
        let mut shown = self.presence.keys();
        self.presence_changed |= told != self.presence.len() + self.heard.len()
            || shown.any(|(client, _)| joined.contains(client));
        let was_holder = self.is_holder();
        self.state = state;
        if !self.state.is_made_up() {
            self.left_run = None;
        }
        // The session joined after this one opens it again.
        if self.state.is_made_up() {
            self.rejoin_retry.settled();
            self.rejoining = false;
        }
        // The lease came from one who may have read what this replica could not, and left without
        // sealing it: it is read again first, and what still does not read then starts the order
        // over (`loaded`).
        if !was_holder && self.is_holder() && self.loaded && self.starts_over.is_some() {
            match self.state.is_made_up() {
                true => self.start_over(),
                false => self.rejoin(),
            }
        }
        self.check_build();
        for client in joined {
            self.show_presence_to(client);
            self.tell_layer_to(client);
        }
        // A head heard while another held the lease, which that holder had not taken: it is this
        // holder's to take now.
        if !was_holder
            && self.is_holder()
            && let Some(head) = self.unheld_head.take()
            && self.base != Some(head)
        {
            self.jobs.push_back(Job::Reconcile);
        }
        if was_holder && !self.is_holder() {
            // A merge that was failing is the new holder's to do.
            self.merge_retry.settled();
            self.reloading.clear();
            self.reconcile_after = false;
        }
    }

    /// Claims the lease, as a terminal host does: the server writes the claim into the order,
    /// and the lease follows from it.
    fn claim(&mut self) {
        if !self.loaded || self.is_holder() {
            return;
        }
        self.out.push(Effect::Claim { replica: self.id });
    }

    /// A head landed: the holder reconciles with it. Any other replica leaves that to the
    /// holder, which hears of every head too.
    fn moved(&mut self, head: CommitId) {
        if !self.is_holder() {
            self.unheld_head = Some(head);
        }
        if self.base != Some(head) && self.is_holder() {
            self.jobs.push_front(Job::Reconcile);
        }
    }

    fn reconcile(&mut self) {
        if !self.is_holder() || !self.loaded || self.diverged || self.rejoins() {
            return;
        }
        // A restart on its way starts over from the commit it was made on: what is merged in
        // before it lands would be left out of it. And a merge trims the journal as a seal does.
        if self.restarting() || self.owes_dropped() {
            self.reconcile_after = true;
            return;
        }
        // What was stashed of the server's order stands while no more of it came.
        let mut bounds = self.boundaries.iter().map(|boundary| boundary.through);
        let ordered = self.ordered.take();
        self.ordered = ordered.filter(|ordered| {
            let through = ordered.through;
            bounds.any(|bound| bound == through)
                || through == self.applied && !self.numbered_past_order()
        });
        let (local, sealed) = match &self.ordered {
            Some(ordered) => (Some(ordered.commit), ordered.through),
            None => (self.base, self.sealed),
        };
        let token = self.token();
        self.out.push(Effect::Resume {
            replica: self.id,
            token,
            local,
            on: self.base,
            replaced: (self.replaced_by).filter(|replaced| replaced.sequence <= sealed),
            sealed,
            run: self.run,
            remote: None,
        });
        self.waiting = Some(Wait::Resume { token });
    }

    fn seal(&mut self, sealing: Sealing, reply: Option<RequestId>) {
        let skip = match sealing {
            Sealing::Due => {
                !self.is_holder() || !self.owes() || self.seal_refused_at == Some(self.applied)
            }
            Sealing::Rekey => !self.is_holder() || self.diverged,
            // The merge it waited behind failed or was refused: it would be rejected again.
            Sealing::Once => {
                !self.is_holder()
                    || self.merge_retry.failures > 0
                    || self.seal_refused_at == Some(self.applied)
            }
        };
        // What a replacement dropped is kept first (`keep_dropped`): the journal holds it no longer
        // once this lands.
        // A restart or a replacement of its own on its way: the seal waits for it, as it would
        // publish on the head that replaces. One waiting to be opened again seals nothing.
        if skip
            || self.owes_dropped()
            || self.rejoins()
            || !self.reloading.is_empty()
            || !self.reloads_putting.is_empty()
        {
            self.sealing = false;
            if let Some(id) = reply {
                self.reply(id, Answer::Sealed);
            }
            return;
        }
        if self.diverged {
            self.sealing = false;
            self.error(DIVERGED);
            if let Some(id) = reply {
                self.reply(id, Answer::Sealed);
            }
            return;
        }
        if let Some(boundary) = self.boundaries.front() {
            let content = self.written(&boundary.content);
            let (through, state) = (boundary.through, boundary.content.session_state());
            let rest = self.applied > through || !self.keep.is_empty();
            return self.publish(
                self.base,
                None,
                content,
                AfterPublish::Seal {
                    rest: rest.then_some(sealing),
                    retry: sealing != Sealing::Once,
                    reply,
                    kept: None,
                    through,
                    state,
                },
            );
        }
        self.seal_applied(self.keep.first().copied(), sealing != Sealing::Once, reply);
    }

    /// Seals all this replica applied, `kept` kept in history with it.
    fn seal_applied(&mut self, kept: Option<CommitId>, retry: bool, reply: Option<RequestId>) {
        let content = self.written(&self.confirmed);
        let merging = kept.map(|ours| Merging {
            base: self.base,
            ours,
        });
        let state = self.confirmed.session_state();
        let through = self.applied;
        self.publish(
            self.base,
            merging,
            content,
            AfterPublish::Seal {
                rest: None,
                retry,
                reply,
                kept,
                through,
                state,
            },
        );
    }

    /// Replaces the content outright: what this replica holds, sealed or not, is stashed, the
    /// replacement is stashed on top of it, and the order takes it as a barrier, so it wins over
    /// whatever was based before it. Every replica then shows it.
    fn replace(&mut self, content: C, restores: bool, reply: Option<RequestId>) {
        // A replacement counts all made here before it as in the order.
        let refused = match (self.diverged, self.keeps_own()) {
            (true, _) => Some(DIVERGED),
            (false, true) => Some(DROPPED_UNKEPT),
            (false, false) => None,
        };
        if let Some(refused) = refused {
            self.error(refused);
            if let Some(id) = reply {
                self.reply(id, Answer::Changed(false));
            }
            return self.replace_settled();
        }
        self.clear_history();
        // What it replaces stays in history, its unsaved work with it: the next seal keeps it, and
        // the head it was made on.
        let (on, mut rest) = self.holding();
        let through = self.applied;
        let first = self.edit_number() + 1;
        let Some(next) = rest.pop_front() else {
            unreachable!("it holds its content");
        };
        let then = AfterStash::Unsaved {
            rest,
            content,
            restores,
            through,
            first,
            reply,
        };
        self.stash_holding(on, next, then);
    }

    /// All this replica holds past a commit, and that commit, in the order it is to be stashed so
    /// that each says what it holds: the order by itself, each edit the server was sent and never
    /// answered by itself, and what no order holds yet.
    fn holding(&mut self) -> (Option<CommitId>, VecDeque<Holding<C>>) {
        let ordered = self.ordered.as_ref();
        let (on, mut through) = match ordered {
            Some(ordered) => (Some(ordered.commit), ordered.through),
            None => (self.base, self.sealed),
        };
        let mut holding = VecDeque::new();
        for boundary in &self.boundaries {
            if boundary.through > through {
                through = boundary.through;
                holding.push_back(Holding {
                    content: boundary.content.clone(),
                    sealed_through: Some(through),
                    unanswered: boundary.unanswered,
                });
            }
        }
        if self.applied > through {
            holding.push_back(Holding {
                content: self.confirmed.clone(),
                sealed_through: Some(self.applied),
                unanswered: None,
            });
        }
        let mut content = self.confirmed.clone();
        for sent in &self.pending {
            if let Some(operation) = &sent.operation {
                content.apply(operation);
                let run = sent.unanswered.or(sent.went.then_some(self.run));
                holding.push_back(Holding {
                    content: content.clone(),
                    sealed_through: None,
                    unanswered: held_unanswered(run, self.origin, sent.through),
                });
            }
        }
        if !self.unsent.is_empty() || holding.is_empty() {
            holding.push_back(Holding {
                content: self.unheld().clone(),
                sealed_through: None,
                unanswered: None,
            });
        }
        (on, holding)
    }

    fn stash_holding(&mut self, on: Option<CommitId>, next: Holding<C>, then: AfterStash<C>) {
        let content = self.written(&next.content);
        self.stash_through(on, content, (next.sealed_through, next.unanswered), then);
    }

    fn restart_due(&self) -> bool {
        if self.history.gesture_open() || self.holds.holding() {
            return false;
        }
        // One only this device numbers leaves no commit that holds what the server numbered past
        // the seal by itself.
        let numbered = |job: &Job<C>| matches!(job, Job::Ordered(op) if op.received.is_some());
        if self.state.is_made_up()
            && (self.server_through > self.sealed || self.jobs.iter().any(numbered))
        {
            return false;
        }
        // Carried over the restart, an edit the server was sent is no longer sealed by itself.
        if (self.boundaries.iter()).any(|boundary| boundary.unanswered.is_some())
            || (self.pending.iter()).any(|sent| sent.unanswered.is_some())
        {
            return false;
        }
        let state = self.confirmed.session_state().len();
        let limit = self.restart_limit.unwrap_or_else(restart_limit);
        state > limit
            && state > self.confirmed.encode().len()
            && (self.alone() || state > limit.saturating_mul(RESTART_CEILING))
    }

    /// Takes over what the replica before this one, and the host, say the edits this one is given
    /// were made on: those given again, and those of editors that still show what it showed.
    fn carry_given(&mut self) {
        self.history_from = self.own_through;
        let before = self.before.take();
        let kept_on = self.kept_on.take();
        self.untold = kept_on != Some(self.positions);
        let mut content = self.kept_content.take();
        let mut through = u64::MAX;
        if let Some(before) = before {
            through = before.through;
            self.take_past(before.past, before.positions);
            self.reloads = before.reloads;
            self.shown_before = before.shown_before;
            self.shown_then = before.shown_reloads;
            if before.positions != self.positions && C::names_positions() {
                let shown = MadeOn {
                    content: before.visible,
                    renumbered: true,
                    in_step: None,
                };
                self.shown_before.insert(self.reloads, shown);
                for shown in self.shown_before.values_mut() {
                    shown.renumbered = true;
                }
                self.reloads += 1;
            }
            match before.before_restart {
                _ if kept_on == Some(before.positions) => content = Some(before.content),
                Some((_, positions, restarted)) if kept_on == Some(positions) => {
                    content = Some(restarted);
                }
                _ => {}
            }
        }
        let on = content
            .filter(|_| C::names_positions())
            .map(|content| MadeOn {
                content,
                renumbered: kept_on != Some(self.positions),
                in_step: None,
            });
        self.given = Some(Given { on, through });
    }

    /// The host gave every edit it kept: what they were made on is let go of.
    fn all_resent(&mut self) {
        self.resending = false;
        self.given = None;
        self.shown_then.clear();
        self.prune_shown();
    }

    /// An edit given again, as it goes on what is visible.
    fn given_again(&mut self, operation: C::Op) -> Option<C::Op> {
        let on = |given: &mut Given<C>| given.on.take();
        let Some(mut on) = self.given.as_mut().and_then(on) else {
            return Some(operation);
        };
        let carried = self.carried_on(&mut on, operation);
        if let Some(given) = &mut self.given {
            given.on = Some(on);
        }
        carried
    }

    /// The local edit just taken is in the order already: those given after it were made on it.
    fn given_in_order(&mut self, job: &Job<C>) {
        if self.given.is_none() {
            return;
        }
        self.untold = true;
        let number = self.edit_number();
        while let Some(passed) = self
            .carried
            .pop_front_if(|carried| carried.through < number)
        {
            self.given_passed(&passed.operation);
        }
        if self.carried.is_empty()
            && let Job::Input(Input::Message { bytes, .. }) = job
            && let Some(FromEditor::Operate { operation, .. }) = FromEditor::decode(bytes)
        {
            self.given_passed(&Some(operation));
        }
    }

    fn given_passed(&mut self, operation: &Option<Vec<u8>>) {
        if let Some(on) = self.given.as_mut().and_then(|given| given.on.as_mut())
            && let Some(operation) = operation
            && let Ok(operation) = C::decode_operation(operation)
        {
            on.content.apply(&operation);
            on.in_step = None;
        }
    }

    /// An edit made on what the reload `shown` showed, as it goes on what is visible when it was
    /// reloaded since; none when nothing of it is left.
    fn carried_from(&mut self, shown: Option<u64>, operation: C::Op) -> Option<C::Op> {
        let Some((shown, mut on)) = shown.and_then(|shown| self.shown_before.remove_entry(&shown))
        else {
            return Some(operation);
        };
        let carried = self.carried_on(&mut on, operation);
        self.shown_before.insert(shown, on);
        carried
    }

    /// `operation`, made on `on`, as it goes on what is visible: as it is while that has the same
    /// positions and the edit still does something there, and otherwise as what it visibly did on
    /// `on`, beside the text it was made beside. None when nothing of it is left; one some of which
    /// names what was never in `on` (it was made on others' edits of an order that is gone) is told
    /// as not sent.
    fn carried_on(&mut self, on: &mut MadeOn<C>, operation: C::Op) -> Option<C::Op> {
        let lost = || !self.visible.lands(&operation) && on.content.lands(&operation);
        if !on.renumbered && !lost() {
            on.content.apply(&operation);
            return Some(operation);
        }
        self.untold = true;
        if on.in_step != Some(self.changes) {
            on.content.follow(&self.visible);
        }
        let carried = C::carry_over(&operation, &on.content, &self.visible, self.client);
        // As it is once the edit is made there too.
        on.in_step = carried.is_some().then_some(self.changes + 1);
        let held = on.content.holds(&operation);
        on.content.apply(&operation);
        if !held {
            self.lacking.add_dropped(C::encode_operation(&operation));
            if !std::mem::replace(&mut self.told_stale, true) {
                self.error(STALE_EDIT);
            }
        }
        carried
    }

    /// Has the host keep what the edits not yet numbered are on `positions`, once every edit it
    /// gives again was: opened again after a stop, a replica is given them as typed, and makes
    /// these instead (`carried_over`). The first said, so the host keeps no edit made since as made
    /// on what these were.
    fn tell_carried(&mut self) {
        if !self.loaded
            || self.resending
            || !std::mem::take(&mut self.untold)
            || !C::names_positions()
        {
            return;
        }
        let pending = self
            .pending
            .iter()
            .filter_map(|sent| Some((sent.through, sent.operation.as_ref()?)));
        let unsent = self
            .unsent
            .iter()
            .map(|unsent| (unsent.through, &unsent.operation));
        let mut carried: Vec<CarriedEdit> = pending
            .chain(unsent)
            .map(|(through, operation)| CarriedEdit {
                through,
                operation: Some(C::encode_operation(operation)),
            })
            .collect();
        let through = self.edits_through();
        if through > self.own_through && carried.last().is_none_or(|last| last.through < through) {
            carried.push(CarriedEdit {
                through,
                operation: None,
            });
        }
        let told = Effect::KeepCarried {
            replica: self.id,
            epoch: self.epoch,
            positions: self.positions,
            carried,
        };
        self.out.insert(0, told);
    }

    /// The host's own edit (`HOST_EDITOR`) as it goes on the visible content; none when nothing
    /// of it is left. The host makes it on what it reads of the block (be-host-stack's
    /// `content`), the content's stored form, which holds no positions: it is carried from that
    /// form, as an edit made before a restart is.
    fn made_on_what_the_host_reads(&mut self, operation: C::Op) -> Option<C::Op> {
        let given = self.given.as_ref().and_then(|given| given.on.as_ref());
        let on = given.map_or(&self.visible, |on| &on.content);
        let operation = match C::decode(&on.encode()) {
            Ok(read) => C::carry_over(&operation, &read, on, self.client)?,
            Err(_) => operation,
        };
        self.given_again(operation)
    }

    /// Lets go of what no editor may still be showing: the content before each reload every
    /// editor said it was shown since, and past `SHOWN_BEFORE_KEPT` the oldest, for an editor
    /// that never says (its late edits then go as made).
    fn prune_shown(&mut self) {
        let lowest = self
            .shown_reloads
            .values()
            .chain(self.shown_then.values())
            .min()
            .copied()
            .unwrap_or(self.reloads);
        self.shown_before.retain(|reloads, _| *reloads >= lowest);
        let mut dropped = None;
        while self.shown_before.len() > SHOWN_BEFORE_KEPT {
            dropped = self.shown_before.pop_first().map(|(reloads, _)| reloads);
        }
        // An editor still showing what was let go for room: its late edits go as made. Said
        // once.
        let Some(dropped) = dropped else {
            return;
        };
        let behind: Vec<EditorId> = self
            .shown_reloads
            .iter()
            .filter(|(editor, shown)| **shown <= dropped && !self.fell_behind.contains(*editor))
            .map(|(editor, _)| *editor)
            .collect();
        for editor in behind {
            self.fell_behind.insert(editor);
            self.error(format!(
                "editor {editor} has not been shown the last {SHOWN_BEFORE_KEPT} reloads: what \
                 it sends meanwhile is not carried over them"
            ));
        }
    }

    /// Moves this replica's own edits not yet numbered from `before` onto the content it just
    /// reloaded at a restart: they go again, after it.
    fn carry_pending(&mut self, before: C, positions: Positions) {
        self.untold = true;
        self.before_restart = (!self.pending.is_empty() || !self.unsent.is_empty())
            .then(|| (self.edits_through(), positions, before.clone()));
        let mut before = before;
        let mut after = self.confirmed.clone();
        let mut carried = VecDeque::new();
        let pending = std::mem::take(&mut self.pending)
            .into_iter()
            .filter_map(|sent| Some((sent.operation?, sent.first, sent.through)));
        let unsent = std::mem::take(&mut self.unsent)
            .into_iter()
            .map(|unsent| (unsent.operation, unsent.first, unsent.through));
        for (operation, first, through) in pending.chain(unsent) {
            let moved = C::carry_over(&operation, &before, &after, self.client);
            before.apply(&operation);
            if let Some(moved) = moved {
                after.apply(&moved);
                carried.push_back(Unsent {
                    size: C::encode_operation(&moved).len(),
                    operation: moved,
                    weight: 1,
                    first,
                    through,
                });
            }
        }
        self.unsent = carried;
        self.in_flight = 0;
        // The tentative layer goes on after them, on the same chain; a gesture with an edit
        // that does not carry ends, its edits dropped.
        let mut lost = Vec::new();
        if !self.tentative.is_empty() {
            self.layer_changed();
        }
        for held in std::mem::take(&mut self.tentative) {
            let moved = C::carry_over(&held.operation, &before, &after, self.client);
            before.apply(&held.operation);
            match moved {
                Some(moved) if !lost.contains(&held.gesture) => {
                    after.apply(&moved);
                    self.tentative.push(Held {
                        operation: moved,
                        ..held
                    });
                }
                _ => lost.push(held.gesture),
            }
        }
        for gesture in lost {
            self.void(gesture);
        }
        self.carried.clear();
        // They go again as new submissions: the ones on their way are passed over.
        self.lacking.unsubmitted();
    }
}

/// Whether every replica passes `op` over for being based before the order's floor (made
/// before a restart): it puts none of the local edits it holds in the order, which the origin's
/// replica carries over and sends again, and its next opening must still be given.
fn below_floor(base: u64, floor: u64, entry: &Entry) -> bool {
    base < floor
        && match entry {
            Entry::Operation(_) => true,
            Entry::Reload { .. } | Entry::Keep { .. } => false,
        }
}

/// What an edit is recorded and undone on: `visible`, or, with a tentative layer over it
/// (`layered`), the content beneath.
fn beneath_layers<'a, C>(beneath: &'a Option<C>, layered: bool, visible: &'a C) -> &'a C {
    match beneath {
        Some(beneath) if layered => beneath,
        _ => visible,
    }
}

/// The most an entry carries inline (`LARGEST_RELAYED_OPERATION`); past it, it goes by a part.
#[cfg(not(test))]
fn largest_inline() -> usize {
    LARGEST_RELAYED_OPERATION
}

#[cfg(test)]
thread_local! {
    pub(crate) static LARGEST_INLINE: std::cell::Cell<usize> =
        const { std::cell::Cell::new(LARGEST_RELAYED_OPERATION) };
}

#[cfg(test)]
fn largest_inline() -> usize {
    LARGEST_INLINE.with(std::cell::Cell::get)
}

#[cfg(not(test))]
fn restart_limit() -> usize {
    RESTART_STATE_BYTES
}

#[cfg(test)]
thread_local! {
    /// This crate's own tests lower a restart's limit here, even while replicas are open; a
    /// test of the host sets it for a block it opens (`opening.restart-limit`).
    pub(crate) static RESTART_LIMIT: std::cell::Cell<usize> =
        const { std::cell::Cell::new(RESTART_STATE_BYTES) };
}

#[cfg(test)]
fn restart_limit() -> usize {
    RESTART_LIMIT.with(std::cell::Cell::get)
}

/// The bytes an entry adds to what the order holds since the last seal: its own, and those of
/// the part it names, which no commit holds either.
fn ordered_bytes(op: &SessionOp) -> usize {
    let parted = match Submitted::decode(&op.payload) {
        Some(Submitted {
            entry: Entry::Operation(Payload::Part(part)),
            ..
        }) => usize::try_from(part.length()).unwrap_or(usize::MAX),
        _ => 0,
    };
    op.payload.len().saturating_add(parted)
}

/// The part an entry needs read before it applies, live (`missing_parts`) or replayed
/// (`replayed_part`): an operation's, unless the order passed it over (its base below its
/// floor), and a reload's state, which a replacement's and a restart's carry whatever their
/// floor (`apply_entry`). None for one longer than `LARGEST_PART`, which every replica passes
/// over unread alike.
fn needed_part(base: u64, floor: u64, entry: &Entry) -> Option<PartRef> {
    if below_floor(base, floor, entry) {
        return None;
    }
    let part = match entry {
        Entry::Operation(Payload::Part(part))
        | Entry::Reload {
            state: Payload::Part(part),
            ..
        } => *part,
        _ => return None,
    };
    (part.length() <= LARGEST_PART).then_some(part)
}

/// The part a journal's entry needs to replay (`needed_part`).
fn replayed_part(entry: &be_sdk_type_api::JournalEntry) -> Option<PartRef> {
    let submitted = Submitted::decode(&entry.payload)?;
    needed_part(entry.base, entry.floor, &submitted.entry)
}

/// Whether every replica passes over `entry` of `origin`, for holding local edits from
/// `first` that the order holds already by `origins`, some at least: a copy its replica sent before
/// its device stopped came late, or came before what the replica sent since. Known of the
/// origins a base would name alone (`BaseState::KEPT_ORIGINS`), so a replica that opened on
/// one passes over the same.
fn held_by(
    origins: &BTreeMap<u64, (u64, Count)>,
    origin: u64,
    (first, last): (u64, u64),
    entry: &Entry,
) -> bool {
    let Some((through, at)) = origins.get(&origin) else {
        return false;
    };
    let later = |(other, (_, noted)): (&u64, &(u64, Count))| (*noted, *other) > (*at, origin);
    let held = match entry {
        Entry::Operation(_) => first <= *through,
        // An edit itself, which it goes by the number of.
        Entry::Reload { replaced, .. } => replaced.is_some() && last <= *through,
        Entry::Keep { .. } => false,
    };
    held && origins.iter().filter(|noted| later(*noted)).count()
        < crate::wire::BaseState::KEPT_ORIGINS
}

/// The edits of `origin` through `through`, sent the server in `run`, which never answered.
fn held_unanswered(run: Option<Run>, origin: u64, through: u64) -> Option<Unanswered> {
    run.map(|run| Unanswered {
        run,
        origin,
        through,
    })
}

/// What `replay` replays: `journal` past `held`, the last of its numbers the content holds
/// already, with the commits it needs.
pub(crate) struct Replay {
    pub(crate) journal: Journal,
    pub(crate) held: u64,
    pub(crate) commits: Vec<be_sdk_type_api::LoadedCommit>,
}

/// `content` (the type's default for none) with a journal replayed on top, as the order applies
/// it. Where `content` holds more of the order than the journal's base, that is replayed on the
/// base first, for the session state the rest was made under. A journal that names a commit it
/// was not handed, or that does not decode, fails before any part is read.
pub(crate) fn replay<C: LiveEdit + Clone + Default>(
    content: Option<be_sdk_type_api::Loaded>,
    replay: Replay,
    parts: be_block_content::PartReader,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Written, crate::Failure>>>> {
    Box::pin(async move {
        let Replay {
            journal,
            held,
            commits,
        } = replay;
        let content = crate::loaded_or_blank::<C>(content)?;
        let commits = commits
            .into_iter()
            .map(|commit| {
                Ok((
                    commit.commit,
                    crate::loaded_or_blank::<C>(Some(commit.content))?,
                ))
            })
            .collect::<Result<HashMap<CommitId, C>, crate::Failure>>()?;
        let replayed: Result<C, String> = async {
            let base = &journal.base;
            let mut replaying = Replaying {
                origin: (base.commit, base.sequence),
                commits: &commits,
                parts: &parts,
                log: Vec::new(),
                replaced: 0,
            };
            let state = crate::wire::BaseState::decode(&base.state);
            let mut origins: BTreeMap<u64, (u64, Count)> = state
                .into_iter()
                .flat_map(|state| state.origins)
                .map(|(origin, through, at)| (origin, (through, at)))
                .collect();
            let mut entries = Vec::new();
            for entry in &journal.entries {
                let Some(Submitted {
                    first,
                    through,
                    entry: ordered,
                    ..
                }) = Submitted::decode(&entry.payload)
                else {
                    return Err("a journal entry this build cannot read".into());
                };
                if entry.sequence <= base.sequence
                    || below_floor(entry.base, entry.floor, &ordered)
                    || held_by(&origins, entry.origin, (first, through), &ordered)
                {
                    continue;
                }
                let noted = origins.entry(entry.origin).or_default();
                if through >= noted.0 {
                    *noted = (through, (journal.run.number, entry.sequence));
                }
                if let Some(commit) = replaying.reloads(entry, &ordered)
                    && !commits.contains_key(&commit)
                {
                    return Err("a journal entry reloads a commit".into());
                }
                entries.push((entry, ordered));
            }
            let (before, after): (Vec<_>, Vec<_>) = entries
                .into_iter()
                .partition(|(entry, _)| entry.sequence <= held);
            let mut replayed = match (base.commit, held > base.sequence) {
                (_, false) => content.clone(),
                (None, true) => C::default(),
                (Some(commit), true) => commits
                    .get(&commit)
                    .cloned()
                    .ok_or("a journal's base is missing")?,
            };
            replaying.adopt(&mut replayed, &base.state).await?;
            replaying.apply(&mut replayed, before).await?;
            if held > base.sequence {
                let state = replayed.session_state();
                replayed = content;
                if !state.is_empty() {
                    replayed
                        .adopt_session_state(&state)
                        .map_err(|error| error.to_string())?;
                }
            }
            replaying.apply(&mut replayed, after).await?;
            Ok(replayed)
        }
        .await;
        let replayed = replayed.map_err(crate::Failure::Malformed)?;
        Ok(crate::written(&replayed))
    })
}

/// A journal under replay outside a replica (`replay`).
struct Replaying<'a, C: LiveEdit> {
    /// The commit the journal starts from, and the number it holds the order through.
    origin: (Option<CommitId>, u64),
    commits: &'a HashMap<CommitId, C>,
    parts: &'a be_block_content::PartReader,
    /// The operations applied, by their numbers, which a restart carries over.
    log: Vec<(u64, C::Op)>,
    /// The number of the last replacement applied, which a restart from before it leaves.
    replaced: u64,
}

impl<C: LiveEdit + Clone> Replaying<'_, C> {
    /// The commit `entry` reloads; none for a restart the journal's base came after
    /// (`Replica::superseded`), which changes nothing of the content.
    fn reloads(&self, entry: &be_sdk_type_api::JournalEntry, ordered: &Entry) -> Option<CommitId> {
        match ordered {
            Entry::Reload {
                commit, replaced, ..
            } if replaced.is_some()
                || self.origin.0 == Some(*commit)
                || self.origin.1 < entry.base =>
            {
                Some(*commit)
            }
            _ => None,
        }
    }

    async fn adopt(&self, content: &mut C, state: &[u8]) -> Result<(), String> {
        let state = crate::wire::BaseState::decode(state)
            .ok_or("the journal's session state does not decode")?;
        let state = match state.part {
            Some(part) if part.length() > LARGEST_PART => {
                return Err("the journal's session state goes by a part too large to read".into());
            }
            Some(part) => self.parts.read_all(part).await?,
            None => state.content,
        };
        match state.is_empty() {
            true => Ok(()),
            false => content
                .adopt_session_state(&state)
                .map_err(|error| error.to_string()),
        }
    }

    /// The bytes of `payload`; none for a part longer than `LARGEST_PART`, which every replica
    /// passes over unread.
    async fn read(&self, payload: Payload) -> Result<Option<Vec<u8>>, String> {
        match payload {
            Payload::Inline(bytes) => Ok(Some(bytes)),
            Payload::Part(part) if part.length() > LARGEST_PART => Ok(None),
            Payload::Part(part) => self.parts.read_all(part).await.map(Some),
        }
    }

    async fn apply(
        &mut self,
        content: &mut C,
        entries: Vec<(&be_sdk_type_api::JournalEntry, Entry)>,
    ) -> Result<(), String> {
        for (entry, ordered) in entries {
            let reloads = self.reloads(entry, &ordered);
            match ordered {
                Entry::Operation(payload) => {
                    let Some(bytes) = self.read(payload).await? else {
                        continue;
                    };
                    let operation =
                        C::decode_operation(&bytes).map_err(|error| error.to_string())?;
                    content.apply(&operation);
                    self.log.push((entry.sequence, operation));
                }
                Entry::Reload {
                    replaced, state, ..
                } => {
                    let restart = replaced.is_none();
                    let Some(commit) = reloads.filter(|_| !restart || self.replaced <= entry.base)
                    else {
                        continue;
                    };
                    let fresh = &self.commits[&commit];
                    let mut at_seal = fresh.clone();
                    let state = self.read(state).await?.unwrap_or_default();
                    self.adopt(&mut at_seal, &state).await?;
                    *content = match restart {
                        true => {
                            let numbered = self
                                .log
                                .iter()
                                .filter(|(sequence, _)| *sequence > entry.base)
                                .map(|(sequence, operation)| (*sequence, operation));
                            carried_from_seal(numbered, at_seal, fresh.clone()).0
                        }
                        false => at_seal,
                    };
                    match restart {
                        true => self.log.clear(),
                        false => self.replaced = entry.sequence,
                    }
                }
                Entry::Keep { .. } => {}
            }
        }
        Ok(())
    }
}

/// `fresh`, a seal's commit loaded afresh, with `numbered`, what the order numbered after the
/// seal, on top: each entry is carried from what it was made on, `at_seal` (the commit under the
/// session's identities as of the seal) with the entries before it, as what it visibly did there
/// (`LiveEdit::carry_over`), under a client derived from its number, so every replica, holding
/// the same entries, makes the same content. Whether any was carried.
fn carried_from_seal<'a, C: LiveEdit>(
    numbered: impl Iterator<Item = (u64, &'a C::Op)>,
    at_seal: C,
    fresh: C,
) -> (C, bool) {
    let (mut old, mut new) = (at_seal, fresh);
    let mut any = false;
    for (sequence, operation) in numbered {
        let client = CARRIED_CLIENTS | sequence;
        if let Some(moved) = C::carry_over(operation, &old, &new, client) {
            new.apply(&moved);
        }
        old.apply(operation);
        any = true;
    }
    (new, any)
}
