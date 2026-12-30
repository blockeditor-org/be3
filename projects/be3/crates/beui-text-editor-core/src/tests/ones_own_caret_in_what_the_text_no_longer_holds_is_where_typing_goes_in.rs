use super::*;

#[test]
fn ones_own_caret_in_what_the_text_no_longer_holds_is_where_typing_goes_in() {
    let mut tester = EditorTester::new("hello");
    let gone = Position(Pos {
        client: 9,
        offset: 2,
    });
    tester.set_cursor(gone);
    let caret = tester.editor.cursor_positions()[0].clone();
    assert_eq!(tester.editor.position_index(gone), Some(5));
    assert_eq!(tester.editor.selection_range(&caret), Some(5..5));
    assert_eq!(tester.editor.heard_index(gone), None);

    tester.execute(EditorCommand::InsertText(b"!"));
    tester.expect_content("hello!|");
}
