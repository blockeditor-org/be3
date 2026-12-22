use beui_components_unstyled as unstyled;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

use crate::tokens::Movement;

/// `unstyled::Glide` settling on the theme's `Movement::Settle`: moves its child from where it
/// was to where layout puts it. A change to `on` makes the next move glide rather than jump.
#[component]
pub fn Glide(on: Option<Trackable>, children: NodeId) -> NodeId {
    unstyled::provide_settle(Movement::Settle.spring());
    view! {
        <unstyled::Glide on>{children}</unstyled::Glide>
    }
}
