use super::*;
use crate::unstyled::TextAreaState;
use beui_text_editor_core::{CursorLeftRightStop, TextBuffer};
use std::sync::Arc;

/// How much of the top of the text a bar floats over, and of its bottom.
const COVERED: Sides = Sides::ZERO.top(60.0).bottom(40.0);

/// A caret moved up or down it, and a match shown in it,
/// come to rest between the bars it runs on beneath.
#[test]
fn a_text_areas_caret_and_what_is_found_in_it_rest_clear_of_a_bar_over_it() {
    let _root = crate::reactive::RootScope::new();
    let lines: Vec<String> = (0..100).map(|line| format!("Line {line}")).collect();
    let text = lines.join("\n");
    let state = TextAreaState::new(Arc::new(TextBuffer::new(text.as_bytes())));
    let document = build_node(move || {
        view! {
            <Frame height=400.0 padding={COVERED}>
                <styled::TextArea state={state} />
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let clear = |harness: &mut Harness, byte: usize, when: &str| {
        harness.settle();
        let rect = text_caret(harness, state, byte);
        assert!(
            rect.min.y >= COVERED.top && rect.max.y <= 400.0 - COVERED.bottom,
            "{when}, {rect:?} is clear of the bars"
        );
    };
    let caret = || state.caret_indices()[0];
    clear(&mut harness, 0, "at rest");
    harness.click(pos2(100.0, 80.0));
    for _ in 0..60 {
        harness.key(Key::ArrowDown, Modifiers::NONE);
        clear(&mut harness, caret(), "going down");
    }
    for _ in 0..40 {
        harness.key(Key::ArrowUp, Modifiers::NONE);
        clear(&mut harness, caret(), "going up");
    }
    let found = text.find("Line 90").expect("the text has the line");
    crate::native::with_reactive_scope(harness.document_mut(), || {
        let stop = CursorLeftRightStop::UnicodeGraphemeCluster;
        state.reveal(state.with_core(|core| core.cursor_stop(found, stop)));
    });
    clear(&mut harness, found, "found");
}
