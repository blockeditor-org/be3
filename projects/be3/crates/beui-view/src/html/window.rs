use crate::reactive::{ReadSignal, create_signal};
use crate::types::Pos2;
use crate::types::window::{WindowId, WindowPlacement, WindowRequest};

pub(crate) fn request_window(_request: WindowRequest) -> bool {
    false
}

pub(crate) fn opens_windows() -> ReadSignal<bool> {
    create_signal(false).read_only()
}

pub(crate) fn placed_windows() -> ReadSignal<bool> {
    create_signal(false).read_only()
}

pub(crate) fn top_level_placement() -> ReadSignal<Option<WindowPlacement>> {
    create_signal(None).read_only()
}

/// The HTML core opens no window of its own, so it keeps nothing for one.
pub(crate) fn forget_window(_window: WindowId) {}

pub(crate) fn window_pixels_per_point(_window: WindowId) -> Option<f32> {
    None
}

pub(crate) fn window_origin(_window: WindowId) -> Option<Pos2> {
    None
}

/// The HTML core opens no window of its own to clear.
pub(crate) fn clear_window(_window: WindowId, _color: crate::types::Color32) {}
