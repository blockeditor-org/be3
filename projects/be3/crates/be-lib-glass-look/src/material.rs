use crate::{GlassLook, GlassStain};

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

/// How light a theme is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Light,
    Dark,
    /// Black where nothing is, as an OLED display shows best.
    Black,
}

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

    /// What it looks like as glass in a theme of `tone` whose content has the sRGB `background`.
    pub fn look(self, tone: Tone, hovered: bool, background: [u8; 3]) -> GlassLook {
        let (light, oled) = (tone == Tone::Light, tone == Tone::Black);
        let plate = (self == Material::Plate).then_some(background);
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
            glow: match hovered && plate.is_none() {
                true => plus(glow, if light { 0.05 } else { 0.022 }),
                false => glow,
            },
            frost: match self {
                Material::Plate | Material::Clear => 0.0,
                Material::Panel => 0.16,
                _ => FROST,
            },
            edge,
            absorption: grey(absorption),
            reflects: !oled,
        }
    }
}

