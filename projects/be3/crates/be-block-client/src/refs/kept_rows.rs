//! The forms the refs database's other rows are kept in where they hold what the server's protocol
//! says: types of its own, as the outbox has (`kept_ops`), since the protocol's change with the
//! server and a local account has no server to say it again. Written again whole from what the
//! protocol's type holds, one has no place for a field a newer build gave it, so each it gains is
//! critical: an older build then does not read the row (`Table::unread`).

use be_block_commit::CommitId;
use be_block_graph::{Access, BlockParent, Unplaced};
use be_block_protocol::{
    BlockSummary, EscrowKey, LogEntry, Organization, OrganizationKind, OrganizationRole,
    ServerAccount,
};
use be_lib_parts::Hash;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, grows, mirrors = OrganizationRole)]
pub(super) enum KeptRole {
    Administrator,
    Editor,
    Guest,
}

#[derive(Clone, Copy, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, grows, mirrors = OrganizationKind)]
pub(super) enum KeptOrganizationKind {
    Company,
    Personal,
}

/// The server's own account.
#[derive(Clone, Copy, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, gains_critical, mirrors = ServerAccount)]
pub(super) struct KeptServer {
    account: Uuid,
    public: [u8; 32],
}

/// An organization the account is a member of (`Table::Workspaces`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, gains_critical, mirrors = Organization)]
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
#[schema(unfrozen, gains_critical, mirrors = LogEntry)]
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
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, gains_critical, mirrors = BlockSummary)]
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
