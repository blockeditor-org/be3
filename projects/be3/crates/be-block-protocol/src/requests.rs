//! What a client asks (`Query`, `Op`, `Target`), and what the server answers (`Page`, `Done`) and
//! tells it (`Event`).

use be_block_commit::CommitId;
use be_block_graph::{Access, BlockParent};
use be_lib_parts::Hash;
use be_wasm_schema::Schema;

use crate::{
    AccessList, AccountId, AccountName, AccountStorage, Below, BlockId, BlockMute, BlockSummary,
    BoundAgent, BrowserLogin, BrowserLoginState, ChangeCursor, ChangedPage, ClientId,
    ContentTypeId, Contents, CreatedAgent, EntryHash, Error, EscrowKey, HistoryEntry, Hold,
    InvitationPreview, InvitationRow, Journal, JournalSeal, KeyChange, KeyId, KeyPage, KeySet,
    KeyWork, Link, LinkId, LinkKind, Listed, Listing, LogEntry, LogHead, LogKind, LogPage, Logged,
    Member, MemberKind, Message, NewEntry, NotifyMode, ObjectChange, ObjectLength, Organization,
    OrganizationId, OrganizationRole, OwnerOffer, PairingMessage, PublicKey, PublishOutcome,
    PushEndpoint, RecoveryKey, ReferenceChange, Retirement, Revocation, SealedKey, Secret,
    ServerInfo, SessionEvent, SessionHost, SessionState, ShareLink, ShareLinkRow, SigningKey,
    UploadUrl,
};

/// A browser sign-in's step, made as a one-shot call (`POST .../call`) alone; a signed-in
/// connection is refused it.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum DeviceLoginStep {
    /// Starts one.
    Begin,
    /// Where the sign-in begun with this code and secret stands. Polled again sooner than its
    /// interval, it fails with `ErrorCode::SlowDown`, and the interval grows by five seconds (RFC
    /// 8628).
    Poll { code: String, secret: Secret },
    /// Lets go of the sign-in begun with this code and secret, which nobody waits for any more, and
    /// ends the session a poll of it was answered.
    End { code: String, secret: Secret },
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum DeviceLoginAnswer {
    Begun(BrowserLogin),
    Polled(BrowserLoginState),
    Ended,
}

/// What a read asks for, and what it follows with `follow`.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Query {
    /// The summaries of the first of `blocks` (at most `be_block_protocol::MAX_SUMMARIES_ASKED`),
    /// as many as fit in a sixteenth of a frame and at least one, in order: none for a block the
    /// caller may not know of, or that no longer exists. With `contents`, its journals and the
    /// objects of their heads the caller does not hold, those of the commits in `held` left out,
    /// answered as `contents` and needing View on each. A client asks again for the blocks left
    /// out. Followed, without `contents`, it follows `known` of each block it answers,
    /// up to the most a connection follows: past those, a block is as its last read says and the
    /// connection is not told of its changes.
    Blocks {
        blocks: Vec<BlockId>,
        contents: bool,
        held: Vec<CommitId>,
    },
    /// Those of these blocks (at most `be_block_protocol::MAX_SUMMARIES_ASKED`) that are there,
    /// whether or not the caller may know of them: `Self::Blocks` answers none for one it may not
    /// know of and for one that isn't there alike. That an id is taken is no secret, as anyone may
    /// know that a block exists by naming it (`Access::KnowExists`); nothing else of it is said.
    Taken(Vec<BlockId>),
    /// A page of the blocks of a listing, in the order of their ids: from the first, or from the
    /// first id past `after` (a `Listed::next`) as the listing is now. A block that stays in the
    /// listing is on exactly one page; one that joins or leaves between pages has a `changed` past
    /// the first page's `sequence`. Following one of the account's roots
    /// (`Listing::Children(BlockParent::Root)`, `deleted`, `shared`) follows the `roots` topic.
    List {
        listing: Listing,
        after: Option<BlockId>,
    },
    /// What changed in the tree of `entry`, a page at a time from the cursor `after` (first `{
    /// changed: watermark, block: ff..ff }`), at most `limit` blocks of each kind
    /// (projects/be3/guides/blocks/server.md, "Changes since"). `entry` is an entry point of the
    /// caller's (`BlockSummary::entry`). Needs View on `entry`. Followed, the connection hears
    /// `Event::TreeAdvanced` as the tree advances: once, and again only after it read the tree to
    /// its end with `follow`. A page read without counts as read by nobody.
    Tree {
        entry: BlockId,
        after: ChangeCursor,
        limit: u32,
    },
    /// What the block holds for as long as it exists (`Hold::Lasting`), in the order of the hashes:
    /// at most `be_block_protocol::MAX_HOLDS_READ`, those past `after`. Needs View.
    HeldForGood { block: BlockId, after: Option<Hash> },
    /// The block's journal as it stands, without joining its session. Needs View.
    Journal(BlockId),
    /// The block's history (`HistoryPage`), whole or, after the cursor a listing answered
    /// (`since`), what changed of it since: a history listed again as each commit lands costs what
    /// changed, not all of it. Needs View on the block, as either.
    History {
        block: BlockId,
        /// The cursor of the last page read (`HistoryPage::cursor`).
        since: Option<Vec<u8>>,
    },
    /// The block's access log, or with none the organization's, root first, each entry as
    /// `be_block_keys::Step::encode` writes it: a block's, every entry whole to a caller with Edit
    /// or above on the block or a block below it, else a proof path (`be_block_keys::proof_path`)
    /// whole only where it proves the caller's right or a sealer's
    /// (projects/be3/guides/blocks/keys.md, "Who is served what"), and every parent record, needing
    /// View on the block or a block below it; the organization's, whole to an administrator or a
    /// member with Edit or above on any block, else a proof path, empty for the personal
    /// organization. Served whole, a caller that names the entry it holds the log up to (`held`) is
    /// sent only the entries after it, when the log as stored chains from its root to that entry at
    /// that place (`AccessLogPage::from`).
    Log {
        /// The block, or with none the organization.
        log: Option<BlockId>,
        held: Option<HeldEntry>,
    },
    /// A page of a block's signed log: at most `limit` entries (and
    /// `be_server::log::MAX_PAGE_ENTRIES`, and what fits half a frame) from `from`, with the hashes
    /// that tie them to the log's head, and with `known`, a head size the caller holds, those that
    /// show the head extends it. Needs View. Followed, the connection hears `Event::Appended` as
    /// entries are appended, and `Event::Redacted` as one is redacted.
    BlockLog {
        block: BlockId,
        from: u64,
        limit: u32,
        known: Option<u64>,
        /// With a count of the log's redactions the caller holds (`LogPage::redactions`), the
        /// places of those redacted since, so a device that missed `Event::Redacted` catches up in
        /// this read.
        redactions_after: Option<u64>,
    },
    /// For each block's log asked of, the places of the entries redacted after the count the caller
    /// holds, as `Self::BlockLog` names them with `redactions_after`: one read catches a device up
    /// with many logs. A block the caller may not view is left out.
    LogRedactions(Vec<LogRedactionsQuery>),
    /// Who may do what to a block, for its managers.
    Access(BlockId),
    /// The accounts that may view a block, and its author, each with the name it gave the server,
    /// for anyone who may view it: what an editor names a block's members by when they are not the
    /// caller's contacts (be-host's `BlockSubject::members`). Nothing else of them: no email, role
    /// or grant, which only `Self::Access` tells, a manager.
    Names(BlockId),
    /// The blocks offered to the caller in the organization (an owner record naming it,
    /// `Op::AppendLog(LogRecord::Owner)`), not yet accepted or withdrawn, each with who offered it.
    OwnerOffers,
    /// One page of the keys of `blocks`, or of every key the caller holds with none: the keys after
    /// `after` in the order of their ids, as many as fit in half a frame with the wraps of each,
    /// and at least one. Followed, the connection hears `Topic::Keys` when keys it may open are
    /// stored through another connection.
    Keys {
        blocks: Option<Vec<BlockId>>,
        after: Option<KeyId>,
    },
    /// The organization's key work for the caller (`KeyWork`). Followed, the connection hears
    /// `KeyWork` as it may have changed.
    KeyWork,
    /// The grants named in their blocks' logs that removing `account` would revoke: as a member
    /// (`Op::AppendLog(LogRecord::Member)`, `Op::DeleteAgent`), or with `contact`, as the caller's
    /// contact (`Op::RemoveContact`: each one's grants on blocks the other manages). The caller
    /// signs each revocation and sends them with the removal.
    Revocations { account: AccountId, contact: bool },
    /// What `entry`, the caller's next entry of the `kind` log of `log` (for an organization's own
    /// log, the organization), must commit to (`be_block_keys::Below`): for each account it lowers
    /// or whose key it retires, each block whose log holds a record they signed on this log's
    /// authority, with that log's head now. Empty for an entry that lowers and retires no one with
    /// such a record. Needs to know of the block, for a block's log, and `entry` signed by the
    /// caller and following the log at its head, as an append would check it but for what it
    /// commits to. Reserves the lowering: until it lands, or for `be_server::access::RESERVATION`,
    /// a record an account it lowers signs below on this log's authority is refused.
    Below {
        kind: LogKind,
        log: BlockId,
        entry: Vec<u8>,
    },
    /// The account's recovery key, what is sealed to it and the logs it signed in. The account's
    /// own. What it keeps for itself (its contacts' records, link codes, what it pins per
    /// organization) is in its block in the personal organization (`be_block::account_block`),
    /// whose key is sealed to it.
    RecoveryKey,
    /// The signing keys of those of `accounts` that are the caller, its contacts or members of the
    /// organization (in the personal organization, every account), leaving out any other and any
    /// account with none.
    SigningKeys(Vec<AccountId>),
    /// The organization's members: every one, to an administrator; to anyone else, the agents it
    /// made.
    Members,
    /// The account's organizations, with its role and each one's escrow chain. The account's own.
    Organizations,
    /// The organization's invitations, outstanding and ended, newest first, for its administrators.
    /// Ended ones are kept for a while, then go.
    Invitations,
    /// The account's storage usage and quota. The account's own; followed, the connection hears
    /// `Topic::Storage` as the bytes it pays for change.
    Storage,
    /// The account's mailbox, oldest first: the server's notices, its accepted links' cards, its
    /// contacts' key changes, and its records of contacts made or removed, each kept until a device
    /// deletes it. The account's own; followed, the connection hears `Topic::Mailbox` when a
    /// message arrives or is deleted through another connection.
    Mailbox,
    /// A link not yet accepted; an invitation only while it is neither expired nor revoked, and not
    /// for an account already a member. Reading an invitation marks it opened. The account's own.
    Link(LinkId),
    /// An invitation as anyone holding its link reads it before signing in: the one query a
    /// one-shot call makes, rate-limited per address, and refused a signed-in connection (which
    /// reads `link`). Marks it opened while it waits. Any other link reads as no link.
    Invitation(LinkId),
    /// A presigned S3 GET for each object the caller may read, in order, and none for the rest. At
    /// most `be_block_protocol::MAX_OBJECT_URLS` hashes a read.
    ///
    /// The objects `Query::DownloadUrls` asks for. With `holder`, only those that block holds (by a
    /// commit or `Op::HoldObjects`) are answered, and only if the caller may read it: a reader that
    /// wants a part only as one block's asks so, and fetches nothing of another's.
    DownloadUrls {
        objects: Vec<Hash>,
        holder: Option<BlockId>,
    },
    /// The server's own account, push key, whether it offers FCM, and its clock. Of no
    /// organization.
    ServerInfo,
    /// Every block in the organization the account muted (its mode set to other than `all`, which
    /// every other block is). The server reads them to leave muted blocks out of pushes. Followed,
    /// the connection hears `Topic::Mutes` when they changed through another connection.
    Mutes,
    /// Joins a block's live session, running the build `tag` of its type: always followed, so its
    /// entries arrive as `Event::Session` until `unfollow` leaves it. Joining a session the
    /// connection is in leaves it and joins again.
    Session { block: BlockId, tag: Hash },
    /// A share link, by the id its code derives, as an account about to open it reads it: refused
    /// once revoked, or to an account it does not admit, or where the organization's policy no
    /// longer allows it. The account's own: the read names no organization.
    ShareLink(LinkId),
    /// The share links open on a block, for its managers.
    ShareLinks(BlockId),
}

/// The entry a caller holds an access log up to: its place, root 0, and its hash.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct HeldEntry {
    pub place: u64,
    pub hash: EntryHash,
    /// The hash of the log's root as held: a log whose stored root is another is sent from its
    /// root, for the reader to refuse.
    pub root: EntryHash,
}

/// An access log as served: its entries from place `from`, which is one past the held entry when
/// only those after it are sent, else 0.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct AccessLogPage {
    pub from: u64,
    pub entries: Vec<Vec<u8>>,
}

/// A block's history as read: `whole`, every entry of it, newest first; else what changed since the
/// cursor asked after, the entries added and the commits removed (one added and removed since is
/// only among those removed). `cursor` is opaque, asked after next: a cursor the server no longer
/// keeps the changes after (it keeps a block's last few hundred), or one of another server, of the
/// database before a restore, or of the block before it was forgotten and made again, is answered
/// whole. `head` is the block's head as read, which every entry's `head` marks.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct HistoryPage {
    pub cursor: Vec<u8>,
    pub whole: bool,
    pub entries: Vec<HistoryEntry>,
    pub removed: Vec<CommitId>,
    pub head: Option<CommitId>,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct LogRedactionsQuery {
    pub block: BlockId,
    pub after: u64,
}

/// A log's redactions after the count asked: how many there are now, and the places of those after
/// it, in the order they were.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct LogRedactions {
    pub block: BlockId,
    pub redactions: u64,
    pub redacted: Vec<u64>,
}

/// A read's answer: the case its query asks for.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Page {
    Summaries(Vec<Option<BlockSummary>>),
    Taken(Vec<BlockId>),
    Contents(Contents),
    Listed(Listed),
    Tree(ChangedPage),
    HeldForGood(Vec<Hash>),
    Journal(Option<Journal>),
    History(HistoryPage),
    Log(AccessLogPage),
    BlockLog(LogPage),
    LogRedactions(Vec<LogRedactions>),
    Access(AccessList),
    Names(Vec<AccountName>),
    OwnerOffers(Vec<OwnerOffer>),
    Keys(KeyPage),
    KeyWork(KeyWork),
    Revocations(Vec<Revocation>),
    Below(Vec<Below>),
    RecoveryKey(RecoveryKey),
    SigningKeys(Vec<SigningKey>),
    Members(Vec<Member>),
    Organizations(Vec<Organization>),
    Invitations(Vec<InvitationRow>),
    Storage(AccountStorage),
    Mailbox(Vec<Message>),
    Link(Link),
    Invitation(InvitationPreview),
    ShareLink(ShareLink),
    ShareLinks(Vec<ShareLinkRow>),
    DownloadUrls(Vec<Option<String>>),
    ServerInfo(ServerInfo),
    Mutes(Vec<BlockMute>),
    Session(JoinedSession),
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct JoinedSession {
    /// This connection, as the session's participants name it.
    pub client: ClientId,
    /// Empty to a Join member (`MemberKind::Join`), which hears only the host channel and whether a
    /// host is online.
    pub state: SessionState,
    /// The block's journal as of joining; what the order numbers after reaches this connection as
    /// `sequenced`.
    pub journal: Option<Journal>,
    /// Whether this account may edit the block as it joined: the server's word, which a device
    /// trusts over a listing it holds.
    pub may_edit: bool,
    /// How the connection joined: as a participant (View or above), or as a Join member.
    pub joined_as: MemberKind,
    /// Who holds the lease as of joining: told again as `SessionEvent::Host` whenever it changes.
    pub host: Option<SessionHost>,
    /// The index of the session's membership `host` is as of: a `SessionEvent::Host` no newer was
    /// sent before the join.
    pub host_as_of: u64,
}

/// What a connection follows: a read with `follow` starts it, and `unfollow` stops it.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, closed)]
pub enum Topic {
    Tree(BlockId),
    /// A block the caller knows of without following a tree that holds it (one it knows exists only
    /// through a reference, which names no entry point): `Event::TopicChanged` tells it the block,
    /// or a block below it, changed, and it reads the block's summary again, with `follow`: until
    /// it does, it is told nothing more of the block, whatever else it reads.
    Known(BlockId),
    Session(BlockId),
    BlockLog(BlockId),
    Keys,
    KeyWork,
    Roots,
    Storage,
    Mailbox,
    Mutes,
}

/// One change a `write` makes. A write's ops apply in order, in one transaction: one refused
/// refuses the write, and none of it is kept.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Op {
    /// Makes a block. Its data key `key` is a key row the same write stores
    /// (`Op::PutKeys(PutKeys::Rows)` after it), checked at the write's end.
    CreateBlock {
        block: BlockId,
        content_type: ContentTypeId,
        parent: BlockParent,
        metadata: Vec<u8>,
        references: Vec<BlockId>,
        key: KeyId,
        /// Readable by its author alone, for its whole life: a scope root whose key is sealed only
        /// to the author and never escrowed, which no one else may open, move or grant,
        /// administrators included.
        owner_only: bool,
        /// The root of the block's access log (`be_block_keys::Entry::root`), signed by the caller
        /// with its current keys.
        root: Vec<u8>,
        /// The log's next entry, the caller's parent record placing the block at `parent`
        /// (`be_block_keys::Record::Parent`), naming the root of the parent's log
        /// (projects/be3/guides/blocks/keys.md, "Parent records").
        placement: Vec<u8>,
    },
    /// Moves the head to `commit` if it is `expected`, or with no commit sets the metadata and the
    /// references alone while the head is `expected`, which stays the head, answered as `block`;
    /// either is `PublishOutcome::Rejected` with the head when it is not `expected`. `references`
    /// is a change from what `expected` holds (with none, the whole list), so a commit that changes
    /// little sends little. With `journal`, a seal of the block's live session, which needs a
    /// commit: its base names `commit`, or a seal that one merges, and the journal starts from it
    /// only if this publish moves the head, which every participant hears as
    /// `SessionEvent::Sealed`. A trim with no new commit
    /// (a commit that is `expected` and the head) needs the caller to be in the session and its
    /// lease holder at the order's tip.
    Publish {
        block: BlockId,
        expected: Option<CommitId>,
        commit: Option<NewCommit>,
        references: ReferenceChange,
        metadata: Vec<u8>,
        journal: Option<JournalSeal>,
    },
    /// Moves a block by `placement`: the caller's parent record placing it at `parent`, the next
    /// entry of its access log (projects/be3/guides/blocks/keys.md, "Parent records"). A move into
    /// another scope carries the keys it needs under its new parent in a
    /// `Op::PutKeys(PutKeys::Rows)` of the same write: at the write's end every key the move took
    /// into the new scope (the moved block's, or its own scope key's, and each one's below it the
    /// caller may view) opens from the new scope's key.
    Move {
        block: BlockId,
        parent: BlockParent,
        placement: Vec<u8>,
    },
    /// Appends a signed record to an access log once the server checks it there
    /// (projects/be3/guides/blocks/keys.md).
    AppendLog(LogRecord),
    /// Appends entries to a block's signed log, in order, each numbered and stamped by the server,
    /// answered as `Logged` with where each went. An entry whose id the log holds is answered where
    /// it went before. Needs Edit. Charged to the block's payer; at most
    /// `be_server::log::MAX_ENTRIES_PER_APPEND` entries, and
    /// `be_server::log::MAX_ENTRIES_PER_MINUTE` a minute from one account.
    Append {
        block: BlockId,
        entries: Vec<NewEntry>,
    },
    /// Drops an entry's payload, keeping its hash, so the tree still verifies and the log still
    /// shows the entry and who wrote it. By the entry's author, or with Manage on the block.
    /// Redacting one redacted is no refusal.
    Redact {
        block: BlockId,
        seq: u64,
    },
    /// Deletes an agent: by the account that made it (a block's agent, only while it manages the
    /// block), or by an administrator. It goes with what it was granted and what was sealed to it.
    /// In a company organization, `signed` is the member record (be_block_keys::Member) signing it
    /// out, needed when its log names it; `revocations` are the signed revocations of its grants
    /// that blocks' logs name (`revocations`), each needed. Not an `Self::AppendLog`: the personal
    /// organization has no log. A person is removed by `Op::AppendLog(LogRecord::Member)`.
    DeleteAgent {
        account: AccountId,
        signed: Option<Vec<u8>>,
        revocations: Vec<Vec<u8>>,
    },
    PutKeys(PutKeys),
    /// Keeps stored objects alive for `block`. Holding one again extends it, and a lasting hold
    /// outlasts any other.
    HoldObjects {
        block: BlockId,
        objects: Vec<Hash>,
        hold: Hold,
    },
    /// A URL to upload each of the objects to, in order, and none for one the caller holds already
    /// (it uploaded it, or may read it): room is reserved only for the rest, charged to the
    /// uploader until a block takes them. An object counts as stored only once its bytes arrived.
    /// An object with no length the caller does not hold refuses the op with
    /// `ErrorCode::ObjectNotFound`, alike whether or not anyone stored it. At most
    /// `be_block_protocol::MAX_OBJECT_URLS` objects an op.
    ReserveUploads(Vec<ObjectLength>),
    /// Makes company organization `id`, chosen by the caller, with the caller as its administrator.
    /// `root` is the root of its access log (`be_block_keys::Entry::root`), signed by the caller
    /// with its current keys; `pinned` is what the caller pins for it, sealed to itself, left in
    /// its mailbox (`Letter::Pinned`) for a device to keep in the account's block. The account's
    /// own.
    CreateOrganization {
        id: OrganizationId,
        name: String,
        root: Vec<u8>,
        pinned: Vec<u8>,
    },
    /// Makes the agent account `account` in the organization (the id derived from the caller and
    /// the agent's keys, be_block_keys::agent_account), with the recovery key `recovery` and the
    /// signing key `signing` derived with it, its record of the caller as a contact (`contact`,
    /// left in its mailbox as `Letter::Contact`), the caller's record of it (`record`, left in the
    /// caller's), and what it pins for the organization sealed for it (`escrow`, left in its
    /// mailbox as `Letter::Pinned`). With `bound_to`, which needs Manage on that block, the agent
    /// is granted Edit on it by the signed grant and reaches nothing else.
    CreateAgent {
        account: AccountId,
        name: String,
        recovery: PublicKey,
        signing: PublicKey,
        contact: Vec<u8>,
        record: Vec<u8>,
        escrow: Vec<u8>,
        bound_to: Option<BoundAgent>,
        /// In a company organization, the member record signing the agent in, by the caller, its
        /// maker.
        member: Option<Vec<u8>>,
    },
    /// A new token for an agent the caller made in the organization; every older one stops signing
    /// it in, and its connections close.
    RotateAgentToken(AccountId),
    /// Makes a link: `card` is sealed with the code, which the caller keeps in its block
    /// (projects/be3/guides/blocks/keys.md, "Contacts"). A contact link any account makes, as its
    /// own; an invitation needs an administrator of the organization the write names, which has a
    /// bounded number outstanding, and `signed`, the invitation record (be_block_keys::Invitation)
    /// the caller signed opening it in the organization's log, naming the key the code derives.
    CreateLink {
        link: LinkId,
        card: Vec<u8>,
        kind: LinkKind,
        signed: Option<Vec<u8>>,
    },
    /// Accepts a link, leaving the caller's `card` in its owner's mailbox (`Letter::Accepted`) and
    /// its record of the owner, sealed to itself, in its own (`contact`, as `Letter::Contact`).
    /// `key` is, for an invitation, what it pins for the organization sealed to itself, left in
    /// its mailbox (`Letter::Pinned`); otherwise empty. An invitation also takes `member`, the member record
    /// signing the caller in with the keys the server holds for it, signed with the key the code
    /// derives after the head of the organization's log (`Link::head`;
    /// be_block_keys::Entry::accepted), which the server appends. The account's own.
    AcceptLink {
        link: LinkId,
        card: Vec<u8>,
        contact: Vec<u8>,
        key: Vec<u8>,
        member: Option<Vec<u8>>,
    },
    /// Ends a link: revokes one outstanding, or finishes one accepted. A contact link goes; an
    /// invitation's row stays in its organization's list. The caller's own, or with an
    /// organization, an invitation into it, which the caller administers. Revoking an invitation
    /// takes `signed`, the invitation record ending it, signed by an administrator; an inviter who
    /// no longer administers revokes theirs without, since the log ended it with their role.
    DeleteLink {
        link: LinkId,
        signed: Option<Vec<u8>>,
    },
    /// Makes a share link on `block`, which needs Manage there and a policy that admits whom it
    /// admits (projects/be3/guides/blocks/keys.md, "Share links"): `signed` is the share link
    /// record (be_block_keys::ShareLink) opening it in the block's log, naming the key its code
    /// derives; `sealed`, what it hands its opener, sealed with the code.
    CreateShareLink {
        link: LinkId,
        block: BlockId,
        sealed: Vec<u8>,
        signed: Vec<u8>,
    },
    /// Opens a share link: `signed` is the record (be_block_keys::Opened) granting the caller the
    /// link's level, signed with the key the code derives after the head `Query::ShareLink` named,
    /// which the server appends; `sealed` is the block's scope key `key` sealed by the caller to
    /// itself. A caller from outside the organization joins it as a guest. The account's own.
    OpenShareLink {
        link: LinkId,
        signed: Vec<u8>,
        /// The block's scope key the link carries, and its seal by the caller to itself; none for a
        /// Join link, which carries no key.
        key: Option<KeyId>,
        sealed: Vec<u8>,
    },
    /// Revokes a share link, by a manager of its block: `signed` is the share link record closing
    /// it. Every grant made through it falls, and a guest with none left leaves the organization.
    RevokeShareLink {
        link: LinkId,
        signed: Vec<u8>,
    },
    /// Removes a contact, revoking each one's grants on blocks the other manages, and leaving each
    /// a `Letter::Removed` from the other. `revocations` are the signed revocations of those grants
    /// in the organization the write names (`revocations` with `contact`), each needed; those in
    /// other organizations wait in key work's unsigned revocations.
    RemoveContact {
        account: AccountId,
        revocations: Vec<Vec<u8>>,
    },
    /// Moves the account to a new recovery key and the signing key derived with it, with everything
    /// sealed to the old one sealed again (but `unopened`, `RecoveryKeyPart`), a key change for each contact, left in its mailbox
    /// (`Letter::KeyChange`), and an entry retiring the old keys in every access log the account
    /// signed in (`be_block_keys::Entry::retirement`). The account's own; a write naming the
    /// personal organization carries beside it the new key epoch of the account's block
    /// (`be_block::account_block`), sealed to the new key alone, as a `PutKeys::Rotate`. Refused
    /// to an agent, whose maker makes it again instead.
    SetRecoveryKey {
        public: PublicKey,
        signing: PublicKey,
        sealed: Vec<SealedKey>,
        unopened: Vec<SealedKey>,
        changes: Vec<KeyChange>,
        retirements: Vec<Retirement>,
    },
    /// Holds part of what an `Op::SetRecoveryKey` to the same keys carries (the keys sealed again
    /// and the retirements), for an account whose move is more than one frame holds: that write
    /// takes the parts staged for its keys beside its own, checks them all as one, and drops them.
    /// Parts for other keys go; a part names only keys sealed to the account and logs it signed in,
    /// and staging one again replaces it. The account's own; refused to an agent.
    StageRecoveryKey(RecoveryKeyPart),
    /// Publishes the account's name card (`be_block_keys::NameCard`, signed with its signing key),
    /// which `Query::SigningKeys` serves its contacts. The server refuses one that does not name
    /// the caller or that its current signing key did not sign, and keeps it only when it is dated
    /// after the one it holds; an older one is taken and ignored. A new recovery key drops it. The
    /// account's own.
    PublishName(Vec<u8>),
    /// Registers or forgets this device's push endpoint for the account in the organization. An
    /// account keeps at most `limits::MAX_PUSH_ENDPOINTS` per organization, the oldest going first.
    SetPushEndpoint(PushEndpointChange),
    /// Sets how the account is notified about a block it may view; `all` unmutes it. Told to the
    /// account's other connections as `mutes`.
    SetMute {
        block: BlockId,
        mode: NotifyMode,
    },
    /// Deletes a message from the account's mailbox, for every device. A notice is refused in its
    /// first `NOTICE_HOLD` (a week), since whoever it warns about may hold a session too; a device
    /// hides it for itself meanwhile. One already gone is no refusal. The account's own.
    DeleteMessage(u64),
    /// Ends the session the connection's token named and signs it out. With a push address, the
    /// device's push endpoint, the account forgets that endpoint in every organization too, as the
    /// device stops taking its pushes. The account's own, and alone in its write.
    RevokeToken(Option<String>),
}

/// The commit a publish moves the head to.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct NewCommit {
    pub id: CommitId,
    pub parents: Vec<CommitId>,
    /// A change from what `expected` holds, or, when `whole`, from nothing.
    pub held: ObjectChange,
    /// Whether `held` and the publish's references are all the commit holds and lists, told from
    /// nothing: whatever `expected` holds and lists besides them goes. Only where that head cannot
    /// be read to tell a change from. A commit on no head is told so without it.
    pub whole: bool,
    pub time: i64,
    pub pinned: bool,
    pub objects: Vec<Vec<u8>>,
    /// The head of the block's signed log this commit was made on, which the server refuses unless
    /// it is a head the log had: a prefix of the log as it is.
    pub log_through: Option<LogHead>,
}

/// A signed record for an access log, by the kind of log entry it is.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum LogRecord {
    /// Sets `account`'s access to `block`. `signed` is the signed grant (be_block_keys::Grant)
    /// appended to the block's access log: needed for any access above none, and to revoke a grant
    /// the log names. Grants to anyone inside and to the server's own account are standing
    /// exceptions that no device seals to by grant, and take none.
    Grant {
        block: BlockId,
        account: AccountId,
        access: Access,
        signed: Option<Vec<u8>>,
    },
    /// Sets a member's role, by an administrator. Making or unmaking an administrator of a company
    /// organization takes `signed`, the administrator record (be_block_keys::Administrator) the
    /// caller signed, appended to the organization's log.
    Role {
        account: AccountId,
        role: OrganizationRole,
        signed: Option<Vec<u8>>,
    },
    /// A member record (be_block_keys::Member): signing in an agent, by its maker; signing out an
    /// agent the server removed on its own, by its maker; or removing a person, by an
    /// administrator, with the signed revocations of their grants that blocks' logs name
    /// (`revocations`), each needed. A person is signed in only by accepting an invitation
    /// (`Op::AcceptLink`), and an agent removed by `Op::DeleteAgent`.
    Member {
        signed: Vec<u8>,
        revocations: Vec<Vec<u8>>,
    },
    /// Bars `account` from joining the block's host (projects/be3/guides/blocks/hosted.md,
    /// "Hosting"): `signed` is the ban record (be_block_keys::Ban) the caller signed, appended to
    /// the block's access log. Needs Edit. Until a grant to it lifts the ban, the server refuses
    /// the account joining the block's session, and takes it out of one it is in, unless it holds
    /// Edit: a ban binds no editor, as a Join member or a viewer.
    Ban {
        block: BlockId,
        account: AccountId,
        signed: Vec<u8>,
    },
    /// An owner record (be_block_keys::Owner) for `block`, appended to its access log: its owner
    /// offering it to another member, a contact of theirs, or withdrawing the offer by naming
    /// itself; or the member it was offered to accepting it, naming itself with the keys the offer
    /// named, whereupon its ownership moves to them (projects/be3/guides/blocks/keys.md, "Owner
    /// records").
    Owner { block: BlockId, signed: Vec<u8> },
}

/// Keys stored in the organization, by what storing them means.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum PutKeys {
    /// Stores rows, and tells `keys` to every other connection of an account a key in them is
    /// sealed to or that may view a block they are of.
    Rows(KeySet),
    /// Gives every block below `roots` a new key, whole or not at all: needs Edit on each root.
    Rotate { roots: Vec<BlockId>, keys: KeySet },
    /// Adds the next epoch of the escrow chain, by an administrator.
    Escrow { escrow: EscrowKey, keys: KeySet },
    /// Seals keys sealed to the account again, to its current recovery key: each names its
    /// organization, and as its sender either the account the row already names (a contact's key
    /// stays the contact's) or the account itself. One the server no longer holds is skipped, and
    /// so is every one when `to`, the key they are sealed to, is not the account's now: another
    /// device took a new phrase meanwhile.
    Reseal { to: PublicKey, keys: Vec<SealedKey> },
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct RecoveryKeyPart {
    pub public: PublicKey,
    pub signing: PublicKey,
    pub sealed: Vec<SealedKey>,
    /// Seals the account made itself that its phrase does not open, as the device read them: each
    /// stays as it is, and answers for its key only while the server still holds that seal.
    pub unopened: Vec<SealedKey>,
    pub retirements: Vec<Retirement>,
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum PushEndpointChange {
    /// Registers the endpoint, replacing one with the same address.
    Register(PushEndpoint),
    /// Forgets the endpoint at this address, as the device stops taking pushes.
    Forget(String),
}

/// What an op made, in the order of a write's ops.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Done {
    /// The op answers nothing.
    Nothing,
    /// `Op::CreateBlock`, and `Op::Publish` with no commit: the block as it is now.
    Block(BlockSummary),
    Published(PublishOutcome),
    Uploads(Vec<Option<UploadUrl>>),
    Organization(Organization),
    Agent(CreatedAgent),
    /// `Op::RotateAgentToken`: the agent's new token.
    Token(Secret),
    /// `Op::Append`: where each entry went, in order.
    Logged(Vec<Logged>),
}

/// Why a write was refused: the index of the op refused, and why. None of the write is kept.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct WriteError {
    pub index: u32,
    pub error: Error,
}

/// Where a send goes. A send is answered once it was handed on.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Target {
    /// To a block's live session, which the connection is in.
    Session { block: BlockId, kind: SessionSend },
    /// To one of the account's other connections, or to all of them with none, as `paired`. Fails
    /// when the one named is no longer connected. Of no organization.
    Devices(Option<ClientId>),
    /// Pushes the payload, a notification sealed under the block's data key (at most
    /// `be_block_protocol::MAX_NOTIFICATION_BYTES`), to every member who may view `block` and has
    /// no connection to the organization, but the caller, skipping those whose mode is `off`, and
    /// those whose mode is `mentions` unless `mentions` names them. Each push names the caller's
    /// account (`PushMessage::sender`), which the server vouches for. At most
    /// `limits::MAX_NOTIFICATIONS_PER_MINUTE` a minute from one account and
    /// `limits::MAX_NOTIFICATIONS_PER_BLOCK` about one block. Answered once the pushes are queued;
    /// a push service's refusal is never the caller's. `keys` name what it tells (log entries'
    /// announcements as `be_block_protocol::told_key` digests, at most
    /// `be_block_protocol::MAX_TOLD_KEYS`): one whose keys were all told about this block from this
    /// account before is answered without a push, so a device that never heard the answer may send
    /// it again. Without keys, every send pushes. Needs Edit on the block.
    Push {
        block: BlockId,
        mentions: Vec<AccountId>,
        keys: Vec<Hash>,
    },
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, closed)]
pub enum SessionSend {
    /// Hands the order a submission, the payload: the server numbers it, keeps it in the block's
    /// journal and sends it to every participant as `sequenced`, then answers. A submission whose
    /// id the journal holds already is answered and not numbered again. Refused to a viewer, and to
    /// a connection whose build is not the session's, or not the journal's while it holds entries.
    Ordered(Submission),
    /// Relays the payload, sealed (presence, a channel's), to one participant, or to every other
    /// one with none. Any participant may.
    Ephemeral(Option<ClientId>),
    /// Claims the lease, with an empty payload: the server writes a claim into the session's order,
    /// and the caller holds the lease from it while it stays with edit access. Refused to a viewer.
    Claim,
    /// A message on the host channel (projects/be3/guides/blocks/hosted.md), sealed end to end:
    /// from the lease holder, to the member it names (a Join member or a participant); from any
    /// other member, naming none, to the lease holder. Refused otherwise, and to a member that
    /// sends more than `limits::HOST_MESSAGES_PER_SECOND` a second over a burst of
    /// `limits::HOST_MESSAGE_BURST`; the one send a Join member may make. Heard as
    /// `SessionEvent::Hosted`.
    Host(Option<ClientId>),
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct Submission {
    pub origin: u64,
    pub counter: u64,
    pub base: u64,
    pub barrier: bool,
}

/// What `events` tells.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Event {
    /// A tree the connection follows advanced: its changes up to `sequence` are there to read with
    /// `tree`. Only the latest is sent, and none again for the entry until the connection reads its
    /// changes to their end, so a burst of changes is one event.
    TreeAdvanced {
        organization: OrganizationId,
        entry: BlockId,
        sequence: u64,
    },
    /// Something happened in a session the connection is in.
    Session {
        organization: OrganizationId,
        block: BlockId,
        event: SessionEvent,
    },
    /// A topic the connection follows changed: it reads it again.
    TopicChanged {
        organization: Option<OrganizationId>,
        topic: Topic,
    },
    /// Another connection of the account sent this one a message (`Target::Devices`).
    Paired(PairingMessage),
    /// Entries were appended to a block's log the connection follows.
    Appended(Appended),
    /// An entry of a block's log the connection follows was redacted, by its author or a manager:
    /// its payload is gone, and a follower drops what it kept of it.
    Redacted(Redacted),
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct Redacted {
    pub organization: OrganizationId,
    pub block: BlockId,
    pub seq: u64,
}

/// One append's entries, from `previous` (the log's size before them) to `head`: `proof` ties them
/// to `head`, and `consistency` shows `head` extends the head of size `previous`. A follower that
/// holds that head takes them as they are; one that holds an older one reads what it missed with
/// `Query::BlockLog`.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Appended {
    pub organization: OrganizationId,
    pub block: BlockId,
    pub previous: u64,
    pub head: LogHead,
    pub entries: Vec<LogEntry>,
    pub proof: Vec<Hash>,
    pub consistency: Vec<Hash>,
}
