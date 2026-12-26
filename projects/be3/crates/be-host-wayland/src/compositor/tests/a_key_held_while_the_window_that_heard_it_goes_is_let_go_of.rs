use super::*;

const KEY_LEFTCTRL: u32 = 29;

#[test]
fn a_key_held_while_the_window_that_heard_it_goes_is_let_go_of() {
    let mut harness = Harness::new();
    let _keyboard = harness.client.keyboard();
    let _pointer = harness.client.pointer();
    let (_first, first) = harness.open();
    let (_second, second) = harness.open();
    harness.place(second, None);
    harness.click(first);
    harness.client.received.keyboard.clear();
    harness.frame(vec![stroke(Some(Key::Ctrl), KEY_LEFTCTRL, true)]);

    // The two are tabs of one window: the second shows in the frame the first is hidden in, and
    // takes the keyboard. The router forgot who heard Ctrl, so its release comes to neither.
    let shown = harness.window(first);
    let shell = harness.stepped.program_mut();
    shell.placed.insert(first, None);
    shell.placed.insert(second, Some(Placed::upright(shown)));
    harness.settle();
    let state = &harness.compositor().server().state;
    assert_eq!(state.keyboard_window(), Some(second));
    assert!(
        state.keyboard().pressed_keys().is_empty(),
        "the window that takes the keyboard has no key held that nothing will let go"
    );
    assert_eq!(
        harness.client.received.keyboard,
        [
            Heard::Key(KEY_LEFTCTRL, true),
            Heard::Leave,
            Heard::Enter(Vec::new()),
        ]
    );
}
