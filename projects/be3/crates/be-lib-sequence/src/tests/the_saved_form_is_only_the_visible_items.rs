use super::*;

#[test]
fn the_saved_form_is_only_the_visible_items() {
    let mut sequence = loaded("hello");
    typed(&mut sequence, ALICE, 5, "!");
    let delete = sequence.delete(0..1).expect("there is something to delete");
    applied(&mut sequence, &delete);

    let saved = be_wasm_schema::encode(&sequence).expect("the sequence encodes");
    let reloaded: Sequence<u8> = be_wasm_schema::decode(&saved).expect("the sequence decodes");

    assert_eq!(
        saved,
        be_wasm_schema::encode(&b"ello!".to_vec()).expect("the bytes encode")
    );
    assert_eq!(reloaded, sequence);
    assert!(reloaded.is_fresh());
}
