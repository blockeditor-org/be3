use crate::state_shade::StateShade;
use beui_view::primitives;
use beui_view::reactive::NodeId;
use beui_view::reactive::{
    Callback, Child, Get, IntoPropValue, Prop, Set, create_signal, focus_ring,
};
use beui_view::reactive::{component, view};
use beui_view::types::{Align2, Corners, Outline};
use beui_view::types::{Color, InsetSides, Palette, Sides, Vec2};

use crate::material::within_panel;
use crate::theme::{ON_FILL, ON_HOVER, PICKED, Theme, ThemeStore, use_theme};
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
    /// Around what floats, to tell it from what is beneath it, and around what can be picked.
    Edge,
    /// Between two groups of a menu's rows.
    MenuLine,
    Text,
    TextMuted,
    Accent,
    /// Filled behind text in `OnAccent`.
    AccentFill,
    /// Tinted in the accent, and not chosen: one's own message, a place to drop.
    AccentSoft,
    /// Chosen: a row, a tile, a segment. What lies on it is drawn in colours that show there.
    Picked,
    OnAccent,
    Danger,
    DangerFill,
    DangerSoft,
    OnDanger,
    Warning,
    WarningSoft,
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
    pub const ROLES: [ColorRole; 48] = [
        ColorRole::Background,
        ColorRole::Surface,
        ColorRole::Control,
        ColorRole::Shade,
        ColorRole::State(StateShade::Hover),
        ColorRole::State(StateShade::Pressed),
        ColorRole::Border,
        ColorRole::Edge,
        ColorRole::MenuLine,
        ColorRole::Text,
        ColorRole::TextMuted,
        ColorRole::Accent,
        ColorRole::State(StateShade::AccentHover),
        ColorRole::State(StateShade::AccentActive),
        ColorRole::AccentFill,
        ColorRole::State(StateShade::AccentFillHover),
        ColorRole::State(StateShade::AccentFillActive),
        ColorRole::AccentSoft,
        ColorRole::Picked,
        ColorRole::State(StateShade::PickedHover),
        ColorRole::OnAccent,
        ColorRole::Danger,
        ColorRole::DangerFill,
        ColorRole::State(StateShade::DangerFillHover),
        ColorRole::State(StateShade::DangerFillActive),
        ColorRole::DangerSoft,
        ColorRole::OnDanger,
        ColorRole::Warning,
        ColorRole::WarningSoft,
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
            ColorRole::Edge => theme.edge.get(),
            ColorRole::MenuLine => theme.menu_line.get(),
            ColorRole::Text => theme.text.get(),
            ColorRole::TextMuted => theme.text_muted.get(),
            ColorRole::Accent => theme.accent.get(),
            ColorRole::AccentFill => theme.accent_fill.get(),
            ColorRole::AccentSoft => theme.accent_soft.get(),
            ColorRole::Picked => theme.picked.get(),
            ColorRole::OnAccent => theme.on_accent.get(),
            ColorRole::Danger => theme.danger.get(),
            ColorRole::DangerFill => theme.danger_fill.get(),
            ColorRole::DangerSoft => theme.danger_soft.get(),
            ColorRole::OnDanger => theme.on_danger.get(),
            ColorRole::Warning => theme.warning.get(),
            ColorRole::WarningSoft => theme.warning_soft.get(),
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

    /// The colour of a fill of it, which a control's is seen through `on_panel`.
    pub(crate) fn resolve_fill(self, on_panel: bool, theme: &ThemeStore) -> Color {
        if !on_panel {
            return self.resolve(theme);
        }
        match self {
            ColorRole::Control | ColorRole::Shade => {
                theme.on_panel.get()
            }
            ColorRole::State(StateShade::Hover) => theme.on_panel_hover.get(),
            ColorRole::State(StateShade::Pressed) => theme.on_panel_pressed.get(),
            ColorRole::Track => theme.on_panel_track.get(),
            ColorRole::State(StateShade::TrackHover) => theme.on_panel_track_hover.get(),
            role => role.resolve(theme),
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
            ColorRole::Edge => "edge",
            ColorRole::MenuLine => "menu line",
            ColorRole::Text => "text",
            ColorRole::TextMuted => "text muted",
            ColorRole::Accent => "accent",
            ColorRole::AccentFill => "accent fill",
            ColorRole::AccentSoft => "accent soft",
            ColorRole::Picked => "picked",
            ColorRole::OnAccent => "on accent",
            ColorRole::Danger => "danger",
            ColorRole::DangerFill => "danger fill",
            ColorRole::DangerSoft => "danger soft",
            ColorRole::OnDanger => "on danger",
            ColorRole::Warning => "warning",
            ColorRole::WarningSoft => "warning soft",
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

    /// Whether a fill of it says something, which a theme may need an outline to show.
    pub(crate) const fn marks(self) -> bool {
        matches!(
            self,
            ColorRole::Control
                | ColorRole::AccentSoft
                | ColorRole::DangerSoft
                | ColorRole::WarningSoft
                | ColorRole::Track
                | ColorRole::Picked
                | ColorRole::State(
                    StateShade::Hover
                        | StateShade::Pressed
                        | StateShade::PickedHover
                        | StateShade::TrackHover
                )
        )
    }

    /// What lies on a fill of it is drawn in.
    const fn palette(self) -> Option<Palette> {
        match self {
            ColorRole::Picked | ColorRole::State(StateShade::PickedHover | StateShade::Pressed) => {
                Some(PICKED)
            }
            _ => None,
        }
    }

    /// Whether it is a fill that a control on it would be too much like to be seen.
    const fn holds_controls(self) -> bool {
        matches!(
            self,
            ColorRole::Control
                | ColorRole::Shade
                | ColorRole::State(StateShade::Hover | StateShade::Pressed)
        )
    }

    /// What lies on a fill of it is drawn in, in `theme`.
    fn palette_on(self, theme: &ThemeStore) -> Option<Palette> {
        if theme.lined.get() {
            return self.palette();
        }
        match self {
            ColorRole::Control | ColorRole::Shade => Some(ON_FILL),
            ColorRole::State(StateShade::Hover | StateShade::Pressed) => Some(ON_HOVER),
            role => role.palette(),
        }
    }

    /// Whether it is a solid fill that the accent itself makes.
    const fn accented(self) -> bool {
        matches!(
            self,
            ColorRole::Accent
                | ColorRole::AccentFill
                | ColorRole::DangerFill
                | ColorRole::State(
                    StateShade::AccentHover
                        | StateShade::AccentActive
                        | StateShade::AccentFillHover
                        | StateShade::AccentFillActive
                        | StateShade::DangerFillHover
                        | StateShade::DangerFillActive
                )
        )
    }

    const fn themed(self) -> bool {
        !matches!(self, ColorRole::None | ColorRole::Custom(_))
    }
}

/// How round the corners are of what is each of these. From `Inner` to `Panel` each is 2 rounder than
/// the one before, so that one 2 within the next runs side by side with it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Radius {
    None,
    /// What is too small for more: a bar of a chart, a quote's line.
    Mark,
    /// What is inside a control: a key cap, a tick box.
    Inner,
    /// A row, of a list, a tree or a menu.
    Row,
    /// A button or a field.
    Control,
    /// A tile, or controls that are together.
    Group,
    /// A card, a menu, a notice.
    Card,
    /// A panel, a popover, a dialog, a window.
    Panel,
    Full,
    Custom(f32),
}

impl Radius {
    pub const ALL: [Radius; 9] = [
        Radius::None,
        Radius::Mark,
        Radius::Inner,
        Radius::Row,
        Radius::Control,
        Radius::Group,
        Radius::Card,
        Radius::Panel,
        Radius::Full,
    ];

    pub const fn px(self) -> f32 {
        match self {
            Radius::None => 0.0,
            Radius::Mark => 2.0,
            Radius::Inner => 6.0,
            Radius::Row => 8.0,
            Radius::Control => 10.0,
            Radius::Group => 12.0,
            Radius::Card => 14.0,
            Radius::Panel => 16.0,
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
            Radius::Mark => "mark",
            Radius::Inner => "inner",
            Radius::Row => "row",
            Radius::Control => "control",
            Radius::Group => "group",
            Radius::Card => "card",
            Radius::Panel => "panel",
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
    /// Of what floats over a page, or can be picked.
    pub const EDGE: Border = Border::new(ColorRole::Edge);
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

/// How a frame with a fill is drawn: the fill, the palette of what lies on it, and `border` as the
/// theme has it for the fill. `on_panel`, a control's fill is seen through.
pub(crate) fn filled(
    fill: Prop<ColorRole>,
    on_panel: bool,
    border: Prop<Option<Border>>,
    theme: ThemeStore,
) -> (Prop<Color>, Prop<Option<Palette>>, Prop<Option<Outline>>) {
    let role = match fill {
        Prop::Static(role) => {
            let color = match role.themed() {
                true => Prop::dynamic(move || role.resolve_fill(on_panel, &theme)),
                false => Prop::Static(role.resolve(&theme)),
            };
            let border = match role.marks() {
                true => Prop::dynamic(move || marked(border.get(), role, &theme)),
                false => border,
            };
            return (
                color,
                match role.holds_controls() {
                    true => Prop::dynamic(move || role.palette_on(&theme)),
                    false => Prop::Static(role.palette()),
                },
                border_outline(border, theme),
            );
        }
        fill => fill,
    };
    let (colored, held) = (role.clone(), role.clone());
    let border = Prop::dynamic(move || marked(border.get(), role.get(), &theme));
    (
        Prop::dynamic(move || colored.get().resolve_fill(on_panel, &theme)),
        Prop::dynamic(move || held.get().palette_on(&theme)),
        border_outline(border, theme),
    )
}

/// The outline of a frame with `border` of its own, where the theme shows `fill` by one: with none
/// of its own that of controls, and while it is pointed at its own as wide as the focus ring.
fn marked(border: Option<Border>, fill: ColorRole, theme: &ThemeStore) -> Option<Border> {
    if !fill.marks() || theme.control_outline.get().is_none() {
        return border;
    }
    let pointed_at = matches!(
        fill,
        ColorRole::State(StateShade::Hover | StateShade::PickedHover | StateShade::TrackHover)
    );
    match border {
        None => Some(Border::new(ColorRole::ControlOutline)),
        Some(border) if pointed_at => Some(border.width(Stroke::Focus)),
        border => border,
    }
}

fn border_outline(border: Prop<Option<Border>>, theme: ThemeStore) -> Prop<Option<Outline>> {
    match border {
        Prop::Static(None) => Prop::Static(None),
        Prop::Static(Some(border)) if !border.color.themed() => {
            Prop::Static(Some(border.outline(&theme)))
        }
        border => Prop::dynamic(move || border.get().map(|border| border.outline(&theme))),
    }
}

/// The keyboard focus ring `offset` outside a frame with `fill`.
fn ring_outline(fill: ColorRole, offset: Stroke, theme: &ThemeStore) -> Outline {
    let (offset, width) = (offset.px(), Stroke::Focus.px());
    // A colour of what lies on the fill, whatever the frame itself lies on.
    let inside = fill
        .palette()
        .and_then(|_| Theme::on_picked(theme.kind.get()));
    let accent = theme.accent.get();
    let (color, offset) = match (theme.lined.get(), offset > 0.0, inside) {
        (true, true, _) => (accent, offset + width),
        (true, false, Some(inside)) => (inside.accent.into(), offset - width),
        (true, false, None) if fill.accented() => (theme.on_accent.get(), offset - width),
        _ => (accent, offset),
    };
    Outline::new(color, width).offset(offset).over_effect(true)
}

/// The outline a frame with `fill` draws: the keyboard focus ring while `focus` shows one, and
/// the border's the rest of the time.
pub(crate) fn focus_outline(
    focus: Prop<bool>,
    offset: Prop<Stroke>,
    fill: Prop<ColorRole>,
    under: Prop<Option<Outline>>,
    theme: ThemeStore,
) -> Prop<Option<Outline>> {
    if matches!(focus, Prop::Static(false)) {
        return under;
    }
    let ring = focus_ring(focus);
    Prop::dynamic(move || match ring.get() {
        true => Some(ring_outline(fill.get(), offset.get(), &theme)),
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

/// A frame: a box with a fill, a rounded corner, an outline, padding and a size. With no `border`
/// it has the outline its theme gives its `fill`, and what lies on a fill that says something is
/// chosen or pressed is drawn in the theme's colours for that. In a menu, a popover, a sheet or a
/// dialog, which may be glass, the fill of a control, a shade and a track is seen through: what is to
/// hide something there is a `Surface`. `focus`
/// draws the keyboard focus ring around it, `focus_offset` outside its edge, in place of its
/// border while the ring shows. `inert` keeps it and what it holds from being
/// read, reached with Tab or pressed, and `raised` draws it over its siblings, as the base frame's
/// do. With `fill_insets` it reaches out over the insets it is offered, and offers them on to what
/// it holds, which stays clear of them.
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
    #[prop(default = false)] raised: Prop<bool>,
    #[prop(default = false)] fill_insets: bool,
    children: Option<Child>,
) -> NodeId {
    let theme = use_theme();
    let around = fill.clone();
    let on_panel = !matches!(fill, Prop::Static(ColorRole::None)) && within_panel();
    let (fill, palette, border) = filled(fill, on_panel, border, theme);
    let outline = focus_outline(focus, focus_offset, around, border, theme);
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
                palette
                fade_edges
                clip
                inert
                raised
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
                palette
                fade_edges
                clip
                inert
                raised
                takes_insets
                on_insets
            />
        },
    }
}
