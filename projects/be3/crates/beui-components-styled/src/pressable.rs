use crate::button::ButtonRole;
use crate::frame::{Frame, Radius};
use crate::place::Place;
use crate::tokens::Padding;
use beui_components_unstyled::{self as unstyled, ButtonHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

/// Content of the caller's own made pressable: a button whose face is that content, inside
/// the focus ring and the hover and press fill a plain button shows. For what no control
/// fits (a row that expands, a picture that enlarges, a breadcrumb); the content may take
/// the button's state (`|handle: ButtonHandle|`) to show more of it. `role` fills it as a button
/// of that role in a row.
#[component]
pub fn Pressable(
    label: Prop<String>,
    #[prop(default = String::new())] description: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    expanded: Option<Prop<bool>>,
    #[prop(default = ButtonRole::Secondary)] role: ButtonRole,
    #[prop(default = Radius::Control)] radius: Radius,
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
            let fill = move || role.fill(Place::Row, disabled.get(), hovered.get(), active.get());
            view! {
                <Frame fill={fill} focus={focused} radius padding>{content.call(handle)}</Frame>
            }
        }</unstyled::Button>
    }
}
