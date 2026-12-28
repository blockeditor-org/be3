use be_wasm_root_testing::WAKES_ONCE;

use super::*;

#[test]
fn a_frame_answered_in_a_step_that_outlasts_the_patience_is_still_drawn() {
    let mut root = root_unpaced();
    let request = FrameRequest {
        time: WAKES_ONCE,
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
    root.begin_frame(request, Instant::now())
        .expect("the frame begins");
    root.core.step().expect("the root answers it in this step");
    // As if that step had taken the whole patience, as a slow phone's first may.
    let drawing = root
        .core
        .drawing
        .as_mut()
        .expect("the frame is being drawn");
    drawing.give_up = Instant::now();
    let Progress::Drawn(drawn) = root.core.advance(None) else {
        panic!("the frame ended");
    };
    let done = drawn.expect("the answer is taken, however late it came");
    assert_eq!(shown(&done), vec![ROOT_LAYER]);
}
