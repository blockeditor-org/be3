use std::hash::Hash;

use super::{CollectionEntriesHandle, CollectionRoot, Layout, RowDrop};
use crate::roving::{Navigation, Roving, RovingLayout, RovingOptions};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Direction, KeyPress};

/// The [`Collection`](super::Collection) it is placed in as tiles in rows that wrap: `keys` are
/// one container's children, which its face lays out in a wrapping `List`.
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
    let root = CollectionRoot::<K>::of("CollectionGrid");
    let current = root.current;
    let keys = create_memo(move || keys.get());
    let container = create_memo(move || container.get());
    let roving = Roving::new(keys, root.tab_stop(keys), RovingOptions::default());
    root.arrange(
        Layout {
            roving,
            along: Direction::Horizontal,
            parts: keys,
            ends: Func::new(move |keys: Vec<K>| ends(container.get_untracked(), &keys)),
            gap: Func::new(move |drop| keys.with(|keys| gap_before(keys, &drop))),
            shown: create_memo(move || {
                current
                    .get()
                    .filter(|current| keys.with(|keys| keys.contains(current)))
            }),
            key_press: Func::new(move |(key, press): (K, KeyPress)| {
                roving.navigate(&key, &press, Navigation::new(RovingLayout::Wrapped))
            }),
            on_expand: None,
        },
        face,
    )
}

/// The places at each tile's start and end.
fn ends<K: Clone>(container: Option<K>, keys: &[K]) -> Vec<(RowDrop<K>, RowDrop<K>)> {
    let among = |after: Option<&K>| RowDrop::Among {
        parent: container.clone(),
        after: after.cloned(),
    };
    let before = std::iter::once(None).chain(keys.iter().map(Some));
    before
        .zip(keys)
        .map(|(before, key)| (among(before), among(Some(key))))
        .collect()
}

/// The tile `drop` is before.
fn gap_before<K: Clone + PartialEq>(keys: &[K], drop: &RowDrop<K>) -> Option<Option<K>> {
    let RowDrop::Among { after, .. } = drop else {
        return None;
    };
    let next = match after {
        None => 0,
        Some(after) => keys.iter().position(|key| key == after)? + 1,
    };
    Some(keys.get(next).cloned())
}
