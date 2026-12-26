use crate::contract::{Active, Backend};
use crate::reactive::Callback;
use crate::reactive::Child;
use crate::reactive::Children;
use crate::reactive::NodeId;
use crate::reactive::Prop;
use crate::reactive::component;
use crate::types::CanvasArrangement;
use crate::types::CanvasView;
use crate::types::Vec2;
pub use crate::types::tree::CanvasItem;

/// Items placed in world coordinates through `view` (`origin + point * scale`). The view's
/// origin is in the canvas's own points, so the canvas's content moves with it as any node's
/// does: a scroll or a sidebar beside it carries the world along.
#[component]
pub fn Canvas(
    #[prop(default = None)] view: Prop<Option<CanvasView>>,
    #[prop(default = 0.0)] width: Prop<f32>,
    #[prop(default = 0.0)] height: Prop<f32>,
    #[prop(default = false)] scrolls_across: bool,
    #[prop(default = None)] arrangement: Prop<Option<CanvasArrangement>>,
    on_reveal: Callback<Vec2>,
    children: Children<CanvasItem>,
) -> NodeId {
    Active::canvas(CanvasProps {
        view,
        width,
        height,
        scrolls_across,
        arrangement,
        on_reveal,
        children,
    })
}

/// What a core is handed to build a [`Canvas`].
pub(crate) struct CanvasProps {
    pub(crate) view: Prop<Option<CanvasView>>,
    pub(crate) width: Prop<f32>,
    pub(crate) height: Prop<f32>,
    pub(crate) scrolls_across: bool,
    pub(crate) arrangement: Prop<Option<CanvasArrangement>>,
    pub(crate) on_reveal: Callback<Vec2>,
    pub(crate) children: Children<CanvasItem>,
}

#[component]
pub fn CanvasItem(
    #[prop(default = 0.0)] x: Prop<f32>,
    #[prop(default = 0.0)] y: Prop<f32>,
    #[prop(default = 0.0)] width: Prop<f32>,
    #[prop(default = 0.0)] height: Prop<f32>,
    arranged: Option<u64>,
    #[prop(default = true)] clip: Prop<bool>,
    #[prop(default = true)] pointer: Prop<bool>,
    #[prop(default = false)] scales: Prop<bool>,
    children: Option<Child>,
) -> CanvasItem {
    Active::canvas_item(CanvasItemProps {
        x,
        y,
        width,
        height,
        arranged,
        clip,
        pointer,
        scales,
        children,
    })
}

/// What a core is handed to build a [`CanvasItem`].
pub(crate) struct CanvasItemProps {
    pub(crate) x: Prop<f32>,
    pub(crate) y: Prop<f32>,
    pub(crate) width: Prop<f32>,
    pub(crate) height: Prop<f32>,
    pub(crate) arranged: Option<u64>,
    pub(crate) clip: Prop<bool>,
    pub(crate) pointer: Prop<bool>,
    pub(crate) scales: Prop<bool>,
    pub(crate) children: Option<Child>,
}
