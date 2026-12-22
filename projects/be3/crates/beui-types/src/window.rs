use be_lib_geometry::Vec2;
pub use be_lib_ui_types::window::{
    HostPlacement, ImeArea, TabEnd, WindowEdge, WindowId, WindowLevel, WindowPlacement,
    WindowReport, WindowRequest, WindowRequests, WindowRole,
};

#[derive(Clone, PartialEq)]
pub struct WindowSpec {
    pub id: WindowId,
    pub size: Vec2,
    pub placement: WindowPlacement,
    pub title: Option<String>,
    pub notice: Option<String>,
    pub role: WindowRole,
    pub level: WindowLevel,
    pub fit: Option<Vec2>,
}
