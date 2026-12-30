use super::*;
use crate::dock::{DockBarPlacement, DockEdge};
use crate::{WindowReport, WindowRequest};

#[test]
fn dragging_the_grip_of_a_bar_in_a_hosted_window_asks_its_host_to_move_it() {
    let _root = crate::reactive::RootScope::new();
    let placement = DockBarPlacement::Window {
        edge: DockEdge::Top,
        origin: pos2(60.0, 60.0),
    };
    let (document, dock) = bar_dock(placement, false);
    let mut harness = Harness::hosting_windows(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let window = harness.document().window_of(harness.find("bar.9"));
    assert!(!window.is_main(), "the bar has a window of its own");
    // The host says where both are, which is no reason to take the bar's for one in the dock.
    for (window, origin) in [
        (crate::WindowId::MAIN, pos2(100.0, 100.0)),
        (window, pos2(160.0, 160.0)),
    ] {
        harness.report_window(WindowReport::Moved { window, origin });
    }
    harness.frame(Vec::new());
    let before = dock.layout.bar_placement(&9);
    let grip = harness.center(harness.find("dock.bar.9.grip"));
    harness.take_window_requests();

    press_in(&mut harness, window, grip, true);
    let along = grip + vec2(30.0, 20.0);
    harness.frame_in(window, vec![Input::PointerMoved(along)]);
    press_in(&mut harness, window, along, false);

    assert!(
        harness
            .take_window_requests()
            .contains(&WindowRequest::BeginMove(window)),
        "a press on the grip hands the move to the host"
    );
    assert_eq!(
        dock.layout.bar_placement(&9),
        before,
        "the dock leaves moving the window to its host"
    );
}
