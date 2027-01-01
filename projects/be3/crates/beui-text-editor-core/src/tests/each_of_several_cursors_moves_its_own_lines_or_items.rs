use super::*;

/// `text` once each line an `x` is in was moved.
fn moved(text: &str, language: TextLanguage, direction: UDDirection) -> String {
    let mut tester = EditorTester::with_language(text, language);
    let found: Vec<usize> = text.match_indices('x').map(|(at, _)| at).collect();
    let (anchor, focus) = (tester.pos(found[0]), tester.pos(found[0] + 1));
    tester.execute(EditorCommand::SetSelection { anchor, focus });
    for _ in &found[1..] {
        tester.execute(EditorCommand::DuplicateCursor(LRDirection::Right));
    }
    assert_eq!(tester.editor.cursor_positions().len(), found.len());
    tester.execute(EditorCommand::MoveLines(direction));
    let made = String::from_utf8(tester.bytes()).unwrap();
    tester.execute(EditorCommand::Undo);
    assert_eq!(tester.bytes(), text.as_bytes(), "all of it is one step");
    made
}

#[test]
fn each_of_several_cursors_moves_its_own_lines_or_items() {
    let plain = |text, direction| moved(text, TextLanguage::PlainText, direction);
    let (up, down) = (UDDirection::Up, UDDirection::Down);
    assert_eq!(plain("x1\nb\nx2\nd\ne\n", down), "b\nx1\nd\nx2\ne\n");
    assert_eq!(plain("a\nx1\nc\nx2\ne\n", up), "x1\na\nx2\nc\ne\n");
    assert_eq!(
        plain("a\nx1\nx2\nd\n", down),
        "a\nd\nx1\nx2\n",
        "beside each other they stay so"
    );
    assert_eq!(
        moved(
            "1. x1\n2. b\n   - c\n3. x2\n4. e\n",
            TextLanguage::Markdown,
            down
        ),
        "1. b\n   - c\n2. x1\n3. e\n4. x2\n"
    );
}
