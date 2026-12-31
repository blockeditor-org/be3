use super::*;

#[test]
fn enter_in_a_nested_item_indents_the_next_as_that_line_is() {
    for (text, made) in [
        ("1. a\n   1. b", "1. a\n   1. b\n   2. "),
        ("- a\n\t- b", "- a\n\t- b\n\t- "),
    ] {
        let mut tester = EditorTester::with_language(text, TextLanguage::Markdown);
        tester.set_cursor(tester.pos(text.len()));
        tester.execute(EditorCommand::Newline);
        assert_eq!(String::from_utf8(tester.bytes()).unwrap(), made);
    }
}
