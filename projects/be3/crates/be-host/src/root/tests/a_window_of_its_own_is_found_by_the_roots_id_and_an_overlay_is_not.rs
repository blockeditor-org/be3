use be_lib_ui_types::window::{WindowId, WindowLevel, WindowPlacement, WindowRequest, WindowRole};
use be_lib_window_system::window::WindowSize;
use beui_host::native::testing::{Showing, Stepped};

use crate::root::window::Surfaces;

fn open(window: WindowId) -> Vec<WindowRequest> {
    vec![WindowRequest::Open {
        window,
        size: beui::vec2(200.0, 100.0),
        placement: WindowPlacement::AtPointer,
        role: WindowRole::Normal,
        level: WindowLevel::Normal,
    }]
}

/// The root numbers its windows itself, so an id of its names another window in the document. The
/// on-screen keyboard takes its room by the document's.
#[test]
fn a_window_of_its_own_is_found_by_the_roots_id_and_an_overlay_is_not() {
    let window = WindowId::next();
    let (mut document, mut surfaces) = Surfaces::document(false, None);
    surfaces.request(open(window), &mut document);
    assert_eq!(surfaces.alone_in(None), Some(WindowId::MAIN));
    assert_eq!(surfaces.alone_in(Some(window.raw())), None);

    let (document, mut surfaces) = Surfaces::document(false, None);
    let context = beui::native::Context::new(beui_host::native::SkrifaFonts::default());
    let size = beui::vec2(400.0, 300.0);
    let size = WindowSize { size, scale: 1.0 };
    let mut host = Stepped::hosting_windows(context, Showing(document), size);
    host.frame(Vec::new());
    surfaces.request(open(window), &mut host.program_mut().0);
    let output = host.frame(Vec::new());
    let shown = output.windows.last().expect("the window shows").id;
    assert_ne!(shown, window);
    assert_eq!(surfaces.alone_in(Some(window.raw())), Some(shown));
}
