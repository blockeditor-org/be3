use super::*;

#[test]
fn an_item_moved_deeper_takes_its_parents_indentation() {
    let moved = |text: &str, item: &str, to: &str, depth| {
        let mut tester = EditorTester::with_language(text, TextLanguage::Markdown);
        move_item(&mut tester, item, to, depth);
        String::from_utf8(tester.bytes()).unwrap()
    };
    assert_eq!(
        moved("- one\n- two\n  - under\n", "- two", "- two", 1),
        "- one\n  - two\n    - under\n"
    );
    assert_eq!(
        moved("- a\n    - b\n- c\n", "- c", "", 1),
        "- a\n    - b\n    - c\n"
    );
    assert_eq!(moved("1. a\n2. b\n", "2. b", "2. b", 1), "1. a\n   1. b\n");
    assert_eq!(
        moved("- a\n  - b\n    - c\n- d\n", "    - c", "- d", 0),
        "- a\n  - b\n- c\n- d\n"
    );

    let mut tester = EditorTester::with_language("- a\n- b\n", TextLanguage::Markdown);
    tester.execute(EditorCommand::SetIndentation(TextIndentation::Tabs));
    move_item(&mut tester, "- b", "- b", 1);
    assert_eq!(tester.bytes(), b"- a\n\t- b\n");
}
