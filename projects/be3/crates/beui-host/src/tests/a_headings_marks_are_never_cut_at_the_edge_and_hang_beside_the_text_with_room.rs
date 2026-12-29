use super::*;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::TextAreaState;
use crate::{PreferenceLayer, PreferenceSource, TextScale};
use beui_text_editor_core::{EditorCommand, TextBuffer, TextLanguage};
use std::sync::Arc;

const TEXT: &str = "Body\n# One\n## Two\n### Three\n#### Four\n##### Five\n###### Six";

/// On a phone's width the marks start where the text does; with room they hang beside it, up to
/// six, and every heading lines up with the text. At a larger system text size too.
#[test]
fn a_headings_marks_are_never_cut_at_the_edge_and_hang_beside_the_text_with_room() {
    let _root = crate::reactive::RootScope::new();
    let held = create_signal::<Option<TextAreaState>>(None);
    let document = build_node(move || {
        let document =
            Arc::new(TextBuffer::new(TEXT.as_bytes())) as Arc<dyn beui_text_editor_core::Document>;
        let state = TextAreaState::new(document);
        state.execute(EditorCommand::SetLanguage(TextLanguage::Markdown));
        held.update(|held| *held = Some(state));
        view! {
            <TextArea state={state} />
        }
    });
    let mut harness = Harness::sized(document, vec2(1400.0, 900.0));
    harness.settle();
    let state = held.get_untracked().expect("the text area was built");
    // Where the body starts, and each heading's marks and its text.
    let places = |harness: &mut Harness| {
        let mut x = |byte: usize| text_caret(harness, state, byte).min.x;
        let headings: Vec<(f32, f32)> = TEXT
            .match_indices('\n')
            .map(|(end, _)| {
                let start = end + 1;
                let marks = TEXT[start..].find(' ').expect("a heading") + 1;
                (x(start), x(start + marks))
            })
            .collect();
        (x(0), headings)
    };
    for scale in [1.0, 1.3] {
        harness.context().preferences().set_layer(
            PreferenceSource::System,
            PreferenceLayer {
                system_text: Some(TextScale::new(scale)),
                ..PreferenceLayer::EMPTY
            },
        );
        harness.resize(vec2(412.0, 900.0));
        harness.settle();
        let (body, headings) = places(&mut harness);
        for (marks, _) in headings {
            assert_eq!(marks, body, "on a phone at {scale}");
        }
        harness.resize(vec2(1400.0, 900.0));
        harness.settle();
        let (body, headings) = places(&mut harness);
        for (marks, text) in headings {
            assert!(
                (text - body).abs() < 2.0,
                "at {scale}: {text} beside {body}"
            );
            assert!(marks < body);
        }
    }
}
