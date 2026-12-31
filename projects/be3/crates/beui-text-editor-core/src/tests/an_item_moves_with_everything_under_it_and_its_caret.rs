use super::*;

#[test]
fn an_item_moves_with_everything_under_it_and_its_caret() {
    let mut tester = EditorTester::with_language(
        "- one\n- two\n  more of two\n  - [x] under two\n- three\n",
        TextLanguage::Markdown,
    );
    tester.set_cursor(tester.pos(10));
    move_item(&mut tester, "- two", "", 0);
    tester.expect_content("- one\n- three\n- tw|o\n  more of two\n  - [x] under two\n");
    move_item(&mut tester, "- two", "- one", 0);
    tester.expect_content("- tw|o\n  more of two\n  - [x] under two\n- one\n- three\n");

    tester.execute(EditorCommand::Undo);
    tester.execute(EditorCommand::Undo);
    tester.expect_content("- one\n- tw|o\n  more of two\n  - [x] under two\n- three\n");
    tester.execute(EditorCommand::Redo);
    assert_eq!(
        tester.bytes(),
        b"- one\n- three\n- two\n  more of two\n  - [x] under two\n"
    );
}
