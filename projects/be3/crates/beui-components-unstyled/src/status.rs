use accesskit::{Live, Node, Role};
use beui_view::primitives::Frame;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

/// What a screen reader is told as `said` changes, once it does, and nothing to see.
#[component]
pub(crate) fn Status(said: Prop<String>) -> NodeId {
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Status);
        node.set_live(Live::Polite);
        let said = said.get();
        if !said.is_empty() {
            node.set_label(said);
        }
        node
    }));
    view! {
        <Frame />
    }
}
