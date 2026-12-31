use super::*;

#[test]
fn an_item_with_nothing_in_it_yet_goes_deeper_and_back_as_one_with_words() {
    let (right, left) = (LRDirection::Right, LRDirection::Left);
    for (text, empty, under, typed) in [
        ("- a", "- a\n- ", "- a\n  - ", "- a\n  - x"),
        ("1. a", "1. a\n2. ", "1. a\n   1. ", "1. a\n   1. x"),
        (
            "- [x] a",
            "- [x] a\n- [ ] ",
            "- [x] a\n  - [ ] ",
            "- [x] a\n  - [ ] x",
        ),
        (
            "- a\n  - b",
            "- a\n  - b\n  - ",
            "- a\n  - b\n    - ",
            "- a\n  - b\n    - x",
        ),
    ] {
        let mut tester = EditorTester::with_language(text, TextLanguage::Markdown);
        tester.execute(EditorCommand::SetIndentation(TextIndentation::Spaces {
            width: 2,
        }));
        let words = |tester: &EditorTester| String::from_utf8(tester.bytes()).unwrap();
        tester.set_cursor(tester.pos(text.len()));
        tester.execute(EditorCommand::Newline);
        assert_eq!(words(&tester), empty);
        for _ in 0..3 {
            tester.execute(EditorCommand::IndentSelection(right));
            assert_eq!(words(&tester), under, "no deeper than under the one above");
        }
        tester.execute(EditorCommand::IndentSelection(left));
        assert_eq!(words(&tester), empty, "back as it was");
        tester.execute(EditorCommand::IndentSelection(right));
        tester.execute(EditorCommand::InsertText(b"x"));
        assert_eq!(words(&tester), typed);
        tester.execute(EditorCommand::IndentSelection(right));
        assert_eq!(words(&tester), typed);
    }

    let text = "- a\n- \n- b\n";
    let mut tester = EditorTester::with_language(text, TextLanguage::Markdown);
    move_item(&mut tester, "- \n", "- \n", 1);
    assert_eq!(tester.bytes(), b"- a\n  - \n- b\n");
    let item = tester.editor.list_item(1).expect("it is an item");
    assert_eq!((item.lines, item.depth), (1..2, 1));
    move_item(&mut tester, "  - \n", "- b", 0);
    assert_eq!(tester.bytes(), text.as_bytes());
}
