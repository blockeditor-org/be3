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
    let shows = |editor: &BeuiTest<TextRoot>, words: &str| {
        let document = editor.document();
        let root = document.root();
        root.is_some_and(|root| find_text(&document, root, words, Match::Contains).is_some())
    };
    assert!(!shows(&editor, "Line 250"), "their line is far below");

    editor.click("editor.people.6");
    editor.run();
    assert!(shows(&editor, "Line 250"), "the text is scrolled to them");
    editor.snapshot("pressing_another_person_brings_their_caret_into_view");
    let after = caret_after(&mut editor, Key::ArrowRight);
    assert_eq!(after, own + 1, "it kept the keyboard and its own caret");

    let elsewhere = PeerPresence {
        client: 3,
        kind: UserActive::ID,
        value: UserActive.encoded(),
    };
    editor.set_peers(None, vec![elsewhere]);
    editor.run();
    let document = editor.document();
    let button = document.find_test_id("editor.people.3");
    let button = button.expect("who hasn't said where they are is shown");
    let described = document.accessibility.get(&button);
    let described = described.expect("the button is described");
    assert_eq!(described.label(), Some("The person in green"));
    assert!(described.is_disabled(), "but can't be gone to");
}
