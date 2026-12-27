//! How a chunk's bytes are packed before they are sealed, which a mark in the seal's header says
//! (projects/be3/decisions/chunks_are_packed_with_zstd_before_they_are_sealed.md).

use std::borrow::Cow;

use zstd::{bulk, zstd_safe};

use crate::{StoreError, chunker::ChunkerConfig};

/// The bytes are as they were.
pub(crate) const PLAIN: u8 = 0;
/// The bytes are one zstd frame, which gives their length unpacked.
pub(crate) const ZSTD: u8 = 1;

/// Pinned, with zstd's own version (the root Cargo.lock): equal chunks deduplicate only when they
/// pack to equal bytes. Another level, or a version that packs differently, reads what this one
/// packed, but seals content sealed before as new objects.
const LEVEL: i32 = 1;

/// The longest chunk there is: one naming more is refused before anything is allocated for it.
pub(crate) const LONGEST: usize = ChunkerConfig::DEFAULT.maximum;

/// `plain` as it is to be sealed, with its mark: packed when that is smaller, else as it is.
pub(crate) fn pack(plain: &[u8]) -> (u8, Cow<'_, [u8]>) {
    let mut packed = vec![0; plain.len().saturating_sub(1)];
    // An error is what does not get smaller, and so does not fit.
    match bulk::compress_to_buffer(plain, packed.as_mut_slice(), LEVEL) {
        Ok(length) => {
            packed.truncate(length);
            (ZSTD, Cow::Owned(packed))
        }
        Err(_) => (PLAIN, Cow::Borrowed(plain)),
    }
}

/// The `length` bytes that `packed`, marked `mark`, was made from. Anything that unpacks to
/// another length is refused.
pub(crate) fn unpack(mark: u8, packed: Vec<u8>, length: usize) -> Result<Vec<u8>, StoreError> {
    if length > LONGEST {
        return Err(StoreError::Corrupt);
    }
    let plain = match mark {
        PLAIN => packed,
        ZSTD => {
            let named = zstd_safe::get_frame_content_size(&packed);
            if !matches!(named, Ok(Some(named)) if named == length as u64) {
                return Err(StoreError::Corrupt);
            }
            let mut plain = vec![0; length];
            let unpacked = bulk::decompress_to_buffer(&packed, plain.as_mut_slice());
            let unpacked = unpacked.map_err(|_| StoreError::Corrupt)?;
            plain.truncate(unpacked);
            plain
        }
        _ => return Err(StoreError::Newer),
    };
    match plain.len() == length {
        true => Ok(plain),
        false => Err(StoreError::Corrupt),
    }
}
