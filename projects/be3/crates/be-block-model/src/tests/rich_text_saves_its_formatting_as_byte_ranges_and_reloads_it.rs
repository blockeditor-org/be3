use super::*;

#[test]
fn rich_text_saves_its_formatting_as_byte_ranges_and_reloads_it() {
    let document = caption("Title\nsome bold words", vec![heading(0..5), bold(11..15)]);

    let stored = crate::read_stored(&document.to_bytes()).expect("the bytes read");
    let dumped = be_wasm_schema::dump_as::<Caption>(&stored).expect("it dumps");
    for held in ["bold", "1 2: 15", "heading", "1 2: 5"] {
        assert!(
            dumped.contains(held),
            "a mark is saved as a range of the text's bytes: {dumped}"
        );
    }

    let reloaded = Document::<Caption>::from_bytes(&document.to_bytes()).expect("the bytes decode");
    assert_eq!(reloaded, document);
    assert_eq!(seeds(&reloaded), vec![bold(11..15), heading(0..5)]);
    let formats = reloaded
        .rich(ObjectId::ROOT, Caption::WORDS)
        .expect("the caption has words")
        .formats();
    assert_eq!(
        formats.blocks[0].props.get("heading"),
        Some(&MarkValue::Int(1))
    );
    assert!(
        formats
            .marks_at(12)
            .is_some_and(|marks| marks.has("bold", &MarkValue::Bool(true)))
    );
    assert!(formats.marks_at(9).is_some_and(|marks| marks.is_empty()));
}
