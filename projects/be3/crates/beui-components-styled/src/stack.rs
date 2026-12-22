use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Direction, Sizing};

use crate::list::List;
use crate::tokens::Space;

/// A row of its children, or a column of them while `narrow`.
#[component]
pub fn Stack(
    spacing: Prop<Space>,
    narrow: Prop<bool>,
    children: Children<ListItem>,
) -> NodeId {
    let narrow = create_memo(move || narrow.get());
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
