use super::*;

#[test]
fn collapsed_section_reveals_temporarily_around_the_cursor() {
    let content = "# A\nbody a1\nbody a2\n# B\nbody b\n";
    let mut tester = EditorTester::with_language(content.as_bytes(), TextLanguage::Markdown);

    tester.set_cursor(tester.pos(0));
    tester.execute(EditorCommand::Collapse);
    assert_eq!(tester.folded(), [0]);

    tester.execute(EditorCommand::Find {
        text: "a2",
        case_sensitive: false,
        direction: FindDirection::Next,
    });
    assert!(tester.folded().is_empty());

    tester.set_cursor(tester.pos(0));
    assert_eq!(tester.folded(), [0]);
}
