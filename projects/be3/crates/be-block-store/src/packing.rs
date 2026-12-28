//! How a chunk's bytes are packed before they are sealed, which a mark in the seal's header says
//! (projects/be3/decisions/chunks_are_packed_with_zstd_before_they_are_sealed.md).
//!
//! What a mark allows never grows: a chunk longer than `LONGEST`, a dictionary, a longer window or
//! more frames than one each need a mark of their own. This build refuses them under `PLAIN` and
//! `ZSTD` as damage, for which an owned block is reset, and a mark it does not know as a newer
//! build's, which is left as it is.

use std::borrow::Cow;

use zstd::{bulk, zstd_safe};

use be_lib_parts::ChunkerConfig;

use crate::StoreError;

/// The bytes are as they were.
pub(crate) const PLAIN: u8 = 0;
/// The bytes are one zstd frame, which gives their length unpacked.
pub(crate) const ZSTD: u8 = 1;

/// Pinned, with zstd's own version (the root Cargo.lock): equal chunks deduplicate only when they
/// pack to equal bytes. Another level, or a version that packs differently, reads what this one
/// packed, but seals content sealed before as new objects.
const LEVEL: i32 = 1;

/// The longest chunk the format has: one naming more is refused before anything is allocated for
/// it. The chunker may make shorter ones only.
pub(crate) const LONGEST: usize = 4 << 20;
const _: () = assert!(ChunkerConfig::DEFAULT.maximum <= LONGEST);

/// `plain` as it is to be sealed, with its mark: packed when that is smaller, else as it is.
/// Fails only for want of memory: sealed as it is, the chunk would be another object for it.
pub(crate) fn pack(plain: &[u8]) -> Result<(u8, Cow<'_, [u8]>), StoreError> {
    let packed = bulk::compress(plain, LEVEL)?;
    Ok(match packed.len() < plain.len() {
        true => (ZSTD, Cow::Owned(packed)),
        false => (PLAIN, Cow::Borrowed(plain)),
    })
}

/// The `length` bytes that `packed`, marked `mark`, was made from. Anything that unpacks to
/// another length is refused.
pub(crate) fn unpack(mark: u8, packed: Vec<u8>, length: usize) -> Result<Vec<u8>, StoreError> {
    if !matches!(mark, PLAIN | ZSTD) {
        return Err(StoreError::Newer);
    }
    if length > LONGEST {
        return Err(StoreError::Corrupt);
    }
    let plain = match mark {
        PLAIN => packed,
        _ => {
            if !is_one_frame(&packed, length) {
                return Err(StoreError::Corrupt);
            }
            let mut unpacker = bulk::Decompressor::new()?;
            let mut plain = vec![0; length];
            let unpacked = unpacker.decompress_to_buffer(&packed, plain.as_mut_slice());
            let unpacked = unpacked.map_err(|_| StoreError::Corrupt)?;
            plain.truncate(unpacked);
            plain
        }
    };
    match plain.len() == length {
        true => Ok(plain),
        false => Err(StoreError::Corrupt),
    }
}

/// Whether `packed` is one zstd frame and nothing else, which says it holds `length` bytes, names
/// no dictionary and needs no window longer than a chunk: zstd itself reads any number of frames,
/// skipping those that hold no content, and allows longer windows on some machines than others.
fn is_one_frame(packed: &[u8], length: usize) -> bool {
    // The magic number, the descriptor, then the window's, unless the frame is a single segment,
    // whose window is its content (RFC 8878, 3.1.1).
    let &[0x28, 0xb5, 0x2f, 0xfd, descriptor, window, ..] = packed else {
        return false;
    };
    let single_segment = descriptor & 0x20 != 0;
    let names_dictionary = descriptor & 0x3 != 0;
    let base = 1_u64 << (10 + (window >> 3));
    let window = base + base / 8 * u64::from(window & 0x7);
    let named = zstd_safe::get_frame_content_size(packed);
    !names_dictionary
        && (single_segment || window <= LONGEST as u64)
        && matches!(named, Ok(Some(named)) if named == length as u64)
        && zstd_safe::find_frame_compressed_size(packed) == Ok(packed.len())
}
