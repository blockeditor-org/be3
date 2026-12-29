use be_lib_stable_hash::HashMap;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use beui_dock_state::{
    DockBarPane, DockBarPlacement, DockMapping, DockMode, DockSpec, DockSpecNode, DockState, TabId,
    is_made, joined_host, joined_key, joined_prefix,
};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Image;
use beui_view::types::icons::Glyph;
use beui_view::types::{Pos2, Rect, Vec2};

#[derive(Clone, Debug, PartialEq)]
pub struct DockDeclaration {
    pub spec: DockSpec,
    pub tabs: Vec<DockDeclaredTab>,
    pub dialogs: Vec<DockDeclaredDialog>,
    pub bars: Vec<DockDeclaredBar>,
    pub groups: Vec<DockDeclaredGroup>,
    pub hosts: Vec<DockDeclaredHost>,
    /// The tabs closed before that can be opened again (`DockClosedTab`), in the order they show.
    pub closed: Vec<DockDeclaredClosed>,
    /// The layout the dock takes with the declaration, whatever it was, where whoever declares it
    /// has it from the docks' owners, counted from 1: it takes each once.
    pub arranged: Option<(u64, DockState)>,
}

impl DockDeclaration {
    /// Every tab the dock describes: its own, then those that host joined docks.
    pub fn described(&self) -> impl Iterator<Item = &DockDeclaredTab> {
        self.tabs
            .iter()
            .chain(self.hosts.iter().map(|host| &host.tab))
    }

    pub fn tab(&self, tab: TabId) -> Option<&DockDeclaredTab> {
        self.described().find(|declared| declared.tab == tab)
    }

    pub fn dialog(&self, tab: TabId) -> Option<&DockDeclaredDialog> {
        self.dialogs.iter().find(|declared| declared.tab == tab)
    }

    pub fn bar(&self, tab: TabId) -> Option<&DockDeclaredBar> {
        self.bars.iter().find(|declared| declared.tab == tab)
    }

    pub fn host(&self, tab: TabId) -> Option<&DockDeclaredHost> {
        self.hosts.iter().find(|declared| declared.tab.tab == tab)
    }

    pub fn group_title(&self, key: &str) -> Option<&str> {
        self.groups
            .iter()
            .find(|declared| declared.key == key)
            .map(|declared| declared.title.as_str())
    }
}

/// `owner` is `None` for a dock bar: the root gives it to the hosting tab. `kind` is what the root
/// places bars by: the declaring dock's `key()` in-process, `{block type}/{key}` across apps, so the
/// same bar of every instance of an editor shares one placement. `placement` and `pane`
/// (`DockState::place_bar_on`) are where it starts, and `display` a dock bar's home
/// (`DockState::bar_display`).
#[derive(Clone, Debug, PartialEq)]
pub struct DockDeclaredBar {
    pub tab: TabId,
    pub key: String,
    pub kind: String,
    pub owner: Option<TabId>,
    pub placement: DockBarPlacement,
    pub pane: Option<TabId>,
    pub display: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DockDeclaredTab {
    pub tab: TabId,
    pub key: String,
    pub title: String,
    pub icon: Option<Glyph>,
    pub picture: Option<Image>,
    pub closable: bool,
    /// Another document may be added beside it (`DockTab`'s `on_add`).
    pub adds: bool,
    pub back_closes: bool,
    /// An unread count shown beside the title as a badge; zero shows none.
    pub unread: u32,
    /// Whose windows a key goes through together (`DockTab`'s `group`).
    pub group: Option<String>,
    /// Shown in place of the title while there is one.
    pub notice: Option<String>,
    /// The tab's menu offers full screen.
    pub may_fullscreen: bool,
    /// The menu offers to hide the tab's floating window, as something lists it then.
    pub may_hide: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DockDeclaredDialog {
    pub tab: TabId,
    pub key: String,
    pub parent: TabId,
    pub title: String,
    pub notice: Option<String>,
    pub icon: Option<Glyph>,
    pub size: Vec2,
    pub modal: bool,
    pub dismiss_on_outside_press: bool,
    pub closable: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DockDeclaredGroup {
    pub key: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DockDeclaredHost {
    pub tab: DockDeclaredTab,
    pub root: DockSpecNode,
    pub focus: Option<TabId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DockHosted {
    pub state: DockState,
    pub tabs: Vec<TabId>,
    pub focused: Option<TabId>,
    pub shown: Option<TabId>,
    pub visible: Vec<TabId>,
    pub fullscreen: Option<TabId>,
    pub mode: DockMode,
    pub covers: Vec<(TabId, Rect)>,
    /// The displays it is on, the first first: for the dock hosted itself, not one joined to a tab
    /// of it.
    pub areas: Vec<DockHostedArea>,
    /// Where the floating window of each tab in one is, for the dock hosted itself as `areas` are:
    /// a joined one hears nothing of the moves of the window it is in.
    pub windows: Vec<(TabId, DockWindowPlace)>,
    /// The display the pointer is on, over whatever is shown there, for the dock hosted itself.
    pub pointed: Option<u32>,
    /// The tab the user was last called back to (a modal dialog, by a press on what it blocks),
    /// and how many calls there were.
    pub called: Option<(TabId, u64)>,
}

/// A display a dock is on.
#[derive(Clone, Debug, PartialEq)]
pub struct DockHostedArea {
    /// The display's number, by which a window's place names it.
    pub display: u32,
    /// What the host knows the display by, whatever its number is by then: empty where it has none.
    pub name: String,
    /// What the dock's own docked bars leave of it, from its corner.
    pub rect: Rect,
}

impl DockHosted {
    /// The display the dock's own bar `bar` is on; `None` while it is on none there.
    pub fn bar_display(&self, bar: TabId) -> Option<u32> {
        let names: Vec<String> = self.areas.iter().map(|area| area.name.clone()).collect();
        let at = self.state.bar_display(bar, &names)?;
        Some(self.areas.get(at)?.display)
    }
}

/// Where a floating window of a dock is, or is to go. Displays count from 0 in the order the host
/// lists them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DockWindowPlace {
    Hidden,
    /// Filling a part of what the bars leave of the display.
    Snapped {
        snap: DockSnap,
        display: u32,
    },
    /// At `rect`, from the display's corner.
    At {
        rect: Rect,
        display: u32,
    },
}

impl DockWindowPlace {
    /// The display a window there shows on.
    pub fn display(self) -> Option<u32> {
        match self {
            Self::Hidden => None,
            Self::Snapped { display, .. } | Self::At { display, .. } => Some(display),
        }
    }

    /// The same place on the display `on`.
    pub fn on_display(self, on: u32) -> Self {
        match self {
            Self::Hidden => Self::Hidden,
            Self::Snapped { snap, .. } => Self::Snapped { snap, display: on },
            Self::At { rect, .. } => Self::At { rect, display: on },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DockSnap {
    Left,
    Right,
    Fill,
}

impl DockSnap {
    /// The part of `area` it fills.
    pub fn rect(self, area: Rect) -> Rect {
        let middle = (area.min.x + area.width() / 2.0).round();
        match self {
            Self::Left => Rect::from_min_max(area.min, Pos2::new(middle, area.max.y)),
            Self::Right => Rect::from_min_max(Pos2::new(middle, area.min.y), area.max),
            Self::Fill => area,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum DockRequest {
    /// Shows a tab as one gone to: back does what it did there before.
    Show(TabId),
    /// Shows a tab as one opened from the other, else from the tab shown, which back returns to
    /// (`DockState::open`).
    Open(TabId, Option<TabId>),
    /// Gives a tab the keyboard, once it shows.
    GiveKeyboard(TabId),
    Restore(DockState),
    Fullscreen(Option<TabId>),
    PlaceBar(TabId, Option<DockBarPlacement>),
    MoveBar(TabId, DockBarMove),
    HideBar(TabId, bool),
    /// Puts the floating window holding the tab at a place, showing it unless the place is
    /// `Hidden`.
    PlaceWindow(TabId, DockWindowPlace),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockBarMove {
    pub at: Pos2,
    pub stage: DockDragStage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DockDragStage {
    Move,
    Drop,
    Cancel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DockDeclaredClosed {
    pub tab: TabId,
    pub title: String,
    pub icon: Option<Glyph>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DockHostEvent {
    Close(TabId),
    /// The person asks to add a document beside this one (`DockDeclaredTab::adds`).
    Add(TabId),
    /// The person opens a tab closed before again (`DockDeclaration::closed`).
    Reopen(TabId),
}

#[derive(Clone)]
pub struct DockBodies {
    pub scope: ScopeContext,
    pub body: RenderFn<TabId, NodeId>,
    pub empty: RenderFn<String, Option<NodeId>>,
    pub hosts: Memo<Vec<TabId>>,
}

/// The seam every `Docking` declares through, plain data both ways. A host only ever sees one
/// declaration: nested docks are spliced in by the client.
///
/// `withdraw` takes back only the declaration; the bodies `place` gave and the `listen` callback stay
/// until the claiming scope ends, so a dock torn down and rebuilt is hosted again with the same
/// bodies.
pub trait DockHostLink {
    fn declare(&self, declaration: DockDeclaration);
    fn hosted(&self) -> Memo<Option<DockHosted>>;
    fn request(&self, request: DockRequest);
    fn listen(&self, events: Callback<DockHostEvent>);
    fn place(&self, bodies: DockBodies);
    fn withdraw(&self);
    fn view(&self) -> Option<NodeId> {
        None
    }
}

/// The context a `Docking` not inside another dock's tab declares through; a `Docking` with neither
/// a slot nor a `DockJoin` panics. `local` is a `DockHost`'s slot, which draws the dock in place of
/// the `Docking`; `new` is a platform's, which draws nothing there and hosts the dock elsewhere.
#[derive(Clone)]
pub struct DockHostSlot {
    link: Rc<dyn DockHostLink>,
    claimed: Rc<Cell<bool>>,
    asked: Rc<Cell<bool>>,
    local: bool,
}

impl DockHostSlot {
    pub fn new(link: Rc<dyn DockHostLink>) -> Self {
        Self {
            link,
            claimed: Rc::default(),
            asked: Rc::default(),
            local: false,
        }
    }

    pub fn local(link: Rc<dyn DockHostLink>) -> Self {
        Self {
            local: true,
            ..Self::new(link)
        }
    }

    pub fn is_local(&self) -> bool {
        self.local
    }

    pub fn asked(&self) -> bool {
        self.asked.get()
    }

    pub fn is_claimed(&self) -> bool {
        self.claimed.get()
    }

    pub fn claim(&self) -> Option<Rc<dyn DockHostLink>> {
        self.asked.set(true);
        if self.claimed.replace(true) {
            return None;
        }
        let claimed = Rc::clone(&self.claimed);
        on_cleanup(move || claimed.set(false));
        Some(Rc::clone(&self.link))
    }
}

#[derive(Clone, Copy)]
pub struct DockKept {
    pub layout: Memo<DockState>,
    pub keys: Memo<Vec<(TabId, String)>>,
    pub restore: Callback<DockState>,
}

/// Saves the layout of the first `Docking` below it that joins no other dock, which claims it. It
/// is handed what that dock's `DockHost` holds, or `None` where the platform hosts the dock
/// elsewhere (`DockHostSlot::new`), whose layout the platform knows. be-sdk-beui provides one in
/// every editor's frame; an owner that saves its dock itself provides `DockKeeper::none()` above
/// it.
#[derive(Clone)]
pub struct DockKeeper {
    keep: Option<Rc<dyn Fn(Option<DockKept>)>>,
    claimed: Rc<Cell<bool>>,
}

impl DockKeeper {
    pub fn new(keep: impl Fn(Option<DockKept>) + 'static) -> Self {
        Self {
            keep: Some(Rc::new(keep)),
            claimed: Rc::default(),
        }
    }

    pub fn none() -> Self {
        Self {
            keep: None,
            claimed: Rc::default(),
        }
    }

    pub(crate) fn claim(&self) -> Option<Rc<dyn Fn(Option<DockKept>)>> {
        if self.claimed.replace(true) {
            return None;
        }
        let claimed = Rc::clone(&self.claimed);
        on_cleanup(move || claimed.set(false));
        self.keep.clone()
    }
}

#[derive(Default)]
pub(crate) struct Joined {
    pub(crate) declaration: RefCell<Option<DockDeclaration>>,
    pub(crate) bodies: RefCell<Option<DockBodies>>,
    pub(crate) events: RefCell<Option<Callback<DockHostEvent>>>,
    pub(crate) pending: RefCell<Option<DockState>>,
    /// The layout declared last that the dock around this one has yet to declare as part of its own.
    laid: RefCell<Option<DockState>>,
    /// The count of the layout last declared (`DockDeclaration::arranged`).
    arranged: Cell<u64>,
}

impl Joined {
    pub(crate) fn tell(&self, event: DockHostEvent) {
        let events = *self.events.borrow();
        if let Some(events) = events {
            events.call(event);
        }
    }
}

#[derive(Default)]
pub(crate) struct Foreign {
    outer: HashMap<(TabId, TabId), TabId>,
    inner: HashMap<TabId, (TabId, TabId)>,
}

impl Foreign {
    pub(crate) fn outer(&self, host: TabId, inner: TabId) -> Option<TabId> {
        self.outer.get(&(host, inner)).copied()
    }

    pub(crate) fn inner(&self, outer: TabId) -> Option<(TabId, TabId)> {
        self.inner.get(&outer).copied()
    }

    pub(crate) fn contains(&self, outer: TabId) -> bool {
        self.inner.contains_key(&outer)
    }

    pub(crate) fn newest(&self) -> u64 {
        self.inner.keys().map(|tab| tab.value()).max().unwrap_or(0)
    }

    pub(crate) fn insert(&mut self, host: TabId, inner: TabId, outer: TabId) {
        self.outer.insert((host, inner), outer);
        self.inner.insert(outer, (host, inner));
    }

    pub(crate) fn retain(&mut self, kept: impl Fn(TabId) -> bool) {
        self.inner.retain(|outer, _| kept(*outer));
        self.outer.retain(|_, outer| kept(*outer));
    }
}

pub(crate) struct Registry {
    pub(crate) changed: Trigger,
    pub(crate) joins: RefCell<HashMap<TabId, Rc<Joined>>>,
    pub(crate) foreign: RefCell<Foreign>,
    pub(crate) state: Signal<DockState>,
    pub(crate) above: Signal<Option<DockHosted>>,
    pub(crate) host: RefCell<Option<Rc<dyn DockHostLink>>>,
}

impl Registry {
    pub(crate) fn bump(&self) {
        self.changed.notify();
    }

    pub(crate) fn joined(&self, host: TabId) -> Option<Rc<Joined>> {
        self.joins.borrow().get(&host).cloned()
    }

    pub(crate) fn keep_joined(&self) {
        let joins: Vec<(TabId, Rc<Joined>)> = self
            .joins
            .borrow()
            .iter()
            .map(|(host, joined)| (*host, Rc::clone(joined)))
            .collect();
        for (host, joined) in joins {
            if let Some(hosted) = untrack(|| self.hosted(host)) {
                *joined.pending.borrow_mut() = Some(hosted.state);
            }
        }
    }

    /// The tab of this dock a bar's pane names, once every dock it is named through has joined
    /// and its tab has an id here: every dock joins the one that places its tab bodies, the
    /// outermost, so each step is a tab of the dock the one before hosts (`Foreign::outer`).
    pub(crate) fn resolve(&self, pane: &DockBarPane) -> Option<TabId> {
        let (reached, rest) = self.reach(pane);
        rest.is_empty().then_some(reached)
    }

    /// As far as `pane` resolves here: the tab reached, and the steps left beyond it.
    fn reach(&self, pane: &DockBarPane) -> (TabId, Vec<TabId>) {
        let foreign = self.foreign.borrow();
        let mut steps = pane.via.iter().copied().chain(std::iter::once(pane.tab));
        let mut reached = steps.next().expect("a pane names at least its tab");
        let mut rest: Vec<TabId> = steps.collect();
        while let Some(next) = rest.first().copied() {
            let Some(outer) = foreign.outer(reached, next) else {
                break;
            };
            reached = outer;
            rest.remove(0);
        }
        (reached, rest)
    }

    /// `pane` named as far as it resolves here.
    fn reached(&self, pane: &DockBarPane) -> DockBarPane {
        let (reached, mut rest) = self.reach(pane);
        match rest.pop() {
            Some(tab) => {
                rest.insert(0, reached);
                DockBarPane { via: rest, tab }
            }
            None => DockBarPane::own(reached),
        }
    }

    /// How `pane` is named from this dock's own tabs: a tab a joined dock holds, through the
    /// tabs hosting it, down to its own id in the dock that declared it.
    pub(crate) fn path_of(&self, pane: &DockBarPane) -> DockBarPane {
        let foreign = self.foreign.borrow();
        let mut path = pane.clone();
        loop {
            let first = path.via.first().copied().unwrap_or(path.tab);
            let Some((host, inner)) = foreign.inner(first) else {
                return path;
            };
            match path.via.first_mut() {
                Some(step) => *step = inner,
                None => path.tab = inner,
            }
            path.via.insert(0, host);
        }
    }

    /// `state` with the bar panes it names through docks joined since resolved to tabs it holds,
    /// if any were.
    pub(crate) fn resolve_bar_panes(&self, state: &DockState) -> Option<DockState> {
        let mut next: Option<DockState> = None;
        for bar in state.bars() {
            let Some(pane) = state.bar_pane_tab(bar).filter(|pane| !pane.via.is_empty()) else {
                continue;
            };
            if let Some(tab) = self.resolve(pane).filter(|tab| state.contains(*tab)) {
                let next = next.get_or_insert_with(|| state.clone());
                next.set_bar_pane_tab(bar, Some(DockBarPane::own(tab)));
                next.place_by_slot(bar);
            }
        }
        next
    }

    pub(crate) fn graft(&self, state: &mut DockState, host: TabId, from: &DockState) -> bool {
        let Some(group) = state.find_group(&joined_key(host)) else {
            return false;
        };
        let foreign = self.foreign.borrow();
        let prefix = joined_prefix(host);
        state.graft(
            group,
            from,
            &DockMapping {
                tab: &|inner| foreign.outer(host, inner),
                // A group in place of a tab of the joined dock is keyed by that tab's id here.
                key: &|key| match joined_host(key) {
                    Some(inner) => foreign.outer(host, inner).map(joined_key),
                    None => Some(format!("{prefix}{key}")),
                },
                group: &|_| None,
                pane: Some(&|pane| {
                    let mut via = vec![host];
                    via.extend_from_slice(&pane.via);
                    Some(self.reached(&DockBarPane { via, tab: pane.tab }))
                }),
            },
        );
        true
    }

    /// Whether a dock joined here declares a layout to take that this one has yet to declare.
    pub(crate) fn lays(&self) -> bool {
        let joins = self.joins.borrow();
        joins.values().any(|joined| joined.laid.borrow().is_some())
    }

    /// `state` with the layouts the docks joined in it declare to be taken. One of a dock that
    /// `state` has yet to hold waits until it does (`graft_pending`).
    pub(crate) fn lay(&self, state: &DockState) -> Option<DockState> {
        let mut next = None;
        for (host, joined) in self.joins.borrow().iter() {
            let Some(laid) = joined.laid.take() else {
                continue;
            };
            let mut with = next.clone().unwrap_or_else(|| state.clone());
            match self.graft(&mut with, *host, &laid) {
                true => next = Some(with),
                false => _ = joined.pending.replace(Some(laid)),
            }
        }
        next
    }

    pub(crate) fn graft_pending(&self, state: &DockState) -> Option<DockState> {
        let joins: Vec<(TabId, Rc<Joined>)> = self
            .joins
            .borrow()
            .iter()
            .map(|(host, joined)| (*host, Rc::clone(joined)))
            .collect();
        let mut next = state.clone();
        let mut grafted = false;
        for (host, joined) in joins {
            if next.find_group(&joined_key(host)).is_none() {
                continue;
            }
            let Some(pending) = joined.pending.borrow_mut().take() else {
                continue;
            };
            grafted |= self.graft(&mut next, host, &pending);
        }
        grafted.then_some(next)
    }

    fn hosted(&self, host: TabId) -> Option<DockHosted> {
        let foreign = self.foreign.borrow();
        let inner = |outer: TabId| {
            foreign
                .inner(outer)
                .filter(|(held, _)| *held == host)
                .map(|(_, inner)| inner)
        };
        let above = self.above.get()?;
        self.state.with(|state| {
            let group = state.find_group(&joined_key(host))?;
            let prefix = joined_prefix(host);
            let mut subtree = state.subtree(
                group,
                &DockMapping {
                    tab: &inner,
                    key: &|key| match joined_host(key) {
                        Some(outer) => inner(outer).map(joined_key),
                        // One the user made out here is this dock's while it holds its tabs.
                        None if is_made(key) && !key.contains('/') => Some(key.to_owned()),
                        None => key.strip_prefix(prefix.as_str()).map(str::to_owned),
                    },
                    // A dock joined here shows its placer the tab it is in; one the placer
                    // declared spliced in is a group of the placer's own.
                    group: &|key| {
                        joined_host(key)
                            .filter(|outer| self.joins.borrow().contains_key(outer))
                            .and_then(inner)
                    },
                    pane: Some(&|pane| {
                        let path = self.path_of(pane);
                        let (first, via) = path.via.split_first()?;
                        (*first == host).then(|| DockBarPane {
                            via: via.to_vec(),
                            tab: path.tab,
                        })
                    }),
                },
            );
            subtree.set_outside(state.outside_of(group, &inner));
            let list = |tabs: &[TabId]| tabs.iter().copied().filter_map(inner).collect();
            Some(DockHosted {
                state: subtree,
                tabs: list(&above.tabs),
                focused: above.focused.and_then(inner),
                shown: above.shown.and_then(inner),
                visible: list(&above.visible),
                fullscreen: above.fullscreen.and_then(inner),
                mode: above.mode,
                covers: above
                    .covers
                    .iter()
                    .filter_map(|(tab, rect)| Some((inner(*tab)?, *rect)))
                    .collect(),
                areas: Vec::new(),
                windows: Vec::new(),
                pointed: None,
                called: above
                    .called
                    .and_then(|(tab, count)| Some((inner(tab)?, count))),
            })
        })
    }
}

/// Provided in each tab body: the first `Docking` built in it joins the outer dock as a pinned group
/// keyed `joined:<tab>`. A `DockHost` hides any `DockJoin` around it, so a dock under it stands
/// alone.
#[derive(Clone)]
pub struct DockJoin {
    pub(crate) host: TabId,
    pub(crate) registry: Option<Rc<Registry>>,
    pub(crate) claimed: Rc<Cell<bool>>,
}

impl DockJoin {
    pub(crate) fn new(host: TabId, registry: Rc<Registry>) -> Self {
        Self {
            host,
            registry: Some(registry),
            claimed: Rc::default(),
        }
    }

    pub fn none() -> Self {
        Self {
            host: TabId::new(0),
            registry: None,
            claimed: Rc::default(),
        }
    }

    pub fn host(&self) -> TabId {
        self.host
    }

    pub fn claim(&self) -> Option<Rc<dyn DockHostLink>> {
        let registry = self.registry.clone()?;
        if self.claimed.replace(true) {
            return None;
        }
        let link = Rc::new(JoinedLink {
            host: self.host,
            registry,
            claimed: Rc::clone(&self.claimed),
            joined: Rc::new(Joined::default()),
            hidden: Cell::new(false),
        });
        // Inside a subtree kept while hidden (a `Kept`), the join lets the tab go
        // while hidden, so what shows there instead (a revision's preview) has it, and takes it
        // back, with the same declaration, once shown and the tab is free again.
        if let Some(shown) = kept_shown() {
            let following = Rc::clone(&link);
            let changed = following.registry.changed;
            create_effect_on(
                move || {
                    if changed.is_alive() {
                        changed.track();
                    }
                    shown.get()
                },
                move |&shown, _| following.follow_shown(shown),
            );
        }
        let held = Rc::clone(&link);
        on_cleanup(move || held.release());
        Some(link)
    }
}

pub fn use_dock_join() -> Option<DockJoin> {
    use_context::<DockJoin>().filter(|join| join.registry.is_some())
}

struct JoinedLink {
    host: TabId,
    registry: Rc<Registry>,
    claimed: Rc<Cell<bool>>,
    joined: Rc<Joined>,
    /// Out of the tab while the kept branch it was claimed in is hidden.
    hidden: Cell<bool>,
}

impl JoinedLink {
    fn follow_shown(&self, shown: bool) {
        match (shown, self.hidden.get()) {
            (false, false) => {
                self.hidden.set(true);
                self.withdraw();
                self.claimed.set(false);
            }
            (true, true) if !self.claimed.get() => {
                self.claimed.set(true);
                self.hidden.set(false);
                if self.joined.declaration.borrow().is_some() {
                    self.join();
                }
            }
            _ => {}
        }
    }

    fn join(&self) {
        self.registry
            .joins
            .borrow_mut()
            .entry(self.host)
            .or_insert_with(|| Rc::clone(&self.joined));
        self.registry.bump();
    }

    fn outer(&self, inner: TabId) -> Option<TabId> {
        self.registry.foreign.borrow().outer(self.host, inner)
    }

    fn forwarded(&self, request: DockRequest) -> Option<DockRequest> {
        Some(match request {
            DockRequest::Show(tab) => DockRequest::Show(self.outer(tab)?),
            DockRequest::Open(tab, from) => {
                DockRequest::Open(self.outer(tab)?, from.and_then(|from| self.outer(from)))
            }
            DockRequest::GiveKeyboard(tab) => DockRequest::GiveKeyboard(self.outer(tab)?),
            DockRequest::Fullscreen(Some(tab)) => DockRequest::Fullscreen(Some(self.outer(tab)?)),
            DockRequest::Fullscreen(None) => {
                let ours = self.registry.above.with_untracked(|above| {
                    let fullscreen = above.as_ref()?.fullscreen?;
                    self.registry.foreign.borrow().inner(fullscreen)
                });
                if ours.map(|(host, _)| host) != Some(self.host) {
                    return None;
                }
                DockRequest::Fullscreen(None)
            }
            DockRequest::PlaceBar(bar, placement) => {
                DockRequest::PlaceBar(self.outer(bar)?, placement)
            }
            DockRequest::MoveBar(bar, moved) => DockRequest::MoveBar(self.outer(bar)?, moved),
            DockRequest::HideBar(bar, hidden) => DockRequest::HideBar(self.outer(bar)?, hidden),
            DockRequest::PlaceWindow(tab, place) => {
                DockRequest::PlaceWindow(self.outer(tab)?, place)
            }
            DockRequest::Restore(mut from) => {
                from.mark_restored();
                let registry = &self.registry;
                let mut state = registry.state.get_untracked();
                if !registry.graft(&mut state, self.host, &from) {
                    *self.joined.pending.borrow_mut() = Some(from);
                    registry.bump();
                    return None;
                }
                DockRequest::Restore(state)
            }
        })
    }

    fn release(&self) {
        self.withdraw();
        *self.joined.declaration.borrow_mut() = None;
        *self.joined.events.borrow_mut() = None;
        *self.joined.bodies.borrow_mut() = None;
        if !self.hidden.replace(true) {
            self.claimed.set(false);
        }
    }
}

impl DockHostLink for JoinedLink {
    fn declare(&self, declaration: DockDeclaration) {
        if let Some((count, layout)) = &declaration.arranged
            && self.joined.arranged.replace(*count) != *count
        {
            *self.joined.laid.borrow_mut() = Some(layout.clone());
        }
        *self.joined.declaration.borrow_mut() = Some(declaration);
        if !self.hidden.get() {
            self.join();
        }
    }

    fn hosted(&self) -> Memo<Option<DockHosted>> {
        let registry = Rc::clone(&self.registry);
        let host = self.host;
        let changed = registry.changed;
        create_memo(move || {
            if !changed.is_alive() || !registry.state.is_alive() || !registry.above.is_alive() {
                return None;
            }
            changed.track();
            registry.hosted(host)
        })
    }

    fn request(&self, request: DockRequest) {
        let above = self.registry.host.borrow().clone();
        if let Some(above) = above
            && let Some(request) = self.forwarded(request)
        {
            above.request(request);
        }
    }

    fn listen(&self, events: Callback<DockHostEvent>) {
        *self.joined.events.borrow_mut() = Some(events);
    }

    fn place(&self, bodies: DockBodies) {
        *self.joined.bodies.borrow_mut() = Some(bodies);
    }

    fn withdraw(&self) {
        {
            let mut joins = self.registry.joins.borrow_mut();
            if joins
                .get(&self.host)
                .is_some_and(|held| Rc::ptr_eq(held, &self.joined))
            {
                joins.remove(&self.host);
            }
        }
        self.registry.bump();
    }
}
