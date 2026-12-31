use super::*;

/// The items of a text, each by its last word, with how deep it is.
fn outline(tester: &mut EditorTester) -> Vec<(String, usize)> {
    let bytes = tester.bytes();
    let highlight = tester.editor.highlight();
    let lines = tester.editor.lines();
    let looks = lines
        .ranges()
        .map(|line| (line, highlight.line_look(line.start)));
    looks
        .filter(|(_, look)| look.list.is_some())
        .map(|(line, look)| {
            let text = std::str::from_utf8(&bytes[line.start..line.end]).unwrap();
            (text.split(' ').next_back().unwrap().to_owned(), look.depth)
        })
        .collect()
}

#[test]
fn every_item_moved_to_every_gap_reads_back_as_it_was_put() {
    let texts = [
        "- a\n  - b\n    - c\n  - d\n- e\n- f\n",
        "Steps:\n1. a\n2. b\n   - c\n     more\n   - d\n3. e",
        "1. a\n   1. b\n   2. c\n2. d\n\nMore\n\n- [ ] e\n  - [x] f\n- g",
        "* a\n\n  more\n\n* b\n\n  * c\n\n* d\n",
        "8. a\n9. b\n   - c\n10. d\n    - e\n",
        "> - a\n>   - b\n> - c\n\n- d\n",
        "- a\n  ```\n  code\n  ```\n- b\n\n  > quote\n- c",
        "+ a\n    + b\n        + c\n+ d\n",
    ];
    for text in texts {
        let mut tester = EditorTester::with_language(text, TextLanguage::Markdown);
        let before = outline(&mut tester);
        let count = tester.editor.lines().count();
        let items: Vec<ListItem> = (0..count)
            .filter_map(|line| tester.editor.list_item(line))
            .collect();
        assert_eq!(items.len(), before.len());
        let index = |line: usize| items.iter().filter(|item| item.lines.start < line).count();
        for item in &items {
            for line in 0..=count {
                let Some(gap) = tester.editor.list_gap(item, line) else {
                    continue;
                };
                for depth in gap.depths.clone() {
                    let (first, last) = (index(item.lines.start), index(item.lines.end));
                    let mut expected = before.clone();
                    let mut carried: Vec<_> = expected.drain(first..last).collect();
                    for held in &mut carried {
                        held.1 = held.1 - item.depth + depth;
                    }
                    let to = index(gap.line);
                    let to = match to > first {
                        true => to - carried.len(),
                        false => to,
                    };
                    expected.splice(to..to, carried);

                    let lines = tester.editor.lines();
                    let from = tester.pos(lines.start(item.lines.start));
                    let end = match gap.line < count {
                        true => lines.start(gap.line),
                        false => usize::MAX,
                    };
                    let to = tester.pos(end);
                    let still = gap.line == item.lines.start && depth == item.depth;
                    tester.execute(EditorCommand::MoveItem {
                        item: from,
                        to,
                        depth,
                    });
                    let made = String::from_utf8(tester.bytes()).unwrap();
                    assert_eq!(
                        outline(&mut tester),
                        expected,
                        "line {} of {text:?} to {gap:?} at {depth} made {made:?}",
                        item.lines.start
                    );
                    if !still {
                        tester.execute(EditorCommand::Undo);
                    }
                    assert_eq!(tester.bytes(), text.as_bytes());
                }
            }
        }
    }
}
