//! Windows as mechanisms: the handle to the window something is built in (`use_window`), what the
//! platform offers (`opens_windows`, `placed_windows`, `top_level_placement`), and the requests a
//! window makes. The `Window` component, which decides how a window opens and what it blocks, is
//! unstyled's; it shows through the base `WindowLayer`.

use crate::reactive::{Get, Memo, create_memo, provide_context, use_context};
use crate::types::window::{WindowEdge, WindowId, WindowPlacement, WindowRequest};
use crate::types::{Color32, Pos2, Vec2};

/// The window something is built in: its id, its size, whether it is a window of its own a host
/// opened (else an overlay in the window it was built in), and the real window it shows in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct WindowHandle {
    pub id: WindowId,
    pub size: Memo<Vec2>,
    /// The pixels per point it is laid out at, where they are not the document's.
    pub pixels_per_point: Memo<Option<f32>>,
    hosted: Memo<bool>,
    real: Memo<Option<WindowId>>,
}

/// What a `WindowHandle::following` last heard of the window it follows.
#[derive(Clone, Copy, Default)]
struct Following {
    size: Vec2,
    pixels_per_point: Option<f32>,
    hosted: bool,
    real: Option<WindowId>,
}

impl WindowHandle {
    /// A handle on window `id`, `hosted` while a host shows it as a window of its own, shown in
    /// the real window `real`.
    pub fn new(
        id: WindowId,
        size: Memo<Vec2>,
        pixels_per_point: Memo<Option<f32>>,
        hosted: Memo<bool>,
        real: Memo<Option<WindowId>>,
    ) -> Self {
        Self {
            id,
            size,
            pixels_per_point,
            hosted,
            real,
        }
    }

    /// The document's own window, for what moves between it and others (`following`); what is
    /// only ever in it is given no handle.
    pub fn main() -> Self {
        Self {
            id: WindowId::MAIN,
            size: crate::reactive::use_viewport_size(),
            pixels_per_point: create_memo(|| None),
            hosted: create_memo(|| false),
            real: create_memo(|| None),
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

    /// A handle named `id` on whichever window `current` says, for what is built once and shown
    /// in one window after another. While that is none, or one that closed, it keeps what the
    /// last said.
    pub fn following(
        id: WindowId,
        current: impl Fn() -> Option<WindowHandle> + Clone + 'static,
    ) -> Self {
        let live = move || {
            current().filter(|handle| {
                handle.size.is_alive()
                    && handle.pixels_per_point.is_alive()
                    && handle.hosted.is_alive()
                    && handle.real.is_alive()
            })
        };
        let last = std::rc::Rc::new(std::cell::Cell::new(Following::default()));
        let follow = move || {
            if let Some(handle) = live() {
                last.set(Following {
                    size: handle.size.get(),
                    pixels_per_point: handle.pixels_per_point.get(),
                    hosted: handle.hosted.get(),
                    real: handle.real.get(),
                });
            }
            last.get()
        };
        let sized = follow.clone();
        let size = create_memo(move || sized().size);
        let scaled = follow.clone();
        let pixels_per_point = create_memo(move || scaled().pixels_per_point);
        let hosting = follow.clone();
        let hosted = create_memo(move || hosting().hosted);
        let real = create_memo(move || follow().real);
        Self {
            id,
            size,
            pixels_per_point,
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

    /// Asks the platform to bring it before the person, in front of whatever covers it.
    pub fn raise(self) -> bool {
        crate::core::request_window(WindowRequest::Raise(self.id))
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

/// The window something is built in, unless that is the document's own.
pub fn use_opened_window() -> Option<WindowHandle> {
    use_window().filter(|window| !window.id.is_main())
}

/// Whether the platform opens windows of their own.
pub fn opens_windows() -> crate::reactive::ReadSignal<bool> {
    crate::core::window::opens_windows()
}

/// Whether the platform places windows its host is asked to place (`WindowPlacement::Host`).
pub fn placed_windows() -> crate::reactive::ReadSignal<bool> {
    crate::core::placed_windows()
}

/// Where a `Window` opens to be a top-level window beside the main one, which the system lists and
/// names by its title and the person closes (`WindowReport::Closed`), as that changes: none where
/// the platform opens none.
pub fn top_level_placement() -> crate::reactive::ReadSignal<Option<WindowPlacement>> {
    crate::core::window::top_level_placement()
}

/// Clears `window` to `color` from now on, as a `Root` in it would.
pub fn clear_window(window: WindowId, color: Color32) {
    crate::core::window::clear_window(window, color);
}

pub fn window_origin(window: WindowId) -> Option<Pos2> {
    crate::core::window::window_origin(window)
}

/// The pixels per point `window` is known to be laid out at, where they are its own.
pub fn window_pixels_per_point(window: WindowId) -> Option<f32> {
    crate::core::window::window_pixels_per_point(window)
}

/// Tells the document a window named `window` will not open again, so it keeps nothing for it
/// (`Document::forget_window`): whoever made the id says so as the window goes.
pub fn forget_window(window: WindowId) {
    crate::core::forget_window(window);
}
