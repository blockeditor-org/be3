use super::*;

const KEY_A: u32 = 30;

#[test]
fn a_window_let_go_of_lets_go_of_the_keyboard() {
    let mut harness = Harness::new();
    let _keyboard = harness.client.keyboard();
    let _pointer = harness.client.pointer();
    let (_window, id) = harness.open();
    harness.click(id);
    harness.key(KEY_A);
    assert!(harness.client.received.keyboard_entered);

    // Its tab is hidden, which its host's router says nothing of.
    harness.place(id, None);
    assert_eq!(harness.compositor().windows().focused(), None);
    assert!(
        !harness.client.received.keyboard_entered,
        "a window let go of while it has the keyboard loses it"
    );
    harness.key(KEY_A);
    assert_eq!(
        harness.client.received.keys,
        [(KEY_A, true), (KEY_A, false)],
        "no key reaches it while it is hidden"
    );
}
