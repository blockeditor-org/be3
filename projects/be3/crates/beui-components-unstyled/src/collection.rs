//! Items a person picks from, each addressed by its key: what does not depend on how they are
//! laid out. A [`Collection`] holds the selection, renaming, menus, pastes, dragging and opening;
//! an arrangement placed in it ([`CollectionTree`]) holds the keys, their layout and the arrow
//! keys, and a [`CollectionEntry`] is one item.

use std::hash::Hash;

use be_lib_stable_hash::HashSet;

use crate::roving::{ItemMenus, Roving};
use crate::row_drops::{RowDrag, RowDrops};
use beui_view::reactive::*;
use beui_view::types::KeyPress;

mod entry;
mod reveal;
mod tree;

pub use entry::{
    CollectionEntry, CollectionEntryArea, CollectionEntryHandle, CollectionEntryMenuButton,
    CollectionEntryRename,
};
pub use reveal::{CollectionReveal, CollectionRevealHandle};
pub use tree::{CollectionTree, CollectionTreeToggle, CollectionTreeToggleHandle};

/// What an item says of itself: its name, which typing jumps by, a description, and, in a tree,
/// how deep it is and whether it has rows beneath it to show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CollectionItem {
    pub label: String,
    pub description: String,
    pub depth: usize,
    pub expandable: bool,
    pub expanded: bool,
}

/// What an arrangement gives its face, which lays its entries out in a base `List`: a `ForEach`
/// over `keys` with `entries` as its `handle`, each a [`CollectionEntry`].
pub struct CollectionEntriesHandle<K: 'static> {
    pub keys: Memo<Vec<K>>,
    pub entries: Option<ForEachRef<K, NodeId>>,
}

pub(crate) struct CollectionRoot<K: 'static> {
    item: Func<K, CollectionItem>,
    current: Memo<Option<K>>,
    selected: Signal<HashSet<K>>,
    editing: Selector<Option<K>>,
    menu: Option<ItemMenus<K>>,
    drag: Option<RowDrag<K>>,
    drops: Stored<Vec<RowDrops<K>>>,
    pastes: Option<Func<K, Vec<String>>>,
    on_paste: Callback<(K, ClipItem)>,
    on_open: Callback<(K, u32)>,
    on_edit: Callback<K>,
    on_rename: Callback<(K, String)>,
    on_cancel_edit: Callback<K>,
    arranged: Signal<Option<Arrangement<K>>>,
}

impl<K> Clone for CollectionRoot<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for CollectionRoot<K> {}

/// What the arrangement shown gives the root and its entries.
struct Arrangement<K: 'static> {
    list: NodeRef,
    roving: Roving<K>,
    /// The entry that stands for the current item: its own, or the nearest shown above it.
    shown: Memo<Option<K>>,
    /// That entry, while it is not the current item's own.
    buried: Selector<Option<K>>,
    /// The entry what is carried would be put into.
    landing: Selector<Option<K>>,
    parting: Option<crate::parting::Parting<K>>,
    key_press: Func<(K, KeyPress), bool>,
    /// Expands and collapses entries, in a tree.
    on_expand: Option<Callback<(K, bool)>>,
}

impl<K> Clone for Arrangement<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for Arrangement<K> {}

impl<K> PartialEq for Arrangement<K> {
    fn eq(&self, other: &Self) -> bool {
        self.list == other.list
    }
}

impl<K: Clone + Eq + Hash + 'static> CollectionRoot<K> {
    fn of(part: &str) -> Self {
        use_context::<Self>().unwrap_or_else(|| panic!("a `{part}` is placed in a `Collection`"))
    }

    /// Makes `arrangement` the one shown while the current scope lives.
    fn arrange(self, arrangement: Arrangement<K>) {
        let arranged = self.arranged;
        arranged.set(Some(arrangement));
        arrangement
            .roving
            .listen_pastes(arrangement.list, self.pastes, self.on_paste);
        on_cleanup(move || {
            // Another may have taken its place by now.
            if arranged.is_alive() && arranged.get_untracked() == Some(arrangement) {
                arranged.set(None);
            }
        });
    }

    fn focus(self, key: K) {
        if let Some(arrangement) = self.arranged.get_untracked() {
            arrangement.roving.focus(Some(key));
        }
    }

    /// What a plain click, Space and Enter do.
    fn choose(self, key: &K, clicks: u32) {
        self.focus(key.clone());
        self.selected.set(HashSet::from_iter([key.clone()]));
        self.on_open.call((key.clone(), clicks));
    }
}

/// Items addressed by their keys: the caller places an arrangement of them, a
/// [`CollectionTree`], with a [`CollectionEntry`] for each, and may place a [`CollectionReveal`]
/// after it.
///
/// It selects one way. A plain click, Space and Enter select an item and open it (`on_open`, with
/// how many clicks that was: two for a double click and for Enter, which mean the same). The
/// arrow keys, Home, End and typing move the focus alone. `current` is the item that is open, which is what is selected whenever it
/// changes.
///
/// F2 reports `on_edit`, and the item `editing` names has its name edited, in the
/// [`CollectionEntryRename`] its face places. The collection takes the clipboard formats `pastes`
/// names for the focused item and reports a paste as `on_paste` with its key. Given `drag`, a
/// press that travels a few pixels lifts what it gives for the item, a carry on the drag board,
/// and drops its click. What `drops` names lands into an item from its middle, or among the
/// items, which part for it.
#[component]
pub fn Collection<K>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<CollectionApi<K>>,
    item: Func<K, CollectionItem>,
    #[prop(default = None)] current: Prop<Option<K>>,
    #[prop(default = None)] editing: Prop<Option<K>>,
    menu: Option<ItemMenus<K>>,
    drag: Option<RowDrag<K>>,
    #[prop(default = Vec::new())] drops: Vec<RowDrops<K>>,
    pastes: Option<Func<K, Vec<String>>>,
    on_paste: Callback<(K, ClipItem)>,
    on_open: Callback<(K, u32)>,
    on_edit: Callback<K>,
    on_rename: Callback<(K, String)>,
    on_cancel_edit: Callback<K>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let current = create_memo(move || current.get());
    let selected = create_signal(HashSet::from_iter(current.get_untracked()));
    create_effect(move || selected.set(HashSet::from_iter(current.get())));
    let root = CollectionRoot {
        item,
        current,
        selected,
        editing: create_selector(move || editing.get()),
        menu,
        drag,
        drops: store(drops),
        pastes,
        on_paste,
        on_open,
        on_edit,
        on_rename,
        on_cancel_edit,
        arranged: create_signal(None),
    };
    api.fill(CollectionApi(root));
    provide_context(root);
    content.call()
}

pub struct CollectionApi<K: 'static>(CollectionRoot<K>);

impl<K> Clone for CollectionApi<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for CollectionApi<K> {}

impl<K: Clone + Eq + Hash + 'static> CollectionApi<K> {
    /// The node of the entry of `key`, while the arrangement shows it.
    pub fn entry_node(&self, key: &K) -> Option<NodeId> {
        self.0.arranged.get_untracked()?.roving.node_of(key)
    }

    pub fn focused(&self) -> Option<K> {
        self.0.arranged.get_untracked()?.roving.focused()
    }

    /// Moves the keyboard focus to the entry of `key`, so a menu can aim a paste at it.
    pub fn focus(&self, key: K) {
        self.0.focus(key);
    }

    /// The node the entries are laid out in, while an arrangement is shown.
    pub fn node(&self) -> Option<NodeId> {
        self.0.arranged.get_untracked()?.list.try_get()
    }
}
