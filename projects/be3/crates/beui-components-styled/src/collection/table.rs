use std::hash::Hash;

use super::list::Row;
use crate::row::RowSize;
use crate::text::Text;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{CollectionEntriesHandle, CollectionEntryHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Overflow;

/// The [`Collection`](super::Collection) it is placed in as the cells of a table its children lay
/// out, with a [`CollectionCell`] for each of `keys`, which are in the order they are read: along a
/// row, then the next one. A cell may be missing. Left and Right move along them, Up and Down to the
/// nearest in the row above or below.
#[component]
pub fn CollectionTable<K>(keys: Prop<Vec<K>>, #[prop(children)] rows: Build<NodeId>) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    view! {
        <unstyled::CollectionGrid keys>|_: CollectionEntriesHandle<K>| {
            rows.call()
        }</unstyled::CollectionGrid>
    }
}

/// The item of `key` in the [`CollectionTable`] it is placed in, showing its label. Its description
/// says where in the table it is to a screen reader, which reads it alone.
#[component]
pub fn CollectionCell<K>(key: K) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let pointer = use_main_pointer();
    // The caller's own `test_id` is the cell's.
    let unnamed: Func<K, String> = Func::new(|_| String::new());
    view! {
        <Row
            key={Prop::Static(key)}
            entry_test_id=unnamed
            size={move || RowSize::Cell(pointer.get())}
            content={Some(RenderFn::new(|handle: CollectionEntryHandle<K>| {
                let item = handle.item;
                let label = create_memo(move || item.with(|item| item.label.clone()));
                view! {
                    <Text overflow=Overflow::Ellipsis>{label}</Text>
                }
            }))}
        />
    }
}
