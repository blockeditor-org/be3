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
/// that the current item is past, or at its bottom while no entry shows it. It says that item's
/// name, or while that has none yet the name of the entry that stands for it, and only where that
/// is out of view; with neither named it is not shown. Pressing it reports `on_reveal`, then
/// scrolls the entry into view once the caller shows it. It is placed after the arrangement.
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
    // One the caller does not know yet has no name.
    let name = move |key: K| Some(item.call(key).label).filter(|name| !name.is_empty());
    let named = create_memo(move || name(current.get()?));
    let astray = create_memo(move || {
        let arrangement = arranged.get()?;
        let shown = arrangement.shown.get()?;
        stray_edge(
            arrangement.rect(&shown)?,
            follow_window_rect(scroll)?,
            named.with(Option::is_some) && current.with(|current| current.as_ref() != Some(&shown)),
        )
    });
    let pending = create_signal(None::<K>);
    create_effect(move || {
        let (Some(key), Some(arrangement)) = (pending.get(), arranged.get()) else {
            return;
        };
        if arrangement.rect(&key).is_none() {
            return;
        }
        arrangement.reveal(&key);
        pending.set(None);
    });
    let edge = create_memo(move || astray.get().unwrap_or(Edge::Bottom));
    let called = create_memo(move || {
        let shown = || name(arranged.get()?.shown.get()?);
        named.get().or_else(shown)
    });
    let label = create_memo(move || called.get().unwrap_or_default());
    let open = create_memo(move || astray.with(Option::is_some) && called.with(Option::is_some));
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
