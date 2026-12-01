//! `Roving<K>`: what a keyed composite of focusable items shares, the tree's rows and the tile
//! grid's tiles (plans/controls_not_built_on_button.md, step 2, builds `CompositeItem` on it):
//! one Tab stop at the focused item (the selected one, else the first), the focus kept on an
//! item when the one holding it is taken away, typing to jump, each item's node, its menu, and
//! the collection's paste listener that pastes into the focused item's key.

use be_lib_stable_hash::HashMap;
use std::cell::RefCell;
use std::hash::Hash;

use crate::context_menu::ContextMenu;
use crate::menu::MenuItem;
use crate::menu_popup::MenuStyle;
use crate::tree::{TreeMenu, TreeMenus};
use crate::typeahead::Typeahead;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::ClipItem;

/// The roving focus of a keyed composite.
pub(crate) struct Roving<K: 'static> {
    keys: Memo<Vec<K>>,
    /// The item that has the keyboard, or that it was sent to.
    pub(crate) focus: Signal<Option<K>>,
    /// Whether each item has the focus (`Interactive`'s `focused`).
    pub(crate) focused: Selector<Option<K>>,
    /// Which item is the Tab stop.
    pub(crate) tab_stops: Selector<Option<K>>,
    /// Where the focused item was among `keys`, for an item taken away to hand the focus to
    /// the one now in its place.
    at: StoredCell<usize>,
    typeahead: Stored<RefCell<Typeahead>>,
    nodes: Stored<RefCell<HashMap<K, NodeRef>>>,
}

impl<K> Clone for Roving<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for Roving<K> {}

/// One item's menu, as its collection's `menu` gives it.
#[derive(Clone)]
pub struct TreeRowMenu {
    pub(crate) items: Run<MenuItem>,
    pub(crate) style: MenuStyle,
}

impl<K: Clone + Eq + Hash + 'static> Roving<K> {
    pub(crate) fn new(keys: Memo<Vec<K>>, selected: Memo<Option<K>>) -> Self {
        let focus = create_signal(None::<K>);
        let tab_stop = create_memo(move || {
            let keys = keys.get();
            let present = |key: Option<K>| key.filter(|key| keys.contains(key));
            present(focus.get())
                .or_else(|| present(selected.get()))
                .or_else(|| keys.first().cloned())
        });
        let keyed = Self {
            keys,
            focus,
            focused: create_selector(move || focus.get()),
            tab_stops: create_selector(move || tab_stop.get()),
            at: StoredCell::new(0),
            typeahead: store(RefCell::default()),
            nodes: store(RefCell::default()),
        };
        create_effect(move || {
            if focus.with(Option::is_none) {
                keyed.typeahead.value().borrow_mut().clear();
            }
        });
        keyed
    }

    /// Hears an item's node take or lose the focus. One that loses it because it was taken
    /// away hands it to the item now in its place (or the last), as a list a row is deleted
    /// from keeps the keyboard.
    pub(crate) fn track(&self, key: &K, has_focus: bool) {
        let keys = self.keys.get_untracked();
        if has_focus {
            self.focus.set(Some(key.clone()));
            if let Some(at) = keys.iter().position(|held| held == key) {
                self.at.set(at);
            }
            return;
        }
        if self.focus.get_untracked().as_ref() != Some(key) {
            return;
        }
        let taken = !keys.contains(key);
        let next = taken
            .then(|| {
                keys.get(self.at.get().min(keys.len().saturating_sub(1)))
                    .cloned()
            })
            .flatten();
        self.focus.set(next);
    }

    /// Jumps to the next item whose label starts with what was typed (`Typeahead`).
    pub(crate) fn typeahead(&self, key: &K, text: &str, label: impl Fn(&K) -> String) {
        let keys = self.keys.get_untracked();
        let Some(index) = keys.iter().position(|candidate| candidate == key) else {
            return;
        };
        let matched = self
            .typeahead
            .value()
            .borrow_mut()
            .matched(text, index, keys.len(), |at| untrack(|| label(&keys[at])));
        if let Some(matched) = matched {
            self.focus.set(Some(keys[matched].clone()));
        }
    }

    /// Takes pastes on `at` in the formats `pastes` names for the focused item, which
    /// `on_paste` hears with its key: one listener for the collection, which the paste reaches
    /// along the focus path.
    pub(crate) fn listen_pastes(
        &self,
        at: NodeRef,
        pastes: Option<Func<K, Vec<String>>>,
        on_paste: Callback<(K, ClipItem)>,
    ) {
        let Some(pastes) = pastes else {
            return;
        };
        let focus = self.focus;
        let formats =
            create_memo(move || focus.get().map(|key| pastes.call(key)).unwrap_or_default());
        beui_view::reactive::on_paste(at, formats, move |pasted: ClipItem| {
            if let Some(key) = focus.get_untracked() {
                on_paste.call((key, pasted));
            }
        });
    }

    /// Keeps `node` as the item `key`'s while the current scope lives.
    pub(crate) fn hold_node(&self, key: K, node: NodeRef) {
        let nodes = self.nodes;
        nodes.value().borrow_mut().insert(key.clone(), node);
        on_cleanup(move || {
            nodes.try_with(|nodes| {
                let mut nodes = nodes.borrow_mut();
                // A rebuilt item may hold its key by now.
                if nodes.get(&key) == Some(&node) {
                    nodes.remove(&key);
                }
            });
        });
    }

    pub(crate) fn node_of(&self, key: &K) -> Option<NodeId> {
        self.nodes
            .with(|nodes| nodes.borrow().get(key).and_then(NodeRef::try_get))
    }
}

/// Item `key`'s menu, from its collection's `menu`.
pub(crate) fn menu_of<K: Clone + 'static>(
    menus: Option<TreeMenus<K>>,
    key: &K,
) -> Option<TreeRowMenu> {
    let menus = menus?;
    let TreeMenu { items } = menus.menu.call(key.clone())?;
    Some(TreeRowMenu {
        items: items.into_run(),
        style: menus.style,
    })
}

/// `face` with `menu` as its context menu, if it has one.
#[component]
pub(crate) fn WithMenu(face: NodeId, menu: Option<TreeRowMenu>) -> NodeId {
    match menu {
        None => face,
        Some(TreeRowMenu { items, style }) => view! {
            <ContextMenu items={Children::from(items)} menu=style>{face}</ContextMenu>
        },
    }
}
