use std::hash::Hash;

use super::{CollectionEntriesHandle, CollectionRoot, Layout, RowDrop};
use crate::roving::{Navigation, Roving, RovingLayout, RovingOptions};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Direction, KeyPress};

impl<K: Clone + Eq + Hash + 'static> CollectionRoot<K> {
    /// Arranges `keys` with none beneath another, all of them `container`'s: one after the other
    /// `along`, walked by the arrow keys as `walked` says.
    pub(super) fn arrange_flat(
        self,
        keys: Memo<Vec<K>>,
        container: Memo<Option<K>>,
        walked: Memo<RovingLayout>,
        face: Render<CollectionEntriesHandle<K>, NodeId>,
    ) -> NodeId {
        let current = self.current;
        let roving = Roving::new(keys, self.tab_stop(keys), RovingOptions::default());
        self.arrange(
            Layout {
                roving,
                along: create_memo(move || match walked.get() {
                    RovingLayout::Column => Direction::Vertical,
                    _ => Direction::Horizontal,
                }),
                wraps: walked.get_untracked() == RovingLayout::Wrapped,
                parts: keys,
                ends: Func::new(move |keys: Vec<K>| ends(container.get_untracked(), &keys)),
                gap: Func::new(move |drop| keys.with(|keys| gap_before(keys, &drop))),
                last: Func::new(move |keys: Vec<K>| RowDrop::Among {
                    parent: container.get_untracked(),
                    after: keys.last().cloned(),
                }),
                shown: create_memo(move || {
                    current
                        .get()
                        .filter(|current| keys.with(|keys| keys.contains(current)))
                }),
                key_press: Func::new(move |(key, press): (K, KeyPress)| {
                    roving.navigate(&key, &press, Navigation::new(walked.get_untracked()))
                }),
                on_expand: None,
            },
            face,
        )
    }
}

/// The places at each entry's start and end.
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

/// The entry `drop` is before.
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
