use beui_view::reactive::NodeId;
use beui_view::reactive::{Child, Get, Prop, component, view};
use beui_view::types::Align2;

use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::state_shade::StateShade;
use crate::tokens::{CornerSet, Length, Padding};

/// What a piece of a window's frame, bar or menu is made of.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Material {
    /// What content lies on, in the content's own background.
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

    fn fill(self, hovered: bool) -> ColorRole {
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
}

/// A piece of a window's frame, a bar or a menu, made of a [`Material`], beside others with a seam
/// between. `corners` are those rounded by `radius`; the others, where it meets the pieces beside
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
    #[prop(default = None)] border: Prop<Option<Border>>,
    children: Option<Child>,
) -> NodeId {
    let fill = Prop::dynamic(move || match there.get() {
        true => material.get().fill(hovered.get()),
        false => ColorRole::None,
    });
    match children {
        Some(child) => view! {
            <Frame width height padding align fill radius corners border>{child}</Frame>
        },
        None => view! {
            <Frame width height padding align fill radius corners border />
        },
    }
}
