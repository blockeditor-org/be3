use std::hash::Hash;

use super::CollectionRoot;
use crate::floating::{Edge, Floating};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Rect;

pub struct CollectionRevealHandle {
    pub edge: Memo<Edge>,
    pub label: Memo<String>,
    pub reveal: Callback<()>,
}

/// A button floating at the edge of `viewport`, the scroll around the [`Collection`]'s entries,
/// that the current item is past, or at its bottom while no entry shows it. Pressing it reports
/// `on_reveal`, then scrolls the entry into view once the caller shows it. It is placed after the
/// arrangement.
///
/// [`Collection`]: super::Collection
#[component]
pub fn CollectionReveal<K>(
    viewport: NodeRef,
    on_reveal: Callback<K>,
    #[prop(children)] face: RenderFn<CollectionRevealHandle, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let CollectionRoot {
        item,
        current,
        arranged,
        ..
    } = CollectionRoot::<K>::of("CollectionReveal");
    let scroll = viewport.get();
    // The entry of `key`, read again as the entries and where they are change.
    let entry = move |key: &K| {
        let arrangement = arranged.get()?;
        arrangement.roving.keys().track();
        measure(arrangement.list.try_get()?).track();
        arrangement.roving.node_of(key)
    };
    let astray = create_memo(move || {
        let shown = arranged.get()?.shown.get()?;
        stray_edge(
            measure(entry(&shown)?).get()?.rect,
            measure(scroll).get()?.rect,
            current.with(|current| current.as_ref() != Some(&shown)),
        )
    });
    let pending = create_signal(None::<K>);
    create_effect(move || {
        let Some(node) = pending.get().and_then(|key| entry(&key)) else {
            return;
        };
        if measure(node).with(Option::is_none) {
            return;
        }
        node.reveal();
        pending.set(None);
    });
    let open = create_memo(move || astray.with(Option::is_some));
    let edge = create_memo(move || astray.get().unwrap_or(Edge::Bottom));
    let label = create_memo(move || {
        let label = current
            .get()
            .map(|key| item.call(key).label)
            .unwrap_or_default();
        match label.is_empty() {
            true => "Show the selection".to_owned(),
            false => label,
        }
    });
    let reveal = Callback::new(move |()| {
        let Some(key) = current.get_untracked() else {
            return;
        };
        on_reveal.call(key.clone());
        pending.set(Some(key));
    });
    view! {
        <Floating
            anchor={viewport}
            edge={edge}
            open={open}
            content={move || face.call(CollectionRevealHandle { edge, label, reveal })}
        />
    }
}

fn stray_edge(entry: Rect, viewport: Rect, buried: bool) -> Option<Edge> {
    if entry.bottom() <= viewport.top() {
        return Some(Edge::Top);
    }
    if entry.top() >= viewport.bottom() || buried {
        return Some(Edge::Bottom);
    }
    None
}
