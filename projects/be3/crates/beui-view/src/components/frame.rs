use crate::contract::{Active, Backend};
use crate::reactive::Callback;
use crate::reactive::Child;
use crate::reactive::NodeId;
use crate::reactive::Prop;
use crate::reactive::component;
use crate::types::Align2;
use crate::types::Color;
use crate::types::Corners;
use crate::types::Extent;
use crate::types::Glass;
use crate::types::InsetSides;
use crate::types::Outline;
use crate::types::Sides;
use crate::types::Vec2;

/// Sizing, padding, fill and outline on one retained node. A `max` extent caps the room
/// the frame takes, not its content, like CSS `max-width` on a block; for a box as wide as
/// its content up to a cap, wrap a list child in `<ListItem max=..>` instead.
///
/// `collapsed` lays the frame out at no size, draws nothing of it and gives it no spacing
/// in a `List`, as if it were not there, while its subtree stays built and running (unlike
/// `Show`, which removes it).
///
/// `accessibility_hidden` keeps the frame and everything in it out of the accessibility tree
/// (HTML's `aria-hidden`), for what is drawn twice: a row a list draws again as the item
/// being carried.
///
/// `translate`, `rotate`, `opacity` and `fade_edges` leave the space the frame takes alone.
/// `translate` snaps to the pixel grid and paints nothing while off screen. Opacity and
/// faded edges are one mask over the whole frame, so overlapping shapes inside show
/// through one another, and they do not fade custom `Drawing`s. Pointer input and
/// accessibility follow `translate` but see a rotated frame unturned, so `rotate` suits
/// pictures, not controls. Rotation never swaps width and height: for a quarter turn, turn
/// a square box.
///
/// `glass` is what the frame is in a window whose host draws glass: a piece of it, drawn under the
/// window and showing what is behind, in place of the fill and outline, which it has elsewhere. One
/// marked `behind` has its fill and outline only elsewhere: it holds pieces of glass, and is what
/// shows between them where there is none. Neither changes the layout.
///
/// `padding` is offered to what the frame holds as insets. A frame that `takes_insets` reaches
/// out over those it is offered, to the edge they were cut from, on the sides it names, and
/// `on_insets` hears by how much, before anything is painted by it: a signal its own content's
/// padding reads, say (projects/be3/guides/beui/core.md, Insets).
#[component]
pub fn Frame(
    #[prop(default = Extent::INTRINSIC)] width: Prop<Extent>,
    #[prop(default = Extent::INTRINSIC)] height: Prop<Extent>,
    #[prop(default = None)] aspect_ratio: Prop<Option<f32>>,
    #[prop(default = Sides::ZERO)] padding: Prop<Sides>,
    #[prop(default = Align2::STRETCH)] align: Prop<Align2>,
    #[prop(default = Color::TRANSPARENT)] fill: Prop<Color>,
    #[prop(default = None)] glass: Prop<Option<Glass>>,
    #[prop(default = false)] behind: Prop<bool>,
    #[prop(default = Corners::ZERO)] radius: Prop<Corners>,
    #[prop(default = None)] outline: Prop<Option<Outline>>,
    #[prop(default = Vec2::ZERO)] translate: Prop<Vec2>,
    #[prop(default = 0.0)] rotate: Prop<f32>,
    #[prop(default = 1.0)] opacity: Prop<f32>,
    #[prop(default = Sides::ZERO)] fade_edges: Prop<Sides>,
    #[prop(default = false)] raised: Prop<bool>,
    #[prop(default = false)] collapsed: Prop<bool>,
    #[prop(default = false)] accessibility_hidden: Prop<bool>,
    #[prop(default = InsetSides::NONE)] takes_insets: Prop<InsetSides>,
    on_insets: Callback<Sides>,
    children: Option<Child>,
) -> NodeId {
    // By what it is given, not by how it looks now, so nothing within moves as it is filled under
    // the pointer.
    let surface = given(&fill, Color::TRANSPARENT)
        || given(&glass, None)
        || given(&radius, Corners::ZERO)
        || given(&outline, None)
        || given(&fade_edges, Sides::ZERO);
    Active::frame(FrameProps {
        width,
        height,
        aspect_ratio,
        padding,
        align,
        fill,
        glass,
        behind,
        radius,
        outline,
        translate,
        rotate,
        opacity,
        fade_edges,
        raised,
        collapsed,
        accessibility_hidden,
        takes_insets,
        on_insets,
        surface,
        children,
    })
}

/// Whether `prop` is given anything but `none`, or may be.
fn given<T: PartialEq>(prop: &Prop<T>, none: T) -> bool {
    !matches!(prop, Prop::Static(value) if *value == none)
}

/// What a core is handed to build a [`Frame`], one field per prop.
pub(crate) struct FrameProps {
    pub(crate) width: Prop<Extent>,
    pub(crate) height: Prop<Extent>,
    pub(crate) aspect_ratio: Prop<Option<f32>>,
    pub(crate) padding: Prop<Sides>,
    pub(crate) align: Prop<Align2>,
    pub(crate) fill: Prop<Color>,
    pub(crate) glass: Prop<Option<Glass>>,
    pub(crate) behind: Prop<bool>,
    pub(crate) radius: Prop<Corners>,
    pub(crate) outline: Prop<Option<Outline>>,
    pub(crate) translate: Prop<Vec2>,
    pub(crate) rotate: Prop<f32>,
    pub(crate) opacity: Prop<f32>,
    pub(crate) fade_edges: Prop<Sides>,
    pub(crate) raised: Prop<bool>,
    pub(crate) collapsed: Prop<bool>,
    pub(crate) accessibility_hidden: Prop<bool>,
    pub(crate) takes_insets: Prop<InsetSides>,
    pub(crate) on_insets: Callback<Sides>,
    /// Whether it is a surface, which passes on no insets from outside it (`FrameInsets::surface`).
    pub(crate) surface: bool,
    pub(crate) children: Option<Child>,
}
