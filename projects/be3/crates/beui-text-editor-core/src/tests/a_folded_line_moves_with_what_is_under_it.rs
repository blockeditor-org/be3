use super::*;

#[test]
fn a_folded_line_moves_with_what_is_under_it() {
    let mut tester = EditorTester::with_language("a\n  under a\nb\nc", TextLanguage::PlainText);
    tester.set_cursor(tester.pos(0));
    tester.execute(EditorCommand::ToggleCollapseAt(tester.pos(0)));
    tester.execute(EditorCommand::MoveLines(UDDirection::Down));
    assert_eq!(tester.bytes(), b"b\na\n  under a\nc");
    assert_eq!(tester.folded(), [1], "and stays folded");
}
