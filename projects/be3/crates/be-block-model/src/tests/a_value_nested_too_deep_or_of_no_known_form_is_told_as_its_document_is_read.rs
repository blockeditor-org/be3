use be_wasm_schema::{Key, Number, Writer, levels};

use super::*;
use crate::parts::read_whole;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Names {
    names: Map<u32, String>,
}

fn message(fields: &[(u32, Wire, &[u8])]) -> Vec<u8> {
    let mut w = Writer::new();
    for (id, wire, contents) in fields {
        w.raw_field(Key::new(*id), *wire, contents);
    }
    w.into_bytes()
}

/// `value` with messages around it, `levels` of them.
fn nested(levels: usize, wire: Wire, value: &[u8]) -> Vec<u8> {
    let mut contents = message(&[(1, wire, value)]);
    for _ in 1..levels {
        contents = message(&[(1, Wire::Message, &contents)]);
    }
    contents
}

/// Whether a document loads whose map holds a value of `contents`.
fn loads(wire: Wire, contents: &[u8]) -> bool {
    let mut names = Writer::new();
    names.list_header(Wire::Message, 1);
    let entry = message(&[(1, Wire::Fixed32, &[1, 0, 0, 0]), (2, wire, contents)]);
    names.raw_value(Wire::Message, &entry);
    let root = message(&[(1, Wire::List, &names.into_bytes())]);
    Document::<Names>::from_bytes(&part(Wire::Message, &root)).is_ok()
}

#[test]
fn a_value_nested_too_deep_or_of_no_known_form_is_told_as_its_document_is_read() {
    let number = &[7; 4];
    assert!(loads(Wire::Fixed32, number));
    assert!(loads(Wire::Message, &nested(32, Wire::Fixed32, number)));
    assert!(!loads(Wire::Message, &nested(33, Wire::Fixed32, number)));

    let numbers = |form: Number| [&[form as u8][..], number].concat();
    assert!(loads(Wire::Packed, &numbers(Number::U16)));
    assert!(!loads(Wire::Packed, &numbers(Number::U16)[..4]));
    assert!(!loads(Wire::Packed, &[0xff; 5]));
    assert!(!loads(Wire::Message, &nested(2, Wire::Packed, &[0xff; 5])));

    // A part is walked where it is first named, which may be further up than it is named again.
    let shared = part(Wire::Message, &nested(5, Wire::Fixed32, number));
    let name = names(Wire::Message, &[shared.as_slice()]);
    let below = nested(9, Wire::Parts, &name);
    let root = message(&[(1, Wire::Parts, &name), (2, Wire::Message, &below)]);
    let whole = read_whole(&[part(Wire::Message, &root), shared].concat()).expect("it reads");
    assert_eq!(levels(&whole.bytes), Ok(1 + 9 + 5));
    assert_eq!(whole.levels, 1 + 9 + 5);
}
