use super::*;
use crate::test_client::TouchSeen;
use beui::TouchPhase;

#[test]
fn a_finger_held_on_a_window_stays_on_it_past_its_edge() {
    let mut harness = Harness::new();
    harness.attach_touchscreen(true);
    let _touch = harness.client.touch();
    let (first, first_id) = harness.open();
    let (_second, second_id) = harness.open();
    let held = harness.window(first_id);
    let over = harness.window(second_id).center();
    assert!(!held.contains(over));

    harness.frame(vec![finger(0, TouchPhase::Start, held.center())]);
    harness.frame(vec![finger(0, TouchPhase::Move, over)]);
    harness.frame(vec![finger(0, TouchPhase::End, over)]);
    harness.settle();

    let local = |at: Pos2| (f64::from(at.x - held.min.x), f64::from(at.y - held.min.y));
    let (down, moved) = (local(held.center()), local(over));
    assert_eq!(
        harness.client.received.protocols.touch,
        [
            TouchSeen::Down(first.surface.clone(), 0, down.0, down.1),
            TouchSeen::Frame,
            TouchSeen::Motion(0, moved.0, moved.1),
            TouchSeen::Frame,
            TouchSeen::Up(0),
            TouchSeen::Frame,
        ],
        "the window under it hears nothing of it"
    );
}
