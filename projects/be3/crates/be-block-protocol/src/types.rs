//! The types `server` and its records share.

use be_block_commit::CommitId;
use be_block_graph::{Access, BlockParent};
use be_lib_parts::Hash;
use be_wasm_schema::Schema;
use uuid::Uuid;

pub type BlockId = Uuid;

/// The type of a block's content.
pub type ContentTypeId = Uuid;

pub type AccountId = Uuid;

pub type OrganizationId = Uuid;

/// Why the server refused a call.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Error {
    pub code: ErrorCode,
    pub message: String,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, closed)]
pub enum ErrorCode {
    NotAuthenticated,
    InvalidCredentials,
    EmailAlreadyRegistered,
    InvalidRequest,
    PermissionDenied,
    BlockNotFound,
    BlockAlreadyExists,
    ObjectNotFound,
    ObjectTooLarge,
    ParentCycle,
    Storage,
    OrganizationNotFound,
    LoginDisabled,
    KeyMissing,
    NotAContact,
    LinkNotFound,
    LastAdministrator,
    PolicyUnreadable,
    PolicyRefused,
    /// There are as many as there may be, until some go: asking again does not get past it. A
    /// block whose join it refuses opens where the device holds it, and joins later; any other
    /// fails to open.
    OverQuota,
    /// It comes too often, and is taken a little later: a sign-in polled sooner than its interval
    /// allows, or more log entries, notifications or host messages than a rate takes.
    SlowDown,
    /// No member the caller may remove has that account: it was removed, an agent collected with
    /// its block, or never a member.
    MemberNotFound,
    /// A commit's time is more than `MAX_COMMIT_AHEAD` past the server's clock: its device stamped
    /// it by a clock running fast.
    CommitAhead,
    /// An entry that lowers someone or retires a key does not commit to every log below where they
    /// signed on its log's authority, at or after their last record there (`be_block_keys::Below`):
    /// a log below moved since `Below` answered. The caller asks `Below` again and signs again.
    BelowMoved,
}

/// A connection, as the server numbers them; a session's participants and pairing messages name
/// connections by it.
pub type ClientId = u64;

/// A key a client minted: a data, scope or escrow key.
pub type KeyId = Uuid;

pub type LinkId = Uuid;

/// A 32-byte public key: an account's recovery key, an escrow key's public and signing halves, the
/// server's own account key.
pub type PublicKey = [u8; 32];

/// The hash of an access log entry (`be_block_keys::EntryHash`): the head of a log as of some
/// entry.
pub type EntryHash = [u8; 32];

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, closed)]
pub enum OrganizationRole {
    Administrator,
    Editor,
    /// Holds only grants made through share links (projects/be3/guides/blocks/keys.md, "Share
    /// links"): no escrow key, no roots or files of its own, and it may not create blocks, grant
    /// access or make links. It goes when its last such grant falls.
    Guest,
}

/// Who may open a share link (be_block_keys::Admits).
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, closed)]
pub enum LinkAdmits {
    /// Members of the block's organization: in the personal organization, every account.
    Members,
    /// Any account on the server; one from outside the organization joins it as a guest.
    Anyone,
    /// The first account to open it, as `Self::Anyone` admits it, and no other after.
    One,
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, closed)]
pub enum OrganizationKind {
    #[default]
    Company,
    Personal,
}

/// A query for blocks (`Query::List`), answered as of the sequence it was read at.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, grows)]
pub enum Listing {
    Children(BlockParent),
    Deleted,
    Shared,
    Backrefs(BlockId),
    References(BlockId),
    OpenSettings(BlockId),
}

/// What a connection may know of a block. One it may only know exists carries only its id, type and
/// access, with `held` set. What a block references is in its content, which a reader decrypts; the
/// server keeps references only for liveness (`held`), `Access::KnowExists` and backrefs.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct BlockSummary {
    pub id: BlockId,
    pub content_type: ContentTypeId,
    pub access: Access,
    pub author: Option<AccountId>,
    pub parent: Option<BlockParent>,
    pub head: Option<CommitId>,
    pub metadata: Vec<u8>,
    pub version: Option<u64>,
    pub key: Option<KeyId>,
    pub scope: Option<BlockId>,
    /// The organization's change sequence at the block's last change to what it holds, where it
    /// lies or who may view it (`organizations.change_sequence`): of two summaries of one block,
    /// the one with the larger `changed` is the newer. A block the reader only knows exists carries
    /// its own too, so it orders after one read while viewed.
    pub changed: u64,
    /// The entry point whose tree a reader follows to hear of this block's changes (`Query::Tree`):
    /// the top of its tree (a top-level block, or the block at the top of what lies in the trash),
    /// or the block where the reader's view starts, below a parent it may not view. None for a
    /// block the reader may not view.
    pub entry: Option<BlockId>,
    pub held: bool,
    /// For a reader who may view the parent.
    pub unplaced: Option<be_block_graph::Unplaced>,
    pub opens_inside: bool,
    pub sets_access: bool,
    /// Bytes of the distinct objects this block holds: every version it keeps and every object it
    /// holds. Zero for a block the reader only knows exists.
    pub size: u64,
    /// `size` plus the `tree_size` of each child (blocks whose parent is this one), not
    /// deduplicated across blocks.
    pub tree_size: u64,
    /// Readable by its author alone, and never escrowed: made with `Op::CreateBlock`'s
    /// `owner_only`. Set only when the reader may view it.
    pub owner_only: bool,
}

/// What a key is for. Closed: a kind says whom a key is sealed to and what it opens, so a device can do
/// nothing right with a key of a kind it does not know. Another kind of key is a type and a table of its
/// own.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(frozen, closed)]
pub enum KeyKind {
    Data,
    Scope,
    Escrow,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct KeyRow {
    pub id: KeyId,
    pub block: BlockId,
    pub kind: KeyKind,
    pub epoch: u64,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, grows)]
pub enum WrappedBy {
    Key(KeyId),
    Account(AccountId),
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct WrappedKey {
    pub key: KeyId,
    pub wrapped_by: WrappedBy,
    /// For one sealed to an account, the recovery keys its sender says it sealed it with, its own
    /// and the account's, and none under a key: once either is replaced the seal may open for no
    /// one, so key work lists the key again.
    pub sealed_by: Option<PublicKey>,
    pub sealed_to: Option<PublicKey>,
    pub sender: AccountId,
    pub sealed: Vec<u8>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct KeySet {
    pub keys: Vec<KeyRow>,
    pub wrapped: Vec<WrappedKey>,
}

/// A key sealed to an account by a sender, within an organization.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct SealedKey {
    pub organization: OrganizationId,
    pub key: KeyId,
    pub sender: AccountId,
    /// The sender's recovery key it is sealed as from (`WrappedKey::sealed_by`).
    pub sealed_by: Option<PublicKey>,
    pub sealed: Vec<u8>,
}

/// A key change sealed for one contact, after an account took a new recovery phrase.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct KeyChange {
    pub contact: AccountId,
    pub sealed: Vec<u8>,
}

/// One connection in a block's live session: the build of the block's type it runs, whether it may
/// edit the block, and the index of the membership entry of its last claim since it joined.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct Participant {
    pub client: ClientId,
    pub tag: Hash,
    pub may_edit: bool,
    pub claimed: Option<u64>,
    /// The lowest that none in the session had as it joined, kept for as long as it is in it: what
    /// it is told apart from the others by.
    pub seat: u32,
}

/// Who is in a block's live session, in the order they joined, as of its `index`-th membership
/// entry, written when the order's last number was `after`. The lease holder and the build the
/// session speaks follow from it (`be_block_session::Membership`): the build is the first
/// participant's, and the holder, of the participants with edit access that run it, the last
/// claimant, else the earliest joined.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct SessionState {
    pub index: u64,
    pub after: u64,
    pub participants: Vec<Participant>,
}

/// How a connection is in a block's live session.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, closed)]
pub enum MemberKind {
    /// A participant (View or above): in the membership, hearing the order and its relays.
    Participant,
    /// A Join member (projects/be3/guides/blocks/hosted.md): in no membership, hearing only the
    /// host channel and who hosts, and shown to the lease holder alone.
    Join,
}

/// The lease holder of a block's session, and the account it is signed in as: a Join member checks
/// that account's right to host before it speaks to it.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct SessionHost {
    pub client: ClientId,
    pub account: AccountId,
}

/// A Join member came or went: told to the lease holder alone, and to a new holder for every Join
/// member already in the session.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, closed)]
pub enum JoinerChange {
    Joined(JoinedMember),
    Left(ClientId),
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct JoinedMember {
    pub client: ClientId,
    pub account: AccountId,
}

/// A change of who is in a session, which only the server writes.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, closed)]
pub enum MembershipChange {
    /// Joined, running the build `tag`.
    Joined(JoinedParticipant),
    Left,
    /// Its edit access changed while joined: a grant, or a move.
    Access(bool),
    /// It claimed the lease.
    Claimed,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct JoinedParticipant {
    pub tag: Hash,
    pub may_edit: bool,
}

/// A membership entry: the session's `index`-th, about `client`, stamped with the order's last
/// number when written (`after`), so it falls between that submission and the next. Kept in memory
/// only, never in the journal.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct MembershipEntry {
    pub index: u64,
    pub after: u64,
    pub client: ClientId,
    pub change: MembershipChange,
}

/// One submission the session's order numbered: its place (`sequence`), the replica that made it
/// (`origin`, `counter`), the last number that replica had applied (`base`), the last barrier
/// (`floor`): one based below it is passed over, when the server took it by its clock (none for an
/// order a device kept offline), and its payload, sealed with the block's key.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct JournalEntry {
    pub sequence: u64,
    pub origin: u64,
    pub counter: u64,
    pub base: u64,
    pub floor: u64,
    pub received: Option<i64>,
    pub payload: Vec<u8>,
}

/// Where a journal starts: a commit (none for no content), the last sequence number it holds and
/// the session state as of it, sealed with the block's key. `parts` are the objects of the parts
/// the state names (a state too large to carry inline goes by one): the server keeps them while the
/// base names them.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct JournalBase {
    pub commit: Option<CommitId>,
    pub sequence: u64,
    pub state: Vec<u8>,
    pub parts: Vec<Hash>,
}

/// A seal of a block's live session, which a publish carries: the base the journal starts from (on
/// the commit published, where it names none), the build of the block's type that sealed it, and
/// the run of the order it seals: a new one starts each time the session starts over, which reuses
/// sequence numbers, and each time it merges in a head, which no sequence number brings in. The
/// server trims only with a seal of the journal's build and order, of its run or a later one, at or
/// past its base, and in a run only with what holds all the order had numbered as the run started.
/// A trim by the session's holder that names another order starts the journal over without the
/// entries it had.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct JournalSeal {
    pub tag: Hash,
    pub run: be_block_commit::Run,
    pub base: JournalBase,
}

/// A block's session's order since its base, which no commit holds yet, written by the build of the
/// block's type that `tag` names.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Journal {
    pub tag: Hash,
    /// The run of the order that `base` is in: a block with no journal is in `Run::first`.
    pub run: be_block_commit::Run,
    pub base: JournalBase,
    pub entries: Vec<JournalEntry>,
    /// The order was started over without entries numbered since the base's commit, which another
    /// build wrote or which no longer read: every device opening the block is told so until the
    /// next commit.
    pub lost: bool,
}
