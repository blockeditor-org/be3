use super::*;

/// What a file replaced whole changes starts and ends between characters, though the two there
/// begin with the same byte.
#[test]
fn a_file_replaced_whole_changes_between_characters() {
    let mut tester =
        EditorTester::with_language("caf\u{e9} au lait".as_bytes(), TextLanguage::Markdown);
    let start = tester.editor.document().revision();
    tester.execute(EditorCommand::ReplaceWholeFile(
        "caf\u{e8} au lait".as_bytes(),
    ));
    assert_eq!(tester.bytes(), "caf\u{e8} au lait".as_bytes());
    assert_eq!(
        tester.editor.document().changes_since(start),
        Some(TextChange {
            start: 3,
            old_end: 5,
            new_end: 5,
        })
    );
}
