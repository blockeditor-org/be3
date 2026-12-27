use super::*;
use be_wasm_schema::{Key, Writer};

/// A document's bytes: a field, the field `b` tells of, and another.
fn document(b: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut w = Writer::new();
    w.raw_field(Key::new(1), Wire::Bytes, b"before").unwrap();
    b(&mut w);
    w.raw_field(Key::new(3), Wire::Bytes, b"after").unwrap();
    part(Wire::Message, &w.into_bytes())
}

#[test]
fn a_message_of_no_fields_is_read_as_nothing() {
    let nothing = document(|w| w.raw_field(Key::new(2), Wire::Empty, &[]).unwrap());
    let empty = document(|w| w.bytes(&[0x80 | Wire::Message as u8, 1, 0, 0, 0, 0]));
    assert_ne!(empty, nothing);
    let read = |bytes: &[u8]| crate::parts::read(bytes).unwrap();
    assert_eq!(read(&empty), read(&nothing));
}
