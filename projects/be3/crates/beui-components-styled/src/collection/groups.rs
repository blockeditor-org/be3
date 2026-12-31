use crate::place::Place;
use std::hash::Hash;

use super::list::{Row, Rows};
use super::{highlight, mute};
use crate::frame::Frame;
use crate::row::RowSize;
use crate::tokens::Space;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{CollectionEntriesHandle, CollectionEntryHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

/// The [`Collection`](super::Collection) it is placed in as rows under headers, which are its
/// items that are a `heading`: a tree one level deep, walked, opened and closed as unstyled's
/// `CollectionTree` is, that shows no level. A header is what `header` draws, the whole width of
/// the list, and a row is a [`CollectionList`](super::CollectionList)'s: its `content`. It has no
/// `Scroll` of its own, and builds only the rows in view, by `item_size`, about how tall a row is
/// with a mouse and text of the usual size.
#[component]
pub fn CollectionGroups<K>(
    keys: Prop<Vec<K>>,
    #[prop(default = Func::new(|_| 0))] depth: Func<K, usize>,
    item_size: f32,
    entry_test_id: Option<Func<K, String>>,
    on_expand: Callback<(K, bool)>,
    header: RenderFn<CollectionEntryHandle<K>, NodeId>,
    #[prop(children)] content: RenderFn<CollectionEntryHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let entry_test_id = entry_test_id.unwrap_or_else(|| Func::new(|_| String::new()));
    let size = RowSize::here();
    let about = RowSize::about(size, item_size);
    view! {
        <unstyled::CollectionTree
            keys
            depth
            on_expand={on_expand}
        >|rows: CollectionEntriesHandle<K>| {
            let row = RenderFn::new(move |key: Prop<K>| view! {
                <Row key entry_test_id size={size} header={Some(header)} content={Some(content)} />
            });
            view! {
                <Rows rows spacing=Space::None item_size={Some(about.into_prop())} row />
            }
        }</unstyled::CollectionTree>
    }
}

/// A header, outlined while what is carried would go beneath it.
#[component]
pub(super) fn Header<K>(
    handle: CollectionEntryHandle<K>,
    header: RenderFn<CollectionEntryHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + 'static,
{
    Place::Row.provide();
    mute(&handle);
    let focused = handle.focused;
    let (_, border) = highlight(&handle);
    view! {
        <Frame border={border} focus={focused}>{header.call(handle)}</Frame>
    }
}
