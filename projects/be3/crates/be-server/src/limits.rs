//! What one account or one connection may make the server keep. Each bounds memory, rows or
//! per-call work an attacker could otherwise grow without end, and sits well above what a person
//! or a host uses. Objects are bounded separately (`store::MAX_OBJECT_BYTES`, the organization's
//! quota), as are frames (`be_block_protocol::MAX_FRAME_BYTES`).

use be_block_protocol::{ErrorCode, MAX_FRAME_BYTES};

use crate::ServerError;

/// Blocks one account may have authored in one organization. Every block is held in memory in
/// its organization's graph.
pub const MAX_BLOCKS_PER_ACCOUNT: usize = 250_000;
/// Company organizations one account may have created.
pub const MAX_ORGANIZATIONS_PER_ACCOUNT: i64 = 50;
/// Contact links one account may have open (made and not deleted); invitations are bounded by
/// `MAX_INVITATIONS_PER_ORGANIZATION` instead.
pub const MAX_CONTACT_LINKS_PER_ACCOUNT: i64 = 1_000;
/// Contacts one account may have.
pub const MAX_CONTACTS_PER_ACCOUNT: i64 = 10_000;
/// Invitations an organization may have outstanding.
pub const MAX_INVITATIONS_PER_ORGANIZATION: i64 = 1_000;
/// Invitations an organization's list keeps, outstanding and ended; making one past it lets go
/// of the oldest ended.
pub const MAX_INVITATIONS_KEPT_PER_ORGANIZATION: i64 = 2_000;
/// How long an invitation's link works, in seconds.
pub const INVITATION_LIFETIME: i64 = 7 * 86_400;
/// How long an ended invitation (accepted, expired or revoked) stays in its organization's list,
/// in seconds.
pub const INVITATION_RETENTION: i64 = 30 * 86_400;
/// Escrow keys an organization may make; each rotation makes one.
pub const MAX_ESCROWS_PER_ORGANIZATION: i64 = 1_000;

/// Push endpoints (devices) one account keeps per organization; registering another drops the
/// oldest.
pub const MAX_PUSH_ENDPOINTS: i64 = 32;
/// Notifications one account may send a minute, over all blocks.
pub const MAX_NOTIFICATIONS_PER_MINUTE: u32 = 60;
/// Notifications one account may send a minute about one block; more waiting for one device
/// replace each other (`Pusher::queue`).
pub const MAX_NOTIFICATIONS_PER_BLOCK: u32 = 10;
/// Accounts one notification may mention.
pub const MAX_MENTIONS: usize = 1_024;

/// Live sessions one connection may be joined to at once.
pub const MAX_SESSIONS_PER_CONNECTION: usize = 1_024;
/// Entry points one connection may follow at once (`Query::Tree`'s `follow`): the top-level
/// blocks and shared blocks whose trees hold what it shows.
pub const MAX_FOLLOWS_PER_CONNECTION: usize = 4_096;
/// Streams (watches, session events, change feeds) one connection may have open at once.
pub const MAX_STREAMS_PER_CONNECTION: usize = 16_384;

/// An organization name, an agent's name, an account's display name: the portal's limit
/// on display names.
pub const MAX_NAME_BYTES: usize = 200;
/// A block's metadata. It is kept in memory in the graph and sent in every summary, so it is
/// small next to a frame: one summary fits a frame many times over, and calls answering many
/// summaries split their answers by bytes rather than by count, sending a large one alone.
pub const MAX_METADATA_BYTES: usize = 64 * 1024;
pub use be_block_protocol::MAX_REFERENCES;
/// The bytes of keys, with their wraps, one `Query::Keys` page holds.
pub const KEY_PAGE_BYTES: usize = MAX_FRAME_BYTES / 2;
/// The bytes of summaries one `Query::List` page holds; its ids take half that more.
pub const LISTING_PAGE_BYTES: usize = MAX_FRAME_BYTES / 8;
/// A sealed blob the server keeps for a client: contact cards and their sealed copies, invitation
/// payloads, pinned escrows.
pub const MAX_SEALED_BYTES: usize = 64 * 1024;
/// Accounts named in one `Query::SigningKeys`: more than a chat shows at once.
pub const MAX_SIGNING_KEYS_ASKED: usize = 1_024;
/// Bytes in one published name card (`Op::PublishName`): a name and an email, with room to spare.
pub const MAX_NAME_CARD_BYTES: usize = 4 * 1024;
/// Ops one `write` applies in one transaction, which holds the database meanwhile.
pub const MAX_OPS_PER_WRITE: usize = 256;
/// A pairing message between an account's connections.
pub const MAX_PAIRING_BYTES: usize = 64 * 1024;
/// A message relayed in a live session. Replicas relay operations of at most 1 MiB and send a
/// larger one by the part they put its bytes as (`LARGEST_RELAYED_OPERATION` in
/// be-sdk-type-guest); a catch-up snapshot carries the operations since the last seal, so this
/// leaves room for both.
pub const MAX_RELAY_BYTES: usize = MAX_FRAME_BYTES / 2;
/// Messages one account sends a session's lease holder on its host channel a second, on average,
/// across all its connections (`SessionSend::Host`; projects/be3/guides/blocks/hosted.md): a Join
/// member admitted by a link is no contact of the host, so the server keeps it from flooding one.
/// The holder's own sends are not limited.
pub const HOST_MESSAGES_PER_SECOND: f64 = 30.0;
/// The burst of host-channel messages an account may send at once before
/// `HOST_MESSAGES_PER_SECOND` holds it back.
pub const HOST_MESSAGE_BURST: f64 = 120.0;
/// The largest message on a session's host channel.
pub const MAX_HOST_MESSAGE_BYTES: usize = 64 * 1024;

/// A token bucket: `take` answers whether one more may go now, at `rate` a second over a burst
/// of `burst`.
pub(crate) struct Bucket {
    tokens: f64,
    filled: Option<tokio::time::Instant>,
}

impl Bucket {
    pub(crate) fn full(burst: f64) -> Self {
        Self {
            tokens: burst,
            filled: None,
        }
    }

    pub(crate) fn take(&mut self, now: tokio::time::Instant, rate: f64, burst: f64) -> bool {
        if let Some(filled) = self.filled {
            let added = now.saturating_duration_since(filled).as_secs_f64() * rate;
            self.tokens = (self.tokens + added).min(burst);
        }
        self.filled = Some(now);
        match self.tokens >= 1.0 {
            true => {
                self.tokens -= 1.0;
                true
            }
            false => false,
        }
    }
}
/// The objects one commit of a search index may hold. Every viewer's search reads the index,
/// and any editor of its root may write it, so it is bounded well above an index of a gigabyte
/// of text (projects/be3/plans/deferred/search.md, "Scale").
pub const MAX_INDEX_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub use be_block_commit::MAX_COMMIT_AHEAD;

pub(crate) fn too_many(what: &str, limit: impl std::fmt::Display) -> ServerError {
    ServerError::Refused(ErrorCode::OverQuota, format!("{what}: at most {limit}"))
}

/// Refuses what goes past a rate, which is taken again a little later.
pub(crate) fn too_often(what: &str, limit: impl std::fmt::Display) -> ServerError {
    ServerError::Refused(ErrorCode::SlowDown, format!("{what}: at most {limit}"))
}

pub(crate) fn at_most(what: &str, bytes: usize, limit: usize) -> Result<(), ServerError> {
    match bytes <= limit {
        true => Ok(()),
        false => Err(ServerError::Refused(
            ErrorCode::InvalidRequest,
            format!("{what} may be at most {limit} bytes, not {bytes}"),
        )),
    }
}

/// Refuses a block's references past `MAX_REFERENCES`.
pub(crate) fn references(references: &[uuid::Uuid]) -> Result<(), ServerError> {
    match references.len() <= MAX_REFERENCES {
        true => Ok(()),
        false => Err(ServerError::Refused(
            ErrorCode::InvalidRequest,
            format!(
                "a block may reference at most {MAX_REFERENCES} blocks, not {}",
                references.len()
            ),
        )),
    }
}

/// Checks a name, trimmed, is present and fits `MAX_NAME_BYTES`.
pub(crate) fn name<'a>(what: &str, name: &'a str) -> Result<&'a str, ServerError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ServerError::Refused(
            ErrorCode::InvalidRequest,
            format!("{what} is required"),
        ));
    }
    at_most(what, name.len(), MAX_NAME_BYTES)?;
    Ok(name)
}
