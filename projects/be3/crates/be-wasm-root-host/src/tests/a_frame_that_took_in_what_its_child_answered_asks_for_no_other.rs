use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn a_frame_that_took_in_what_its_child_answered_asks_for_no_other() {
    let mut root = root();
    let wakes = Arc::new(AtomicUsize::new(0));
    let woken = Arc::clone(&wakes);
    root.on_wake(move || {
        woken.fetch_add(1, Ordering::SeqCst);
    });
    // Its child starts in the first ones.
    for time in 1..=5 {
        wakes.store(0, Ordering::SeqCst);
        let done = root
            .frame(
                FrameRequest {
                    time,
                    wall_clock: 0,
                    utc_offset: 0,
                    preferences: Default::default(),
                    windows: vec![be_wasm_root_api::ShownWindow {
                        window: None,
                        size: window(),
                        safe_area: Default::default(),
                    }],
                    reports: Vec::new(),
                    held: None,
                    presents_late: false,
                    clock_stopped: false,
                    stepped_while_recent: true,
                    host_popups: Vec::new(),
                    displays: Vec::new(),
                },
                Instant::now() + PATIENT,
            )
            .expect("the root draws");
        assert_eq!(shown(&done), vec![ROOT_LAYER, CHILD_LAYER]);
    }
    assert_eq!(
        wakes.load(Ordering::SeqCst),
        0,
        "the last took in all that rang while it was drawn"
    );
}
