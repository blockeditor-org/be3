use super::*;
use crate::primitives::*;
use crate::reactive::*;
use beui::input::PointerPress;

/// A frame hears only where a finger last moved, so a key pressed as it swiped comes before all of
/// its movement, and may come after the press would have been held had the finger rested.
#[test]
fn a_swipe_a_key_comes_before_in_a_late_frame_is_no_hold() {
    let _root = crate::reactive::RootScope::new();
    let held = create_signal(0);
    let scroll = NodeRef::new();
    let document = build_node(move || {
        let press = beui::styled::Press::new().on_secondary_press(move |_: PointerPress| {
            held.update(|held| *held += 1);
            true
        });
        view! {
            <styled::Scroll @node_ref=&scroll>
                <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                    <Frame width=300.0 height=3000.0 />
                </Interactive>
            </styled::Scroll>
        }
    });
    let scroll = scroll.get();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let millis = Duration::from_millis;
    let from = pos2(50.0, 280.0);
    let down = (millis(0), touch_event(1, TouchPhase::Start, from));
    let shift = Input::Modifiers(Modifiers {
        shift: true,
        ..Modifiers::default()
    });
    let moved = touch_event(1, TouchPhase::Move, pos2(50.0, 120.0));
    harness.late_frame(
        millis(900),
        [down, (millis(600), shift), (millis(800), moved)],
    );
    harness.frame(Vec::new());
    assert_eq!(held.get_untracked(), 0, "the finger never rested");
    assert!(harness.document().scroll_offset(scroll) > 100.0);
}
