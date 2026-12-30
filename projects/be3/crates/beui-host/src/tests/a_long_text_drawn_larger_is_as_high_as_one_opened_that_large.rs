use super::*;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::TextAreaState;
use crate::{PreferenceLayer, PreferenceSource, TextScale};
use beui_text_editor_core::TextBuffer;
use std::sync::Arc;

const LINES: usize = 2_000;

/// How high a text of `LINES` is said to be, its text as large as each of `scales` in turn.
fn height_after(scales: &[f32]) -> f32 {
    let _root = crate::reactive::RootScope::new();
    let height = create_signal(0.0);
    let document = build_node(move || {
        let text = "line\n".repeat(LINES);
        let document =
            Arc::new(TextBuffer::new(text.as_bytes())) as Arc<dyn beui_text_editor_core::Document>;
        let state = TextAreaState::new(document);
        view! {
            <TextArea state={state} on_content_size={move |size: Vec2| height.set(size.y)} />
        }
    });
    let mut harness = Harness::sized(document, vec2(500.0, 300.0));
    for scale in scales {
        harness.context().preferences().set_layer(
            PreferenceSource::System,
            PreferenceLayer {
                system_text: Some(TextScale::new(*scale)),
                ..PreferenceLayer::EMPTY
            },
        );
        harness.settle();
    }
    height.get_untracked()
}

#[test]
fn a_long_text_drawn_larger_is_as_high_as_one_opened_that_large() {
    let opened = height_after(&[1.5]);
    let grown = height_after(&[1.0, 1.5]);
    assert!(opened > 1.2 * height_after(&[1.0]), "larger is higher");
    assert!((grown - opened).abs() < 1.0, "{grown} beside {opened}");
}
