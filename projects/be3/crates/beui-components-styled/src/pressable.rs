use crate::button::ButtonRole;
use crate::focus_ring::FocusRing;
use crate::frame::{Frame, Radius};
use crate::place::Place;
use crate::tokens::Padding;
use beui_components_unstyled::{self as unstyled, ButtonHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

/// Content of the caller's own made pressable: a button whose face is that content, inside
/// the focus ring and the hover and press fill a plain button shows. For what no control
/// fits (a row that expands, a picture that enlarges, a breadcrumb); the content may take
/// the button's state (`|handle: ButtonHandle|`) to show more of it.
#[component]
pub fn Pressable(
    label: Prop<String>,
    #[prop(default = String::new())] description: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    expanded: Option<Prop<bool>>,
    #[prop(default = Radius::Md)] radius: Radius,
    #[prop(default = Padding::ZERO)] padding: Prop<Padding>,
    on_click: Callback<()>,
    #[prop(children)] content: Render<ButtonHandle, NodeId>,
) -> NodeId {
    view! {
        <unstyled::Button
            label
            description
            disabled
            expanded
            on_click={on_click}
        >|handle: ButtonHandle| {
            let ButtonHandle {
                hovered,
                active,
                focused,
                disabled,
                ..
            } = handle;
            let fill = move || ButtonRole::Secondary.fill(Place::Row, disabled.get(), hovered.get(), active.get());
            view! {
                <FocusRing focused radius fill={fill}>
                    <Frame fill={fill} radius padding>{content.call(handle)}</Frame>
                </FocusRing>
            }
        }</unstyled::Button>
    }
}
