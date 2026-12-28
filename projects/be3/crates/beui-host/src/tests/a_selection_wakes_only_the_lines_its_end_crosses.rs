use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::TextAreaState;
use beui_text_editor_core::TextBuffer;
use std::sync::Arc;

/// How many computations a selection from the first line runs as its end goes from the third last
/// line of `lines` to the second last.
fn woken(lines: usize) -> u64 {
    let _root = crate::reactive::RootScope::new();
    let held = create_signal::<Option<TextAreaState>>(None);
    let document = build_node(move || {
        let text = vec!["a line"; lines].join("\n");
        let document =
            Arc::new(TextBuffer::new(text.as_bytes())) as Arc<dyn beui_text_editor_core::Document>;
        let state = TextAreaState::new(document);
        held.update(|held| *held = Some(state));
        view! {
            <Frame width=500.0 height=900.0>
                <Area state={state} />
            </Frame>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(600.0, 900.0));
    harness.frame(Vec::new());
    let state = held.get_untracked().expect("the text area was built");
    let mut runs = 0;
    for back in [3, 2] {
        let before = beui_reactive::computations_woken();
        crate::native::with_reactive_scope(harness.document_mut(), || {
            state.select(2..(lines - back) * "a line\n".len() + 3);
        });
        harness.frame(Vec::new());
        runs = beui_reactive::computations_woken() - before;
    }
    runs
}

#[test]
fn a_selection_wakes_only_the_lines_its_end_crosses() {
    assert_eq!(woken(6), woken(24));
}
