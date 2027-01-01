use super::*;

#[test]
fn an_item_lands_only_in_a_list_and_as_deep_as_its_neighbours_allow() {
    let text = "Text\n\n- a\n  - b\n    - c\n- d\n\n> - quoted\n\nMore\n\n- e\n";
    let mut tester = EditorTester::with_language(text, TextLanguage::Markdown);
    let gaps = |tester: &mut EditorTester, line| {
        let item = tester.editor.list_item(line).unwrap();
        let gaps = (0..=13).filter_map(|line| tester.editor.list_gap(&item, line));
        let mut gaps: Vec<_> = gaps.map(|gap| (gap.line, gap.depths)).collect();
        gaps.dedup();
        gaps
    };
    assert_eq!(
        gaps(&mut tester, 3),
        [(2, 0..=0), (3, 0..=1), (6, 0..=1), (11, 0..=0), (12, 0..=1)],
        "b with c under it"
    );
    assert_eq!(
        gaps(&mut tester, 5),
        [
            (2, 0..=0),
            (3, 1..=1),
            (4, 2..=2),
            (5, 0..=3),
            (11, 0..=0),
            (12, 0..=1)
        ],
        "d"
    );
    assert_eq!(gaps(&mut tester, 7), [(7, 0..=0)], "one in a quote");
    assert_eq!(tester.editor.list_item(0), None);
}
