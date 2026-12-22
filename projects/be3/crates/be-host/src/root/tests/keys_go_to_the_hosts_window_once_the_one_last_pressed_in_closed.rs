use be_lib_ui_types::window::{WindowLevel, WindowPlacement, WindowRole};

use crate::root::window::Surfaces;
use crate::root::{Input, WindowId, WindowRequest};

#[test]
fn keys_go_to_the_hosts_window_once_the_one_last_pressed_in_closed() {
    let (mut document, mut surfaces) = Surfaces::document(false, None);
    let window = WindowId::next();
    let open = WindowRequest::Open {
        window,
        size: beui::vec2(200.0, 100.0),
        placement: WindowPlacement::AtPointer,
        role: WindowRole::Normal,
        level: WindowLevel::Normal,
    };
    surfaces.request(vec![open], &mut document);
    let press = Input::PointerButton {
        pos: beui::pos2(20.0, 20.0),
        button: beui::PointerButton::Primary,
        pressed: true,
    };
    let key = Input::Text("a".to_owned());
    assert_eq!(surfaces.retarget(WindowId::MAIN, press, 1.0).0, window);
    let keyed = surfaces.retarget(WindowId::MAIN, key.clone(), 1.0);
    assert_eq!(keyed.0, window);
    // As its display unplugged.
    surfaces.request(vec![WindowRequest::Close(window)], &mut document);
    let keyed = surfaces.retarget(WindowId::MAIN, key, 1.0);
    assert_eq!(keyed.0, WindowId::MAIN);
}
