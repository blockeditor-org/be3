//! An account's organizations; invitations into them are links (`contacts`).

use be_wasm_schema::Schema;
use uuid::Uuid;

use crate::{AccountId, EscrowKey, OrganizationId, OrganizationKind, OrganizationRole, PublicKey};

/// An organization the account is a member of: its role there, and the organization's escrow chain.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Organization {
    pub id: OrganizationId,
    pub name: String,
    pub kind: OrganizationKind,
    pub role: OrganizationRole,
    pub escrows: Vec<EscrowKey>,
}

/// The server's own account, which blocks shared with the server are sealed to.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct ServerAccount {
    pub account: AccountId,
    pub public: PublicKey,
}

/// What `ServerInfo` answers: the server's own account, its VAPID public key (RFC 8292,
/// uncompressed P-256) a browser subscribes to pushes with, whether it sends pushes through FCM (it
/// was started with credentials; without, a device registers only a Web Push endpoint), and its
/// clock when it answered, in milliseconds since the epoch: a client stamps its commits no later
/// than it plus a little, so the server takes them however fast the client's own clock runs.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct ServerInfo {
    pub server: ServerAccount,
    pub push_key: Vec<u8>,
    pub offers_fcm: bool,
    pub time: i64,
    /// The server's database, which a restore from a backup names anew: it numbers on from an
    /// older place, so what numbers count under one name says nothing under another.
    pub database: Uuid,
}
