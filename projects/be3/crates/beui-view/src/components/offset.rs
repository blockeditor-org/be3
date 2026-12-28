use crate::contract::{Active, Backend};
use crate::reactive::Callback;
use crate::reactive::Child;
use crate::reactive::NodeId;
use crate::reactive::Prop;
use crate::reactive::component;
use crate::types::Direction;
use crate::types::{ScrollPosition, Sides};

/// Shows its one child, laid out at full length along `direction`, from `offset`. It
/// answers no input and never clamps: whatever drives it (a `Scroll`) keeps it in range,
/// and the part past either end is `ScrollPosition::overscroll`.
///
/// With `fit` it measures as long as its child. Without, it measures nothing along its
/// direction (it fills what it is given), except when measured with no limit there (a
/// growing child of a content-sized box): then it measures as long as its child.
///
/// The offset is anchored to the node at the top of the viewport, found by walking down
/// through nodes that say how far they moved their children (`Element::scroll_anchor_shift`),
/// past any sticky child and to what follows where rows are missing (`Element::for_each_scroll_anchor`), so
/// content above it growing or shrinking leaves what is being read in place; a frame's `translate`
/// around it (a scroll's overscroll, a row that glides) moves nothing. The anchor is picked once a
/// frame from the painted layout. Moving it from
/// outside its layout (`Document::set_offset_value`, a reveal) calls the node's `on_steer`,
/// which a `Scroll` uses to stop a fling.
///
/// `insets` is how far in from each of its edges what a reveal brings into view stops: the
/// insets a scroll took, which its content is padded by.
#[component]
pub fn Offset(
    #[prop(default = 0.0)] offset: Prop<f32>,
    #[prop(default = Direction::Vertical)] direction: Prop<Direction>,
    #[prop(default = false)] fit: bool,
    #[prop(default = false)] follow_end: Prop<bool>,
    #[prop(default = Sides::ZERO)] insets: Prop<Sides>,
    /// The offset from which on what it holds scrolls: short of it that shows as it does there,
    /// and whatever places the scroll moves it, bar and all, by as much (a sheet rising).
    #[prop(default = 0.0)]
    from: Prop<f32>,
    on_change: Callback<ScrollPosition>,
    children: Child,
) -> NodeId {
    Active::offset(OffsetProps {
        offset,
        direction,
        fit,
        follow_end,
        insets,
        from,
        on_change,
        children,
    })
}

/// What a core is handed to build an [`Offset`].
pub(crate) struct OffsetProps {
    pub(crate) offset: Prop<f32>,
    pub(crate) direction: Prop<Direction>,
    pub(crate) fit: bool,
    pub(crate) follow_end: Prop<bool>,
    pub(crate) insets: Prop<Sides>,
    pub(crate) from: Prop<f32>,
    pub(crate) on_change: Callback<ScrollPosition>,
    pub(crate) children: Child,
}
