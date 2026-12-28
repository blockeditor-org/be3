use super::*;

/// The tree a selection grows by is kept between two of them, and edited by what came between.
#[test]
fn a_selection_grows_by_syntax_after_edits_as_in_a_new_text() {
    let text = "fn one() { let sum = add(first, second); }\n".repeat(20);
    let mut tester = EditorTester::with_language(&text, TextLanguage::Rust);
    let mut random = Random(3);
    for round in 0..40 {
        for _ in 0..random.below(4) {
            let at = random.below(tester.bytes().len());
            tester.set_cursor(tester.pos(at));
            let typed: [&[u8]; 4] = [b"x", b"\n", b"fn two() {}\n", b"("];
            tester.execute(EditorCommand::InsertText(typed[random.below(4)]));
        }
        let at = random.below(tester.bytes().len());
        let mut fresh = EditorTester::with_language(tester.bytes(), TextLanguage::Rust);
        for grown in 0..4 {
            for tester in [&mut tester, &mut fresh] {
                if grown == 0 {
                    tester.set_cursor(tester.pos(at));
                }
                tester.execute(EditorCommand::SelectSyntaxNode(SyntaxNodeDirection::Parent));
            }
            assert_eq!(
                selected(&tester),
                selected(&fresh),
                "round {round}, grown {grown} times"
            );
        }
    }
}

fn selected(tester: &EditorTester) -> (Option<usize>, Option<usize>) {
    let cursor = tester.editor.cursor_positions()[0];
    let index = |position| tester.editor.position_index(position);
    (index(cursor.pos.anchor), index(cursor.pos.focus))
}
