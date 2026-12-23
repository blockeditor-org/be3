use crate::frame::{Border, ColorRole, Frame, Radius};

use crate::card;
use crate::dialog;
use crate::list::List;
use crate::overscroll::RubberBand;
use crate::popover::PANEL_PADDING;
use crate::scrollbar::Scrollbar;
use crate::text::{Icon, Text};
use crate::theme::{SCROLL_FADE, SCROLLBAR_WIDTH, ThemeKind, use_theme};
use crate::tokens::{Padding, Size, Space, Stroke};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::ScrollHandle;
use beui_view::escape::beui_html::elements as html;
use beui_view::escape::{Escape, html_escape};
use beui_view::primitives::{self, Layers, Spacer};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Color;
use beui_view::types::Justify;
use beui_view::types::TextAlign;
use beui_view::types::icons::{ICON_MOVE_HORIZONTAL, ICON_MOVE_VERTICAL};
use beui_view::types::{Align, Direction, ScrollPosition, Sides};
use beui_view::{CORE, Core};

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
    #[prop(default = Direction::Vertical)] direction: Prop<Direction>,
    #[prop(default = false)] fit: bool,
    #[prop(default = None)] max_length: Prop<Option<Size>>,
    #[prop(default = false)] follow_end: Prop<bool>,
    #[prop(default = Bleed::NONE)] bleed: Prop<Bleed>,
    on_change: Callback<ScrollPosition>,
    children: Children<ListItem>,
) -> NodeId {
    let bounded = !matches!(max_length, Prop::Static(None));
    let bleeds = !matches!(bleed, Prop::Static(Bleed::NONE));
    let rows = view! {
        <List direction spacing=Space::None>{children}</List>
    };
    let content = match bleeds {
        true => view! {
            <primitives::Frame padding={bleed.map(|bleed| bleed.reach)}>{rows}</primitives::Frame>
        },
        false => rows,
    };
    let scroll = view! {
        <unstyled::Scroll
            api
            offset
            direction
            fit={fit || bounded}
            follow_end
            on_change
        >|scroll: ScrollHandle|
            <ScrollFace scroll>{content}</ScrollFace>
        </unstyled::Scroll>
    };
    let scroll = match bleeds {
        true => view! {
            <primitives::Frame padding={bleed.map(|bleed| -bleed.reach)}>
                {scroll}
            </primitives::Frame>
        },
        false => scroll,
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

/// The parts of an `unstyled::Scroll` around what it scrolls: its viewport, on a rubber band past
/// its ends and fading toward an edge with more past it, its focus ring, its bar over its far
/// edge and its autoscroll marker.
#[component]
fn ScrollFace(scroll: ScrollHandle, children: Child) -> NodeId {
    let ScrollHandle {
        position,
        direction,
        focused,
    } = scroll;
    let edges = fade_edges(direction, position);
    let face = view! {
        <Layers>
            <Frame focus={focused} focus_offset=FOCUS_RING_OFFSET>
                <Frame fade_edges={edges}>
                    <unstyled::ScrollViewport>
                        <RubberBand scroll>{children}</RubberBand>
                    </unstyled::ScrollViewport>
                </Frame>
            </Frame>
            <ScrollbarLane direction />
            <AutoscrollMarker direction />
        </Layers>
    };
    match CORE {
        Core::Html => view! {
            <BrowserBarColors>{face}</BrowserBarColors>
        },
        Core::Native => face,
    }
}

/// A scroll's bar along its far edge, over what it scrolls.
#[component]
pub(crate) fn ScrollbarLane(direction: Prop<Direction>) -> NodeId {
    let across = direction.map(|direction| match direction {
        Direction::Horizontal => Direction::Vertical,
        Direction::Vertical => Direction::Horizontal,
    });
    view! {
        <List direction={across} justify=Justify::End spacing=Space::None>
            <ListItem length=SCROLLBAR_WIDTH>
                <Scrollbar direction />
            </ListItem>
        </List>
    }
}

/// How far a scroll fades at each edge it has more past: not at all on e-paper, whose few greys
/// make a faded line read as the ghost of one that was there.
pub(crate) fn fade_edges(
    direction: Prop<Direction>,
    position: Memo<ScrollPosition>,
) -> Memo<Sides> {
    let theme = use_theme().kind;
    create_memo(move || match theme.get() {
        ThemeKind::EPaper => Sides::ZERO,
        _ => faded(direction.get(), position.get()),
    })
}

fn faded(direction: Direction, position: ScrollPosition) -> Sides {
    let reach = SCROLL_FADE.min(position.viewport / 2.0);
    let before = position.offset.clamp(0.0, reach);
    let after = (position.max_offset() - position.offset).clamp(0.0, reach);
    match direction {
        Direction::Horizontal => Sides::ZERO.left(before).right(after),
        Direction::Vertical => Sides::ZERO.top(before).bottom(after),
    }
}

/// Has the browser draw the bars of the scrolls in it in the theme's colours.
#[component]
fn BrowserBarColors(children: Child) -> NodeId {
    let thumb = use_theme().scroll_thumb;
    html_escape(move |escape| {
        escape.style("display", "grid".to_owned());
        escape.style(
            "grid-template",
            "minmax(0, 1fr) / minmax(0, 1fr)".to_owned(),
        );
        escape.style(
            "scrollbar-color",
            Prop::dynamic(move || {
                Some(format!(
                    "{} {}",
                    Escape::color(thumb.get()),
                    Escape::color(Color::TRANSPARENT)
                ))
            }),
        );
        let child = escape.embed(children);
        view! {
            <html::Div>{child}</html::Div>
        }
    })
}

/// Shown where a middle-button autoscroll started.
#[component]
pub(crate) fn AutoscrollMarker(direction: Prop<Direction>) -> NodeId {
    view! {
        <unstyled::ScrollMarker>||
            <AutoscrollMark direction />
        </unstyled::ScrollMarker>
    }
}

#[component]
fn AutoscrollMark(direction: Prop<Direction>) -> NodeId {
    let glyph = direction.map(|direction| match direction {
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
