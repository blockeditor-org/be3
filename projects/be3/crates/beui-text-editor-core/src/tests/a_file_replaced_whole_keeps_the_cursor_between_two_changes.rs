use super::*;

/// A number regrouped as it is typed into: the cursor stays after the digit typed, though each
/// space beside it moved.
#[test]
fn a_file_replaced_whole_keeps_the_cursor_between_two_changes() {
    let mut tester = EditorTester::with_language(b"1234 5678 9012", TextLanguage::Markdown);
    tester.set_cursor(tester.pos(4));
    tester.execute(EditorCommand::InsertText(b"0"));
    tester.expect_content(b"12340| 5678 9012");
    tester.execute(EditorCommand::ReplaceWholeFile(b"1234 0567 8901 2"));
    tester.expect_content(b"1234 0|567 8901 2");
    tester.execute(EditorCommand::Undo);
    tester.expect_content(b"12340| 5678 9012");
}
