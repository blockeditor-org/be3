use super::*;

#[test]
fn left_and_right_arrows_skip_past_a_collapsed_section() {
    let content = "# A\nbody a1\nbody a2\n# B\nbody b\n";
    let mut tester = EditorTester::with_language(content.as_bytes(), TextLanguage::Markdown);

    tester.set_cursor(tester.pos(0));
    tester.execute(EditorCommand::Collapse);
    assert_eq!(tester.folded(), [0]);
    let line_end = "# A".len();

    tester.set_cursor(tester.pos(line_end));
    tester.execute(EditorCommand::MoveCursorLeftRight {
        direction: LRDirection::Right,
        mode: MoveMode::Move,
        stop: CursorLeftRightStop::UnicodeGraphemeCluster,
    });

    assert_eq!(tester.folded(), [0]);
    tester.expect_content("# A\nbody a1\nbody a2\n|# B\nbody b\n");

    tester.execute(EditorCommand::MoveCursorLeftRight {
        direction: LRDirection::Left,
        mode: MoveMode::Move,
        stop: CursorLeftRightStop::UnicodeGraphemeCluster,
    });
    assert_eq!(tester.folded(), [0]);
    tester.expect_content("# A|\nbody a1\nbody a2\n# B\nbody b\n");
}
