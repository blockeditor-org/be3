use super::*;

/// What came between two frames is one change to the highlighter, however many edits it was.
#[test]
fn colours_after_edits_far_apart_match_those_of_a_new_text() {
    let note = "# Title\n\nSome *words* and `code`\n\n```rust\nfn a() {}\n```\n\n- [ ] task\n\n";
    let code = "/// Of one.\nfn one() -> &str {\n    \"text\" /* note */\n}\n\n";
    for (text, language) in [(note, TextLanguage::Markdown), (code, TextLanguage::Rust)] {
        let mut tester = EditorTester::with_language(text.repeat(200), language);
        let mut random = Random(9);
        for round in 0..20 {
            let length = tester.bytes().len();
            tester.editor.highlight().styles_in(0..length);
            for _ in 0..3 {
                let at = random.below(tester.bytes().len());
                let end = at + random.below(60);
                let end = end.min(tester.bytes().len());
                tester.execute(EditorCommand::SetSelection {
                    anchor: tester.pos(at),
                    focus: tester.pos(end),
                });
                let typed: [&[u8]; 7] = [
                    b"x",
                    b"\n",
                    b"/*",
                    b"\n\n```\n",
                    b"\"",
                    b"*/",
                    b"one\ntwo\n",
                ];
                let typed = typed[random.below(7)];
                tester.execute(EditorCommand::InsertText(typed));
            }
            let bytes = tester.bytes();
            let mut fresh = EditorTester::with_language(&bytes, language);
            let kept = tester.editor.highlight().styles_in(0..bytes.len());
            let fresh = fresh.editor.highlight().styles_in(0..bytes.len());
            let differs = kept
                .iter()
                .zip(&fresh)
                .position(|(kept, fresh)| kept != fresh);
            assert_eq!(differs, None, "{language:?}, round {round}");
        }
    }
}
