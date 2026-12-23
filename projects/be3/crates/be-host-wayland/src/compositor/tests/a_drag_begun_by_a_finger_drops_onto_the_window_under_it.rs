use super::*;
use crate::selection::client;
use beui::TouchPhase;

#[test]
fn a_drag_begun_by_a_finger_drops_onto_the_window_under_it() {
    let mut harness = Harness::new();
    harness.attach_touchscreen(true);
    let _touch = harness.client.touch();
    let device = harness.client.data_device();
    let (from, first) = harness.open();
    let (onto, second) = harness.open();
    let start = harness.window(first).center();
    let end = harness.window(second).center();

    harness.frame(vec![finger(0, TouchPhase::Start, start)]);
    harness.settle();
    let serial = harness
        .client
        .received
        .serial
        .expect("the touch carried a serial");
    harness.client.start_drag(&device, &from.surface, serial);
    harness.settle();
    harness.frame(vec![finger(0, TouchPhase::Move, pos2(end.x, end.y - 20.0))]);
    harness.frame(vec![finger(0, TouchPhase::Move, end)]);
    harness.settle();
    assert_eq!(client::drop_target().as_ref(), Some(&onto.surface));

    harness.frame(vec![finger(0, TouchPhase::End, end)]);
    harness.settle();
    assert_eq!(client::dropped_on().as_ref(), Some(&onto.surface));
}
