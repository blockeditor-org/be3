use be_lib_glass_look::{GlassLook, GlassStain, NAME};
use beui_view::primitives;
use beui_view::reactive::NodeId;
use beui_view::reactive::{Child, Get, Prop, component, resolve_color, view};
use beui_view::types::{Align2, Color32, Effect, EffectPart, Sides, ThemeKind};

use crate::frame::{
    Border, ColorRole, Radius, border_outline, fill_color, focus_outline, over_insets, rounded,
};
use crate::state_shade::StateShade;
use crate::theme::use_theme;
use crate::tokens::{CornerSet, Length, Padding, Stroke};

/// What a piece of a window's frame, bar or menu is made of: glass where the window's host draws
/// glass, and else a plain fill. The layout is the same either way.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Material {
    /// Nothing: what is behind it shows, and no glass is there.
    None,
    /// What content lies on, in the content's own background. Only its edges are glass.
    Plate,
    /// The empty rest of a title bar or a bar, with its grip and its tools.
    Bar,
    /// Tabs.
    Chrome,
    /// The chosen or focused one of them.
    Active,
    /// Menus and popovers.
    Panel,
    /// What closes a window.
    Danger,
    /// What lies between the pieces a frame holds: its fill shows there where they are not glass,
    /// and where they are, whatever is behind them all shows faintly through it.
    Seam,
    /// What a page fades into beside a piece that floats over it, in the page's own background:
    /// lighter where that piece is glass.
    Veil,
}

const NO_LIGHT: [f32; 3] = [0.0; 3];
/// How far every face that is written on scatters what is behind it: far enough that no letter or thin
/// line there keeps its shape beside those on the glass.
const FROST: f32 = 0.16;
/// How much of a seam's fill stays over what shows between panes, so that a bright page is no brighter
/// there than the panes' own edges.
const SEAM_SHADE: f32 = 0.8;
/// How much of a veil there is beside glass: a phone's clock is still to be read over it.
const VEIL_SHADE: f32 = 0.7;
/// How much of each colour glass takes from light along its way through, at full strength.
const TINT: [f32; 3] = [0.70, 0.19, 0.035];
const TINT_IN_DARK: f32 = 1.34;
/// Full strength would outline each piece in dark blue over a light plain colour.
const TINT_IN_LIGHT: f32 = 0.4;

fn luminance([red, green, blue]: [f32; 3]) -> f32 {
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

fn plus(light: [f32; 3], more: f32) -> [f32; 3] {
    light.map(|light| light + more)
}

impl Material {
    pub const ALL: [Material; 8] = [
        Material::Plate,
        Material::Bar,
        Material::Chrome,
        Material::Active,
        Material::Panel,
        Material::Danger,
        Material::Seam,
        Material::Veil,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Material::None => "none",
            Material::Plate => "plate",
            Material::Bar => "bar",
            Material::Chrome => "chrome",
            Material::Active => "active",
            Material::Panel => "panel",
            Material::Danger => "danger",
            Material::Seam => "seam",
            Material::Veil => "veil",
        }
    }

    /// What fills it where it is not glass.
    fn fill(self, hovered: bool) -> ColorRole {
        match (self, hovered) {
            (Material::None, _) => ColorRole::None,
            (Material::Plate | Material::Veil, _) => ColorRole::Background,
            (Material::Active, _) => ColorRole::AccentSoft,
            (Material::Seam, _) => ColorRole::Border,
            (Material::Danger, true) => ColorRole::DangerSoft,
            (Material::Chrome | Material::Panel, true) => ColorRole::State(StateShade::Hover),
            (Material::Bar | Material::Chrome | Material::Panel | Material::Danger, _) => {
                ColorRole::Surface
            }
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
    ) -> Option<EffectPart> {
        match self {
            _ if !has_glass(kind) => None,
            Material::None => None,
            Material::Seam => Some(EffectPart::Gap { shade: SEAM_SHADE }),
            Material::Veil => Some(EffectPart::Gap { shade: VEIL_SHADE }),
            _ => Some(EffectPart::Pane {
                params: self.look(kind, hovered, background).params().into(),
                reach,
            }),
        }
    }

    /// How a pane of it looks as glass in a theme of `kind` that has glass (`has_glass`), whose
    /// content has the sRGB `background`.
    pub fn look(self, kind: ThemeKind, hovered: bool, background: [u8; 3]) -> GlassLook {
        // An OLED display shows black best, so its glass keeps black where nothing is.
        let (light, oled) = (kind == ThemeKind::Light, kind == ThemeKind::OledDark);
        let plate = (self == Material::Plate).then_some(background);
        // `held` counts on these: what is written on a pane is to be readable over any page.
        let stain = match (self, light) {
            (Material::Active, false) => GlassStain::AtMost(0.012),
            (_, false) => GlassStain::AtMost(0.018),
            (Material::Active, true) => GlassStain::AtLeast(0.60),
            (_, true) => GlassStain::AtLeast(0.57),
        };
        // An OLED theme's glass adds light only where something is chosen, pressed or dangerous,
        // so that over black it is black.
        let glow = match (self, light, oled) {
            (Material::Active, false, true) => [0.032; 3],
            (Material::Active, false, false) => [0.015, 0.027, 0.060],
            (Material::Active, true, _) => [0.10; 3],
            (Material::Danger, false, _) => [0.14, 0.012, 0.016],
            (Material::Danger, true, _) => [0.10, 0.0, 0.0],
            (Material::Chrome | Material::Panel, false, false) => [0.011, 0.016, 0.026],
            _ => NO_LIGHT,
        };
        let grey = |color: [f32; 3]| match oled {
            true => [luminance(color); 3],
            false => color,
        };
        let edge = match self {
            Material::Danger => [0.98, 0.18, 0.22],
            _ => grey(GlassLook::CLEAR.edge),
        };
        let strength = if light { TINT_IN_LIGHT } else { TINT_IN_DARK };
        let absorption = TINT.map(|taken| taken * strength);
        GlassLook {
            plate,
            stain,
            glow: match self.fill(hovered) == self.fill(false) {
                true => glow,
                false => plus(glow, if light { 0.09 } else { 0.018 }),
            },
            frost: match self {
                Material::Plate => 0.0,
                _ => FROST,
            },
            edge,
            absorption: grey(absorption),
            reflects: !oled,
        }
    }
}

/// Whether a theme has glass, where its window's host draws glass: e-paper would only smear it.
pub const fn has_glass(kind: ThemeKind) -> bool {
    !matches!(kind, ThemeKind::EPaper)
}

/// The brightest a dark theme's glass is over white, and the darkest a light one's is over black.
const DARK_AT_MOST: f32 = 0.062;
const LIGHT_AT_LEAST: f32 = 0.505;
/// The least contrast text may have to be read (WCAG's AA).
const READABLE: f32 = 4.5;

/// `color` as text on a piece of a window's frame is drawn in it: as it is where it can be read on
/// glass over any page, and else as much lighter or darker as that takes. It is the same where the
/// piece is not glass.
pub fn held(color: Color32, kind: ThemeKind) -> Color32 {
    let light = luminance(linear(color));
    let (toward, wanted) = match kind {
        ThemeKind::EPaper => return color,
        ThemeKind::Dark | ThemeKind::OledDark => (1.0, (DARK_AT_MOST + 0.05) * READABLE - 0.05),
        ThemeKind::Light => (0.0, (LIGHT_AT_LEAST + 0.05) / READABLE - 0.05),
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

/// A piece of a window's frame, a bar or a menu, made of a [`Material`], beside others with a seam
/// between: glass where the window's host draws glass and the theme has it, unless it is `solid`,
/// and else filled. `reach` has the glass go on past its own edges, to be one piece with the pane
/// it meets there, as a shown tab is with its body. `corners` are those rounded by `radius`; the
/// others, where it meets the pieces beside it, are square. `focus` draws the keyboard focus ring
/// at its edge. Where it is glass, only that ring still shows of its outline.
/// `fill_insets` is the [`Frame`](crate::Frame)'s.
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
    #[prop(default = false)] solid: bool,
    children: Option<Child>,
) -> NodeId {
    let theme = use_theme();
    let fill = fill_color(
        Prop::dynamic(move || material.get().fill(hovered.get())),
        theme,
    );
    let effect = Prop::dynamic(move || {
        if solid {
            return None;
        }
        let [red, green, blue, _] = resolve_color(theme.background.get()).to_array();
        let background = [red, green, blue];
        let part = material
            .get()
            .part(theme.kind.get(), hovered.get(), background, reach.get())?;
        Some(Effect { name: NAME, part })
    });
    let border = border_outline(border, theme);
    let outline = focus_outline(focus, Prop::Static(Stroke::None), border, theme);
    let radius = rounded(radius, corners);
    let width = width.map(Length::px);
    let height = height.map(Length::px);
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
                padding
                align
                fill
                effect
                radius
                outline
                takes_insets
                on_insets
            />
        },
    }
}
