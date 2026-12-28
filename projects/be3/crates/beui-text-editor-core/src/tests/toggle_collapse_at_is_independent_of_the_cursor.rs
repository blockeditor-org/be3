use super::*;

#[test]
fn toggle_collapse_at_is_independent_of_the_cursor() {
    let content = "# A\nbody a\n\n# B\nbody b\n";
    let mut tester = EditorTester::with_language(content.as_bytes(), TextLanguage::Markdown);
    let b_start = content.find("# B").unwrap();

    tester.set_cursor(tester.pos(0));
    tester.execute(EditorCommand::ToggleCollapseAt(tester.pos(b_start)));
    assert_eq!(tester.folded(), [3]);

    tester.execute(EditorCommand::ToggleCollapseAt(tester.pos(b_start)));
    assert!(tester.folded().is_empty());

    tester.execute(EditorCommand::ToggleCollapseAt(
        tester.pos(content.find("body a").unwrap()),
    ));
    assert!(tester.folded().is_empty());
}
