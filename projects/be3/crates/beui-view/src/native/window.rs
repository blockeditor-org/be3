use beui_types::Pos2;
use beui_types::{WindowId, WindowPlacement, WindowRequest};

use crate::reactive::ReadSignal;
use beui_core::current::with_document;

pub(crate) fn request_window(request: WindowRequest) -> bool {
    with_document(|document| document.request_window(request))
}

pub(crate) fn opens_windows() -> ReadSignal<bool> {
    with_document(|document| document.windows().watch_opens())
}

pub(crate) fn placed_windows() -> ReadSignal<bool> {
    with_document(|document| document.windows().watch_placed())
}

pub(crate) fn top_level_placement() -> ReadSignal<Option<WindowPlacement>> {
    with_document(|document| document.windows().watch_top_level())
}

pub(crate) fn window_origin(window: WindowId) -> Option<Pos2> {
    with_document(|document| document.context()?.windows().origin(window))
}

pub(crate) fn window_pixels_per_point(window: WindowId) -> Option<f32> {
    with_document(|document| document.context()?.windows().pixels_per_point(window))
}

/// Tells the document a window it named will not open again (`Document::forget_window`).
pub(crate) fn forget_window(window: WindowId) {
    beui_core::current::try_with_document(|document| document.forget_window(window));
}

/// Clears `window` to `color` from now on, as a `Root` in it would.
pub(crate) fn clear_window(window: WindowId, color: beui_types::Color32) {
    beui_core::current::try_with_document(|document| document.set_clear_color(Some(window), color));
}
