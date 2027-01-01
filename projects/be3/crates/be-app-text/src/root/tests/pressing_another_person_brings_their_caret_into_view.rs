use super::*;

#[test]
fn pressing_another_person_brings_their_caret_into_view() {
    let text: Vec<String> = (1..=300).map(|line| format!("Line {line}")).collect();
    let text = text.join("\n");
    let mut editor = editor(&text);
    editor.presence_visible(true);
    editor.run();
    assert!(editor.document().find_test_id("editor.people").is_none());

    let far = text.find("Line 250").expect("the text has the line");
    others(&mut editor, &[(6, far, far + 8)]);
    editor.run();
    editor.click("text.surface");
    let own = caret_after(&mut editor, Key::ArrowRight);
    assert!(!shows(&editor, "Line 250"), "their line is far below");

    editor.click("editor.people.6");
    editor.run();
    assert!(shows(&editor, "Line 250"), "the text is scrolled to them");
    editor.settle();
    editor.snapshot("pressing_another_person_brings_their_caret_into_view");
    let after = caret_after(&mut editor, Key::ArrowRight);
    assert_eq!(after, own + 1, "it kept the keyboard and its own caret");

    editor.set_peers(None, Vec::new());
    editor.run();
    let bar = editor.document().find_test_id("editor.people");
    assert!(bar.is_none(), "the bar goes as the last of them leaves");
}
