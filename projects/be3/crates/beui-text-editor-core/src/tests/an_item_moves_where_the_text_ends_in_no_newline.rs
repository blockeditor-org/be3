use super::*;

#[test]
fn an_item_moves_where_the_text_ends_in_no_newline() {
    let mut tester = EditorTester::with_language("- one\n- two\n- three", TextLanguage::Markdown);
    tester.set_cursor(tester.pos(19));
    move_item(&mut tester, "- three", "- one", 0);
    tester.expect_content("- three|\n- one\n- two");
    move_item(&mut tester, "- three", "", 0);
    tester.expect_content("- one\n- two\n- three|");
    move_item(&mut tester, "- one", "", 0);
    tester.expect_content("- two\n- three|\n- one");
}
