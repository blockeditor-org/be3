use std::collections::BTreeMap;

pub use be_block_commit::CommitId;
pub use be_block_protocol::{ClientId, Participant, SessionState};
pub use be_block_session::Resume;
pub use be_wasm_ops::{self as ops, FrameError, OpError, OpId, decode_frame, encode_frame};
use serde::{Deserialize, Serialize};
pub use uuid::Uuid;

/// How this protocol's arguments, answers and items travel: be-wasm-schema's format.
pub type Wire = ops::wire::Schema;
/// A call's answer on this protocol, which its host gives.
pub type Reply<T> = ops::Reply<T, Wire>;
/// An answer on this protocol, awaited.
pub type Ticket<T> = ops::Ticket<T, Wire>;
/// Streams of this protocol's items, routed by `K`.
pub type Outlets<K> = ops::Outlets<K, Wire>;

/// The shapes a host and a type module share.
pub mod types {
    pub use crate::{Entries, SessionTag};
    pub use be_block_content::{
        Along, Announcement, ChildChange, KeptEntry, LogImport, LogItem, LogPage, LogSearch,
        RefusedEntry, SearchDocument, Signer,
    };
    pub use be_block_protocol::{Journal, JournalBase, JournalEntry, Participant, SessionState};
    pub use be_block_session::Resume;
    pub use be_block_store::{ChunkRef, Hash, NodeRef, PartRef};
    use be_wasm_schema::Schema;

    /// A participant of a block's session, numbered by the server.
    pub type ClientId = u64;

    /// An editor attached to a replica, numbered by the host.
    pub type EditorId = u64;

    /// The plain form a type has outside the host.
    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum Plain {
        #[default]
        None,
        File,
        Directory,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct TypeInfo {
        pub content_type: uuid::Uuid,
        pub frozen: bool,
        pub schema: String,
        pub undo: bool,
        pub plain: Plain,
        /// The type loads only its first part (`be_block::Loads::FirstPart`), so a
        /// request handed `loaded` content gets only that part's bytes.
        pub first_part: bool,
        /// The type merges by parts (`replicas.merge-parts`) rather than whole bytes
        /// (`replicas.merge3`). Only a type with `first-part` does.
        pub merges_parts: bool,
        /// The type keeps a signed log beside its content
        /// (guides/type_modules.md, "Signed logs"): its replicas read it with `host.read-log`, hear it with
        /// `replica.logged`, append with `host.append`, and fold it into what
        /// they describe (`be_block_content::LogFold`).
        pub log: bool,
        /// The type's default content (`Default`), encoded.
        pub blank: Vec<u8>,
        /// `blank` described, with no organization.
        pub blank_description: Description,
        /// The owner-only settings kind holding where the account read blocks of this
        /// type up to, for a type that counts what is unread (`replicas.unread`); none
        /// for one that does not.
        pub reads: Option<uuid::Uuid>,
    }

    #[derive(
        Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct Description {
        pub derived: crate::Entries,
        pub references: Vec<uuid::Uuid>,
    }

    #[derive(
        Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct PlainFile {
        pub bytes: Vec<u8>,
        pub name: Option<String>,
        pub extension: String,
        pub media_type: String,
    }

    /// Content to write as a commit: references unresolved, derived metadata
    /// computed. The host resolves, seals and uploads.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct Written {
        pub bytes: Vec<u8>,
        /// The parts `bytes` is saved in, so a save uploads only the parts
        /// that changed; empty saves it as one part.
        pub parts: Vec<WrittenPart>,
        pub references: Vec<uuid::Uuid>,
        pub derived: crate::Entries,
    }

    /// One part of `written.bytes`, in pre-order: a part of the next
    /// this-many bytes, a node, or a saved part kept as it is, whose bytes
    /// `written.bytes` leaves out (`be_block::Loads::FirstPart`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum WrittenPart {
        Bytes(u32),
        Node(WrittenNode),
        Reused(be_block_store::PartRef),
    }

    /// A node holding the next this-many parts, and the blocks it references
    /// itself (not its parts').
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct WrittenNode {
        pub parts: u32,
        pub references: Vec<uuid::Uuid>,
    }

    /// A publish that merges: `ours` becomes the second parent.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct Merging {
        pub base: Option<be_block_commit::CommitId>,
        pub ours: be_block_commit::CommitId,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct ByteRange {
        pub offset: u64,
        pub length: u64,
    }

    /// One part of a loaded stored form, in pre-order: the part, how many
    /// child parts follow it, and the blocks it references itself.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct LoadedPart {
        pub part: be_block_store::PartRef,
        pub children: u32,
        pub references: Vec<uuid::Uuid>,
    }

    /// A commit's stored form as a replica loads it (`be_block_store::Stored`):
    /// its bytes from the start, all of them or only its first part, and the
    /// parts it was saved in.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct Loaded {
        pub bytes: Vec<u8>,
        pub parts: Vec<LoadedPart>,
    }

    /// A submission a replica made of its local edits: its counter under the
    /// replica's origin, the last local edit it holds (`through`), and its
    /// payload as the module wrote it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct KeptSubmission {
        pub counter: u64,
        pub through: u64,
        pub payload: Vec<u8>,
    }

    #[derive(
        Clone, Debug, Default, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct Status {
        pub head: Option<be_block_commit::CommitId>,
        /// Holds the lease, so seals.
        pub holder: bool,
        /// How many times the session started over (a restart, or the last
        /// one out leaving) before what this replica applied: local edits made
        /// before a later one cannot be applied, since what they were made on
        /// is gone.
        pub restarts: u64,
        pub clean: bool,
        /// Every local edit is in the order: none waits to be submitted or
        /// numbered.
        pub journaled: bool,
        /// While `journaled` is false, what keeps the replica's edits out of the
        /// journal, for a host to name when it waits on them.
        pub unjournaled: Option<Unjournaled>,
        pub owes_seal: bool,
        pub incompatible: bool,
        pub diverged: bool,
        pub unreadable: Option<String>,
        /// None until the replica has loaded, and once it was released.
        pub undo: Option<UndoState>,
        /// How many local edits (an editor's messages and the host's changes)
        /// the replica has taken since it was opened or reopened, in the order
        /// the host sent them: what this status reflects of them.
        pub taken: u64,
        /// How many of those the host need not give the replica again when it
        /// opens it on `head`: those `head` holds.
        pub sealed_taken: u64,
        /// How many of those the order holds (at least `sealed-taken`): the
        /// host need not give them again when it opens the replica on the
        /// journal.
        pub journaled_taken: u64,
        /// The `opening.epoch` the replica was opened with, which `taken`
        /// counts from.
        pub epoch: u64,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum Endpoint {
        Peer(ClientId),
        Editor(EditorId),
        Host,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum Recipients {
        One(Endpoint),
        /// Every other participant of the session.
        Peers,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct FileChange {
        pub name: String,
        pub bytes: Vec<u8>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum Change {
        Child(be_block_content::ChildChange),
        FromFile(FileChange),
        Replace(Vec<u8>),
        Undo,
        Redo,
    }

    /// Why a commit's stored form did not load (`host.load`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum LoadError {
        /// Its objects are not to be had now: the server dropped the commit as a newer
        /// head replaced it (it keeps no history the organization did not ask for), or
        /// the connection is down. The replica waits: the host opens it again once the
        /// block's head moves or the connection comes back. Never a reason to call the
        /// block unreadable.
        NotYet(String),
        /// It was had and does not read: a decode or schema failure, which loading it
        /// again would not change.
        Unreadable(String),
    }

    /// Why a stateless request has no answer.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum Failure {
        UnknownType,
        Malformed(String),
    }

    /// What keeps a replica's edits out of the journal (`status.unjournaled`),
    /// with the timers that may bring them in, on the replica's clock.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct Unjournaled {
        pub loaded: bool,
        /// Edits submitted that the server has not yet numbered.
        pub pending: u32,
        /// Edits waiting to be submitted, behind a seal or a part being put.
        pub unsent: u32,
        /// Edits an earlier opening may have submitted, shown but held until
        /// the replica joins.
        pub doubtful: u32,
        /// A part of one of its operations is being put.
        pub putting: bool,
        pub put_retry_at: Option<u64>,
        pub merge_retry_at: Option<u64>,
        pub seal_retry_at: Option<u64>,
        pub merge_failures: u8,
        /// The next edit to submit holds what an earlier opening submitted,
        /// which goes again once the replica has taken the local edits through
        /// this number.
        pub resubmits_through: Option<u64>,
    }

    /// What undo and redo can do on this device, and why they cannot.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct UndoState {
        pub can_undo: bool,
        pub can_redo: bool,
        /// Undo and redo stopped at the session restart that committed this:
        /// steps made before it no longer apply.
        pub restarted_at: Option<be_block_commit::CommitId>,
        /// Edits written by another build of this type were dropped when the
        /// block opened, since this build cannot replay them.
        pub lost_edits: bool,
    }

    /// What a replica hands its session's order: its id (`origin`,
    /// `counter`), the last sequence number it had applied (`base`), whether
    /// nothing based before it applies once it is numbered (`barrier`), and
    /// the entry the module wrote.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct Submission {
        pub origin: u64,
        pub counter: u64,
        pub base: u64,
        pub barrier: bool,
        pub payload: Vec<u8>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct Merged {
        pub bytes: Vec<u8>,
        /// Zero is a clean merge.
        pub conflicts: u32,
    }

    /// Where the account read one block up to (`be_block_content::Unread::places`),
    /// in bytes only the type reads.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct BlockPlace {
        pub block: uuid::Uuid,
        pub place: Vec<u8>,
    }

    /// A merge over parts: the commit to write, which reuses the parts the merge kept as
    /// they were.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct MergedParts {
        pub content: Written,
        /// Zero is a clean merge.
        pub conflicts: u32,
    }
}

/// What a type module asks of its host. A call made for a replica has that
/// replica as its parent, so the host knows which block it is about, and it is
/// canceled when the replica ends. A call made while serving a stateless
/// request has that request as its parent (only `read-part`).
#[be_wasm_ops::interface(package = "be3:block-type")]
pub mod host {
    use super::types::ByteRange;
    use super::types::Description;
    use super::types::KeptSubmission;
    use super::types::LoadError;
    use super::types::Loaded;
    use super::types::Merging;
    use super::types::Recipients;
    use super::types::Status;
    use super::types::Submission;
    use super::types::Written;
    use be_wasm_schema::Schema;

    /// One part of the block written a piece at a time: the host seals each
    /// chunk under the block's current key as the bytes end it, so neither side
    /// holds the whole part. Made under a replica. Dropped before `finish` is
    /// called, the part is never put; once it is called, the part is put even
    /// if the writer is dropped before `finish` answers (it then answers
    /// canceled).
    #[resource]
    pub trait PartWriter {
        #[constructor]
        fn new();
        /// Appends `bytes` to the part, answered once they are sealed. A write
        /// that fails says so at `finish`. Await each write before the next:
        /// the host holds at most 8 MiB of a writer's writes unsealed (a first
        /// write of any size), and refuses a write past that and every call on
        /// the writer after it.
        async fn write(&self, bytes: Vec<u8>);
        /// Seals the rest, uploads the part and has the server hold it for the
        /// block until a commit that uses it publishes or the upload grace runs
        /// out; answers once the upload is done. An operation then names the
        /// part by putting the answer in its own payload, and so travels
        /// without the bytes: each replica that applies it keeps the part as
        /// `written-part.reused`, using bytes it rebuilt itself (checked against
        /// a hash of them the operation carries) or reading the part with
        /// `read-part`. Fails when no byte was written, when a write failed,
        /// offline, and for a block the server does not have yet.
        async fn finish(&self) -> Result<be_block_store::PartRef, String>;
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum PublishOutcome {
        Published(be_block_commit::CommitId),
        Kept(be_block_commit::CommitId),
        Rejected(Option<be_block_commit::CommitId>),
    }

    /// A publish's answer: its outcome, and what each part of `content` was saved as for one
    /// published or kept (`be_block_store::Part::saved_as`), which the replica hands its
    /// content (`BlockContent::saved`) so its next save sends only what changed. Empty when
    /// the host cannot tell.
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct Publication {
        pub outcome: PublishOutcome,
        pub saved: Vec<be_block_store::SavedPart>,
    }

    /// Why an entry was not appended. `id` names one the server refused,
    /// which the device keeps until let go (`log-page.refused`); none for
    /// one the device never made (too large, or no key to seal it with).
    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct NotAppended {
        pub id: Option<uuid::Uuid>,
        pub why: String,
    }

    /// Where an entry went: its id, and its place and arrival once the server
    /// took it, none while it waits on this device for the server.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct Appended {
        pub id: uuid::Uuid,
        pub place: Option<LogPlace>,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct LogPlace {
        pub seq: u64,
        pub arrival: i64,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen, closed)]
    pub enum Submitted {
        /// The server numbered it.
        Held,
        /// Numbered in this device's own order, offline: the server lacks it
        /// until a commit that holds it reaches it.
        Kept,
        /// It did not reach the order (the connection dropped, or the server
        /// refused it for now): the replica hears nothing of it.
        Failed(String),
        /// The server refused it because this account may not edit the block:
        /// it never reaches the order, so the replica gives it up as one the
        /// order passed over.
        Refused(String),
    }

    pub trait Host {
        /// The frame clock in milliseconds. The module starts it once; the host
        /// yields the time whenever it moved, ahead of any other frame. The module
        /// never reads a clock of its own, so a test moves time by yielding.
        #[standing]
        fn clock() -> Stream<u64>;
        /// Resolves once the clock reached `at`, after the host yielded that time.
        /// The module cancels it when it wants to wake at another time.
        #[standing]
        async fn sleep_until(at: u64);
        /// The soonest clock time at which a timer of the module's own keeps a
        /// block in step with the server (a seal after a quiet spell, a journal
        /// append, a retry's backoff), none while no such work waits on time; said
        /// again whenever it changes. A read's retry is not such work. A host that
        /// holds its clock still moves it here to let that work happen.
        async fn in_step_at(at: Option<u64>);
        /// A commit's stored form; with `first-part`, only the bytes of its root's
        /// first part (`be_block::Loads::FirstPart`).
        async fn load(
            commit: be_block_commit::CommitId,
            first_part: bool,
        ) -> Result<Loaded, LoadError>;
        /// A range of the bytes of a saved part, which a replica that loaded only
        /// its first part reads on demand. Under a stateless request, only a part
        /// of the `loaded` content that request was handed; any other is refused.
        async fn read_part(
            part: be_block_store::PartRef,
            range: ByteRange,
        ) -> Result<Vec<u8>, String>;
        /// A compare-and-swap on `expected`, whose commit is the first parent. An
        /// unchanged save answers `published` with the same head; one sealed on
        /// this device alone, offline or behind others in its outbox, answers
        /// `kept`, and the replica hears `drained` once it reaches the server.
        /// `sealed-through`, for a seal of the lease holder, is the last sequence number of the
        /// session's order the content holds: kept with the commit, so what the order numbered
        /// past it while the commit was on its way replays on top of it when the journal is still
        /// on the commit's parent.
        /// `journal-state`, with it, is the session state as of that number: the server's
        /// journal starts from the commit with it only if the publish wins the head, and every
        /// replica hears `replica.sealed`. The host keeps this device's journal likewise.
        /// `journal-parts` are the parts this replica put (`part-writer`) that the state names: the
        /// server keeps them while the journal's base names them.
        /// `epoch` is the opening that asked it (`opening.epoch`): one an earlier
        /// opening asked is still published, but answers that opening alone.
        async fn publish(
            epoch: u64,
            expected: Option<be_block_commit::CommitId>,
            merging: Option<Merging>,
            content: Written,
            sealed_through: Option<u64>,
            journal_state: Option<Vec<u8>>,
            journal_parts: Vec<be_block_store::PartRef>,
            restarts: u64,
        ) -> Result<Publication, String>;
        /// Writes a commit that moves no head.
        async fn stash(
            parent: Option<be_block_commit::CommitId>,
            content: Written,
        ) -> Result<be_block_commit::CommitId, String>;
        /// Appends `bytes` to the block's signed log (a type with `type-info.log`):
        /// the host signs them as this app's, for the person, so a module can neither
        /// skip signing nor sign as anyone else or for another app, seals them and
        /// keeps them until the server takes them. Every replica of the block hears
        /// the entry through `replica.logged` once it is in the log, this one too.
        /// What goes `along` with it is kept with it and done once the server takes
        /// it.
        async fn append(
            bytes: Vec<u8>,
            along: be_block_content::Along,
        ) -> Result<Appended, NotAppended>;
        /// Lets go of an entry the server refused (`log-page.refused`): sent
        /// again as a new one, or given up.
        async fn let_go_refused(id: uuid::Uuid);
        /// At most `limit` entries of the block's signed log from `from`, verified
        /// against the head the device holds; reading follows the log, so what is
        /// appended after reaches the replica through `replica.logged`.
        async fn read_log(from: u64, limit: u32) -> Result<be_block_content::LogPage, String>;
        /// The host fetches both histories and runs `be_session::resume`.
        async fn resume_session(
            local: Option<be_block_commit::CommitId>,
        ) -> Result<be_block_session::Resume, String>;
        /// Claims the lease, as a terminal host does: the server writes the claim
        /// into the session's order, and this replica holds the lease from it.
        async fn claim();
        /// Hands the session's order a submission: the server numbers it, keeps it
        /// in the block's journal and every replica hears it (`replica.sequenced`),
        /// this one too. Offline the host numbers it in this device's own order
        /// and the replica hears it the same way. `epoch` is the opening that made
        /// it (`opening.epoch`): one made by a replica of the block before it opened
        /// again is let go unanswered, as that opening gives its edits again.
        async fn submit(epoch: u64, submission: Submission) -> Submitted;
        /// The submissions of the local edits this replica carried over
        /// `restarts` restarts of the order (`status.restarts`), made as it
        /// carried them and submitted in turn: the host keeps them with those
        /// submitted (`opening.kept-submissions`), not as sent, and drops those
        /// kept under fewer restarts. Opened again after a stop, a replica sends
        /// each carried edit as it holds it, since the edits given again as
        /// typed were made on content the restart replaced. `epoch` is the opening
        /// that carried them (`opening.epoch`): one an earlier opening sent is let go,
        /// as the opening after it carries what it holds itself.
        async fn keep_carried(epoch: u64, restarts: u64, submissions: Vec<KeptSubmission>);
        /// The journal starts from `base` with no new commit: the last one out
        /// restarting it, or a new build starting it over. `restarts` is the run
        /// of the order it is in (`status.restarts`). The server takes it only
        /// from the lease holder while `base.commit` is the head; this device's
        /// journal takes it either way. `parts` are as `publish`'s `journal-parts`.
        async fn rebase_journal(
            base: be_block_protocol::JournalBase,
            restarts: u64,
            parts: Vec<be_block_store::PartRef>,
        );
        /// Opaque bytes for a peer, every peer, an editor or the host.
        async fn send(to: Recipients, bytes: Vec<u8>);
        async fn report_status(status: Status);
        /// After the visible content changed, for the graph mirror.
        async fn described(description: Description);
        /// A merge kept both sides.
        async fn conflict(
            ours: be_block_commit::CommitId,
            theirs: be_block_commit::CommitId,
            count: u32,
        );
        async fn error(message: String);
    }
}

/// What a type module offers: a replica for each open block, and requests
/// that need none. A call the module makes under a stateless request has the
/// request as its parent; the host serves only `read-part` there, and only of
/// the parts of the `loaded` content the request was handed (for `replay`, of
/// the block whose journal it was handed).
#[be_wasm_ops::interface(package = "be3:block-type", export)]
pub mod replicas {
    use super::types::BlockPlace;
    use super::types::Change;
    use super::types::ClientId;
    use super::types::Description;
    use super::types::EditorId;
    use super::types::Endpoint;
    use super::types::Failure;
    use super::types::KeptSubmission;
    use super::types::Loaded;
    use super::types::Merged;
    use super::types::MergedParts;
    use super::types::PlainFile;
    use super::types::TypeInfo;
    use be_wasm_schema::Schema;

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct Opening {
        pub block: uuid::Uuid,
        pub content_type: uuid::Uuid,
        pub organization: uuid::Uuid,
        /// The account this device signs in as: what it added is what a restart
        /// shows as still sending (`server-head`).
        pub account: uuid::Uuid,
        pub client: ClientId,
        pub tag: crate::SessionTag,
        /// The replica's submissions name it, kept across its reopenings, so a
        /// reopened replica knows its own in the journal.
        pub origin: u64,
        /// How many local edits the host gave earlier openings of this replica
        /// and gives this one no more: the first edit it is given is the next.
        pub taken_before: u64,
        /// The last of the local edits it is given again that an earlier
        /// opening submitted to the server without hearing it ordered, when it
        /// opens before joining its session (after the host stopped): it shows
        /// them, but neither numbers nor submits them, since the server may
        /// hold them already. Once joined, the server's order says which.
        pub doubtful_through: u64,
        /// For local edits the host kept across a stop: the most times the
        /// session had started over that the host saw of its replicas
        /// (`status.restarts`), under which they and `kept-submissions` were
        /// made, and the number of the last of them. Opened on an order
        /// restarted since, those edits are dropped, each told to its editor
        /// as not sent, and the kept submissions with them.
        pub kept_restart: u64,
        pub kept_through: u64,
        /// The last local edit the host submitted to the server for this
        /// block's origin, which the server may hold: when the order's base no
        /// longer names the origin (only the most recent are kept), those not
        /// seen in the order fail as possibly sent rather than be sent again.
        pub kept_submitted: u64,
        /// The submissions earlier openings made online of the local edits it
        /// is given again, oldest first, sent or made of edits carried over a
        /// restart to go in turn (`host.keep-carried`). Once joined, the
        /// replica submits the edits each holds as exactly that submission,
        /// under its id, so a server that holds it already answers it held
        /// rather than number those edits a second time.
        pub kept_submissions: Vec<KeptSubmission>,
        /// The head the host just read; the replica reads it itself.
        pub head: Option<be_block_commit::CommitId>,
        pub session: be_block_protocol::SessionState,
        /// The block's journal by this module's build, when its base is
        /// `head`: the replica loads the base and replays it. A journal by
        /// another build comes without its entries, at its last number, and
        /// `lost` when it held some or the server marked edits lost since the
        /// last commit: edits of this block made with another build were lost.
        pub journal: Option<be_block_protocol::Journal>,
        /// `journal` is this device's, numbered offline: the server lacks it.
        pub journal_kept: bool,
        /// Whether this device keeps commits of the block the server lacks: an
        /// edit an earlier replica kept for one is sending, failed, or held.
        pub commits_kept: KeptCommits,
        /// The head this device last heard the server hold, none when it never
        /// heard of one. With commits kept, what `head` adds over it is still
        /// sending (`LiveEdit::unsent_over`), which a replica of a restarted host
        /// or module, with no earlier replica's edits to carry, shows so.
        pub server_head: Option<be_block_commit::CommitId>,
        /// Commits of the block the server refused that this device still holds, set
        /// aside in the unsent area. They stay there after the edit that sent them is
        /// let go, so a replica applies the refusal of each commit once.
        pub refused_commits: Vec<be_block_commit::CommitId>,
        /// The block's head when it is a seal made on `head`, which the journal
        /// is still on: its holder stopped after the server took the seal and
        /// before it trimmed the journal. The replica replays the journal on
        /// `head`, then takes `sealed-head.commit` as its head, holding the
        /// order through `sealed-head.through`.
        pub sealed_head: Option<SealedHead>,
        /// Which opening of this replica this is: the host counts each
        /// `reopen`, and the replica says it with every `status`, so a status
        /// an earlier opening made that reaches the host after it reopened is
        /// told apart and ignored.
        pub epoch: u64,
        /// What the device shows in the block's session, by kind, as its
        /// editors last showed it (`FromEditor::ShowPresence`): the replica opens
        /// showing it, so what it tells each client already present, before
        /// `Shown`, holds it, as does what it tells each that joins.
        pub shown: crate::Entries,
        /// Tests only: the session state past which a seal restarts the order,
        /// in place of the type's own `RESTART_STATE_BYTES`, so a test of a
        /// restart builds kilobytes of state rather than megabytes. A host
        /// sends none.
        pub restart_limit: Option<u64>,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen)]
    pub struct SealedHead {
        pub commit: be_block_commit::CommitId,
        pub through: u64,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum KeptCommits {
        /// None: what an earlier replica kept reached the server.
        None,
        /// In the outbox, still to be sent.
        Outbox,
    }

    /// The device's one replica of a block. Dropping it closes it: it seals
    /// what it owes and then ends, and the host leaves the session once it has.
    /// Until then calls still reach it.
    #[resource]
    pub trait Replica {
        #[constructor]
        fn new(opening: Opening);
        /// Starts over as if just opened, dropping what it holds, as after the
        /// host reconnected. The host replays what it kept.
        async fn reopen(&self, opening: Opening);
        /// `at` is the module's clock when the host sent it, which the replica
        /// reads the message at even when the clock's stream has yet to say so.
        async fn message(&self, from: Endpoint, bytes: Vec<u8>, at: u64);
        /// An editor instance starts following the block, or its `editable`
        /// changed. The replica drops edits from an editor attached read-only.
        /// `acknowledged` is how many of the editor's operations the content
        /// the replica opened on already holds, in the editor's own count: every
        /// `operate` it sent, taken or refused, less those the host still keeps
        /// to give again. Zero for an editor new to the block. The replica sends
        /// the editor nothing but peers' presence until `resent`.
        async fn attach(&self, editor: EditorId, editable: bool, acknowledged: u64);
        /// The host gave the replica again what it kept of the editor's edits
        /// (right after `attach` when it kept none): the replica sends the
        /// editor its snapshot, which holds them all.
        async fn resent(&self, editor: EditorId);
        /// The editor stops following the block; the replica forgets its count.
        async fn detach(&self, editor: EditorId);
        /// A head landed after the one the replica opened at. The host calls it
        /// for every such head, including the remote head when the replica
        /// opened at a local head that differs (the replica does not reconcile
        /// on opening), and those this device publishes outside the session.
        async fn head_moved(&self, head: be_block_commit::CommitId);
        /// The session's membership changed: the lease follows from it.
        async fn lease(&self, session: be_block_protocol::SessionState);
        /// The server took a seal: `commit` holds the order through
        /// `through` in the run `restarts` (`status.restarts`), and the
        /// server's journal starts from it. A replica that does not hold the
        /// lease takes it as its base once it applied that far in that run; the
        /// head still reaches it as the block's too (`head-moved`).
        async fn sealed(&self, commit: be_block_commit::CommitId, through: u64, restarts: u64);
        /// The order numbered these submissions, in order, this replica's own
        /// among them: the host hands on every one it hears, and reopens the
        /// replica when it missed some.
        async fn sequenced(&self, entries: Vec<be_block_protocol::JournalEntry>);
        /// Claim the lease once the replica has loaded, as a terminal host does.
        async fn claim(&self);
        /// False when it did not apply.
        async fn change(&self, change: Change) -> bool;
        /// Entries appended to the block's signed log since the replica read it,
        /// in order: those the device heard of from the server, its own too.
        async fn logged(&self, items: Vec<be_block_content::LogItem>);
        /// Entries this device appended that the server refused as the device's
        /// outbox drained: every such entry of the block the device keeps until
        /// it is let go (`host.let-go-refused`), as `log-page.refused` lists them.
        async fn refused(&self, entries: Vec<be_block_content::RefusedEntry>);
        /// The visible bytes, for export and duplication; none while unreadable.
        async fn content(&self) -> Option<Vec<u8>>;
        /// `force` is a rekey: publish even when clean.
        async fn seal(&self, force: bool);
        /// Commits of the block this device kept (`publish-outcome.kept`) reached
        /// the server: `commits` names the heads that were published, and every
        /// kept commit up to one of them has drained. With `refused` the server
        /// refused them and they will not reach it: `commits` then lists the
        /// commits that were refused, whether set aside in the unsent area or
        /// still in the outbox.
        async fn drained(&self, refused: bool, commits: Vec<be_block_commit::CommitId>);
    }

    pub trait Replicas {
        /// Starts the module's clock and lists its types, each with its blank content
        /// and that content's description. Its randomness is its host's
        /// (guides/app_libraries.md, Pure guests).
        async fn start() -> Vec<TypeInfo>;
        /// Content bytes (none for the type's default) with a journal of this
        /// build replayed on top, for a reader outside the session. The module
        /// reads the parts the journal names (its base state's, an operation's)
        /// with `read-part` under this request, which serves only parts sealed
        /// under the block's keys. It reloads no commit, so it fails on a journal
        /// holding a reload: such a reader reads the head alone.
        async fn replay(
            content_type: uuid::Uuid,
            bytes: Option<Vec<u8>>,
            journal: be_block_protocol::Journal,
        ) -> Result<Vec<u8>, Failure>;
        /// A side that is none is the type's default.
        async fn merge3(
            content_type: uuid::Uuid,
            base: Option<Vec<u8>>,
            ours: Option<Vec<u8>>,
            theirs: Option<Vec<u8>>,
        ) -> Result<Merged, Failure>;
        /// `merge3` for a type that merges by parts (`type-info.merges-parts`): each side as
        /// `host.load` with `first-part` answers it, or for content not saved yet, its bytes and
        /// no parts. The module reads the other parts it needs with `read-part` under this
        /// request.
        async fn merge_parts(
            content_type: uuid::Uuid,
            base: Option<Loaded>,
            ours: Option<Loaded>,
            theirs: Option<Loaded>,
            organization: uuid::Uuid,
        ) -> Result<MergedParts, Failure>;
        async fn describe(
            content_type: uuid::Uuid,
            bytes: Vec<u8>,
            organization: uuid::Uuid,
        ) -> Result<Description, Failure>;
        async fn to_file(
            content_type: uuid::Uuid,
            bytes: Vec<u8>,
        ) -> Result<Option<PlainFile>, Failure>;
        /// The content's searchable text (`be_block::BlockContent::search_text`); empty for a
        /// type that is not content-searchable. `content` is a commit as `host.load` answers it,
        /// only its first part for a type that loads only that (`type-info.first-part`), which
        /// reads the others with `read-part` under this request. `keys` (none for every
        /// document) and `indexed` (parts whose text the index holds) let the type spare work:
        /// it need not answer other documents nor read those parts. The host checks the answer
        /// itself: it drops documents outside `keys`, sources that are no part of `content` and
        /// bodies whose source is in `indexed`, and refuses a key answered twice.
        async fn search_text(
            content_type: uuid::Uuid,
            content: Loaded,
            keys: Option<Vec<String>>,
            indexed: Vec<be_block_store::PartRef>,
        ) -> Result<Vec<be_block_content::SearchDocument>, Failure>;
        /// Each block's place in the account's reads (`be_block_content::Unread`), for a
        /// type with `type-info.reads`: `reads` is the account's layers of the `reads`
        /// kind, each its content's bytes, lowest first. A block left out has the type's
        /// default place; a block is counted again only when its place's bytes change.
        async fn places(
            content_type: uuid::Uuid,
            reads: Vec<Vec<u8>>,
        ) -> Result<Vec<BlockPlace>, Failure>;
        /// What each of `items`, entries of a block's signed log, changes in the
        /// type's searchable text (`be_block_content::LogFold::search`), for a type
        /// with `type-info.log`: one change at most per entry, in order, each with
        /// the `seq` of the entry it is.
        async fn search_log(
            content_type: uuid::Uuid,
            items: Vec<be_block_content::LogItem>,
        ) -> Result<Vec<(u64, be_block_content::LogSearch)>, Failure>;
        /// How many things in `content` and `log` the account has not read, by its
        /// `place` from `places` (none: the default place). `content` is a commit of
        /// the block as `host.load` answers it (only its first part for a type with
        /// `first-part`), and `log` its signed log's latest entries for a type with
        /// `type-info.log` (`be_block_content::UNREAD_ENTRIES` at most; who signed
        /// each is not told, `unknown`).
        async fn unread(
            content_type: uuid::Uuid,
            content: Loaded,
            place: Option<Vec<u8>>,
            log: Vec<be_block_content::LogItem>,
            account: uuid::Uuid,
        ) -> Result<u32, Failure>;
        /// Which of the module's types takes a file, by name and first bytes, or
        /// with `directory` a new directory.
        async fn claims(
            name: String,
            first: Vec<u8>,
            directory: bool,
            fallback: bool,
        ) -> Option<uuid::Uuid>;
        /// A child or file change made to content bytes, or to the type's default
        /// for none. None when it does not apply.
        async fn apply(
            content_type: uuid::Uuid,
            bytes: Option<Vec<u8>>,
            client: ClientId,
            change: Change,
        ) -> Result<Option<Vec<u8>>, Failure>;
    }
}

/// What runs a type module: its export (`replicas`), served by `guest`.
pub fn executor<G: replicas::exports::Guest>(guest: G) -> ops::guest::Executor {
    let guest = std::rc::Rc::new(guest);
    ops::guest::Executor::new(Box::new(move |resources, mut started| {
        replicas::exports::dispatch(&guest, resources, &mut started).unwrap_or(
            ops::guest::Serve::Done(ops::Outcome::Err(ops::OpError::Unsupported)),
        )
    }))
}

pub use host::{Publication, PublishOutcome};
pub use replicas::{KeptCommits, Opening, SealedHead};
pub use types::*;

pub type ReplicaId = OpId;

/// The editor the host acts as for edits of its own (setting up a new organization's settings,
/// say): not a person's editing, so a replica keeps none of them in its undo history.
pub const HOST_EDITOR: EditorId = u64::MAX;

impl Loaded {
    pub fn of(stored: be_block_store::Stored) -> Self {
        fn flatten(part: &be_block_store::LoadedPart, parts: &mut Vec<LoadedPart>) {
            parts.push(LoadedPart {
                part: part.reference,
                children: u32::try_from(part.children.len()).unwrap_or(u32::MAX),
                references: part.references.clone(),
            });
            for child in &part.children {
                flatten(child, parts);
            }
        }
        let mut parts = Vec::new();
        if let Some(root) = &stored.root {
            flatten(root, &mut parts);
        }
        Self {
            bytes: stored.bytes,
            parts,
        }
    }

    /// The `Stored` this was made from; none when its parts don't form one tree.
    pub fn into_stored(self) -> Option<be_block_store::Stored> {
        fn rebuild(
            parts: &mut std::slice::Iter<'_, LoadedPart>,
            start: u64,
            depth: usize,
        ) -> Option<be_block_store::LoadedPart> {
            let part = parts.next()?;
            let reference = part.part;
            let mut children = Vec::new();
            let mut at = start;
            for _ in 0..part.children {
                if depth > 64 {
                    return None;
                }
                let child = rebuild(parts, at, depth + 1)?;
                at = child.start.checked_add(child.reference.length())?;
                children.push(child);
            }
            if !children.is_empty() && Some(at) != start.checked_add(reference.length()) {
                return None;
            }
            Some(be_block_store::LoadedPart {
                reference,
                start,
                children,
                references: part.references.clone(),
            })
        }
        let mut parts = self.parts.iter();
        let root = match self.parts.is_empty() {
            true => None,
            false => Some(rebuild(&mut parts, 0, 0)?),
        };
        if parts.next().is_some() {
            return None;
        }
        Some(be_block_store::Stored {
            bytes: self.bytes,
            root,
        })
    }
}

pub type Entries = BTreeMap<Uuid, Vec<u8>>;

/// A type module's hash (`session-tag`), on the wire as the WIT's other hashes are
/// (`be_block_store::Hash`).
#[derive(
    Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, be_wasm_schema::Schema,
)]
#[schema(unfrozen)]
pub struct SessionTag(pub [u8; 32]);

impl Serialize for SessionTag {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        be_block_store::Hash::from_bytes(self.0).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for SessionTag {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        be_block_store::Hash::deserialize(deserializer).map(|hash| Self(*hash.as_bytes()))
    }
}

/// Content's parts as `Written` carries them: the bytes of its new parts, and its
/// shape in pre-order, a `Reused` part kept by its ref. None only for a part
/// too long to describe.
pub fn written_shape(part: &be_block_store::Part<'_>) -> Option<(Vec<u8>, Vec<WrittenPart>)> {
    let mut bytes = Vec::new();
    let mut shape = Vec::new();
    shape_into(part, &mut bytes, &mut shape)?;
    Some((bytes, shape))
}

fn shape_into(
    part: &be_block_store::Part<'_>,
    bytes: &mut Vec<u8>,
    shape: &mut Vec<WrittenPart>,
) -> Option<()> {
    match part {
        be_block_store::Part::Bytes(held) => {
            shape.push(WrittenPart::Bytes(u32::try_from(held.len()).ok()?));
            bytes.extend_from_slice(held);
        }
        be_block_store::Part::Reused(part) => shape.push(WrittenPart::Reused(*part)),
        be_block_store::Part::Node { parts, references } => {
            shape.push(WrittenPart::Node(WrittenNode {
                parts: u32::try_from(parts.len()).ok()?,
                references: references.clone(),
            }));
            for part in parts {
                shape_into(part, bytes, shape)?;
            }
        }
    }
    Some(())
}

/// The parts to save `Written`'s bytes in, from its shape; one part when the
/// shape is empty or doesn't match the bytes.
pub fn written_parts<'a>(bytes: &'a [u8], shape: &[WrittenPart]) -> be_block_store::Part<'a> {
    let mut at = 0;
    let mut shape = shape.iter();
    match take_part(bytes, &mut at, &mut shape, 0) {
        Some(part) if at == bytes.len() && shape.next().is_none() => part,
        _ => be_block_store::Part::from(bytes),
    }
}

fn take_part<'a>(
    bytes: &'a [u8],
    at: &mut usize,
    shape: &mut std::slice::Iter<'_, WrittenPart>,
    depth: usize,
) -> Option<be_block_store::Part<'a>> {
    match shape.next()? {
        WrittenPart::Bytes(length) => {
            let end = at.checked_add(usize::try_from(*length).ok()?)?;
            let part = bytes.get(*at..end)?;
            *at = end;
            Some(be_block_store::Part::from(part))
        }
        WrittenPart::Node(node) if depth < 64 => {
            let mut parts = Vec::new();
            for _ in 0..node.parts {
                parts.push(take_part(bytes, at, shape, depth + 1)?);
            }
            Some(be_block_store::Part::Node {
                parts,
                references: node.references.clone(),
            })
        }
        WrittenPart::Node(_) => None,
        WrittenPart::Reused(part) => Some(be_block_store::Part::Reused(*part)),
    }
}

#[cfg(test)]
mod tests;
