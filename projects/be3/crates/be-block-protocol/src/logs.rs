//! Blocks' signed logs (projects/be3/guides/blocks/server.md, "Signed logs"): beside a block's
//! content, entries the server orders, stamps and hashes into a Merkle tree (RFC 6962) that no
//! commit can change. Each entry is its author's, sealed under the block's data key and signed by
//! its author; the server keeps and hashes the sealed bytes and never opens them.

use be_block_store::Hash;
use be_wasm_schema::Schema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::AccountId;

/// An entry's id, chosen by its author: one the log holds already is answered and not appended
/// again, so an outbox sends an entry until it hears the answer.
pub type EntryId = Uuid;

/// A log's head: how many entries it holds, and the root of the Merkle tree over them
/// (`be_block_keys::merkle`).
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema, Serialize, Deserialize,
)]
#[schema(unfrozen)]
pub struct LogHead {
    pub size: u64,
    pub root: Hash,
}

/// An entry the log holds. Its leaf in the tree is `be_block_protocol::LogEntry::leaf`: its place,
/// arrival, author, id, the hash of its payload and its signature, so a redacted entry, whose
/// payload is gone, still verifies.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct LogEntry {
    /// Its place in the log, from zero.
    pub seq: u64,
    pub id: EntryId,
    /// The account that appended it.
    pub author: AccountId,
    /// When the server took it, in milliseconds since the Unix epoch by the server's clock.
    pub arrival: i64,
    /// The SHA-256 of the sealed payload.
    pub payload_hash: Hash,
    /// The author's signature (`be_block_protocol::log_signed`).
    pub signature: Vec<u8>,
    /// The sealed payload; none once redacted.
    pub payload: Option<Vec<u8>>,
}

/// An entry to append.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct NewEntry {
    pub id: EntryId,
    /// Sealed under the block's data key, at most `be_block_protocol::MAX_LOG_ENTRY_BYTES`.
    pub payload: Vec<u8>,
    pub signature: Vec<u8>,
}

/// Where an appended entry went.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema, Serialize, Deserialize,
)]
#[schema(unfrozen)]
pub struct Logged {
    pub seq: u64,
    pub arrival: i64,
}

/// A page of a log: entries from `from`, the head as the server read them, `proof` tying the
/// entries to it (`be_block_keys::merkle::range_proof`), and with `known`, a `consistency` proof
/// from that head to this one.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct LogPage {
    pub head: LogHead,
    pub entries: Vec<LogEntry>,
    pub proof: Vec<Hash>,
    pub consistency: Vec<Hash>,
    /// With `known`, the root of the log's first `known` entries, which `consistency` proves `head`
    /// extends: what a device compares a head another device kept of that size with
    /// (projects/be3/guides/blocks/keys.md, "Forks").
    pub known_root: Option<Hash>,
    /// How many entries of the log were ever redacted, each numbered so.
    pub redactions: u64,
    /// With `redactions_after`, the places of those redacted after it, in the order they were.
    pub redacted: Vec<u64>,
}
