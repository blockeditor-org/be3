use std::collections::BTreeMap;

pub use be_block_commit::{CommitId, Run};
pub use be_block_protocol::{ClientId, Participant, SessionState};
pub use be_block_session::Resume;
pub use be_wasm_ops::{self as ops, OpError, OpId, Reply, Ticket};
pub use uuid::Uuid;

/// The shapes a host and a type module share.
pub mod types {
    pub use crate::{Entries, SessionTag};
    pub use be_block_content::{
        Along, Announcement, ChildChange, KeptEntry, LogImport, LogItem, LogPage, LogSearch,
        Misread, RefusedEntry, SearchDocument, Signer,
    };
    pub use be_block_protocol::{Journal, JournalBase, JournalEntry, Participant, SessionState};
    pub use be_block_session::Resume;
    use be_lib_parts::WrittenPart;
    pub use be_lib_parts::{ChunkRef, Hash, NodeRef, PartRef};
    use be_wasm_schema::Schema;

    /// A participant of a block's session, numbered by the server.
    pub type ClientId = u64;

    /// An editor attached to a replica, numbered by the host.
    pub type EditorId = u64;

    /// The plain form a type has outside the host.
    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Plain {
        #[default]
        None,
        File,
        Directory,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct TypeInfo {
        pub content_type: uuid::Uuid,
        pub frozen: bool,
        /// The tag of its blocks' sessions.
        pub tag: crate::SessionTag,
        pub undo: bool,
        pub plain: Plain,
        /// The type loads only its first part (`be_block::Loads::FirstPart`), so a
        /// request handed `loaded` content gets only that part's bytes.
        pub first_part: bool,
        /// The type merges by parts (`replicas.merge-parts`) rather than whole bytes
        /// (`replicas.merge3`). Only a type with `first-part` does.
        pub merges_parts: bool,
        /// The type keeps a signed log beside its content
        /// (projects/be3/guides/type_modules.md, "Signed logs"): its replicas read it with `host.read-log`, hear it with
        /// `replica.logged`, append with `host.append`, and fold it into what
        /// they describe (`be_block_content::LogFold`).
        pub log: bool,
        /// Its content may be a secret (`BlockContent::HOLDS_SECRETS`).
        pub secrets: bool,
        /// The type's default content (`Default`), encoded.
        pub blank: Vec<u8>,
        /// `blank` described.
        pub blank_description: Description,
        /// The owner-only settings kind holding where the account read blocks of this
        /// type up to, for a type that counts what is unread (`replicas.unread`); none
        /// for one that does not.
        pub reads: Option<uuid::Uuid>,
    }

    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Description {
        pub derived: crate::Entries,
        pub references: Vec<uuid::Uuid>,
        /// Why the module does not read all of the content (`BlockContent::misread`), which may
        /// then reference more.
        pub misread: Option<Misread>,
    }

    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PlainFile {
        pub bytes: Vec<u8>,
        pub name: Option<String>,
        pub extension: String,
        pub media_type: String,
    }

    /// Content to write as a commit: references unresolved, derived metadata
    /// computed. The host resolves, seals and uploads.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Written {
        pub bytes: Vec<u8>,
        /// The parts `bytes` is saved in, so a save uploads only the parts
        /// that changed; empty saves it as one part.
        pub parts: Vec<WrittenPart>,
        pub references: Vec<uuid::Uuid>,
        pub derived: crate::Entries,
    }

    /// What a block's journal starts from (`journal-base`), and the run of the order it counts
    /// in. `parts` are those this replica put (`part-writer`) that the state names: the server
    /// keeps their objects while the journal's base names them.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct JournalStart {
        pub commit: Option<be_block_commit::CommitId>,
        pub sequence: u64,
        pub state: Vec<u8>,
        pub run: be_block_commit::Run,
        pub parts: Vec<be_lib_parts::PartRef>,
    }

    /// A publish that merges: `ours` becomes the second parent.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct Merging {
        pub base: Option<be_block_commit::CommitId>,
        pub ours: be_block_commit::CommitId,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct ByteRange {
        pub offset: u64,
        pub length: u64,
    }

    /// One part of a loaded stored form, in pre-order: the part, how many
    /// child parts follow it, and the blocks it references itself.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct LoadedPart {
        pub part: be_lib_parts::PartRef,
        pub children: u32,
        pub references: Vec<uuid::Uuid>,
    }

    /// A commit's stored form as a replica loads it (`be_lib_parts::Stored`):
    /// its bytes from the start, all of them or only its first part, and the
    /// parts it was saved in.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Loaded {
        pub bytes: Vec<u8>,
        pub parts: Vec<LoadedPart>,
    }

    /// A commit a journal to replay needs (`replay`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct LoadedCommit {
        pub commit: be_block_commit::CommitId,
        pub content: Loaded,
    }

    /// An edit a device sealed by itself, on what it had then, none as its block's first content
    /// (`with_edits`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SealedEdit {
        pub before: Option<Loaded>,
        pub after: Loaded,
    }

    /// What a replica's local edits through `through`, from the last one
    /// carried before them, became as it carried them onto the positions its
    /// content has now: an operation of the block's type, or nothing.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct CarriedEdit {
        pub through: u64,
        pub operation: Option<Vec<u8>>,
    }

    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Status {
        pub head: Option<be_block_commit::CommitId>,
        /// Holds the lease, so seals.
        pub holder: bool,
        /// What the content's positions are counted from: local edits made on
        /// others are carried over before they are applied.
        pub positions: be_block_session::Positions,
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
        /// Why this build does not read the content it opened: all of it, when
        /// `unreadable`, or a value of it, kept as it was (`BlockContent::misread`), so some of
        /// it takes no change. None when `unreadable` is no fault of the content.
        pub misread: Option<Misread>,
        /// Whether it is `unreadable` as what it opened on is gone for good (`LoadError::Gone`).
        pub gone: bool,
        /// Whether others changed the content too, and what was edited here cannot be combined with
        /// that without counting some edits twice: it is not saved, and tried again with the next
        /// edit.
        pub uncombined: bool,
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

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Endpoint {
        Peer(ClientId),
        Editor(EditorId),
        Host,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Recipients {
        One(Endpoint),
        /// Every other participant of the session.
        Peers,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct FileChange {
        pub name: String,
        pub bytes: Vec<u8>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Change {
        Child(be_block_content::ChildChange),
        /// A container's part of a move, whose blocks it takes in (`into`) or lets go: its step
        /// of the move taken back or made again where it has one. `made` is what it came to
        /// before (`Changed::Moved`), for a replica opened since, which has no step of it.
        Move {
            of: be_block_content::BlockMove,
            step: be_block_content::MoveStep,
            into: bool,
            made: Option<Vec<Vec<u8>>>,
        },
        FromFile(FileChange),
        /// All it holds gives way to `bytes`, an older version of it when it `restores`: history
        /// then shows what it held as what was there before restoring.
        Replace {
            bytes: Vec<u8>,
            restores: bool,
        },
        Undo,
        Redo,
    }

    /// What a change came to.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Changed {
        /// It did not apply.
        Not,
        /// It was sent, and the replica left the session before it heard whether the server took it:
        /// it may apply yet.
        Unsure,
        /// It did not apply, as the container holds what this build does not read there
        /// (`Status::misread`), for that reason.
        Locked(Misread),
        Made,
        /// A container's part of a move (`Change::Move`), by these operations.
        Moved(Vec<Vec<u8>>),
        /// An undo or a redo came to a move of a block between this container and
        /// another, and edited nothing: the host has both step it (`Change::Move`).
        Moves(be_block_content::BlockMove),
    }

    /// Why a commit's stored form did not load (`host.load`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum LoadError {
        /// Its objects are not to be had now: the server dropped the commit as a newer
        /// head replaced it (it keeps no history the organization did not ask for), or
        /// the connection is down. The replica waits: the host opens it again once the
        /// block's head moves or the connection comes back. Never a reason to call the
        /// block unreadable.
        NotYet(String),
        /// It was not had, for no fault of the content, as when its key is missing. The block
        /// opens again once that changes.
        Unhad(String),
        /// Its objects are gone for good. The block opens again on another head.
        Gone(String),
        /// It was had and does not read: a decode or schema failure, which loading it
        /// again would not change.
        Unreadable { why: String, misread: Misread },
    }

    /// Why a stateless request has no answer.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Failure {
        UnknownType,
        Malformed(String),
        /// Content it was handed to merge does not read.
        Unread {
            why: String,
            misread: Misread,
        },
    }

    /// What keeps a replica's edits out of the journal (`status.unjournaled`),
    /// with the timers that may bring them in, on the replica's clock.
    #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct Unjournaled {
        pub loaded: bool,
        /// Edits submitted that the server has not yet numbered.
        pub pending: u32,
        /// Edits waiting to be submitted, behind a seal or a part being put.
        pub unsent: u32,
        /// A part of one of its operations is being put.
        pub putting: bool,
        pub put_retry_at: Option<u64>,
        pub merge_retry_at: Option<u64>,
        pub seal_retry_at: Option<u64>,
        pub merge_failures: u8,
        /// Once an edit it submitted has waited long for its number, the replica's last events
        /// and where its order stands, for drive's busy reason to say; empty otherwise.
        pub recent: Vec<String>,
    }

    /// What undo and redo can do on this device, and why they cannot.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct UndoState {
        pub can_undo: bool,
        pub can_redo: bool,
        /// Undo and redo stopped at the session restart that committed this:
        /// steps made before it no longer apply.
        pub restarted_at: Option<be_block_commit::CommitId>,
        /// Edits this build cannot replay, of other formats of this type, were
        /// dropped when the block opened.
        pub lost_edits: Option<LostEdits>,
    }

    /// Edits a session's journal held that were lost.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct LostEdits {
        /// The commit they were made on, if there was one: until the journal moves to another,
        /// each opening tells of the same loss.
        pub since: Option<be_block_commit::CommitId>,
    }

    /// A replacement of the content the session's order took, outright.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct Replaced {
        /// The commit that holds the new content.
        pub by: be_block_commit::CommitId,
        /// Its entry's number in the order.
        pub sequence: u64,
        /// The edit it is, by who made it and its number there (`be_block_commit::Unanswered`).
        pub origin: u64,
        pub edit: u64,
    }

    /// What a replica hands its session's order: its id (`origin`,
    /// `counter`), the last sequence number it had applied (`base`), whether
    /// nothing based before it applies once it is numbered (`barrier`), and
    /// the entry the module wrote.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Submission {
        pub origin: u64,
        pub counter: u64,
        pub base: u64,
        pub barrier: bool,
        pub payload: Vec<u8>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Merged {
        pub bytes: Vec<u8>,
        /// Zero is a clean merge.
        pub conflicts: u32,
    }

    /// Where the account read one block up to (`be_block_content::Unread::places`),
    /// in bytes only the type reads.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct BlockPlace {
        pub block: uuid::Uuid,
        pub place: Vec<u8>,
    }

    /// A merge over parts: the commit to write, which reuses the parts the merge kept as
    /// they were.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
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
    use super::types::CarriedEdit;
    use super::types::Description;
    use super::types::JournalStart;
    use super::types::LoadError;
    use super::types::Loaded;
    use super::types::Merging;
    use super::types::Recipients;
    use super::types::Replaced;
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
        async fn finish(&self) -> Result<be_lib_parts::PartRef, String>;
    }

    #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum PublishOutcome {
        Published(be_block_commit::CommitId),
        Kept(be_block_commit::CommitId),
        Rejected(Option<be_block_commit::CommitId>),
        /// The server will never take this content, which the host tells the person. Nothing was
        /// kept of it: the session's order holds every edit in it.
        Refused,
    }

    /// A publish's answer: its outcome, and what each part of `content` was saved as for one
    /// published or kept (`be_lib_parts::Part::saved_as`), which the replica hands its
    /// content (`BlockContent::saved`) so its next save sends only what changed. Empty when
    /// the host cannot tell.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Publication {
        pub outcome: PublishOutcome,
        pub saved: Vec<be_lib_parts::SavedPart>,
    }

    /// Why an entry was not appended. `id` names one the server refused,
    /// which the device keeps until let go (`log-page.refused`); none for
    /// one the device never made (too large, or no key to seal it with).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct NotAppended {
        pub id: Option<uuid::Uuid>,
        pub why: String,
    }

    /// Where an entry went: its id, and its place and arrival once the server
    /// took it, none while it waits on this device for the server.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct Appended {
        pub id: uuid::Uuid,
        pub place: Option<LogPlace>,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct LogPlace {
        pub seq: u64,
        pub arrival: i64,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Submitted {
        /// The server numbered it.
        Held,
        /// Numbered in this device's own order, offline or as the server refused
        /// it from an account that may not edit the block: the server lacks it
        /// until a commit that holds it reaches it.
        Kept,
        /// The order lacks it: the server refused it for now (its journal is full,
        /// say), or it failed before it was sent. The replica submits it again.
        NotTaken(String),
        /// Nothing says whether the order holds it: the connection went before the
        /// server answered, say. Submitted again it might be numbered twice, so it
        /// waits until the replica opens again on what the order holds.
        Unanswered(String),
    }

    pub trait Host {
        /// The frame clock in milliseconds. The module starts it once; the host
        /// yields the time as it is whenever it moved since the module took the last
        /// in, ahead of any other frame. The module never reads a clock of its own, so
        /// a test moves time by yielding.
        fn clock() -> Watch<u64>;
        /// Resolves once the clock reached `at`, after the host yielded that time.
        /// The module cancels it when it wants to wake at another time.
        #[standing]
        async fn sleep_until(at: u64);
        /// The soonest clock time at which a timer of the module's own keeps a
        /// block in step with the server (a seal after a quiet spell, a journal
        /// append, a retry's backoff), none while no such work waits on time; said
        /// again whenever it changes. A read's retry is not such work. A host that
        /// holds its clock still moves it here to let that work happen.
        fn in_step_at(at: Option<u64>);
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
            part: be_lib_parts::PartRef,
            range: ByteRange,
        ) -> Result<Vec<u8>, String>;
        /// A compare-and-swap on `expected`, whose commit is the first parent. An
        /// unchanged save answers `published` with the same head; one sealed on
        /// this device alone, offline or behind others in its outbox, answers
        /// `kept`, and the replica hears `drained` once it reaches the server.
        /// `journal` is what the block's journal starts from with the commit (its `commit`,
        /// this one, left out): the server's only if the publish wins the head, and every
        /// replica hears `replica.sealed`. The host keeps this device's journal likewise. In an
        /// order this device numbered the end of, `numbered` is what the server's starts from
        /// instead: a stash that holds just what the server numbered.
        /// `counts` marks the commit as holding what `journal`'s order made through its base's
        /// number, and nothing else, so a journal still on an earlier commit replays only what
        /// comes after. A merge is not marked: it holds a head no entry of the order brought in.
        /// `unanswered` says the edits it adds that the server was sent and never answered, as
        /// nothing else past its parent (`Commit::unanswered`).
        /// Rejected with the head `expected` was: the order numbered a barrier past what the
        /// publish holds, which is on its way here and goes before it.
        /// `epoch` is the opening that asked it (`opening.epoch`): one an earlier
        /// opening asked is still published, but answers that opening alone; one it asked in a
        /// session the host made up, heard only once a join opened the replica again, is let go.
        async fn publish(
            epoch: u64,
            expected: Option<be_block_commit::CommitId>,
            merging: Option<Merging>,
            content: Written,
            journal: JournalStart,
            numbered: Option<JournalStart>,
            counts: bool,
            unanswered: Option<be_block_commit::Unanswered>,
        ) -> Result<Publication, String>;
        /// Writes a commit that moves no head. `sealed-through`, for what the lease holder holds
        /// past its head as it merges another in, marks it as `publish`'s `counts` does, in
        /// `run`: the merge goes over it, and the server's journal holds its entries until the
        /// merge lands. History names it as what was there `before_restoring`.
        async fn stash(
            parent: Option<be_block_commit::CommitId>,
            content: Written,
            before_restoring: bool,
            sealed_through: Option<u64>,
            run: be_block_commit::Run,
            unanswered: Option<be_block_commit::Unanswered>,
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
        fn let_go_refused(id: uuid::Uuid);
        /// At most `limit` entries of the block's signed log from `from`, or its newest `limit` for
        /// none, verified against the head the device holds; reading follows the log, so what is
        /// appended after reaches the replica through `replica.logged`. The newest are those the
        /// device kept, if it kept any, what the server has past them following the same way. While
        /// the device kept none and cannot reach the server the page has no size (`log-page.size`);
        /// it reads them once it does, and the replica hears them.
        async fn read_log(
            from: Option<u64>,
            limit: u32,
        ) -> Result<be_block_content::LogPage, String>;
        /// How `local`, which holds the order through `sealed` in its run `run`, relates to
        /// `remote`, or to the block's newest head for none: the host fetches both histories and
        /// runs be-block-type-host's `resume`. It is `on`, the commit the replica is on, or a stash
        /// made on it, past which the order `replaced` the content last.
        async fn resume_session(
            local: Option<be_block_commit::CommitId>,
            on: Option<be_block_commit::CommitId>,
            replaced: Option<Replaced>,
            sealed: u64,
            run: be_block_commit::Run,
            remote: Option<be_block_commit::CommitId>,
        ) -> Result<be_block_session::Resume, String>;
        /// Claims the lease, as a terminal host does: the server writes the claim
        /// into the session's order, and this replica holds the lease from it.
        fn claim();
        /// Hands the session's order a submission: the server numbers it, keeps it
        /// in the block's journal and every replica hears it (`replica.sequenced`),
        /// this one too. Offline the host numbers it in this device's own order
        /// and the replica hears it the same way. `epoch` is the opening that made
        /// it (`opening.epoch`): one made by a replica of the block before it opened
        /// again is let go unanswered, as that opening gives its edits again.
        async fn submit(epoch: u64, submission: Submission) -> Submitted;
        /// The local edits this replica carried onto `positions` (`status.positions`), as it
        /// submits them in turn: the host keeps them (`opening.carried`) in place of those kept
        /// for other positions. Opened again, a replica sends each carried edit as it holds it,
        /// since the edits given again as typed were made on content of other positions. `epoch`
        /// is the opening
        /// that carried them (`opening.epoch`): one an earlier opening sent is let go,
        /// as the opening after it carries what it holds itself.
        fn keep_carried(
            epoch: u64,
            positions: be_block_session::Positions,
            carried: Vec<CarriedEdit>,
        );
        /// The journal starts from `journal` with no new commit: the last one out
        /// restarting it, or a new build starting it over. The server takes it only
        /// from the lease holder while its `commit` is the head; this device's
        /// journal takes it either way. `epoch` is the opening that asked it, as `publish`'s: one
        /// an earlier opening asked is let go.
        fn rebase_journal(epoch: u64, journal: JournalStart);
        /// Joins the session again and opens this replica again (`replica.reopen`) on the journal
        /// the server holds then: what it holds is not what the order goes on from, and what it
        /// heard does not say what is. Asked again until it is opened, as a join may fail.
        fn rejoin(epoch: u64);
        /// Opaque bytes for a peer, every peer, an editor or the host.
        fn send(to: Recipients, bytes: Vec<u8>);
        fn report_status(status: Status);
        /// After the visible content changed, for the graph mirror.
        fn described(description: Description);
        /// A merge kept both sides.
        fn conflict(ours: be_block_commit::CommitId, theirs: be_block_commit::CommitId, count: u32);
        fn error(message: String);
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
    use super::types::CarriedEdit;
    use super::types::Change;
    use super::types::Changed;
    use super::types::ClientId;
    use super::types::Description;
    use super::types::EditorId;
    use super::types::Endpoint;
    use super::types::Failure;
    use super::types::Loaded;
    use super::types::LoadedCommit;
    use super::types::Merged;
    use super::types::MergedParts;
    use super::types::PlainFile;
    use super::types::SealedEdit;
    use super::types::TypeInfo;
    use super::types::Written;
    use be_wasm_schema::Schema;

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Opening {
        pub block: uuid::Uuid,
        pub content_type: uuid::Uuid,
        /// The account this device signs in as: what it added is what a restart
        /// shows as still sending (`server-head`).
        pub account: uuid::Uuid,
        pub client: ClientId,
        pub tag: crate::SessionTag,
        /// The replica's submissions name it, kept across its reopenings, so a
        /// reopened replica knows its own in the journal.
        pub origin: u64,
        /// How the local edits this opening is given are numbered.
        pub numbering: be_block_session::Numbering,
        /// The positions (`status.positions`) the local edits it is given again, `carried` and
        /// what its editors still show were made on, if it opens in place of another or after a
        /// stop with edits kept. A replica whose content has others carries them over; one that
        /// names what is not there is told to its editor as not sent.
        pub kept_on: Option<be_block_session::Positions>,
        /// The last local edit the host submitted to the server for this
        /// block's origin, which the server may hold: when the order's base no
        /// longer names the origin (only the most recent are kept), those not
        /// seen in the order fail as possibly sent rather than be sent again.
        pub kept_submitted: u64,
        /// What earlier openings carried over of the local edits it
        /// is given again, oldest first (`host.keep-carried`): given as typed,
        /// those go as this.
        pub carried: Vec<CarriedEdit>,
        /// The head the host just read; the replica reads it itself.
        pub head: Option<be_block_commit::CommitId>,
        /// How far `head` holds edits the server never answered, by their origin
        /// (be-block-commit's `Commit::unanswered`): a copy the order numbers yet is passed over.
        pub unanswered: Vec<(u64, u64)>,
        pub session: be_block_protocol::SessionState,
        /// The block's journal in this type's formats, when its base is
        /// `head`: the replica loads the base and replays it. It is
        /// `lost` when `starts-over` drops entries, or the server marked edits lost since the
        /// last commit: edits of this block were lost.
        pub journal: Option<be_block_protocol::Journal>,
        /// `journal` cannot go on in this session (a build of other formats wrote it, or a commit
        /// it needs is gone): it comes with neither entries nor session state, at its last
        /// number, and the lease holder starts the order over from there (`rebase-journal`).
        pub starts_over: bool,
        /// The run the block's order starts in, for one with no `journal`.
        pub first_run: be_block_commit::Run,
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

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct SealedHead {
        pub commit: be_block_commit::CommitId,
        pub through: u64,
    }

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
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
        /// Its resource was dropped before it started over, which forgot it: it still closes.
        async fn close(&self);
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
        /// The host gave the replica again every local edit it keeps, its own and those of editors
        /// gone since too: each one sent from here on was made since. Not said while it holds some
        /// back until its session's join is answered, nor is `resent`.
        async fn all_resent(&self);
        /// The editor stops following the block; the replica forgets its count.
        async fn detach(&self, editor: EditorId);
        /// A head landed after the one the replica opened at. The host calls it
        /// for every such head, including the remote head when the replica
        /// opened at a local head that differs (the replica does not reconcile
        /// on opening), and those this device publishes outside the session.
        async fn head_moved(&self, head: be_block_commit::CommitId);
        /// The session's membership changed: the lease follows from it.
        async fn lease(&self, session: be_block_protocol::SessionState);
        /// The server took a seal: `commit`, published over `on`, holds the
        /// order through `through` in `run`,
        /// and the server's journal starts from it, with `state` when it did
        /// not start from `on` before. A replica on `on` takes `commit` as its
        /// base once it applied that far in that run; any other reads its
        /// content, which holds a head it never had. The head still reaches it
        /// as the block's too (`head-moved`).
        async fn sealed(
            &self,
            commit: be_block_commit::CommitId,
            on: Option<be_block_commit::CommitId>,
            through: u64,
            run: be_block_commit::Run,
            state: Option<Vec<u8>>,
        );
        /// The order numbered these submissions, in order, this replica's own
        /// among them: the host hands on every one it hears, and reopens the
        /// replica when it missed some.
        async fn sequenced(&self, entries: Vec<be_block_protocol::JournalEntry>);
        /// The host failed to join the session, though it is connected: the replica stays in
        /// the session it is in, and asks for the join again after a while (`host.rejoin`).
        async fn rejoin_failed(&self);
        /// Claim the lease once the replica has loaded, as a terminal host does.
        async fn claim(&self);
        async fn change(&self, change: Change) -> Changed;
        /// Entries appended to the block's signed log since the replica read it,
        /// in order: those the device heard of from the server, its own too; and `size`, the
        /// log's length as the device verified it. No entries once a log the device had not read yet
        /// is known to hold none; no size once what the server has past them keeps failing to be
        /// read, until a size says that it was.
        async fn logged(&self, size: Option<u64>, items: Vec<be_block_content::LogItem>);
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
        /// (projects/be3/guides/app_libraries.md, Pure guests).
        async fn start() -> Vec<TypeInfo>;
        /// `content` (none for the type's default) with a journal of these
        /// formats replayed on top, past `held`, the last of its numbers `content`
        /// holds already: for a reader outside the session, or the base of a
        /// merge. The module reads the parts the journal names (its base state's,
        /// an operation's) with `read-part` under this request, which serves only
        /// parts sealed under the block's keys. `commits` are those the journal
        /// needs: each one a reload in it names, and its base's where `held` is
        /// past that. It fails without one, before it reads any part.
        async fn replay(
            content_type: uuid::Uuid,
            content: Option<Loaded>,
            journal: be_block_protocol::Journal,
            held: u64,
            commits: Vec<LoadedCommit>,
        ) -> Result<Written, Failure>;
        /// `content` with each of `edits` merged into it in turn, for the base of a merge whose
        /// two sides hold those edits: it fails where one of them doesn't merge cleanly.
        async fn with_edits(
            content_type: uuid::Uuid,
            content: Option<Loaded>,
            edits: Vec<SealedEdit>,
        ) -> Result<Written, Failure>;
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
        ) -> Result<MergedParts, Failure>;
        async fn describe(content_type: uuid::Uuid, bytes: Vec<u8>)
        -> Result<Description, Failure>;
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
            indexed: Vec<be_lib_parts::PartRef>,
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
        /// The first content of a block of `content_type` made of a file named
        /// `name` the host stored as `part` (a file dropped on an editor), in its
        /// written form, its bytes left in the store so the block reuses the part;
        /// none for a type that makes its blocks only of a file's bytes.
        async fn of_stored_file(
            content_type: uuid::Uuid,
            name: String,
            part: be_lib_parts::PartRef,
        ) -> Result<Option<be_lib_parts::WrittenContent>, Failure>;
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
    pub fn of(stored: be_lib_parts::Stored) -> Self {
        fn flatten(part: &be_lib_parts::LoadedPart, parts: &mut Vec<LoadedPart>) {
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
    pub fn into_stored(self) -> Option<be_lib_parts::Stored> {
        fn rebuild(
            parts: &mut std::slice::Iter<'_, LoadedPart>,
            start: u64,
            depth: usize,
        ) -> Option<be_lib_parts::LoadedPart> {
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
            Some(be_lib_parts::LoadedPart {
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
        Some(be_lib_parts::Stored {
            bytes: self.bytes,
            root,
        })
    }
}

pub type Entries = BTreeMap<Uuid, Vec<u8>>;

/// A hash of a type's formats (`be_sdk_type_guest::wire::session_tag`): its content's, its
/// operations', its session state's and its journal's. Builds with the same one read each other's
/// journals.
#[derive(
    Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, be_wasm_schema::Schema,
)]
#[schema(unfrozen)]
pub struct SessionTag(pub [u8; 32]);

#[cfg(test)]
mod tests;
