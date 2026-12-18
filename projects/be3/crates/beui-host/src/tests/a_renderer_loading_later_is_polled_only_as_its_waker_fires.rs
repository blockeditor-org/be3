use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context as TaskContext, Poll};

use super::*;
use be_lib_window_system::app::{App, SafeArea, Waker};
use be_lib_window_system::platform::{PlatformHandle, Surface, WindowHandle};
use beui_runner::renderer::Loaded;
use be_lib_window_system::app::MainWindow;
use beui_runner::{Launch};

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

/// A platform whose waker counts its wakes.
struct Platform(Arc<AtomicUsize>);

impl PlatformHandle for Platform {
    fn waker(&self) -> Option<Waker> {
        let woken = Arc::clone(&self.0);
        Some(Waker::new(move || {
            woken.fetch_add(1, Ordering::Relaxed);
        }))
    }

    fn surface(&self, window: WindowId) -> Option<Surface> {
        (window == WindowId::MAIN)
            .then(|| Surface::Native(Arc::new(Native) as Arc<dyn WindowHandle>))
    }
}

/// A load that finishes once it is let go, counting how often it was polled and keeping the
/// waker to wake when it is.
#[derive(Clone, Default)]
struct Later {
    done: Rc<Cell<bool>>,
    polls: Rc<Cell<usize>>,
    waker: Rc<RefCell<Option<std::task::Waker>>>,
}

impl Future for Later {
    type Output = Result<Loaded, Box<dyn std::error::Error>>;

    fn poll(self: Pin<&mut Self>, context: &mut TaskContext<'_>) -> Poll<Self::Output> {
        self.polls.set(self.polls.get() + 1);
        if !self.done.get() {
            *self.waker.borrow_mut() = Some(context.waker().clone());
            return Poll::Pending;
        }
        Poll::Ready(Ok(Loaded {
            renderer: Box::new(crate::native::testing::Screen(vec2(200.0, 100.0))),
            fonts: None,
        }))
    }
}

struct Idle;

impl Program for Idle {
    fn update(&mut self, _context: &Context, _rect: Rect) {}
}

/// A renderer that loads later (the web's, waiting on the GPU adapter) holds the app's frames
/// back, and is polled again only as its waker fires, which wakes the app: never on a frame
/// alone.
#[test]
fn a_renderer_loading_later_is_polled_only_as_its_waker_fires() {
    let _root = crate::reactive::RootScope::new();
    let later = Later::default();
    let loading = later.clone();
    let mut app: Box<dyn App> = Box::new(
        Launch {
            main_window: MainWindow::default(),
            context: context(),
            program: Box::new(Idle),
            layers: Vec::new(),
        }
        .app(Box::new(move |_surface| Box::pin(loading))),
    );
    let woken = Arc::new(AtomicUsize::new(0));
    let mut platform = Platform(Arc::clone(&woken));

    app.resumed(&mut platform).expect("the load starts");
    assert_eq!(later.polls.get(), 1, "resuming polls the load once");
    for _ in 0..3 {
        assert!(
            app.frame(&mut platform, SafeArea::default()).is_none(),
            "no frame runs while the renderer loads"
        );
    }
    assert_eq!(
        later.polls.get(),
        1,
        "a frame alone does not poll the load again"
    );

    later.done.set(true);
    let waker = later
        .waker
        .borrow_mut()
        .take()
        .expect("the load kept its waker");
    waker.wake();
    assert_eq!(
        woken.load(Ordering::Relaxed),
        1,
        "the load's waker wakes the app"
    );
    app.frame(&mut platform, SafeArea::default())
        .expect("the frame after the wake loads the renderer and runs");
    assert_eq!(later.polls.get(), 2, "the wake polls the load once more");
}
