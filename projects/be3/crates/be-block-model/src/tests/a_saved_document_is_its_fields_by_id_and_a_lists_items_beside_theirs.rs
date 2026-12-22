use super::*;
use be_wasm_schema::{Key, Reader};

/// A message's fields: each one's id, wire type and contents.
fn fields(message: &[u8]) -> Vec<(u32, Wire, &[u8])> {
    let mut reader = Reader::new(message);
    let mut fields = Vec::new();
    while !reader.is_empty() {
        let (Key { id, .. }, wire, contents) = reader.raw_field().expect("a field");
        fields.push((id, wire, contents));
    }
    fields
}

#[test]
fn a_saved_document_is_its_fields_by_id_and_a_lists_items_beside_theirs() {
    let document = board();
    let (todo, done, _) = ids(&document);
    let stored = crate::read_stored(&document.to_bytes()).expect("the bytes read");

    let [title, columns] = fields(&stored)[..] else {
        panic!("a count still 0 is left out");
    };
    assert_eq!(title, (1, Wire::Bytes, b"Plan".as_slice()));
    assert_eq!((columns.0, columns.1), (3, Wire::List));
    assert_eq!(columns.2[..5], [Wire::Message as u8, 2, 0, 0, 0]);
    let mut items = Reader::new(&columns.2[5..]);
    for id in [todo, done] {
        let item = items.raw_value(Wire::Message).expect("an item");
        let held = fields(item);
        assert_eq!(
            held[0],
            (1, Wire::Fixed128, id.as_uuid().as_bytes().as_slice())
        );
        assert_eq!((held[1].0, held[1].1), (2, Wire::Message));
    }
    assert!(items.is_empty());

    let reloaded = Document::<Board>::from_bytes(&document.to_bytes()).expect("the bytes decode");
    assert_eq!(ids(&reloaded), ids(&document));
    assert_eq!(reloaded, document);
}
