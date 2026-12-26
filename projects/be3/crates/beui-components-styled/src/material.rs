use be_lib_glass_look::{GlassLook, GlassStain};
use beui_view::primitives;
use beui_view::reactive::NodeId;
use beui_view::reactive::{Child, Get, Prop, component, create_memo, view};
use beui_view::types::{Align2, Corners, Effect, EffectPart, Sides, ThemeKind};

use crate::frame::{Border, ColorRole, Radius};
use crate::state_shade::StateShade;
use crate::theme::use_theme;
use crate::tokens::{CornerSet, Length, Padding};

/// What a piece of a window's frame, bar or menu is made of: glass where the window's host draws
/// glass, and else a plain fill. The layout is the same either way.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Material {
    /// What content lies on, in the content's own background. Only its edges are glass.
    Plate,
    /// The empty rest of a title bar or a bar.
    Clear,
    /// Tabs and the parts of a bar.
    Chrome,
    /// The chosen or focused one of them.
    Active,
    /// One that stands for something put away, as a hidden window's chip does.
    Faint,
    /// Menus and popovers.
    Panel,
    /// What closes a window.
    Danger,
}

/// The corner of a piece where it meets another.
const PIECE_RADIUS: f32 = 1.0;
const NO_LIGHT: [f32; 3] = [0.0; 3];
const FROST: f32 = 0.085;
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
    pub const ALL: [Material; 7] = [
        Material::Plate,
        Material::Clear,
        Material::Chrome,
        Material::Active,
        Material::Faint,
        Material::Panel,
        Material::Danger,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Material::Plate => "plate",
            Material::Clear => "clear",
            Material::Chrome => "chrome",
            Material::Active => "active",
            Material::Faint => "faint",
            Material::Panel => "panel",
            Material::Danger => "danger",
        }
    }

    /// Its fill where it is no glass.
    pub fn solid(self, hovered: bool) -> ColorRole {
        match (self, hovered) {
            (Material::Plate | Material::Faint, false) => ColorRole::Background,
            (Material::Plate, true) => ColorRole::Background,
            (Material::Active, _) => ColorRole::AccentSoft,
            (Material::Clear, _) => ColorRole::Surface,
            (Material::Chrome | Material::Panel | Material::Danger, false) => ColorRole::Surface,
            (Material::Danger, true) => ColorRole::DangerSoft,
            (Material::Faint | Material::Chrome | Material::Panel, true) => {
                ColorRole::State(StateShade::Hover)
            }
        }
    }

    /// What it looks like as glass in the theme `kind`: none in one that has no glass.
    pub fn look(self, kind: ThemeKind, hovered: bool) -> Option<GlassLook> {
        let (light, oled) = match kind {
            ThemeKind::EPaper => return None,
            ThemeKind::Dark => (false, false),
            ThemeKind::OledDark => (false, true),
            ThemeKind::Light => (true, false),
        };
        let stain = match (self, light) {
            (Material::Plate, _) | (Material::Clear, true) => GlassStain::None,
            (Material::Panel, false) => GlassStain::AtMost(0.085),
            (Material::Clear | Material::Active, false) => GlassStain::AtMost(0.075),
            (_, false) => GlassStain::AtMost(0.105),
            (Material::Panel, true) => GlassStain::AtLeast(0.44),
            (Material::Active, true) => GlassStain::AtLeast(0.58),
            (_, true) => GlassStain::AtLeast(0.40),
        };
        // An OLED theme's glass adds light only where something is chosen, pressed or dangerous,
        // so that over black it is black.
        let glow = match (self, light, oled) {
            (Material::Active, false, true) => [0.032; 3],
            (Material::Active, false, false) => [0.030, 0.052, 0.110],
            (Material::Active, true, _) => [0.10; 3],
            (Material::Danger, false, _) => [0.14, 0.012, 0.016],
            (Material::Danger, true, _) => [0.10, 0.0, 0.0],
            (Material::Chrome | Material::Panel, false, false) => [0.011, 0.016, 0.026],
            (Material::Faint, false, false) => [0.004, 0.006, 0.010],
            _ => NO_LIGHT,
        };
        let edge = match self {
            Material::Danger => [0.98, 0.18, 0.22],
            _ => GlassLook::CLEAR.edge,
        };
        let strength = if light { TINT_IN_LIGHT } else { TINT_IN_DARK };
        let absorption = TINT.map(|taken| taken * strength);
        let grey = |color: [f32; 3]| match oled {
            true => [luminance(color); 3],
            false => color,
        };
        Some(GlassLook {
            plate: self == Material::Plate,
            stain,
            glow: match hovered && self != Material::Plate {
                true => plus(glow, if light { 0.05 } else { 0.022 }),
                false => glow,
            },
            frost: match self {
                Material::Plate | Material::Clear => 0.0,
                Material::Panel => 0.16,
                _ => FROST,
            },
            edge: match self {
                Material::Danger => edge,
                _ => grey(edge),
            },
            absorption: grey(absorption),
            reflects: !oled,
        })
    }
}

fn glass(part: EffectPart) -> Effect {
    Effect {
        name: be_lib_glass_look::NAME,
        part,
    }
}

/// A piece of a window's frame, a bar or a menu, made of a [`Material`]: glass where the window's
/// host draws glass, cut apart from the pieces around it, and a filled frame elsewhere. `reach`
/// has the glass go on past its own edges, to be one piece with the pane it meets there, as a
/// shown tab is with its body. `corners` are those rounded by `radius`; the others, where it meets
/// the pieces beside it, are all but square. While it is not `there` it only holds its content.
#[component]
pub fn Pane(
    material: Prop<Material>,
    #[prop(default = true)] there: Prop<bool>,
    #[prop(default = false)] hovered: Prop<bool>,
    #[prop(default = Length::INTRINSIC)] width: Prop<Length>,
    #[prop(default = Length::INTRINSIC)] height: Prop<Length>,
    #[prop(default = Padding::ZERO)] padding: Prop<Padding>,
    #[prop(default = Align2::STRETCH)] align: Prop<Align2>,
    #[prop(default = Radius::None)] radius: Prop<Radius>,
    #[prop(default = CornerSet::NONE)] corners: Prop<CornerSet>,
    #[prop(default = Sides::ZERO)] reach: Prop<Sides>,
    #[prop(default = None)] border: Prop<Option<Border>>,
    children: Option<Child>,
) -> NodeId {
    let theme = use_theme();
    let made = create_memo(move || there.get().then(|| (material.get(), hovered.get())));
    let fill = Prop::dynamic(move || {
        let role = made
            .get()
            .map(|(material, hovered)| material.solid(hovered));
        role.unwrap_or(ColorRole::None).resolve(&theme)
    });
    let effect = Prop::dynamic(move || {
        let (material, hovered) = made.get()?;
        let look = material.look(theme.kind.get(), hovered)?;
        Some(glass(EffectPart::Pane {
            params: look.params().into(),
            reach: reach.get(),
        }))
    });
    let radii = Prop::dynamic(move || {
        let outer = corners.get().of(radius.get().corners());
        let inner = |radius: f32| radius.max(PIECE_RADIUS);
        Corners::new(
            inner(outer.top_left),
            inner(outer.top_right),
            inner(outer.bottom_right),
            inner(outer.bottom_left),
        )
    });
    let outline = Prop::dynamic(move || border.get().map(|border| border.outline(&theme)));
    let width = width.map(Length::px);
    let height = height.map(Length::px);
    let padding = padding.map(Padding::px);
    match children {
        Some(child) => view! {
            <primitives::Frame width height padding align fill effect radius={radii} outline>
                {child}
            </primitives::Frame>
        },
        None => view! {
            <primitives::Frame width height padding align fill effect radius={radii} outline />
        },
    }
}

/// What shows between the [`Pane`]s it holds: a fill, and a border, where they are no glass, and
/// nothing where they are, whatever is behind the window showing there. `only` false has it fill
/// either way.
#[component]
pub fn Behind(
    #[prop(default = ColorRole::Border)] fill: Prop<ColorRole>,
    #[prop(default = true)] only: Prop<bool>,
    #[prop(default = Radius::None)] radius: Prop<Radius>,
    #[prop(default = None)] border: Prop<Option<Border>>,
    children: Option<Child>,
) -> NodeId {
    let theme = use_theme();
    let fill = Prop::dynamic(move || fill.get().resolve(&theme));
    let outline = Prop::dynamic(move || border.get().map(|border| border.outline(&theme)));
    let radius = radius.map(Radius::corners);
    let effect = only.map(|only| only.then_some(glass(EffectPart::Gap)));
    match children {
        Some(child) => view! {
            <primitives::Frame fill effect radius outline>{child}</primitives::Frame>
        },
        None => view! {
            <primitives::Frame fill effect radius outline />
        },
    }
}
