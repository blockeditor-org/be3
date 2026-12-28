//! The forms the refs database's other rows are kept in where they hold what the server's protocol
//! says: types of its own, as the outbox has (`kept_ops`), since the protocol's change with the
//! server and a local account has no server to say it again.

use be_block_commit::CommitId;
use be_block_graph::{Access, BlockParent, Unplaced};
use be_block_protocol::{
    BlockSummary, EscrowKey, LogEntry, Organization, OrganizationKind, OrganizationRole,
    ServerAccount,
};
use be_lib_parts::Hash;
use be_wasm_schema::{Error, Via};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, grows)]
pub(super) enum KeptRole {
    Administrator,
    Editor,
    Guest,
}

impl Via<OrganizationRole> for KeptRole {
    fn to(role: &OrganizationRole) -> Result<Self, Error> {
        Ok(match role {
            OrganizationRole::Administrator => Self::Administrator,
            OrganizationRole::Editor => Self::Editor,
            OrganizationRole::Guest => Self::Guest,
        })
    }

    fn into_value(self) -> Result<OrganizationRole, Error> {
        Ok(match self {
            Self::Administrator => OrganizationRole::Administrator,
            Self::Editor => OrganizationRole::Editor,
            Self::Guest => OrganizationRole::Guest,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, grows)]
pub(super) enum KeptKind {
    Company,
    Personal,
}

impl Via<OrganizationKind> for KeptKind {
    fn to(kind: &OrganizationKind) -> Result<Self, Error> {
        Ok(match kind {
            OrganizationKind::Company => Self::Company,
            OrganizationKind::Personal => Self::Personal,
        })
    }

    fn into_value(self) -> Result<OrganizationKind, Error> {
        Ok(match self {
            Self::Company => OrganizationKind::Company,
            Self::Personal => OrganizationKind::Personal,
        })
    }
}

/// The server's own account.
#[derive(Clone, Copy, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub(super) struct KeptServer {
    account: Uuid,
    public: [u8; 32],
}

impl Via<ServerAccount> for KeptServer {
    fn to(server: &ServerAccount) -> Result<Self, Error> {
        let ServerAccount { account, public } = *server;
        Ok(Self { account, public })
    }

    fn into_value(self) -> Result<ServerAccount, Error> {
        let Self { account, public } = self;
        Ok(ServerAccount { account, public })
    }
}

/// An organization the account is a member of (`Table::Workspaces`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub(super) struct KeptOrganization {
    id: Uuid,
    name: String,
    #[schema(with = KeptKind)]
    kind: OrganizationKind,
    #[schema(with = KeptRole)]
    role: OrganizationRole,
    escrows: Vec<EscrowKey>,
}

impl Via<Organization> for KeptOrganization {
    fn to(organization: &Organization) -> Result<Self, Error> {
        let Organization {
            id,
            name,
            kind,
            role,
            escrows,
        } = organization.clone();
        Ok(Self {
            id,
            name,
            kind,
            role,
            escrows,
        })
    }

    fn into_value(self) -> Result<Organization, Error> {
        let Self {
            id,
            name,
            kind,
            role,
            escrows,
        } = self;
        Ok(Organization {
            id,
            name,
            kind,
            role,
            escrows,
        })
    }
}

/// An entry of a block's signed log (`Table::LogEntry`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub(super) struct KeptEntry {
    seq: u64,
    id: Uuid,
    author: Uuid,
    arrival: i64,
    payload_hash: Hash,
    signature: Vec<u8>,
    payload: Option<Vec<u8>>,
}

impl Via<LogEntry> for KeptEntry {
    fn to(entry: &LogEntry) -> Result<Self, Error> {
        let LogEntry {
            seq,
            id,
            author,
            arrival,
            payload_hash,
            signature,
            payload,
        } = entry.clone();
        Ok(Self {
            seq,
            id,
            author,
            arrival,
            payload_hash,
            signature,
            payload,
        })
    }

    fn into_value(self) -> Result<LogEntry, Error> {
        let Self {
            seq,
            id,
            author,
            arrival,
            payload_hash,
            signature,
            payload,
        } = self;
        Ok(LogEntry {
            seq,
            id,
            author,
            arrival,
            payload_hash,
            signature,
            payload,
        })
    }
}

/// What this account knows of a block (`Table::Summary`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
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

impl Via<BlockSummary> for KeptSummary {
    fn to(summary: &BlockSummary) -> Result<Self, Error> {
        let BlockSummary {
            id,
            content_type,
            access,
            author,
            parent,
            head,
            metadata,
            version,
            key,
            scope,
            changed,
            entry,
            held,
            unplaced,
            opens_inside,
            sets_access,
            size,
            tree_size,
            owner_only,
        } = summary.clone();
        Ok(Self {
            id,
            content_type,
            access,
            author,
            parent,
            head,
            metadata,
            version,
            key,
            scope,
            changed,
            entry,
            held,
            unplaced,
            opens_inside,
            sets_access,
            size,
            tree_size,
            owner_only,
        })
    }

    fn into_value(self) -> Result<BlockSummary, Error> {
        let Self {
            id,
            content_type,
            access,
            author,
            parent,
            head,
            metadata,
            version,
            key,
            scope,
            changed,
            entry,
            held,
            unplaced,
            opens_inside,
            sets_access,
            size,
            tree_size,
            owner_only,
        } = self;
        Ok(BlockSummary {
            id,
            content_type,
            access,
            author,
            parent,
            head,
            metadata,
            version,
            key,
            scope,
            changed,
            entry,
            held,
            unplaced,
            opens_inside,
            sets_access,
            size,
            tree_size,
            owner_only,
        })
    }
}
