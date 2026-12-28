use super::*;

#[test]
fn a_root_that_keeps_waking_itself_without_answering_stops_at_its_patience() {
    let mut root = root_unpaced().with_patience(Duration::from_millis(100));
    // The root wakes itself every step and never answers, so it is stepped again and again.
    let drawn = root.frame(
        FrameRequest {
            time: SPINS,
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
        Instant::now(),
    );
    assert!(
        drawn.is_err(),
        "the frame gave up on the spinning root at its patience"
    );
    assert!(
        root.frame(
            FrameRequest {
                time: 1,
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
            Instant::now() + PATIENT
        )
        .is_err(),
        "a root that stopped draws nothing again"
    );
}
