use crate::frame::{ColorRole, Radius, focus_outline};
use crate::theme::use_theme;
use crate::tokens::Stroke;
use beui_view::primitives;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

/// A frame around `children` that draws the keyboard focus ring `offset` outside them, its
/// corners following `radius` grown by that offset. `fill` is what they fill it with, which a ring
/// within them is to show on.
#[component]
pub fn FocusRing(
    focused: Prop<bool>,
    #[prop(default = Radius::Md)] radius: Prop<Radius>,
    #[prop(default = Stroke::None)] offset: Prop<Stroke>,
    #[prop(default = ColorRole::None)] fill: Prop<ColorRole>,
    children: Child,
) -> NodeId {
    let offset = offset.memo();
    let radius = Prop::dynamic(move || radius.get().around(offset.get()));
    let outline = focus_outline(
        focused,
        Prop::dynamic(move || offset.get()),
        fill,
        Prop::Static(None),
        use_theme(),
    );
    view! {
        <primitives::Frame outline radius>{children}</primitives::Frame>
    }
}
