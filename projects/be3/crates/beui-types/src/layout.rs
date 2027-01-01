use be_lib_geometry::{Rect, Vec2, pos2, vec2};
use beui_tree::reactive::into_prop_via;
use beui_tree::reactive::{Get, IntoProp, Memo, Prop, ReadSignal, Signal};

use crate::color::Color;

pub use be_lib_geometry::Direction;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Start,
    Center,
    End,
    Stretch,
    Baseline,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum ItemSize {
    #[default]
    Intrinsic,
    Fixed(f32),
    /// A weight in the bounded space left over, shared with the siblings that grow. A list
    /// measured intrinsically has none to share, so its growing children fall back to their
    /// intrinsic length there, like CSS `height: 50%` in an auto-height parent; a growing
    /// scroll, which measures as nothing, collapses there, so give it a fixed length.
    Grow(f32),
}

/// The edge an item sticks to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sticky {
    Start,
    End,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sizing {
    pub size: ItemSize,
    pub min: f32,
    pub max: f32,
    pub shrink: f32,
    pub align: Option<Align>,
    pub gap: Option<f32>,
    /// Never shorter than what it holds may be (its scrolls count as nothing), however little it
    /// has a share of, as CSS `min-height: auto` keeps it.
    pub whole: bool,
    /// Stays at this edge of what is visible of its list (the scroll around it) while its place is
    /// past it, within the list, as CSS `position: sticky` does.
    pub sticky: Option<Sticky>,
    /// Rows are missing here, which come in before the item after it: a scroll that shows it
    /// keeps what it shows after it in place, rather than it or what is before it.
    pub rows_missing: bool,
}

impl Default for Sizing {
    fn default() -> Self {
        Self {
            size: ItemSize::Intrinsic,
            min: 0.0,
            max: f32::INFINITY,
            shrink: 0.0,
            align: None,
            gap: None,
            whole: false,
            sticky: None,
            rows_missing: false,
        }
    }
}

impl From<ItemSize> for Sizing {
    fn from(size: ItemSize) -> Self {
        Self {
            size,
            ..Self::default()
        }
    }
}

impl Sizing {
    pub fn min(self, min: f32) -> Self {
        Self { min, ..self }
    }

    pub fn max(self, max: f32) -> Self {
        Self { max, ..self }
    }

    pub fn shrink(self, shrink: f32) -> Self {
        Self { shrink, ..self }
    }

    pub fn align(self, align: Align) -> Self {
        Self {
            align: Some(align),
            ..self
        }
    }

    pub fn gap(self, gap: f32) -> Self {
        Self {
            gap: Some(gap),
            ..self
        }
    }

    pub fn clamp(self, length: f32) -> f32 {
        length.min(self.max).max(self.min)
    }

    pub fn yields(self) -> bool {
        matches!(self.size, ItemSize::Grow(_)) || self.shrink > 0.0
    }
}

impl ItemSize {
    pub fn min(self, min: f32) -> Sizing {
        Sizing::from(self).min(min)
    }

    pub fn max(self, max: f32) -> Sizing {
        Sizing::from(self).max(max)
    }

    pub fn shrink(self, shrink: f32) -> Sizing {
        Sizing::from(self).shrink(shrink)
    }

    pub fn align(self, align: Align) -> Sizing {
        Sizing::from(self).align(align)
    }

    pub fn gap(self, gap: f32) -> Sizing {
        Sizing::from(self).gap(gap)
    }
}

impl IntoProp<Sizing> for ItemSize {
    fn into_prop(self) -> Prop<Sizing> {
        Prop::Static(self.into())
    }
}

impl IntoProp<Sizing> for Prop<ItemSize> {
    fn into_prop(self) -> Prop<Sizing> {
        self.map(Sizing::from)
    }
}

impl IntoProp<Sizing> for ReadSignal<ItemSize> {
    fn into_prop(self) -> Prop<Sizing> {
        Prop::dynamic(move || self.get().into())
    }
}

impl IntoProp<Sizing> for Signal<ItemSize> {
    fn into_prop(self) -> Prop<Sizing> {
        Prop::dynamic(move || self.get().into())
    }
}

impl IntoProp<Sizing> for Memo<ItemSize> {
    fn into_prop(self) -> Prop<Sizing> {
        Prop::dynamic(move || self.get().into())
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Outline {
    pub color: Color,
    pub width: f32,
    pub offset: f32,
    /// Whether it is drawn where its frame is an effect of its window's host's too, whose own edge
    /// stands for a plain one.
    pub over_effect: bool,
}

impl Outline {
    pub fn new(color: impl Into<Color>, width: f32) -> Self {
        Self {
            color: color.into(),
            width,
            offset: 0.0,
            over_effect: false,
        }
    }

    pub const fn offset(self, offset: f32) -> Self {
        Self { offset, ..self }
    }

    pub const fn over_effect(self, over_effect: bool) -> Self {
        Self {
            over_effect,
            ..self
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Align2 {
    pub horizontal: Align,
    pub vertical: Align,
}

impl Align2 {
    pub const STRETCH: Align2 = Align2::all(Align::Stretch);
    pub const CENTER: Align2 = Align2::all(Align::Center);
    pub const START: Align2 = Align2::all(Align::Start);

    pub const fn new(horizontal: Align, vertical: Align) -> Self {
        Self {
            horizontal,
            vertical,
        }
    }

    pub const fn all(align: Align) -> Self {
        Self::new(align, align)
    }

    pub const fn horizontal(horizontal: Align) -> Self {
        Self::new(horizontal, Align::Stretch)
    }

    pub const fn vertical(vertical: Align) -> Self {
        Self::new(Align::Stretch, vertical)
    }
}

impl Default for Align2 {
    fn default() -> Self {
        Self::STRETCH
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Sides {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl std::ops::Neg for Sides {
    type Output = Sides;

    fn neg(self) -> Sides {
        Sides::new(-self.left, -self.top, -self.right, -self.bottom)
    }
}

impl std::ops::Add for Sides {
    type Output = Sides;

    fn add(self, other: Sides) -> Sides {
        Sides::new(
            self.left + other.left,
            self.top + other.top,
            self.right + other.right,
            self.bottom + other.bottom,
        )
    }
}

impl Sides {
    pub const ZERO: Sides = Sides::all(0.0);

    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn all(amount: f32) -> Self {
        Self::symmetric(amount, amount)
    }

    pub const fn symmetric(horizontal: f32, vertical: f32) -> Self {
        Self::new(horizontal, vertical, horizontal, vertical)
    }

    pub const fn horizontal(horizontal: f32) -> Self {
        Self::symmetric(horizontal, 0.0)
    }

    pub const fn vertical(vertical: f32) -> Self {
        Self::symmetric(0.0, vertical)
    }

    pub const fn left(self, left: f32) -> Self {
        Self { left, ..self }
    }

    pub const fn top(self, top: f32) -> Self {
        Self { top, ..self }
    }

    pub const fn right(self, right: f32) -> Self {
        Self { right, ..self }
    }

    pub const fn bottom(self, bottom: f32) -> Self {
        Self { bottom, ..self }
    }

    /// The one before and the one after along `direction`.
    pub fn along(self, direction: Direction) -> (f32, f32) {
        match direction {
            Direction::Horizontal => (self.left, self.right),
            Direction::Vertical => (self.top, self.bottom),
        }
    }

    pub fn start(self) -> Vec2 {
        vec2(self.left, self.top)
    }

    pub fn amount(self) -> Vec2 {
        vec2(self.left + self.right, self.top + self.bottom)
    }

    /// `rect` reaching out by these.
    pub fn around(self, rect: Rect) -> Rect {
        Rect::from_min_max(
            rect.min - self.start(),
            rect.max + vec2(self.right, self.bottom),
        )
    }

    /// What these leave of `rect`, which may be nothing.
    pub fn inside(self, rect: Rect) -> Rect {
        let Rect { min, max } = (-self).around(rect);
        Rect::from_min_max(min, pos2(max.x.max(min.x), max.y.max(min.y)))
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Extent {
    pub exact: Option<f32>,
    pub fraction: Option<f32>,
    pub min: Option<f32>,
    pub max: Option<f32>,
}

impl Extent {
    pub const INTRINSIC: Extent = Extent {
        exact: None,
        fraction: None,
        min: None,
        max: None,
    };

    pub const fn px(length: f32) -> Self {
        Self {
            exact: Some(length),
            ..Self::INTRINSIC
        }
    }

    pub const fn fraction(fraction: f32) -> Self {
        Self {
            fraction: Some(fraction),
            ..Self::INTRINSIC
        }
    }

    pub const fn at_least(min: f32) -> Self {
        Self::INTRINSIC.min(min)
    }

    pub const fn at_most(max: f32) -> Self {
        Self::INTRINSIC.max(max)
    }

    pub const fn min(self, min: f32) -> Self {
        Self {
            min: Some(min),
            ..self
        }
    }

    pub const fn max(self, max: f32) -> Self {
        Self {
            max: Some(max),
            ..self
        }
    }

    /// Whether it is as long as its place, or as what it holds: no length of its own.
    pub fn fills(self) -> bool {
        self.exact.is_none() && self.fraction.is_none_or(|fraction| fraction >= 1.0)
    }

    pub fn scales_with(self, available: f32) -> bool {
        self.exact.is_none() && self.fraction.is_some() && available.is_finite()
    }

    pub fn within(self, available: f32, intrinsic: f32) -> f32 {
        let fraction = self
            .fraction
            .filter(|_| available.is_finite())
            .map(|fraction| fraction * available);
        let length = match (self.exact.or(fraction), self.max) {
            (Some(length), _) => length,
            (None, Some(_)) => available,
            (None, None) => intrinsic,
        };
        let length = self.max.map_or(length, |max| length.min(max));
        self.min.map_or(length, |min| length.max(min))
    }

    pub fn offered(self, available: f32) -> f32 {
        let length = self.exact.unwrap_or(available);
        self.max.map_or(length, |max| length.min(max))
    }

    pub fn offered_to_content(self, available: f32) -> f32 {
        let fraction = self
            .fraction
            .filter(|_| available.is_finite())
            .map(|fraction| fraction * available);
        let length = self.exact.or(fraction).unwrap_or(available);
        self.max.map_or(length, |max| length.min(max))
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Track {
    Fixed(f32),
    Intrinsic,
    Fraction(f32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ScrollPosition {
    pub offset: f32,
    pub content: f32,
    pub viewport: f32,
    /// How much of the viewport something covers at its start and at its end: the insets its
    /// scroll took along it, so the bars and the keyboard at the window's edges.
    pub covered: (f32, f32),
}

impl ScrollPosition {
    pub const ZERO: Self = Self {
        offset: 0.0,
        content: 0.0,
        viewport: 0.0,
        covered: (0.0, 0.0),
    };

    /// How much of the viewport is clear: a page of the scroll.
    pub fn clear(&self) -> f32 {
        (self.viewport - self.covered.0 - self.covered.1).max(0.0)
    }

    pub fn max_offset(&self) -> f32 {
        (self.content - self.viewport).max(0.0)
    }

    pub fn clamped(&self) -> f32 {
        self.offset.clamp(0.0, self.max_offset())
    }

    pub fn overscroll(&self) -> f32 {
        self.offset - self.clamped()
    }
}

impl Default for ScrollPosition {
    fn default() -> Self {
        Self::ZERO
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Corners {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

impl Corners {
    pub const ZERO: Corners = Corners::all(0.0);

    pub const fn new(top_left: f32, top_right: f32, bottom_right: f32, bottom_left: f32) -> Self {
        Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }

    pub const fn all(radius: f32) -> Self {
        Self::new(radius, radius, radius, radius)
    }

    pub const fn top(radius: f32) -> Self {
        Self::new(radius, radius, 0.0, 0.0)
    }

    pub const fn bottom(radius: f32) -> Self {
        Self::new(0.0, 0.0, radius, radius)
    }

    pub const fn left(radius: f32) -> Self {
        Self::new(radius, 0.0, 0.0, radius)
    }

    pub const fn right(radius: f32) -> Self {
        Self::new(0.0, radius, radius, 0.0)
    }

    /// The smallest of them.
    pub fn least(self) -> f32 {
        self.top_left
            .min(self.top_right)
            .min(self.bottom_right)
            .min(self.bottom_left)
    }

    /// Each held to half the shorter side by itself, so that one as round as can be leaves the others
    /// as they are. be-lib-glass holds them all together, as CSS does: a piece it cuts off a slab's end
    /// has round corners on one side alone, which must stay as round as the slab's.
    pub fn fitted(self, rect: Rect) -> Self {
        let limit = (rect.width().min(rect.height()) / 2.0).max(0.0);
        Self::new(
            self.top_left.min(limit),
            self.top_right.min(limit),
            self.bottom_right.min(limit),
            self.bottom_left.min(limit),
        )
    }

    pub fn to_array(self) -> [f32; 4] {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
    }

    pub fn largest(self) -> f32 {
        self.to_array().into_iter().fold(0.0, f32::max)
    }

    pub fn scaled(self, scale: f32) -> Self {
        let [top_left, top_right, bottom_right, bottom_left] =
            self.to_array().map(|radius| radius * scale);
        Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }
}

impl From<f32> for Corners {
    fn from(radius: f32) -> Self {
        Self::all(radius)
    }
}

into_prop_via!(Extent, f32, Extent::px);
into_prop_via!(Extent, Option<f32>, |exact| Extent {
    exact,
    ..Extent::INTRINSIC
});
into_prop_via!(Sides, f32, Sides::all);
into_prop_via!(Corners, f32, Corners::all);
into_prop_via!(Align2, Align, Align2::all);

/// Places every `CanvasItem arranged=KEY` at the rect returned for KEY (empty if
/// none), called during the canvas's own layout with its laid-out size, so the
/// items do not lag a layout behind as children placed from `measure` would.
/// Compared by identity: hand a new one (from a memo) when what it places changes.
#[derive(Clone)]
pub struct CanvasArrangement(std::rc::Rc<dyn Fn(Vec2) -> Vec<(u64, Rect)>>);

impl CanvasArrangement {
    pub fn new(arrange: impl Fn(Vec2) -> Vec<(u64, Rect)> + 'static) -> Self {
        Self(std::rc::Rc::new(arrange))
    }

    pub fn arrange(&self, size: Vec2) -> Vec<(u64, Rect)> {
        (self.0)(size)
    }
}

impl PartialEq for CanvasArrangement {
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for CanvasArrangement {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("CanvasArrangement")
    }
}

pub use be_lib_geometry::CanvasView;
