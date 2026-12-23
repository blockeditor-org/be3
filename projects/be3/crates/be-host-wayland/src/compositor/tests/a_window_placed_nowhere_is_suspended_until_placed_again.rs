use super::*;

#[test]
fn a_window_placed_nowhere_is_suspended_until_placed_again() {
    let mut harness = Harness::new();
    let (_window, id) = harness.open();
    let shown = harness.window(id);
    assert!(!harness.client.received.suspended);

    harness.place(id, None);
    assert!(
        harness.client.received.suspended,
        "a window placed nowhere is suspended, so its program can stop drawing"
    );
    assert!(harness.compositor().windows().suspended(id));
    assert_eq!(
        harness.client.received.size,
        Some((SHOWN.x as i32, SHOWN.y as i32)),
        "it keeps the size it was last placed at"
    );

    harness.place(id, Some(Placed::upright(shown)));
    assert!(
        !harness.client.received.suspended,
        "placed again, it is no longer suspended"
    );
}
