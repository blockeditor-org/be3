//! `Roving<K>`: what a keyed composite of focusable items shares (a collection's rows or
//! tiles, a calendar's cells, a list box's options, tabs and radio buttons): one Tab stop at
//! the focused item (the selected one, else the first), the focus kept on an item when the one
//! holding it is taken away, items that are disabled skipped, the arrow keys that walk the
//! items, typing to jump, each item's node, its menu, and the collection's paste listener
//! that pastes into the focused item's key. `CompositeEntry` is one item.

use be_lib_stable_hash::{HashMap, HashSet};
use std::cell::RefCell;
use std::hash::Hash;

use accesskit::{AriaCurrent, Node, Role, Toggled};

use crate::anchored::PopupHandle;
use crate::context_menu::ContextMenu;
use crate::menu::MenuItem;
use crate::menu_popup::MenuPopup;
use crate::typeahead::Typeahead;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{ClipItem, CursorIcon, Key, KeyPress, PointerPress, Rect, Vec2};

/// The roving focus of a keyed composite, which each of its `CompositeEntry`s takes.
pub struct Roving<K: 'static> {
    keys: Memo<Vec<K>>,
    /// The item that has the keyboard, or that it was sent to.
    focus: Signal<Option<K>>,
    /// Whether each item has the focus (`Interactive`'s `focused`).
    focused: Selector<Option<K>>,
    /// Which item is the Tab stop.
    tab_stops: Selector<Option<K>>,
    /// Where the focused item is among `keys`, for an item taken away to hand the focus to
    /// the one now in its place.
    at: StoredCell<usize>,
    /// Where across the walk up and down that is at an item began, which a row it went through
    /// with nothing there does not change.
    column: Stored<RefCell<Option<(K, f32)>>>,
    typeahead: Stored<RefCell<Typeahead>>,
    nodes: Stored<RefCell<HashMap<K, NodeRef>>>,
    /// Notified as `nodes` changes: a row handed on is another item's.
    renoded: Trigger,
    disabled: Option<Func<K, bool>>,
    focus_disabled: bool,
    controlled: bool,
    hand_off: bool,
    active_descendant: bool,
    follow: Callback<K>,
    /// The window's size, a page where no scroll is around the items.
    window: Memo<Vec2>,
}

impl<K> Clone for Roving<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for Roving<K> {}

/// What a `Roving` does beyond moving the focus.
pub struct RovingOptions<K: 'static> {
    /// Whether an item is disabled: never the Tab stop, and skipped by the arrow keys and
    /// typing. Its `CompositeEntry` reads as disabled and ignores presses.
    pub disabled: Option<Func<K, bool>>,
    /// Whether a disabled item still takes the focus, as a menu's does: the Tab stop, the
    /// arrows and the hand-off reach it, though it still ignores presses and typing skips it.
    pub focus_disabled: bool,
    /// Who writes the focus.
    pub focus: RovingFocus<K>,
    /// Whether the focused item taken away hands the focus to the enabled item now in its place
    /// (on by default), as a list a row is deleted from keeps the keyboard. Off for tabs, which
    /// carry the keyboard with them to another bar: the focus is then left to wherever the
    /// keyboard goes. It governs an item losing the keyboard, whoever writes the focus;
    /// ignored under `RovingFocus::ActiveDescendant`, whose items never hold the keyboard.
    pub hand_off: bool,
    /// Told the item the arrow keys or typing moved the focus to, for a composite whose
    /// selection follows the focus (tabs, a radio group). Ignored under
    /// `RovingFocus::ActiveDescendant`, whose owner moves the highlight through `target`.
    pub follow: Callback<K>,
}

impl<K> Default for RovingOptions<K> {
    fn default() -> Self {
        Self {
            disabled: None,
            focus_disabled: false,
            focus: RovingFocus::Items,
            hand_off: true,
            follow: Callback::empty(),
        }
    }
}

/// Who writes a composite's focus.
pub enum RovingFocus<K: 'static> {
    /// The items too: one that takes the keyboard (a press on it, Tab onto it) moves the focus
    /// to it, as well as the composite (`focus`, `go`, `navigate`, `typeahead`).
    Items,
    /// The composite alone: an item that takes the keyboard on its own (a press, Tab, the
    /// keyboard handed back to it as a submenu closes) does not move the focus. A menu's,
    /// whose pointer and keys say which item has it.
    Controlled,
    /// The composite alone, into the owner's signal, as a highlight: the keyboard stays on
    /// another control (a search field) that names the highlighted item as its active
    /// descendant, and the items never take it, by Tab, a press or the focus.
    ActiveDescendant(Signal<Option<K>>),
}

impl<K> Clone for RovingFocus<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for RovingFocus<K> {}

/// How a composite's items are laid out, which says what the arrow keys do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RovingLayout {
    /// One column: Up and Down move an item, PageUp and PageDown a scroll's height of them.
    Column,
    /// One row: Left and Right move an item.
    Row,
    /// A line either pair of arrows walks (a radio group).
    Line,
    /// A grid of this many columns, filled a row at a time: Left and Right move an item within
    /// its row, Up and Down a row.
    Columns(usize),
    /// Items in rows as they are laid out, whatever goes beside what (tiles that wrap where the
    /// width runs out, sections of one column and of two): Left and Right move an item within its
    /// row, Up and Down to the nearest in the row above or below, by where the walk up and down
    /// began, and PageUp and PageDown a scroll's height of rows.
    Wrapped,
}

/// The arrow keys a composite takes: its layout, and whether a move past either end wraps to
/// the other (a layout that wraps has no pages). Home and End always reach the first and last
/// item.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Navigation {
    pub layout: RovingLayout,
    pub wrap: bool,
}

impl Navigation {
    pub fn new(layout: RovingLayout) -> Self {
        Self {
            layout,
            wrap: false,
        }
    }

    pub fn wrapping(layout: RovingLayout) -> Self {
        Self { layout, wrap: true }
    }
}

impl<K: Clone + Eq + Hash + 'static> Roving<K> {
    /// The roving focus of the items `keys` names, in order. With no item focused, the Tab
    /// stop is `selected`, else the first item.
    pub fn new(keys: Memo<Vec<K>>, selected: Memo<Option<K>>, options: RovingOptions<K>) -> Self {
        let RovingOptions {
            disabled,
            focus_disabled,
            focus: writes,
            hand_off,
            follow,
        } = options;
        let (focus, controlled, active_descendant) = match writes {
            RovingFocus::Items => (create_signal(None::<K>), false, false),
            RovingFocus::Controlled => (create_signal(None::<K>), true, false),
            RovingFocus::ActiveDescendant(highlight) => (highlight, true, true),
        };
        let enabled = move |key: &K| {
            focus_disabled || disabled.is_none_or(|disabled| !disabled.call(key.clone()))
        };
        let tab_stop = create_memo(move || {
            keys.with(|keys| {
                let present = |key: Option<K>| key.filter(|key| keys.contains(key) && enabled(key));
                present(focus.get())
                    .or_else(|| present(selected.get()))
                    .or_else(|| keys.iter().find(|key| enabled(key)).cloned())
            })
        });
        let roving = Self {
            keys,
            focus,
            focused: create_selector(move || focus.get()),
            tab_stops: create_selector(move || tab_stop.get()),
            at: StoredCell::new(0),
            column: store(RefCell::default()),
            typeahead: store(RefCell::default()),
            nodes: store(RefCell::default()),
            renoded: create_trigger(),
            disabled,
            focus_disabled,
            controlled,
            hand_off,
            active_descendant,
            follow,
            window: use_viewport_size(),
        };
        create_effect(move || {
            focus.with(|focus| {
                if focus.is_none() {
                    roving.typeahead.value().borrow_mut().clear();
                }
                // Only a walk up and down goes on from the column it began in.
                roving.column.with(|column| {
                    let mut column = column.borrow_mut();
                    if column.as_ref().map(|(at, _)| at) != focus.as_ref() {
                        *column = None;
                    }
                });
            });
        });
        // An active descendant's items never hold the keyboard, so none hands it on.
        if !active_descendant {
            keep_place(roving);
        }
        roving
    }

    /// The items, in order.
    pub fn keys(&self) -> Memo<Vec<K>> {
        self.keys
    }

    /// The item with the keyboard, or that it was sent to, read tracked.
    pub fn focused(&self) -> Option<K> {
        self.focus.get()
    }

    /// Sends the keyboard to the item of `key`, or lets the composite give it up with `None`.
    pub fn focus(&self, key: Option<K>) {
        self.focus.set(key);
    }

    /// Whether the item of `key` is the composite's Tab stop.
    pub fn is_tab_stop(&self, key: &K) -> Memo<bool> {
        let key = key.clone();
        self.tab_stops.memo(move || Some(key.clone()))
    }

    /// Whether the item of `key` is disabled, read tracked.
    pub fn is_disabled(&self, key: &K) -> bool {
        self.disabled
            .is_some_and(|disabled| disabled.call(key.clone()))
    }

    /// Whether the keyboard reaches the item of `key`: it is enabled, or disabled items take
    /// the focus here.
    fn enabled(&self, key: &K) -> bool {
        self.focus_disabled || !untrack(|| self.is_disabled(key))
    }

    /// Whether the item of `key` is focused, read tracked.
    pub fn is_focused(&self, key: &K) -> Memo<bool> {
        let key = key.clone();
        self.focused.memo(move || Some(key.clone()))
    }

    /// Hears an item's node take or lose the focus. One that loses it because it was taken
    /// away hands it to the enabled item now in its place (or the nearest before it), as a
    /// list a row is deleted from keeps the keyboard (with `RovingOptions::hand_off`).
    pub(crate) fn track(&self, key: &K, has_focus: bool) {
        if has_focus && self.controlled {
            return;
        }
        let keys = self.keys.get_untracked();
        if has_focus {
            self.focus.set(Some(key.clone()));
            return;
        }
        if self.focus.get_untracked().as_ref() != Some(key) {
            return;
        }
        let taken = self.hand_off && !keys.contains(key);
        let next = match taken && !keys.is_empty() {
            true => {
                let at = self.at.get().min(keys.len() - 1);
                // The enabled item nearest its place, after it first.
                (at..keys.len())
                    .chain((0..at).rev())
                    .find(|at| self.enabled(&keys[*at]))
                    .map(|at| keys[at].clone())
            }
            false => None,
        };
        self.focus.set(next);
    }

    /// Moves the focus to `key` from the keyboard: the composite's selection follows it where
    /// its options ask.
    pub fn go(&self, key: K) {
        self.focus.set(Some(key.clone()));
        if !self.active_descendant {
            self.follow.call(key);
        }
    }

    /// Takes the arrow keys, Home and End (and PageUp and PageDown where `navigation`'s
    /// layout pages) on the item of `from`, moving the focus as `navigation` says. Answers
    /// whether the key was one of them, as an `on_key` does; a press past an end without
    /// wrapping is taken and stays.
    pub fn navigate(&self, from: &K, press: &KeyPress, navigation: Navigation) -> bool {
        if press.modifiers.ctrl || press.modifiers.alt {
            return false;
        }
        let Some(to) = self.target(from, press.key, navigation) else {
            return false;
        };
        if press.pressed && to != *from {
            self.go(to);
        }
        true
    }

    /// The item `key` moves to from `from`, if `navigation` takes `key`.
    pub fn target(&self, from: &K, key: Key, navigation: Navigation) -> Option<K> {
        let keys = self.keys.get_untracked();
        let index = keys.iter().position(|candidate| candidate == from)?;
        let Navigation { layout, wrap } = navigation;
        let (along, across) = match layout {
            RovingLayout::Column => ((Key::ArrowUp, Key::ArrowDown), None),
            RovingLayout::Row => ((Key::ArrowLeft, Key::ArrowRight), None),
            RovingLayout::Line | RovingLayout::Columns(_) | RovingLayout::Wrapped => (
                (Key::ArrowLeft, Key::ArrowRight),
                Some((Key::ArrowUp, Key::ArrowDown)),
            ),
        };
        let pages = !wrap && matches!(layout, RovingLayout::Column | RovingLayout::Wrapped);
        let moved = match key {
            key if key == along.0 || key == along.1 => {
                let forward = key == along.1;
                match layout {
                    RovingLayout::Columns(columns) => {
                        let columns = columns.max(1);
                        let row = index / columns * columns;
                        let row = row..keys.len().min(row + columns);
                        row.start + self.step(&keys[row.clone()], index - row.start, forward, false)
                    }
                    RovingLayout::Wrapped => self.aside(&keys, index, forward).unwrap_or(index),
                    _ => self.step(&keys, index, forward, wrap),
                }
            }
            key if across.is_some_and(|across| key == across.0 || key == across.1) => {
                let forward = across.is_some_and(|across| key == across.1);
                match layout {
                    RovingLayout::Columns(columns) => self.leap(&keys, index, forward, columns),
                    RovingLayout::Wrapped => self.beside(&keys, index, forward).unwrap_or(index),
                    _ => self.step(&keys, index, forward, wrap),
                }
            }
            Key::Home => self.edge(&keys, false).unwrap_or(index),
            Key::End => self.edge(&keys, true).unwrap_or(index),
            Key::PageUp if pages => self.page(&keys, index, false, layout),
            Key::PageDown if pages => self.page(&keys, index, true, layout),
            _ => return None,
        };
        Some(keys[moved].clone())
    }

    /// The next enabled item from `index` one way, wrapping past the end with `wrap`, else
    /// `index` itself.
    fn step(&self, keys: &[K], index: usize, forward: bool, wrap: bool) -> usize {
        let count = keys.len();
        let mut at = index;
        for _ in 1..count {
            at = match (forward, wrap) {
                (true, _) if at + 1 < count => at + 1,
                (false, _) if at > 0 => at - 1,
                (true, true) => 0,
                (false, true) => count - 1,
                (_, false) => return index,
            };
            if self.enabled(&keys[at]) {
                return at;
            }
        }
        index
    }

    /// The nearest enabled item `columns` on (or back), stepping a row at a time, else `index`.
    fn leap(&self, keys: &[K], index: usize, forward: bool, columns: usize) -> usize {
        let columns = columns.max(1);
        let mut at = index;
        loop {
            at = match forward {
                true if at + columns < keys.len() => at + columns,
                false if at >= columns => at - columns,
                _ => return index,
            };
            if self.enabled(&keys[at]) {
                return at;
            }
        }
    }

    /// The first (or with `last`, the last) enabled item.
    fn edge(&self, keys: &[K], last: bool) -> Option<usize> {
        match last {
            false => keys.iter().position(|key| self.enabled(key)),
            true => keys.iter().rposition(|key| self.enabled(key)),
        }
    }

    /// The item a scroll's height of items (or rows) on from `index`: as many as the nearest
    /// scroll around the item shows (the window, with none), at least one, stopping at the
    /// ends.
    fn page(&self, keys: &[K], index: usize, forward: bool, layout: RovingLayout) -> usize {
        let node = self.node_of(&keys[index]);
        let height = node.and_then(window_rect).map_or(0.0, |item| item.height());
        let shown = node
            .and_then(|node| node.enclosing_scroll())
            .map_or_else(|| self.window.get_untracked().y, |scroll| scroll.clear());
        let count = match height > 0.0 {
            true => ((shown / height).floor() as usize).max(1),
            false => 1,
        };
        let mut at = index;
        for _ in 0..count {
            let next = match layout {
                RovingLayout::Wrapped => self.beside(keys, at, forward),
                _ => Some(self.step(keys, at, forward, false)).filter(|next| *next != at),
            };
            match next {
                Some(next) => at = next,
                None => break,
            }
        }
        at
    }

    /// Where the item `key` names is, while it is laid out.
    fn rect_of(&self, key: &K) -> Option<Rect> {
        self.node_of(key).and_then(window_rect)
    }

    /// The enabled item nearest the one at `index` on one side of it in its row, as laid out.
    fn aside(&self, keys: &[K], index: usize, forward: bool) -> Option<usize> {
        let from = self.rect_of(&keys[index])?;
        let along = |(_, other): &(usize, Rect)| match forward {
            true => other.center().x - from.center().x,
            false => from.center().x - other.center().x,
        };
        let mut row: Vec<(usize, Rect)> = keys
            .iter()
            .enumerate()
            .filter_map(|(at, key)| Some((at, self.rect_of(key)?)))
            .filter(|(at, other)| *at != index && one_row(from, *other))
            .filter(|other| along(other) > 0.0)
            .collect();
        row.sort_by(|left, right| along(left).total_cmp(&along(right)));
        row.iter()
            .map(|(at, _)| *at)
            .find(|at| self.enabled(&keys[*at]))
    }

    /// Whether the item of `key` is one of a grid as laid out: one with others beside it, or a
    /// last one that is alone in its row under one of its width that has.
    pub(crate) fn is_gridded(&self, key: &K) -> bool {
        let keys = self.keys.get_untracked();
        let Some(index) = keys.iter().position(|candidate| candidate == key) else {
            return false;
        };
        let around = keys[index.saturating_sub(2)..keys.len().min(index + 2)].iter();
        let around: Vec<Rect> = around.filter_map(|key| self.rect_of(key)).collect();
        let Some(own) = self.rect_of(key) else {
            return false;
        };
        let alike = around
            .iter()
            .filter(|other| (other.width() - own.width()).abs() < 2.0);
        let alike: Vec<Rect> = alike.copied().collect();
        alike.windows(2).any(|pair| one_row(pair[0], pair[1]))
    }

    /// The enabled item in the row above (or below) the item at `index` nearest across to it, or
    /// to where the walk that came there began. Where one is not laid out, the next in order.
    fn beside(&self, keys: &[K], index: usize, forward: bool) -> Option<usize> {
        let rect = |key: &K| self.rect_of(key);
        let next = Some(self.step(keys, index, forward, false)).filter(|next| *next != index);
        let (Some(from), Some(_)) = (rect(&keys[index]), rect(&keys[next?])) else {
            return next;
        };
        let column = self.column.with(|column| {
            let column = column.borrow();
            let began = column.as_ref().filter(|(at, _)| *at == keys[index]);
            began.map_or(from.center().x, |(_, column)| *column)
        });
        let rows = |other: Rect| match forward {
            false => other.bottom() <= from.top() + 0.5,
            true => other.top() >= from.bottom() - 0.5,
        };
        let mut further: Vec<(usize, Rect)> = keys
            .iter()
            .enumerate()
            .filter_map(|(at, key)| Some((at, rect(key)?)))
            .filter(|(_, other)| rows(*other))
            .collect();
        let away = |other: &Rect| (other.center().y - from.center().y).abs();
        let across = |other: &Rect| (other.center().x - column).abs();
        // The nearest row that way with one enabled, and the item in it nearest across. Whether
        // one is enabled is asked of as few as say so: a grid may have thousands.
        while !further.is_empty() {
            let nearest = further
                .iter()
                .map(|(_, other)| away(other))
                .fold(f32::INFINITY, f32::min);
            let (mut row, rest): (Vec<_>, Vec<_>) = further
                .into_iter()
                .partition(|(_, other)| away(other) - nearest < 0.5);
            row.sort_by(|(_, left), (_, right)| across(left).total_cmp(&across(right)));
            if let Some((at, _)) = row.iter().find(|(at, _)| self.enabled(&keys[*at])) {
                *self.column.value().borrow_mut() = Some((keys[*at].clone(), column));
                return Some(*at);
            }
            further = rest;
        }
        None
    }

    /// Jumps to the next enabled item whose label starts with what was typed (`Typeahead`).
    pub fn typeahead(&self, key: &K, text: &str, label: impl Fn(&K) -> String) {
        let keys = self.keys.get_untracked();
        let Some(index) = keys.iter().position(|candidate| candidate == key) else {
            return;
        };
        let matched = self
            .typeahead
            .value()
            .borrow_mut()
            .matched(text, index, keys.len(), |at| {
                match !untrack(|| self.is_disabled(&keys[at])) {
                    true => untrack(|| label(&keys[at])),
                    false => String::new(),
                }
            });
        if let Some(matched) = matched {
            self.go(keys[matched].clone());
        }
    }

    /// Takes pastes on `at` in the formats `pastes` names for the focused item, which
    /// `on_paste` hears with its key: one listener for the collection, which the paste reaches
    /// along the focus path.
    pub fn listen_pastes(
        &self,
        at: NodeRef,
        pastes: Option<Func<K, Vec<String>>>,
        on_paste: Callback<(K, ClipItem)>,
    ) {
        let Some(pastes) = pastes else {
            return;
        };
        let (roving, focus) = (*self, self.focus);
        let formats = create_memo(move || {
            let focused = focus.get().filter(|key| !roving.is_disabled(key));
            focused.map(|key| pastes.call(key)).unwrap_or_default()
        });
        beui_view::reactive::on_paste(at, formats, move |pasted: ClipItem| {
            if let Some(key) = focus.get_untracked() {
                on_paste.call((key, pasted));
            }
        });
    }

    /// Keeps `node` as the item `key`'s until the current scope or binding ends.
    fn hold_node(&self, key: K, node: NodeRef) {
        let (nodes, renoded) = (self.nodes, self.renoded);
        nodes.value().borrow_mut().insert(key.clone(), node);
        renoded.notify();
        on_cleanup(move || {
            let left = nodes.try_with(|nodes| {
                let mut nodes = nodes.borrow_mut();
                // A rebuilt item may hold its key by now.
                nodes.get(&key) == Some(&node) && nodes.remove(&key).is_some()
            });
            if left == Some(true) && renoded.is_alive() {
                renoded.notify();
            }
        });
    }

    /// The node of the item of `key`, while it is built, read tracked.
    pub fn node_of(&self, key: &K) -> Option<NodeId> {
        self.renoded.track();
        self.nodes
            .with(|nodes| nodes.borrow().get(key).and_then(NodeRef::try_get))
    }
}

/// Whether `other` lies in the row of `of`.
fn one_row(of: Rect, other: Rect) -> bool {
    (other.top()..other.bottom()).contains(&of.center().y)
}

/// Keeps `roving`'s `at` where the focused item is, however the focus got there (an item
/// taking it, `focus`, `go`), and as items are put in or taken out before it. A focused item
/// taken away takes the place of the first item after it that stays, counting only the items
/// before it that stay too.
fn keep_place<K: Clone + Eq + Hash + 'static>(roving: Roving<K>) {
    let (keys, focus) = (roving.keys, roving.focus);
    create_effect(move || {
        let held = focus.get();
        let found = keys.with_untracked(|keys| {
            held.as_ref()
                .and_then(|held| keys.iter().position(|key| key == held))
        });
        if let Some(at) = found {
            roving.at.set(at);
        }
    });
    // The keys as they were, to count the items before a focused one taken away.
    let before: Stored<RefCell<Vec<K>>> = store(RefCell::default());
    create_effect(move || {
        keys.with(|keys| {
            let was =
                before.with(|before| std::mem::replace(&mut *before.borrow_mut(), keys.clone()));
            let Some(held) = focus.get_untracked() else {
                return;
            };
            let at = match keys.iter().position(|key| *key == held) {
                Some(at) => Some(at),
                None => was.iter().position(|key| *key == held).map(|old| {
                    let staying: HashSet<&K> = keys.iter().collect();
                    was[..old]
                        .iter()
                        .filter(|key| staying.contains(key))
                        .count()
                }),
            };
            if let Some(at) = at {
                roving.at.set(at);
            }
        });
    });
}

/// What a `CompositeEntry`'s face is drawn from: the same state a `ButtonHandle` gives.
#[derive(Clone, Copy)]
pub struct CompositeEntryHandle {
    pub hovered: ReadSignal<bool>,
    pub pointed: ReadSignal<bool>,
    pub active: ReadSignal<bool>,
    pub focused: ReadSignal<bool>,
    pub disabled: Memo<bool>,
    pub label: Memo<String>,
}

/// A `CompositeEntry`'s state, as `ButtonApi` gives a button's (`document.api` in tests).
#[derive(Clone, Copy)]
pub struct CompositeEntryApi {
    hovered: ReadSignal<bool>,
    active: ReadSignal<bool>,
    focused: ReadSignal<bool>,
}

impl CompositeEntryApi {
    pub fn hovered(&self) -> ReadSignal<bool> {
        self.hovered
    }

    pub fn active(&self) -> ReadSignal<bool> {
        self.active
    }

    pub fn focused(&self) -> ReadSignal<bool> {
        self.focused
    }
}

/// One focusable item of a composite (a grid cell, a list box option, a tab, a radio button,
/// a tree item), whose Tab stop and focus its `Roving` sets: it takes no focus of its own.
///
/// A press, or Space, reports `on_click`. Enter and a second press report `on_activate`, for
/// an item that opens, else Enter reports `on_click`; keys act on their release, as a button's
/// do. `on_key` hears keys first, for the
/// composite's own (its `Roving::navigate`), and `on_text` what is typed, for its typeahead.
/// The item's node has `role` and the typed state given; one its `Roving` calls disabled
/// reads as disabled and ignores presses.
#[component]
pub fn CompositeEntry<K>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<CompositeEntryApi>,
    roving: Roving<K>,
    item_key: Prop<K>,
    role: Role,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = String::new())] description: Prop<String>,
    #[prop(default = None)] selected: Prop<Option<bool>>,
    /// Whether the item is the one that is open, among what may be selected apart from it.
    #[prop(default = false)]
    current: Prop<bool>,
    /// What its `Roving` calls disabled, for a composite that holds each item's own: the `Roving`
    /// is asked otherwise.
    disabled: Option<Memo<bool>>,
    #[prop(default = None)] toggled: Prop<Option<bool>>,
    #[prop(default = None)] expanded: Prop<Option<bool>>,
    /// The item's level in a tree, from 1.
    #[prop(default = None)]
    level: Prop<Option<usize>>,
    #[prop(default = None)] cursor: Prop<Option<CursorIcon>>,
    /// Whether a press on the item clicks it. A tree row leaves where a press selects to its
    /// face (`CollectionEntryArea`), and takes only Space and Enter here.
    #[prop(default = true)]
    press_clicks: bool,
    on_click: Callback<()>,
    on_activate: Callback<()>,
    /// Hears the second press of a double click, after its click. What the item holds can't hear
    /// it for itself: on the HTML core the click would end there (`Press`).
    on_double_click: Callback<()>,
    on_key: Callback<KeyPress, bool>,
    on_text: Callback<String>,
    /// Hears a mouse or a pen move over the item, not the item come under one that rests: what
    /// moves a highlight, and a menu's submenu delay.
    on_point: Callback<PointerPress>,
    #[prop(children)] face: Option<Render<CompositeEntryHandle, NodeId>>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let hovered = create_signal(false);
    let pointed = create_signal(false);
    let active = create_signal(false);
    let has_focus = create_signal(false);
    let label = label.memo();
    let key = item_key.memo();
    let disabled =
        disabled.unwrap_or_else(|| create_memo(move || key.with(|key| roving.is_disabled(key))));
    component_accessibility(create_memo(move || {
        let mut node = Node::new(role);
        label.with(|label| {
            if !label.is_empty() {
                node.set_label(label.clone());
            }
        });
        description.with(|description| {
            if !description.is_empty() {
                node.set_description(description.clone());
            }
        });
        if let Some(selected) = selected.get() {
            node.set_selected(selected);
        }
        if current.get() {
            node.set_aria_current(AriaCurrent::True);
        }
        if let Some(toggled) = toggled.get() {
            node.set_toggled(Toggled::from(toggled));
        }
        if let Some(expanded) = expanded.get() {
            node.set_expanded(expanded);
        }
        if let Some(level) = level.get() {
            node.set_level(level);
        }
        if disabled.get() {
            node.set_disabled();
        }
        node
    }));
    let face = face.map(|face| {
        face.call(CompositeEntryHandle {
            hovered: hovered.read_only(),
            pointed: pointed.read_only(),
            active: active.read_only(),
            focused: has_focus.read_only(),
            disabled,
            label,
        })
    });
    api.fill(CompositeEntryApi {
        hovered: hovered.read_only(),
        active: active.read_only(),
        focused: has_focus.read_only(),
    });
    let on_hover_move = match on_point.is_empty() {
        true => Callback::empty(),
        false => Callback::new(move |press: PointerPress| {
            if !press.touch && pointed.get_untracked() {
                on_point.call(press);
            }
        }),
    };
    let built = NodeRef::new();
    create_binding(move || roving.hold_node(key.get(), built));
    let click = move || {
        if !disabled.get_untracked() {
            on_click.call(());
        }
    };
    let activate = move || {
        if disabled.get_untracked() {
            return;
        }
        match on_activate.is_empty() {
            true => on_click.call(()),
            false => on_activate.call(()),
        }
    };
    // Which key is activating the item, for its release to click (Space) or activate (Enter).
    let entered = StoredCell::new(false);
    let keys = move |press: KeyPress| {
        if on_key.call(press.clone()) {
            return true;
        }
        if press.pressed && matches!(press.key, Key::Enter | Key::Space) {
            entered.set(press.key == Key::Enter);
        }
        false
    };
    let key_click = match on_click.is_empty() && on_activate.is_empty() {
        true => Callback::empty(),
        false => Callback::new(move |()| match entered.get() {
            true => activate(),
            false => click(),
        }),
    };
    // An active descendant's items never take the keyboard: it stays where it is.
    let (tab_stop, focused): (Prop<bool>, Prop<bool>) = match roving.active_descendant {
        true => (Prop::Static(false), Prop::Static(false)),
        false => (
            roving.tab_stops.memo(move || Some(key.get())).into_prop(),
            roving.focused.memo(move || Some(key.get())).into_prop(),
        ),
    };
    let press = crate::Press::new().on_click_at(move |press: PointerPress| {
        match (press_clicks, press.clicks >= 2 && !on_activate.is_empty()) {
            (false, _) => {}
            (true, true) => activate(),
            (true, false) => click(),
        }
        if press.clicks == 2 && !disabled.get_untracked() {
            on_double_click.call(());
        }
    });
    let gesture = press.on_pressed_change(active);
    view! {
        <Interactive
            leaves_controls={!press_clicks}
            presses={gesture.presses()}
            on_pointer={gesture.on_pointer()}
            @node_ref=&built
            focusable=true
            tab_stop
            press_focus={move || {
                !roving.active_descendant && (roving.focus_disabled || !disabled.get())
            }}
            focused
            cursor
            on_focus_change={move |now: bool| {
                has_focus.set(now);
                // An active descendant's highlight is the composite's alone: a click's focus or
                // blur (the HTML core's) leaves it.
                if !roving.active_descendant {
                    roving.track(&key.get_untracked(), now);
                }
            }}
            on_activate={key_click}
            on_key={keys}
            on_text={on_text}
            on_hover_change={hovered}
            on_hover_move={on_hover_move}
            on_pointed_change={pointed}
            children={face}
        />
    }
}

/// A keyed collection's menus, one per item (a collection's rows or tiles).
pub struct ItemMenus<K> {
    pub(crate) popup: RenderFn<PopupHandle, NodeId>,
    pub(crate) menu: Func<K, Option<ItemMenu>>,
}

impl<K> ItemMenus<K> {
    /// `popup` is the face of each item's `MenuPopup`.
    pub fn new(popup: RenderFn<PopupHandle, NodeId>, menu: Func<K, Option<ItemMenu>>) -> Self {
        Self { popup, menu }
    }
}

impl<K> Clone for ItemMenus<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for ItemMenus<K> {}

/// An item's menu, as its collection's `menu` gives it: what builds its items, which are built as
/// it opens and dropped once it has closed.
#[derive(Clone, Copy)]
pub struct ItemMenu(BuildFn<Children<MenuItem>>);

impl ItemMenu {
    pub fn new(items: impl Fn() -> Children<MenuItem> + 'static) -> Self {
        Self(BuildFn::new(items))
    }

    pub(crate) fn build(self) -> Children<MenuItem> {
        self.0.call()
    }
}

impl ChildValue for ItemMenu {}

/// One item's menu: what its context menu and a More button open.
#[derive(Clone, Copy)]
pub struct ItemContextMenu {
    pub(crate) items: ItemMenu,
    pub(crate) popup: RenderFn<PopupHandle, NodeId>,
}

/// Item `key`'s menu, from its collection's `menu`.
pub(crate) fn menu_of<K: Clone + 'static>(
    menus: Option<ItemMenus<K>>,
    key: &K,
) -> Option<ItemContextMenu> {
    let menus = menus?;
    Some(ItemContextMenu {
        items: menus.menu.call(key.clone())?,
        popup: menus.popup,
    })
}

/// The items of `menu` while a menu of them is `built`.
#[component]
pub(crate) fn ItemsWhile(built: Signal<bool>, menu: ItemMenu) -> Children<MenuItem> {
    let shown = view! {
        <Show value={built}>|| { menu.build() }</Show>
    };
    Children::<MenuItem>::from(shown)
}

/// `face` with `menu` as its context menu, if it has one.
#[component]
pub(crate) fn WithMenu(
    menu: Option<ItemContextMenu>,
    #[prop(children)] face: Build<NodeId>,
) -> NodeId {
    match menu {
        None => face.call(),
        Some(ItemContextMenu { items, popup }) => {
            let built = create_signal(false);
            view! {
                <ContextMenu
                    items={view! {
                        <ItemsWhile built menu=items />
                    }}
                    built
                >||
                    <List spacing=0.0>
                        {face.call()}
                        <MenuPopup face=popup />
                    </List>
                </ContextMenu>
            }
        }
    }
}
