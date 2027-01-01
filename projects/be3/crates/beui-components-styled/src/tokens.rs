use crate::text::TextSize;
use be_lib_motion::Spring;
use beui_view::reactive::Easing;
use beui_view::reactive::into_prop_via;
use beui_view::types::Corners;
use beui_view::types::{Extent, Sides};

/// A spacing step. `Custom` is for lengths that come from content (a measured
/// indent, a canvas), not for a gap the scale already has.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Space {
    None,
    Xs2,
    Xs,
    Sm,
    Md,
    Lg,
    Xl,
    Xl2,
    Xl3,
    Custom(f32),
}

impl Space {
    pub const ALL: [Space; 9] = [
        Space::None,
        Space::Xs2,
        Space::Xs,
        Space::Sm,
        Space::Md,
        Space::Lg,
        Space::Xl,
        Space::Xl2,
        Space::Xl3,
    ];

    pub const fn px(self) -> f32 {
        match self {
            Space::None => 0.0,
            Space::Xs2 => 2.0,
            Space::Xs => 4.0,
            Space::Sm => 6.0,
            Space::Md => 8.0,
            Space::Lg => 12.0,
            Space::Xl => 16.0,
            Space::Xl2 => 20.0,
            Space::Xl3 => 32.0,
            Space::Custom(px) => px,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Space::None => "none",
            Space::Xs2 => "2xs",
            Space::Xs => "xs",
            Space::Sm => "sm",
            Space::Md => "md",
            Space::Lg => "lg",
            Space::Xl => "xl",
            Space::Xl2 => "2xl",
            Space::Xl3 => "3xl",
            Space::Custom(_) => "custom",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Padding {
    pub left: Space,
    pub top: Space,
    pub right: Space,
    pub bottom: Space,
}

impl Padding {
    pub const ZERO: Padding = Padding::all(Space::None);

    pub const fn new(left: Space, top: Space, right: Space, bottom: Space) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn all(space: Space) -> Self {
        Self::symmetric(space, space)
    }

    pub const fn symmetric(horizontal: Space, vertical: Space) -> Self {
        Self::new(horizontal, vertical, horizontal, vertical)
    }

    pub const fn horizontal(horizontal: Space) -> Self {
        Self::symmetric(horizontal, Space::None)
    }

    pub const fn vertical(vertical: Space) -> Self {
        Self::symmetric(Space::None, vertical)
    }

    pub const fn left(self, left: Space) -> Self {
        Self { left, ..self }
    }

    pub const fn top(self, top: Space) -> Self {
        Self { top, ..self }
    }

    pub const fn right(self, right: Space) -> Self {
        Self { right, ..self }
    }

    pub const fn bottom(self, bottom: Space) -> Self {
        Self { bottom, ..self }
    }

    pub const fn px(self) -> Sides {
        Sides::new(
            self.left.px(),
            self.top.px(),
            self.right.px(),
            self.bottom.px(),
        )
    }

    pub const fn custom(sides: Sides) -> Self {
        Self::new(
            Space::Custom(sides.left),
            Space::Custom(sides.top),
            Space::Custom(sides.right),
            Space::Custom(sides.bottom),
        )
    }
}

impl Default for Padding {
    fn default() -> Self {
        Self::ZERO
    }
}

/// A size step. `Custom` is for sizes from content.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Size {
    Track,
    Xs,
    Sm,
    Md,
    Lg,
    Xl,
    Xl2,
    Xl3,
    Row,
    Toolbar,
    /// How high a button, a field and everything else that stands in one line with them is, on a
    /// page and in a tool bar, whatever points at it.
    Control,
    /// The least a finger is given to tap.
    Touch,
    TouchRow,
    Menu,
    Popover,
    Dialog,
    Custom(f32),
}

impl Size {
    pub const ALL: [Size; 16] = [
        Size::Track,
        Size::Xs,
        Size::Sm,
        Size::Md,
        Size::Lg,
        Size::Xl,
        Size::Xl2,
        Size::Xl3,
        Size::Row,
        Size::Toolbar,
        Size::Control,
        Size::Touch,
        Size::TouchRow,
        Size::Menu,
        Size::Popover,
        Size::Dialog,
    ];

    pub const fn px(self) -> f32 {
        match self {
            Size::Track => 6.0,
            Size::Xs => 16.0,
            Size::Sm => 20.0,
            Size::Md => 24.0,
            Size::Lg => 32.0,
            Size::Xl => 40.0,
            Size::Xl2 => 48.0,
            Size::Xl3 => 64.0,
            Size::Row => 28.0,
            Size::Toolbar => 32.0,
            Size::Control => 40.0,
            Size::Touch => 48.0,
            Size::TouchRow => 52.0,
            Size::Menu => 200.0,
            Size::Popover => 360.0,
            Size::Dialog => 360.0,
            Size::Custom(px) => px,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Size::Track => "track",
            Size::Xs => "xs",
            Size::Sm => "sm",
            Size::Md => "md",
            Size::Lg => "lg",
            Size::Xl => "xl",
            Size::Xl2 => "2xl",
            Size::Xl3 => "3xl",
            Size::Row => "row",
            Size::Toolbar => "toolbar",
            Size::Control => "control",
            Size::Touch => "touch",
            Size::TouchRow => "touch row",
            Size::Menu => "menu",
            Size::Popover => "popover",
            Size::Dialog => "dialog",
            Size::Custom(_) => "custom",
        }
    }
}

/// How large a `CollectionGrid`'s cards are, and the picture on each.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TileSize {
    /// A small picture over a name.
    Small,
    /// A picture, over a name and a line beneath it.
    Large,
}

impl TileSize {
    /// How wide a card is before one more fits beside it.
    pub const fn width(self) -> Size {
        match self {
            TileSize::Small => Size::Custom(112.0),
            TileSize::Large => Size::Custom(184.0),
        }
    }

    /// How narrow it may be for two to lie beside each other.
    pub const fn least_width(self) -> Size {
        match self {
            TileSize::Small => Size::Custom(96.0),
            TileSize::Large => Size::Custom(140.0),
        }
    }

    /// How high the picture is.
    pub const fn picture(self) -> Size {
        match self {
            TileSize::Small => Size::Xl3,
            TileSize::Large => Size::Custom(112.0),
        }
    }

    /// The size of an icon that is the picture.
    pub const fn icon(self) -> TextSize {
        match self {
            TileSize::Small => TextSize::Page,
            TileSize::Large => TextSize::Hero,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Length {
    Extent(Extent),
    Size(Size),
    AtLeast(Size),
    AtMost(Size),
}

impl Length {
    pub const INTRINSIC: Length = Length::Extent(Extent::INTRINSIC);
    pub const FILL: Length = Length::Extent(Extent::fraction(1.0));

    pub const fn px(self) -> Extent {
        match self {
            Length::Extent(extent) => extent,
            Length::Size(size) => Extent::px(size.px()),
            Length::AtLeast(size) => Extent::at_least(size.px()),
            Length::AtMost(size) => Extent::at_most(size.px()),
        }
    }
}

impl Default for Length {
    fn default() -> Self {
        Self::INTRINSIC
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stroke {
    None,
    Hairline,
    Focus,
    Custom(f32),
}

impl Stroke {
    pub const fn px(self) -> f32 {
        match self {
            Stroke::None => 0.0,
            Stroke::Hairline => 1.0,
            Stroke::Focus => 2.0,
            Stroke::Custom(px) => px,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CornerSet {
    pub top_left: bool,
    pub top_right: bool,
    pub bottom_right: bool,
    pub bottom_left: bool,
}

impl CornerSet {
    pub const ALL: CornerSet = CornerSet::new(true, true, true, true);
    pub const NONE: CornerSet = CornerSet::new(false, false, false, false);
    pub const TOP: CornerSet = CornerSet::new(true, true, false, false);
    pub const BOTTOM: CornerSet = CornerSet::new(false, false, true, true);
    pub const LEFT: CornerSet = CornerSet::new(true, false, false, true);
    pub const RIGHT: CornerSet = CornerSet::new(false, true, true, false);

    pub const fn new(
        top_left: bool,
        top_right: bool,
        bottom_right: bool,
        bottom_left: bool,
    ) -> Self {
        Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }

    pub const fn of(self, corners: Corners) -> Corners {
        const fn keep(kept: bool, radius: f32) -> f32 {
            if kept { radius } else { 0.0 }
        }
        Corners::new(
            keep(self.top_left, corners.top_left),
            keep(self.top_right, corners.top_right),
            keep(self.bottom_right, corners.bottom_right),
            keep(self.bottom_left, corners.bottom_left),
        )
    }
}

impl Default for CornerSet {
    fn default() -> Self {
        Self::ALL
    }
}

/// What a motion is for: the look of something moving, which the unstyled
/// layer takes as an `Easing` (a motion that runs for a set time) or a `Spring`
/// (one that carries the speed it was let go at, and rests by pixel distances).
/// A component asks for the form its motion runs on, and a motion that follows
/// a gesture runs on a spring, so it carries on at the speed it was let go at.
/// Today `Settle` is used in both forms and the others only as springs; their
/// easing is a placeholder, to be set when a component first asks for it. How long an eased motion takes is behaviour and stays with
/// the component. `Motion::Instant` still lands every movement at once. No
/// movement rings: `Settle` (a damping ratio of 0.75) swings past where it
/// rests once and lands there on the way back, and `Sheet` and `Pull` (critically
/// damped) never pass where they rest.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Movement {
    /// Something landing where layout puts it or going on its way: a dropped
    /// item, dock panes and bars moving, a sidebar opening, a page or toast
    /// sliding in, out or back after a drag.
    Settle,
    /// A sheet rising, going to a stop or leaving: faster, as it crosses most of
    /// the screen at the touch of a finger. A sheet of any height is within a
    /// pixel of its stop a quarter of a second after it sets out.
    Sheet,
    /// A window pulled past where it rests springing back.
    Pull,
}

impl Movement {
    pub const ALL: [Movement; 3] = [Movement::Settle, Movement::Sheet, Movement::Pull];

    /// The movement as an easing. `Sheet`'s and `Pull`'s are placeholders.
    pub const fn easing(self) -> Easing {
        match self {
            Movement::Settle | Movement::Sheet | Movement::Pull => Easing::OutCubic,
        }
    }

    /// The movement as a spring.
    pub const fn spring(self) -> Spring {
        match self {
            Movement::Settle => Spring {
                stiffness: 500.0,
                damping: 33.541_02,
            },
            Movement::Sheet => Spring {
                stiffness: 1800.0,
                damping: 84.852_82,
            },
            Movement::Pull => Spring {
                stiffness: 400.0,
                damping: 40.0,
            },
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Movement::Settle => "settle",
            Movement::Sheet => "sheet",
            Movement::Pull => "pull",
        }
    }
}

into_prop_via!(Padding, Space, Padding::all);
into_prop_via!(Length, Size, Length::Size);
into_prop_via!(Length, Extent, Length::Extent);

#[cfg(test)]
mod tests;
