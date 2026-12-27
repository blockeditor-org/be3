use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::{ScrollAnchor, TextAreaState};
use beui_text_editor_core::TextBuffer;
use std::sync::Arc;

const LINES: usize = 10_000;
const TO: usize = 9_000;

#[test]
fn a_text_scrolled_to_a_far_line_from_cold_settles_in_one_frame() {
    crate::native::fail_unsettled_layout(true);
    let _root = crate::reactive::RootScope::new();
    let held = create_signal::<Option<TextAreaState>>(None);
    let line = |line: usize| format!("line {line} of a long text");
    let anchor = ScrollAnchor {
        line_start: (0..TO).map(|at| line(at).len() + 1).sum(),
        within: 0.0,
    };
    let document = build_node(move || {
        let text = (0..LINES).map(line).collect::<Vec<_>>().join("\n");
        let document =
            Arc::new(TextBuffer::new(text.as_bytes())) as Arc<dyn beui_text_editor_core::Document>;
        let state = TextAreaState::new(document);
        // Asked before anything is laid out, as a reopened text asks for where it was left.
        state.scroll_to(anchor);
        held.update(|held| *held = Some(state));
        view! {
            <Frame width=500.0 height=600.0>
                <Area state={state} />
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let state = held.get_untracked().expect("the text area was built");
    assert_eq!(
        state.pending_scroll(),
        None,
        "the scroll reached line {TO} in the frame that started it"
    );
    assert_eq!(state.scrolled().get_untracked(), Some(anchor));
    // What it asks for next are the lines made ahead of a scroll, which draw nothing.
    let mut asked = 0;
    loop {
        let next = harness.frame(Vec::new());
        assert!(next.main().damage().is_none(), "nothing due now was left");
        if next.repaint_after > Duration::ZERO {
            break;
        }
        asked += 1;
        assert!(asked <= 3, "it comes to rest");
    }
    crate::native::fail_unsettled_layout(false);
}
