use super::*;

#[test]
fn changes_since_a_revision_are_told_apart() {
    let mut tester = EditorTester::with_language(b"hello world", TextLanguage::Markdown);
    let start = tester.editor.document().revision();

    tester.set_cursor(tester.pos(5));
    tester.execute(EditorCommand::InsertText(b","));
    tester.set_cursor(tester.pos(0));
    tester.execute(EditorCommand::InsertText(b"Oh "));
    let document = tester.editor.document();

    let mut told = TextChanges::replace(5, 0, 1);
    told.then(&TextChanges::replace(0, 0, 3));
    assert_eq!(told.iter().count(), 2);
    assert_eq!(document.changes_since(start), Some(told));
    assert_eq!(
        document.changes_since(document.revision()),
        Some(TextChanges::NONE)
    );
    document.set_language(TextLanguage::Rust);
    assert_eq!(document.changes_since(start), None);
}
