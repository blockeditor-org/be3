//! The members and agents of the organization this connection opened, or of the one named.

use be_wasm_schema::Schema;
use serde::{Deserialize, Serialize};

use crate::{AccountId, BlockId, OrganizationRole};

#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct Member {
    pub account: AccountId,
    pub email: String,
    pub display_name: String,
    pub role: OrganizationRole,
    /// For an agent, the account that made it; none for a person.
    pub created_by: Option<AccountId>,
    /// For a block's agent, its block (`Op::CreateAgent`'s `bound_to`).
    pub bound_to: Option<BlockId>,
    pub contact: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct Agent {
    pub account: AccountId,
    pub name: String,
    pub email: String,
}

/// An agent just made, with the token it signs in with.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct CreatedAgent {
    pub agent: Agent,
    pub token: String,
}

/// A block's agent's block, and the grant of Edit on it to the agent that its creator signed
/// (be_block_keys::Grant).
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct BoundAgent {
    pub block: BlockId,
    pub signed: Vec<u8>,
}
