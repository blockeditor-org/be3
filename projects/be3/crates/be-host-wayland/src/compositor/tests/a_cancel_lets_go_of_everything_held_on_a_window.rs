use super::*;
use crate::test_client::{PenSeen, PointerSeen, TouchSeen};
use beui::{Pen, PenPhase, TouchPhase, TouchpadGesture};

/// A host that composites the window tells it its pointers were cancelled as a dialog opens over
/// it, and the session's lock ends the same.
#[test]
fn a_cancel_lets_go_of_everything_held_on_a_window() {
    for locks in [false, true] {
        lets_go(locks);
    }
}

fn lets_go(locks: bool) {
    let mut store = None;
    let mut harness = Harness::showing(None, |windows| {
        store = Some(windows);
        view! {
            <Frame />
        }
    });
    let windows = store.expect("the document was built");
    harness.attach_touchscreen(true);
    let pointer = harness.client.pointer();
    let _gestures = harness.client.gestures(&pointer);
    let _touch = harness.client.touch();
    let _tablets = harness.client.tablet_seat();
    let (_window, id) = harness.open();
    let place = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(300.0, 200.0));
    windows.place(id, Some(Placed::upright(place)));
    harness.settle();

    let at = Pos2::new(50.0, 40.0);
    let button = PointerButton::Primary;
    let mut catch = beui::Catch::default();
    let mut hear = |harness: &mut Harness, inputs: Vec<Input>| {
        let now = harness.context().clock().now();
        let inputs = inputs.into_iter().map(|input| (input, now));
        let caught = catch.caught(inputs, beui::WindowId::MAIN, place.size());
        windows.deliver(id, caught, None);
        harness.settle();
    };
    hear(
        &mut harness,
        vec![
            finger(0, TouchPhase::Start, at),
            finger(1, TouchPhase::Start, at),
            Input::Pen {
                phase: PenPhase::Down(button),
                pos: at,
                pen: Pen::default(),
            },
            Input::PointerButton {
                pos: at,
                button,
                pressed: true,
            },
            Input::ScrollStarted,
            Input::Touchpad(TouchpadGesture::SwipeBegan(3)),
        ],
    );
    let pressed = |harness: &Harness| {
        let buttons = &harness.client.received.buttons;
        buttons
            .iter()
            .map(|(_, pressed)| *pressed)
            .collect::<Vec<_>>()
    };
    assert_eq!(pressed(&harness), [true]);

    if locks {
        harness.compositor().set_locked(true);
    }
    hear(
        &mut harness,
        vec![
            Input::ScrollEnded,
            Input::Touchpad(TouchpadGesture::SwipeEnded(true)),
            Input::PointersCancelled,
        ],
    );
    assert_eq!(pressed(&harness), [true, false], "locked: {locks}");
    let received = &harness.client.received;
    let cancels = received.protocols.touch.iter();
    let cancels = cancels.filter(|seen| **seen == TouchSeen::Cancel).count();
    assert_eq!(cancels, 1, "a cancel is of every finger, locked: {locks}");
    let pen = &received.protocols.pen;
    assert!(pen.contains(&PenSeen::Up), "locked: {locks}: {pen:?}");
    assert_eq!(received.axis_stops, 2, "locked: {locks}");
    let ended = received.protocols.pointer.last();
    assert_eq!(
        ended,
        Some(&PointerSeen::SwipeEnded(true)),
        "locked: {locks}"
    );
    if locks {
        assert!(received.pointer_surface.is_none(), "it does not come back");
    }
}
