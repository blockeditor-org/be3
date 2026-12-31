use super::*;

#[test]
fn a_folded_line_selected_whole_stays_folded() {
    let content = "# A\nbody a1\nbody a2\n# B\nbody b\n## C\nbody c\n# D";
    let mut tester = EditorTester::with_language(content.as_bytes(), TextLanguage::Markdown);
    let within = content.find("## C").unwrap();
    let folds = [0, within];
    for line in folds {
        tester.set_cursor(tester.pos(line));
        tester.execute(EditorCommand::Collapse);
        assert!(
            tester
                .folded()
                .contains(&content[..line].matches('\n').count())
        );
    }
    let select = |tester: &mut EditorTester, anchor: usize, focus: usize| {
        let (anchor, focus) = (tester.pos(anchor), tester.pos(focus));
        tester.execute(EditorCommand::SetSelection { anchor, focus });
    };
    for line in folds {
        let end = line + content[line..].find('\n').unwrap() + 1;
        for (anchor, focus) in [(line, end), (end, line), (line + 2, end)] {
            select(&mut tester, anchor, focus);
            assert_eq!(tester.folded().len(), 2, "{anchor}..{focus}");
        }
    }
    // Something hidden is selected.
    select(&mut tester, 0, content.find("a1").unwrap());
    assert_eq!(tester.folded().len(), 1);
}
