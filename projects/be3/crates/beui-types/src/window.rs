use be_lib_geometry::Vec2;
pub use be_lib_ui_types::window::{
    HostPlacement, ImeArea, TabEnd, WindowEdge, WindowId, WindowLevel, WindowPlacement,
    WindowReport, WindowRequest, WindowRequests, WindowRole,
};

#[derive(Clone, PartialEq)]
pub struct WindowSpec {
    pub id: WindowId,
    /// Windows of one group are one view for the keyboard, as an editor's page and its tool bars
    /// are: Tab walks them all, and with nothing focused a key is heard in all of them and in no
    /// other view. One of no group is a view with the windows opened within it.
    pub group: Option<u64>,
    pub size: Vec2,
    pub placement: WindowPlacement,
    pub title: Option<String>,
    /// What stands for it beside its title where the system lists windows.
    pub icon: Option<beui_lucide::Glyph>,
    pub notice: Option<String>,
    pub role: WindowRole,
    pub level: WindowLevel,
    pub fit: Option<Vec2>,
}
