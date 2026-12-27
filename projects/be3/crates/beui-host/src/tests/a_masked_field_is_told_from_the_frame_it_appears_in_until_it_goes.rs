use super::*;
use crate::native::with_reactive_scope;
use crate::primitives::List;
use crate::reactive::*;
use crate::unstyled::TextAreaState;
use beui_text_editor_core::TextBuffer;
use std::sync::Arc;

fn empty() -> TextAreaState {
    TextAreaState::new(Arc::new(TextBuffer::new(b"")) as Arc<dyn beui_text_editor_core::Document>)
}

/// Unmasked, it holds what was typed in it all the same.
#[test]
fn a_masked_field_is_told_from_the_frame_it_appears_in_until_it_goes() {
    let _root = crate::reactive::RootScope::new();
    let (shown, masked) = (create_signal(false), create_signal(false));
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Show value={shown}>
                    <Area state={empty()} password={masked} />
                </Show>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    // After the frame took its input.
    let timer = with_reactive_scope(harness.document_mut(), || {
        create_timer(move || {
            shown.set(true);
            None
        })
    });
    let mut told = || {
        let output = harness.frame(Vec::new());
        output.main().window.requests.masked.0
    };
    assert!(!told());
    shown.set(true);
    assert!(!told(), "a field that masks nothing");
    masked.set(true);
    assert!(told());
    masked.set(false);
    assert!(told());
    shown.set(false);
    assert!(!told());
    masked.set(true);
    shown.set(true);
    assert!(told(), "in the frame it appears in");
    shown.set(false);
    assert!(!told());
    timer.start(std::time::Duration::ZERO);
    assert!(told(), "one a timer shows, too");
}
