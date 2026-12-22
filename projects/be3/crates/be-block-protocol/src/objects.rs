//! The content-addressed objects of the organization this connection opened.

use be_block_store::Hash;
use be_wasm_schema::Schema;
use serde::{Deserialize, Serialize};

/// An object to upload: its SHA-256 and its length in bytes, or none when the caller does not hold
/// it (a part it reuses by its ref alone), which asks only whether the server holds it for the
/// caller.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema, Serialize, Deserialize,
)]
#[schema(unfrozen)]
pub struct ObjectLength {
    pub hash: Hash,
    pub length: Option<u64>,
}

/// A header a presigned request is sent with, exactly as given.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct Header {
    pub name: String,
    pub value: String,
}

/// Where to upload one object: a presigned S3 PUT that takes only that object's bytes, sent with
/// `headers`, until it expires.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct UploadUrl {
    pub url: String,
    pub headers: Vec<Header>,
}

/// How long `Op::HoldObjects` keeps objects for a block. Either way the block's payer is charged
/// for them, and whoever may view the block may read them.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema, Serialize, Deserialize,
)]
#[schema(unfrozen, closed)]
pub enum Hold {
    /// For as long as the block exists: a repository's snapshots, which no commit of it takes.
    Lasting,
    /// Until a commit of the block that holds them publishes, or `ServerConfig::upload_grace`
    /// passes: a part an operation names by its hash before any commit uses it (`PartWriter` in
    /// `be3:block-type`).
    UntilCommitted,
}
