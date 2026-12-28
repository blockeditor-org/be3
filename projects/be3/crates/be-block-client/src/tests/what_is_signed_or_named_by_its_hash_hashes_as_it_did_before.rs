/// An entry is signed by the hash of what it says or brings in, and a wrap vouched for by the hash
/// of its sealed bytes: each worked out again by another SHA-256 over the bytes it was over then.
#[test]
fn what_is_signed_or_named_by_its_hash_hashes_as_it_did_before() {
    let said = crate::Said {
        salt: [1; crate::LOG_SALT_BYTES],
        bytes: b"hi".to_vec(),
    };
    for (hashed, before) in [
        (
            said.hash("test.app"),
            "a832a953c2a7c8528c731f9c96bb27a38448b8ad1011af50f2fe89c406925e5f",
        ),
        (
            crate::peer::log::ImportedEntry::hash(b"sealed"),
            "e9fbd823eacf9c1ab47584ab3f69f0561181fd5e199fa528dd8b9d32848760ea",
        ),
        (
            be_lib_parts::Hash::from_bytes(crate::keys::sealed_digest(b"sealed")),
            "48d7685d22a218fcf43f8ad3fb386c6196cc4728278a82a2989d5cd9cf85e848",
        ),
        // What names a part, and an object: SHA-256 of its bytes and nothing more.
        (
            be_lib_parts::Hash::of(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
    ] {
        assert_eq!(hashed.to_hex(), before);
    }
}
