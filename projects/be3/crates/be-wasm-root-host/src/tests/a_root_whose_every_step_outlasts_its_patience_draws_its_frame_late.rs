use super::*;

/// A slow phone's frame may take several steps, each longer than the patience: with none, every
/// step is.
#[test]
fn a_root_whose_every_step_outlasts_its_patience_draws_its_frame_late() {
    let mut root = root_unpaced().with_patience(Duration::ZERO);
    let done = root
        .frame(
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
            Instant::now(),
        )
        .expect("a root that is only slow is not one that stopped");
    assert_eq!(shown(&done), vec![ROOT_LAYER]);
}
