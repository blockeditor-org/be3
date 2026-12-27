use super::*;
use crate::read_stored;
use be_wasm_schema::{Key, Writer};

fn message(fields: &[(u32, Wire, &[u8])]) -> Vec<u8> {
    let mut w = Writer::new();
    for (id, wire, contents) in fields {
        w.raw_field(Key::new(*id), *wire, contents);
    }
    w.into_bytes()
}

/// A chain of `depth` parts below the root, each naming the next, the last
/// holding bytes.
fn chain(depth: usize) -> Vec<u8> {
    let mut parts = vec![part(Wire::Bytes, b"leaf")];
    for _ in 1..depth {
        let below = parts.last().expect("there is a part below");
        parts.push(part(Wire::Parts, &names(Wire::Bytes, &[below])));
    }
    let below = parts.last().expect("there is a part below");
    parts.push(root_of(names(Wire::Bytes, &[below])));
    parts.reverse();
    parts.concat()
}

#[test]
fn stored_parts_are_found_by_place_and_checked() {
    let leaf = part(Wire::Bytes, b"shared");
    let named = names(Wire::Bytes, &[&leaf]);
    let left = part(Wire::Message, &message(&[(1, Wire::Parts, &named)]));
    let right = part(
        Wire::Message,
        &message(&[(1, Wire::Parts, &named), (2, Wire::Parts, &named)]),
    );
    let root = part(
        Wire::Message,
        &message(&[
            (1, Wire::Parts, &names(Wire::Message, &[&left])),
            (2, Wire::Parts, &names(Wire::Message, &[&right])),
        ]),
    );
    let stream = |parts: &[&[u8]]| parts.concat();
    let shared: (u32, Wire, &[u8]) = (1, Wire::Bytes, b"shared");
    assert_eq!(
        read_stored(&stream(&[&root, &left, &leaf, &right, &leaf])).ok(),
        Some(part(
            Wire::Message,
            &message(&[
                (1, Wire::Message, &message(&[shared])),
                (
                    2,
                    Wire::Message,
                    &message(&[shared, (2, Wire::Bytes, b"shared")])
                ),
            ])
        )),
        "a part named under two parents follows each, and one named twice by a part follows it once"
    );
    assert!(
        read_stored(&stream(&[&root, &right, &leaf, &left, &leaf])).is_err(),
        "parts out of their order are refused"
    );
    assert!(
        read_stored(&stream(&[&root, &left, &leaf, &right, &leaf, &leaf])).is_err(),
        "bytes after the last part are refused"
    );
    assert!(
        read_stored(&stream(&[&root, &left, &leaf, &right])).is_err(),
        "a missing part is refused"
    );
    let wrong = root_of(names(Wire::Message, &[&leaf]));
    assert!(
        read_stored(&stream(&[&wrong, &leaf])).is_err(),
        "a part of another type than its name says is refused"
    );

    assert!(read_stored(&chain(crate::parts::DEEPEST_PARTS)).is_ok());
    assert!(
        read_stored(&chain(crate::parts::DEEPEST_PARTS + 1)).is_err(),
        "parts nested past the limit are refused rather than recursed into"
    );

    let mut document = note("hello");
    typed_into(&mut document, 5, " world");
    let mut bytes = document.to_bytes();
    bytes.extend(part(Wire::Empty, &[]));
    assert!(Document::<Note>::from_bytes(&bytes).is_err());
}
