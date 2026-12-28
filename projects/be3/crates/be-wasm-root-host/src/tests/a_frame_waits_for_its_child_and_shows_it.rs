use super::*;

#[test]
fn a_frame_waits_for_its_child_and_shows_it() {
    let mut root = root();
    for time in [1, 2] {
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
        assert_eq!(
            shown(&done),
            vec![ROOT_LAYER, CHILD_LAYER],
            "frame {time} waited for its child's answer, so it shows the child over the root"
        );
    }
}
