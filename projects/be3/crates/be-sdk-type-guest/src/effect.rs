use be_block_commit::{CommitId, Run};
use be_sdk_type_api::{
    Description, JournalStart, Merging, Recipients, Replaced, ReplicaId, Status, Written,
};

pub(crate) type Token = u64;

pub(crate) type RequestId = u64;

pub(crate) enum Effect {
    Send {
        replica: ReplicaId,
        to: Recipients,
        bytes: Vec<u8>,
    },
    Publish {
        replica: ReplicaId,
        /// The opening that asked it (`Opened::epoch`).
        epoch: u64,
        token: Token,
        expected: Option<CommitId>,
        merging: Option<Merging>,
        content: Written,
        /// What the journal starts from with the commit, which its base leaves unnamed.
        journal: JournalStart,
        /// What the server's starts from instead, when this device numbered some of `journal`.
        numbered: Option<JournalStart>,
        /// The commit is marked as holding just what `journal`'s order does.
        counts: bool,
        /// The commit adds just the local edits of this origin through this number, which the
        /// server was sent and never answered (`Submitted::unanswered`).
        unanswered: Option<be_block_commit::Unanswered>,
    },
    Stash {
        replica: ReplicaId,
        token: Token,
        parent: Option<CommitId>,
        content: Written,
        /// History shows it as what was there before an older version was restored
        /// (`Change::Replace::restores`).
        before_restoring: bool,
        /// How far through its order's `run` it is marked as holding.
        sealed_through: Option<u64>,
        run: Run,
        /// As `Publish`'s.
        unanswered: Option<be_block_commit::Unanswered>,
    },
    Load {
        replica: ReplicaId,
        token: Token,
        commit: CommitId,
        first_part: bool,
    },
    ReadPart {
        replica: ReplicaId,
        token: Token,
        part: be_block_content::PartRef,
        offset: u64,
        length: u64,
    },
    PutPart {
        replica: ReplicaId,
        token: Token,
        bytes: Vec<u8>,
    },
    Append {
        replica: ReplicaId,
        token: Token,
        bytes: Vec<u8>,
        along: be_block_content::Along,
    },
    ReadLog {
        replica: ReplicaId,
        token: Token,
        from: Option<u64>,
        limit: u32,
    },
    Resume {
        replica: ReplicaId,
        token: Token,
        local: Option<CommitId>,
        /// The commit the replica is on, which `local` is or was stashed on.
        on: Option<CommitId>,
        /// The commit of the last replacement `local` holds past `on`, and its number.
        replaced: Option<Replaced>,
        /// The last number `local` holds of the order.
        sealed: u64,
        run: Run,
        /// The head to compare it with: the block's newest for none.
        remote: Option<CommitId>,
    },
    Claim {
        replica: ReplicaId,
    },
    /// Lets go of an entry the server refused (`host.let-go-refused`).
    LetGoRefused {
        replica: ReplicaId,
        id: uuid::Uuid,
    },
    Submit {
        replica: ReplicaId,
        /// The opening that made it (`Opened::epoch`).
        epoch: u64,
        submission: be_block_session::Submission,
    },
    /// Keeps what local edits became as they were carried over (`host.keep-carried`).
    KeepCarried {
        replica: ReplicaId,
        /// The opening that carried them (`Opened::epoch`).
        epoch: u64,
        positions: be_block_session::Positions,
        carried: Vec<be_sdk_type_api::CarriedEdit>,
    },
    Rebase {
        replica: ReplicaId,
        /// The opening that asked it (`Opened::epoch`).
        epoch: u64,
        journal: JournalStart,
    },
    /// Opens this replica again on the server's journal (`host.rejoin`).
    Rejoin {
        replica: ReplicaId,
        /// The opening that asked it (`Opened::epoch`).
        epoch: u64,
    },
    Release {
        replica: ReplicaId,
    },
    Status {
        replica: ReplicaId,
        status: Status,
    },
    Described {
        replica: ReplicaId,
        description: Description,
    },
    Conflict {
        replica: ReplicaId,
        ours: CommitId,
        theirs: CommitId,
        count: usize,
    },
    Error {
        replica: ReplicaId,
        message: String,
    },
    Answer {
        id: RequestId,
        answer: Answer,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Answer {
    Unknown,
    Changed(bool),
    /// `Changed::Unsure`.
    Unsure,
    /// `Changed::Locked`.
    Locked(be_block_content::Misread),
    /// `Changed::Moved`.
    Moved(Vec<Vec<u8>>),
    /// An undo or a redo came to a move (`Changed::Moves`).
    Moves(be_block_content::BlockMove),
    Content(Vec<u8>),
    Sealed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum HeadEvent {
    Published {
        token: Token,
        head: CommitId,
        /// False for a commit kept on this device, which the server lacks until `drained`.
        held: bool,
        /// What the content was saved as (`Publication::saved`).
        saved: Vec<be_lib_parts::SavedPart>,
    },
    Rejected {
        token: Token,
        head: Option<CommitId>,
    },
    Refused {
        token: Token,
    },
    Stashed {
        token: Token,
        commit: CommitId,
    },
    Failed {
        token: Token,
        error: String,
    },
    Moved {
        head: CommitId,
    },
}
