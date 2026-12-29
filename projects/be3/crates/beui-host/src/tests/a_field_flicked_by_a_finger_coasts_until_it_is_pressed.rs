use super::*;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_field_flicked_by_a_finger_coasts_until_it_is_pressed() {
    let _root = crate::reactive::RootScope::new();
    let input = NodeRef::new();
    let (document, [_sized]) = toolbar_of(move || {
        [view! {
            <Frame width=120.0>
                <TextInput @node_ref=&input value={"wide ".repeat(400)} />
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
    harness.touch(TouchPhase::Start, from);
    for step in 1..=5 {
        harness.advance(Duration::from_millis(10));
        harness.touch(TouchPhase::Move, from - vec2(10.0 * step as f32, 0.0));
    }
    harness.touch(TouchPhase::End, from - vec2(50.0, 0.0));
    let let_go = text_caret(&mut harness, state, 0).left();
    for _ in 0..4 {
        harness.advance(Duration::from_millis(16));
        harness.frame(Vec::new());
    }
    let coasting = text_caret(&mut harness, state, 0).left();
    assert!(coasting < let_go - 10.0, "{let_go} then {coasting}");
    harness.touch(TouchPhase::Start, from);
    let caught = text_caret(&mut harness, state, 0).left();
    for _ in 0..4 {
        harness.advance(Duration::from_millis(16));
        harness.frame(Vec::new());
    }
    assert_eq!(
        text_caret(&mut harness, state, 0).left(),
        caught,
        "a finger stops it"
    );
}
