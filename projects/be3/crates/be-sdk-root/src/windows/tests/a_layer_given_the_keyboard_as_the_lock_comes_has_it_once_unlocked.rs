use super::*;

const LOCK: LayerId = LayerId(3);

/// Another of the app's screens, opened in the frame the lock comes in.
const LATER: LayerId = LayerId(4);

/// The lock screen over what was drawn while `locked`.
fn show(windows: &mut Windows, locked: bool) {
    let mut list = drawn();
    list.windows[0]
        .layers
        .push(layer(LATER, SCREEN_SURFACE, 0.0));
    if locked {
        let mut lock = layer(LOCK, Surface::Root(3), 0.0);
        lock.input.captures = true;
        list.windows[0].layers.push(lock);
    }
    windows.drew(list);
}

#[test]
fn a_layer_given_the_keyboard_as_the_lock_comes_has_it_once_unlocked() {
    let mut windows = Windows::new(ROOT);
    windows.drew(drawn());
    windows.focus(None, Some(SCREEN));

    show(&mut windows, true);
    // Before the focus settles in the lock screen, as a window asks for the keyboard.
    windows.focus(None, Some(LATER));
    windows.settle_focus();
    let focused = |windows: &Windows| windows.focused(None).map(|layer| layer.id);
    assert_eq!(focused(&windows), Some(LOCK));
    assert_eq!(windows.keyed(None), Some(LATER), "beneath the lock screen");

    show(&mut windows, false);
    windows.settle_focus();
    assert_eq!(focused(&windows), Some(LATER), "the one given it last");
}
