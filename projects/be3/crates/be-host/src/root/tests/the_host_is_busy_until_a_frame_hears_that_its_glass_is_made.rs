use std::rc::Rc;

use be_host_base::host_state::HostStateStore;
use beui::native::Program as _;
use beui_renderer_wgpu::offscreen::OffscreenSurface;
use beui_renderer_wgpu::present::OpenDevice;

use crate::host_platform::Platform;
use crate::root::RootShell;

/// Frames show plain fills where glass goes until then, and pipelines are still being made: a driver
/// that settles waits for both.
#[test]
fn the_host_is_busy_until_a_frame_hears_that_its_glass_is_made() {
    let core = Platform::new(HostStateStore::open(":memory:").expect("the host state opens"));
    let mut shell = RootShell::new("no root".to_owned(), core, Rc::default());
    let busy = |shell: &RootShell| {
        let busy = shell.busy();
        busy.iter()
            .any(|why| why == "what draws glass is being made")
    };
    assert!(!busy(&shell), "no glass was shown yet");

    let surface = OffscreenSurface::new(1, 1, OpenDevice::default());
    let window = beui_host_window::block_on(surface).expect("a GPU makes pipelines");
    shell.surfaces.glass_made(&window.setup().device);
    assert!(busy(&shell), "no frame has drawn with it yet");
    shell.surfaces.glaze(&mut shell.document);
    assert!(!busy(&shell));
}
