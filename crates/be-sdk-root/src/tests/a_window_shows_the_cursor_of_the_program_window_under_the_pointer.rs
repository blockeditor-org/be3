use be_lib_layers::{LayerList, WindowLayers};
use be_lib_ui_types::Input;

use super::*;

#[test]
fn a_window_shows_the_cursor_of_the_program_window_under_the_pointer() {
    // A program window (a surface the host owns) at (40, 20): over it, the window asks its host
    // for the cursor its program asks for; off it, for none.
    let mut windows = Windows::new(LayerId(0));
    let mut own = shown_at((0.0, 0.0), 1.0);
    own.id = LayerId(0);
    own.surface = Surface::Root(0);
    let mut program = shown_at((40.0, 20.0), 1.0);
    program.surface = Surface::Host(9);
    windows.drew(LayerList {
        windows: vec![WindowLayers {
            window: None,
            layers: vec![own, program],
        }],
    });
    windows.route(None, vec![Input::PointerMoved(pos2(100.0, 100.0)).into()]);
    assert_eq!(
        requests(&windows, None, |_| None).cursor_window,
        Some(9),
        "over the program window, its program's cursor"
    );
    windows.route(None, vec![Input::PointerMoved(pos2(10.0, 10.0)).into()]);
    assert_eq!(
        requests(&windows, None, |_| None).cursor_window,
        None,
        "off it, the window's own"
    );
}
