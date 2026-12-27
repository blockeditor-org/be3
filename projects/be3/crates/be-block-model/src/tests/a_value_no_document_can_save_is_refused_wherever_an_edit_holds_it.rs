use super::*;

use crate::stored::{encode, encode_item};
use crate::{Encoded, Kept, KeptField, Latest, Object, Place, Stamped, Value};
use be_wasm_schema::{Key, Writer};

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Mixed {
    name: String,
    table: Map<u32, String>,
    seen: LatestMap<u32, String>,
    now: Latest<u32>,
    note: RichText,
    log: Series<u32>,
    names: Series<String>,
    cells: Grid<[u8; 1]>,
    under: List<Mixed>,
}

/// `contents` as the one field of a value, which an edit's bytes are.
fn field(wire: Wire, contents: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.raw_field(Key::new(1), wire, contents)
        .expect("it encodes");
    w.into_bytes()
}

/// Lists in lists, `levels` of them.
fn nested(levels: usize) -> Vec<u8> {
    let mut contents = Vec::new();
    let mut wire = Wire::Empty;
    for _ in 0..levels {
        let mut w = Writer::new();
        w.list_header(wire, 1).expect("it encodes");
        w.raw_value(wire, &contents).expect("it encodes");
        (contents, wire) = (w.into_bytes(), Wire::List);
    }
    field(wire, &contents)
}

fn list(wire: Wire, count: usize, items: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.list_header(wire, count).expect("it encodes");
    w.bytes(items);
    field(Wire::List, &w.into_bytes())
}

/// Bytes of no value, each by what is wrong with it.
fn unsound() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("no field", vec![0xff]),
        ("a message of junk", field(Wire::Message, &[1, 2, 3])),
        (
            "a long message of junk",
            field(Wire::Message, &[0xff; 40_000]),
        ),
        (
            "parts",
            field(Wire::Parts, &names(Wire::Bytes, &[b"nowhere"])),
        ),
        (
            "parts in a message",
            field(
                Wire::Message,
                &field(Wire::Parts, &names(Wire::Bytes, &[b"nowhere"])),
            ),
        ),
        ("a list that claims more", list(Wire::Fixed32, 9, &[0; 4])),
        (
            "a list of nothings with bytes after it",
            list(Wire::Empty, 1, &[7; 40_000]),
        ),
        ("values nested without end", nested(200)),
        ("two fields", [encode(&1_u32), encode(&2_u32)].concat()),
        ("another field than the first", {
            let mut w = Writer::new();
            w.raw_field(Key::new(2), Wire::Fixed8, &[1])
                .expect("it encodes");
            w.into_bytes()
        }),
    ]
}

/// Every change that can hold `bytes`, by where it holds them.
fn holding(bytes: &[u8]) -> Vec<(&'static str, Change)> {
    let bytes = || Encoded::from(bytes);
    let object = ObjectId::ROOT;
    let place = Mixed::UNDER.of(object);
    let stamped = |value| Stamped {
        value,
        stamp: stamp(1, 1),
    };
    let series = |op| Change::Series {
        object,
        field: Mixed::NAMES.of(object).field,
        op,
    };
    let inserted = |at: Place, value| {
        let mut fields = Mixed::blank();
        fields[usize::from(at.field)] = value;
        Change::Insert {
            place,
            anchor: Anchor::End,
            client: ALICE,
            objects: vec![(ObjectId::new(), Object::new(Some(place), fields))],
        }
    };
    let field = |at: Place| at.field;
    let (name, table, seen, now) = (
        field(Mixed::NAME.of(object)),
        field(Mixed::TABLE.of(object)),
        field(Mixed::SEEN.of(object)),
        field(Mixed::NOW.of(object)),
    );
    let mut kept = Object::new(Some(place), Mixed::blank());
    kept.kept = Kept {
        fields: [(
            40,
            KeptField {
                bytes: bytes(),
                locks: false,
            },
        )]
        .into(),
    };
    vec![
        (
            "a set",
            Change::Set {
                object,
                field: name,
                value: bytes(),
            },
        ),
        (
            "a conditional set",
            Change::SetIf {
                object,
                field: name,
                expected: Encoded::default(),
                value: bytes(),
            },
        ),
        (
            "a put",
            Change::Put {
                object,
                field: table,
                key: encode(&1_u32),
                value: Some(bytes()),
            },
        ),
        (
            "a put's key",
            Change::Put {
                object,
                field: table,
                key: bytes(),
                value: Some(encode(&"a".to_owned())),
            },
        ),
        (
            "a conditional put",
            Change::PutIf {
                object,
                field: table,
                key: encode(&1_u32),
                expected: None,
                value: Some(bytes()),
            },
        ),
        (
            "a stamp",
            Change::Stamp {
                object,
                field: now,
                key: Encoded::default(),
                stamped: stamped(Some(bytes())),
            },
        ),
        (
            "a stamp's key",
            Change::Stamp {
                object,
                field: seen,
                key: bytes(),
                stamped: stamped(Some(encode_item(&"a".to_owned()))),
            },
        ),
        (
            "an insert into a series",
            series(SeqOp::Insert {
                client: ALICE,
                start: 0,
                after: None,
                items: vec![bytes()],
            }),
        ),
        (
            "an inserted object's register",
            inserted(Mixed::NAME.of(object), Value::Register(bytes())),
        ),
        (
            "an inserted object's map",
            inserted(
                Mixed::TABLE.of(object),
                Value::Map([(encode(&1_u32), bytes())].into()),
            ),
        ),
        (
            "an inserted object's latest map",
            inserted(
                Mixed::SEEN.of(object),
                Value::Latest([(encode(&1_u32), stamped(Some(bytes())))].into()),
            ),
        ),
        (
            "an inserted object's series",
            inserted(
                Mixed::NAMES.of(object),
                Value::Series(Box::new(crate::Sequence::from_items(vec![bytes()]))),
            ),
        ),
        (
            "what an inserted object keeps for a newer build",
            Change::Insert {
                place,
                anchor: Anchor::End,
                client: ALICE,
                objects: vec![(ObjectId::new(), kept)],
            },
        ),
    ]
}

/// Values of another kind than what holds them, which would be saved as something else, and a
/// grid larger than one loads.
fn misplaced() -> Vec<(&'static str, Change)> {
    let object = ObjectId::ROOT;
    let place = Mixed::UNDER.of(object);
    let insert = |field, items| Change::Series {
        object,
        field,
        op: SeqOp::Insert {
            client: ALICE,
            start: 0,
            after: None,
            items,
        },
    };
    let mut swapped = Mixed::blank();
    swapped.swap(0, 1);
    let mut longer = Mixed::blank();
    longer.push(Value::Register(Encoded::default()));
    let mut large = Mixed::blank();
    let grid = large
        .iter_mut()
        .find(|value| matches!(value, Value::Grid(_)))
        .expect("it holds a grid");
    *grid = Value::Grid(crate::grid::Cells::blank(1, Bounds::new(0, 0, 0, u32::MAX)));
    let of = |fields| Change::Insert {
        place,
        anchor: Anchor::End,
        client: ALICE,
        objects: vec![(ObjectId::new(), Object::new(Some(place), fields))],
    };
    vec![
        (
            "text among numbers",
            insert(
                Mixed::LOG.of(object).field,
                vec![encode_item(&"a".to_owned())],
            ),
        ),
        (
            "a number of another size",
            insert(Mixed::LOG.of(object).field, vec![encode_item(&1_u64)]),
        ),
        (
            "nothing among numbers",
            insert(Mixed::LOG.of(object).field, vec![Encoded::default()]),
        ),
        ("an object's fields out of order", of(swapped)),
        ("an object with a field too many", of(longer)),
        ("an object with a grid too large", of(large)),
    ]
}

#[test]
fn a_value_no_document_can_save_is_refused_wherever_an_edit_holds_it() {
    let empty = Document::<Mixed>::default();
    for (place, change) in holding(&encode_item(&"fine".to_owned())) {
        let mut document = empty.clone();
        document.apply(&change.into());
        assert_ne!(document, empty, "{place} takes a sound value");
        let loaded =
            Document::from_bytes(&document.to_bytes()).unwrap_or_else(|_| panic!("{place} loads"));
        assert_eq!(document, loaded, "{place}");
    }
    let unsound = unsound().into_iter().flat_map(|(what, bytes)| {
        holding(&bytes)
            .into_iter()
            .map(move |(place, change)| (format!("{what} in {place}"), change))
    });
    let misplaced = misplaced()
        .into_iter()
        .map(|(what, change)| (what.to_owned(), change));
    for (what, change) in unsound.chain(misplaced) {
        let edit = Edit::from(change);
        let mut document = empty.clone();
        assert!(document.step(&edit).is_none(), "{what}");
        document.apply(&edit);
        assert_eq!(document, empty, "{what}");
        assert_eq!(document.to_bytes(), empty.to_bytes(), "{what}");
    }
}
