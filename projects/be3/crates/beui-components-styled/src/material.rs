use be_lib_glass_look::{Material, NAME, Tone};
use beui_view::reactive::NodeId;
use beui_view::reactive::{Child, Get, Prop, component, resolve_color, view};
use beui_view::types::{Align2, Effect, EffectPart, Sides, ThemeKind};

use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::state_shade::StateShade;
use crate::theme::use_theme;
use crate::tokens::{CornerSet, Length, Padding};

/// What lies between the [`Pane`]s a frame holds, its `effect`: the frame's fill shows there where
/// they are not glass, and where they are, whatever is behind them all.
pub const SEAM: Option<Effect> = Some(Effect {
    name: NAME,
    part: EffectPart::Gap,
});

/// What fills it where it is not glass.
fn fill(material: Material, hovered: bool) -> ColorRole {
    match (material, hovered) {
        (Material::None, _) => ColorRole::None,
        (Material::Plate, _) => ColorRole::Background,
        (Material::Active, _) => ColorRole::AccentSoft,
        (Material::Clear, _)
        | (Material::Chrome | Material::Panel | Material::Danger, false) => ColorRole::Surface,
        (Material::Danger, true) => ColorRole::DangerSoft,
        (Material::Chrome | Material::Panel, true) => ColorRole::State(StateShade::Hover),
    }
}

/// A piece of a window's frame, a bar or a menu, made of a [`Material`], beside others with a seam
/// between: glass where the window's host draws glass and the theme has it, unless it is `solid`,
/// and else filled. `reach` has the glass go on past its own edges, to be one piece with the pane
/// it meets there, as a shown tab is with its body. `corners` are those rounded by `radius`; the
/// others, where it meets the pieces beside it, are square. `focus` draws the keyboard focus ring
/// at its edge.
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
    #[prop(default = false)] solid: bool,
    children: Option<Child>,
) -> NodeId {
    let fill = Prop::dynamic(move || self::fill(material.get(), hovered.get()));
    let theme = use_theme();
    let effect = Prop::dynamic(move || {
        let material = material.get();
        if solid || material == Material::None {
            return None;
        }
        let tone = match theme.kind.get() {
            ThemeKind::EPaper => return None,
            ThemeKind::Dark => Tone::Dark,
            ThemeKind::OledDark => Tone::Black,
            ThemeKind::Light => Tone::Light,
        };
        let [red, green, blue, _] = resolve_color(theme.background.get()).to_array();
        let look = material.look(tone, hovered.get(), [red, green, blue]);
        Some(Effect {
            name: NAME,
            part: EffectPart::Pane {
                params: look.params().into(),
                reach: reach.get(),
            },
        })
    });
    match children {
        Some(child) => view! {
            <Frame width height padding align fill effect radius corners border focus>{child}</Frame>
        },
        None => view! {
            <Frame width height padding align fill effect radius corners border focus />
        },
    }
}
