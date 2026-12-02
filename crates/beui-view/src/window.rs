//! Windows as mechanisms: the handle to the window something is built in (`use_window`), what
//! the platform offers (`opens_windows`, `placed_windows`), and the requests a window makes. The
//! `Window` component, which decides how a window opens and what it blocks, is unstyled's; it
//! shows through the base `WindowLayer`.

use crate::reactive::{Get, Memo, create_memo, provide_context, use_context};
use crate::types::window::{WindowEdge, WindowId, WindowPlacement, WindowRequest};
use crate::types::{Color32, Pos2, Rect, Vec2};

/// The window something is built in: its id, its size, whether it is a window of its own a host
/// opened (else an overlay in the window it was built in), and the real window it shows in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct WindowHandle {
    pub id: WindowId,
    pub size: Memo<Vec2>,
    hosted: Memo<bool>,
    real: Memo<Option<WindowId>>,
}

impl WindowHandle {
    /// A handle on window `id`, `hosted` while a host shows it as a window of its own, shown in
    /// the real window `real`.
    pub fn new(
        id: WindowId,
        size: Memo<Vec2>,
        hosted: Memo<bool>,
        real: Memo<Option<WindowId>>,
    ) -> Self {
        Self {
            id,
            size,
            hosted,
            real,
        }
    }

    pub fn is_window(self) -> bool {
        self.hosted.get()
    }

    pub fn hosted(self) -> Memo<bool> {
        self.hosted
    }

    pub fn real(self) -> Memo<Option<WindowId>> {
        self.real
    }

    pub fn following(
        id: WindowId,
        current: impl Fn() -> Option<WindowHandle> + Clone + 'static,
    ) -> Self {
        let live = move || {
            current().filter(|handle| {
                handle.size.is_alive() && handle.hosted.is_alive() && handle.real.is_alive()
            })
        };
        let last = std::rc::Rc::new(std::cell::Cell::new((Vec2::ZERO, false, None)));
        let follow = move || {
            if let Some(handle) = live() {
                last.set((handle.size.get(), handle.hosted.get(), handle.real.get()));
            }
            last.get()
        };
        let sized = follow.clone();
        let size = create_memo(move || sized().0);
        let hosting = follow.clone();
        let hosted = create_memo(move || hosting().1);
        let real = create_memo(move || follow().2);
        Self {
            id,
            size,
            hosted,
            real,
        }
    }

    pub fn begin_move(self) -> bool {
        crate::core::request_window(WindowRequest::BeginMove(self.id))
    }

    pub fn begin_resize(self, edge: WindowEdge) -> bool {
        crate::core::request_window(WindowRequest::BeginResize {
            window: self.id,
            edge,
        })
    }

    pub fn close(self) -> bool {
        crate::core::request_window(WindowRequest::Close(self.id))
    }

    pub fn place(self, placement: WindowPlacement) -> bool {
        crate::core::request_window(WindowRequest::Place {
            window: self.id,
            placement,
        })
    }
}

/// Makes `handle` the window what is built from here on is in.
pub fn provide_window(handle: WindowHandle) {
    provide_context(handle);
}

pub fn use_window() -> Option<WindowHandle> {
    use_context::<WindowHandle>()
}

/// Whether the platform opens windows of their own.
pub fn opens_windows() -> crate::reactive::ReadSignal<bool> {
    crate::core::window::opens_windows()
}

/// Whether the platform places windows its host is asked to place (`WindowPlacement::Host`).
pub fn placed_windows() -> crate::reactive::ReadSignal<bool> {
    crate::core::placed_windows()
}

/// Whether the document is locked (a `LayerLevel::Lock` layer is open).
pub fn locked() -> crate::reactive::ReadSignal<bool> {
    crate::core::window::locked()
}

/// Clears `window` to `color` from now on, as a `Root` in it would.
pub fn clear_window(window: WindowId, color: Color32) {
    crate::core::window::clear_window(window, color);
}

pub fn window_origin(window: WindowId) -> Option<Pos2> {
    crate::core::window::window_origin(window)
}

/// Tells the document a window named `window` will not open again, so it keeps nothing for it
/// (`Document::forget_window`): whoever made the id says so as the window goes.
pub fn forget_window(window: WindowId) {
    crate::core::forget_window(window);
}

pub fn set_work_area(window: WindowId, area: Option<Rect>) {
    crate::core::window::set_work_area(window, area);
}
