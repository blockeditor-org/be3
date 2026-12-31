use super::*;

#[test]
fn the_blank_lines_between_items_go_with_the_one_that_moves() {
    let mut tester =
        EditorTester::with_language("Text\n\n- a\n\n- b\n\n- c\n\nMore", TextLanguage::Markdown);
    move_item(&mut tester, "- c", "- a", 0);
    assert_eq!(tester.bytes(), b"Text\n\n- c\n\n- a\n\n- b\n\nMore");
    move_item(&mut tester, "- c", "\nMore", 0);
    assert_eq!(tester.bytes(), b"Text\n\n- a\n\n- b\n\n- c\n\nMore");
    move_item(&mut tester, "- a", "- c", 0);
    assert_eq!(tester.bytes(), b"Text\n\n- b\n\n- a\n\n- c\n\nMore");
}
