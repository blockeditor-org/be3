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

/// Every other line with something on it, and the item it goes on, by that one's last word.
fn held(tester: &mut EditorTester) -> Vec<(String, Option<String>)> {
    let bytes = tester.bytes();
    let highlight = tester.editor.highlight();
    let lines = tester.editor.lines();
    let mut above: Vec<(usize, String)> = Vec::new();
    let mut held = Vec::new();
    for line in lines.ranges() {
        let look = highlight.line_look(line.start);
        let text = std::str::from_utf8(&bytes[line.start..line.end])
            .unwrap()
            .trim();
        if look.list.is_some() {
            let name = text.split(' ').next_back().unwrap().to_owned();
            above.push((look.depth, name));
            continue;
        }
        let depth = match (look.continues, look.code_block, look.quoted_in.first()) {
            (true, false, Some(0)) | (true, false, None) => Some(look.depth),
            (false, true, _) => look.depth.checked_sub(1),
            (_, _, Some(lists)) => lists.checked_sub(1),
            _ => None,
        };
        let of = depth.and_then(|depth| {
            let mut above = above.iter().rev();
            above.find(|(held, _)| *held == depth)
        });
        if !text.is_empty() {
            held.push((text.to_owned(), of.map(|(_, name)| name.clone())));
        }
    }
    held.sort();
    held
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
        "- a\n- b\n\n  > quote\n  > - its\n\n- c\n  - d\n\n    > quote\n",
        "- a\n\t- b\n\t\t- c\n    - d\n- e\n  \t- f\n",
        "9. a\n10. b\n\t- c\n\t  more\n11. d\n",
        "9. a\n   1. b\n   2. c\n      - d\n        more\n   3. e\n- [ ] f\n      - g\n      - h\n",
    ];
    for text in texts {
        let mut tester = EditorTester::with_language(text, TextLanguage::Markdown);
        let before = outline(&mut tester);
        let others = held(&mut tester);
        let count = tester.editor.lines().count();
        let items: Vec<ListItem> = (0..count)
            .filter_map(|line| tester.editor.list_item(line))
            .collect();
        assert_eq!(items.len(), before.len());
        let index = |line: usize| items.iter().filter(|item| item.lines.start < line).count();
        for item in &items {
            for (direction, by) in [(LRDirection::Right, 1), (LRDirection::Left, -1)] {
                let at = tester.pos(tester.editor.lines().start(item.lines.start));
                tester.set_cursor(at);
                tester.execute(EditorCommand::IndentSelection(direction));
                let made = String::from_utf8(tester.bytes()).unwrap();
                if made == text {
                    continue;
                }
                let mut expected = before.clone();
                for held in &mut expected[index(item.lines.start)..index(item.lines.end)] {
                    held.1 = held.1.saturating_add_signed(by);
                }
                let line = item.lines.start;
                assert_eq!(
                    outline(&mut tester),
                    expected,
                    "line {line} of {text:?} by {by} made {made:?}"
                );
                assert_eq!(held(&mut tester), others, "made {made:?}");
                tester.execute(EditorCommand::Undo);
                assert_eq!(tester.bytes(), text.as_bytes());
            }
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
                    assert_eq!(held(&mut tester), others, "made {made:?}");
                    if !still {
                        tester.execute(EditorCommand::Undo);
                    }
                    assert_eq!(tester.bytes(), text.as_bytes());
                }
            }
        }
    }
}
