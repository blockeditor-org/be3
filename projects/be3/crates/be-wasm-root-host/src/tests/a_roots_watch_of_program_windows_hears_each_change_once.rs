use std::sync::atomic::{AtomicUsize, Ordering};

use be_wasm_host_types::WindowState;
use be_wasm_root_api::ProgramWindow;
use be_wasm_root_testing::{WATCHES_WINDOWS, WINDOWS_LAYER};

use super::*;

fn program_window(id: u64, title: &str) -> ProgramWindow {
    ProgramWindow {
        id,
        state: WindowState {
            title: title.to_owned(),
            icon: None,
            group: String::new(),
            raised: 0,
            rung: 0,
            minimized: 0,
            fullscreen: false,
            unresponsive: false,
            notice: None,
            menu_asked: None,
            grab_asked: None,
            intrinsic: None,
            asks: Default::default(),
        },
    }
}

/// What the root's watch heard by its frame at `WATCHES_WINDOWS`: how many answers, and how many
/// windows the last held.
fn heard(root: &mut Root) -> (f32, f32) {
    let done = step(root, WATCHES_WINDOWS);
    let origin = layer_of(&done, WINDOWS_LAYER)
        .expect("the frame shows what the watch heard")
        .transform
        .origin();
    (origin.x, origin.y)
}

#[test]
fn a_roots_watch_of_program_windows_hears_each_change_once() {
    let mut root = root();
    let woken = Arc::new(AtomicUsize::new(0));
    let rung = Arc::clone(&woken);
    root.on_wake(move || {
        rung.fetch_add(1, Ordering::Relaxed);
    });
    heard(&mut root);
    assert_eq!(
        heard(&mut root),
        (1.0, 0.0),
        "a watch that saw nothing is answered at once, with no windows"
    );

    woken.store(0, Ordering::Relaxed);
    root.show_windows(Vec::new());
    assert_eq!(
        woken.load(Ordering::Relaxed),
        0,
        "the same windows wake no one"
    );
    assert_eq!(heard(&mut root), (1.0, 0.0), "nor answer the watch");

    root.show_windows(vec![program_window(7, "Terminal")]);
    assert_eq!(
        woken.load(Ordering::Relaxed),
        1,
        "a change answers the watch waiting on it, which wakes the root's host"
    );
    assert_eq!(
        heard(&mut root),
        (2.0, 1.0),
        "the watch hears the change once"
    );

    woken.store(0, Ordering::Relaxed);
    root.show_windows(vec![program_window(7, "Terminal")]);
    assert_eq!(woken.load(Ordering::Relaxed), 0);
    assert_eq!(
        heard(&mut root),
        (2.0, 1.0),
        "the same window again is no change"
    );

    root.show_windows(vec![program_window(7, "Terminal: ~/src")]);
    assert_eq!(
        heard(&mut root),
        (3.0, 1.0),
        "what a window says of itself changing is a change"
    );
}
