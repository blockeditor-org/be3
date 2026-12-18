use std::sync::Arc;

use super::*;
use be_lib_window_system::app::MainWindow;
use be_lib_window_system::app::{AccessibilityRequest, App, SafeArea, Setup, Waker};
use be_lib_window_system::event::Event;
use be_lib_window_system::platform::{PlatformHandle, Surface, WindowHandle};
use beui_runner::Launch;
use beui_runner::renderer::Loaded;

/// A window with no native window under it, as a test has.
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

/// A platform as the contract sees one: a window, a waker and what it provides.
struct Platform {
    provided: Signal<bool>,
}

impl PlatformHandle for Platform {
    fn waker(&self) -> Option<Waker> {
        Some(Waker::new(|| {}))
    }

    fn surface(&self, window: WindowId) -> Option<Surface> {
        (window == WindowId::MAIN)
            .then(|| Surface::Native(Arc::new(Native) as Arc<dyn WindowHandle>))
    }

    fn window_size(&self, _window: WindowId) -> Option<(u32, u32)> {
        Some((200, 100))
    }

    fn provide(&self, setup: &mut Setup) {
        self.provided.set(true);
        setup.provide(7u32);
    }
}

/// Counts the frames it ran, the text it heard, and what it was handed at setup.
struct Counting {
    frames: Signal<usize>,
    keys: Signal<usize>,
    given: Signal<Option<u32>>,
}

impl Program for Counting {
    fn setup(&mut self, setup: &Setup) {
        self.given.set(setup.get::<u32>().copied());
    }

    fn update(&mut self, _context: &Context, _rect: Rect) {
        self.frames.update(|frames| *frames += 1);
    }

    fn input(
        &mut self,
        _window: WindowId,
        input: &Input,
        _scale: f32,
        _time: Option<std::time::Instant>,
    ) -> bool {
        if matches!(input, Input::Text(_)) {
            self.keys.update(|keys| *keys += 1);
        }
        false
    }
}

/// beui's runner is an `App`: a platform that knows only the window system's contract loads
/// its renderer through `resumed`, hands it events and runs its frames, and closes it.
#[test]
fn a_runner_is_an_app_that_the_contract_alone_drives() {
    let _root = crate::reactive::RootScope::new();
    let (frames, keys, given) = (create_signal(0), create_signal(0), create_signal(None));
    let mut app: Box<dyn App> = Box::new(
        Launch {
            main_window: MainWindow::default(),
            context: context(),
            program: Box::new(Counting {
                frames,
                keys,
                given,
            }),
            layers: Vec::new(),
        }
        .app(Box::new(|_surface| {
            Box::pin(std::future::ready(Ok(Loaded {
                renderer: Box::new(crate::native::testing::Screen(vec2(200.0, 100.0))),
                fonts: None,
            })))
        })),
    );
    let mut platform = Platform {
        provided: create_signal(false),
    };
    assert!(
        app.frame(&mut platform, SafeArea::default()).is_none(),
        "no frame runs before the window exists"
    );

    app.resumed(&mut platform)
        .expect("the renderer loads on the platform's window");
    assert!(
        platform.provided.get_untracked(),
        "the platform provides at setup"
    );
    assert_eq!(
        given.get_untracked(),
        Some(7),
        "the program finds what it provided"
    );
    app.frame(&mut platform, SafeArea::default())
        .expect("a frame runs once the window exists");
    assert_eq!(frames.get_untracked(), 1);

    app.event(Event::Input {
        window: WindowId::MAIN,
        input: Input::Text("a".to_owned()),
        at: std::time::Instant::now(),
        scale: 1.0,
    });
    assert!(app.has_events(), "an event waits for the next frame");
    app.frame(&mut platform, SafeArea::default());
    assert_eq!(keys.get_untracked(), 1, "the program hears the event");
    assert!(!app.has_events());

    app.accessibility(AccessibilityRequest::InitialTree);
    app.accessibility(AccessibilityRequest::Deactivated);
    assert!(
        app.close_requested(),
        "a program that does not refuse closes"
    );
    assert!(app.exited());
    assert!(app.frame(&mut platform, SafeArea::default()).is_none());
    assert_eq!(app.outcome(), Ok(()));
}
