use super::*;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::styled::*;

/// A field a finger drags sideways, `value` in it: how far that moves its text, once the finger
/// has gone `across` and lifted.
fn dragged(value: &'static str, across: f32) -> (f32, bool) {
    let _root = crate::reactive::RootScope::new();
    let input = NodeRef::new();
    let (document, [_sized]) = toolbar_of(move || {
        [view! {
            <Frame width=120.0>
                <TextInput @node_ref=&input value />
            </Frame>
        }]
    });
    let input = input.get();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let api = harness.document().api::<unstyled::TextInputApi>(input);
    let area = api.area();
    let state = api.state();
    let from = harness.rect(area).center();
    let rest = text_caret(&mut harness, state, 0).left();

    harness.touch(TouchPhase::Start, from);
    for step in 1..=8 {
        harness.advance(Duration::from_millis(16));
        let at = from + vec2(across * step as f32 / 8.0, 0.0);
        harness.touch(TouchPhase::Move, at);
    }
    // Held still, it lifts with no speed left.
    harness.advance(Duration::from_millis(400));
    harness.touch(TouchPhase::Move, from + vec2(across, 0.0));
    harness.touch(TouchPhase::End, from + vec2(across, 0.0));
    harness.frame(Vec::new());
    let moved = text_caret(&mut harness, state, 0).left() - rest;
    let api = harness.document().api::<unstyled::TextInputApi>(input);
    (moved, api.selection().is_empty())
}

#[test]
fn a_finger_scrolls_a_field_with_more_text_than_fits() {
    let long = "a value that is much wider than the field it is in";
    let (moved, nothing_selected) = dragged(long, -60.0);
    assert!(
        (-60.0..=-40.0).contains(&moved),
        "the text goes with the finger, less the slip before it drags: {moved}"
    );
    assert!(nothing_selected);
    assert_eq!(dragged(long, 60.0).0, 0.0, "at its start it stays");
    assert_eq!(dragged("short", -60.0).0, 0.0, "what fits stays");
}
