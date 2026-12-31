use super::*;

#[test]
fn an_item_with_nothing_in_it_yet_looks_as_one_with_words() {
    for (above, marker, list) in [
        ("- a", "  - ", ListMarker::Bullet),
        ("1. a", "   1. ", ListMarker::Number(1)),
        ("- a", "  - [ ] ", ListMarker::Check(false)),
        ("> - a", ">   - ", ListMarker::Bullet),
        ("- a\n  - b", "    * ", ListMarker::Bullet),
    ] {
        let looks = |text: &str| {
            let tester = &mut EditorTester::with_language(text, TextLanguage::Markdown);
            let highlight = tester.editor.highlight();
            let starts = std::iter::once(0).chain(text.match_indices('\n').map(|(at, _)| at + 1));
            let looks: Vec<_> = starts.map(|start| highlight.line_look(start)).collect();
            (looks, highlight.styles_in(0..text.len()))
        };
        let text = format!("{above}\n{marker}");
        let (empty, mut styles) = looks(&text);
        let (named, with_words) = looks(&format!("{text}b"));
        styles.push(*with_words.last().unwrap());
        assert_eq!((&empty, &styles), (&named, &with_words), "{text:?}");
        assert_eq!(empty.last().unwrap().list, Some(list));
        assert!(empty.iter().all(|look| look.heading == 0));
    }
}
