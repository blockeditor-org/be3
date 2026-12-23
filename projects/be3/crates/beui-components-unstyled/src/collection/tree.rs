use std::hash::Hash;

use accesskit::{Node, Role};
use be_lib_stable_hash::HashMap;

use super::entry::CollectionEntryRoot;
use super::{Arrangement, CollectionEntriesHandle, CollectionItem, CollectionRoot};
use crate::button::{Button, ButtonHandle};
use crate::parting::Parting;
use crate::roving::{Navigation, Roving, RovingLayout, RovingOptions};
use crate::row_drops::{DropRows, RowDrop};
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Direction, Key, KeyPress};

/// The [`Collection`](super::Collection) it is placed in as a tree: `keys` are the rows shown,
/// down the tree, each below the rows it is beneath, whose items say how deep they are.
///
/// Up and Down move a row, Home and End to the first and last, PageUp and PageDown a scroll's
/// height of rows, stopping at the ends. Right expands a collapsed row, then moves into its first
/// child; Left collapses an expanded row, else moves to its parent. Only Left, Right and a
/// [`CollectionTreeToggle`] report `on_expand`. Typing jumps to the next row whose label starts
/// with what was typed in the last second, ignoring case; repeating one letter cycles through its
/// matches.
///
/// `ancestors` names what the current item is beneath, from the top down: with no row of its own
/// shown, the nearest of them that has one reads `buries_current`.
#[component]
pub fn CollectionTree<K>(
    keys: Prop<Vec<K>>,
    ancestors: Option<Func<K, Vec<K>>>,
    on_expand: Callback<(K, bool)>,
    #[prop(children)] face: Render<CollectionEntriesHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let root = CollectionRoot::<K>::of("CollectionTree");
    let CollectionRoot { item, current, .. } = root;
    let keys = create_memo(move || keys.get());
    let shown = create_memo(move || {
        let current = current.get()?;
        let above = ancestors.map_or_else(Vec::new, |ancestors| ancestors.call(current.clone()));
        keys.with(|keys| {
            std::iter::once(current)
                .chain(above.into_iter().rev())
                .find(|key| keys.contains(key))
        })
    });
    let buried = create_selector(move || {
        shown
            .get()
            .filter(|key| current.with(|current| current.as_ref() != Some(key)))
    });
    let roving = Roving::new(keys, current, RovingOptions::default());
    let list = NodeRef::new();
    // The rows part among the siblings of a drop: the group its gap is in.
    let group = create_signal(Vec::new());
    let drops = root.drops.with(Vec::clone);
    let parting = (!drops.is_empty()).then(|| {
        Parting::new(
            create_memo(move || group.get()),
            None,
            Prop::Static(Direction::Vertical),
        )
    });
    let over = parting.map(|parting| {
        DropRows {
            list,
            keys,
            parting,
            along: Direction::Vertical,
            ends: Func::new(move |keys: Vec<K>| ends(item, &keys)),
            gap: Func::new(move |drop| {
                let (siblings, before) = keys.with(|keys| gap_before(item, keys, &drop))?;
                group.set(siblings);
                Some(before)
            }),
            label: Func::new(move |key| item.call(key).label),
        }
        .take(drops)
    });
    let landing = create_selector(move || match over.and_then(|over| over.get()) {
        Some(RowDrop::Into(row)) => Some(row),
        _ => None,
    });
    root.arrange(Arrangement {
        list,
        roving,
        shown,
        buried,
        landing,
        parting,
        key_press: Func::new(move |(key, press): (K, KeyPress)| {
            key_press(item, roving, on_expand, &key, press)
        }),
        on_expand: Some(on_expand),
    });
    component_accessibility(Node::new(Role::Tree));
    let built = face.call(CollectionEntriesHandle {
        keys,
        entries: parting.map(|parting| parting.rows),
    });
    list.fill(built);
    built
}

pub struct CollectionTreeToggleHandle {
    pub button: ButtonHandle,
    pub expanded: Memo<bool>,
}

/// A button expanding and collapsing the [`CollectionEntry`](super::CollectionEntry) it is placed
/// in, while that has rows beneath it.
#[component]
pub fn CollectionTreeToggle(
    #[prop(default = String::new())] button_test_id: String,
    #[prop(children)] face: RenderFn<CollectionTreeToggleHandle, NodeId>,
) -> DynamicSegment<ListItem> {
    let CollectionEntryRoot { item, toggle, .. } = CollectionEntryRoot::of("CollectionTreeToggle");
    let expanded = create_memo(move || item.get().expanded);
    view! {
        <Show value={move || item.get().expandable}>|| {
            let button_test_id = button_test_id.clone();
            view! {
                <Button
                    @test_id={button_test_id}
                    label={move || match expanded.get() {
                        true => "Collapse".to_owned(),
                        false => "Expand".to_owned(),
                    }}
                    tab_stop=false
                    press_focus=false
                    expanded={expanded}
                    on_click={toggle}
                    face={move |button: ButtonHandle| face.call(CollectionTreeToggleHandle {
                        button,
                        expanded,
                    })}
                />
            }
        }</Show>
    }
}

fn key_press<K>(
    item: Func<K, CollectionItem>,
    roving: Roving<K>,
    on_expand: Callback<(K, bool)>,
    key: &K,
    press: KeyPress,
) -> bool
where
    K: Clone + Eq + Hash + 'static,
{
    if press.modifiers.ctrl || press.modifiers.alt {
        return false;
    }
    let keys = roving.keys().get_untracked();
    let Some(index) = keys.iter().position(|candidate| candidate == key) else {
        return false;
    };
    let read = |key: &K| untrack(|| item.call(key.clone()));
    let CollectionItem {
        depth,
        expandable,
        expanded,
        ..
    } = read(key);
    let expand = |open: bool| {
        if press.pressed {
            on_expand.call((key.clone(), open));
        }
        true
    };
    let moved = match press.key {
        Key::ArrowRight if expandable && !expanded => return expand(true),
        Key::ArrowRight if expanded => (index + 1).min(keys.len() - 1),
        Key::ArrowRight => return true,
        Key::ArrowLeft if expandable && expanded => return expand(false),
        Key::ArrowLeft => {
            let above = keys[..index]
                .iter()
                .rposition(|key| read(key).depth < depth);
            match above {
                Some(parent) => parent,
                None => return true,
            }
        }
        _ => return roving.navigate(key, &press, Navigation::new(RovingLayout::Column)),
    };
    if press.pressed {
        roving.focus(Some(keys[moved].clone()));
    }
    true
}

/// Each row's parent, by its place among `keys`.
fn parents<K: Clone + 'static>(item: Func<K, CollectionItem>, keys: &[K]) -> Vec<Option<usize>> {
    let mut open: Vec<(usize, usize)> = Vec::new();
    keys.iter()
        .enumerate()
        .map(|(index, key)| {
            let depth = item.call(key.clone()).depth;
            while open.last().is_some_and(|(_, above)| *above >= depth) {
                open.pop();
            }
            let parent = open.last().map(|(at, _)| *at);
            open.push((index, depth));
            parent
        })
        .collect()
}

/// The places at each row's start and end: after the sibling before it, and after it, or first
/// among its children while they are shown.
fn ends<K: Clone + 'static>(
    item: Func<K, CollectionItem>,
    keys: &[K],
) -> Vec<(RowDrop<K>, RowDrop<K>)> {
    let parents = parents(item, keys);
    let named = |at: Option<usize>| at.map(|at| keys[at].clone());
    let mut latest = HashMap::<Option<usize>, usize>::default();
    parents
        .iter()
        .enumerate()
        .map(|(row, parent)| {
            let start = RowDrop::Among {
                parent: named(*parent),
                after: named(latest.insert(*parent, row)),
            };
            let end = match parents.get(row + 1) == Some(&Some(row)) {
                true => RowDrop::Among {
                    parent: named(Some(row)),
                    after: None,
                },
                false => RowDrop::Among {
                    parent: named(*parent),
                    after: named(Some(row)),
                },
            };
            (start, end)
        })
        .collect()
}

/// The siblings `drop` is among, and the one it is before.
fn gap_before<K: Clone + PartialEq + 'static>(
    item: Func<K, CollectionItem>,
    keys: &[K],
    drop: &RowDrop<K>,
) -> Option<(Vec<K>, Option<K>)> {
    let RowDrop::Among { parent, after } = drop else {
        return None;
    };
    let parents = parents(item, keys);
    let parent = match parent {
        Some(parent) => Some(keys.iter().position(|key| key == parent)?),
        None => None,
    };
    let group: Vec<K> = (0..keys.len())
        .filter(|at| parents[*at] == parent)
        .map(|at| keys[at].clone())
        .collect();
    let next = match after {
        None => 0,
        Some(after) => group.iter().position(|key| key == after)? + 1,
    };
    let before = group.get(next).cloned();
    Some((group, before))
}
