use std::{error::Error, fmt, io};

pub mod bytes;
pub mod chunker;
pub mod hash;
pub mod manifest;
pub mod store;
#[cfg(feature = "vault")]
pub mod vault;
pub mod written;

pub use chunker::{ChunkerConfig, Splitter, first_chunk, split};
pub use hash::Hash;
pub use manifest::{
    ChunkRef, LoadedPart, Manifest, Node, NodeRef, Part, PartRef, SavedPart, Stored,
};
pub use store::{FileStore, MemoryStore, ObjectStore};
#[cfg(feature = "vault")]
pub use vault::{
    ContentKey, Keyring, Ledger, Noted, PartWriter, Pins, Unnamed, Vault, VaultStore, WeakUnnamed,
    Written, sealed_key,
};
pub use written::{WrittenContent, WrittenNode, WrittenPart, written_parts, written_shape};

#[derive(Debug)]
pub enum StoreError {
    MissingObject(Hash),
    MissingKey(uuid::Uuid),
    Corrupt,
    ChunkTooLarge,
    Encoding(be_wasm_schema::Error),
    InvalidPath,
    Io(io::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingObject(hash) => write!(formatter, "object {hash} is not in the store"),
            Self::MissingKey(key) => write!(formatter, "key {key} is not on this keyring"),
            Self::Corrupt => formatter.write_str("stored bytes did not decrypt to valid content"),
            Self::ChunkTooLarge => formatter.write_str("a chunk exceeded the addressable length"),
            Self::Encoding(error) => {
                write!(formatter, "an object failed to encode or decode: {error}")
            }
            Self::InvalidPath => formatter.write_str("the store path has no parent directory"),
            Self::Io(error) => write!(formatter, "store io failed: {error}"),
        }
    }
}

impl Error for StoreError {}

impl From<be_wasm_schema::Error> for StoreError {
    fn from(error: be_wasm_schema::Error) -> Self {
        Self::Encoding(error)
    }
}

impl From<io::Error> for StoreError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[cfg(test)]
mod tests;
