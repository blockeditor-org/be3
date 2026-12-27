use super::*;
use crate::packing::{ZSTD, pack, unpack};

/// A frame of `content`, stored in it as it is, whose window descriptor is `window`.
fn frame(window: u8, content: &[u8]) -> Vec<u8> {
    let length = u32::try_from(content.len()).unwrap();
    // A last block of raw bytes.
    let block = (length << 3 | 1).to_le_bytes();
    let head = [0x28, 0xb5, 0x2f, 0xfd, 0x80, window];
    [&head, &length.to_le_bytes()[..], &block[..3], content].concat()
}

/// zstd reads any number of frames, skipping those that hold no content, so what follows or
/// precedes a chunk's own would go unnoticed.
#[test]
fn a_packed_chunk_is_one_frame_and_nothing_else() {
    let plain = b"one frame, and nothing else ".repeat(100);
    let (mark, packed) = pack(&plain).unwrap();
    assert_eq!(mark, ZSTD);
    let opens = |packed: &[u8], plain: &[u8]| match unpack(ZSTD, packed.to_vec(), plain.len()) {
        Ok(unpacked) => {
            assert_eq!(unpacked, plain);
            true
        }
        Err(error) => {
            assert!(matches!(error, StoreError::Corrupt));
            false
        }
    };
    assert!(opens(&packed, &plain));

    let empty = zstd::bulk::compress(b"", 1).unwrap();
    let skipped = [0x50, 0x2a, 0x4d, 0x18, 2, 0, 0, 0, 7, 7];
    for more in [&[0][..], &empty, &skipped] {
        assert!(!opens(&[&packed, more].concat(), &plain));
        assert!(!opens(&[more, &packed].concat(), &plain));
    }
    assert!(!opens(&skipped, b""));
    assert!(!opens(&packed[..packed.len() - 1], &plain));
    assert!(!opens(b"", b""));

    // A dictionary's id, a byte of it, comes after the descriptor of a frame with no window's.
    assert_eq!(packed[4] & 0x23, 0x20);
    let dictionary = [&packed[..4], &[packed[4] | 1, 7], &packed[5..]].concat();
    assert!(!opens(&dictionary, &plain));

    // A window of 4 MiB, as long as a chunk may be, and the next longer.
    assert!(opens(&frame(12 << 3, b"windowed"), b"windowed"));
    assert!(!opens(&frame(12 << 3 | 1, b"windowed"), b"windowed"));
    assert!(!opens(&frame(u8::MAX, b"windowed"), b"windowed"));
}
