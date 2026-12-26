use super::*;

#[test]
fn home_and_end_go_from_a_selection_to_the_edge_of_its_line() {
    let caret_after = |direction, stop| {
        let mut tester = EditorTester::new(b"one two three\nfour");
        let (anchor, focus) = (tester.pos(4), tester.pos(7));
        tester.execute(EditorCommand::SetSelection { anchor, focus });
        tester.execute(EditorCommand::MoveCursorLeftRight {
            direction,
            mode: MoveMode::Move,
            stop,
        });
        let cursor = tester.editor.cursor_positions()[0];
        assert_eq!(cursor.pos.anchor, cursor.pos.focus);
        tester.editor.position_index(cursor.pos.focus).unwrap()
    };
    let (line, letter) = (
        CursorLeftRightStop::Line,
        CursorLeftRightStop::UnicodeGraphemeCluster,
    );
    assert_eq!(caret_after(LRDirection::Left, line), 0);
    assert_eq!(caret_after(LRDirection::Right, line), 13);
    assert_eq!(caret_after(LRDirection::Left, letter), 4);
    assert_eq!(caret_after(LRDirection::Right, letter), 7);
}
