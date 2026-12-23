use super::*;
use crate::test_client::{PenSeen, TouchSeen};
use beui::{Pen, PenPhase, TouchPhase};

#[test]
fn a_window_let_go_of_lets_go_of_what_presses_on_it() {
    let mut harness = Harness::new();
    harness.attach_touchscreen(true);
    let _pointer = harness.client.pointer();
    let _touch = harness.client.touch();
    let _tablets = harness.client.tablet_seat();
    let (_window, id) = harness.open();
    let pos = harness.window(id).center();
    let button = PointerButton::Primary;
    harness.frame(vec![
        finger(0, TouchPhase::Start, pos),
        Input::Pen {
            phase: PenPhase::Down(button),
            pos,
            pen: Pen::default(),
        },
        Input::PointerMoved(pos),
        Input::PointerButton {
            pos,
            button,
            pressed: true,
        },
    ]);
    harness.settle();
    assert_eq!(harness.client.received.buttons.len(), 1);

    // Its tab is hidden while they press, which its host's router says nothing of.
    harness.place(id, None);
    let received = &harness.client.received;
    let pressed: Vec<_> = received.buttons.iter().map(|(_, held)| *held).collect();
    assert_eq!(pressed, [true, false], "the button is let go");
    assert!(received.protocols.touch.contains(&TouchSeen::Cancel));
    assert!(received.protocols.pen.contains(&PenSeen::Up));
    assert!(
        received.pointer_surface.is_none(),
        "the pointer is on no window that is not shown"
    );
}
