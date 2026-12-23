use std::hash::Hash;

use super::{CollectionEntriesHandle, CollectionRoot};
use crate::roving::RovingLayout;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Direction;

/// The [`Collection`](super::Collection) it is placed in as rows along `direction`: down a
/// column, or side by side, none beneath another.
///
/// Up and Down move a row in a column, Left and Right in a line, Home and End to the first and
/// last, PageUp and PageDown a scroll's height of rows, stopping at the ends. Typing jumps as in
/// a [`CollectionTree`](super::CollectionTree).
#[component]
pub fn CollectionList<K>(
    keys: Prop<Vec<K>>,
    #[prop(default = Direction::Vertical)] direction: Prop<Direction>,
    #[prop(children)] face: Render<CollectionEntriesHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    CollectionRoot::<K>::of("CollectionList").arrange_flat(
        create_memo(move || keys.get()),
        create_memo(|| None),
        create_memo(move || match direction.get() {
            Direction::Vertical => RovingLayout::Column,
            Direction::Horizontal => RovingLayout::Row,
        }),
        face,
    )
}
