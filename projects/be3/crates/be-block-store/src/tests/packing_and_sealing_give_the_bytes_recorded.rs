use super::*;
use crate::packing::{ZSTD, pack};

/// What `pack` gives of `text`, as its hash. When it changes, zstd or its level did, and it may:
/// record the new one. What is stored still opens (`SEALED` holds that, whatever the version, and
/// must never be recorded again), but nothing saved from then on deduplicates against it.
const PACKED: &str = "534145d3cfe36e2be7b423fc912087053b6fb6e93fb92d96019b088d4a5f20d1";
/// `SEALED_TEXT` as a chunk sealed under the key of `keys(1)`.
const SEALED: &str = "6265334b0000000000000000000000000000000101059dcecc9067b327ca9591a8f6ce2c189f3b67ceaf5c1078f8c896ef95a5d61fea24ac40edfdaf8aa6437030165112b53bd41d78ea623e76dd2d25bce24142";
const SEALED_TEXT: &[u8] = b"sealed, sealed, sealed, sealed, sealed, sealed, sealed, sealed";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Vec<u8> {
    let pairs = text.as_bytes().chunks(2);
    pairs
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

/// zstd's version is shared with build tools, so an update made for one of them reaches chunks
/// too. A guest is held to a native build's bytes by be-block-client's tests.
#[test]
fn packing_and_sealing_give_the_bytes_recorded() {
    let text: Vec<u8> = (0..20_000u32)
        .flat_map(|at| format!("{} is line {at}\n", at.wrapping_mul(2_654_435_761)).into_bytes())
        .collect();
    let (mark, packed) = pack(&text).unwrap();
    assert_eq!(mark, ZSTD);
    assert_eq!(hex(Hash::of(&packed).as_bytes()), PACKED);

    let keys = keys(1);
    let length = u32::try_from(SEALED_TEXT.len()).unwrap();
    assert_eq!(
        keys.open_chunk(&unhex(SEALED), length).unwrap(),
        SEALED_TEXT
    );
    let sealed = ContentKey::from_bytes([1; 32]);
    let sealed = sealed.seal_chunk(id(1), Uuid::nil(), SEALED_TEXT).unwrap();
    assert_eq!(hex(&sealed), SEALED);
}
