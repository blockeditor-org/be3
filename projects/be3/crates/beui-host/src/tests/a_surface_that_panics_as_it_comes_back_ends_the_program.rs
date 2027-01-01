use std::sync::Arc;

use super::*;
use be_lib_window_system::app::{App, Waker};
use be_lib_window_system::platform::{PlatformHandle, Surface, SurfaceLease, WindowHandle};
use beui_runner::Runner;
use beui_runner::renderer::{Loaded, Renderer};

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

/// A renderer whose GPU refuses each surface after the first, which panics as wgpu's errors do.
struct Refused {
    attached: bool,
}

impl Renderer for Refused {
    fn info(&self) -> beui_core::context::RendererInfo {
        beui_core::context::RendererInfo::default()
    }

    fn attach(
        &mut self,
        _window: Arc<dyn WindowHandle>,
        _width: u32,
        _height: u32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if std::mem::replace(&mut self.attached, true) {
            panic!("the surface was refused");
        }
        Ok(())
    }

    fn resize(&mut self, _width: u32, _height: u32) {}

    fn physical(&self) -> Option<Vec2> {
        Some(vec2(200.0, 100.0))
    }

    fn prepare(&mut self, _output: &WindowOutput, _scale: f32, _background: Color32) -> bool {
        true
    }

    fn present(&mut self, _background: Color32) -> bool {
        false
    }
}

struct Unsaved(Signal<bool>);

impl Program for Unsaved {
    fn update(&mut self, _context: &Context, _rect: Rect) {}

    fn exiting(&mut self, failed: bool) {
        self.0.set(failed);
    }
}

#[test]
fn a_surface_that_panics_as_it_comes_back_ends_the_program() {
    let _root = crate::reactive::RootScope::new();
    let heard = create_signal(false);
    let mut app = Runner::new(context(), Box::new(Unsaved(heard))).load(Box::new(|_surface| {
        Box::pin(async {
            Ok(Loaded {
                renderer: Box::new(Refused { attached: false }),
                fonts: None,
            })
        })
    }));
    let mut platform = Platform(SurfaceLease::new());
    app.resumed(&mut platform).expect("the first surface");
    App::suspended(&mut app, WindowId::MAIN);

    let refused = app.resumed(&mut platform);
    assert_eq!(refused, Err("the surface was refused".to_owned()));
    assert!(
        app.exited(),
        "no platform goes on with a window that nothing draws"
    );
    assert!(heard.get(), "the program hears that it failed");
    assert!(app.outcome().is_err());
}
