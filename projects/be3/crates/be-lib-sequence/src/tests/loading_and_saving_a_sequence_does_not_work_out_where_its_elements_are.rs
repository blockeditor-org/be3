use super::*;

/// A document holds many sequences and few are edited, so opening one and saving it must leave
/// theirs as they were loaded.
#[test]
fn loading_and_saving_a_sequence_does_not_work_out_where_its_elements_are() {
    let saved = be_wasm_schema::encode(&Sequence::from_items(b"loaded".to_vec())).unwrap();
    let sequence: Sequence<u8> = be_wasm_schema::decode(&saved).unwrap();
    assert_eq!(sequence.items(), b"loaded");
    assert_eq!(&*sequence.visible(), b"loaded");
    assert_eq!(sequence.iter().count(), 6);
    assert_eq!(sequence.len(), 6);
    assert_eq!(sequence.runs().count(), 1);
    assert_eq!(sequence.fragment_count(), 1);
    assert_eq!(sequence.next_offset(LOADED), 6);
    assert!(sequence.is_fresh());
    assert_eq!(be_wasm_schema::encode(&sequence).unwrap(), saved);
    let state = be_wasm_schema::encode(&sequence.state()).unwrap();
    assert!(sequence.places.get().is_none());

    sequence.pos(0).unwrap();
    assert!(sequence.places.get().is_some());
    assert_eq!(be_wasm_schema::encode(&sequence.state()).unwrap(), state);
}
