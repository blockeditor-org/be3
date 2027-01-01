pub mod hosted;

/// What a window with `WindowSpec::fit` is sized to (`Document::fit_window_to`): its frame's
/// content, another node (an overlay's content, such as an app's menu), or a given size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowFit {
    Content,
    Node(beui_types::NodeRef),
    Size(beui_types::Vec2),
}

pub use beui_types::window::TabEnd;

/// Which `Window`s the host opens as real windows; the rest show as overlays inside the
/// window they were opened in. A platform may move between these, and a `Window` follows,
/// reopening as a window or an overlay from the frame the hosting changes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum WindowHosting {
    /// Every `Window` is shown inside the main one.
    #[default]
    None,
    /// Only windows opened with a `WindowPlacement::Host` the platform handed out, so an
    /// app's docked windows stay inside its region. Where the platform opens top-level windows on
    /// request, one of those is opened this way too (`Windows::set_top_level`).
    Placed,
    /// Every window, as the space layer does. `Context::opens_windows` is true only here.
    Any,
}
