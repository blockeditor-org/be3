use super::*;
use crate::test_client::PointerSeen;
use beui::vec2;

#[test]
fn taking_back_a_locked_pointer_lasts_until_its_window_is_clicked() {
    let mut harness = Harness::new();
    let pointer = harness.client.pointer();
    let _relative = harness.client.relative_pointer(&pointer);
    let _keyboard = harness.client.keyboard();
    let (window, id) = harness.open();
    harness.click(id);
    let _locked = harness.client.lock_pointer(&window.surface, &pointer);
    harness.settle();

    let unlocked = (Input::PointerUnlocked, Instant::now());
    let windows = harness.compositor().windows();
    windows.deliver(id, [unlocked], None);
    harness.settle();
    harness.frame(vec![Input::PointerMotion(vec2(5.0, 0.0))]);
    harness.settle();
    assert_eq!(
        harness.client.received.protocols.pointer,
        [PointerSeen::Locked, PointerSeen::Unlocked],
        "the host takes the pointer back, and raw motion no longer reaches the window"
    );
    assert_eq!(
        harness.compositor().keyboard_window().map(|info| info.id),
        Some(id),
        "the window keeps the keyboard"
    );

    harness.client.received.protocols.pointer.clear();
    harness.click(id);
    assert_eq!(
        harness.client.received.protocols.pointer,
        [PointerSeen::Locked],
        "clicking the window gives it its lock again"
    );
}
