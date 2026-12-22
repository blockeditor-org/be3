use accesskit::{Node, Role};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Direction;

/// A row of controls that the arrow keys along it, Home and End move the focus through.
#[component]
pub fn Toolbar(
    #[prop(default = Direction::Horizontal)] direction: Prop<Direction>,
    children: NodeId,
) -> NodeId {
    arrow_focus(component_node(), direction);
    component_accessibility(Node::new(Role::Toolbar));
    children
}
