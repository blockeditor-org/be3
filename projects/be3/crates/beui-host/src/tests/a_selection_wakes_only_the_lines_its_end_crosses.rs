use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::TextAreaState;
use beui_text_editor_core::TextBuffer;
use std::sync::Arc;

/// How many computations a selection from the first line wakes as its end goes from the third last
/// line of `lines` to the second last.
fn woken(lines: usize) -> usize {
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
    let mut woken = 0;
    for back in [3, 2] {
        let frames = frames_of(&mut harness, |harness| {
            crate::native::with_reactive_scope(harness.document_mut(), || {
                state.select(2..(lines - back) * "a line\n".len() + 3);
            });
        });
        woken = frames.iter().map(|work| work.woken).sum();
    }
    woken
}

#[test]
fn a_selection_wakes_only_the_lines_its_end_crosses() {
    assert_eq!(woken(6), woken(24));
}
