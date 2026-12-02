use super::*;

/// Once the warning is dismissed, a value double-clicked opens for editing beside its key, and
/// what is typed reaches the block as an edit of its type's own: the counter holds it.
#[test]
fn a_value_changed_in_place_reaches_the_block_as_an_edit() {
    let mut test = editor();
    test.click("block-debug.warning.dismiss");
    test.run();
    test.double_click(row(COUNT).as_str());
    test.run();
    let field = format!("{COUNT}.rename");
    assert!(test.shown(&field), "the value opens for editing");
    assert!(says(&test, "count"), "its key stays beside the field");
    test.snapshot("a_value_being_changed_in_place");
    test.key(Key::A, Modifiers::CTRL);
    test.type_text("12");
    test.key(Key::Enter, Modifiers::NONE);
    test.run();
    assert_eq!(
        test.content::<CounterContent>(None).root().value(),
        12,
        "the block holds the new value"
    );
    test.run();
    assert!(row_says(&test, COUNT, "12"), "the view shows it");
}
