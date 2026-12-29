use crate::state_shade::StateShade;
use beui_view::primitives;
use beui_view::reactive::NodeId;
use beui_view::reactive::{
    Callback, Child, Get, IntoPropValue, Prop, Set, create_signal, focus_ring,
};
use beui_view::reactive::{component, view};
use beui_view::types::{Align2, Corners, Outline};
use beui_view::types::{Color, InsetSides, Sides, Vec2};

use crate::theme::{ThemeStore, use_theme};
use crate::tokens::{CornerSet, Length, Padding, Stroke};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ColorRole {
    None,
    /// What everything sits on: a window, the desktop.
    Background,
    /// Every panel above the background, floating ones included: bars, side
    /// panels, popovers, menus, tooltips, dialogs, toasts.
    Surface,
    /// The fill of something you press, type into or drag: fields, buttons that
    /// have one, unchecked boxes, chips, tiles, keys, cards you pick or move.
    Control,
    /// A tinted area inside a panel that is not a control: code, a header strip,
    /// a highlighted lane.
    Shade,
    Border,
    /// Around a floating window.
    WindowEdge,
    /// Between two groups of a menu's rows.
    MenuLine,
    Text,
    TextMuted,
    Accent,
    AccentSoft,
    OnAccent,
    Danger,
    DangerFill,
    DangerSoft,
    OnDanger,
    Warning,
    Success,
    /// The colours a chart tells its series apart by, in the order series take them
    /// (`BarChart`): never a status, which `Warning`, `Danger` and `Success` say.
    Chart1,
    Chart2,
    Chart3,
    Chart4,
    Chart5,
    Chart6,
    ScrollThumb,
    Track,
    Knob,
    ControlOutline,
    KnobOutline,
    Dim,
    Scrim,
    ScrimSoft,
    ScrimStrong,
    /// How a control looks while hovered or pressed: beui's own to draw, so apps cannot name one.
    State(StateShade),
    Custom(Color),
}

impl ColorRole {
    pub const ROLES: [ColorRole; 43] = [
        ColorRole::Background,
        ColorRole::Surface,
        ColorRole::Control,
        ColorRole::Shade,
        ColorRole::State(StateShade::Hover),
        ColorRole::State(StateShade::Pressed),
        ColorRole::Border,
        ColorRole::WindowEdge,
        ColorRole::MenuLine,
        ColorRole::Text,
        ColorRole::TextMuted,
        ColorRole::Accent,
        ColorRole::State(StateShade::AccentHover),
        ColorRole::State(StateShade::AccentActive),
        ColorRole::AccentSoft,
        ColorRole::State(StateShade::AccentSoftHover),
        ColorRole::OnAccent,
        ColorRole::Danger,
        ColorRole::DangerFill,
        ColorRole::State(StateShade::DangerFillHover),
        ColorRole::State(StateShade::DangerFillActive),
        ColorRole::DangerSoft,
        ColorRole::OnDanger,
        ColorRole::Warning,
        ColorRole::Success,
        ColorRole::Chart1,
        ColorRole::Chart2,
        ColorRole::Chart3,
        ColorRole::Chart4,
        ColorRole::Chart5,
        ColorRole::Chart6,
        ColorRole::ScrollThumb,
        ColorRole::State(StateShade::ScrollThumbHover),
        ColorRole::State(StateShade::ScrollThumbActive),
        ColorRole::Track,
        ColorRole::State(StateShade::TrackHover),
        ColorRole::Knob,
        ColorRole::ControlOutline,
        ColorRole::KnobOutline,
        ColorRole::Dim,
        ColorRole::Scrim,
        ColorRole::ScrimSoft,
        ColorRole::ScrimStrong,
    ];

    /// The chart colours in the order series take them.
    pub const CHART: [ColorRole; 6] = [
        ColorRole::Chart1,
        ColorRole::Chart2,
        ColorRole::Chart3,
        ColorRole::Chart4,
        ColorRole::Chart5,
        ColorRole::Chart6,
    ];

    pub fn resolve(self, theme: &ThemeStore) -> Color {
        match self {
            ColorRole::None => Color::TRANSPARENT,
            ColorRole::Background => theme.background.get(),
            ColorRole::Surface => theme.surface.get(),
            ColorRole::Control => theme.control.get(),
            ColorRole::Shade => theme.shade.get(),
            ColorRole::Border => theme.border.get(),
            ColorRole::WindowEdge => theme.window_edge.get(),
            ColorRole::MenuLine => theme.menu_line.get(),
            ColorRole::Text => theme.text.get(),
            ColorRole::TextMuted => theme.text_muted.get(),
            ColorRole::Accent => theme.accent.get(),
            ColorRole::AccentSoft => theme.accent_soft.get(),
            ColorRole::OnAccent => theme.on_accent.get(),
            ColorRole::Danger => theme.danger.get(),
            ColorRole::DangerFill => theme.danger_fill.get(),
            ColorRole::DangerSoft => theme.danger_soft.get(),
            ColorRole::OnDanger => theme.on_danger.get(),
            ColorRole::Warning => theme.warning.get(),
            ColorRole::Success => theme.success.get(),
            ColorRole::Chart1 => theme.chart_1.get(),
            ColorRole::Chart2 => theme.chart_2.get(),
            ColorRole::Chart3 => theme.chart_3.get(),
            ColorRole::Chart4 => theme.chart_4.get(),
            ColorRole::Chart5 => theme.chart_5.get(),
            ColorRole::Chart6 => theme.chart_6.get(),
            ColorRole::ScrollThumb => theme.scroll_thumb.get(),
            ColorRole::Track => theme.track.get(),
            ColorRole::Knob => theme.knob.get(),
            ColorRole::ControlOutline => theme.control_outline.get().unwrap_or(Color::TRANSPARENT),
            ColorRole::KnobOutline => theme.knob_outline.get().unwrap_or(Color::TRANSPARENT),
            ColorRole::Dim => theme.dim.get(),
            ColorRole::Scrim => theme.scrim.get(),
            ColorRole::ScrimSoft => theme.scrim_soft.get(),
            ColorRole::ScrimStrong => theme.scrim_strong.get(),
            ColorRole::State(shade) => shade.resolve(theme),
            ColorRole::Custom(color) => color,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            ColorRole::None => "none",
            ColorRole::Background => "background",
            ColorRole::Surface => "surface",
            ColorRole::Control => "control",
            ColorRole::Shade => "shade",
            ColorRole::Border => "border",
            ColorRole::WindowEdge => "window edge",
            ColorRole::MenuLine => "menu line",
            ColorRole::Text => "text",
            ColorRole::TextMuted => "text muted",
            ColorRole::Accent => "accent",
            ColorRole::AccentSoft => "accent soft",
            ColorRole::OnAccent => "on accent",
            ColorRole::Danger => "danger",
            ColorRole::DangerFill => "danger fill",
            ColorRole::DangerSoft => "danger soft",
            ColorRole::OnDanger => "on danger",
            ColorRole::Warning => "warning",
            ColorRole::Success => "success",
            ColorRole::Chart1 => "chart 1",
            ColorRole::Chart2 => "chart 2",
            ColorRole::Chart3 => "chart 3",
            ColorRole::Chart4 => "chart 4",
            ColorRole::Chart5 => "chart 5",
            ColorRole::Chart6 => "chart 6",
            ColorRole::ScrollThumb => "scroll thumb",
            ColorRole::Track => "track",
            ColorRole::Knob => "knob",
            ColorRole::ControlOutline => "control outline",
            ColorRole::KnobOutline => "knob outline",
            ColorRole::Dim => "dim",
            ColorRole::Scrim => "scrim",
            ColorRole::ScrimSoft => "scrim soft",
            ColorRole::ScrimStrong => "scrim strong",
            ColorRole::State(shade) => shade.name(),
            ColorRole::Custom(_) => "custom",
        }
    }

    pub fn custom<M1>(color: impl IntoPropValue<Prop<Color>, M1>) -> Prop<ColorRole> {
        color.into_prop_value().map(ColorRole::Custom)
    }

    const fn themed(self) -> bool {
        !matches!(self, ColorRole::None | ColorRole::Custom(_))
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Radius {
    None,
    Xs,
    Sm,
    Md,
    Tab,
    Lg,
    Full,
    Custom(f32),
}

impl Radius {
    pub const ALL: [Radius; 7] = [
        Radius::None,
        Radius::Xs,
        Radius::Sm,
        Radius::Md,
        Radius::Tab,
        Radius::Lg,
        Radius::Full,
    ];

    pub const fn px(self) -> f32 {
        match self {
            Radius::None => 0.0,
            Radius::Xs => 2.0,
            Radius::Sm => 4.0,
            Radius::Md => 6.0,
            Radius::Tab => 7.0,
            Radius::Lg => 10.0,
            Radius::Full => 10_000.0,
            Radius::Custom(radius) => radius,
        }
    }

    pub const fn corners(self) -> Corners {
        Corners::all(self.px())
    }

    pub const fn around(self, offset: Stroke) -> Corners {
        let corners = self.corners();
        let grow = offset.px();
        Corners::new(
            corners.top_left + grow,
            corners.top_right + grow,
            corners.bottom_right + grow,
            corners.bottom_left + grow,
        )
    }

    pub const fn name(self) -> &'static str {
        match self {
            Radius::None => "none",
            Radius::Xs => "xs",
            Radius::Sm => "sm",
            Radius::Md => "md",
            Radius::Tab => "tab",
            Radius::Lg => "lg",
            Radius::Full => "full",
            Radius::Custom(_) => "custom",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Border {
    pub color: ColorRole,
    pub width: Stroke,
    pub offset: Stroke,
}

impl Border {
    pub const DEFAULT: Border = Border::new(ColorRole::Border);
    pub const FOCUS: Border = Border {
        color: ColorRole::Accent,
        width: Stroke::Focus,
        offset: Stroke::None,
    };

    pub const fn new(color: ColorRole) -> Self {
        Self {
            color,
            width: Stroke::Hairline,
            offset: Stroke::None,
        }
    }

    pub const fn width(self, width: Stroke) -> Self {
        Self { width, ..self }
    }

    pub const fn offset(self, offset: Stroke) -> Self {
        Self { offset, ..self }
    }

    fn outline(self, theme: &ThemeStore) -> Outline {
        Outline::new(self.color.resolve(theme), self.width.px()).offset(self.offset.px())
    }
}

pub(crate) fn fill_color(fill: Prop<ColorRole>, theme: ThemeStore) -> Prop<Color> {
    match fill {
        Prop::Static(role) if !role.themed() => Prop::Static(role.resolve(&theme)),
        fill => Prop::dynamic(move || fill.get().resolve(&theme)),
    }
}

pub(crate) fn border_outline(
    border: Prop<Option<Border>>,
    theme: ThemeStore,
) -> Prop<Option<Outline>> {
    match border {
        Prop::Static(None) => Prop::Static(None),
        Prop::Static(Some(border)) if !border.color.themed() => {
            Prop::Static(Some(border.outline(&theme)))
        }
        border => Prop::dynamic(move || border.get().map(|border| border.outline(&theme))),
    }
}

/// The outline a frame draws: the keyboard focus ring, an accent outline `offset` outside the
/// frame, while `focus` shows one, and the border's the rest of the time.
pub(crate) fn focus_outline(
    focus: Prop<bool>,
    offset: Prop<Stroke>,
    under: Prop<Option<Outline>>,
    theme: ThemeStore,
) -> Prop<Option<Outline>> {
    if matches!(focus, Prop::Static(false)) {
        return under;
    }
    let ring = focus_ring(focus);
    Prop::dynamic(move || match ring.get() {
        true => Some(
            Outline::new(ColorRole::Accent.resolve(&theme), Stroke::Focus.px())
                .offset(offset.get().px())
                .over_effect(true),
        ),
        false => under.get(),
    })
}

pub(crate) fn rounded(radius: Prop<Radius>, corners: Prop<CornerSet>) -> Prop<Corners> {
    match (radius, corners) {
        (radius, Prop::Static(CornerSet::ALL)) => radius.map(Radius::corners),
        (radius, corners) => Prop::dynamic(move || corners.get().of(radius.get().corners())),
    }
}

/// The sides a frame reaches out over the insets of, what hears by how much, and its padding, which
/// keeps what it holds clear of them.
pub(crate) fn over_insets(
    fill_insets: bool,
    padding: Prop<Sides>,
) -> (InsetSides, Callback<Sides>, Prop<Sides>) {
    if !fill_insets {
        return (InsetSides::NONE, Callback::empty(), padding);
    }
    let taken = create_signal(Sides::ZERO);
    (
        InsetSides::ALL,
        Callback::new(move |sides| taken.set(sides)),
        Prop::dynamic(move || padding.get() + taken.get()),
    )
}

/// A frame: a box with a fill, a rounded corner, an outline, padding and a size. `focus`
/// draws the keyboard focus ring around it, `focus_offset` outside its edge, in place of its
/// border while the ring shows. `inert` keeps it and what it holds from being
/// read, reached with Tab or pressed, as the base frame's does. With `fill_insets` it reaches out
/// over the insets it is offered, and offers them on to what it holds, which stays clear of them.
#[component]
pub fn Frame(
    #[prop(default = Length::INTRINSIC)] width: Prop<Length>,
    #[prop(default = Length::INTRINSIC)] height: Prop<Length>,
    #[prop(default = None)] aspect_ratio: Prop<Option<f32>>,
    #[prop(default = Padding::ZERO)] padding: Prop<Padding>,
    #[prop(default = Align2::STRETCH)] align: Prop<Align2>,
    #[prop(default = ColorRole::None)] fill: Prop<ColorRole>,
    #[prop(default = Radius::None)] radius: Prop<Radius>,
    #[prop(default = CornerSet::ALL)] corners: Prop<CornerSet>,
    #[prop(default = None)] border: Prop<Option<Border>>,
    #[prop(default = false)] focus: Prop<bool>,
    #[prop(default = Stroke::None)] focus_offset: Prop<Stroke>,
    #[prop(default = Vec2::ZERO)] translate: Prop<Vec2>,
    #[prop(default = 0.0)] rotate: Prop<f32>,
    #[prop(default = 1.0)] opacity: Prop<f32>,
    #[prop(default = Sides::ZERO)] fade_edges: Prop<Sides>,
    #[prop(default = false)] clip: Prop<bool>,
    #[prop(default = false)] inert: Prop<bool>,
    #[prop(default = false)] fill_insets: bool,
    children: Option<Child>,
) -> NodeId {
    let theme = use_theme();
    let fill = fill_color(fill, theme);
    let outline = focus_outline(focus, focus_offset, border_outline(border, theme), theme);
    let radius = rounded(radius, corners);
    let width = width.map(Length::px);
    let height = height.map(Length::px);
    let (takes_insets, on_insets, padding) = over_insets(fill_insets, padding.map(Padding::px));
    match children {
        Some(child) => view! {
            <primitives::Frame
                width
                height
                aspect_ratio
                padding
                align
                fill
                radius
                outline
                translate
                rotate
                opacity
                fade_edges
                clip
                inert
                takes_insets
                on_insets
            >
                {child}
            </primitives::Frame>
        },
        None => view! {
            <primitives::Frame
                width
                height
                aspect_ratio
                padding
                align
                fill
                radius
                outline
                translate
                rotate
                opacity
                fade_edges
                clip
                inert
                takes_insets
                on_insets
            />
        },
    }
}
