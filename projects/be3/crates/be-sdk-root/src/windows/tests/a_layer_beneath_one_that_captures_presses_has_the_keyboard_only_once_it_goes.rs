use super::*;

/// A dialog and the lock screen, each over the whole window.
const DIALOG: LayerId = LayerId(2);
const LOCK: LayerId = LayerId(3);

/// Another of an app's screens, opened meanwhile.
const LATER: LayerId = LayerId(4);

/// `drawn` with the capturing layers `over` it.
fn under(over: &[LayerId]) -> LayerList {
    let mut list = drawn();
    let layers = &mut list.windows[0].layers;
    layers.push(layer(LATER, SCREEN_SURFACE, 0.0));
    for id in over {
        let mut capturing = layer(*id, Surface::Root(id.0 as u32), 0.0);
        capturing.input.captures = true;
        layers.push(capturing);
    }
    list
}

fn focused(windows: &Windows) -> Option<LayerId> {
    windows.focused(None).map(|layer| layer.id)
}

#[test]
fn a_layer_beneath_one_that_captures_presses_has_the_keyboard_only_once_it_goes() {
    let mut windows = Windows::new(ROOT);
    let show = |windows: &mut Windows, over: &[LayerId]| {
        windows.drew(under(over));
        windows.settle_focus();
    };
    show(&mut windows, &[]);
    windows.focus(None, Some(SCREEN));

    show(&mut windows, &[DIALOG]);
    assert_eq!(focused(&windows), Some(DIALOG), "a dialog takes it");
    show(&mut windows, &[DIALOG, LOCK]);
    assert_eq!(focused(&windows), Some(LOCK), "and the lock screen from it");
    assert_eq!(windows.focus(None, Some(LATER)), [], "no layer beneath");
    assert_eq!(windows.focus(None, None), [], "and nothing takes it away");
    assert_eq!(focused(&windows), Some(LOCK));

    show(&mut windows, &[DIALOG]);
    assert_eq!(
        focused(&windows),
        Some(DIALOG),
        "unlocked, the dialog again"
    );
    show(&mut windows, &[]);
    assert_eq!(
        focused(&windows),
        Some(LATER),
        "then the last asked to have it"
    );
    windows.focus(None, None);
    show(&mut windows, &[]);
    assert_eq!(focused(&windows), None, "what was kept for it is forgotten");
}
