use super::*;

#[test]
fn several_selected_items_move_whole_past_whole_neighbours() {
    let moved = |text: &str, selected: [usize; 2], direction| {
        let mut tester = EditorTester::with_language(text, TextLanguage::Markdown);
        let [anchor, focus] = selected.map(|at| tester.pos(at));
        tester.execute(EditorCommand::SetSelection { anchor, focus });
        tester.execute(EditorCommand::MoveLines(direction));
        let made = String::from_utf8(tester.bytes()).unwrap();
        if made != text {
            tester.execute(EditorCommand::Undo);
            assert_eq!(tester.bytes(), text.as_bytes());
        }
        made
    };
    let text = "- a\n- b\n  - c\n- d\n  - e\n";
    assert_eq!(
        moved(text, [2, 6], UDDirection::Down),
        "- d\n  - e\n- a\n- b\n  - c\n"
    );
    assert_eq!(moved(text, [2, 6], UDDirection::Up), text);
    assert_eq!(
        moved(text, [12, 16], UDDirection::Up),
        "- b\n  - c\n- d\n  - e\n- a\n",
        "what c is under goes with it"
    );
    assert_eq!(
        moved("1. a\n2. b\n3. c\n4. d\n", [3, 8], UDDirection::Down),
        "1. c\n2. a\n3. b\n4. d\n"
    );
    assert_eq!(
        moved("- a\n\n  > quote\n- b\n", [10, 10], UDDirection::Down),
        "- b\n- a\n\n  > quote\n",
        "from a quote in the item"
    );
}
