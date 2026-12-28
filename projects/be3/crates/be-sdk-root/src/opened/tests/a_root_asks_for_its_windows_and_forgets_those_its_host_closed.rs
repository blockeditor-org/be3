use be_lib_geometry::vec2;
use be_wasm_root_api::{ShownWindow, WindowSize};

use super::*;

fn request(windows: Vec<ShownWindow>, reports: &[WindowReport]) -> FrameRequest {
    FrameRequest {
        time: 0,
        wall_clock: 0,
        utc_offset: 0,
        preferences: Vec::new(),
        windows,
        reports: WindowReport::encode_all(reports),
        held: None,
        presents_late: false,
        clock_stopped: false,
        stepped_while_recent: true,
        host_popups: Vec::new(),
        displays: Vec::new(),
    }
}

const SHOWN: WindowSize = WindowSize {
    width: 120.0,
    height: 90.0,
    pixels_per_point: 2.0,
};

#[test]
fn a_root_asks_for_its_windows_and_forgets_those_its_host_closed() {
    let (second, third) = (WindowId::from_raw(7), WindowId::from_raw(8));
    let mut windows = OpenedWindows::default();
    windows.open(second, WindowPlacement::AtPointer, vec2(120.0, 90.0));
    windows.open(third, WindowPlacement::AtPointer, vec2(10.0, 10.0));
    let asked = WindowRequest::decode_all(&windows.take_requests()).expect("its requests read");
    assert_eq!(
        asked.iter().map(WindowRequest::window).collect::<Vec<_>>(),
        [second, third]
    );
    assert!(windows.take_requests().is_empty(), "asked once");
    assert_eq!(windows.shown(second), None, "not shown yet");

    let closed = windows
        .heard(&request(
            vec![ShownWindow {
                window: Some(second.raw()),
                size: SHOWN,
                safe_area: Default::default(),
            }],
            &[WindowReport::Closed(third)],
        ))
        .expect("its host's reports read");
    assert_eq!(closed, [third]);
    assert_eq!(windows.shown(second).map(|shown| shown.size), Some(SHOWN));
    assert!(!windows.is_open(third), "the host closed it");

    windows.close(second);
    assert_eq!(
        WindowRequest::decode_all(&windows.take_requests()).expect("its requests read"),
        [WindowRequest::Close(second)]
    );
    windows.close(second);
    assert!(
        windows.take_requests().is_empty(),
        "a closed window is not closed again"
    );
}
