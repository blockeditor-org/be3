//! Signing in, and the account's other devices.

use be_wasm_schema::Schema;
use serde::{Deserialize, Serialize};

use crate::{AccountId, ClientId, LinkId, OrganizationId};

/// A browser sign-in waiting for approval: the code a person approves in the browser, the secret
/// that proves this client began it, the fewest seconds between two polls of it, and the seconds
/// until it expires.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct BrowserLogin {
    pub code: String,
    pub secret: String,
    pub interval: u32,
    pub expires: u32,
}

/// Where a browser sign-in stands, as a poll finds it.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen, closed)]
pub enum BrowserLoginState {
    /// Not yet approved or denied.
    Pending,
    /// Approved: the account and a token for it, handed out to this one poll; the sign-in is then
    /// gone.
    Approved(Authenticated),
    /// Denied in the browser.
    Denied,
    /// Expired, already handed out, or never begun with this secret.
    Expired,
}

/// A signed-in connection, as the server's greeting tells it (`Welcome`). `token` is empty when the
/// token came in the request's Authorization header, and in a sign-in a poll approved, which signs
/// no connection in, `client` is 0.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct Authenticated {
    pub account: AccountId,
    pub email: String,
    pub display_name: String,
    pub token: String,
    /// This connection, as sessions, pairing and `Event::Session` name it.
    pub client: ClientId,
}

/// A message from another connection of the same account.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct PairingMessage {
    pub from: ClientId,
    pub payload: Vec<u8>,
}

/// What this account's storage holds against its quota.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema, Serialize, Deserialize,
)]
#[schema(unfrozen)]
pub struct AccountStorage {
    /// Bytes of the distinct objects held by the blocks this account pays for: the blocks it
    /// authored, and those of the agents it created.
    pub held: u64,
    /// Bytes it uploaded that no block holds yet; collected once they have waited
    /// `ServerConfig::upload_grace`.
    pub pending: u64,
    /// At most `held + pending`; none when there is no limit.
    pub quota: Option<u64>,
}

/// One message in an account's mailbox (`Query::Mailbox`), kept until a device of the account
/// deletes it (`Op::DeleteMessage`).
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct Message {
    pub id: u64,
    /// Who it is from: the account that caused it, or none for the server's own notice.
    pub from: Option<AccountId>,
    pub letter: Letter,
    /// When the server took it, in milliseconds since the epoch.
    pub created: i64,
}

/// What a message says. The server writes each in the transaction of the change it tells, so none
/// is lost between a change and its telling.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen, closed)]
pub enum Letter {
    /// The server's notice: a way to sign in added or removed, or the email changing. In its first
    /// `NOTICE_HOLD` (a week) no device deletes it, since whoever it warns about may hold a session
    /// too; a device hides it for itself meanwhile.
    Notice(String),
    /// A link of the account's was accepted (`Op::AcceptLink`), by the message's sender.
    Accepted {
        link: LinkId,
        /// The accepter's card, sealed with the link's code.
        card: Vec<u8>,
    },
    /// A contact took a new recovery phrase (`Op::SetRecoveryKey`): its key change, sealed with its
    /// old key for this account (`RecoverySecret::seal_key_change`).
    KeyChange(Vec<u8>),
    /// The account's record of the sender as a contact, sealed by the account for itself
    /// (`be_block_client::contacts::OwnContact`), left by the write that made the two contacts
    /// (`Op::AcceptLink`, `Op::CreateAgent`) for a device to keep in the account's block
    /// (projects/be3/guides/blocks/keys.md, "Contacts").
    Contact(Vec<u8>),
    /// The sender is no longer a contact (`Op::RemoveContact`, left to both): a device drops its
    /// record from the account's block.
    Removed,
    /// What the account pins for an organization (its access log's root and escrow key), sealed by
    /// the account for itself (`be_block_client::contacts::seal_pin`), left by the write it came
    /// with (`Op::CreateOrganization`, an invitation's `Op::AcceptLink`, `Op::CreateAgent`) for a
    /// device to keep in the account's block.
    Pinned {
        organization: OrganizationId,
        sealed: Vec<u8>,
    },
}
