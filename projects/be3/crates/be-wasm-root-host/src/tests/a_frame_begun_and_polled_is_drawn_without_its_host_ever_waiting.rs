use super::*;

pub(super) fn request(time: u64) -> FrameRequest {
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
    }
}

/// A host that draws something else meanwhile (Space, over the compositor) polls the root's frame
/// each time it is woken, and at the frame's deadline.
#[test]
fn a_frame_begun_and_polled_is_drawn_without_its_host_ever_waiting() {
    let mut root = root_unpaced().with_patience(PATIENT);
    let (woken, wakes) = std::sync::mpsc::channel();
    root.on_wake(move || {
        // The test may have ended.
        let _ = woken.send(());
    });
    root.begin_frame(request(1), Instant::now() + PATIENT)
        .expect("the root runs");
    let done = loop {
        match root.poll_frame() {
            Polled::Drawn(done) => break done.expect("the root draws"),
            Polled::Pending { .. } => {
                assert!(root.drawing());
                wakes
                    .recv_timeout(PATIENT)
                    .expect("what the frame waits on wakes the host");
            }
        }
    };
    assert!(!root.drawing());
    assert_eq!(
        shown(&done),
        vec![ROOT_LAYER, CHILD_LAYER],
        "the frame had its child's answer"
    );

    // A child that never answers leaves the frame pending, and never the host waiting.
    let deadline = Instant::now() + PATIENT;
    root.begin_frame(request(HANGS_CHILD), deadline)
        .expect("the root runs");
    let Polled::Pending { until } = root.poll_frame() else {
        panic!("nothing answered the frame");
    };
    assert_eq!(until, deadline);
}
