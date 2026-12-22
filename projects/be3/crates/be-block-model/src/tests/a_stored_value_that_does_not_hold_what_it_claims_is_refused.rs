use super::*;
use be_wasm_schema::{Key, Writer};

fn list(wire: Wire, count: usize, items: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.list_header(wire, count).expect("it encodes");
    w.bytes(items);
    w.into_bytes()
}

/// Whether a document loads that holds `fields` beside no others, and saves again as it was.
fn loads(fields: &[(u32, Wire, Vec<u8>)]) -> bool {
    let mut w = Writer::new();
    for (id, wire, contents) in fields {
        w.raw_field(Key::new(*id), *wire, contents)
            .expect("it encodes");
    }
    let Ok(document) = Document::<Sheet>::from_bytes(&part(Wire::Message, &w.into_bytes())) else {
        return false;
    };
    let saved = document.to_bytes();
    let again = Document::<Sheet>::from_bytes(&saved).expect("what was saved loads");
    assert_eq!(again.to_bytes(), saved);
    true
}

#[test]
fn a_stored_value_that_does_not_hold_what_it_claims_is_refused() {
    for (what, sound, wire, contents) in [
        ("numbers", true, Wire::List, list(Wire::Fixed32, 2, &[0; 8])),
        (
            "numbers with bytes after them",
            false,
            Wire::List,
            list(Wire::Fixed32, 1, &[0; 40_001]),
        ),
        (
            "fewer numbers than claimed",
            false,
            Wire::List,
            list(Wire::Fixed32, 3, &[0; 8]),
        ),
        (
            "nothings",
            true,
            Wire::List,
            list(Wire::Empty, 1 << 30, &[]),
        ),
        (
            "nothings with bytes after them",
            false,
            Wire::List,
            list(Wire::Empty, 1, &[0; 40_000]),
        ),
        (
            "strings with bytes after them",
            false,
            Wire::List,
            list(Wire::Bytes, 1, &[1, 0, 0, 0, b'a', b'b']),
        ),
        ("a message of junk", false, Wire::Message, vec![0xff; 9]),
    ] {
        assert_eq!(loads(&[(9, wire, contents)]), sound, "{what}");
    }
}
