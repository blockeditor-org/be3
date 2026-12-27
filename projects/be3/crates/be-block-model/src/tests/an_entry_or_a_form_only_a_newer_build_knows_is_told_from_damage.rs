use be_wasm_schema::{Number, Schema};
use uuid::Uuid;

use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Signs {
    names: Map<u32, String>,
    now: Latest<u32>,
    points: Series<u16>,
    title: u32,
}

/// An entry as a newer build writes it: with something more that must be understood.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
struct NewerName {
    key: u32,
    value: String,
    #[schema(critical)]
    until: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
struct NewerNow {
    key: (),
    time: u64,
    origin: Uuid,
    value: Option<u32>,
    #[schema(critical)]
    until: Option<u32>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerSigns {
    names: Vec<NewerName>,
    now: Vec<NewerNow>,
    points: Vec<u16>,
    title: u32,
}

fn read(newer: &NewerSigns) -> Option<Misread> {
    let bytes = Document::new(newer).to_bytes();
    read_bytes(&bytes)
}

fn read_bytes(bytes: &[u8]) -> Option<Misread> {
    let mut older = Document::<Signs>::from_bytes(bytes).expect("the bytes decode");
    let edit = Signs::TITLE.set(ObjectId::ROOT, &3).into();
    let locked = older.locked(&edit) == Locked::All;
    assert_eq!(locked, older.misread().is_some());
    older.apply(&edit);
    if older.misread().is_some() {
        assert_eq!(older.to_bytes(), bytes, "it is kept as it was");
    }
    older.misread()
}

/// What an entry of a map or a `Latest` holds beside its value, and how packed numbers are laid
/// out, may be a newer build's too.
#[test]
fn an_entry_or_a_form_only_a_newer_build_knows_is_told_from_damage() {
    let name = |until| NewerName {
        key: 1,
        value: "one".to_owned(),
        until,
    };
    let now = |until| NewerNow {
        time: 1,
        value: Some(2),
        until,
        ..NewerNow::default()
    };
    let signs = |names, now| NewerSigns {
        names: vec![names],
        now: vec![now],
        ..NewerSigns::default()
    };
    assert_eq!(read(&signs(name(None), now(None))), None);
    assert_eq!(read(&signs(name(Some(3)), now(None))), Some(Misread::Newer));
    assert_eq!(read(&signs(name(None), now(Some(3)))), Some(Misread::Newer));

    let points = NewerSigns {
        points: vec![0x0707, 0x0909],
        ..NewerSigns::default()
    };
    let numbers = [Number::U16 as u8, 7, 7, 9, 9];
    let mut bytes = Document::new(&points).to_bytes();
    assert_eq!(read_bytes(&bytes), None);
    let at = bytes
        .windows(numbers.len())
        .position(|window| window == numbers)
        .expect("the points are packed");
    bytes[at] = 14;
    // Nothing can be written back around it, so none of the document is read.
    assert_eq!(
        Document::<Signs>::from_bytes(&bytes).err(),
        Some(Misread::Newer)
    );
}
