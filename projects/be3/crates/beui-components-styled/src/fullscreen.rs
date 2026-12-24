use crate::backdrop::{Backdrop, Scrim};
use crate::place::Place;
use beui_components_unstyled as unstyled;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

#[component]
pub fn Fullscreen(
    open: Prop<bool>,
    on_dismiss: Callback<()>,
    #[prop(children)] content: BuildFn<NodeId>,
) -> NodeId {
    provide_context(Place::Page);
    view! {
        <unstyled::Modal open on_dismiss={on_dismiss}>||
            <Backdrop scrim=Scrim::Strong>{content.call()}</Backdrop>
        </unstyled::Modal>
    }
}
