//! An account's contacts, and the links that make them.
//!
//! A link is a card sealed with a code its owner sends out of band, found by the id derived from
//! the code (`LinkId`). Accepting one makes its owner and accepter contacts, which is how every
//! relationship starts; what else it does is its `LinkKind`.

use be_block_graph::Access;
use be_wasm_schema::Schema;
use serde::{Deserialize, Serialize};

use crate::{AccountId, BlockId, EntryHash, LinkAdmits, LinkId, OrganizationId, PublicKey};

/// An invitation into an organization. Its link is a bearer secret: any account on the server that
/// opens it may accept it, once, before it expires, and joins as an editor, never as an
/// administrator, signing itself into the organization's log with the key the code derives.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct Invitation {
    pub organization: OrganizationId,
    /// The organization's escrow key sealed with the code, which the accepter pins; empty while it
    /// has none.
    pub escrow: Vec<u8>,
}

/// Where an invitation stands.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema, Serialize, Deserialize,
)]
#[schema(unfrozen, closed)]
pub enum InvitationState {
    /// Made, and nobody read it yet.
    Waiting,
    /// The server answered a read of it: its link arrived.
    Opened,
    Accepted,
    Expired,
    Revoked,
}

/// An invitation as anyone holding its link reads it, before signing in.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct InvitationPreview {
    pub organization_name: String,
    /// The inviter's card, sealed with the code.
    pub card: Vec<u8>,
    pub state: InvitationState,
}

/// An invitation in its organization's invite list.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct InvitationRow {
    pub id: LinkId,
    pub inviter: AccountId,
    pub inviter_name: String,
    pub state: InvitationState,
    pub accepter: Option<AccountId>,
    pub accepter_name: String,
    /// The key its record in the organization's log names, which an administrator's record revoking
    /// it names too.
    pub key: PublicKey,
    /// When it was made, expires, was first read, and was accepted or revoked (0 for not yet), in
    /// milliseconds since the epoch.
    pub created: i64,
    pub expires: i64,
    pub opened: i64,
    pub ended: i64,
}

/// What accepting a link does beyond making two contacts.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen, closed)]
pub enum LinkKind {
    /// Only the two contacts. An invitation to a block carries a share link with the same code
    /// instead (projects/be3/guides/blocks/keys.md, "An invitation").
    Contact,
    /// The accepter joins the organization as an editor. Only its administrator makes one.
    Invitation(Invitation),
}

/// A share link as the holder of its code reads it to open it.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct ShareLink {
    pub id: LinkId,
    pub organization: OrganizationId,
    pub organization_name: String,
    pub block: BlockId,
    pub access: Access,
    pub admits: LinkAdmits,
    /// What the link hands its opener, sealed with the code: the block's scope key and the roots of
    /// its organization's log.
    pub sealed: Vec<u8>,
    /// The head of the block's log, which the record opening it follows.
    pub head: EntryHash,
    /// Whether opening it makes the caller a guest of the organization.
    pub guest: bool,
}

/// A share link open on a block, as its managers see it.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct ShareLinkRow {
    pub id: LinkId,
    pub access: Access,
    pub admits: LinkAdmits,
    pub maker: AccountId,
    pub maker_name: String,
    /// When it was made, in milliseconds since the epoch.
    pub created: i64,
    /// The key its record in the block's log names.
    pub key: PublicKey,
    /// For a link that admits one, the account it admitted, once it opened, and that account's
    /// display name.
    pub opened_by: Option<AccountId>,
    pub opened_by_name: String,
}

/// A link as the holder of its code reads it.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct Link {
    pub id: LinkId,
    pub owner: AccountId,
    pub card: Vec<u8>,
    pub kind: LinkKind,
    /// The name of the organization an invitation is into; empty for a contact link.
    pub organization_name: String,
    /// For an invitation, the head of its organization's log, which the member record accepting it
    /// follows; none for a contact link.
    pub head: Option<EntryHash>,
}
