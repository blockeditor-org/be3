use super::*;

#[test]
fn collapse_and_uncollapse_affect_touched_lines() {
    let content = "# A\nbody a\n\n# B\nbody b\n";
    let mut tester = EditorTester::with_language(content.as_bytes(), TextLanguage::Markdown);
    let a_start = 0;
    let b_start = content.find("# B").unwrap();

    tester.set_cursor(tester.pos(content.find("body a").unwrap()));
    tester.execute(EditorCommand::Collapse);
    assert!(tester.folded().is_empty());

    tester.execute(EditorCommand::SetSelection {
        anchor: tester.pos(a_start),
        focus: tester.pos(b_start + "# B".len()),
    });
    tester.execute(EditorCommand::Collapse);
    assert_eq!(tester.folded(), [0, 3]);

    tester.execute(EditorCommand::Collapse);
    tester.set_cursor(tester.pos(a_start));
    tester.execute(EditorCommand::Uncollapse);
    assert_eq!(tester.folded(), [3]);
}
