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
    let renamed = record.replace("frozen be_wasm_schema::tests::PersonV1", "frozen be_wasm_schema::tests::PersonV2").replace("struct be_wasm_schema::tests::PersonV1", "struct be_wasm_schema::tests::PersonV2");
    let message = verdict::<PersonV2>(Some(&renamed)).unwrap_err();
    assert!(message.contains("changed in a way older builds still read"), "{message}");
    let again = Record::parse(&asked(&message)).unwrap();
    let before = Record::parse(&record).unwrap();
    assert_eq!(again.older, before.golden);
    assert_eq!(verdict::<PersonV2>(Some(&again.to_text())), Ok(()));

    // One they could not read is refused.
    let message = verdict::<PersonV1>(Some(&again.to_text())).unwrap_err();
    assert!(message.contains("older builds could not read"), "{message}");
}
