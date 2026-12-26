use super::*;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::{TextAreaState, TextInputApi};
use beui_text_editor_core::{EditorCommand, TextBuffer};
use std::sync::Arc;

#[test]
fn escape_and_ctrl_f_work_wherever_the_focus_is_in_the_find_bar() {
    let _root = crate::reactive::RootScope::new();
    let held = create_signal::<Option<TextAreaState>>(None);
    let document = build_node(move || {
        let document = Arc::new(TextBuffer::new(b"one two\none three"))
            as Arc<dyn beui_text_editor_core::Document>;
        let state = TextAreaState::new(document);
        held.update(|held| *held = Some(state));
        view! {
            <TextArea state={state} />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let state = held.get_untracked().expect("the text area was built");
    let open = move || state.find_open().get_untracked();
    let query = |harness: &Harness| {
        let field = harness.find("text.find.query");
        harness.document().api::<TextInputApi>(field)
    };
    let focused = |harness: &Harness| query(harness).focused().get_untracked();

    harness.click(pos2(300.0, 16.0));
    harness.key(Key::F, Modifiers::CTRL);
    harness.frame(Vec::new());
    harness.type_text("one");
    harness.frame(Vec::new());
    harness.key(Key::F, Modifiers::CTRL);
    harness.frame(Vec::new());
    assert_eq!(
        query(&harness).selection(),
        vec![0..3],
        "asked for again, the query is selected"
    );
    harness.key(Key::Escape, Modifiers::NONE);
    harness.frame(Vec::new());
    assert!(!open(), "Escape in the query closes the bar");
    harness.type_text("1");
    harness.frame(Vec::new());
    assert_eq!(
        String::from_utf8_lossy(&state.bytes()),
        "one two\n1 three",
        "and what is typed replaces the match, in the text"
    );

    let word = {
        let at = state.with_core(|core| (core.position(10), core.position(15)));
        EditorCommand::SetSelection {
            anchor: at.0,
            focus: at.1,
        }
    };
    harness.key(Key::H, Modifiers::CTRL);
    harness.frame(Vec::new());
    let replacement = harness.find("text.find.replacement");
    let at = harness.center(replacement);
    harness.click(at);
    harness.key(Key::F, Modifiers::CTRL);
    harness.frame(Vec::new());
    assert!(
        focused(&harness),
        "Ctrl+F brings the focus from the replacement to the query"
    );

    harness.click(pos2(300.0, 160.0));
    harness.frame(Vec::new());
    assert!(!focused(&harness));
    state.execute(word);
    harness.key(Key::F, Modifiers::CTRL);
    harness.frame(Vec::new());
    assert!(
        focused(&harness),
        "Ctrl+F in the text goes back to the open bar"
    );
    assert_eq!(
        query(&harness).value(),
        "three",
        "with what was selected there"
    );
    assert_eq!(query(&harness).selection(), vec![0..5]);
    harness.type_text("bar");
    harness.frame(Vec::new());
    harness.key(Key::F, Modifiers::CTRL);
    harness.frame(Vec::new());
    assert_eq!(
        query(&harness).value(),
        "bar",
        "Ctrl+F in the query keeps what was typed there"
    );

    harness.click(pos2(300.0, 160.0));
    harness.key(Key::Escape, Modifiers::NONE);
    harness.frame(Vec::new());
    assert!(!open(), "Escape in the text closes it too");
}
