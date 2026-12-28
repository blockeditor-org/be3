use super::*;

use crate::watch::Watch;

#[test]
fn a_root_that_never_ends_a_step_is_interrupted() {
    let mut root = root_unpaced();
    let guest = &mut root.core.guest;
    let interrupter = guest.app.interrupter();
    guest.watch = Watch::start(Duration::from_millis(200), move || interrupter.interrupt())
        .expect("its thread starts");
    let request = |time| FrameRequest {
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
    };

    let drawn = root.frame(request(LOOPS), Instant::now() + PATIENT);

    let why = drawn.expect_err("its step was ended");
    assert!(why.contains("a step of it did not end"), "{why}");
    assert!(
        root.frame(request(1), Instant::now() + PATIENT).is_err(),
        "a root that stopped draws nothing again"
    );
}
