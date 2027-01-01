use be_lib_layers::Area;
use be_wasm_root_api::SafeArea;

use super::*;
use crate::{MENU_BUTTON, MENU_LAYER, ROOT_LAYER};

/// Its own surface fills the window, and its menu's button stays clear of what the platform
/// covers.
#[test]
fn a_root_keeps_clear_of_what_covers_its_windows_edges() {
    let mut root = embedding();
    let mut frame = |time, safe_area| {
        let windows = vec![ShownWindow {
            window: None,
            size: window(),
            safe_area,
        }];
        let request = FrameRequest {
            windows,
            ..request(time)
        };
        let done = root.frame(request, Instant::now() + PATIENT);
        done.expect("the root draws")
    };
    let button = |done: &FrameDone| {
        let menu = layer_of(done, MENU_LAYER).expect("the menu's button shows");
        match menu.input.hit {
            Area::Region(rects) => *rects.last().expect("its button is hit"),
            other => panic!("the menu is hit only where it is: {other:?}"),
        }
    };
    let (width, height) = WINDOW;
    frame(0, SafeArea::default());
    let done = frame(NO_SESSION, SafeArea::default());
    assert_eq!(button(&done).right_top(), be_lib_geometry::pos2(width, 0.0));

    let covered = SafeArea {
        left: 0.0,
        top: 24.0,
        right: 10.0,
        bottom: 48.0,
        keyboard: 0.0,
    };
    let done = frame(NO_SESSION + 1, covered);
    let button = button(&done);
    assert_eq!(
        button.right_top(),
        be_lib_geometry::pos2(width - 10.0, 24.0)
    );
    assert_eq!(button.width(), MENU_BUTTON);
    let own = layer_of(&done, ROOT_LAYER).expect("its own surface shows");
    assert_eq!(own.size, (width as u32, height as u32));
}
