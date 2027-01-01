use super::*;

#[test]
fn lines_move_past_the_ones_beside_them_and_items_with_theirs() {
    let mut tester = EditorTester::with_language("a\nb\nc", TextLanguage::PlainText);
    tester.set_cursor(tester.pos(2));
    tester.execute(EditorCommand::MoveLines(UDDirection::Down));
    tester.expect_content("a\nc\n|b");
    tester.execute(EditorCommand::MoveLines(UDDirection::Down));
    tester.expect_content("a\nc\n|b");
    tester.execute(EditorCommand::MoveLines(UDDirection::Up));
    tester.execute(EditorCommand::MoveLines(UDDirection::Up));
    tester.expect_content("|b\na\nc");

    let mut tester =
        EditorTester::with_language("- a\n  - b\n- c\n  - d\n\nText\n", TextLanguage::Markdown);
    tester.set_cursor(tester.pos(8));
    tester.execute(EditorCommand::MoveLines(UDDirection::Down));
    tester.expect_content("- a\n- c\n  - |b\n  - d\n\nText\n");
    tester.execute(EditorCommand::MoveLines(UDDirection::Down));
    tester.expect_content("- a\n- c\n  - d\n  - |b\n\nText\n");
    tester.execute(EditorCommand::MoveLines(UDDirection::Down));
    tester.expect_content("- a\n- c\n  - d\n  - |b\n\nText\n");
    tester.set_cursor(tester.pos(6));
    tester.execute(EditorCommand::MoveLines(UDDirection::Up));
    tester.expect_content("- |c\n  - d\n  - b\n- a\n\nText\n");
}
