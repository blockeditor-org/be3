//! A blob's or an action's name: its SHA-256 and size. SHA-256 is the only digest function served.

use std::fmt;

use sha2::{Digest as _, Sha256};
use tonic::Status;

use crate::proto::re;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    pub hash: [u8; 32],
    pub size: u64,
}

impl Key {
    /// The key of these bytes.
    pub fn of(data: &[u8]) -> Key {
        Key {
            hash: Sha256::digest(data).into(),
            size: data.len() as u64,
        }
    }

    pub fn from_digest(digest: &re::Digest) -> Result<Key, Status> {
        Key::parse(&digest.hash, digest.size_bytes)
    }

    /// A digest a client named, which may be absent from its message.
    pub fn from_option(digest: Option<&re::Digest>) -> Result<Key, Status> {
        Key::from_digest(digest.ok_or_else(|| Status::invalid_argument("no digest"))?)
    }

    pub fn parse(hash: &str, size: i64) -> Result<Key, Status> {
        let mut bytes = [0; 32];
        if hash.len() != 64 || hex::decode_to_slice(hash, &mut bytes).is_err() {
            return Err(Status::invalid_argument(format!(
                "{hash:?} is not a SHA-256 hash"
            )));
        }
        let size = u64::try_from(size)
            .map_err(|_| Status::invalid_argument(format!("{size} is not a size")))?;
        Ok(Key { hash: bytes, size })
    }

    pub fn digest(&self) -> re::Digest {
        re::Digest {
            hash: self.hex(),
            size_bytes: self.size as i64,
        }
    }

    pub fn hex(&self) -> String {
        hex::encode(self.hash)
    }

    /// The name of its file: `HASH-SIZE`.
    pub fn file_name(&self) -> String {
        format!("{}-{}", self.hex(), self.size)
    }

    pub fn from_file_name(name: &str) -> Option<Key> {
        let (hash, size) = name.split_once('-')?;
        Key::parse(hash, size.parse().ok()?).ok()
    }

    /// The empty blob, which is always present and never stored.
    pub fn is_empty_blob(&self) -> bool {
        self.size == 0 && *self == Key::of(&[])
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.hex(), self.size)
    }
}
