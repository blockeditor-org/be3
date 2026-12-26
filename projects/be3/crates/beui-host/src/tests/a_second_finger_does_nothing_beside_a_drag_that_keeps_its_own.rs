use super::*;
use crate::primitives::List;
use crate::reactive::*;
use crate::styled::*;

/// A finger drags a slider and another lands on a button: the slider goes on following the first,
/// and the second presses nothing, then or as it lifts.
#[test]
fn a_second_finger_does_nothing_beside_a_drag_that_keeps_its_own() {
    let _root = crate::reactive::RootScope::new();
    let (drags, clicks) = (create_signal(Vec::new()), create_signal(0));
    let button = NodeRef::new();
    let (document, [track]) = toolbar_of(|| {
        [view! {
            <List spacing=0.0>
                <Slider
                    value={0.2}
                    on_drag_change={move |change| drags.update(|drags| drags.push(change))}
                />
                <Button
                    @node_ref={&button}
                    label="Press"
                    on_click={move || clicks.update(|clicks| *clicks += 1)}
                />
            </List>
        }]
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let track = harness.rect(track);
    let from = pos2(track.left() + 20.0, track.top() + 8.0);
    let beside = harness.center(button.get());

    harness.finger(1, TouchPhase::Start, from);
    harness.finger(1, TouchPhase::Move, from + vec2(40.0, 0.0));
    harness.finger(2, TouchPhase::Start, beside);
    harness.finger(1, TouchPhase::Move, from + vec2(60.0, 0.0));
    harness.finger(2, TouchPhase::End, beside);
    harness.finger(1, TouchPhase::End, from + vec2(60.0, 0.0));

    assert_eq!(drags.get_untracked(), [ValueDrag::Started, ValueDrag::Kept]);
    assert_eq!(clicks.get_untracked(), 0);
    harness.finger(2, TouchPhase::Start, beside);
    harness.finger(2, TouchPhase::End, beside);
    assert_eq!(clicks.get_untracked(), 1, "alone, it presses");
}
