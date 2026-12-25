use be_lib_ui_types::window::{WindowId, WindowLevel, WindowPlacement, WindowRequest, WindowRole};
use be_lib_window_system::window::{Rgba, SystemBars, WindowSize};
use be_wasm_root_api::AskedOfWindow;
use beui_host::native::testing::{Showing, Stepped};

use crate::root::window::Surfaces;

const LIGHT: Rgba = Rgba([243, 245, 248, 255]);
const DARK: Rgba = Rgba([14, 17, 23, 255]);

/// The background and the bars each window shows in the next frame, the host's own first.
fn shown(host: &mut Stepped<Showing>) -> Vec<(Rgba, SystemBars)> {
    let output = host.frame(Vec::new());
    let windows = output
        .windows
        .iter()
        .map(|window| &window.window.appearance);
    windows
        .map(|appearance| (appearance.clear_color, appearance.system_bars))
        .collect()
}

/// The host's own window opens over the background it kept, before the root drew anything; one
/// the root opens, over the host's own's until the root asks one of it.
#[test]
fn a_window_opens_over_the_background_kept_and_takes_the_one_the_root_asks() {
    let (document, mut surfaces) = Surfaces::document(false, Some(LIGHT.0));
    let context = beui::native::Context::new(beui_host::native::SkrifaFonts::default());
    let size = beui::vec2(400.0, 300.0);
    let size = WindowSize { size, scale: 1.0 };
    let mut host = Stepped::hosting_windows(context, Showing(document), size);
    let light = (LIGHT, SystemBars::Light);
    let dark = (DARK, SystemBars::Dark);
    assert_eq!(shown(&mut host), [light]);

    let window = WindowId::next();
    let open = WindowRequest::Open {
        window,
        size: beui::vec2(200.0, 100.0),
        placement: WindowPlacement::AtPointer,
        role: WindowRole::Normal,
        level: WindowLevel::Normal,
    };
    surfaces.request(vec![open], &mut host.program_mut().0);
    assert_eq!(shown(&mut host), [light, light]);

    let asked = |window| AskedOfWindow {
        background: Some(DARK.0),
        ..AskedOfWindow::nothing(window)
    };
    surfaces.set_backgrounds(&[asked(Some(window.raw()))], &mut host.program_mut().0);
    assert_eq!(shown(&mut host), [light, dark]);
    surfaces.set_backgrounds(&[asked(None)], &mut host.program_mut().0);
    assert_eq!(shown(&mut host), [dark, dark]);
}
