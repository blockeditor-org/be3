use super::*;
use be_wasm_schema::{Key, Writer};

/// A mark's value as one a newer build added, holding `contents` as a message.
fn newer(contents: &[u8]) -> MarkValue {
    let mut w = Writer::new();
    w.raw_field(Key::new(40), Wire::Message, contents)
        .expect("it encodes");
    be_wasm_schema::decode(&w.into_bytes()).expect("a variant this build does not know is kept")
}

#[test]
fn a_mark_no_document_can_save_is_refused_from_an_edit_and_a_session() {
    let plain = caption("hello world", Vec::new());
    let mut inner = Writer::new();
    inner
        .raw_field(Key::new(1), Wire::Fixed8, &[7])
        .expect("it encodes");
    for (sound, value) in [
        (true, newer(&inner.into_bytes())),
        (false, newer(&[1, 2, 3])),
    ] {
        let edit = format(&plain, 1, 0..5, "bold", Some(value));
        let mut marked = plain.clone();
        marked.apply(&edit);
        assert_eq!(marked != plain, sound);
        let loaded = Document::<Caption>::from_bytes(&marked.to_bytes()).expect("it loads");
        assert_eq!(seeds(&loaded), seeds(&marked));

        // What a session's owner holds, were it to have taken the mark.
        let Some(Change::Mark { mark, .. }) = edit.0.first() else {
            panic!("formatting is a mark");
        };
        let mut owner = plain.clone();
        let place = Caption::WORDS.of(ObjectId::ROOT);
        if let Some(crate::Value::Rich(rich)) = owner.tree.value_mut(place.object, place.field) {
            rich.mark(mark.clone());
        }
        let mut follower = plain.clone();
        let adopted = follower.adopt_session_state(&owner.session_state());
        assert_eq!(adopted.is_ok(), sound);
        assert_eq!(follower != plain, sound);
    }
}
