use beui::{Pen, PenPhase};

use super::*;
use crate::state::Grab;

#[test]
fn a_move_asked_from_a_pen_held_on_a_window_that_takes_tablets_begins_one() {
    let mut harness = Harness::new();
    let _tablets = harness.client.tablet_seat();
    let (window, id) = harness.open();
    let toplevel = window.toplevel.clone().expect("the window is a toplevel");
    let seat = harness.client.seat.clone().expect("the client has a seat");
    let pen = |phase, pos| Input::Pen {
        phase,
        pos,
        pen: Pen::default(),
    };
    let at = harness.window(id).center();
    let asked = |harness: &mut Harness| harness.compositor().windows().grab(id);

    harness.frame(vec![pen(PenPhase::Move, at)]);
    harness.frame(vec![pen(PenPhase::Down(PointerButton::Primary), at)]);
    harness.settle();
    let serial = harness.client.received.serial.expect("the pen reached it");
    toplevel._move(&seat, serial);
    harness.settle();
    assert_eq!(asked(&mut harness), Some((1, Grab::Move)));

    harness.frame(vec![pen(PenPhase::Up(PointerButton::Primary), at)]);
    harness.settle();
    toplevel._move(&seat, serial);
    harness.settle();
    assert_eq!(
        asked(&mut harness),
        Some((1, Grab::Move)),
        "one asked after the pen was lifted carries nothing"
    );
}
