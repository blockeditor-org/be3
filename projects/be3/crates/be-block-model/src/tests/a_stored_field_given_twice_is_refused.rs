use super::*;
use be_wasm_schema::{Key, Writer};

fn message(fields: &[(u32, Wire, &[u8])]) -> Vec<u8> {
    let mut w = Writer::new();
    for (id, wire, contents) in fields {
        w.raw_field(Key::new(*id), *wire, contents)
            .expect("it encodes");
    }
    w.into_bytes()
}

fn list(items: &[&[u8]]) -> Vec<u8> {
    let mut w = Writer::new();
    w.list_header(Wire::Message, items.len())
        .expect("it encodes");
    for item in items {
        w.raw_value(Wire::Message, item).expect("it encodes");
    }
    w.into_bytes()
}

fn loads<M: Model>(fields: &[(u32, Wire, &[u8])]) -> bool {
    Document::<M>::from_bytes(&part(Wire::Message, &message(fields))).is_ok()
}

#[test]
fn a_stored_field_given_twice_is_refused() {
    let id = uuid::Uuid::from_u128(5).into_bytes();
    let named = message(&[(1, Wire::Bytes, b"one")]);
    let item = message(&[(1, Wire::Fixed128, &id), (2, Wire::Message, &named)]);
    let children = list(&[&item]);
    let child = (2, Wire::List, &children[..]);
    assert!(loads::<Node>(&[child]));
    assert!(!loads::<Node>(&[child, child]), "a list");
    let name: (u32, Wire, &[u8]) = (1, Wire::Bytes, b"a");
    assert!(!loads::<Node>(&[name, name]), "a register");
    let unreadable: (u32, Wire, &[u8]) = (1, Wire::Fixed8, &[1]);
    assert!(!loads::<Node>(&[unreadable, name]), "one not readable");
    let unknown: (u32, Wire, &[u8]) = (9, Wire::Fixed8, &[1]);
    assert!(!loads::<Node>(&[unknown, unknown]), "an unknown one");
    for twice in [
        message(&[
            (1, Wire::Fixed128, &id),
            (1, Wire::Fixed128, &id),
            (2, Wire::Message, &named),
        ]),
        message(&[
            (1, Wire::Fixed128, &id),
            (2, Wire::Message, &named),
            (2, Wire::Message, &named),
        ]),
    ] {
        assert!(
            !loads::<Node>(&[(2, Wire::List, &list(&[&twice]))]),
            "a list's item"
        );
    }
}
