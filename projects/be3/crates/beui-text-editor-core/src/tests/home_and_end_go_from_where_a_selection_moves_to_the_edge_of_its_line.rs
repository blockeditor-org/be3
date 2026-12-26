use super::*;

#[test]
fn home_and_end_go_from_where_a_selection_moves_to_the_edge_of_its_line() {
    let caret_after = |(anchor, focus), direction, stop| {
        let mut tester = EditorTester::new(b"one two three\nfour");
        let (anchor, focus) = (tester.pos(anchor), tester.pos(focus));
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
    let word = (4, 7);
    assert_eq!(caret_after(word, LRDirection::Left, line), 0);
    assert_eq!(caret_after(word, LRDirection::Right, line), 13);
    assert_eq!(caret_after(word, LRDirection::Left, letter), 4);
    assert_eq!(caret_after(word, LRDirection::Right, letter), 7);
    let down = (4, 16);
    assert_eq!(caret_after(down, LRDirection::Left, line), 14);
    let up = (16, 4);
    assert_eq!(caret_after(up, LRDirection::Right, line), 13);
}
