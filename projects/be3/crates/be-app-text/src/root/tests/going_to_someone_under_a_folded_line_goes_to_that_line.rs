use super::*;

#[test]
fn going_to_someone_under_a_folded_line_goes_to_that_line() {
    let lines = |what: &str| {
        (1..=100)
            .map(|line| format!("{what} {line}\n"))
            .collect::<String>()
    };
    let text = format!("first\n{}second\n{}", lines("    above"), lines("below"));
    let mut editor = editor("");
    let rust = be_type_text::TextLanguage::of("rs");
    let block = TextBlock::new(text.as_str()).with_language(rust);
    editor.hold(None, block.content());
    editor.presence_visible(true);
    editor.click("text.surface");
    editor.key(Key::Home, Modifiers::CTRL);
    let fold = Modifiers {
        shift: true,
        ..Modifiers::CTRL
    };
    editor.key(Key::BracketLeft, fold);
    assert!(shows(&editor, "second") && !shows(&editor, "above"));
    editor.key(Key::End, Modifiers::CTRL);
    let far = text.find("above 50").expect("the text has the line");
    others(&mut editor, &[(6, far, far)]);
    editor.run();
    assert!(!shows(&editor, "first"), "the folded line is far above");

    editor.click("editor.people.6");
    editor.run();
    assert!(shows(&editor, "first"), "to the line theirs is under");
    assert!(!shows(&editor, "above"), "which stays folded");
}
