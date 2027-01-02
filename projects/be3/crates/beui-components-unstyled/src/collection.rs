//! Items a person picks from, each addressed by its key: what does not depend on how they are
//! laid out. A [`Collection`] holds the selection, renaming, menus, pastes, dragging and opening;
//! an arrangement placed in it ([`CollectionTree`], [`CollectionGrid`], [`CollectionList`]) holds
//! the keys, their layout and the arrow keys, and a [`CollectionEntry`] is one item.

use std::hash::Hash;

use accesskit::{Node, Role};
use be_lib_stable_hash::HashSet;

use crate::parting::Parting;
use crate::roving::{ItemMenus, Roving, RovingOptions};
use beui_view::drag::Carry;
use beui_view::reactive::*;
use beui_view::reactive::{KeyAt, KeyReveal};
use beui_view::types::{Direction, Key, KeyPhase, KeyPress, Modifiers, Pos2, Rect, Vec2};

mod drops;
mod entry;
mod flat;
mod grid;
mod list;
mod reveal;
mod selection;
mod tree;

use drops::DropRows;
pub use drops::{RowDrag, RowDrop, RowDrops, RowPlaces};
pub use entry::{
    CollectionEntry, CollectionEntryArea, CollectionEntryHandle, CollectionEntryMenuButton,
    CollectionEntryRename, CollectionRenameHandle,
};
pub use grid::CollectionGrid;
pub use list::CollectionList;
pub use reveal::{CollectionReveal, CollectionRevealHandle};
use selection::SelectionRoot;
pub use selection::{
    CollectionSelection, CollectionSelectionHandle, CollectionSelectionMenuButton,
};
pub use tree::{CollectionTree, CollectionTreeToggle, CollectionTreeToggleHandle};

/// What an item says of itself: its name, which typing jumps by, a description, whether it is
/// `disabled`, which presses and the keyboard pass by, whether it is a `heading` over others or a
/// line in place of them, which is never one of several selected, and, in a tree, whether it has rows
/// beneath it to show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CollectionItem {
    pub label: String,
    pub description: String,
    pub disabled: bool,
    pub heading: bool,
    pub expandable: bool,
    pub expanded: bool,
}

/// What an arrangement gives its face, which lays its entries out in a base `List` with a `ForEach`,
/// or in a `VirtualList`, over `keys` with `entries` as its `handle`, each a [`CollectionEntry`].
pub struct CollectionEntriesHandle<K: 'static> {
    pub keys: Memo<Vec<K>>,
    pub entries: ForEachRef<K, NodeId>,
    /// Put this on the `VirtualList` that shows them, if one does, as its `node_ref`.
    pub virtual_list: NodeRef,
    /// While there are no entries to part for what is carried here, how long it is, for the face to
    /// hold that much open.
    pub room: Memo<Option<f32>>,
}

/// An item asked to be opened.
#[derive(Clone, Debug, PartialEq)]
pub struct CollectionOpen<K> {
    pub key: K,
    /// Which click of a run on the item asked: two for a double click, whose first asked too. None
    /// for Enter, which goes as far as a double click.
    pub clicks: u32,
    /// Whether it is to open beside what is shown (a middle click, Ctrl+Enter) rather than in its
    /// place.
    pub beside: bool,
}

/// What was last selected: from the entry chosen up to the one Shift reached.
#[derive(Clone, PartialEq)]
struct Range<K> {
    from: K,
    to: K,
}

pub(crate) struct CollectionRoot<K: 'static> {
    label: Memo<String>,
    item: Func<K, CollectionItem>,
    current: Memo<Option<K>>,
    selected: Memo<HashSet<K>>,
    /// Asks for the items of these keys to be what is selected.
    selects: Callback<HashSet<K>>,
    /// `selected` and `current`, for each entry to hear of itself alone.
    chosen: Selector<K, HashSet<K>>,
    opened: Selector<Option<K>>,
    editing: Selector<Option<K>>,
    menu: Option<ItemMenus<K>>,
    drag: Option<RowDrag<K>>,
    /// Whether several are selected at once, as a caller holds what is.
    many: bool,
    /// Whether a click puts an item in what is selected or takes it out, since a finger was held on
    /// one: what a finger has for Ctrl.
    selecting: Signal<bool>,
    /// What is selected, the entries shown in their order and then the others.
    picked: Memo<Vec<K>>,
    /// The entries last selected from and up to.
    range: Signal<Option<Range<K>>>,
    drops: Stored<Vec<RowDrops<K>>>,
    pastes: Option<Func<K, Vec<String>>>,
    on_paste: Callback<(K, ClipItem)>,
    on_open: Callback<CollectionOpen<K>>,
    on_edit: Callback<K>,
    on_rename: Callback<(K, String)>,
    on_cancel_edit: Callback<K>,
    arranged: Signal<Option<Arrangement<K>>>,
    /// What the collection is built as, all of which takes what is carried.
    area: NodeRef,
}

impl<K> Clone for CollectionRoot<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for CollectionRoot<K> {}

/// What sets an arrangement apart from the others.
struct Layout<K: 'static> {
    roving: Roving<K>,
    /// The way an entry is split into the places beside it and the one into it: down a row,
    /// across a tile.
    along: Memo<Direction>,
    /// Whether the entries are tiles that wrap, not one after the other.
    wraps: bool,
    /// The entries that part for a drop among them.
    parts: Memo<Vec<K>>,
    /// The places at the start and end of each of the keys.
    ends: Func<Vec<K>, Vec<(RowDrop<K>, RowDrop<K>)>>,
    /// The entry a place among them is before, or none for a place into one.
    gap: Func<RowDrop<K>, Option<Option<K>>>,
    /// The last place among the keys that is beneath none of them.
    last: Func<Vec<K>, RowDrop<K>>,
    shown: Memo<Option<K>>,
    key_press: Func<(K, KeyPress), bool>,
    beneath: Option<Beneath<K>>,
}

/// What a tree's entries have beyond those of the others.
struct Beneath<K: 'static> {
    /// How many others an entry is beneath.
    depth: Func<K, usize>,
    /// Expands and collapses entries.
    on_expand: Callback<(K, bool)>,
}

impl<K> Clone for Beneath<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for Beneath<K> {}

/// What the arrangement shown gives the root and its entries.
struct Arrangement<K: 'static> {
    along: Memo<Direction>,
    /// Across the way the entries scroll.
    across: Memo<Direction>,
    list: NodeRef,
    /// The `VirtualList` that shows the entries, if one does.
    virtual_list: NodeRef,
    rows: ForEachRef<K, NodeId>,
    roving: Roving<K>,
    /// The entry that stands for the current item: its own, or the nearest shown above it.
    shown: Memo<Option<K>>,
    /// That entry, while it is not the current item's own.
    buried: Selector<Option<K>>,
    /// The entry what is carried would be put into.
    landing: Selector<Option<K>>,
    /// The place here of what is carried; none for an arrangement that takes nothing.
    over: Option<Memo<Option<RowDrop<K>>>>,
    parting: Option<Parting<K>>,
    key_press: Func<(K, KeyPress), bool>,
    beneath: Option<Beneath<K>>,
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

    /// Shows the entries as `layout` lays them out, while the current scope lives: the drop site
    /// they are, and the list `face` builds of them.
    fn arrange(
        self,
        layout: Layout<K>,
        face: Render<CollectionEntriesHandle<K>, NodeId>,
    ) -> NodeId {
        let Self {
            item,
            current,
            arranged,
            ..
        } = self;
        let Layout {
            roving,
            along,
            wraps,
            parts,
            ends,
            gap,
            last,
            shown,
            key_press,
            beneath,
        } = layout;
        let (list, virtual_list) = (NodeRef::new(), NodeRef::new());
        let drops = self.drops.with(Vec::clone);
        let parting = (!drops.is_empty()).then(|| Parting::new(parts, None, along.into_prop()));
        let rows = parting.map_or_else(ForEachRef::new, |parting| parting.rows);
        let over = parting.map(|parting| {
            DropRows {
                area: self.area,
                list,
                keys: roving.keys(),
                parting,
                along,
                wraps,
                ends,
                gap,
                last,
                label: Func::new(move |key| item.call(key).label),
            }
            .take(drops)
        });
        let arrangement = Arrangement {
            along,
            across: create_memo(move || match wraps {
                true => Direction::Horizontal,
                false => along.get().across(),
            }),
            list,
            virtual_list,
            rows,
            roving,
            shown,
            buried: create_selector(move || {
                shown
                    .get()
                    .filter(|key| current.with(|current| current.as_ref() != Some(key)))
            }),
            landing: create_selector(move || match over.and_then(|over| over.get()) {
                Some(RowDrop::Into(key)) => Some(key),
                _ => None,
            }),
            over,
            parting,
            key_press,
            beneath,
        };
        arranged.set(Some(arrangement));
        on_cleanup(move || {
            // Another may have taken its place by now.
            if arranged.is_alive() && arranged.get_untracked() == Some(arrangement) {
                arranged.set(None);
            }
        });
        roving.listen_pastes(list, self.pastes, self.on_paste);
        let role = match beneath {
            Some(_) => Role::Tree,
            None => Role::ListBox,
        };
        component_accessibility(create_memo(move || {
            let mut node = Node::new(role);
            let label = self.label.get();
            if !label.is_empty() {
                node.set_label(label);
            }
            if self.many {
                node.set_multiselectable();
            }
            node
        }));
        let built = face.call(CollectionEntriesHandle {
            keys: roving.keys(),
            entries: rows,
            virtual_list,
            room: create_memo(move || {
                let gap = parting?.gap.get()?;
                roving.keys().with(Vec::is_empty).then_some(gap.size)
            }),
        });
        list.fill(built);
        // The focus sent to an entry a `VirtualList` has not built scrolls there, which builds it.
        create_effect(move || {
            if let Some(key) = roving.focused()
                && untrack(|| arrangement.entry(&key)).is_none()
            {
                arrangement.reveal(&key);
            }
        });
        built
    }

    /// The focus of `keys`, one at a time, past those disabled.
    fn roving(self, keys: Memo<Vec<K>>) -> Roving<K> {
        let options = RovingOptions {
            disabled: Some(Func::new(move |key| self.item.call(key).disabled)),
            ..RovingOptions::default()
        };
        Roving::new(keys, self.tab_stop(keys), options)
    }

    /// Which of `keys` the Tab key comes to: a selected one, else the current item.
    fn tab_stop(self, keys: Memo<Vec<K>>) -> Memo<Option<K>> {
        create_memo(move || {
            let current = self.current.get();
            self.selected.with(|selected| {
                keys.with(|keys| {
                    keys.iter()
                        .find(|key| {
                            selected.contains(key) && !self.item.call((*key).clone()).disabled
                        })
                        .or_else(|| keys.iter().find(|key| Some(*key) == current.as_ref()))
                        .cloned()
                })
            })
        })
    }

    fn focus(self, key: K) {
        if let Some(arrangement) = self.arranged.get_untracked() {
            arrangement.roving.focus(Some(key));
        }
    }

    fn open(self, key: &K, clicks: u32, beside: bool) {
        self.on_open.call(CollectionOpen {
            key: key.clone(),
            clicks,
            beside,
        });
    }

    fn select(self, selected: HashSet<K>, from: &K, to: &K) {
        self.selects.call(selected);
        self.range.set(Some(Range {
            from: from.clone(),
            to: to.clone(),
        }));
    }

    fn select_only(self, key: &K) {
        self.select(HashSet::from_iter([key.clone()]), key, key);
    }

    /// What a plain click and Enter do.
    fn choose(self, key: &K, clicks: u32) {
        self.selecting.set(false);
        self.focus(key.clone());
        self.select_only(key);
        self.open(key, clicks, false);
    }

    /// What a click does with `held` down.
    fn click(self, key: &K, clicks: u32, held: Modifiers) {
        let adding = commanded(held);
        match self.many {
            false if adding => self.open(key, clicks, true),
            true if held.shift => {
                self.focus(key.clone());
                let from = self.range_from().map(|range| range.from);
                self.select_to(from.as_ref().unwrap_or(key), key, adding);
            }
            true if adding || self.selecting.get_untracked() => {
                self.focus(key.clone());
                self.toggle(key);
            }
            _ => self.choose(key, clicks),
        }
    }

    /// What a finger held still on the entry of `key` does: selects it, with what is selected where
    /// it is among that or where others were put in this way, for the taps that follow to put
    /// others in.
    fn hold(self, key: &K) {
        self.focus(key.clone());
        match (self.chosen.is_selected(key), self.selecting.get_untracked()) {
            (true, _) => self.range.set(Some(Range {
                from: key.clone(),
                to: key.clone(),
            })),
            (false, true) => self.toggle(key),
            (false, false) => self.select_only(key),
        }
        self.selecting.set(true);
    }

    /// The entries last selected from and up to, while the first of them is still selected.
    fn range_from(self) -> Option<Range<K>> {
        let range = self.range.get_untracked();
        range.filter(|range| self.chosen.is_selected(&range.from))
    }

    /// Has Shift select from the item that is open.
    fn start_from_current(self) {
        let current = self.current.get_untracked();
        self.range.set(current.map(|key| Range {
            from: key.clone(),
            to: key,
        }));
    }

    /// Whether the item of `key` can be one of several selected.
    fn joins(self, key: &K) -> bool {
        let item = untrack(|| self.item.call(key.clone()));
        !item.disabled && !item.heading
    }

    /// What is selected that others can be added to.
    fn picked_now(self) -> HashSet<K> {
        self.picked.with_untracked(|picked| {
            let joining = picked.iter().filter(|key| self.joins(key));
            joining.cloned().collect()
        })
    }

    /// Adds the item of `key` to what is selected, or takes it out.
    fn toggle(self, key: &K) {
        if !self.joins(key) {
            return;
        }
        let mut selected = self.picked_now();
        if selected.remove(key) {
            self.selects.call(selected);
            return;
        }
        selected.insert(key.clone());
        self.select(selected, key, key);
    }

    fn select_all(self) {
        if let Some(arrangement) = self.arranged.get_untracked() {
            let keys = arrangement.roving.keys().get_untracked();
            let joining = keys.into_iter().filter(|key| self.joins(key));
            self.selects.call(joining.collect());
        }
    }

    /// Selects the entries shown from `from` to `to`, with those selected already where `adding`.
    fn select_to(self, from: &K, to: &K, adding: bool) {
        let Some(arrangement) = self.arranged.get_untracked() else {
            return;
        };
        let keys = arrangement.roving.keys().get_untracked();
        let at = |key: &K| keys.iter().position(|shown| shown == key);
        let Some(end) = at(to) else {
            return;
        };
        // The entry selected from may be shown no more.
        let start = at(from).unwrap_or(end);
        let mut selected = match adding {
            true => self.picked_now(),
            false => HashSet::default(),
        };
        let between = keys[start.min(end)..=start.max(end)].iter();
        selected.extend(between.filter(|key| self.joins(key)).cloned());
        self.select(selected, &keys[start], to);
    }

    /// Selects as far as the keyboard moved the focus from `key`, with Shift held: on from what it
    /// was selecting up to `key`, or anew from there.
    fn select_as_moved(self, key: &K) {
        let focused = self
            .arranged
            .get_untracked()
            .and_then(|arrangement| arrangement.roving.focused());
        if let Some(to) = focused.filter(|to| to != key) {
            let range = self.range_from().filter(|range| range.to == *key);
            let from = range.map_or_else(|| key.clone(), |range| range.from);
            self.select_to(&from, &to, false);
        }
    }

    /// Lifts what a drag of the entry of `key` carries, which is what was being selected for: once
    /// it is dropped, that is over.
    fn lift(self, drag: RowDrag<K>, key: &K) -> Option<Carry> {
        let chosen = self.chosen.is_selected(key);
        let carry = drag.call(match chosen {
            true => self.picked.get_untracked(),
            false => vec![key.clone()],
        })?;
        if !self.many {
            return Some(carry);
        }
        if !chosen {
            self.select_only(key);
        }
        // The drop may have taken the collection away.
        Some(carry.on_dropped(move || {
            if self.selecting.is_alive() {
                self.selecting.set(false);
            }
        }))
    }
}

impl<K: Clone + Eq + Hash + 'static> Arrangement<K> {
    /// The node of the entry of `key`, while it is shown: a `VirtualList`, whose entries are all in
    /// `rows`, keeps rows that it no longer shows, to show others in.
    fn entry(&self, key: &K) -> Option<NodeId> {
        let shown = self.virtual_list.try_get().is_none() || !self.rows.nodes_of(key).is_empty();
        shown.then(|| self.roving.node_of(key)).flatten()
    }

    /// The entry of `key`, or the `VirtualList` that has not built it with about what part of it
    /// the entry is. Read tracked.
    fn part(&self, key: &K) -> Option<(NodeId, Rect)> {
        self.roving.keys().track();
        if let Some(entry) = self.entry(key) {
            return Some((entry, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))));
        }
        let list = self.virtual_list.try_get()?;
        let along = self.along.get();
        let length = along.main(measure(list).get()?.size());
        // Up to the row after it, or the end. A list not laid out with its keys yet is shorter.
        let start = list.row_offset(key).filter(|start| *start < length)?;
        let next = self.roving.keys().with(|keys| {
            let at = keys.iter().position(|shown| shown == key)?;
            keys.get(at + 1).cloned()
        });
        let end = next
            .and_then(|next| list.row_offset(&next))
            .unwrap_or(length);
        let (start, end) = (start / length, end / length);
        let part = match along {
            Direction::Vertical => Rect::from_min_max(Pos2::new(0.0, start), Pos2::new(1.0, end)),
            Direction::Horizontal => Rect::from_min_max(Pos2::new(start, 0.0), Pos2::new(end, 1.0)),
        };
        Some((list, part))
    }

    /// Where the entry of `key` is, or about where one that a `VirtualList` has not built is. Read
    /// tracked.
    fn rect(&self, key: &K) -> Option<Rect> {
        let (node, part) = self.part(key)?;
        let whole = follow_window_rect(node)?;
        let at = |at: Pos2| whole.min + Vec2::new(at.x * whole.width(), at.y * whole.height());
        Some(Rect::from_min_max(at(part.min), at(part.max)))
    }

    fn reveal(&self, key: &K) {
        self.bring(key, TreeNode::reveal, TreeNode::reveal_part);
    }

    fn keep_in_view(&self, key: &K) {
        self.bring(key, TreeNode::keep_in_view, TreeNode::keep_part_in_view);
    }

    /// Brings the entry of `key` into view, or about where one not built yet is.
    fn bring(&self, key: &K, whole: fn(&NodeId), part: fn(&NodeId, Rect)) {
        match untrack(|| self.entry(key)) {
            Some(entry) => whole(&entry),
            None => {
                if let Some((list, slot)) = untrack(|| self.part(key)) {
                    part(&list, slot);
                }
            }
        }
    }
}

/// `selected`, those among `keys` in their order and then the others.
fn in_order<K: Clone + Eq + Hash>(keys: &[K], selected: &HashSet<K>) -> Vec<K> {
    let mut ordered: Vec<K> = (keys.iter())
        .filter(|key| selected.contains(key))
        .cloned()
        .collect();
    if ordered.len() < selected.len() {
        let shown: HashSet<K> = ordered.iter().cloned().collect();
        ordered.extend(selected.difference(&shown).cloned());
    }
    ordered
}

/// Whether what is held asks for the other thing a click or Enter does: Ctrl, or Command.
fn commanded(held: Modifiers) -> bool {
    held.ctrl || held.logo
}

/// Items addressed by their keys: the caller places an arrangement of them, a [`CollectionTree`],
/// a [`CollectionGrid`] or a [`CollectionList`], with a [`CollectionEntry`] for each, and may
/// place a [`CollectionReveal`] after it. One arrangement may take another's place: what is selected and a
/// name being edited stay.
///
/// A plain click, Space and Enter select an item alone and open it (`on_open`). A middle click and
/// Ctrl+Enter open an item beside what is shown and select nothing. The arrow keys, Home, End and
/// typing move the focus alone. `current` is the item that is open, which one that selects a single
/// item selects whenever it changes.
///
/// One given `on_select` selects several. What is selected is the caller's, who gives it as
/// `selected` and is asked for another by `on_select`: items not shown may be among it, which stay so
/// as others are added, and are carried and counted along.
/// A click with Ctrl (Command) and Ctrl+Space add an item to what is selected or take
/// it out, a click with Shift selects from the item last chosen up to it, Shift with the keys that
/// move the focus selects as far as they move it, and Ctrl+A selects all: none of them opens
/// anything. A finger held still on an item selects it, and from then on a tap does what one with
/// Ctrl does, until a [`CollectionSelection`] its face places says it is done, nothing is
/// selected any more or it was dragged somewhere, which a held finger does as it moves. An item's menu
/// opened by a finger or a pen begins with an item that starts the same. In any other, a click with
/// Ctrl opens an item beside, as a middle click does, and Shift changes nothing.
///
/// F2 reports `on_edit`, and the item `editing` names has its name edited, in the
/// [`CollectionEntryRename`] its face places, and is brought into view for it. The collection takes the clipboard formats `pastes`
/// names for the focused item and reports a paste as `on_paste` with its key. Given `drag`, a
/// press that travels a few pixels lifts what it gives for the items carried, a carry on the drag
/// board, and drops its click: all that is selected where the item pressed is, else that item,
/// which is then what is selected where several can be. What `drops` names lands into an item from its middle, or among the
/// items, which part for it.
#[component]
pub fn Collection<K>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<CollectionApi<K>>,
    /// What a screen reader calls it.
    #[prop(default = String::new())]
    label: Prop<String>,
    item: Func<K, CollectionItem>,
    #[prop(default = None)] current: Prop<Option<K>>,
    #[prop(default = None)] editing: Prop<Option<K>>,
    menu: Option<ItemMenus<K>>,
    drag: Option<RowDrag<K>>,
    #[prop(default = Vec::new())] drops: Vec<RowDrops<K>>,
    pastes: Option<Func<K, Vec<String>>>,
    on_paste: Callback<(K, ClipItem)>,
    on_open: Callback<CollectionOpen<K>>,
    /// What is selected, for a collection that selects several.
    selected: Option<Memo<Vec<K>>>,
    /// Asks for these to be what is selected, the entries shown first, in their order.
    on_select: Callback<Vec<K>>,
    /// Whether a finger is selecting, which leaves what is selected as it is when it ends.
    #[prop(default = create_signal(false))]
    selecting: Signal<bool>,
    on_edit: Callback<K>,
    on_rename: Callback<(K, String)>,
    on_cancel_edit: Callback<K>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let current = current.memo();
    let editing = editing.memo();
    let many = !on_select.is_empty();
    let (selected, on_select) = match many {
        true => (
            selected.expect("a `Collection` given `on_select` is given what is `selected`"),
            on_select,
        ),
        // The one last chosen, or made current since.
        false => {
            let chosen = create_signal(Vec::from_iter(current.get_untracked()));
            create_effect(move || chosen.set(Vec::from_iter(current.get())));
            (create_memo(move || chosen.get()), Callback::from(chosen))
        }
    };
    let selected: Memo<HashSet<K>> =
        create_memo(move || selected.with(|selected| selected.iter().cloned().collect()));
    let range = create_signal(None);
    let arranged = create_signal(None::<Arrangement<K>>);
    let picked = create_memo(move || {
        let Some(arrangement) = arranged.get() else {
            return Vec::new();
        };
        let mut picked = (arrangement.roving.keys())
            .with(|keys| selected.with(|selected| in_order(keys, selected)));
        picked.retain(|key| !item.call(key.clone()).disabled);
        picked
    });
    let selects = Callback::new(move |selected: HashSet<K>| {
        let keys = arranged.get_untracked().map(|shown| shown.roving.keys());
        let keys = keys.map_or_else(Vec::new, |keys| keys.get_untracked());
        on_select.call(in_order(&keys, &selected));
    });
    let root = CollectionRoot {
        label: label.memo(),
        item,
        current,
        selected,
        selects,
        chosen: create_set_selector(move || selected.get()),
        opened: create_selector(move || current.get()),
        editing: create_selector(move || editing.get()),
        menu,
        drag,
        many,
        selecting,
        picked,
        range,
        drops: store(drops),
        pastes,
        on_paste,
        on_open,
        on_edit,
        on_rename,
        on_cancel_edit,
        arranged,
        area: NodeRef::new(),
    };
    create_effect(move || {
        // With none, as with several selected, Shift goes on from where it began.
        if current.with(Option::is_some) {
            untrack(|| root.start_from_current());
        }
    });
    if many {
        create_effect(move || {
            // Between two arrangements nothing is known to be selected.
            if picked.with(Vec::is_empty) && arranged.with(Option::is_some) {
                selecting.set(false);
            }
        });
        // The layer it is in hears Escape only where it may be closed.
        on_key(
            KeyAt::Node(root.area),
            KeyPhase::Bubble,
            KeyReveal::Focus,
            move |event| {
                let escaped = event
                    .press()
                    .is_some_and(|press| press.pressed && press.key == Key::Escape);
                let ends = escaped && selecting.get_untracked();
                if ends {
                    selecting.set(false);
                }
                ends
            },
        );
        provide_context(SelectionRoot::new(root));
    }
    api.fill(CollectionApi(root));
    let shown = CollectionApi(root);
    create_effect(move || {
        // Its field is built with its entry, which a `VirtualList` builds once it is in view.
        if let Some(edited) = editing.get() {
            shown.reveal(&edited);
        }
    });
    provide_context(root);
    let built = content.call();
    root.area.fill(built);
    built
}

pub struct CollectionApi<K: 'static>(CollectionRoot<K>);

impl<K> Clone for CollectionApi<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for CollectionApi<K> {}

impl<K: Clone + Eq + Hash + 'static> CollectionApi<K> {
    /// Brings the entry of `key` into view in the scrolls around it, one that a `VirtualList` has not
    /// built too. Does nothing while the arrangement does not show it.
    pub fn reveal(&self, key: &K) {
        if let Some(arranged) = self.0.arranged.get_untracked() {
            arranged.reveal(key);
        }
    }

    /// Keeps the entry of `key` in view as something else changes, such as the room there is: as
    /// `reveal`, but at once.
    pub fn keep_in_view(&self, key: &K) {
        if let Some(arranged) = self.0.arranged.get_untracked() {
            arranged.keep_in_view(key);
        }
    }

    /// The node of the entry of `key`, while the arrangement shows it.
    pub fn entry_node(&self, key: &K) -> Option<NodeId> {
        self.0.arranged.get_untracked()?.entry(key)
    }

    /// The place in the arrangement what is carried would be put in, read tracked.
    pub fn over(&self) -> Option<RowDrop<K>> {
        self.0.arranged.get()?.over?.get()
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
