use super::*;
use crate::unstyled::TextAreaState;
use beui_text_editor_core::TextBuffer;
use std::sync::Arc;
use std::time::Duration;

#[test]
fn enter_in_the_find_bar_jumps_to_the_next_match() {
    let _root = crate::reactive::RootScope::new();
    let lines: Vec<String> = (0..200).map(|line| format!("Line {line}.")).collect();
    let state = TextAreaState::new(Arc::new(TextBuffer::new(lines.join("\n").as_bytes())));
    let document = build_node(move || {
        view! {
            <Frame height=300.0>
                <styled::TextArea state={state} />
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    harness.click(pos2(100.0, 40.0));
    harness.key(Key::F, Modifiers::CTRL);
    harness.type_text("7.");
    harness.pause(Duration::from_millis(300));
    for _ in 0..3 {
        let found = state.find_status().current;
        let output = harness.frame(vec![Input::Key(beui::Keystroke {
            key: Some(Key::Enter),
            pressed: true,
            ..Default::default()
        })]);
        assert_ne!(state.find_status().current, found);
        assert_eq!(pictures(&output), 1, "the next match is gone to");
        harness.pause(Duration::from_millis(300));
    }

    // What is typed in the text keeps the caret in sight at once.
    harness.key(Key::Escape, Modifiers::NONE);
    harness.key(Key::End, Modifiers::CTRL);
    harness.pause(Duration::from_millis(300));
    for _ in 0..3 {
        harness.key(Key::Enter, Modifiers::NONE);
        assert_eq!(pictures(&harness.frame(Vec::new())), 0);
    }
}
