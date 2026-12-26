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
/// A piece of a window's frame, a bar or a menu, made of a [`Material`], beside others with a seam
/// between: glass where the window's host draws glass and the theme has it, and else filled. `reach`
/// has the glass go on past its own edges, to be one piece with the pane it meets there, as a
/// shown tab is with its body. `corners` are those rounded by `radius`; the others, where it meets the pieces beside
/// it, are square. While it is not `there` it only holds its content.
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
    let fill = Prop::dynamic(move || match there.get() {
        true => self::fill(material.get(), hovered.get()),
        false => ColorRole::None,
    });
    let theme = use_theme();
    let effect = Prop::dynamic(move || {
        let tone = match theme.kind.get() {
            ThemeKind::EPaper => return None,
            ThemeKind::Dark => Tone::Dark,
            ThemeKind::OledDark => Tone::Black,
            ThemeKind::Light => Tone::Light,
        };
        let [red, green, blue, _] = resolve_color(theme.background.get()).to_array();
        there.get().then(|| Effect {
            name: NAME,
            part: EffectPart::Pane {
                params: material
                    .get()
                    .look(tone, hovered.get(), [red, green, blue])
                    .params()
                    .into(),
                reach: reach.get(),
            },
        })
    });
    match children {
        Some(child) => view! {
            <Frame width height padding align fill effect radius corners border>{child}</Frame>
        },
        None => view! {
            <Frame width height padding align fill effect radius corners border />
        },
    }
}
