use accesskit::{Live, Node, Role};
use beui_view::primitives::List;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

/// What a screen reader is told as `said` changes, once it does, and nothing to see.
#[component]
pub fn Status(said: Prop<String>) -> NodeId {
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Status);
        node.set_live(Live::Polite);
        let said = said.get();
        if !said.is_empty() {
            node.set_label(said);
        }
        node
    }));
    // A list of nothing shows nothing: an empty frame would take the insets at its end of what it is in.
    view! {
        <List spacing=0.0 />
    }
}
