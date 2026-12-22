//! The keys of the organization this connection opened, and the account's own recovery key.

use be_wasm_schema::Schema;
use serde::{Deserialize, Serialize};

use crate::{
    AccountId, BlockId, EntryHash, EscrowKey, KeyId, KeySet, OrganizationId, PublicKey, SealedKey,
};

/// What an access log is the log of (projects/be3/guides/blocks/keys.md).
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema, Serialize, Deserialize,
)]
#[schema(unfrozen, closed)]
pub enum LogKind {
    Block,
    Organization,
}

/// An access log the account holds a signed record in, at its head now.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct SignedLog {
    pub organization: OrganizationId,
    pub kind: LogKind,
    /// The block, or for an organization's own log the organization.
    pub log: BlockId,
    pub head: Vec<u8>,
    /// What the retirement there must commit to: each block whose log holds a record the account
    /// signed on this log's authority, at its head now (`be_block_keys::Below`).
    pub below: Vec<Below>,
}

/// A block below a log, as of an entry of the block's own log: what an entry that lowers someone or
/// retires a key commits to (`be_block_keys::Below`).
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema, Serialize, Deserialize,
)]
#[schema(unfrozen)]
pub struct Below {
    pub block: BlockId,
    pub head: EntryHash,
}

/// An entry retiring the account's old keys, for one of its signed logs.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct Retirement {
    pub organization: OrganizationId,
    pub kind: LogKind,
    pub log: BlockId,
    pub entry: Vec<u8>,
}

/// An account's signing key as the server has it, which nothing verified
/// (projects/be3/plans/authorship.md).
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct SigningKey {
    pub account: AccountId,
    pub key: PublicKey,
    /// The newest name card the account's devices published (`be_block_keys::NameCard`, signed with
    /// that account's signing key, `Op::PublishName`), which a contact shows over the name on the
    /// card it verified; empty when none.
    pub name: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct RecoveryKey {
    pub public: Option<PublicKey>,
    /// Every key sealed to the account, in every organization and whether or not it may view the
    /// block now: `Op::SetRecoveryKey` deletes what it is not sent again, so it is shown all of it.
    pub sealed: Vec<SealedKey>,
    /// Every access log the account signed a record in, which a new key must retire the old one in
    /// (`Op::SetRecoveryKey`).
    pub logs: Vec<SignedLog>,
    /// For each organization's log among `logs`, that log from its root as the account's proof
    /// path, served though the account may no longer be a member: the device signs that its
    /// retirement retires a member only where this proves the account does not administer the
    /// organization as of the head it follows, and that it may administer everywhere else
    /// (`be_block_keys::Retirement::administrator`).
    pub organization_logs: Vec<OrganizationPath>,
}

/// An organization's access log from its root, as a proof path for the account it is served to
/// (`be_block_keys::proof_path`).
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct OrganizationPath {
    pub organization: OrganizationId,
    pub steps: Vec<Vec<u8>>,
}

/// A scope or escrow key not yet sealed to an account that should hold it.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema, Serialize, Deserialize,
)]
#[schema(unfrozen)]
pub struct Unsealed {
    pub key: KeyId,
    pub account: AccountId,
}

/// A page of `Query::Keys`, and the last key it holds when more follow.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct KeyPage {
    pub keys: KeySet,
    pub next: Option<KeyId>,
}

/// A grant a block's log names that the server revoked on its own (remove-contact, delete-agent),
/// until a device signs the revocation.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema, Serialize, Deserialize,
)]
#[schema(unfrozen)]
pub struct Revocation {
    pub block: BlockId,
    pub account: AccountId,
}

/// What an organization's keys wait for that the caller may do: blocks whose keys to rotate,
/// whether to rotate the escrow key, keys to seal to accounts, scope keys not yet wrapped under the
/// escrow key, the escrow chain, and the members no record in the organization's log signed in
/// (every such member, to an administrator; the caller alone, to a member it names): a person signs
/// in as they accept an invitation and an agent as it is made, so such a member is one the server
/// added on its own, or an agent its maker's device has yet to sign in, and administrators open
/// none of their escrow wraps.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct KeyWork {
    pub rotations: Vec<BlockId>,
    pub escrow_rotation: bool,
    pub unsealed: Vec<Unsealed>,
    pub unescrowed: Vec<KeyId>,
    pub escrows: Vec<EscrowKey>,
    pub unsigned_members: Vec<AccountId>,
    /// Revocations the server made on its own in blocks the caller manages, for it to sign into
    /// their logs.
    pub unsigned_revocations: Vec<Revocation>,
}
