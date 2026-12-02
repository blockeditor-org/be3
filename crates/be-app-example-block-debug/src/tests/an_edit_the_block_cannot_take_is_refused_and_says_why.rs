use super::*;

/// The document's kind, which says how the rest reads.
const KIND: &str = "block-debug.content.3.0";

/// An object's kind never opens for editing, and a value its type cannot hold (text where the
/// counter keeps a number) is refused: the block keeps what it held, and a banner says why
/// until dismissed.
#[test]
fn an_edit_the_block_cannot_take_is_refused_and_says_why() {
    let mut test = editor();
    test.click("block-debug.warning.dismiss");
    test.run();
    assert!(row_says(&test, KIND, "$kind"), "the kind is shown");
    test.double_click(row(KIND).as_str());
    test.run();
    assert!(
        !test.shown(&format!("{KIND}.rename")),
        "the kind does not open for editing"
    );

    test.double_click(row(COUNT).as_str());
    test.run();
    test.key(Key::A, Modifiers::CTRL);
    test.type_text("\"twelve\"");
    test.key(Key::Enter, Modifiers::NONE);
    test.run();
    test.run();
    assert!(test.shown("block-debug.refused"), "the refusal is shown");
    assert!(says(&test, "That change was not made"), "and says why");
    assert_eq!(
        test.content::<CounterContent>(None).root().value(),
        3,
        "the block keeps what it held"
    );
    test.snapshot("an_edit_the_block_cannot_take_is_refused");
    test.click("block-debug.refused.dismiss");
    test.run();
    assert!(!test.shown("block-debug.refused"), "dismissed, the banner goes");
}
