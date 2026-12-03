use crate::frame::{Border, ColorRole, Frame, Radius};

use crate::Scrollbar;
use crate::card;
use crate::dialog;
use crate::list::List;
use crate::popover::PANEL_PADDING;
use crate::text::{Icon, Text};
use crate::theme::{SCROLL_FADE, SCROLLBAR_WIDTH, use_theme};
use crate::tokens::{Movement, Padding, Size, Space, Stroke};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{ScrollHandle, ScrollStyle};
use beui_view::primitives::Spacer;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Color;
use beui_view::types::Outline;
use beui_view::types::TextAlign;
use beui_view::types::icons::{ICON_MOVE_HORIZONTAL, ICON_MOVE_VERTICAL};
use beui_view::types::{Align, Direction, ScrollPosition, Sides};

const FOCUS_RING_WIDTH: Stroke = Stroke::Focus;
const FOCUS_RING_OFFSET: Stroke = Stroke::Custom(-1.0);
const MARKER_SIZE: Size = Size::Custom(28.0);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bleed {
    reach: Sides,
}

impl Bleed {
    pub const NONE: Bleed = Bleed::new(0.0, 0.0);
    pub const POPOVER: Bleed = Bleed::padded(Padding::all(PANEL_PADDING));
    pub const CARD: Bleed = Bleed::padded(Padding::all(card::PADDING));
    pub const DIALOG: Bleed = Bleed::padded(dialog::PADDING);

    pub(crate) const fn dialog(below_title: bool, above_actions: bool) -> Self {
        let reach = Bleed::DIALOG.reach;
        let reach = if below_title {
            reach.top(dialog::SPACING.px())
        } else {
            reach
        };
        let reach = if above_actions {
            reach.bottom(dialog::SPACING.px())
        } else {
            reach
        };
        Self { reach }
    }

    const fn new(horizontal: f32, vertical: f32) -> Self {
        Self {
            reach: Sides::symmetric(inside_border(horizontal), inside_border(vertical)),
        }
    }

    const fn padded(padding: Padding) -> Self {
        let sides = padding.px();
        Self::new(sides.left, sides.top)
    }

    pub const fn left(self, on: bool) -> Self {
        Self {
            reach: self.reach.left(if on { self.reach.left } else { 0.0 }),
        }
    }

    pub const fn top(self, on: bool) -> Self {
        Self {
            reach: self.reach.top(if on { self.reach.top } else { 0.0 }),
        }
    }

    pub const fn right(self, on: bool) -> Self {
        Self {
            reach: self.reach.right(if on { self.reach.right } else { 0.0 }),
        }
    }

    pub const fn bottom(self, on: bool) -> Self {
        Self {
            reach: self.reach.bottom(if on { self.reach.bottom } else { 0.0 }),
        }
    }
}

const fn inside_border(padding: f32) -> f32 {
    if padding > Stroke::Hairline.px() {
        padding - Stroke::Hairline.px()
    } else {
        0.0
    }
}

#[component]
pub fn Scroll(
    #[prop(default = ComponentRef::new())] api: ComponentRef<unstyled::ScrollApi>,
    #[prop(default = 0.0)] offset: Prop<f32>,
    #[prop(default = None)] reveal: Prop<Option<usize>>,
    #[prop(default = Direction::Vertical)] direction: Prop<Direction>,
    /// Offsets a fling and a release settle on (`unstyled::Scroll`'s `snaps`).
    #[prop(default = Vec::new())]
    snaps: Prop<Vec<f32>>,
    #[prop(default = false)] fit: bool,
    #[prop(default = None)] max_length: Prop<Option<Size>>,
    #[prop(default = false)] follow_end: Prop<bool>,
    #[prop(default = Bleed::NONE)] bleed: Prop<Bleed>,
    on_change: Callback<ScrollPosition>,
    children: Children<ListItem>,
) -> NodeId {
    let theme = use_theme();
    let bounded = !matches!(max_length, Prop::Static(None));
    let scroll = view! {
        <unstyled::Scroll
            api
            offset
            reveal
            direction
            snaps
            fit={fit || bounded}
            follow_end
            bleed={bleed.map(|bleed| bleed.reach)}
            focus_ring={move || Some(Outline::new(theme.accent.get(), FOCUS_RING_WIDTH.px()).offset(FOCUS_RING_OFFSET.px()))}
            style={scroll_style()}
            on_change={on_change}
        >
            {children}
        </unstyled::Scroll>
    };
    if !bounded {
        return scroll;
    }
    let bound = create_memo(move || max_length.get().map_or(f32::INFINITY, Size::px));
    view! {
        <List direction={direction} spacing=Space::None>
            <ListItem max=bound>{scroll}</ListItem>
        </List>
    }
}

pub fn scroll_style() -> ScrollStyle {
    let theme = use_theme();
    ScrollStyle::new(Movement::Rubber.spring())
        .bar(
            SCROLLBAR_WIDTH,
            RenderFn::new(|handle: ScrollHandle| {
                let ScrollHandle {
                    position,
                    direction,
                    scroll_to,
                    visibility,
                    on_engage,
                    on_wheel,
                } = handle;
                view! {
                    <Scrollbar
                        position
                        direction
                        visibility
                        on_scroll_to={move |offset: f32| scroll_to.call(offset)}
                        on_engage={move |engaged: bool| on_engage.call(engaged)}
                        on_wheel
                    />
                }
            }),
        )
        .fading(SCROLL_FADE)
        .marker(autoscroll_marker())
        .browser_colors(
            Prop::dynamic(move || theme.scroll_thumb.get()),
            Color::TRANSPARENT,
        )
}

/// The marker a middle-button autoscroll shows where it started, for a
/// `ScrollStyle` built by hand rather than by `scroll_style()`.
pub fn autoscroll_marker() -> RenderFn<Memo<Direction>, NodeId> {
    RenderFn::new(|axis: Memo<Direction>| {
        view! {
            <AutoscrollMarker axis />
        }
    })
}

#[component]
fn AutoscrollMarker(axis: Prop<Direction>) -> NodeId {
    let glyph = axis.map(|axis| match axis {
        Direction::Vertical => ICON_MOVE_VERTICAL,
        Direction::Horizontal => ICON_MOVE_HORIZONTAL,
    });
    view! {
        <Frame
            @test_id="scroll.autoscroll-marker"
            width=MARKER_SIZE
            height=MARKER_SIZE
            radius=Radius::Full
            fill=ColorRole::Control
            border={Border::DEFAULT}
        >
            <List align=Align::Center spacing=Space::None>
                <Spacer grow=0.5 />
                <Text align=TextAlign::Center>
                    <Icon glyph={glyph} />
                </Text>
                <Spacer grow=0.5 />
            </List>
        </Frame>
    }
}
