use be_wasm_host_types::Notice;

use super::*;
use crate::{DIALOG_SURFACE, SESSION_NOTICE_SURFACE, TOAST_LAYER, TOAST_SURFACE};

/// A tenth of a second a frame, and frames enough for a toast to show, or to go once it was
/// dismissed.
const FRAME: u64 = 100_000_000;
const FRAMES: usize = 40;

/// A root's surfaces fill its window, so one that shows nothing would hold megabytes for it.
#[test]
fn a_surface_of_a_roots_holds_a_texture_only_while_it_shows_something() {
    let mut root = embedding();
    let mut time = 1;
    step(&mut root, time);
    for surface in [TOAST_SURFACE, DIALOG_SURFACE, SESSION_NOTICE_SURFACE] {
        assert!(
            root.own_surface(surface).is_none(),
            "surface {surface} shows nothing"
        );
    }

    root.show_notices(vec![Notice {
        id: 1,
        message: "Only the owner can rename this folder.".to_owned(),
        failure: false,
        report: None,
        link: None,
    }]);
    let mut frame = |root: &mut Root| {
        time += FRAME;
        step(root, time)
    };
    // It slides in from beside the window.
    let done = (0..FRAMES)
        .find_map(|_| {
            let done = frame(&mut root);
            root.own_surface(TOAST_SURFACE).is_some().then_some(done)
        })
        .expect("the notice is drawn");
    let layer = layer_of(&done, TOAST_LAYER).expect("the toasts show");
    let drawn = root
        .own_surface(TOAST_SURFACE)
        .expect("what the root drew is held on the host's device");
    assert_eq!(drawn.size, layer.size, "its layer shows the whole of it");

    // It goes once its time is up, and what it was drawn on with it.
    let gone = (0..60 * FRAMES).any(|_| {
        frame(&mut root);
        root.own_surface(TOAST_SURFACE).is_none()
    });
    assert!(gone, "nothing is kept for toasts that went");
}
