use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::TextAreaState;
use beui_text_editor_core::{EditorCommand, TextBuffer, TextLanguage};
use std::sync::Arc;

/// How many computations a text of `lines` lines, all of them shown and shorter than it is wide,
/// wakes as its view gets a point narrower.
fn woken(lines: usize, wide: f32) -> usize {
    let _root = crate::reactive::RootScope::new();
    let width = create_signal(wide);
    let document = build_node(move || {
        let text = (0..lines)
            .map(|line| format!("line {line} of **the** text"))
            .collect::<Vec<_>>()
            .join("\n");
        let document =
            Arc::new(TextBuffer::new(text.as_bytes())) as Arc<dyn beui_text_editor_core::Document>;
        let state = TextAreaState::new(document);
        state.execute(EditorCommand::SetLanguage(TextLanguage::Markdown));
        let width = create_memo(move || Extent::px(width.get()));
        view! {
            <Frame width height=900.0>
                <Area state={state} />
            </Frame>
        }
    });
    let mut harness = Harness::sized(document, vec2(1600.0, 1000.0));
    let mut woken = 0;
    for narrower in 1..3 {
        harness.frame(Vec::new());
        let frames = frames_of(&mut harness, |harness| {
            crate::native::with_reactive_scope(harness.document_mut(), || {
                width.set(wide - narrower as f32);
            });
        });
        woken = frames.iter().map(|work| work.woken).sum();
    }
    woken
}

#[test]
fn a_text_drawn_in_wakes_nothing_of_the_lines_that_stay_as_they_are() {
    assert_eq!(woken(5, 500.0), woken(9, 500.0), "a line is woken");
    assert_eq!(
        woken(9, 1400.0) - woken(5, 1400.0),
        5 * 4,
        "a line of a centered column is woken for more than its sides"
    );
}
