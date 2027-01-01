use be_lib_geometry::{Pos2, Rect, Vec2, pos2};

use crate::color::Color32;
use crate::effect::EffectSlab;
use crate::layout::Sides;
use crate::window::WindowId;

/// What an open layer makes inert beneath it: a mechanism a core keeps for the layer. Which one
/// a layer picks, and what closes it, is policy (unstyled's `LayerPolicy`).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum InertBelow {
    /// Nothing: everything around it stays live (a window, a toast, a popover).
    Nothing,
    /// The node it hangs from: presses there are shut out, the focus cannot enter it and
    /// assistive technology skips it; everything else stays live (a modal `DockDialog`).
    Owner,
    /// Everything beneath it: presses outside are shut out and nothing beneath is hovered (a
    /// menu, a dialog). With a scrim it is modal to assistive technology too: what it covers
    /// is hidden and an `Embed` beneath hears it is inert.
    #[default]
    Everything,
}

/// What `keep_clear` says of a node.
#[derive(Clone, PartialEq, Debug)]
pub enum KeptClear {
    /// It is a control of the document's own, which the window's host keeps its notices clear of too.
    Control,
    /// The window's host lays something over it here, in points from its top left, which the host
    /// isn't told of again.
    HostCovers(Vec<Rect>),
}

/// Marks a node that must stay above `Embed`s painted before it (`above_embeds`). The marks
/// join the overlays' rects the host reads, and the host draws the document over the embed
/// there, so mark only what paints a few pixels: a mark over a large empty area hides the
/// embed under it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AboveEmbeds {
    /// Keeps its rect for its own input (a dock splitter's reach over a child editor).
    Reaches,
    /// Also has the host draw the document's pixels there (the splitter's line and focus
    /// ring), so it counts in `overlay_painted_rects` too. An inert node only does that, and
    /// leaves input to the embed under it.
    Paints,
}

/// Puts a layer and everything above it over every layer of a lower level.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum LayerLevel {
    #[default]
    Normal,
    /// Over its window but under menus and dialogs (a dock's floating tool bars).
    Raised,
    /// Among the menus and dialogs, whichever came or was raised last on top: a toast comes over
    /// the dialog that is open, where it can be pressed, and what is opened after it covers it.
    Latest,
    /// Over every window, dialog and toast (a drag preview).
    Top,
}

impl LayerLevel {
    /// The level a layer stacks at: one that makes everything beneath it inert is at least
    /// `Latest`, so a menu or modal opens over `Raised` bars.
    fn stacked(self, blocks_all: bool) -> LayerLevel {
        match blocks_all {
            true => self.max(LayerLevel::Latest),
            false => self,
        }
    }
}

/// How an open layer stacks among the others: the highest level on its chain, then for each step
/// of the chain whether anything from there on is at least `Latest`, and when it was raised.
pub type StackKey<Raised> = (LayerLevel, Vec<(bool, Raised)>);

/// The `StackKey` of the last layer of `chain`, the open layers it hangs in outermost first and
/// then itself: each its level, whether it makes everything beneath it inert
/// (`InertBelow::Everything`), and when it was raised.
pub fn stack_key<Raised>(
    chain: impl IntoIterator<Item = (LayerLevel, bool, Raised)>,
) -> StackKey<Raised> {
    let mut steps: Vec<(LayerLevel, Raised)> = chain
        .into_iter()
        .map(|(level, blocks_all, raised)| (level.stacked(blocks_all), raised))
        .collect();
    let mut highest = LayerLevel::Normal;
    for (level, _) in steps.iter_mut().rev() {
        highest = highest.max(*level);
        *level = highest;
    }
    let over = |(level, raised)| (level >= LayerLevel::Latest, raised);
    (highest, steps.into_iter().map(over).collect())
}

/// What a core reports to its document's layer listener (`set_layer_listener`): a fact, never
/// a decision. A core reports Escape here only while the focus is in no open layer (each
/// layer hears its own); back always comes here. The listener says whether it took it. For
/// Escape that decides whether the key goes on (to the window's listeners natively, to the
/// page on the web); for back it is ignored, since whether back is taken has to be known
/// before it happens (`set_wants_back`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LayerReport {
    Escape,
    Back(crate::input::BackGesture),
}

/// How a layer stands to the top-level window the person is in, whose back goes to what is in it
/// alone: a program with one window has every layer `Within` it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum BackReach {
    /// In the window.
    #[default]
    Within,
    /// The window itself, opened beside the main one: what is built in it hears back as the
    /// document's own content does, and back that nothing in it takes is the platform's, which
    /// closes the window.
    Window,
    /// In another top-level window.
    Elsewhere,
}

/// One open layer as a core reports its stack (`open_layers`), bottom to top: the overlay that
/// is the layer, the layer it hangs from (`None` for the document's own content), and the
/// mechanisms it was given, so a listener knows what a layer no component of its own owns
/// shuts out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OpenLayer {
    pub overlay: crate::NodeId,
    pub parent: Option<crate::NodeId>,
    pub reach: BackReach,
    pub inert_below: InertBelow,
    pub takes_input: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dismiss {
    Escape,
    Back,
    OutsidePress,
    WithParent,
}

/// The side of its anchor a `Placement::Beside` overlay opens on.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum AnchorSide {
    Above,
    Below,
    Left,
    Right,
}

impl AnchorSide {
    /// Whether it opens along the vertical axis (`Above`, `Below`).
    pub fn vertical(self) -> bool {
        matches!(self, AnchorSide::Above | AnchorSide::Below)
    }

    /// The side across the anchor from this one, where it flips to.
    pub fn opposite(self) -> AnchorSide {
        match self {
            AnchorSide::Above => AnchorSide::Below,
            AnchorSide::Below => AnchorSide::Above,
            AnchorSide::Left => AnchorSide::Right,
            AnchorSide::Right => AnchorSide::Left,
        }
    }
}

/// Where a `Placement::Beside` overlay lines up along its side: `Start` with the anchor's
/// left (or top, beside it) edge, `Center` on its centre, `End` with its right (or bottom).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum AnchorAlign {
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Placement {
    At,
    Over(u16),
    Around,
    /// Opens on `side` of its anchor, `gap` points away from it, lined up by `align`, and
    /// keeps `margin` points inside its window's edges. It flips to the other side when only
    /// that side has room. Above or below, when neither has, it takes the roomier one and
    /// shrinks (scrolling what it holds), so it never covers its anchor: completions, tooltips
    /// and popovers keep their input or button in view. Left or right, it keeps its width
    /// instead and shifts into the window over its anchor (a submenu in a narrow window).
    /// Along its side it shifts to stay in the window.
    /// `layer::room` is the room it gets. The constants (`BELOW_START`, `LEFT_END`, ...) name
    /// every side and alignment with no gap; `gap` and `margin` set the rest.
    Beside {
        side: AnchorSide,
        align: AnchorAlign,
        gap: u16,
        margin: u16,
    },
    /// A menu: below its anchor, else above it, and where it fits on
    /// neither side, over the anchor and as low as the window allows rather than cut short
    /// to scroll, `MENU_GAP` off an anchor that is more than a point. It is lined up by its start
    /// or its end, and by the other where it has no room for that. Only menus cover what opened
    /// them; everything else opens `Beside`.
    Menu(MenuAlign),
    Center,
    Fill,
    InsideTop,
    InsideTopStart,
    InsideTopEnd,
    InsideBottom,
    InsideBottomStart,
    InsideBottomEnd,
    CenterOn,
    Edge(LayerEdge),
}

impl Placement {
    /// A menu lined up with the start of its anchor.
    pub const MENU: Placement = Placement::Menu(MenuAlign::Start);
    pub const ABOVE_START: Placement = Placement::beside(AnchorSide::Above, AnchorAlign::Start);
    pub const ABOVE_CENTER: Placement = Placement::beside(AnchorSide::Above, AnchorAlign::Center);
    pub const ABOVE_END: Placement = Placement::beside(AnchorSide::Above, AnchorAlign::End);
    pub const BELOW_START: Placement = Placement::beside(AnchorSide::Below, AnchorAlign::Start);
    pub const BELOW_CENTER: Placement = Placement::beside(AnchorSide::Below, AnchorAlign::Center);
    pub const BELOW_END: Placement = Placement::beside(AnchorSide::Below, AnchorAlign::End);
    pub const LEFT_START: Placement = Placement::beside(AnchorSide::Left, AnchorAlign::Start);
    pub const LEFT_CENTER: Placement = Placement::beside(AnchorSide::Left, AnchorAlign::Center);
    pub const LEFT_END: Placement = Placement::beside(AnchorSide::Left, AnchorAlign::End);
    pub const RIGHT_START: Placement = Placement::beside(AnchorSide::Right, AnchorAlign::Start);
    pub const RIGHT_CENTER: Placement = Placement::beside(AnchorSide::Right, AnchorAlign::Center);
    pub const RIGHT_END: Placement = Placement::beside(AnchorSide::Right, AnchorAlign::End);
    /// A card hung below the centre of what it points at, 4 points off it (where a beak points
    /// back) and 8 inside the window's edges: a small dialog, a dock dialog, an editor's child
    /// popover.
    pub const CARD: Placement = Placement::BELOW_CENTER.gap(4).margin(8);

    const fn beside(side: AnchorSide, align: AnchorAlign) -> Placement {
        Placement::Beside {
            side,
            align,
            gap: 0,
            margin: 0,
        }
    }

    /// This `Beside` placement `gap` points away from its anchor; any other unchanged.
    pub const fn gap(self, gap: u16) -> Placement {
        match self {
            Placement::Beside {
                side,
                align,
                margin,
                ..
            } => Placement::Beside {
                side,
                align,
                gap,
                margin,
            },
            other => other,
        }
    }

    /// This `Beside` placement kept `margin` points inside its window's edges; any other
    /// unchanged.
    pub const fn margin(self, margin: u16) -> Placement {
        match self {
            Placement::Beside {
                side, align, gap, ..
            } => Placement::Beside {
                side,
                align,
                gap,
                margin,
            },
            other => other,
        }
    }

    /// How far a `Beside` placement keeps inside its window's edges; 0 for any other.
    pub const fn edge_margin(self) -> u16 {
        match self {
            Placement::Beside { margin, .. } => margin,
            _ => 0,
        }
    }

    /// The side a `Beside` placement opens on, and `Below` for a `Menu`.
    pub fn side(self) -> Option<AnchorSide> {
        match self {
            Placement::Beside { side, .. } => Some(side),
            Placement::Menu(_) => Some(AnchorSide::Below),
            _ => None,
        }
    }

    /// Whether it sits inside its anchor, at one of its edges (toasts, `Floating`): it gets
    /// the anchor's part of the window as its room.
    pub fn inside(self) -> bool {
        matches!(
            self,
            Placement::InsideTop
                | Placement::InsideTopStart
                | Placement::InsideTopEnd
                | Placement::InsideBottom
                | Placement::InsideBottomStart
                | Placement::InsideBottomEnd
        )
    }

    /// Whether an overlay with this placement leaves its window when the window has a
    /// `LayerSpace`: anchored placements, `Center` and `Edge` sheets do; `At` (windows),
    /// `Fill` and the `Inside*` placements (toasts, `Floating`) stay. An escaping `Center`
    /// is laid out in host space and centred on its window.
    pub fn escapes(self) -> bool {
        match self {
            Placement::Over(_)
            | Placement::Around
            | Placement::Beside { .. }
            | Placement::Menu(_)
            | Placement::Center
            | Placement::CenterOn
            | Placement::Edge(_) => true,
            Placement::At
            | Placement::Fill
            | Placement::InsideTop
            | Placement::InsideTopStart
            | Placement::InsideTopEnd
            | Placement::InsideBottom
            | Placement::InsideBottomStart
            | Placement::InsideBottomEnd => false,
        }
    }
}

/// How far a menu opens from what opened it.
const MENU_GAP: f32 = 5.0;

/// Which end of what opened it a menu is lined up with.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
pub enum MenuAlign {
    #[default]
    Start,
    End,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum LayerEdge {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct HostTransform {
    pub origin: Pos2,
    pub scale: Vec2,
}

impl HostTransform {
    pub const IDENTITY: Self = Self {
        origin: Pos2::ZERO,
        scale: Vec2::splat(1.0),
    };

    pub fn point(self, point: Pos2) -> Pos2 {
        pos2(
            self.origin.x + point.x * self.scale.x,
            self.origin.y + point.y * self.scale.y,
        )
    }

    pub fn rect(self, rect: Rect) -> Rect {
        Rect::from_points(&[self.point(rect.min), self.point(rect.max)])
    }

    pub fn inverse_point(self, point: Pos2) -> Pos2 {
        pos2(
            (point.x - self.origin.x) / self.scale.x,
            (point.y - self.origin.y) / self.scale.y,
        )
    }

    pub fn inverse_rect(self, rect: Rect) -> Rect {
        Rect::from_points(&[self.inverse_point(rect.min), self.inverse_point(rect.max)])
    }

    pub fn inverse_vec(self, by: Vec2) -> Vec2 {
        Vec2::new(by.x / self.scale.x, by.y / self.scale.y)
    }
}

impl Default for HostTransform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// Lets a window's escaping overlays out of its rectangle. `to_host` maps the window's
/// points to the host's; `bounds` is where layers may go, in host coordinates. An escaping
/// overlay is laid out at full size in host units whatever the window's scale, so a menu
/// from a region shown at half size is as large as any other.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LayerSpace {
    pub to_host: HostTransform,
    pub bounds: Rect,
    /// How far the host's screen goes on past each side of `bounds`, beneath what covers its
    /// edges: a layer held to an edge reaches over it, and is offered it as insets.
    pub insets: Sides,
    /// The host draws over the window (the dock it declares, hosted there), so every overlay
    /// leaves it, not only one that may go past its edges.
    pub covered: bool,
    /// The effect the host draws under the layers that leave it, by name.
    pub effect: Option<&'static str>,
}

impl LayerSpace {
    pub fn area(self) -> Rect {
        self.to_host.inverse_rect(self.bounds)
    }

    /// Where a layer placed as `placement` may draw, in host coordinates.
    pub fn reach(self, placement: Placement) -> Rect {
        match placement {
            Placement::Edge(_) => self.insets.around(self.bounds),
            _ => self.bounds,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LayerPlacement {
    Anchored(Rect),
    Edge(LayerEdge),
}

/// What dims all that lies beneath a layer: `rect`, in host coordinates, filled with `color`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Scrim {
    pub rect: Rect,
    pub color: Color32,
}

/// One escaped layer, painted into a surface of its own. `rect`, `painted` and `floating`
/// are in host coordinates; `placement` is in window points for a layer of the
/// window and host coordinates for one nested in another escaped layer (`parent`).
/// `blocks_owner` is false for a layer that blocks only its parent: the document itself
/// blocks it there and never asks it to close on a press outside.
#[derive(Clone, PartialEq, Debug)]
pub struct EscapedLayer {
    pub id: u64,
    pub parent: Option<u64>,
    pub window: WindowId,
    pub placement: LayerPlacement,
    pub rect: Rect,
    pub painted: Vec<Rect>,
    pub floating: Vec<Rect>,
    /// What of it other documents keep clear of (`keep_clear`), in host coordinates.
    pub kept_clear: Vec<Rect>,
    /// What its host fills beneath it, over everything else: no part of what it paints.
    pub scrim: Option<Scrim>,
    pub dismiss_on_outside_press: bool,
    pub trigger: Option<Rect>,
    pub keyboard: bool,
    pub blocks_owner: bool,
    /// The slabs of the effect its host draws under it, bottom first, in host coordinates.
    pub slabs: Vec<EffectSlab>,
}

/// Where an overlay of `content_size` at `placement` against `anchor_rect` goes in
/// `viewport`.
pub fn resolve_rect(
    viewport: Rect,
    anchor_rect: Rect,
    placement: Placement,
    content_size: Vec2,
) -> Rect {
    if placement == Placement::At {
        return Rect::from_min_size(anchor_rect.min, content_size);
    }
    if let Placement::Over(inset) = placement {
        let inset = f32::from(inset);
        let right = (viewport.right() - content_size.x).max(viewport.left());
        let bottom = (viewport.bottom() - content_size.y).max(viewport.top());
        let origin = pos2(
            (anchor_rect.left() - inset).min(right).max(viewport.left()),
            (anchor_rect.top() - inset).min(bottom).max(viewport.top()),
        );
        return Rect::from_min_size(origin, content_size);
    }
    if placement == Placement::Around {
        return Rect::from_center_size(anchor_rect.center(), content_size);
    }
    if placement == Placement::CenterOn {
        let size = content_size.min(viewport.size()).max(Vec2::ZERO);
        let centred = Rect::from_center_size(anchor_rect.center(), size);
        let x = centred
            .left()
            .min(viewport.right() - size.x)
            .max(viewport.left());
        let y = centred
            .top()
            .min(viewport.bottom() - size.y)
            .max(viewport.top());
        return Rect::from_min_size(pos2(x, y), size);
    }
    if let Placement::Beside {
        side,
        align,
        gap,
        margin,
    } = placement
    {
        return beside(
            viewport,
            anchor_rect,
            side,
            align,
            gap,
            margin,
            content_size,
        );
    }
    if let Placement::Fill | Placement::Edge(_) = placement {
        return viewport;
    }
    if placement == Placement::Center {
        let content_size = content_size.min(viewport.size()).max(Vec2::ZERO);
        let origin = pos2(
            viewport.left() + (viewport.width() - content_size.x) / 2.0,
            viewport.top() + (viewport.height() - content_size.y) / 2.0,
        );
        return Rect::from_min_size(
            pos2(origin.x.max(viewport.left()), origin.y.max(viewport.top())),
            content_size,
        );
    }
    if let Placement::InsideTopStart
    | Placement::InsideTopEnd
    | Placement::InsideBottomStart
    | Placement::InsideBottomEnd = placement
    {
        let y = match placement {
            Placement::InsideTopStart | Placement::InsideTopEnd => anchor_rect.top(),
            _ => (anchor_rect.bottom() - content_size.y).max(anchor_rect.top()),
        };
        let x = match placement {
            Placement::InsideTopStart | Placement::InsideBottomStart => anchor_rect.left(),
            _ => (anchor_rect.right() - content_size.x).max(anchor_rect.left()),
        };
        let origin = pos2(x, y);
        return Rect::from_min_size(
            pos2(origin.x.max(viewport.left()), origin.y.max(viewport.top())),
            content_size,
        );
    }
    if let Placement::InsideTop | Placement::InsideBottom = placement {
        let y = match placement {
            Placement::InsideTop => anchor_rect.top(),
            _ => anchor_rect.bottom() - content_size.y,
        };
        let origin = pos2(
            anchor_rect.center().x - content_size.x / 2.0,
            y.clamp(
                anchor_rect.top(),
                (anchor_rect.bottom() - content_size.y).max(anchor_rect.top()),
            ),
        );
        return Rect::from_min_size(
            pos2(origin.x.max(viewport.left()), origin.y.max(viewport.top())),
            content_size,
        );
    }
    // A `Menu`, the only placement left.
    let content_size = content_size.min(viewport.size());
    let gap = match anchor_rect.size() == Vec2::ZERO {
        true => 0.0,
        false => MENU_GAP,
    };
    let below = viewport.bottom() - anchor_rect.bottom() - gap;
    let above = anchor_rect.top() - viewport.top() - gap;
    let (start, end) = (anchor_rect.left(), anchor_rect.right() - content_size.x);
    let fits = |left: f32| left >= viewport.left() && left + content_size.x <= viewport.right();
    let left = match placement {
        Placement::Menu(MenuAlign::End) if fits(end) || !fits(start) => end,
        Placement::Menu(MenuAlign::Start) if !fits(start) && fits(end) => end,
        _ => start,
    };
    let left = left
        .min(viewport.right() - content_size.x)
        .max(viewport.left());
    let top = match (content_size.y <= below, content_size.y <= above) {
        (true, _) => anchor_rect.bottom() + gap,
        (false, true) => anchor_rect.top() - gap - content_size.y,
        (false, false) => (viewport.bottom() - content_size.y).max(viewport.top()),
    };
    Rect::from_min_size(pos2(left, top), content_size)
}

/// The window less `margin` on every side, or its centre where it is too small for that.
fn inside_margin(viewport: Rect, margin: u16) -> Rect {
    let margin = f32::from(margin)
        .min(viewport.width().max(0.0) / 2.0)
        .min(viewport.height().max(0.0) / 2.0);
    viewport.shrink(margin)
}

/// A vector's length along the axis a side opens on (`main`) or across it.
fn along(by: Vec2, vertical: bool) -> f32 {
    match vertical {
        true => by.y,
        false => by.x,
    }
}

fn across(by: Vec2, vertical: bool) -> f32 {
    along(by, !vertical)
}

/// The room before (above or left of) and after (below or right of) an anchor along the axis
/// `side` opens on, less `gap`.
fn room_around(area: Rect, anchor: Rect, side: AnchorSide, gap: f32) -> (f32, f32) {
    match side.vertical() {
        true => (
            anchor.top() - gap - area.top(),
            area.bottom() - anchor.bottom() - gap,
        ),
        false => (
            anchor.left() - gap - area.left(),
            area.right() - anchor.right() - gap,
        ),
    }
}

fn beside(
    viewport: Rect,
    anchor: Rect,
    side: AnchorSide,
    align: AnchorAlign,
    gap: u16,
    margin: u16,
    content_size: Vec2,
) -> Rect {
    let area = inside_margin(viewport, margin);
    let gap = f32::from(gap);
    let vertical = side.vertical();
    let mut size = content_size.min(area.size()).max(Vec2::ZERO);
    let (before, after) = room_around(area, anchor, side, gap);
    let first = matches!(side, AnchorSide::Above | AnchorSide::Left);
    let (wanted, other) = match first {
        true => (before, after),
        false => (after, before),
    };
    let length = along(size, vertical);
    let opens_before = match (length <= wanted, length <= other) {
        (true, _) => first,
        (false, true) => !first,
        // Neither side has room: above or below, the roomier one, shrunk to it (what it holds
        // scrolls). Beside, rows do not scroll sideways, so it keeps its width on the roomier
        // side and shifts into the window over its anchor, as an anchor that leaves no room on
        // either side is covered rather than the overlay shrunk away.
        (false, false) => {
            let roomier = wanted.max(other);
            if vertical && roomier > 0.0 {
                size.y = roomier;
            }
            match wanted >= other {
                true => first,
                false => !first,
            }
        }
    };
    let length = along(size, vertical);
    let main = match opens_before {
        true => along(anchor.min.to_vec2(), vertical) - gap - length,
        false => along(anchor.max.to_vec2(), vertical) + gap,
    };
    let main = main
        .min(along(area.max.to_vec2(), vertical) - length)
        .max(along(area.min.to_vec2(), vertical));
    let width = across(size, vertical);
    let (low, high) = (
        across(anchor.min.to_vec2(), vertical),
        across(anchor.max.to_vec2(), vertical),
    );
    let cross = match align {
        AnchorAlign::Start => low,
        AnchorAlign::Center => (low + high - width) / 2.0,
        AnchorAlign::End => high - width,
    };
    let cross = cross
        .min(across(area.max.to_vec2(), vertical) - width)
        .max(across(area.min.to_vec2(), vertical));
    let origin = match vertical {
        true => pos2(cross, main),
        false => pos2(main, cross),
    };
    Rect::from_min_size(origin, size)
}

/// The room an overlay at `placement` gets beside `anchor_rect` in `viewport`, like Floating
/// UI's `size`: what `resolve_rect` shrinks it to at most. `Beside`, above or below: the
/// window's width, and the roomier side's height less the gap. Left or right, which never
/// shrinks: the window. Either way less the margin. A menu: the window. An `Inside*` overlay:
/// the anchor's part of the window. Anything else: the window.
pub fn room(viewport: Rect, anchor_rect: Rect, placement: Placement) -> Vec2 {
    let room = match placement {
        Placement::Beside {
            side, gap, margin, ..
        } => {
            let area = inside_margin(viewport, margin);
            let (before, after) = room_around(area, anchor_rect, side, f32::from(gap));
            let roomiest = before.max(after);
            match side.vertical() {
                true if roomiest > 0.0 => Vec2::new(area.width(), roomiest),
                _ => area.size(),
            }
        }
        placement if placement.inside() => anchor_rect.intersect(viewport).size(),
        _ => viewport.size(),
    };
    room.max(Vec2::ZERO).min(viewport.size().max(Vec2::ZERO))
}

#[derive(Clone, PartialEq)]
pub enum OverlayAnchor {
    Node(crate::node::NodeRef),
    Point(be_lib_geometry::Pos2),
    Rect(Rect),
    /// A control there of whoever shows the window, which opened the layer: a press on it is left
    /// to it, as one on a node the layer hangs from is.
    Control(Rect),
    Pinned {
        node: crate::node::NodeRef,
        rect: Rect,
    },
}

impl OverlayAnchor {
    pub fn node(&self) -> Option<crate::node::NodeRef> {
        match self {
            OverlayAnchor::Node(node) | OverlayAnchor::Pinned { node, .. } => Some(*node),
            OverlayAnchor::Point(_) | OverlayAnchor::Rect(_) | OverlayAnchor::Control(_) => None,
        }
    }
}

impl beui_tree::reactive::IntoProp<OverlayAnchor> for &crate::node::NodeRef {
    fn into_prop(self) -> beui_tree::reactive::Prop<OverlayAnchor> {
        beui_tree::reactive::Prop::Static(OverlayAnchor::Node(*self))
    }
}

impl beui_tree::reactive::IntoProp<OverlayAnchor> for crate::node::NodeRef {
    fn into_prop(self) -> beui_tree::reactive::Prop<OverlayAnchor> {
        beui_tree::reactive::Prop::Static(OverlayAnchor::Node(self))
    }
}

impl Default for OverlayAnchor {
    fn default() -> Self {
        OverlayAnchor::Point(be_lib_geometry::Pos2::ZERO)
    }
}

#[cfg(test)]
mod tests;
