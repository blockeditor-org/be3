use be_lib_stable_hash::{HashMap, HashSet};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::rc::Rc;

use beui_dock_state::{
    DockBarPlacement, DockGroupKind, DockMode, DockOpensIn, DockSpec, DockSpecBar, DockSpecEntry,
    DockSpecNode, DockSpecPane, DockSpecWindow, DockState, SIDE_PANEL_WIDTH, SplitSize, TabId,
    joined_host, joined_key, joined_prefix,
};
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::macro_support::OptionalTakes;
use beui_view::reactive::*;
use beui_view::types::Rect;

use crate::controls::{DockBarControl, DockTabControl, DockTabMenu};
use crate::declare::{
    ClosedParts, DialogParts, DockEntry, DockId, DockKey, DockNode, EntryKind, NodeKind,
};
use crate::link::{
    DockBodies, DockDeclaration, DockDeclaredBar, DockDeclaredClosed, DockDeclaredDialog,
    DockDeclaredGroup, DockDeclaredHost, DockDeclaredLifted, DockDeclaredTab, DockHostEvent,
    DockHostLink, DockHostSlot, DockHosted, DockJoin, DockKeeper, DockKept, DockRequest,
    DockTurned, DockTurnedKept, DockWindowPlace, Joined, Registry, use_dock_join,
};
use crate::listed::{Listed, ListedKind, list};
use crate::styled::DockPanel;
use beui_components_unstyled::DialogLayout;

const MAX_JOINED_DEPTH: usize = 16;
/// The key of a stage pane declared without an id.
const STAGE: &str = "stage";

#[derive(Clone, Debug, PartialEq)]
pub struct DockingSnapshot<K> {
    state: DockState,
    keys: Vec<(K, TabId)>,
}

impl<K> DockingSnapshot<K> {
    pub fn new(state: DockState, keys: impl IntoIterator<Item = (K, TabId)>) -> Self {
        Self {
            state,
            keys: keys.into_iter().collect(),
        }
    }

    pub fn state(&self) -> &DockState {
        &self.state
    }

    /// What each tab is declared as, and its id in `state`: the dock's own, which need not be the
    /// key's number (a tab of a dock joined below may have that).
    pub fn keys(&self) -> impl Iterator<Item = (&K, TabId)> {
        self.keys.iter().map(|(key, tab)| (key, *tab))
    }
}

impl<K: Clone> DockingSnapshot<K> {
    /// The tabs the person knows, each a layout with it alone, the one shown last first, which
    /// `DockingLayout::put_back` puts back once it was closed.
    pub fn parts(&self) -> Vec<Self> {
        let named = self.keys.iter().map(|(id, tab)| (*tab, id));
        let named: HashMap<TabId, &K> = named.collect();
        let parts = self.state.parts().into_iter();
        parts
            .map(|state| {
                let mut keys = Vec::new();
                for tab in state.recent_tabs() {
                    keys.extend(named.get(&tab).map(|id| ((*id).clone(), tab)));
                }
                Self { state, keys }
            })
            .collect()
    }
}

struct KeyMap {
    tabs: HashMap<DockId, TabId>,
    keys: HashMap<TabId, DockId>,
    next: u64,
    changed: bool,
}

impl Default for KeyMap {
    fn default() -> Self {
        Self {
            tabs: HashMap::default(),
            keys: HashMap::default(),
            next: 1,
            changed: true,
        }
    }
}

struct ForeignDialog {
    described: Signal<DockDeclaredDialog>,
    parts: DialogParts,
    _scope: Scope,
}

struct LayoutInner {
    _scope: Scope,
    keys: RefCell<KeyMap>,
    keyed: Trigger,
    registry: Rc<Registry>,
    host: RefCell<Option<Rc<dyn DockHostLink>>>,
    hosted: Signal<Option<DockHosted>>,
    declared: RefCell<Option<DockSpec>>,
    /// The layout last declared to be taken, of a dock joined here (`DockDeclaration::arranged`).
    arranged: RefCell<Option<(u64, DockState)>>,
    dialogs: RefCell<HashMap<TabId, ForeignDialog>>,
    place: Cell<Option<RenderFn<TabId, NodeId>>>,
    /// The tab asked for before the dock had it, and what was asked, in order.
    awaited: RefCell<Option<(DockId, Vec<Asked>)>>,
    /// The tab to put back as it lay once its documents are declared, with what they are known as.
    putting_back: RefCell<Option<(DockState, Vec<(DockId, TabId)>)>>,
    /// Whether a layout was restored since the host's was last heard.
    restoring: Cell<bool>,
    /// The panes the person turned on and off.
    turned: Signal<DockTurned>,
    /// What the frame's menu turns on and off, as last declared.
    listed: RefCell<Vec<Listed>>,
}

/// How a tab is asked for (`DockRequest`).
#[derive(Clone)]
enum Asked {
    Show,
    Open { from: Option<DockId> },
    Keyboard,
}

/// The caller's handle on a dock: where everything is, keyed by the caller's `DockKey`. `Copy`, and
/// owned by the scope that made it; `OwnedDockingLayout` makes one outside a scope. In a dock that
/// joined another, every call goes through the outer dock. A tab whose id the dock derived has no
/// key here: give a tab an id to show, read or save it by key.
pub struct DockingLayout<K: 'static> {
    any: AnyDockingLayout,
    key: PhantomData<fn() -> K>,
}

impl<K> Clone for DockingLayout<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for DockingLayout<K> {}

impl<K> std::ops::Deref for DockingLayout<K> {
    type Target = AnyDockingLayout;

    fn deref(&self) -> &AnyDockingLayout {
        &self.any
    }
}

/// A `DockingLayout` of any key, as `Docking` takes it: what does not need the key.
#[derive(Clone, Copy)]
pub struct AnyDockingLayout {
    state: Signal<DockState>,
    mode: Signal<DockMode>,
    restores: Trigger,
    inner: Stored<LayoutInner>,
}

pub struct ByLayout;

impl<K> OptionalTakes<DockingLayout<K>, ByLayout> for AnyDockingLayout {
    fn take_some(value: DockingLayout<K>) -> Self {
        value.any
    }
}

impl<K: DockKey> Default for DockingLayout<K> {
    fn default() -> Self {
        Self::new()
    }
}

pub struct OwnedDockingLayout<K: 'static> {
    layout: DockingLayout<K>,
    _inner: OwnedStored<LayoutInner>,
}

impl<K: DockKey> Default for OwnedDockingLayout<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: DockKey> OwnedDockingLayout<K> {
    pub fn new() -> Self {
        let (layout, inner) = AnyDockingLayout::parts();
        let inner = OwnedStored::new(inner);
        Self {
            layout: DockingLayout::typed(layout(inner.handle())),
            _inner: inner,
        }
    }

    pub fn layout(&self) -> DockingLayout<K> {
        self.layout
    }
}

impl<K: 'static> std::ops::Deref for OwnedDockingLayout<K> {
    type Target = DockingLayout<K>;

    fn deref(&self) -> &DockingLayout<K> {
        &self.layout
    }
}

impl<K: DockKey> DockingLayout<K> {
    pub fn new() -> Self {
        Self::typed(AnyDockingLayout::new())
    }

    fn typed(any: AnyDockingLayout) -> Self {
        Self {
            any,
            key: PhantomData,
        }
    }

    /// Call before the effects of the write that declares the snapshot's tabs run (writes made
    /// together, with no `flush()` between, qualify): a tab not declared when the dock reconciles is
    /// closed. For a joined dock, a restore made before it joins is grafted in once its group stands.
    pub fn restore(&self, snapshot: DockingSnapshot<K>) {
        let DockingSnapshot { state, keys } = snapshot;
        self.any.restore_ids(
            state,
            keys.into_iter().map(|(key, tab)| (DockId::of(&key), tab)),
        );
    }

    /// Has no serialized form: save be-sdk-beui's `SavedDockLayout::of(snapshot)`. Fullscreen, snaps,
    /// hidden windows, dialogs and a switch in progress are not in it, nor tabs whose ids the dock
    /// derived. The outer dock's snapshot keeps only a joined dock's hosting tab; the joined dock's
    /// owner saves this one.
    pub fn snapshot(&self) -> DockingSnapshot<K> {
        let (mut state, ids) = self.any.snapshot_ids();
        let mut keys = Vec::new();
        for (id, tab) in ids {
            match id.as_key::<K>() {
                Some(key) => keys.push((key, tab)),
                None => {
                    state.remove(tab);
                    state.remove_bar(tab);
                }
            }
        }
        DockingSnapshot { state, keys }
    }

    /// Has the documents of `part` (`DockingSnapshot::parts`) that are declared next, together, go
    /// back as they lay in it, as a tab just opened. Call as `restore`, before the write that
    /// declares them.
    pub fn put_back(&self, part: DockingSnapshot<K>) {
        let DockingSnapshot { state, keys } = part;
        let keys = keys.iter().map(|(key, tab)| (DockId::of(key), *tab));
        let putting_back = &self.any.inner().putting_back;
        putting_back.replace(Some((state, keys.collect())));
    }

    pub fn tab_of(&self, key: &K) -> Option<TabId> {
        self.any.tab_of_id(&DockId::of(key))
    }

    pub fn key_of(&self, tab: TabId) -> Option<K> {
        self.any.id_of(tab)?.as_key()
    }

    pub fn contains(&self, key: &K) -> bool {
        self.any.contains_tab(self.tab_of(key))
    }

    pub fn focused(&self) -> Option<K> {
        self.key_of(self.any.focused_tab()?)
    }

    pub fn shown(&self) -> Option<K> {
        self.key_of(self.any.shown_tab()?)
    }

    pub fn recent(&self) -> Vec<K> {
        let mut keys: Vec<K> = Vec::new();
        for tab in self.any.recent_tabs() {
            if let Some(key) = self.key_of(tab)
                && !keys.contains(&key)
            {
                keys.push(key);
            }
        }
        keys
    }

    /// Switches to its tab: at once, or as it is declared, unless the person goes to another tab
    /// first. Back goes from it where it did before. A pane that is turned off is turned on.
    pub fn show(&self, key: &K) {
        self.any.ask_for(DockId::of(key), Asked::Show);
    }

    /// Turns off the pane `key`, one that is listed in the frame's menu (`Docking`).
    pub fn turn_off(&self, key: &K) {
        self.any.turn(&DockId::of(key), false);
    }

    /// Shows its tab as `show` does, as one opened from the tab shown, which back returns to. A tab
    /// whose declaration appears in an open dock is opened by itself, so this is for one the dock
    /// has, and for one declared together with a layout restored.
    pub fn open(&self, key: &K) {
        self.any
            .ask_for(DockId::of(key), Asked::Open { from: None });
    }

    /// Opens its tab as `open` does, from the tab `from`, which holds the link followed: the focus
    /// may be elsewhere since.
    pub fn open_from(&self, key: &K, from: &K) {
        let from = Some(DockId::of(from));
        (self.any).ask_for(DockId::of(key), Asked::Open { from });
    }

    /// Gives its tab the keyboard as it shows, or as it is declared, unless the person goes to
    /// another tab first.
    pub fn give_keyboard(&self, key: &K) {
        self.any.ask_for(DockId::of(key), Asked::Keyboard);
    }

    /// Where a bar is shown, a place it is only carried over too.
    pub fn bar_placement(&self, key: &K) -> Option<DockBarPlacement> {
        let bar = self.tab_of(key)?;
        let shown = self.any.hosted(|hosted| hosted.bar_placement(bar));
        shown
            .flatten()
            .or_else(|| self.any.state.with(|state| state.bar_placement(bar)))
    }

    /// The display one of the dock's own bars is on; `None` while it is on none there.
    pub fn bar_display(&self, key: &K) -> Option<u32> {
        let bar = self.tab_of(key)?;
        self.any.hosted(|hosted| hosted.bar_display(bar))?
    }

    pub fn place_bar(&self, key: &K, placement: DockBarPlacement) {
        if let Some(bar) = self.tab_of(key) {
            self.any.ask(DockRequest::PlaceBar(bar, Some(placement)));
        }
    }

    pub fn is_bar_hidden(&self, key: &K) -> bool {
        let Some(bar) = self.tab_of(key) else {
            return false;
        };
        self.any.state.with(|state| state.is_bar_hidden(bar))
    }

    pub fn hide_bar(&self, key: &K) {
        self.set_bar_hidden(key, true);
    }

    pub fn show_bar(&self, key: &K) {
        self.set_bar_hidden(key, false);
    }

    fn set_bar_hidden(&self, key: &K, hidden: bool) {
        if let Some(bar) = self.tab_of(key) {
            self.any.ask(DockRequest::HideBar(bar, hidden));
        }
    }

    pub fn fullscreen(&self) -> Option<K> {
        self.key_of(self.any.fullscreen_tab()?)
    }

    /// Covers the display its window is on, or the whole dock where it has but one.
    pub fn enter_fullscreen(&self, key: &K) {
        if let Some(tab) = self.tab_of(key) {
            self.any.ask(DockRequest::Fullscreen(Some(tab)));
        }
    }

    /// Whether the tab's body shows: it is its pane's front tab, and its window is not hidden.
    pub fn is_shown(&self, key: &K) -> bool {
        self.tab_of(key).is_some_and(|tab| {
            self.any.hosted(|hosted| hosted.visible.contains(&tab)) == Some(true)
        })
    }

    /// The pages of the tab `key` is in that lie over one another, from the first to the one shown:
    /// `key` alone where it is the only one.
    pub fn pages(&self, key: &K) -> Vec<K> {
        let Some(tab) = self.tab_of(key) else {
            return Vec::new();
        };
        let pages = self.any.state().with(|state| state.pages_with(tab));
        let keys = pages.into_iter().filter_map(|page| self.key_of(page));
        keys.collect()
    }

    /// Where the floating window holding the tab is; `None` for a tab docked in the frame.
    pub fn window_place(&self, key: &K) -> Option<DockWindowPlace> {
        let tab = self.tab_of(key)?;
        self.any.hosted(|hosted| {
            let mut windows = hosted.windows.iter();
            windows
                .find(|(held, _)| *held == tab)
                .map(|(_, place)| *place)
        })?
    }

    /// Puts the floating window holding the tab at `place`, and shows it unless that is `Hidden`.
    pub fn place_window(&self, key: &K, place: DockWindowPlace) {
        if let Some(tab) = self.tab_of(key) {
            self.any.ask(DockRequest::PlaceWindow(tab, place));
        }
    }
}

impl AnyDockingLayout {
    fn new() -> Self {
        let (layout, inner) = Self::parts();
        layout(store(inner))
    }

    fn parts() -> (impl FnOnce(Stored<LayoutInner>) -> Self, LayoutInner) {
        let owner = RootScope::new();
        let state = create_signal(DockState::default());
        let mode = create_signal(DockMode::Tiled);
        let restores = create_trigger();
        let hosted = create_signal(None);
        let registry = Rc::new(Registry {
            changed: create_trigger(),
            joins: RefCell::default(),
            foreign: RefCell::default(),
            state,
            above: hosted,
            host: RefCell::default(),
        });
        let inner = LayoutInner {
            _scope: owner.into_scope(),
            keys: RefCell::default(),
            keyed: create_trigger(),
            registry,
            host: RefCell::default(),
            hosted,
            declared: RefCell::default(),
            arranged: RefCell::default(),
            dialogs: RefCell::default(),
            place: Cell::new(None),
            awaited: RefCell::default(),
            putting_back: RefCell::default(),
            restoring: Cell::new(false),
            turned: create_signal(DockTurned::default()),
            listed: RefCell::default(),
        };
        let layout = move |inner| Self {
            state,
            mode,
            restores,
            inner,
        };
        (layout, inner)
    }

    fn inner(&self) -> Rc<LayoutInner> {
        self.inner.value()
    }

    fn host(&self) -> Option<Rc<dyn DockHostLink>> {
        self.inner().host.borrow().clone()
    }

    fn ask(&self, request: DockRequest) {
        if let Some(host) = self.host() {
            host.request(request);
        }
    }

    fn ask_for(&self, id: DockId, asked: Asked) {
        let tab = self.tab_of_id(&id);
        let held = tab.filter(|tab| untrack(|| self.contains_tab(Some(*tab))));
        let Some(tab) = held else {
            self.turn(&id, true);
            let inner = self.inner();
            let mut awaited = inner.awaited.borrow_mut();
            match &mut *awaited {
                Some((held, all)) if *held == id => all.push(asked),
                awaited => *awaited = Some((id, vec![asked])),
            }
            return;
        };
        self.inner().awaited.take();
        self.ask(match asked {
            Asked::Show => DockRequest::Show(tab),
            Asked::Keyboard => DockRequest::GiveKeyboard(tab),
            Asked::Open { from } => {
                DockRequest::Open(tab, from.and_then(|from| self.tab_of_id(&from)))
            }
        });
    }

    /// Turns a pane that is listed on or off.
    fn turn(&self, id: &DockId, on: bool) {
        let inner = self.inner();
        let turns = ListedKind::Pane { on: !on };
        let mut listed = inner.listed.borrow().clone().into_iter();
        if !listed.any(|listed| listed.id == *id && listed.kind == turns) {
            return;
        }
        let dragged = match &*inner.declared.borrow() {
            Some(spec) if !on => self.state.with_untracked(|state| state.dragged_sizes(spec)),
            _ => Vec::new(),
        };
        inner.turned.update(|turned| {
            turned.shown.insert(id.key().to_owned(), on);
            turned.sizes.extend(dragged);
        });
    }

    /// Turns what is listed on or off, as the person asks in the menu.
    pub(crate) fn turn_listed(&self, id: &DockId, bar: Option<TabId>, on: bool) {
        match (bar, on) {
            (Some(bar), on) => self.ask(DockRequest::HideBar(bar, !on)),
            (None, true) => self.ask_for(id.clone(), Asked::Show),
            (None, false) => self.turn(id, false),
        }
    }

    /// Forgets the tab asked for before it was declared once the person goes to another of the tabs
    /// in `hosted`, which changes nothing else there, unlike a restore or a declaration.
    fn forget_awaited(&self, hosted: &DockState) {
        let inner = self.inner();
        let restored = inner.restoring.replace(false);
        let moved = self.state.with_untracked(|state| {
            state.focused_tab() != hosted.focused_tab() && state.all_tabs() == hosted.all_tabs()
        });
        if moved && !restored {
            inner.awaited.take();
        }
    }

    fn hosted<R>(&self, read: impl FnOnce(&DockHosted) -> R) -> Option<R> {
        self.inner().hosted.with(|hosted| hosted.as_ref().map(read))
    }

    fn fresh_keys(&self) -> KeyMap {
        let mut map = KeyMap::default();
        map.next = self.inner().registry.foreign.borrow().newest() + 1;
        map
    }

    fn restore_ids(&self, state: DockState, keys: impl Iterator<Item = (DockId, TabId)>) {
        let inner = self.inner();
        let mut map = self.fresh_keys();
        for (key, tab) in keys {
            map.next = map.next.max(tab.value() + 1);
            map.keys.insert(tab, key.clone());
            map.tabs.insert(key, tab);
        }
        *inner.keys.borrow_mut() = map;
        self.keep_state(state);
    }

    fn keep_state(&self, mut state: DockState) {
        state.mark_seeded();
        self.inner().restoring.set(true);
        self.inner().registry.keep_joined();
        match self.host() {
            Some(host) => host.request(DockRequest::Restore(state)),
            None => self.state.set(state),
        }
        self.restores.notify();
    }

    pub fn reset(&self) {
        self.inner().turned.set(DockTurned::default());
        self.inner().registry.keep_joined();
        match self.host() {
            Some(host) => host.request(DockRequest::Restore(DockState::default())),
            None => self.state.set(DockState::default()),
        }
        self.restores.notify();
    }

    fn snapshot_ids(&self) -> (DockState, Vec<(DockId, TabId)>) {
        let mut state = self.state.get();
        let inner = self.inner();
        while let Some((group, host)) = state.joined_groups().first().copied() {
            state.unhost_group(group, host);
        }
        let foreign: Vec<TabId> = {
            let registry = inner.registry.foreign.borrow();
            let mut tabs = state.all_tabs();
            tabs.extend(state.bars());
            tabs.into_iter()
                .filter(|tab| registry.contains(*tab))
                .collect()
        };
        for tab in foreign {
            state.remove(tab);
            state.remove_bar(tab);
        }
        let keys = inner.keys.borrow();
        let mut tabs = state.all_tabs();
        tabs.extend(state.bars());
        tabs.extend(state.outside().iter().map(|outside| outside.tab));
        tabs.sort();
        tabs.dedup();
        let held: Vec<(DockId, TabId)> = tabs
            .into_iter()
            .filter_map(|tab| Some((keys.keys.get(&tab)?.clone(), tab)))
            .collect();
        (state, held)
    }

    fn state_snapshot(&self) -> DockState {
        self.snapshot_ids().0
    }

    fn path(&self, host: TabId, key: &str) -> Option<String> {
        let mut path = key.to_owned();
        let mut host = host;
        for _ in 0..MAX_JOINED_DEPTH {
            let registry = &self.inner().registry;
            let Some((outer, inner)) = registry.foreign.borrow().inner(host) else {
                return Some(format!("{}/{path}", host.value()));
            };
            let joined = registry.joined(outer)?;
            let declaration = joined.declaration.borrow();
            path = format!("{}/{path}", declaration.as_ref()?.tab(inner)?.key);
            host = outer;
        }
        None
    }

    pub fn state(&self) -> ReadSignal<DockState> {
        self.state.read_only()
    }

    pub fn mode(&self) -> ReadSignal<DockMode> {
        self.mode.read_only()
    }

    fn tab_of_id(&self, id: &DockId) -> Option<TabId> {
        let inner = self.inner();
        inner.keyed.track();
        inner.keys.borrow().tabs.get(id).copied()
    }

    fn id_of(&self, tab: TabId) -> Option<DockId> {
        let inner = self.inner();
        inner.keyed.track();
        inner.keys.borrow().keys.get(&tab).cloned()
    }

    fn announce_keys(&self) {
        let inner = self.inner();
        let changed = std::mem::take(&mut inner.keys.borrow_mut().changed);
        if changed {
            inner.keyed.notify();
        }
    }

    /// Whether the dock has `tab`, or in its place the group of a dock joined in it.
    fn contains_tab(&self, tab: Option<TabId>) -> bool {
        let Some(tab) = tab else {
            return false;
        };
        let holds =
            |state: &DockState| state.contains(tab) || state.find_group(&joined_key(tab)).is_some();
        self.hosted(|hosted| hosted.tabs.contains(&tab) || holds(&hosted.state))
            .unwrap_or_else(|| self.state.with(holds))
    }

    fn focused_tab(&self) -> Option<TabId> {
        let tab = match self.hosted(|hosted| hosted.focused) {
            Some(focused) => focused?,
            None => self.state.with(DockState::focused_or_host)?,
        };
        Some(self.outermost(tab))
    }

    fn shown_tab(&self) -> Option<TabId> {
        let tab = match self.hosted(|hosted| hosted.shown) {
            Some(shown) => shown?,
            None => self.state.with(DockState::stacked_tab)?,
        };
        Some(self.outermost(tab))
    }

    fn recent_tabs(&self) -> Vec<TabId> {
        let tabs = self.state.with(DockState::recent_tabs);
        tabs.into_iter().map(|tab| self.outermost(tab)).collect()
    }

    fn outermost(&self, tab: TabId) -> TabId {
        let inner = self.inner();
        let foreign = inner.registry.foreign.borrow();
        let mut tab = tab;
        for _ in 0..MAX_JOINED_DEPTH {
            match foreign.inner(tab) {
                Some((host, _)) => tab = host,
                None => break,
            }
        }
        tab
    }

    /// What the docked bars leave of the display `display`, from its corner; `None` until it is
    /// laid out, or where the dock is on none of that number.
    pub fn area(&self, display: u32) -> Option<Rect> {
        self.hosted(|hosted| {
            let mut areas = hosted.areas.iter();
            areas
                .find(|area| area.display == display)
                .map(|area| area.rect)
        })?
        .filter(Rect::is_positive)
    }

    /// The display the pointer is on, over whatever is shown there; `None` where the dock's host
    /// does not say.
    pub fn pointed_display(&self) -> Option<u32> {
        self.hosted(|hosted| hosted.pointed)?
    }

    fn fullscreen_tab(&self) -> Option<TabId> {
        match self.hosted(|hosted| hosted.fullscreen) {
            Some(fullscreen) => fullscreen,
            None => self.state.with(DockState::fullscreen),
        }
    }

    pub fn leave_fullscreen(&self) {
        self.ask(DockRequest::Fullscreen(None));
    }

    fn declaration(&self, spec: DockSpec, found: Signal<Rc<Found>>) -> DockDeclaration {
        let (mut tabs, own_dialogs, own_groups) = found.with(|found| {
            (
                found.declared_tabs(),
                found.declared_dialogs(),
                found.declared_groups(),
            )
        });
        let (foreign_tabs, foreign_groups) =
            found.with_untracked(|found| (self.foreign_tabs(found), self.foreign_groups(found)));
        tabs.extend(foreign_tabs);
        let hosted: Vec<(TabId, DockSpecNode, Option<TabId>)> =
            found.with(|found| found.hosts.clone());
        let mut hosts = Vec::new();
        for (host, root, focus) in hosted {
            if let Some(tab) = tabs.iter().find(|declared| declared.tab == host).cloned() {
                hosts.push(DockDeclaredHost { tab, root, focus });
            }
        }
        tabs.retain(|declared| hosts.iter().all(|host| host.tab.tab != declared.tab));
        tabs.sort_by_key(|declared| declared.tab);
        let mut dialogs: Vec<DockDeclaredDialog> = own_dialogs
            .into_iter()
            .filter_map(|(dialog, own)| {
                let key = match own {
                    true => self.id_of(dialog.tab)?.key().to_owned(),
                    false => found.with_untracked(|found| self.foreign_key(found, dialog.tab))?,
                };
                Some(DockDeclaredDialog { key, ..dialog })
            })
            .collect();
        dialogs.sort_by_key(|declared| declared.tab);
        let mut groups = own_groups;
        groups.extend(foreign_groups);
        groups.sort_by(|left, right| left.key.cmp(&right.key));
        let bars = found.with_untracked(|found| self.declared_bars(&spec, found));
        let closed = found.with(|found| {
            let closed = found.closed.iter();
            closed
                .map(|(tab, parts)| DockDeclaredClosed {
                    tab: *tab,
                    title: parts.title.get(),
                    icon: parts.icon.get(),
                })
                .collect()
        });
        let lifted = found.with(|found| {
            let lifted = found.lifted.iter();
            lifted
                .map(|(tab, lifted, parts)| DockDeclaredLifted {
                    lifted: *lifted,
                    tab: *tab,
                    title: parts.title.get(),
                    icon: parts.icon.get(),
                })
                .collect()
        });
        DockDeclaration {
            spec,
            tabs,
            dialogs,
            bars,
            groups,
            hosts,
            closed,
            lifted,
            arranged: untrack(|| self.arranged()),
        }
    }

    /// The layout to take with what is declared, where a dock joined here has one.
    fn arranged(&self) -> Option<(u64, DockState)> {
        let inner = self.inner();
        let laid = self.state.with_untracked(|state| inner.registry.lay(state));
        let mut arranged = inner.arranged.borrow_mut();
        if let Some(laid) = laid {
            let count = arranged.as_ref().map_or(1, |(count, _)| count + 1);
            *arranged = Some((count, laid));
        }
        arranged.clone()
    }

    fn mint(&self, key: &DockId) -> TabId {
        let inner = self.inner();
        let mut keys = inner.keys.borrow_mut();
        if let Some(tab) = keys.tabs.get(key) {
            return *tab;
        }
        let named = key.value();
        let named = named
            .and_then(|named| named.downcast_ref::<TabId>().copied())
            .or_else(|| {
                named.and_then(|named| named.downcast_ref::<u64>().copied().map(TabId::new))
            })
            .filter(|tab| {
                !keys.keys.contains_key(tab) && !inner.registry.foreign.borrow().contains(*tab)
            });
        let tab = named.unwrap_or(TabId::new(keys.next));
        keys.next = keys.next.max(tab.value() + 1);
        keys.tabs.insert(key.clone(), tab);
        keys.keys.insert(tab, key.clone());
        keys.changed = true;
        tab
    }

    fn mint_foreign(&self, host: TabId, inner: TabId) -> TabId {
        let layout = self.inner();
        if let Some(tab) = layout.registry.foreign.borrow().outer(host, inner) {
            return tab;
        }
        let mut keys = layout.keys.borrow_mut();
        let mut tab = TabId::new(keys.next);
        while keys.keys.contains_key(&tab) {
            tab = TabId::new(tab.value() + 1);
        }
        keys.next = keys.next.max(tab.value() + 1);
        keys.changed = true;
        layout
            .registry
            .foreign
            .borrow_mut()
            .insert(host, inner, tab);
        tab
    }

    fn retain_keys(&self, kept: &HashSet<TabId>) {
        let inner = self.inner();
        let mut keys = inner.keys.borrow_mut();
        let held = keys.keys.len();
        keys.keys.retain(|tab, _| kept.contains(tab));
        keys.tabs.retain(|_, tab| kept.contains(tab));
        keys.changed |= keys.keys.len() != held;
    }

    fn declared(
        &self,
        spec: &DockSpec,
        dialogs: &[(TabId, TabId)],
        hosts: &[TabId],
        unopened: &[TabId],
    ) {
        let mut kept: HashSet<TabId> = spec.tabs().into_iter().collect();
        kept.extend(
            self.hosted(|hosted| hosted.tabs.clone())
                .unwrap_or_default(),
        );
        kept.extend(self.state.with_untracked(DockState::all_tabs));
        kept.extend(
            dialogs
                .iter()
                .flat_map(|(dialog, parent)| [*dialog, *parent]),
        );
        kept.extend(hosts.iter().copied());
        kept.extend(
            spec.bars
                .iter()
                .flat_map(|bar| std::iter::once(bar.bar).chain(bar.owner)),
        );
        kept.extend(unopened.iter().copied());
        self.retain_keys(&kept);
        self.inner()
            .registry
            .foreign
            .borrow_mut()
            .retain(|tab| kept.contains(&tab));
        *self.inner().declared.borrow_mut() = Some(spec.clone());
        self.announce_keys();
    }

    fn foreign_key(&self, found: &Found, tab: TabId) -> Option<String> {
        let (joined, held) = found.foreign.get(&tab)?;
        let declaration = joined.declaration.borrow();
        let declaration = declaration.as_ref()?;
        let key = match declaration.tab(*held) {
            Some(declared) => declared.key.clone(),
            None => declaration.dialog(*held)?.key.clone(),
        };
        let (host, _) = self.inner().registry.foreign.borrow().inner(tab)?;
        self.path(host, &key)
    }

    fn foreign_tabs(&self, found: &Found) -> Vec<DockDeclaredTab> {
        found
            .foreign
            .iter()
            .filter_map(|(tab, (joined, held))| {
                let declaration = joined.declaration.borrow();
                let declared = declaration.as_ref()?.tab(*held)?;
                Some(DockDeclaredTab {
                    tab: *tab,
                    key: self.foreign_key(found, *tab)?,
                    ..declared.clone()
                })
            })
            .collect()
    }

    fn foreign_groups(&self, found: &Found) -> Vec<DockDeclaredGroup> {
        let registry = &self.inner().registry;
        found
            .hosts
            .iter()
            .filter_map(|(host, _, _)| {
                let joined = registry.joined(*host)?;
                let declaration = joined.declaration.borrow();
                let prefix = joined_prefix(*host);
                Some(
                    declaration
                        .as_ref()?
                        .groups
                        .iter()
                        .map(|group| DockDeclaredGroup {
                            key: format!("{prefix}{}", group.key),
                            title: group.title.clone(),
                        })
                        .collect::<Vec<_>>(),
                )
            })
            .flatten()
            .collect()
    }

    fn declared_bars(&self, spec: &DockSpec, found: &Found) -> Vec<DockDeclaredBar> {
        let inner = self.inner();
        spec.bars
            .iter()
            .filter_map(|bar| {
                let (key, like) = match found.bars.get(&bar.bar) {
                    Some(bar) => (bar.id.key().to_owned(), bar.like),
                    None => {
                        let (joined, held) = found.foreign.get(&bar.bar)?;
                        let declaration = joined.declaration.borrow();
                        let declared = declaration.as_ref()?.bar(*held)?;
                        let (host, _) = inner.registry.foreign.borrow().inner(bar.bar)?;
                        (self.path(host, &declared.key)?, None)
                    }
                };
                let owner = match bar.owner {
                    Some(owner) => Some(spec.owner_tab(owner)?),
                    None => None,
                };
                Some(DockDeclaredBar {
                    tab: bar.bar,
                    key,
                    owner,
                    placement: bar.placement,
                    display: bar.home.clone(),
                    like,
                })
            })
            .collect()
    }

    fn foreign_dialog(
        &self,
        tab: TabId,
        joined: &Rc<Joined>,
        inner: TabId,
        declared: &DockDeclaredDialog,
    ) -> Option<DialogParts> {
        let layout = self.inner();
        if let Some(held) = layout.dialogs.borrow().get(&tab) {
            if held
                .described
                .with_untracked(|described| described != declared)
            {
                held.described.set(declared.clone());
            }
            return Some(held.parts.clone());
        }
        let scope = layout._scope.context().child()?;
        let stored = self.inner;
        let closing = Rc::clone(joined);
        let closable = declared.closable;
        let (described, parts) = scope.run(|| {
            let described = create_signal(declared.clone());
            let read = move |read: fn(&DockDeclaredDialog) -> bool| {
                create_memo(move || described.with(read))
            };
            let parts = DialogParts {
                declared: scope.context(),
                title: create_memo(move || described.with(|described| described.title.clone())),
                notice: create_memo(move || described.with(|described| described.notice.clone())),
                icon: create_memo(move || described.with(|described| described.icon)),
                size: create_memo(move || described.with(|described| described.size)),
                modal: read(|described| described.modal),
                on_close: closable
                    .then(|| Callback::new(move |()| closing.tell(DockHostEvent::Close(inner)))),
                content: BuildFn::new(move || {
                    let place = stored
                        .value()
                        .place
                        .get()
                        .expect("the Docking that holds a dialog places it");
                    place.call(tab)
                }),
            };
            (described, parts)
        });
        layout.dialogs.borrow_mut().insert(
            tab,
            ForeignDialog {
                described,
                parts: parts.clone(),
                _scope: scope,
            },
        );
        Some(parts)
    }

    fn mirror(&self, hosted: Option<DockHosted>) {
        let inner = self.inner();
        if let Some(hosted) = &hosted {
            self.forget_awaited(&hosted.state);
            self.state.set(hosted.state.clone());
            self.mode.set(hosted.mode);
        }
        inner.hosted.set(hosted);
        let registry = &inner.registry;
        let grafted = self
            .state
            .with_untracked(|state| registry.graft_pending(state));
        if let Some(grafted) = grafted {
            self.ask(DockRequest::Restore(grafted));
        }
        let put_back = inner
            .putting_back
            .borrow()
            .as_ref()
            .is_some_and(|(_, keys)| {
                let mut keys = keys.iter();
                keys.any(|(id, _)| self.contains_tab(self.tab_of_id(id)))
            });
        if put_back {
            inner.putting_back.take();
        }
        let awaited = inner.awaited.take();
        if let Some((id, all)) = awaited {
            all.into_iter()
                .for_each(|asked| self.ask_for(id.clone(), asked));
        }
    }

    fn spec(&self, nodes: &[Rc<DockNode>], focus: Option<&DockId>, found: &mut Found) -> DockSpec {
        let mut spec = DockSpec::default();
        found.staged = nodes.iter().any(|node| staged(node));
        for node in nodes {
            hold_keys(node, found);
        }
        for node in nodes {
            if let NodeKind::Dialog { id, parent, parts } = &node.kind {
                let dialog = self.mint(id);
                assert!(
                    !found.parts.contains_key(&dialog) && !found.bars.contains_key(&dialog),
                    "two dock dialogs or bars are declared with the id {id:?}"
                );
                let parent = parent.with(|parent| self.mint(parent));
                found.dialogs.push((dialog, parent));
                found.parts.insert(dialog, parts.clone());
            }
            if let NodeKind::Closed { id, closed } = &node.kind {
                found.closed.push((self.mint(id), *closed));
            }
            if let NodeKind::Lifted { id, lifted, parts } = &node.kind {
                found.lifted.push((self.mint(id), *lifted, *parts));
            }
            if let NodeKind::Bar {
                id,
                parent,
                placement,
                display,
                like,
                title,
                content,
            } = &node.kind
            {
                let bar = self.mint(id);
                assert!(
                    !found.bars.contains_key(&bar) && !found.parts.contains_key(&bar),
                    "two dock bars or dialogs are declared with the id {id:?}"
                );
                let owner = parent.as_ref().map(|parent| self.mint(parent));
                let like = like.as_ref().map(|like| self.mint(like));
                let declared = DeclaredBar {
                    id: id.clone(),
                    like,
                    title: *title,
                    content: *content,
                };
                found.bars.insert(bar, declared);
                found.spec_bars.push(DockSpecBar {
                    bar,
                    owner,
                    placement: *placement,
                    hidden: false,
                    home: display.clone(),
                    display: None,
                });
            }
        }
        for (place, node) in nodes.iter().enumerate() {
            match &node.kind {
                NodeKind::Window {
                    key,
                    opens,
                    hidden,
                    children,
                } => spec.windows.push(DockSpecWindow {
                    key: key.clone(),
                    opens: *opens,
                    placed: None,
                    hidden: *hidden,
                    root: self.root(children, key, found),
                }),
                NodeKind::Dialog { .. }
                | NodeKind::Bar { .. }
                | NodeKind::Closed { .. }
                | NodeKind::Lifted { .. } => {}
                _ if spec.main.is_none() => spec.main = self.node(node, &place.to_string(), found),
                _ => {}
            }
        }
        spec.windows.append(&mut found.windows);
        spec.bars = found.spec_bars.clone();
        spec.focus = match focus {
            Some(focus) => Some(self.mint(focus)),
            None => found.stage.as_ref().map(|(_, tab)| *tab),
        };
        spec.see_through = found
            .tabs
            .iter()
            .filter(|(_, entry)| {
                matches!(
                    entry.kind,
                    EntryKind::Tab {
                        see_through: true,
                        ..
                    }
                )
            })
            .map(|(tab, _)| *tab)
            .chain(found.see_through.iter().copied())
            .collect();
        spec.see_through.sort();
        spec.see_through.dedup();
        let opens_in = |entry: &DockEntry| match &entry.kind {
            EntryKind::Tab { opens_in, .. } => {
                let opens = opens_in.clone();
                opens.map(|opens| opens.map(|from| self.mint(&from)))
            }
            EntryKind::Group { .. } => None,
        };
        let tabs = found.tabs.iter();
        let own = tabs.filter_map(|(tab, entry)| Some((*tab, opens_in(entry)?)));
        let own: BTreeMap<_, _> = own.collect();
        let beside = own.iter();
        let beside = beside.filter_map(|(tab, opens)| match opens {
            DockOpensIn::Beside(of) => Some((*tab, *of)),
            DockOpensIn::After(_) | DockOpensIn::Over(_) => None,
        });
        spec.putting_back = self
            .inner()
            .putting_back
            .borrow()
            .as_ref()
            .map(|(part, keys)| {
                let keys = keys.iter().map(|(id, tab)| (*tab, self.mint(id)));
                let keys: HashMap<TabId, TabId> = keys.collect();
                part.renamed(&|tab| keys.get(&tab).copied())
            });
        spec.side_panes = std::mem::take(&mut found.side_panes);
        spec.side_panes.extend(beside);
        spec.opens_in = std::mem::take(&mut found.opens_in);
        spec.opens_in.extend(own);
        spec
    }

    /// The first node of `children` the spec has, each keyed, if it has no id, by its place under
    /// `parent`.
    fn root(
        &self,
        children: &Run<DockNode>,
        parent: &str,
        found: &mut Found,
    ) -> Option<DockSpecNode> {
        children
            .items()
            .iter()
            .enumerate()
            .filter(|(_, node)| {
                !matches!(
                    node.kind,
                    NodeKind::Window { .. }
                        | NodeKind::Dialog { .. }
                        | NodeKind::Bar { .. }
                        | NodeKind::Closed { .. }
                        | NodeKind::Lifted { .. }
                )
            })
            .find_map(|(place, node)| self.node(node, &format!("{parent}.{place}"), found))
    }

    fn node(&self, node: &Rc<DockNode>, place: &str, found: &mut Found) -> Option<DockSpecNode> {
        match &node.kind {
            NodeKind::Split {
                key,
                direction,
                size,
                children,
            } => {
                let key = key.get(&mut found.held_keys, || place.to_owned(), stepped);
                let turned = self.inner().turned;
                let dragged = turned.with(|turned| turned.sizes.get(&key).copied());
                let mut parts: Vec<DockSpecNode> = children
                    .items()
                    .iter()
                    .enumerate()
                    .filter_map(|(place, child)| self.node(child, &format!("{key}.{place}"), found))
                    .collect();
                if parts.len() < 2 {
                    return parts.pop();
                }
                let second = parts.swap_remove(1);
                let first = parts.swap_remove(0);
                let size = match (dragged, size) {
                    (Some(dragged), _) => dragged,
                    (None, Some(size)) => size.get(),
                    (None, None) => match &found.stage {
                        Some((stage, _)) if holds(&first, stage) => {
                            SplitSize::Second(SIDE_PANEL_WIDTH)
                        }
                        Some((stage, _)) if holds(&second, stage) => {
                            SplitSize::First(SIDE_PANEL_WIDTH)
                        }
                        _ => SplitSize::default(),
                    },
                };
                Some(DockSpecNode::Split {
                    key,
                    direction: *direction,
                    size,
                    first: Box::new(first),
                    second: Box::new(second),
                })
            }
            NodeKind::Pane {
                key,
                active,
                vertical,
                icons_only,
                sidebar,
                locked,
                bare,
                stage,
                hide_empty_bar,
                first_page_of,
                empty,
                entries,
            } => {
                let key = key.get(
                    &mut found.held_keys,
                    || match stage {
                        true => STAGE.to_owned(),
                        false => place.to_owned(),
                    },
                    stepped,
                );
                if first_page_of.is_some() {
                    let held = found.first_page.replace(key.clone());
                    assert!(
                        held.is_none(),
                        "the panes {held:?} and {key:?} of a dock are both the first page of a tab"
                    );
                }
                if empty.is_some() {
                    found.panes.insert(key.clone(), Rc::clone(node));
                }
                let listed = found.staged && !*stage;
                let off = found.off;
                let entries: Vec<DockSpecEntry> = entries
                    .items()
                    .iter()
                    .filter_map(|entry| self.entry(entry, &key, listed, found))
                    .collect();
                if entries.is_empty() && found.off > off && empty.is_none() {
                    return None;
                }
                let own = |entry: &DockSpecEntry| match entry {
                    DockSpecEntry::Tab(tab) => Some(*tab),
                    DockSpecEntry::Group { .. } => None,
                };
                if *stage
                    && found.stage.is_none()
                    && let Some(tab) = entries.iter().find_map(own)
                {
                    found.stage = Some((key.clone(), tab));
                }
                if found.staged && !*bare {
                    let panels: Vec<TabId> = entries.iter().filter_map(own).collect();
                    found.panels.extend(panels);
                }
                let active = active
                    .as_ref()
                    .map(|key| DockSpecEntry::Tab(self.mint(key)))
                    .and_then(|active| entries.iter().position(|entry| *entry == active))
                    .unwrap_or(0);
                Some(DockSpecNode::Pane(DockSpecPane {
                    area: (*locked || found.staged).then(|| key.clone()),
                    key,
                    entries,
                    active,
                    vertical: *vertical,
                    icons_only: *icons_only,
                    sidebar: *sidebar,
                    keep: empty.is_some() || *bare,
                    bare: *bare,
                    hide_empty_bar: *hide_empty_bar,
                    first_page_of: first_page_of.as_ref().map(|of| self.mint(of)),
                }))
            }
            NodeKind::Window { .. }
            | NodeKind::Dialog { .. }
            | NodeKind::Bar { .. }
            | NodeKind::Closed { .. }
            | NodeKind::Lifted { .. } => None,
        }
    }

    /// A tab with no id takes its title after its pane's key, stepped past any tab holding that. Where
    /// its pane's are `listed`, one that is turned off is none of the dock's.
    fn entry(
        &self,
        entry: &Rc<DockEntry>,
        pane: &str,
        listed: bool,
        found: &mut Found,
    ) -> Option<DockSpecEntry> {
        match &entry.kind {
            EntryKind::Tab {
                id,
                title,
                on_close,
                starts_shown,
                ..
            } => {
                let id = id.get(
                    &mut found.held_tabs,
                    || DockId::derived(format!("{pane}/{}", title.get_untracked())),
                    |base, next| DockId::derived(stepped(&base.key().to_owned(), next)),
                );
                let listed =
                    listed && on_close.is_none() && !title.with_untracked(String::is_empty);
                assert!(
                    listed || *starts_shown,
                    "nothing turns on the tab {id:?}, which starts turned off"
                );
                if listed {
                    let turned = self.inner().turned;
                    let shown = turned.with(|turned| turned.shown.get(id.key()).copied());
                    let on = shown.unwrap_or(*starts_shown);
                    found.listed.push((id.clone(), *title, on));
                    if !on {
                        found.off += 1;
                        return None;
                    }
                }
                let tab = self.mint(&id);
                // A key declared as a dialog is that dialog, not a tab, even when a pane lists
                // it as a tab too (a dialog stays a dialog; `a_dock_dialog_is_never_a_tab`), so
                // this is no mistake to assert on.
                if found.parts.contains_key(&tab) {
                    return None;
                }
                assert!(
                    !found.bars.contains_key(&tab),
                    "a dock tab is declared with the id {id:?} of a bar"
                );
                assert!(
                    found.tabs.insert(tab, Rc::clone(entry)).is_none(),
                    "two dock tabs are declared with the id {id:?}"
                );
                if let EntryKind::Tab { bare: true, .. } = &entry.kind {
                    found.bare.insert(tab);
                }
                Some(self.splice(tab, found).unwrap_or(DockSpecEntry::Tab(tab)))
            }
            EntryKind::Group {
                key,
                pinned,
                children,
                ..
            } => {
                found.groups.insert(key.clone(), Rc::clone(entry));
                let root = self.root(children, key, found)?;
                Some(DockSpecEntry::Group {
                    key: key.clone(),
                    kind: match pinned {
                        true => DockGroupKind::Pinned,
                        false => DockGroupKind::Documents,
                    },
                    root: Box::new(root),
                })
            }
        }
    }

    fn splice(&self, host: TabId, found: &mut Found) -> Option<DockSpecEntry> {
        let registry = Rc::clone(&self.inner().registry);
        let joined = registry.joined(host)?;
        let spec = joined.declaration.borrow().as_ref()?.spec.clone();
        let root = spec.main.as_ref()?;
        let root = self.foreign_node(host, &joined, root, found);
        let focus = spec.focus.map(|inner| self.mint_foreign(host, inner));
        for inner in &spec.see_through {
            let tab = self.mint_foreign(host, *inner);
            found.see_through.push(tab);
        }
        for (pane, of) in &spec.side_panes {
            let pane = self.mint_foreign(host, *pane);
            let of = self.mint_foreign(host, *of);
            found.side_panes.insert(pane, of);
        }
        for (tab, opens) in &spec.opens_in {
            let tab = self.mint_foreign(host, *tab);
            let opens = opens.map(|from| self.mint_foreign(host, from));
            found.opens_in.insert(tab, opens);
        }
        let dialogs = joined
            .declaration
            .borrow()
            .as_ref()
            .map(|declaration| declaration.dialogs.clone())
            .unwrap_or_default();
        for dialog in &dialogs {
            let tab = self.mint_foreign(host, dialog.tab);
            let parent = self.mint_foreign(host, dialog.parent);
            assert!(
                !found.dialogs.iter().any(|(held, _)| *held == tab),
                "a nested dock declares the dialog {:?} twice",
                dialog.tab
            );
            let Some(parts) = self.foreign_dialog(tab, &joined, dialog.tab, dialog) else {
                continue;
            };
            found.foreign.insert(tab, (Rc::clone(&joined), dialog.tab));
            found.dialogs.push((tab, parent));
            found.parts.insert(tab, parts);
        }
        let declared_bars = joined
            .declaration
            .borrow()
            .as_ref()
            .map(|declaration| declaration.bars.clone())
            .unwrap_or_default();
        for declared in &declared_bars {
            let bar = self.mint_foreign(host, declared.tab);
            let owner = declared
                .owner
                .map_or(host, |owner| self.mint_foreign(host, owner));
            assert!(
                !found.spec_bars.iter().any(|held| held.bar == bar),
                "a nested dock declares the bar {:?} twice",
                declared.tab
            );
            found
                .foreign
                .insert(bar, (Rc::clone(&joined), declared.tab));
            found.spec_bars.push(DockSpecBar {
                bar,
                owner: Some(owner),
                placement: declared.placement,
                hidden: false,
                home: None,
                display: None,
            });
        }
        for window in &spec.windows {
            let root = window
                .root
                .as_ref()
                .map(|root| self.foreign_node(host, &joined, root, found));
            found.windows.push(DockSpecWindow {
                key: format!("{}{}", joined_prefix(host), window.key),
                opens: window.opens,
                placed: window.placed.clone(),
                hidden: window.hidden,
                root,
            });
        }
        found.hosts.push((host, root.clone(), focus));
        Some(DockSpecEntry::Group {
            key: joined_key(host),
            kind: DockGroupKind::Pinned,
            root: Box::new(root),
        })
    }

    fn foreign_node(
        &self,
        host: TabId,
        joined: &Rc<Joined>,
        node: &DockSpecNode,
        found: &mut Found,
    ) -> DockSpecNode {
        let prefix = joined_prefix(host);
        match node {
            DockSpecNode::Split {
                key,
                direction,
                size,
                first,
                second,
            } => DockSpecNode::Split {
                key: format!("{prefix}{key}"),
                direction: *direction,
                size: *size,
                first: Box::new(self.foreign_node(host, joined, first, found)),
                second: Box::new(self.foreign_node(host, joined, second, found)),
            },
            DockSpecNode::Pane(pane) => {
                let entries = pane
                    .entries
                    .iter()
                    .map(|entry| match entry {
                        DockSpecEntry::Tab(inner) => {
                            let tab = self.mint_foreign(host, *inner);
                            found.foreign.insert(tab, (Rc::clone(joined), *inner));
                            self.splice(tab, found).unwrap_or(DockSpecEntry::Tab(tab))
                        }
                        DockSpecEntry::Group { key, kind, root } => {
                            let root = self.foreign_node(host, joined, root, found);
                            // A group in place of a tab of the joined dock is keyed by that
                            // tab's id here, so it stands for the tab as any joined dock does.
                            let key = match joined_host(key) {
                                Some(inner) => {
                                    let tab = self.mint_foreign(host, inner);
                                    found.foreign.insert(tab, (Rc::clone(joined), inner));
                                    found.hosts.push((tab, root.clone(), None));
                                    joined_key(tab)
                                }
                                None => format!("{prefix}{key}"),
                            };
                            DockSpecEntry::Group {
                                key,
                                kind: *kind,
                                root: Box::new(root),
                            }
                        }
                    })
                    .collect();
                DockSpecNode::Pane(DockSpecPane {
                    key: format!("{prefix}{}", pane.key),
                    entries,
                    area: pane.area.as_ref().map(|area| format!("{prefix}{area}")),
                    first_page_of: pane.first_page_of.map(|of| self.mint_foreign(host, of)),
                    ..pane.clone()
                })
            }
        }
    }
}

struct DeclaredBar {
    id: DockId,
    /// The one it starts out as (`DockDeclaredBar::like`).
    like: Option<TabId>,
    title: Option<Memo<String>>,
    content: BuildFn<NodeId>,
}

struct Found {
    foreign: HashMap<TabId, (Rc<Joined>, TabId)>,
    hosts: Vec<(TabId, DockSpecNode, Option<TabId>)>,
    windows: Vec<DockSpecWindow>,
    tabs: HashMap<TabId, Rc<DockEntry>>,
    panes: HashMap<String, Rc<DockNode>>,
    groups: HashMap<String, Rc<DockEntry>>,
    dialogs: Vec<(TabId, TabId)>,
    parts: HashMap<TabId, DialogParts>,
    bars: HashMap<TabId, DeclaredBar>,
    spec_bars: Vec<DockSpecBar>,
    closed: Vec<(TabId, ClosedParts)>,
    lifted: Vec<(TabId, u64, ClosedParts)>,
    see_through: Vec<TabId>,
    side_panes: BTreeMap<TabId, TabId>,
    opens_in: BTreeMap<TabId, DockOpensIn<TabId>>,
    /// Whether the dock has a stage, which locks every pane and makes its tabs panels.
    staged: bool,
    /// The stage's pane and its tab.
    stage: Option<(String, TabId)>,
    /// The pane of the first page of a tab.
    first_page: Option<String>,
    /// The tabs whose bodies are the standard panel, and those that opted out.
    panels: HashSet<TabId>,
    bare: HashSet<TabId>,
    /// The containers' and tabs' keys held so far this pass (`Keyed::get`).
    held_keys: HashSet<String>,
    held_tabs: HashSet<DockId>,
    /// The panes the menu turns on and off, whether each is on, and how many are not.
    listed: Vec<(DockId, Memo<String>, bool)>,
    off: usize,
}

impl Default for Found {
    fn default() -> Self {
        Self {
            bars: HashMap::default(),
            spec_bars: Vec::new(),
            closed: Vec::new(),
            lifted: Vec::new(),
            foreign: HashMap::default(),
            hosts: Vec::new(),
            windows: Vec::new(),
            tabs: HashMap::default(),
            panes: HashMap::default(),
            groups: HashMap::default(),
            dialogs: Vec::new(),
            parts: HashMap::default(),
            see_through: Vec::new(),
            first_page: None,
            side_panes: BTreeMap::new(),
            opens_in: BTreeMap::new(),
            staged: false,
            stage: None,
            panels: HashSet::default(),
            bare: HashSet::default(),
            held_keys: HashSet::default(),
            held_tabs: HashSet::default(),
            listed: Vec::new(),
            off: 0,
        }
    }
}

impl PartialEq for Found {
    fn eq(&self, _: &Self) -> bool {
        false
    }
}

/// Whether a declared node is, or holds, the stage, shown or not.
fn staged(node: &DockNode) -> bool {
    match &node.kind {
        NodeKind::Pane { stage: true, .. } => true,
        NodeKind::Split { children, .. } => children.items().iter().any(|node| staged(node)),
        NodeKind::Pane { .. }
        | NodeKind::Window { .. }
        | NodeKind::Dialog { .. }
        | NodeKind::Bar { .. }
        | NodeKind::Closed { .. }
        | NodeKind::Lifted { .. } => false,
    }
}

/// A derived key some node already holds, stepped: `0.1#1`, `0.1#2`.
fn stepped(base: &String, next: usize) -> String {
    format!("{base}#{next}")
}

/// Holds every key a declared node was given or already keeps, before any is derived, so a node
/// that appears in front of one keeping a derived key derives another.
fn hold_keys(node: &DockNode, found: &mut Found) {
    let nodes = |children: &Run<DockNode>, found: &mut Found| {
        for child in children.items().iter() {
            hold_keys(child, found);
        }
    };
    match &node.kind {
        NodeKind::Split { key, children, .. } => {
            found.held_keys.extend(key.known());
            nodes(children, found);
        }
        NodeKind::Pane { key, entries, .. } => {
            found.held_keys.extend(key.known());
            for entry in entries.items().iter() {
                match &entry.kind {
                    EntryKind::Tab { id, .. } => found.held_tabs.extend(id.known()),
                    EntryKind::Group { children, .. } => nodes(children, found),
                }
            }
        }
        NodeKind::Window { children, .. } => nodes(children, found),
        NodeKind::Dialog { .. }
        | NodeKind::Bar { .. }
        | NodeKind::Closed { .. }
        | NodeKind::Lifted { .. } => {}
    }
}

/// Whether the spec node is, or holds, the pane `key`.
fn holds(node: &DockSpecNode, key: &str) -> bool {
    match node {
        DockSpecNode::Split { first, second, .. } => holds(first, key) || holds(second, key),
        DockSpecNode::Pane(pane) => pane.key == key,
    }
}

impl Found {
    /// The tabs that open once they are asked for.
    fn unopened(&self) -> impl Iterator<Item = (TabId, ClosedParts)> {
        let lifted = self.lifted.iter().map(|(tab, _, parts)| (*tab, *parts));
        self.closed.iter().copied().chain(lifted)
    }

    /// What the frame's menu turns on and off: a bar only while its tab is there.
    fn listed(&self) -> Vec<Listed> {
        let panes = self.listed.iter().map(|(id, title, on)| Listed {
            id: id.clone(),
            title: title.get(),
            kind: ListedKind::Pane { on: *on },
        });
        let bars = self.spec_bars.iter().filter_map(|bar| {
            let declared = self.bars.get(&bar.bar)?;
            let title = declared.title?.get();
            let there = |owner| self.tabs.contains_key(&owner);
            (bar.owner.is_none_or(there) && !title.is_empty()).then(|| Listed {
                id: declared.id.clone(),
                title,
                kind: ListedKind::Bar(bar.bar),
            })
        });
        panes.chain(bars).collect()
    }

    fn panel(&self, tab: TabId) -> bool {
        self.panels.contains(&tab) && !self.bare.contains(&tab)
    }

    fn live_parts(&self, tab: TabId) -> Option<DialogParts> {
        self.parts.get(&tab).filter(|parts| parts.alive()).cloned()
    }

    fn declared_tabs(&self) -> Vec<DockDeclaredTab> {
        self.tabs
            .iter()
            .filter_map(|(tab, entry)| match &entry.kind {
                EntryKind::Tab {
                    declared,
                    id,
                    title,
                    icon,
                    picture,
                    unread,
                    on_close,
                    on_add,
                    starts_shown,
                    may_rename,
                    back_closes,
                    path,
                    may_fullscreen,
                    may_hide,
                    group,
                    notice,
                    ..
                } if declared.is_alive() => Some(DockDeclaredTab {
                    tab: *tab,
                    key: id.keyed().key().to_owned(),
                    title: title.get(),
                    icon: icon.get(),
                    picture: picture.get(),
                    unread: unread.get(),
                    closable: on_close.is_some() || !starts_shown,
                    adds: on_add.is_some(),
                    may_rename: may_rename.get(),
                    back_closes: back_closes.get(),
                    path: path.get(),
                    group: group.get(),
                    notice: notice.get(),
                    may_fullscreen: may_fullscreen.get(),
                    may_hide: *may_hide,
                }),
                EntryKind::Tab { .. } | EntryKind::Group { .. } => None,
            })
            .collect()
    }

    fn declared_groups(&self) -> Vec<DockDeclaredGroup> {
        self.groups
            .iter()
            .filter_map(|(key, entry)| match &entry.kind {
                EntryKind::Group {
                    declared,
                    title: Some(title),
                    ..
                } if declared.is_alive() => Some(DockDeclaredGroup {
                    key: key.clone(),
                    title: title.get(),
                }),
                _ => None,
            })
            .collect()
    }

    fn own_keys(&self) -> Vec<(TabId, String)> {
        let mut keys: Vec<(TabId, String)> = self
            .tabs
            .iter()
            .filter_map(|(tab, entry)| match &entry.kind {
                EntryKind::Tab { id, .. } => Some((*tab, id.keyed().key().to_owned())),
                EntryKind::Group { .. } => None,
            })
            .chain(
                self.bars
                    .iter()
                    .map(|(tab, bar)| (*tab, bar.id.key().to_owned())),
            )
            .collect();
        keys.sort();
        keys
    }

    fn declared_dialogs(&self) -> Vec<(DockDeclaredDialog, bool)> {
        self.dialogs
            .iter()
            .filter_map(|(tab, parent)| {
                let parts = self.live_parts(*tab)?;
                Some((
                    DockDeclaredDialog {
                        tab: *tab,
                        key: String::new(),
                        parent: *parent,
                        title: parts.title.get(),
                        notice: parts.notice.get(),
                        icon: parts.icon.get(),
                        size: parts.size.get(),
                        modal: parts.modal.get(),
                        closable: parts.on_close.is_some(),
                    },
                    !self.foreign.contains_key(tab),
                ))
            })
            .collect()
    }

    fn content(&self, tab: TabId) -> Option<BuildFn<NodeId>> {
        match &self.tabs.get(&tab)?.kind {
            EntryKind::Tab { content, .. } => Some(*content),
            EntryKind::Group { .. } => None,
        }
    }

    fn on_close(&self, tab: TabId) -> Option<Callback<()>> {
        match &self.tabs.get(&tab)?.kind {
            EntryKind::Tab { on_close, .. } => *on_close,
            EntryKind::Group { .. } => None,
        }
    }

    fn on_add(&self, tab: TabId) -> Option<Callback<()>> {
        match &self.tabs.get(&tab)?.kind {
            EntryKind::Tab { on_add, .. } => *on_add,
            EntryKind::Group { .. } => None,
        }
    }

    fn on_rename(&self, tab: TabId) -> Option<Callback<String>> {
        match &self.tabs.get(&tab)?.kind {
            EntryKind::Tab { on_rename, .. } => Some(*on_rename),
            EntryKind::Group { .. } => None,
        }
    }

    fn on_path(&self, tab: TabId) -> Option<Callback<usize>> {
        match &self.tabs.get(&tab)?.kind {
            EntryKind::Tab { on_path, .. } => *on_path,
            EntryKind::Group { .. } => None,
        }
    }

    fn empty(&self, key: &str) -> Option<BuildFn<NodeId>> {
        match &self.panes.get(key)?.kind {
            NodeKind::Pane { empty, .. } => *empty,
            _ => None,
        }
    }
}

fn place_foreign(
    registry: &Rc<Registry>,
    joined: &Rc<Joined>,
    tab: TabId,
    inner: TabId,
) -> Option<NodeId> {
    let bodies = joined.bodies.borrow().clone();
    let scope = bodies.as_ref().and_then(|bodies| bodies.scope.child())?;
    let control = use_context::<DockTabControl>();
    let bar = use_context::<DockBarControl>();
    let menu = use_context::<DockTabMenu>();
    let layout = use_context::<DialogLayout>();
    let registry = Rc::clone(registry);
    let placed = scope.run(|| {
        if let Some(control) = control {
            control.provide();
        }
        if let Some(bar) = bar {
            provide_context(bar);
        }
        if let Some(menu) = menu {
            provide_context(menu);
        }
        if let Some(layout) = layout {
            provide_context(layout);
        }
        provide_context(DockJoin::new(tab, registry));
        bodies.map(|bodies| bodies.body.call(inner))
    });
    on_cleanup(move || drop(scope));
    placed
}

/// `layout` is the caller's handle on the dock, for a caller that reads it, shows tabs by key or
/// saves it; left out, the dock makes its own. The dock starts focused on `focus`, else on its
/// stage, else on its first pane.
///
/// The menu of the frame around it lists its tool bars that have a title, and, where it has a stage,
/// its panes beside that, in one submenu that turns each on and off; so does the command palette
/// (`dock.show.<id>`). One turned off gives up its room. Which are is saved with the layout.
#[component]
pub fn Docking(
    layout: Option<AnyDockingLayout>,
    focus: Option<DockId>,
    children: Children<DockNode>,
) -> NodeId {
    let layout = layout.unwrap_or_else(AnyDockingLayout::new);
    let nodes = children.into_run();
    let found = create_signal(Rc::new(Found::default()));
    let on_close = Callback::new(move |tab: TabId| {
        let close = found.with_untracked(|found| match found.foreign.get(&tab) {
            Some((joined, inner)) => Err((Rc::clone(joined), *inner)),
            None => Ok(found
                .on_close(tab)
                .or_else(|| found.live_parts(tab).and_then(|parts| parts.on_close))),
        });
        match close {
            Ok(Some(close)) => close.call(()),
            // One listed, that starts turned off or that back closes, is turned off.
            Ok(None) => {
                if let Some(id) = layout.id_of(tab) {
                    layout.turn(&id, false);
                }
            }
            Err((joined, inner)) => joined.tell(DockHostEvent::Close(inner)),
        }
    });
    let body = RenderFn::new(move |tab: TabId| {
        let bar = |found: &Rc<Found>| {
            let bar = found.bars.get(&tab)?;
            Some((bar.title.is_some(), bar.content))
        };
        if let Some((listed, content)) = found.with_untracked(bar) {
            if let Some(control) = use_context::<DockBarControl>().filter(|_| listed) {
                provide_context(control.hiding());
            }
            return content.call();
        }
        if let Some((content, panel)) =
            found.with_untracked(|found| Some((found.content(tab)?, found.panel(tab))))
        {
            return match panel {
                true => view! {
                    <DockPanel content />
                },
                false => content.call(),
            };
        }
        let dialog = found.with_untracked(|found| found.live_parts(tab).map(|parts| parts.content));
        match dialog {
            Some(dialog) => dialog.call(),
            None => view! {
                <Frame />
            },
        }
    });
    let slot = use_context::<DockHostSlot>();
    let joined = use_dock_join().and_then(|join| join.claim());
    let (link, nests, local) = match joined {
        Some(link) => (link, false, false),
        None => {
            let slot = slot.expect("a Docking is built under a DockHost or inside a dock's tab");
            let link = slot
                .claim()
                .expect("a DockHost hosts one Docking; give each Docking a DockHost of its own");
            (link, true, slot.is_local())
        }
    };
    let keeper = match nests {
        true => use_context::<DockKeeper>().and_then(|keeper| keeper.claim()),
        false => None,
    };
    *layout.inner().host.borrow_mut() = Some(Rc::clone(&link));
    let registry = Rc::clone(&layout.inner().registry);
    *registry.host.borrow_mut() = Some(Rc::clone(&link));
    if layout.state.with_untracked(DockState::is_seeded) {
        link.request(DockRequest::Restore(layout.state.get_untracked()));
    }
    let hosted = link.hosted();
    create_effect(move || {
        let hosted = hosted.get();
        untrack(|| layout.mirror(hosted));
    });
    let spec = create_signal(None::<DockSpec>);
    let changed = registry.changed;
    let laying = create_trigger();
    let laid = Rc::clone(&registry);
    let respec = move || {
        let items = nodes.items();
        let mut held = Found::default();
        let declared = layout.spec(&items, focus.as_ref(), &mut held);
        let dialogs = held.dialogs.clone();
        let hosts: Vec<TabId> = held.hosts.iter().map(|(host, _, _)| *host).collect();
        let unopened: Vec<TabId> = held.unopened().map(|(tab, _)| tab).collect();
        untrack(|| {
            let listed = held.listed();
            layout.inner().listed.replace(listed);
            found.set(Rc::new(held));
            layout.declared(&declared, &dialogs, &hosts, &unopened);
            spec.set(Some(declared));
            if laid.lays() {
                laying.notify();
            }
        });
    };
    let respec = Rc::new(respec);
    let specs = Rc::clone(&respec);
    create_effect(move || {
        layout.restores.track();
        if nests {
            changed.track();
        }
        specs();
    });
    list(layout, move || found.with(|found| found.listed()));
    let declaring = Rc::clone(&link);
    create_effect(move || {
        laying.track();
        let Some(spec) = spec.get() else {
            return;
        };
        let declaration = layout.declaration(spec, found);
        untrack(|| declaring.declare(declaration));
    });
    link.listen(Callback::new(move |event: DockHostEvent| match event {
        DockHostEvent::Close(tab) => on_close.call(tab),
        DockHostEvent::Add(tab) => {
            let found = found.get_untracked();
            match found.foreign.get(&tab) {
                Some((joined, inner)) => joined.tell(DockHostEvent::Add(*inner)),
                None => {
                    if let Some(add) = found.on_add(tab) {
                        add.call(());
                    }
                }
            }
        }
        DockHostEvent::Rename(tab, name) => {
            let found = found.get_untracked();
            match found.foreign.get(&tab) {
                Some((joined, inner)) => joined.tell(DockHostEvent::Rename(*inner, name)),
                None => {
                    if let Some(rename) = found.on_rename(tab) {
                        rename.call(name);
                    }
                }
            }
        }
        DockHostEvent::GoTo(tab, place) => {
            let found = found.get_untracked();
            match found.foreign.get(&tab) {
                Some((joined, inner)) => joined.tell(DockHostEvent::GoTo(*inner, place)),
                None => {
                    if let Some(go) = found.on_path(tab) {
                        go.call(place);
                    }
                }
            }
        }
        DockHostEvent::Open(tab) => {
            let open = found.with_untracked(|found| {
                let mut unopened = found.unopened();
                unopened
                    .find(|(held, _)| *held == tab)
                    .map(|(_, held)| held.on_open)
            });
            if let Some(open) = open {
                open.call(());
            }
        }
    }));
    let emptying = Rc::clone(&registry);
    let empty = RenderFn::new(move |key: String| {
        if let Some((host, rest)) = key.split_once('/')
            && let Some(host) = joined_host(host)
        {
            let bodies = emptying.joined(host)?.bodies.borrow().clone()?;
            return bodies.empty.call(rest.to_owned());
        }
        if let Some(empty) = found.with_untracked(|found| found.empty(&key)) {
            return Some(empty.call());
        }
        let declared = {
            let key = key.clone();
            create_memo(move || found.with(|found| found.empty(&key).is_some()))
        };
        Some(
            view! {
                <Show
                    value={declared}
                    fallback={|| view! {
                        <Frame />
                    }}
                >|| {
                    found
                    .with_untracked(|found| found.empty(&key))
                    .expect("the empty view is only shown while it is declared")
                    .call()
                }</Show>
            }
            .into_child(),
        )
    });
    let placing = Rc::clone(&registry);
    let body = match nests {
        false => body,
        true => RenderFn::new(move |tab: TabId| {
            let foreign = found.with_untracked(|found| found.foreign.get(&tab).cloned());
            match foreign {
                Some((joined, inner)) => place_foreign(&placing, &joined, tab, inner)
                    .unwrap_or_else(|| {
                        view! {
                            <Frame />
                        }
                    }),
                None => {
                    provide_context(DockJoin::new(tab, Rc::clone(&placing)));
                    body.call(tab)
                }
            }
        }),
    };
    layout.inner().place.set(Some(body));
    let hosts = create_memo(move || {
        found.with(|found| {
            found
                .hosts
                .iter()
                .map(|(host, _, _)| *host)
                .collect::<Vec<_>>()
        })
    });
    if let Some(scope) = owner_scope() {
        link.place(DockBodies {
            scope,
            body,
            empty,
            lent: RenderFn::new(|_: TabId| None),
            shows: Callback::new(|_| {}),
            hosts,
        });
    }
    if let Some(keep) = keeper {
        let turned = layout.inner().turned;
        let declaring = Rc::clone(&link);
        let restore = Callback::new(move |kept: DockTurned| {
            turned.set(kept);
            respec();
            if let Some(spec) = spec.get_untracked() {
                declaring.declare(layout.declaration(spec, found));
            }
        });
        let turned = DockTurnedKept {
            turned: turned.read_only(),
            restore,
        };
        let kept = local.then(|| DockKept {
            layout: create_memo(move || {
                hosted.with(|hosted| match hosted {
                    Some(hosted) => hosted.state.clone(),
                    None => layout.state_snapshot(),
                })
            }),
            keys: create_memo(move || found.with(|found| found.own_keys())),
            restore: Callback::new(move |state: DockState| layout.keep_state(state)),
        });
        keep(turned, kept);
    }
    let inner = layout.inner;
    let withdrawing = Rc::clone(&link);
    on_cleanup(move || {
        withdrawing.withdraw();
        if let Some(inner) = inner.try_value() {
            *inner.host.borrow_mut() = None;
            inner.registry.host.borrow_mut().take();
            if inner.hosted.is_alive() {
                inner.hosted.set(None);
            }
        }
    });
    link.view().unwrap_or_else(|| {
        view! {
            <Frame />
        }
    })
}
