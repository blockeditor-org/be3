use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::{RemoteTextCursor, TextAreaState};
use beui_text_editor_core::{EditorCommand, TextBuffer};
use std::sync::Arc;

/// How many computations a letter typed on the third line of a text of `lines` lines, all of them
/// shown, runs, while another person is on the first two.
fn woken(lines: usize) -> u64 {
    let _root = crate::reactive::RootScope::new();
    let held = create_signal::<Option<TextAreaState>>(None);
    let document = build_node(move || {
        let text = (0..lines)
            .map(|line| format!("line {line} of the text"))
            .collect::<Vec<_>>()
            .join("\n");
        let document =
            Arc::new(TextBuffer::new(text.as_bytes())) as Arc<dyn beui_text_editor_core::Document>;
        let state = TextAreaState::new(document);
        held.update(|held| *held = Some(state));
        let other = RemoteTextCursor {
            selection: 3..25,
            caret: 25,
            color: Color32::from_rgb(200, 40, 40).into(),
        };
        view! {
            <Frame width=500.0 height=900.0>
                <Area state={state} remote_cursors={vec![other]} />
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.click(pos2(250.0, 20.0));
    harness.frame(Vec::new());
    let state = held.get_untracked().expect("the text area was built");
    let mut runs = 0;
    crate::native::with_reactive_scope(harness.document_mut(), || {
        let at = state.with_core(|core| core.position(40));
        state.execute(EditorCommand::SetSelection {
            anchor: at,
            focus: at,
        });
    });
    for _ in 0..2 {
        harness.frame(Vec::new());
        let before = beui_reactive::computations_run();
        crate::native::with_reactive_scope(harness.document_mut(), || {
            state.execute(EditorCommand::InsertText(b"a"));
        });
        harness.frame(Vec::new());
        runs = beui_reactive::computations_run() - before;
    }
    runs
}

#[test]
fn a_letter_wakes_only_what_its_own_line_shows() {
    let (few, many) = (woken(5), woken(9));
    assert_eq!(
        many - few,
        4,
        "a line below only finds that it reads as it did"
    );
}
