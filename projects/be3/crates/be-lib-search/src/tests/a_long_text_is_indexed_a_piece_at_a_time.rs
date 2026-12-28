use super::*;

#[test]
fn a_long_text_is_indexed_a_piece_at_a_time() {
    let store = Store::default();
    let resting = Resting {
        store: &store,
        rests: Cell::new(0),
    };
    let words = 100 * crate::Rests::EVERY;
    let batch = Batch {
        put: vec![Put {
            text: Some(Text {
                name: String::new(),
                body: "word ".repeat(words as usize),
            }),
            ..put(1, 0, 1)
        }],
        ..Batch::default()
    };
    run(Index::default().apply(&resting, id(1), batch, i64::MAX)).unwrap();
    // And one after its digest.
    assert_eq!(resting.rests.get(), 100 + 1);
}
