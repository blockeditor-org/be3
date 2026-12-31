use super::*;
use crate::root::window::Glazier;

/// What a driver waits for (`Program::busy`): frames show plain fills until then, and pipelines are
/// still being made.
#[test]
fn the_host_is_making_its_glass_until_a_frame_hears_it_is_made() {
    let surface = OffscreenSurface::new(1, 1, OpenDevice::default());
    let window = beui_host_window::block_on(surface).expect("a GPU makes pipelines");
    let device = &window.setup().device;
    let display = be_wasm_host::Display::default();
    let glazier = Glazier::default();
    assert!(!glazier.making(), "no glass was shown yet");

    assert!(glazier.glass(device, &display).is_none());
    assert!(glazier.making());
    while glazier.glass(device, &display).is_none() {
        std::thread::yield_now();
    }
    assert!(glazier.making(), "no frame has drawn with it yet");
    assert!(glazier.newly_ready());
    assert!(!glazier.making());
}
