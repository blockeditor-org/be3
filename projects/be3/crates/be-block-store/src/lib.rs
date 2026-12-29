use be_lib_parts::Hash;
use std::{error::Error, fmt, io};

mod commits;
mod packing;
pub mod store;
pub mod vault;

pub use commits::{CommitStore, Descent, DescentWalk, MergeBase, MergeBaseWalk, SharedEntries};
pub use store::{FileStore, MemoryStore, ObjectStore};
pub use vault::{
    ContentKey, Keyring, Ledger, Noted, PartWriter, Pins, Unnamed, Vault, VaultStore, WeakUnnamed,
    Written, sealed_key,
};

#[derive(Debug)]
pub enum StoreError {
    MissingObject(Hash),
    MissingKey(uuid::Uuid),
    Corrupt,
    /// Stored, sealed or packed in a form only a newer build knows.
    Newer,
    ChunkTooLarge,
    Encoding(be_wasm_schema::Error),
    InvalidPath,
    Io(io::Error),
}

impl StoreError {
    /// Whether what did not read may be a newer build's rather than damaged
    /// (`be_wasm_schema::Error::is_newer`).
    pub fn is_newer(&self) -> bool {
        match self {
            Self::Newer => true,
            Self::Encoding(error) => error.is_newer(),
            _ => false,
        }
    }

    /// Whether the bytes were had and are at fault, so that reading them again fails the same:
    /// neither missing, nor sealed under a key not held here, nor a newer build's.
    pub fn is_damaged(&self) -> bool {
        match self {
            Self::Corrupt | Self::ChunkTooLarge => true,
            Self::Encoding(error) => !error.is_newer(),
            _ => false,
        }
    }
}

impl fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingObject(hash) => write!(formatter, "object {hash} is not in the store"),
            Self::MissingKey(key) => write!(formatter, "key {key} is not on this keyring"),
            Self::Corrupt => formatter.write_str("stored bytes did not decrypt to valid content"),
            Self::Newer => formatter.write_str("stored bytes are of a newer version of the app"),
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
