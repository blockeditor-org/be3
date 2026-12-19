use crate::reactive::{ReadSignal, create_signal};
use crate::types::window::{WindowId, WindowRequest};
use crate::types::{Pos2, Rect};

pub(crate) fn request_window(_request: WindowRequest) -> bool {
    false
}

pub(crate) fn opens_windows() -> ReadSignal<bool> {
    create_signal(false).read_only()
}

pub(crate) fn placed_windows() -> ReadSignal<bool> {
    create_signal(false).read_only()
}

/// The HTML core opens no window of its own, so it keeps nothing for one.
pub(crate) fn forget_window(_window: WindowId) {}

/// The HTML core opens no window of its own, so none needs to close while locked.
pub(crate) fn locked() -> ReadSignal<bool> {
    create_signal(false).read_only()
}

pub(crate) fn window_origin(_window: WindowId) -> Option<Pos2> {
    None
}

pub(crate) fn set_work_area(_window: WindowId, _area: Option<Rect>) {}

/// The HTML core opens no window of its own to clear.
pub(crate) fn clear_window(_window: WindowId, _color: crate::types::Color32) {}
