use super::*;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::{TextAreaApi, TextAreaState};
use beui_text_editor_core::TextBuffer;
use std::sync::Arc;

#[test]
fn tapping_the_caret_handle_of_a_text_area_shows_a_toolbar_that_pastes() {
    let _root = crate::reactive::RootScope::new();
    let held = create_signal::<Option<TextAreaState>>(None);
    let area = NodeRef::new();
    let document = build_node(move || {
        let document =
            Arc::new(TextBuffer::new(b"Hello")) as Arc<dyn beui_text_editor_core::Document>;
        let state = TextAreaState::new(document);
        held.update(|held| *held = Some(state));
        view! {
            <TextArea @node_ref=&area state={state} />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let state = held.get_untracked().expect("the text area was built");
    let root = area.get();
    let surface = harness.document().api::<TextAreaSurfaceApi>(root).surface();
    let canvas = harness.rect(state.canvas().get());
    let start = pos2(canvas.left() + 1.0, canvas.top() + 16.0);
    harness.touch(TouchPhase::Start, start);
    harness.touch(TouchPhase::End, start);
    harness.frame(Vec::new());

    let handles = harness
        .document()
        .api::<TextAreaApi>(surface)
        .handles(harness.document());
    let [handle] = handles[..] else {
        panic!("a caret placed by touch shows one handle, not {handles:?}");
    };
    harness.touch(TouchPhase::Start, handle);
    harness.touch(TouchPhase::End, handle);
    harness.frame(Vec::new());

    assert!(find_text(harness.document(), root, "Copy", Match::Exact).is_none());
    let paste = find_text(harness.document(), root, "Paste", Match::Exact)
        .expect("tapping the handle shows its toolbar");
    let row = harness.center(paste);
    harness.touch(TouchPhase::Start, row);
    let output = harness.touch(TouchPhase::End, row);
    assert_eq!(
        output.paste,
        Some(be_lib_window_system::clipboard::PasteRequest::Asked)
    );
    assert_eq!(
        output.main().window.requests.pastes,
        [
            crate::clipboard::formats::TEXT_FRAGMENT,
            crate::clipboard::formats::TEXT
        ]
    );

    harness.frame(vec![Input::Paste(crate::ClipItem::text("Say "))]);
    assert_eq!(String::from_utf8_lossy(&state.bytes()), "Say Hello");
}
