use super::*;

#[test]
fn tab_on_items_and_other_lines_does_to_each_what_it_does_alone() {
    let text = "- a\n- b\n  - c\n\nwords\n\n1. d\n2. e\n";
    let mut tester = EditorTester::with_language(text, TextLanguage::Markdown);
    tester.execute(EditorCommand::SetIndentation(TextIndentation::Spaces {
        width: 2,
    }));
    let (anchor, focus) = (tester.pos(6), tester.pos(text.len() - 1));
    tester.execute(EditorCommand::SetSelection { anchor, focus });
    tester.execute(EditorCommand::IndentSelection(LRDirection::Right));
    assert_eq!(
        String::from_utf8(tester.bytes()).unwrap(),
        "- a\n  - b\n    - c\n\n  words\n  \n1. d\n2. e\n"
    );
    tester.execute(EditorCommand::Undo);
    assert_eq!(tester.bytes(), text.as_bytes(), "all of it is one step");
}
