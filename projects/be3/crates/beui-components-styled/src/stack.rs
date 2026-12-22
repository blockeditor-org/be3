use beui_components_unstyled::narrower_than;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Direction, Sizing};

use crate::list::List;
use crate::theme::NARROW_WIDTH;
use crate::tokens::Space;

/// A row of its children, or a column of them where its container is narrower than
/// `breakpoint`.
#[component]
pub fn Stack(
    spacing: Prop<Space>,
    #[prop(default = NARROW_WIDTH)] breakpoint: f32,
    children: Children<ListItem>,
) -> NodeId {
    let narrow = narrower_than(breakpoint);
    let direction = create_memo(move || {
        if narrow.get() {
            Direction::Vertical
        } else {
            Direction::Horizontal
        }
    });

    let children = children.map(move |child| {
        let ListItem { node, data: size } = child;
        let size = Prop::dynamic(move || {
            let size = size.get();
            if narrow.get() {
                Sizing::default()
            } else {
                size
            }
        });
        ListItem { node, data: size }
    });

    view! {
        <List direction spacing children />
    }
}
