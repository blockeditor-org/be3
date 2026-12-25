use super::*;
use crate::primitives::*;
use crate::reactive::*;
use beui::input::PointerPress;

/// A frame hears only where a finger last moved, which may be long after the press would have been
/// held had the finger rested.
#[test]
fn a_swipe_a_late_frame_brings_whole_is_no_hold() {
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
    let moves = (1..=80).map(|step: u8| {
        let to = pos2(50.0, 280.0 - f32::from(step) * 2.0);
        let at = millis(u64::from(step) * 10);
        (at, touch_event(1, TouchPhase::Move, to))
    });
    harness.late_frame(millis(900), std::iter::once(down).chain(moves));
    harness.frame(Vec::new());
    assert_eq!(held.get_untracked(), 0, "the finger never rested");
    assert!(harness.document().scroll_offset(scroll) > 100.0);
}
