use super::*;

#[test]
fn a_press_held_past_its_window_moves_in_its_own_windows_pixels() {
    let mut harness = Harness::new();
    let _pointer = harness.client.pointer();
    let (_first, first) = harness.open();
    let (_second, second) = harness.open();
    let held = harness.window(first);
    let over = harness.window(second).center();

    harness.frame(vec![Input::PointerMoved(held.center())]);
    harness.frame(vec![Input::PointerButton {
        pos: held.center(),
        button: PointerButton::Primary,
        pressed: true,
    }]);
    harness.frame(vec![Input::PointerMoved(over)]);
    harness.settle();
    let local = over - held.min;
    assert_eq!(
        harness.client.received.pointer_at,
        Some((f64::from(local.x), f64::from(local.y))),
        "the window under the pointer changes nothing of where it is in the one pressed"
    );
}
