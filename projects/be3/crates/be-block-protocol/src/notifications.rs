//! Push notifications for members who are not connected (projects/be3/guides/blocks/server.md,
//! "Notifications"). The server never reads one: a notification is sealed under the block's data
//! key, and the server learns only which block it is about and whom it mentions.

use be_wasm_schema::Schema;
use serde::{Deserialize, Serialize};

use crate::BlockId;

/// The service a device takes pushes from.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema, Serialize, Deserialize,
)]
#[schema(unfrozen, closed)]
pub enum PushService {
    /// Web Push (RFC 8030): `address` is the URL the server posts to, a browser's subscription or a
    /// UnifiedPush distributor's.
    WebPush,
    /// Firebase Cloud Messaging: `address` is the device's registration token. Offered only by a
    /// server with FCM credentials.
    Fcm,
}

/// Where one device takes pushes, and the keys each push is encrypted to (RFC 8291): `p256dh`, the
/// device's P-256 public key, uncompressed (65 bytes), and `auth`, its 16-byte authentication
/// secret.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct PushEndpoint {
    pub service: PushService,
    pub address: String,
    pub p256dh: Vec<u8>,
    pub auth: Vec<u8>,
}

/// Which notifications about a block reach an account.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema, Serialize, Deserialize,
)]
#[schema(unfrozen, closed)]
pub enum NotifyMode {
    All,
    /// Only those that mention the account.
    Mentions,
    Off,
}

/// A block the account muted: its notifications set to other than `all`.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema, Serialize, Deserialize,
)]
#[schema(unfrozen)]
pub struct BlockMute {
    pub block: BlockId,
    pub mode: NotifyMode,
}
