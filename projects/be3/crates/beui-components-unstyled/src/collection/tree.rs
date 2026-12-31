use std::hash::Hash;

use be_lib_stable_hash::HashMap;

use super::entry::CollectionEntryRoot;
use super::{CollectionEntriesHandle, CollectionItem, CollectionRoot, Layout, RowDrop};
use crate::button::{Button, ButtonHandle};
use crate::roving::{Navigation, Roving, RovingLayout};
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Direction, Key, KeyPress};

/// The [`Collection`](super::Collection) it is placed in as a tree: `keys` are the rows shown,
/// down the tree, each below the rows it is beneath, of which `depth` says how many there are.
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
    #[prop(default = Func::new(|_| 0))] depth: Func<K, usize>,
    ancestors: Option<Func<K, Vec<K>>>,
    on_expand: Callback<(K, bool)>,
    #[prop(children)] face: Render<CollectionEntriesHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let root = CollectionRoot::<K>::of("CollectionTree");
    let CollectionRoot { item, current, .. } = root;
    let keys = keys.memo();
    let shown = create_memo(move || {
        let current = current.get()?;
        let above = ancestors.map_or_else(Vec::new, |ancestors| ancestors.call(current.clone()));
        keys.with(|keys| {
            std::iter::once(current)
                .chain(above.into_iter().rev())
                .find(|key| keys.contains(key))
        })
    });
    let roving = root.roving(keys);
    // The rows part among the siblings of a drop: the group its gap is in.
    let group = create_signal(Vec::new());
    root.arrange(
        Layout {
            roving,
            along: create_memo(|| Direction::Vertical),
            wraps: false,
            parts: create_memo(move || group.get()),
            ends: Func::new(move |keys: Vec<K>| ends(depth, &keys)),
            gap: Func::new(move |drop| {
                let (siblings, before) = keys.with(|keys| gap_before(depth, keys, &drop))?;
                group.set(siblings);
                Some(before)
            }),
            last: Func::new(move |keys: Vec<K>| {
                let top = keys.iter().rev();
                let mut top = top.filter(|key| depth.call((*key).clone()) == 0);
                RowDrop::Among {
                    parent: None,
                    after: top.next().cloned(),
                }
            }),
            shown,
            key_press: Func::new(move |(key, press): (K, KeyPress)| {
                key_press(item, depth, roving, on_expand, &key, press)
            }),
            depth: Some(depth),
            on_expand: Some(on_expand),
        },
        face,
    )
}

pub struct CollectionTreeToggleHandle {
    pub button: ButtonHandle,
    pub expanded: Memo<bool>,
}

/// A button expanding and collapsing the [`CollectionEntry`](super::CollectionEntry) it is placed
/// in, while that has rows beneath it.
#[component]
pub fn CollectionTreeToggle(
    #[prop(default = String::new())] button_test_id: Prop<String>,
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
    depth: Func<K, usize>,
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
    let CollectionItem {
        expandable,
        expanded,
        ..
    } = untrack(|| item.call(key.clone()));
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
            let depth_of = |key: &K| untrack(|| depth.call(key.clone()));
            let own = depth_of(key);
            let above = keys[..index].iter().rposition(|key| depth_of(key) < own);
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
fn parents<K: Clone + 'static>(depth: Func<K, usize>, keys: &[K]) -> Vec<Option<usize>> {
    let mut open: Vec<(usize, usize)> = Vec::new();
    keys.iter()
        .enumerate()
        .map(|(index, key)| {
            let depth = depth.call(key.clone());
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
fn ends<K: Clone + 'static>(depth: Func<K, usize>, keys: &[K]) -> Vec<(RowDrop<K>, RowDrop<K>)> {
    let parents = parents(depth, keys);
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

/// The rows that part for `drop`, its siblings, and the one it is before. A place past them all is
/// past what the last of them holds too, whose last row parts with them.
fn gap_before<K: Clone + PartialEq + 'static>(
    depth: Func<K, usize>,
    keys: &[K],
    drop: &RowDrop<K>,
) -> Option<(Vec<K>, Option<K>)> {
    let RowDrop::Among { parent, after } = drop else {
        return None;
    };
    let parents = parents(depth, keys);
    let parent = match parent {
        Some(parent) => Some(keys.iter().position(|key| key == parent)?),
        None => None,
    };
    let siblings: Vec<usize> = (0..keys.len())
        .filter(|at| parents[*at] == parent)
        .collect();
    let mut group: Vec<K> = siblings.iter().map(|at| keys[*at].clone()).collect();
    let next = match after {
        None => 0,
        Some(after) => group.iter().position(|key| key == after)? + 1,
    };
    let before = group.get(next).cloned();
    if before.is_none()
        && let Some(last) = siblings.last()
    {
        let within = |at: &usize| parents[*at].is_some_and(|parent| parent >= *last);
        let held = (last + 1..keys.len()).take_while(within).last();
        group.extend(held.map(|at| keys[at].clone()));
    }
    Some((group, before))
}
