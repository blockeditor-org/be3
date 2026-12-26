use std::sync::Arc;

use super::*;
use be_lib_window_system::app::{App, SafeArea, Waker};
use be_lib_window_system::platform::{PlatformHandle, Surface, SurfaceLease, WindowHandle};
use beui_runner::Runner;
use beui_runner::renderer::Loaded;

struct Native;

impl raw_window_handle::HasWindowHandle for Native {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        Err(raw_window_handle::HandleError::Unavailable)
    }
}

impl raw_window_handle::HasDisplayHandle for Native {
    fn display_handle(
        &self,
    ) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        Err(raw_window_handle::HandleError::Unavailable)
    }
}

/// A platform whose window's surface the OS may take back, as Android's is.
struct Platform(Arc<SurfaceLease>);

impl PlatformHandle for Platform {
    fn waker(&self) -> Option<Waker> {
        Some(Waker::new(|| {}))
    }

    fn surface(&self, window: WindowId) -> Option<Surface> {
        (window == WindowId::MAIN).then(|| Surface::Leased {
            window: Arc::new(Native) as Arc<dyn WindowHandle>,
            lease: Arc::clone(&self.0),
            handed: self.0.current(),
        })
    }

    fn window_size(&self, _window: WindowId) -> Option<(u32, u32)> {
        Some((200, 100))
    }
}

struct Nothing;

impl Program for Nothing {
    fn update(&mut self, _context: &Context, _rect: Rect) {}
}

#[test]
fn a_leased_surface_stays_leased_while_its_renderer_loads() {
    let _root = crate::reactive::RootScope::new();
    let lease = SurfaceLease::new();
    let loading = Arc::clone(&lease);
    let mut app = Runner::new(context(), Box::new(Nothing)).load(Box::new(move |_surface| {
        Box::pin(async move {
            assert!(loading.held(), "the OS cannot take it back as it is probed");
            Ok(Loaded {
                renderer: Box::new(crate::native::testing::Screen(vec2(200.0, 100.0))),
                fonts: None,
            })
        })
    }));
    let mut platform = Platform(Arc::clone(&lease));

    app.resumed(&mut platform).expect("the renderer loads");
    assert!(!lease.held(), "the OS may take it back once it loaded");
    App::frame(&mut app, &mut platform, SafeArea::default())
        .expect("a frame runs on the leased surface");
}
