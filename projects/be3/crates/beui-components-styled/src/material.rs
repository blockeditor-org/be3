use be_lib_glass_look::{GlassHang, GlassLook, GlassSide, GlassStain, NAME};
use beui_components_unstyled::{Beak, Beside};
use beui_view::primitives;
use beui_view::reactive::NodeId;
use beui_view::reactive::{
    Build, Child, Get, Memo, Prop, component, create_memo, node_ref, provide_context,
    resolve_color, use_context, view,
};
use beui_view::types::{Align2, Color32, Effect, EffectPart, Sides, ThemeKind};
use beui_view::{CORE, Core};

use crate::back_slide::Ground;
use crate::frame::{Border, ColorRole, Radius, filled, focus_outline, over_insets, rounded};
use crate::state_shade::StateShade;
use crate::text::{TextColor, provide_on_glass};
use crate::theme::use_theme;
use crate::tokens::{CornerSet, Length, Padding, Space, Stroke};

/// What a piece of a window's frame, bar or menu is made of: glass where the window's host draws
/// glass, and else a plain fill. The layout is the same either way.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Material {
    /// Nothing: what is behind it shows, and no glass is there.
    None,
    /// What content lies on, in the content's own background. Only its edges are glass.
    Plate,
    /// The empty rest of a title bar or a bar: clear, so nothing is written on it.
    Bar,
    /// Tabs.
    Chrome,
    /// The chosen one of them, or one held down.
    Active,
    /// One of them that has a notice, or is carried.
    Marked,
    /// Menus, popovers, sheets and dialogs.
    Panel,
    /// What closes a window.
    Danger,
    /// What lies between the pieces a frame holds: its fill shows there where they are not glass,
    /// and where they are, whatever is behind them all.
    Seam,
    /// What lies behind the round corners of a piece that has others beside it: their fill where they
    /// are not glass, so that no `Seam` fills those, and where they are, whatever is behind them all.
    Behind,
    /// The line between two pieces of the pane it lies in, which it cuts.
    Cut,
}

const NO_LIGHT: [f32; 3] = [0.0; 3];
/// How far a face that is written on scatters what is behind it, and that of a menu.
const FROST: f32 = 0.085;
const PANEL_FROST: f32 = 0.16;
/// How much of each colour glass takes from light along its way through, at full strength.
const TINT: [f32; 3] = [0.70, 0.19, 0.035];
const TINT_IN_DARK: f32 = 1.34;
/// At full strength a light face would be greyer than its page.
const TINT_IN_LIGHT: f32 = 0.6;
/// What glass on a light page is told by, as no face is much brighter than that: its cool blue, less
/// of it where the glass is clear, and an outline where it hangs over the page, since a white edge is
/// lost there.
const COOL: [f32; 3] = [0.92, 0.955, 1.0];
const COOL_AND_CLEAR: [f32; 3] = [0.96, 0.98, 1.0];
const OUTLINE: [f32; 3] = [0.36, 0.58, 0.86];
const DANGER_OUTLINE: [f32; 3] = [0.86, 0.36, 0.40];
/// How much of its edges' colour glass has at the full tint.
const EDGE_STRENGTH: f32 = 0.65;

fn luminance([red, green, blue]: [f32; 3]) -> f32 {
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

fn plus(light: [f32; 3], more: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|channel| light[channel] + more[channel])
}

impl Material {
    pub const ALL: [Material; 10] = [
        Material::Plate,
        Material::Bar,
        Material::Chrome,
        Material::Active,
        Material::Marked,
        Material::Panel,
        Material::Danger,
        Material::Seam,
        Material::Behind,
        Material::Cut,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Material::None => "none",
            Material::Plate => "plate",
            Material::Bar => "bar",
            Material::Chrome => "chrome",
            Material::Active => "active",
            Material::Marked => "marked",
            Material::Panel => "panel",
            Material::Danger => "danger",
            Material::Seam => "seam",
            Material::Behind => "behind",
            Material::Cut => "cut",
        }
    }

    /// What fills it where it is not glass.
    fn fill(self, hovered: bool) -> ColorRole {
        match (self, hovered) {
            (Material::None, _) => ColorRole::None,
            (Material::Plate, _) => ColorRole::Background,
            (Material::Active, _) => ColorRole::Picked,
            (Material::Marked, _) => ColorRole::AccentSoft,
            (Material::Seam | Material::Cut, _) => ColorRole::Border,
            (Material::Danger, true) => ColorRole::DangerSoft,
            (Material::Chrome | Material::Panel, true) => ColorRole::State(StateShade::Hover),
            (
                Material::Bar
                | Material::Chrome
                | Material::Panel
                | Material::Danger
                | Material::Behind,
                _,
            ) => ColorRole::Surface,
        }
    }

    /// What it is in the host's glass in a theme of `kind` whose content has the sRGB
    /// `background`, if that theme has glass at all.
    fn part(
        self,
        kind: ThemeKind,
        hovered: bool,
        background: [u8; 3],
        reach: Sides,
        over_page: bool,
    ) -> Option<EffectPart> {
        match self {
            _ if !has_glass(kind) => None,
            Material::None => None,
            Material::Seam | Material::Behind => Some(EffectPart::Gap),
            _ => {
                let look = self.look(kind, hovered, background, over_page);
                Some(EffectPart::Pane {
                    params: look.params().into(),
                    reach,
                    edge: false,
                })
            }
        }
    }

    /// How a pane of it looks as glass in a theme of `kind` that has glass (`has_glass`), whose
    /// content has the sRGB `background`, where it is a bar `over_page` or not.
    pub fn look(
        self,
        kind: ThemeKind,
        hovered: bool,
        background: [u8; 3],
        over_page: bool,
    ) -> GlassLook {
        // An OLED display shows black best, so its glass keeps black where nothing is.
        let (light, oled) = (kind == ThemeKind::Light, kind == ThemeKind::OledDark);
        let plate = (self == Material::Plate).then_some(background);
        // `held` counts on these: what is written on a pane is to be readable over any page.
        let stain = match (self, light) {
            (Material::Active | Material::Marked | Material::Bar | Material::Plate, false) => {
                GlassStain::AtMost(0.075)
            }
            (Material::Panel, false) => GlassStain::AtMost(0.085),
            (_, false) => GlassStain::AtMost(0.105),
            (Material::Bar | Material::Plate, true) => GlassStain::None,
            (Material::Panel, true) => GlassStain::AtLeast(0.485),
            (Material::Active | Material::Marked, true) => GlassStain::AtLeast(0.625),
            (_, true) => GlassStain::AtLeast(0.445),
        };
        let grey = |color: [f32; 3]| match oled {
            true => [luminance(color); 3],
            false => color,
        };
        // An OLED theme's glass adds light only where something is chosen, pressed or dangerous,
        // so that over black it is black.
        let glow = match (self, light, oled) {
            (Material::Danger, _, _) if hovered => [0.40, 0.03, 0.035],
            (Material::Danger, false, _) => [0.14, 0.012, 0.016],
            (Material::Active | Material::Marked, false, true) => [0.032; 3],
            (Material::Active | Material::Marked, false, false) => [0.030, 0.052, 0.110],
            (Material::Active | Material::Marked, true, _) => [0.10; 3],
            (Material::Chrome | Material::Panel, false, false) => [0.011, 0.016, 0.026],
            _ => NO_LIGHT,
        };
        let lit = match (self, light) {
            (Material::Chrome | Material::Panel, true) if hovered => [0.06; 3],
            (Material::Chrome | Material::Panel, false) if hovered => grey([0.022, 0.030, 0.045]),
            _ => NO_LIGHT,
        };
        let edge = match self {
            Material::Danger => [0.98, 0.18, 0.22],
            _ => grey(GlassLook::CLEAR.edge),
        };
        let hang = match (self, over_page) {
            // What opens from a page opens over it.
            (Material::Panel, _) => GlassHang::Page(PANEL_OVER_PAGE),
            (_, true) => GlassHang::Page(BAR_OVER_PAGE),
            (_, false) => GlassHang::Behind,
        };
        let strength = if light { TINT_IN_LIGHT } else { TINT_IN_DARK };
        let absorption = TINT.map(|taken| taken * strength);
        GlassLook {
            plate,
            stain,
            glow: plus(glow, lit),
            frost: match self {
                Material::Plate | Material::Bar => 0.0,
                Material::Panel => PANEL_FROST,
                _ => FROST,
            },
            edge,
            edge_strength: EDGE_STRENGTH * strength,
            absorption: grey(absorption),
            passes: match (self, light) {
                (Material::Danger, _) => [1.0, 0.45, 0.48],
                (Material::Plate, _) | (_, false) => [1.0; 3],
                (Material::Bar, true) => COOL_AND_CLEAR,
                (_, true) => COOL,
            },
            // Around a window it would be a border.
            outline: match (self, light, hang) {
                (_, false, _) | (_, _, GlassHang::Behind) => [1.0; 3],
                (Material::Danger, true, _) => DANGER_OUTLINE,
                (_, true, _) => OUTLINE,
            },
            around: background.map(|channel| (f32::from(channel) / 255.0).powf(2.2)),
            hang,
            cut: self == Material::Cut,
            only: None,
            reflects: !oled,
        }
    }
}

/// A page as the glass its window's host draws of it, only its edge on the side where another shows
/// `beside` it, if the theme has glass. The page stays as it is but for that.
pub(crate) fn page_edge(beside: Beside) -> Prop<Option<Effect>> {
    let theme = use_theme();
    Prop::dynamic(move || {
        let kind = theme.kind.get();
        if !has_glass(kind) {
            return None;
        }
        let [red, green, blue, _] = resolve_color(theme.background.get()).to_array();
        let look = GlassLook {
            only: Some(match beside {
                Beside::Before => GlassSide::Left,
                Beside::After => GlassSide::Right,
            }),
            hang: GlassHang::Page(0.0),
            ..Material::Plate.look(kind, false, [red, green, blue], false)
        };
        Some(Effect {
            name: NAME,
            part: EffectPart::Pane {
                params: look.params().into(),
                reach: Sides::ZERO,
                edge: true,
            },
        })
    })
}

/// The colour of what a control says, `ink` while it can be used, and how strong that is drawn. What is
/// not available is half drawn, as a muted colour hardly differs on glass from any other that can be
/// read there (`held`). On e-paper, where nothing is half drawn, it is muted.
pub(crate) fn unavailable(
    disabled: Memo<bool>,
    ink: impl Fn() -> TextColor + 'static,
) -> (Memo<TextColor>, Memo<f32>) {
    let lined = use_theme().lined;
    let color = create_memo(move || match (disabled.get(), lined.get()) {
        (true, true) => TextColor::Muted,
        (true, false) => TextColor::Default,
        (false, _) => ink(),
    });
    let strength = create_memo(move || match (disabled.get(), lined.get()) {
        (true, true) | (false, _) => 1.0,
        (true, false) => UNAVAILABLE,
    });
    (color, strength)
}

/// The ink of a list's or menu's row: whether it warns of `danger`, its label's colour, and how
/// strongly that, its shortcut and its icons are drawn. One that can't be done
/// now is fainter, but not what says why. A `note` only says something, and is to be read.
pub(crate) fn row_ink(
    note: bool,
    disabled: Memo<bool>,
    danger: Prop<bool>,
) -> (Memo<bool>, Memo<TextColor>, Memo<f32>) {
    let danger = create_memo(move || danger.get() && !disabled.get());
    let (ink, strength) = unavailable(disabled, move || match danger.get() {
        true => TextColor::Danger,
        false => TextColor::Default,
    });
    let color = create_memo(move || match note {
        true => TextColor::Muted,
        false => ink.get(),
    });
    let strength = create_memo(move || match note {
        true => 1.0,
        false => strength.get(),
    });
    (danger, color, strength)
}

const UNAVAILABLE: f32 = 0.5;

/// Whether the bars built here hang over their own window's page, not over what lies behind it.
#[derive(Clone, Copy)]
struct OverPage(Memo<bool>);

/// Says of the bars that the component holds that they hang over their own window's page, while
/// `over` it. A `Material::Panel` always does.
pub fn provide_over_page(over: impl Fn() -> bool + 'static) {
    provide_context(OverPage(create_memo(over)));
}

/// How many thicknesses of glass over its page a bar hangs, and a menu, which clears the bar.
const BAR_OVER_PAGE: f32 = 0.5;
const PANEL_OVER_PAGE: f32 = 2.4;

/// Whether a theme has glass, where its window's host draws glass: e-paper would only smear it. On
/// the HTML core no host does, and a colour `held` for glass would be of one scheme there, where the
/// browser chooses between both.
pub const fn has_glass(kind: ThemeKind) -> bool {
    matches!(CORE, Core::Native) && !matches!(kind, ThemeKind::EPaper)
}

/// The brightest a dark theme's glass that is written on gets over any page, and the darkest a
/// light one's does, with a control's fill seen through on it and another on that.
const DARK_AT_MOST: f32 = 0.157;
const LIGHT_AT_LEAST: f32 = 0.357;
/// The least contrast text may have to be read, and an icon to be seen (WCAG's AA).
pub const READABLE: f32 = 4.5;
pub const SEEN: f32 = 3.0;

/// `color` as what is written on a piece of a window's frame is drawn in it: as it is where it has
/// `least` contrast to glass over any page, and else as much lighter or darker as that takes. It is
/// the same where the piece is not glass.
pub fn held(color: Color32, kind: ThemeKind, least: f32) -> Color32 {
    let light = luminance(linear(color));
    let (toward, wanted) = match kind {
        ThemeKind::EPaper => return color,
        ThemeKind::Dark | ThemeKind::OledDark => (1.0, (DARK_AT_MOST + 0.05) * least - 0.05),
        ThemeKind::Light => (0.0, (LIGHT_AT_LEAST + 0.05) / least - 0.05),
    };
    let short = (wanted - light) / (toward - light);
    if !(short > 0.0) {
        return color;
    }
    let [red, green, blue] =
        linear(color).map(|part| encoded(part + (toward - part) * short.min(1.0), toward));
    Color32::from_rgb(red, green, blue)
}

fn linear(color: Color32) -> [f32; 3] {
    let [red, green, blue, _] = color.to_array();
    [red, green, blue].map(|part| {
        let part = f32::from(part) / 255.0;
        match part <= 0.04045 {
            true => part / 12.92,
            false => ((part + 0.055) / 1.055).powf(2.4),
        }
    })
}

/// A linear `part` as sRGB, rounded `toward` 0 or 1.
fn encoded(part: f32, toward: f32) -> u8 {
    let part = match part <= 0.003_130_8 {
        true => part * 12.92,
        false => 1.055 * part.powf(1.0 / 2.4) - 0.055,
    } * 255.0;
    match toward > 0.5 {
        true => part.ceil() as u8,
        false => part.floor() as u8,
    }
}

/// What a menu, a popover or a dialog lies on: one [`Material::Panel`]. A `pointer` has its beak only
/// where the panel is not glass.
#[component]
pub(crate) fn PanelFace(
    #[prop(default = Radius::Panel)] radius: Prop<Radius>,
    #[prop(default = Padding::ZERO)] padding: Prop<Padding>,
    #[prop(default = Length::INTRINSIC)] width: Prop<Length>,
    #[prop(default = Beak::new())] pointer: Beak,
    /// Whether it is filled though its window has glass, as one that lies over another panel is:
    /// over glass, glass would cut away what is written there.
    #[prop(default = within_panel())]
    solid: Prop<bool>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    provide_panel(solid.get_untracked());
    view! {
        <Pane
            @node_ref={&pointer.frame(BEAK)}
            material=Material::Panel
            border=Border::EDGE
            corners=CornerSet::ALL
            radius
            padding
            width
            solid
        >
            {content.call()}
        </Pane>
    }
}

#[derive(Clone, Copy)]
struct InPanel;

/// Whether the component is held by a [`Material::Panel`], whatever lies between.
pub(crate) fn within_panel() -> bool {
    use_context::<InPanel>().is_some()
}

/// Says that what the component holds lies on a [`Material::Panel`] it draws, `solid` or not. What
/// is written there has the same colours either way.
pub(crate) fn provide_panel(solid: bool) {
    provide_context(InPanel);
    match solid {
        true => Ground::Filled(Material::Panel.fill(false)).provide(),
        false => Ground::Panel.provide(),
    }
    provide_on_glass(|| true);
}

/// How far a beak reaches from its panel's edge to what it points at.
pub const BEAK: f32 = Space::Custom(10.0).px();

/// What lies on a [`Material::Panel`] over something else on it, such as the handle of a sheet over
/// what scrolls under it: `solid`, it has the panel's fill, which hides that, and where the panel is
/// glass (`Ground::Panel`) it cuts that away instead, so the same glass shows there. Not `solid` it hides nothing. Its
/// border shows only where the panel is not glass, whose edge is border enough.
#[component]
pub(crate) fn PanelCover(
    #[prop(default = true)] solid: Prop<bool>,
    #[prop(default = None)] border: Prop<Option<Border>>,
    #[prop(default = Radius::None)] radius: Prop<Radius>,
    #[prop(default = CornerSet::ALL)] corners: Prop<CornerSet>,
    #[prop(default = false)] clip: Prop<bool>,
    children: Option<Child>,
) -> NodeId {
    let theme = use_theme();
    let role = solid.map(|solid| match solid {
        true => Material::Panel.fill(false),
        false => ColorRole::None,
    });
    let (fill, _, outline) = filled(role, false, border, theme);
    let glass = matches!(Ground::here(), Ground::Panel);
    let effect = Prop::dynamic(move || {
        (glass && has_glass(theme.kind.get())).then_some(Effect {
            name: NAME,
            part: EffectPart::Gap,
        })
    });
    let radius = rounded(radius, corners);
    match children {
        Some(child) => view! {
            <primitives::Frame fill effect radius outline clip>{child}</primitives::Frame>
        },
        None => view! {
            <primitives::Frame fill effect radius outline clip />
        },
    }
}

/// A piece of a window's frame, a bar or a menu, made of a [`Material`], beside others with a seam
/// between: glass where the window's host draws glass and the theme has it, unless it is `solid`,
/// and else filled. `reach` has the glass go on past its own edges, to be one piece with the pane
/// it meets there, as a shown tab is with its body. `corners` are those rounded by `radius`; the
/// others, where it meets the pieces beside it, are square. `focus` draws the keyboard focus ring
/// at its edge. Where it is glass, only that ring still shows of its outline. `fill` shows while it
/// is made of nothing (`Material::None`).
/// `clip` and `fill_insets` are the [`Frame`](crate::Frame)'s: a bar that clips cuts
/// the pieces in it to its corners.
#[component]
pub fn Pane(
    material: Prop<Material>,
    #[prop(default = false)] hovered: Prop<bool>,
    #[prop(default = false)] focus: Prop<bool>,
    #[prop(default = Length::INTRINSIC)] width: Prop<Length>,
    #[prop(default = Length::INTRINSIC)] height: Prop<Length>,
    #[prop(default = Padding::ZERO)] padding: Prop<Padding>,
    #[prop(default = Align2::STRETCH)] align: Prop<Align2>,
    #[prop(default = Radius::None)] radius: Prop<Radius>,
    #[prop(default = CornerSet::NONE)] corners: Prop<CornerSet>,
    #[prop(default = Sides::ZERO)] reach: Prop<Sides>,
    #[prop(default = None)] border: Prop<Option<Border>>,
    #[prop(default = false)] fill_insets: bool,
    #[prop(default = false)] solid: Prop<bool>,
    #[prop(default = ColorRole::None)] fill: Prop<ColorRole>,
    #[prop(default = false)] clip: Prop<bool>,
    children: Option<Child>,
) -> NodeId {
    let theme = use_theme();
    let over_page = use_context::<OverPage>();
    let hover = hovered.clone();
    let made = material.clone();
    let fill = Prop::dynamic(move || match made.get() {
        Material::None => fill.get(),
        material => material.fill(hover.get()),
    });
    let around = fill.clone();
    let (fill, palette, border) = filled(fill, false, border, theme);
    let effect = Prop::dynamic(move || {
        if solid.get() {
            return None;
        }
        let [red, green, blue, _] = resolve_color(theme.background.get()).to_array();
        let background = [red, green, blue];
        let part = material.get().part(
            theme.kind.get(),
            hovered.get(),
            background,
            reach.get(),
            over_page.is_some_and(|OverPage(over)| over.get()),
        )?;
        Some(Effect { name: NAME, part })
    });
    let outline = focus_outline(focus, Prop::Static(Stroke::None), around, border, theme);
    let radius = rounded(radius, corners);
    let width = width.map(Length::px);
    let height = height.map(Length::px);
    let clip = clip.memo();
    let (takes_insets, on_insets, padding) = over_insets(fill_insets, padding.map(Padding::px));
    match children {
        Some(child) => view! {
            <primitives::Frame
                width
                height
                padding
                align
                fill
                effect
                radius
                outline
                palette
                takes_insets
                on_insets
                clip
            >
                {child}
            </primitives::Frame>
        },
        None => view! {
            <primitives::Frame
                width
                height
                padding
                align
                fill
                effect
                radius
                outline
                palette
                takes_insets
                on_insets
                clip
            />
        },
    }
}
