use beui_view::reactive::NodeId;
use beui_view::reactive::{Child, Get, Prop, component, view};
use beui_view::types::Align2;

use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::state_shade::StateShade;
use crate::tokens::{CornerSet, Length, Padding};

/// What a piece of a window's frame or bar is made of.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Material {
    /// Nothing: what is behind it shows.
    None,
    /// What content lies on, in the content's own background.
    Plate,
    /// The empty rest of a title bar or a bar.
    Clear,
    /// Tabs and the parts of a bar.
    Chrome,
    /// The chosen or focused one of them.
    Active,
    /// What closes a window.
    Danger,
}

impl Material {
    pub const ALL: [Material; 5] = [
        Material::Plate,
        Material::Clear,
        Material::Chrome,
        Material::Active,
        Material::Danger,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Material::None => "none",
            Material::Plate => "plate",
            Material::Clear => "clear",
            Material::Chrome => "chrome",
            Material::Active => "active",
            Material::Danger => "danger",
        }
    }

    fn fill(self, hovered: bool) -> ColorRole {
        match (self, hovered) {
            (Material::None, _) => ColorRole::None,
            (Material::Plate, _) => ColorRole::Background,
            (Material::Active, _) => ColorRole::AccentSoft,
            (Material::Clear, _) | (Material::Chrome | Material::Danger, false) => {
                ColorRole::Surface
            }
            (Material::Danger, true) => ColorRole::DangerSoft,
            (Material::Chrome, true) => ColorRole::State(StateShade::Hover),
        }
    }
}

/// A piece of a window's frame or a bar, made of a [`Material`], beside others with a seam
/// between. `corners` are those rounded by `radius`; the others, where it meets the pieces beside
/// it, are square. `focus` draws the keyboard focus ring at its edge, and `fill_insets` is the
/// [`Frame`]'s.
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
    #[prop(default = None)] border: Prop<Option<Border>>,
    #[prop(default = false)] fill_insets: bool,
    children: Option<Child>,
) -> NodeId {
    let fill = Prop::dynamic(move || material.get().fill(hovered.get()));
    match children {
        Some(child) => view! {
            <Frame width height padding align fill radius corners border focus fill_insets>
                {child}
            </Frame>
        },
        None => view! {
            <Frame width height padding align fill radius corners border focus fill_insets />
        },
    }
}
