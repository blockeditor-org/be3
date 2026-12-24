use std::hash::Hash;

use super::{CollectionEntriesHandle, CollectionRoot};
use crate::roving::RovingLayout;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

/// The [`Collection`](super::Collection) it is placed in as tiles in rows that wrap: `keys` are
/// one container's children, which its face lays out in a wrapping `List`, or in rows of its own
/// (a table's cells) where nothing is dropped among them.
///
/// Left and Right move along the tiles, Up and Down to the nearest one in the row above or below
/// as they wrapped, Home and End to the first and last, PageUp and PageDown a scroll's height of
/// rows. Typing jumps as in a [`CollectionTree`](super::CollectionTree). `container` is what the
/// tiles are the children of: the parent of a drop among them.
#[component]
pub fn CollectionGrid<K>(
    keys: Prop<Vec<K>>,
    #[prop(default = None)] container: Prop<Option<K>>,
    #[prop(children)] face: Render<CollectionEntriesHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let container = create_memo(move || container.get());
    CollectionRoot::<K>::of("CollectionGrid").arrange_flat(
        create_memo(move || keys.get()),
        container,
        create_memo(|| RovingLayout::Wrapped),
        face,
    )
}
