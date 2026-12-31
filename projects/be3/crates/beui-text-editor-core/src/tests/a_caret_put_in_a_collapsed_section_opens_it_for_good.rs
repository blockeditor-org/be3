use super::*;

#[test]
fn a_caret_put_in_a_collapsed_section_opens_it_for_good() {
    let content = "# A\nbody a1\nbody a2\n# B\nbody b";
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
    assert!(tester.folded().is_empty(), "nothing shifts as it leaves");

    // None that only takes it with the rest does.
    tester.execute(EditorCommand::SelectAll);
    tester.execute(EditorCommand::Collapse);
    assert_eq!(tester.folded(), [0, 3]);
    let to_the_end = |mode| EditorCommand::MoveCursorLeftRight {
        direction: LRDirection::Right,
        mode,
        stop: CursorLeftRightStop::Document,
    };
    for mode in [MoveMode::Select, MoveMode::Move] {
        tester.set_cursor(tester.pos(0));
        tester.execute(to_the_end(mode));
        assert_eq!(tester.folded(), [0, 3]);
    }
    tester.expect_content("# A\nbody a1\nbody a2\n# B|\nbody b");
    tester.execute(EditorCommand::SelectAll);
    assert_eq!(tester.folded(), [0, 3]);
}
