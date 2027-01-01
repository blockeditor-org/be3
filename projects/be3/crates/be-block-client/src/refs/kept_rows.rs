//! The forms the refs database's other rows are kept in where they hold what the server's protocol
//! says: types of its own, as the outbox has (`kept_ops`), since the protocol's change with the
//! server and a local account has no server to say it again. Written again whole from what the
//! protocol's type holds, one has no place for a field a newer build gave it, so each it gains is
//! critical: an older build then does not read the row (`Table::unread`).
//!
//! A row's value is a struct, so that it can say more later. Not that of a table which is not frozen
//! (projects/be3/guides/frozen_formats.md), and not where the row says all there is by its key
//! (`Table::Dropped`, `Table::Objects`, `Table::ForGood`, `Table::Older`) or names a commit
//! (`Table::Head`, `Table::Remote`, `Table::Held`): what more is to be said of a head is a table of its own.

use std::collections::BTreeSet;

use be_block_commit::CommitId;
use be_block_graph::{Access, BlockParent, Unplaced};
use be_block_protocol::{
    BlockSummary, EscrowKey, LogEntry, Organization, OrganizationKind, OrganizationRole,
    ServerAccount, WrappedKey,
};
use be_lib_parts::Hash;
use be_wasm_schema::Unknown;
use uuid::Uuid;

use super::kept_ops::KeptWrap;
use super::{KnownSigner, ListedBlock, SentLowering};
use crate::contacts::OwnContact;
use crate::peer::former::FormerAccount;

#[derive(Clone, Copy, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, grows, mirrors = OrganizationRole)]
pub(super) enum KeptRole {
    Administrator,
    Editor,
    Guest,
}

#[derive(Clone, Copy, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, grows, mirrors = OrganizationKind)]
pub(super) enum KeptOrganizationKind {
    Company,
    Personal,
}

/// The server's own account.
#[derive(Clone, Copy, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical, mirrors = ServerAccount)]
pub(super) struct KeptServer {
    account: Uuid,
    public: [u8; 32],
}

/// An organization the account is a member of (`Table::Workspaces`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, grows, gains_critical, mirrors = Organization)]
pub(super) struct KeptOrganization {
    id: Uuid,
    name: String,
    #[schema(with = KeptOrganizationKind)]
    kind: OrganizationKind,
    #[schema(with = KeptRole)]
    role: OrganizationRole,
    escrows: Vec<EscrowKey>,
}

/// An entry of a block's signed log (`Table::LogEntry`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical, mirrors = LogEntry)]
pub(super) struct KeptEntry {
    seq: u64,
    id: Uuid,
    author: Uuid,
    arrival: i64,
    payload_hash: Hash,
    signature: Vec<u8>,
    payload: Option<Vec<u8>>,
}

/// What this account knows of a block (`Table::Summary`).
///
/// What a newer build adds to it is passed over by an older one, and gone once that writes the
/// summary again: kept beside what the server has said since, it would be of an earlier state of
/// the block. A build that finds a field missing has it asked for again. One that a local account
/// could not do without is critical.
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, drops_unknown = "what a server says of the block next replaces it whole", grows, mirrors = BlockSummary)]
pub(super) struct KeptSummary {
    id: Uuid,
    content_type: Uuid,
    access: Access,
    author: Option<Uuid>,
    parent: Option<BlockParent>,
    head: Option<CommitId>,
    metadata: Vec<u8>,
    version: Option<u64>,
    key: Option<Uuid>,
    scope: Option<Uuid>,
    changed: u64,
    entry: Option<Uuid>,
    held: bool,
    unplaced: Option<Unplaced>,
    opens_inside: bool,
    sets_access: bool,
    size: u64,
    tree_size: u64,
    owner_only: bool,
}

/// The organizations an account is a member of (`Table::Workspaces`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, grows, gains_critical)]
pub(super) struct KeptWorkspaces {
    #[schema(with = Vec<KeptOrganization>)]
    pub(super) organizations: Vec<Organization>,
}

/// A key sealed under another, and which of them this device got it as (`Table::Wrap`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, grows, gains_critical)]
pub(super) struct KeptWrapped {
    pub(super) sequence: u64,
    #[schema(with = KeptWrap)]
    pub(super) wrap: WrappedKey,
}

/// The commit in the place of one that was sealed again (`Table::Replaced`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub(super) struct KeptReplacement {
    pub(super) by: CommitId,
}

/// How many redactions of a block's log this device caught up with (`Table::LogRedactions`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub(super) struct KeptRedactions {
    pub(super) seen: u64,
}

/// The keys minted with a block that no server took (`Table::Unmade`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub(super) struct KeptUnmade {
    pub(super) keys: Vec<Uuid>,
}

/// The lowerings this device appended to a log that no log it checked holds yet
/// (`Table::Awaited`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub(super) struct KeptAwaited {
    pub(super) entries: BTreeSet<[u8; 32]>,
}

/// The lowerings sent to a log whose answer never came (`Table::Unsure`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub(super) struct KeptUnsure {
    pub(super) sent: Vec<SentLowering>,
}

/// The contacts this account verified, by account (`Table::Contacts`).
#[derive(Clone, Debug, Default, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen)]
pub(super) struct KeptContacts {
    pub(super) contacts: Vec<(Uuid, OwnContact)>,
    /// The accounts whose files came to this one, as the account's block names them.
    pub(super) former: Vec<(Uuid, FormerAccount)>,
    #[schema(unknown)]
    pub(super) rest: Unknown,
}

/// The keys an account signs with as this device knows them, oldest first (`Table::Signers`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub(super) struct KeptSigners {
    pub(super) known: Vec<KnownSigner>,
}

/// A block the search indexer let go, with what a catch-up listed of it (`Table::LetGo`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub(super) struct KeptLetGo {
    pub(super) listed: Option<ListedBlock>,
}
