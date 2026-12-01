use super::*;
use crate::frozen::{Record, verdict};

/// The record a frozen type's test asks for, from its message.
fn asked(message: &str) -> String {
    message.split_once("\n\n").expect("a record").1.to_owned()
}

#[test]
fn a_frozen_type_is_checked_against_its_record() {
    // With no record, the test says what to record.
    let message = verdict::<PersonV1>(None).unwrap_err();
    assert!(message.contains("has no record of it"), "{message}");
    let record = asked(&message);
    assert!(record.starts_with("frozen be_wasm_schema::tests::PersonV1\n  golden "));
    assert_eq!(verdict::<PersonV1>(Some(&record)), Ok(()));

    // A change older builds still read asks for the record again, keeping the golden bytes
    // of before as older.
    let renamed = record
        .replace(
            "frozen be_wasm_schema::tests::PersonV1",
            "frozen be_wasm_schema::tests::PersonV2",
        )
        .replace(
            "struct be_wasm_schema::tests::PersonV1",
            "struct be_wasm_schema::tests::PersonV2",
        );
    let message = verdict::<PersonV2>(Some(&renamed)).unwrap_err();
    assert!(
        message.contains("changed in a way older builds still read"),
        "{message}"
    );
    let again = Record::parse(&asked(&message)).unwrap();
    let before = Record::parse(&record).unwrap();
    assert_eq!(again.older, before.golden);
    assert_eq!(verdict::<PersonV2>(Some(&again.to_text())), Ok(()));
    // It keeps the descriptor the type froze with, which reads back.
    let froze = Record::parse(&renamed).unwrap().descriptor;
    assert_eq!(again.first, Some(froze));
    assert_eq!(Record::parse(&again.to_text()).unwrap(), again);

    // A build is checked against the first descriptor as well as the last.
    let mut widened_first = again.clone();
    let first = widened_first.first.as_mut().unwrap();
    let Some(Definition::Struct { fields, .. }) =
        first.definitions.get_mut("be_wasm_schema::tests::PersonV2")
    else {
        panic!("a struct");
    };
    fields[1].shape = Some(Shape::U64);
    let message = verdict::<PersonV2>(Some(&widened_first.to_text())).unwrap_err();
    assert!(
        message.contains(
            "since it froze: be_wasm_schema::tests::PersonV2.age was `u64` and cannot become `u32`"
        ),
        "{message}"
    );

    // A type that moved (another path) and changed keeps its first descriptor at the path it
    // had, and the record it asks for passes.
    let message = verdict::<PersonV2>(Some(&record)).unwrap_err();
    assert!(
        message.contains("changed in a way older builds still read"),
        "{message}"
    );
    let moved = Record::parse(&asked(&message)).unwrap();
    assert_eq!(moved.path, "be_wasm_schema::tests::PersonV2");
    let first = moved.first.as_ref().expect("the first descriptor");
    assert_eq!(
        first.root,
        Shape::Named("be_wasm_schema::tests::PersonV1".into())
    );
    assert_eq!(Record::parse(&moved.to_text()).unwrap(), moved);
    assert_eq!(verdict::<PersonV2>(Some(&moved.to_text())), Ok(()));

    // One they could not read is refused.
    let message = verdict::<PersonV1>(Some(&again.to_text())).unwrap_err();
    assert!(message.contains("older builds could not read"), "{message}");
}
