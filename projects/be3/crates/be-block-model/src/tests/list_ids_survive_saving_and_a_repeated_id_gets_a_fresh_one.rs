use super::*;
use be_wasm_schema::{Items, Reader, Writer};

/// `stored`, a board encoded alone, with its first column there again after the others.
fn with_a_column_twice(stored: &[u8]) -> Vec<u8> {
    let mut out = Writer::new();
    let (_, _, fields) = Reader::new(stored).raw_field().expect("a message");
    let mut reader = Reader::new(fields);
    while !reader.is_empty() {
        let (key, wire, contents) = reader.raw_field().expect("a field");
        if wire != Wire::List {
            out.raw_field(key, wire, contents);
            continue;
        }
        let columns = Items::of(contents).expect("a list");
        let first = Reader::new(columns.bytes)
            .raw_value(Wire::Message)
            .expect("a column");
        let mut items = Writer::new();
        items.list_header(Wire::Message, columns.count + 1);
        items.bytes(columns.bytes);
        items.raw_value(Wire::Message, first);
        out.raw_field(key, wire, &items.into_bytes());
    }
    part(Wire::Message, &out.into_bytes())
}

#[test]
fn list_ids_survive_saving_and_a_repeated_id_gets_a_fresh_one() {
    let document = board();
    let (todo, _, write) = ids(&document);
    let stored = crate::read_stored(&document.to_bytes()).expect("the bytes read");
    let twice = with_a_column_twice(&stored);

    let reloaded = Document::<Board>::from_bytes(&twice).expect("the bytes decode");
    let reloaded_ids: Vec<ObjectId> = reloaded.root().columns.iter().map(|held| held.id).collect();
    assert_eq!(reloaded_ids.len(), 3);
    assert_eq!(reloaded_ids[0], todo);
    assert_ne!(reloaded_ids[2], todo);
    assert_eq!(reloaded.root().columns[0].cards[0].id, write);
    assert_ne!(reloaded.root().columns[2].cards[0].id, write);
    assert_eq!(
        columns(&reloaded),
        owned(&[
            ("Todo", &["write", "review"]),
            ("Done", &[]),
            ("Todo", &["write", "review"])
        ])
    );
}
