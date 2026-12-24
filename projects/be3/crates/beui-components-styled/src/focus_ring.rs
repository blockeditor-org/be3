use crate::frame::{Frame, Radius};
use crate::tokens::Stroke;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

/// A frame around `children` that draws the keyboard focus ring `offset` outside them, its
/// corners following `radius` grown by that offset: a `Frame` with `focus`.
#[component]
pub fn FocusRing(
    focused: Prop<bool>,
    #[prop(default = Radius::Md)] radius: Prop<Radius>,
    #[prop(default = Stroke::None)] offset: Prop<Stroke>,
    children: Child,
) -> NodeId {
    let offset = create_memo(move || offset.get());
    let around = create_memo(move || Radius::Custom(radius.get().px() + offset.get().px()));
    view! {
        <Frame focus={focused} focus_offset={offset} radius={around}>{children}</Frame>
    }
}
