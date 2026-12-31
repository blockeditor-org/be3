pub(super) mod manager;
mod opening;
mod snap;
mod switch;

use be_lib_stable_hash::{HashMap, HashSet};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use beui_dock::{
    DockBodies, DockDeclaration, DockDeclaredDialog, DockDeclaredTab, DockHostEvent, DockHostLink,
    DockHostSlot, DockHosted, DockHostedArea, DockJoin, DockRequest, DockSnap, DockWindowPlace,
};
use beui_dock_state::{
    DockBarPlacement, DockEdge, DockMode, DockSpec, DockSpecNode, DockState, DockWindowOpening,
    GroupId, LeafId, SurfaceId, TabId, joined_host,
};
use beui_view::component_ref::ComponentRef;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Color, Modifiers, Pos2, Rect};

use super::dialog::{DialogParts, DockDialogHandle, DockDialogSheetHandle};
use super::{
    BarCovers, Dock, DockApi, DockAwayHandle, DockBarBandHandle, DockBarHandle, DockChromeHandle,
    DockConfig, DockCoverHandle, DockCurves, DockGripHandle, DockPlateHandle, DockPreviewHandle,
    DockSplitterHandle, DockStackHandle, DockStripHandle, DockSwitchHandle, DockSwitcherHandle,
    DockTabHandle, DockTabKeys,
};
use beui_components_unstyled::{Beside, PopupHandle};
pub(crate) use manager::holding_area;
pub use manager::{DockArea, DockDisplay, DockWindowActions};
use snap::Snapped;

#[derive(PartialEq)]
struct Declared {
    declaration: DockDeclaration,
    /// Its tabs, and the tabs that host joined docks: what each says is in `DockHostLayout::tabs`.
    tabs: HashSet<TabId>,
    dialogs: HashMap<TabId, usize>,
    bars: HashMap<TabId, usize>,
}

impl Declared {
    fn new(declaration: DockDeclaration) -> Self {
        let index = |tabs: Vec<TabId>| {
            tabs.into_iter()
                .enumerate()
                .map(|(at, tab)| (tab, at))
                .collect::<HashMap<_, _>>()
        };
        Self {
            tabs: declaration.described().map(|tab| tab.tab).collect(),
            dialogs: index(
                declaration
                    .dialogs
                    .iter()
                    .map(|dialog| dialog.tab)
                    .collect(),
            ),
            bars: index(declaration.bars.iter().map(|bar| bar.tab).collect()),
            declaration,
        }
    }

    fn dialog(&self, tab: TabId) -> Option<&DockDeclaredDialog> {
        self.declaration.dialogs.get(*self.dialogs.get(&tab)?)
    }

    fn bar(&self, tab: TabId) -> Option<&beui_dock::DockDeclaredBar> {
        self.declaration.bars.get(*self.bars.get(&tab)?)
    }

    fn knows(&self, tab: TabId) -> bool {
        self.tabs.contains(&tab) || self.dialogs.contains_key(&tab) || self.bars.contains_key(&tab)
    }

    fn frames(&self, tab: TabId) -> bool {
        self.tabs.contains(&tab) && !self.declaration.spec.see_through.contains(&tab)
    }
}

#[derive(Clone, PartialEq)]
struct Structure {
    spec: DockSpec,
    hosts: Vec<(TabId, DockSpecNode, Option<TabId>)>,
    /// The bars that start out placed as another (`DockState::adopt_bars`).
    likes: Vec<(TabId, TabId)>,
    arranged: Option<(u64, DockState)>,
    /// The tabs of what is dragged, open or not (`DockDeclaration::lifted`).
    lifted: Vec<TabId>,
}

impl Structure {
    fn of(declaration: &DockDeclaration, left_behind: &[TabId]) -> Self {
        Self {
            spec: declaration.spec.clone().without(left_behind),
            hosts: declaration
                .hosts
                .iter()
                .filter(|host| !left_behind.contains(&host.tab.tab))
                .map(|host| (host.tab.tab, host.root.clone(), host.focus))
                .collect(),
            likes: declaration
                .bars
                .iter()
                .filter_map(|bar| Some((bar.tab, bar.like?)))
                .collect(),
            lifted: declaration.lifted.iter().map(|lifted| lifted.tab).collect(),
            arranged: declaration.arranged.clone(),
        }
    }
}

struct HeldDialog {
    described: Signal<DockDeclaredDialog>,
    parts: DialogParts,
    _scope: Scope,
}

struct HostInner {
    _scope: Scope,
    bodies: RefCell<Option<DockBodies>>,
    placed: Trigger,
    events: RefCell<Option<Callback<DockHostEvent>>>,
    dialogs: RefCell<HashMap<TabId, HeldDialog>>,
    dock: Cell<Option<ComponentRef<DockApi>>>,
    bars_link: RefCell<Option<Rc<dyn DockHostLink>>>,
    bars_hosted: Signal<Option<DockHosted>>,
    /// The bars it lends that the host has the views of, and so shows.
    bars_taken: Signal<HashSet<TabId>>,
    structure: RefCell<Option<Structure>>,
    /// The count of the layout last taken with a declaration.
    arranged: Cell<u64>,
    hosts: Signal<Vec<TabId>>,
}

/// The host's handle on a dock, keyed by `TabId` (`DockingLayout::tab_of` converts): the area,
/// covers, windows and window manager, and the switch.
pub struct DockHostLayout {
    state: Signal<DockState>,
    mode: Signal<DockMode>,
    covers: Signal<BarCovers>,
    /// The bar being carried, where the dock shows it as it would lie dropped now.
    carried_bar: Signal<Option<(TabId, DockBarPlacement)>>,
    attention: Signal<(u64, Option<TabId>)>,
    reveal: super::reveal::BandReveal,
    pub(super) area: Signal<Rect>,
    snaps: Signal<HashMap<TabId, Snapped>>,
    /// The windows just added that no area has placed yet.
    opening: Signal<Vec<(SurfaceId, DockWindowOpening)>>,
    displays: Signal<Vec<DockDisplay>>,
    /// What the bars leave of each further display, by its place among them; the first's is `area`.
    pub(super) works: Signal<HashMap<usize, Rect>>,
    /// The trees with no room for a pane beside the others.
    cramped: Signal<super::beside::Cramped>,
    holding_page: Signal<bool>,
    /// The pages gone back from that lay over a tab as it was closed: they went with it, though
    /// their owner has yet to close them.
    left_behind: Signal<Vec<TabId>>,
    pub(super) lingering: Signal<Vec<TabId>>,
    pointed: Signal<Option<u32>>,
    cleared: Signal<Option<Vec<TabId>>>,
    declared: Signal<Option<Rc<Declared>>>,
    /// What each declared tab says of itself, on a signal of its own, so one renamed derives
    /// nothing of the tabs beside it.
    tabs: KeyedStore<TabId, DockDeclaredTab>,
    inner: Stored<HostInner>,
}

impl Clone for DockHostLayout {
    fn clone(&self) -> Self {
        *self
    }
}

impl Copy for DockHostLayout {}

impl Default for DockHostLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl DockHostLayout {
    pub fn new() -> Self {
        let owner = RootScope::new();
        let inner = HostInner {
            _scope: owner.into_scope(),
            bodies: RefCell::default(),
            placed: create_trigger(),
            events: RefCell::default(),
            dialogs: RefCell::default(),
            dock: Cell::new(None),
            bars_link: RefCell::default(),
            bars_hosted: create_signal(None),
            bars_taken: create_signal(HashSet::default()),
            structure: RefCell::default(),
            arranged: Cell::new(0),
            hosts: create_signal(Vec::new()),
        };
        Self {
            state: create_signal(DockState::default()),
            mode: create_signal(DockMode::Tiled),
            covers: create_signal(BarCovers::default()),
            carried_bar: create_signal(None),
            attention: create_signal((0, None)),
            reveal: super::reveal::BandReveal::new(),
            area: create_signal(Rect::ZERO),
            snaps: create_signal(HashMap::default()),
            opening: create_signal(Vec::new()),
            displays: create_signal(Vec::new()),
            works: create_signal(HashMap::default()),
            cramped: create_signal(HashMap::default()),
            holding_page: create_signal(false),
            left_behind: create_signal(Vec::new()),
            lingering: create_signal(Vec::new()),
            pointed: create_signal(None),
            cleared: create_signal(None),
            declared: create_signal(None),
            tabs: KeyedStore::new(),
            inner: store(inner),
        }
    }

    fn inner(&self) -> Rc<HostInner> {
        self.inner.value()
    }

    pub fn state(&self) -> ReadSignal<DockState> {
        self.state.read_only()
    }

    pub fn mode(&self) -> ReadSignal<DockMode> {
        self.mode.read_only()
    }

    pub fn area(&self) -> Rect {
        self.area.get()
    }

    /// Lets the band of the dock's own bars along each edge of a display hide until revealed
    /// (`reveal`): the grip menu of a bar in one offers Auto-hide, and every band hides while a
    /// full screen tab covers its display.
    pub fn offer_hidden_bands(&self) {
        if !self.reveal.offered.get_untracked() {
            self.reveal.offered.set(true);
        }
    }

    /// The bands that hide until revealed, tracked.
    pub fn hidden_bands(&self) -> Vec<super::HiddenBand> {
        self.reveal.bands.get()
    }

    /// Slides the hidden band along `edge` of the display numbered `display` out by `amount`, from
    /// 0 (hidden) to 1 (all out).
    pub fn reveal(&self, display: u32, edge: DockEdge, amount: f32) {
        self.reveal.set_amount(display, edge, amount);
    }

    pub fn window_rect(&self, tab: TabId) -> Option<Rect> {
        let rect = self.own_rect(tab)?;
        Some(rect.translate(self.area.get().min.to_vec2()))
    }

    pub(crate) fn move_window(&self, tab: TabId, to: Pos2) {
        let Some(rect) = untrack(|| self.window_rect(tab)) else {
            return;
        };
        self.place_window(tab, Rect::from_min_size(to, rect.size()));
    }

    pub fn restore(&self, state: DockState) {
        self.apply(DockRequest::Restore(state));
    }

    pub fn focused(&self) -> Option<TabId> {
        self.state.with(DockState::focused_tab)
    }

    /// Whether a back gesture holds the page of a stacked dock, or one called off is still bringing
    /// it back: the next gesture is the dock's, whatever the page beneath takes.
    pub fn holds_page(&self) -> bool {
        self.holding_page.get()
    }

    pub fn fullscreen(&self) -> Option<TabId> {
        self.state.with(DockState::fullscreen)
    }

    pub fn enter_fullscreen(&self, tab: TabId) {
        self.edit(|state| state.set_fullscreen(Some(tab)));
    }

    pub fn leave_fullscreen(&self) {
        self.edit(|state| state.set_fullscreen(None));
    }

    pub fn show(&self, tab: TabId) {
        self.edit(|state| {
            let shown = state.shown_of(tab);
            state.show(shown);
        });
    }

    fn open(&self, tab: TabId, from: Option<TabId>) {
        let shown = self.state.with_untracked(|state| state.shown_of(tab));
        match self.inner().dock.get().and_then(|dock| dock.try_get()) {
            Some(dock) => dock.open(shown, from),
            None => self.edit(|state| super::open_in(state, shown, from)),
        }
    }

    /// A carry of the tab declared as what is dragged as `lifted` (`DockLiftedTab`), if one is, whose
    /// places are those of the dock's panes and rows of tabs.
    pub fn carry_lifted(&self, lifted: u64) -> Option<beui_view::drag::Carry> {
        self.inner().dock.get()?.try_get()?.carry_lifted(lifted)
    }

    /// Whether the tab declared as `lifted` was dropped here and asked for, and has yet to open.
    pub fn asks_for(&self, lifted: u64) -> bool {
        let dock = self.inner().dock.get().and_then(|dock| dock.try_get());
        dock.is_some_and(|dock| dock.0.asks_for(lifted))
    }

    fn edit(&self, change: impl FnOnce(&mut DockState)) {
        let current = self.state.get_untracked();
        let mut next = current.clone();
        change(&mut next);
        self.becomes(&current, next);
    }

    fn becomes(&self, current: &DockState, next: DockState) {
        if next == *current {
            return;
        }
        if let Some(dock) = self.inner().dock.get().and_then(|dock| dock.try_get()) {
            dock.keyboard_between_pages(current, &next);
        }
        self.state.set(next);
    }

    fn tell(&self, event: DockHostEvent) {
        let events = *self.inner().events.borrow();
        if let Some(events) = events {
            events.call(event);
        }
    }

    fn declared_group(&self, tab: TabId) -> Option<String> {
        self.declared_tab(tab, |declared| declared.group.clone())?
    }

    /// What `tab`'s declaration says that `read` takes from it, if it is declared. Tracked: rerun
    /// as that tab says something else and as tabs come and go.
    fn declared_tab<R>(&self, tab: TabId, read: impl FnOnce(&DockDeclaredTab) -> R) -> Option<R> {
        self.tabs.keys().track();
        self.tabs.try_get(&tab).map(|declared| declared.with(read))
    }

    fn may_hide(&self, tab: TabId) -> bool {
        self.declared_tab(tab, |tab| tab.may_hide) == Some(true)
    }

    fn dialog_parent(&self, tab: TabId) -> Option<TabId> {
        self.declared
            .with(|declared| Some(declared.as_ref()?.dialog(tab)?.parent))
    }

    fn focused_dialog(&self) -> Option<TabId> {
        self.inner()
            .dock
            .get()
            .and_then(|dock| dock.try_get())
            .and_then(|dock| dock.focused_dialog())
    }

    fn bars_link(&self) -> Option<Rc<dyn DockHostLink>> {
        let inner = self.inner();
        let hosted = inner.bars_hosted.with_untracked(Option::is_some);
        inner.bars_link.borrow().clone().filter(|_| hosted)
    }

    fn apply(&self, request: DockRequest) {
        let bar = match &request {
            DockRequest::PlaceBar(bar, _)
            | DockRequest::MoveBar(bar, _)
            | DockRequest::HideBar(bar, _) => Some(*bar),
            DockRequest::Show(_)
            | DockRequest::Open(..)
            | DockRequest::GiveKeyboard(_)
            | DockRequest::Restore(_)
            | DockRequest::Fullscreen(_)
            | DockRequest::PlaceWindow(..)
            | DockRequest::Switch => None,
        };
        if let Some(bar) = bar {
            let own = self.state.with_untracked(|state| state.is_dock_bar(bar));
            if let Some(link) = self.bars_link().filter(|_| !own) {
                link.request(request);
                return;
            }
            if let Some(dock) = self.inner().dock.get().and_then(|dock| dock.try_get()) {
                dock.ask_bar(request);
                return;
            }
        }
        // One that opens slowly takes no keyboard once the person goes on to another.
        if let DockRequest::Show(tab) | DockRequest::Open(tab, _) = request
            && let Some(dock) = self.inner().dock.get().and_then(|dock| dock.try_get())
        {
            dock.leave_awaited_for(tab);
        }
        match request {
            DockRequest::Show(tab) => self.show(tab),
            DockRequest::Open(tab, from) => self.open(tab, from),
            DockRequest::GiveKeyboard(tab) => {
                if let Some(dock) = self.inner().dock.get().and_then(|dock| dock.try_get()) {
                    dock.give_keyboard(tab);
                }
            }
            DockRequest::Restore(mut state) => {
                state.mark_restored();
                self.opening.set(Vec::new());
                self.state.set(state);
                let structure = self.inner().structure.borrow().clone();
                if let Some(structure) = structure {
                    self.reconcile(&structure);
                }
            }
            DockRequest::Fullscreen(Some(tab)) => self.enter_fullscreen(tab),
            DockRequest::Fullscreen(None) => self.leave_fullscreen(),
            DockRequest::PlaceBar(bar, Some(placement)) => {
                self.edit(|state| state.set_bar_placement(bar, placement));
            }
            DockRequest::HideBar(bar, hidden) => {
                self.edit(|state| state.set_bar_hidden(bar, hidden));
            }
            DockRequest::PlaceWindow(tab, place) => self.put_window(tab, place),
            DockRequest::Switch => {
                if let Some(dock) = self.inner().dock.get().and_then(|dock| dock.try_get()) {
                    dock.switch();
                }
            }
            DockRequest::PlaceBar(_, None) | DockRequest::MoveBar(..) => {}
        }
    }

    fn reconcile(&self, structure: &Structure) {
        let current = self.state.get_untracked();
        let mut next = current.clone();
        next.host_docks(&structure.hosts);
        next.reconcile(&structure.spec);
        let arranged = structure.arranged.as_ref();
        let arranged = arranged.filter(|(count, _)| *count != self.inner().arranged.get());
        if let Some((count, layout)) = arranged {
            self.inner().arranged.set(*count);
            next = layout.clone().following(&next);
            next.reconcile(&structure.spec);
        }
        if let Some(dock) = self.inner().dock.get().and_then(|dock| dock.try_get()) {
            dock.land_in(&mut next, &structure.lifted);
        }
        let windows = structure.spec.windows.iter();
        let added = windows.filter(|window| current.surface_by_key(&window.key).is_none());
        let opening: Vec<_> = added
            .filter(|window| !matches!(window.opens, DockWindowOpening::At(_)))
            .filter_map(|window| Some((next.surface_by_key(&window.key)?, window.opens)))
            .collect();
        next.adopt_bars(&current, &structure.likes);
        let hosts: Vec<TabId> = structure.hosts.iter().map(|(host, _, _)| *host).collect();
        let held = self.inner().hosts;
        held.set(hosts);
        self.becomes(&current, next);
        if !opening.is_empty() {
            self.opening.update(|held| held.extend(opening));
        }
    }

    fn hosted_now(&self) -> DockHosted {
        let mode = self.mode.get();
        let covers = self.covers.get();
        let above = self.inner().bars_hosted.get();
        let windows = self.window_places();
        let names = self.displays.with(|displays| {
            let names = displays.iter().map(|display| display.name.clone());
            names.collect::<Vec<_>>()
        });
        let areas = self.laid_out().into_iter().enumerate();
        let areas = areas.map(|(at, area)| DockHostedArea {
            display: area.display,
            name: names.get(at).cloned().unwrap_or_default(),
            rect: area.work.translate(-area.screen.min.to_vec2()),
        });
        let areas = areas.collect();
        let pointed = self.pointed.get();
        let (calls, called) = self.attention.get();
        let lingering = self.lingering.get();
        let cramped = self.cramped.get();
        let carried = self.carried_bar.get();
        let carried = carried.or_else(|| above.as_ref()?.carried);
        let unturned = above.as_ref().map(|above| above.unturned.clone());
        self.state.with(|state| {
            let mut shared = state.clone();
            if let Some(above) = &above {
                for bar in state.bars() {
                    if state.is_dock_bar(bar) {
                        continue;
                    }
                    if let Some(placement) = above.state.bar_placement(bar) {
                        shared.set_bar_placement(bar, placement);
                    }
                    shared.set_bar_hidden(bar, above.state.is_bar_hidden(bar));
                }
            }
            let mut visible = super::beside::shown_tabs(state, mode, &cramped);
            for tab in lingering {
                if !visible.contains(&tab) && state.contains(tab) {
                    visible.push(tab);
                }
            }
            DockHosted {
                tabs: state.all_tabs(),
                focused: super::beside::focused_instead(state, &cramped)
                    .or_else(|| state.focused_or_host()),
                shown: state.stacked_tab(),
                visible,
                fullscreen: state.fullscreen(),
                mode,
                covers: covers
                    .iter()
                    .map(|((tab, ..), rect)| (*tab, *rect))
                    .collect(),
                areas,
                windows,
                pointed,
                called: called.map(|tab| (tab, calls)),
                carried,
                unturned: unturned.unwrap_or_default(),
                state: shared,
            }
        })
    }

    fn refresh_dialogs(&self) {
        let inner = self.inner();
        self.declared.with(|declared| {
            let Some(declared) = declared else {
                return;
            };
            for (tab, held) in inner.dialogs.borrow().iter() {
                if let Some(dialog) = declared.dialog(*tab)
                    && held
                        .described
                        .with_untracked(|described| described != dialog)
                {
                    held.described.set(dialog.clone());
                }
            }
        });
    }

    fn held_dialog(&self, tab: TabId) -> Option<DialogParts> {
        let declared = self
            .declared
            .with_untracked(|declared| declared.as_ref()?.dialog(tab).cloned())?;
        let inner = self.inner();
        if let Some(held) = inner.dialogs.borrow().get(&tab) {
            if held
                .described
                .with_untracked(|described| *described != declared)
            {
                held.described.set(declared);
            }
            return Some(held.parts);
        }
        let scope = inner._scope.context().child()?;
        let layout = *self;
        let closable = declared.closable;
        let (described, parts) = scope.run(|| {
            let described = create_signal(declared);
            let read = move |read: fn(&DockDeclaredDialog) -> bool| {
                create_memo(move || described.with(read))
            };
            let parts = DialogParts {
                title: create_memo(move || described.with(|described| described.title.clone())),
                icon: create_memo(move || described.with(|described| described.icon)),
                size: create_memo(move || described.with(|described| described.size)),
                modal: read(|described| described.modal),
                on_close: closable
                    .then(|| Callback::new(move |()| layout.tell(DockHostEvent::Close(tab)))),
                content: BuildFn::new(move || layout.body(tab)),
            };
            (described, parts)
        });
        inner.dialogs.borrow_mut().insert(
            tab,
            HeldDialog {
                described,
                parts,
                _scope: scope,
            },
        );
        Some(parts)
    }

    fn body(&self, tab: TabId) -> NodeId {
        let bodies = self.inner().bodies.borrow().clone();
        match bodies {
            Some(bodies) => bodies.body.call(tab),
            None => view! {
                <Frame />
            },
        }
    }
}

#[derive(Clone)]
struct HostStyle {
    api: ComponentRef<DockApi>,
    stack_below: f32,
    beside_from: f32,
    short_below: f32,
    short_narrower_than: f32,
    drag_modifier: Prop<Option<Modifiers>>,
    tab_keys: Prop<DockTabKeys>,
    menu: RenderFn<PopupHandle, NodeId>,
    splitter_thickness: f32,
    splitter_reach: f32,
    tab_spacing: f32,
    back_shade: Prop<Color>,
    page_edge: RenderFn<Beside, NodeId>,
    icon_sidebar_width: Memo<f32>,
    inset: Prop<f32>,
    tab: RenderFn<DockTabHandle, NodeId>,
    frame: Option<RenderFn<NodeId, NodeId>>,
    over: RenderFn<NodeId, NodeId>,
    fullscreen: Option<RenderFn<NodeId, NodeId>>,
    away: Option<RenderFn<DockAwayHandle, NodeId>>,
    loading: Option<RenderFn<DockCoverHandle, NodeId>>,
    chrome: Option<RenderFn<DockChromeHandle, NodeId>>,
    plate: Option<RenderFn<DockPlateHandle, NodeId>>,
    bar: Option<RenderFn<DockBarHandle, NodeId>>,
    splitter: Option<RenderFn<DockSplitterHandle, NodeId>>,
    strip: Option<RenderFn<DockStripHandle, NodeId>>,
    grip: Option<RenderFn<DockGripHandle, NodeId>>,
    preview: Option<RenderFn<DockPreviewHandle, NodeId>>,
    stack: Option<RenderFn<DockStackHandle, NodeId>>,
    switcher: Option<RenderFn<DockSwitcherHandle, NodeId>>,
    switch: Option<RenderFn<DockSwitchHandle, NodeId>>,
    dialog_chrome: Option<RenderFn<DockDialogHandle, NodeId>>,
    dialog_sheet: Option<RenderFn<DockDialogSheetHandle, NodeId>>,
    curves: DockCurves,
    window_border: f32,
    bar_margin: f32,
    bar_band: Option<RenderFn<DockBarBandHandle, NodeId>>,
}

#[derive(Clone)]
struct BarsAbove(Rc<dyn DockHostLink>);

struct LocalLink {
    layout: DockHostLayout,
    hosted: Memo<Option<DockHosted>>,
    style: HostStyle,
    bars: Option<Rc<dyn DockHostLink>>,
}

impl DockHostLink for LocalLink {
    fn declare(&self, declaration: DockDeclaration) {
        let declared = Rc::new(Declared::new(declaration));
        let changed = self
            .layout
            .declared
            .with_untracked(|held| held.as_deref() != Some(&*declared));
        if !changed {
            return;
        }
        let tabs = declared.declaration.described();
        self.layout.tabs.reconcile(tabs.map(|tab| (tab.tab, tab)));
        self.layout.declared.set(Some(declared));
    }

    fn hosted(&self) -> Memo<Option<DockHosted>> {
        self.hosted
    }

    fn request(&self, request: DockRequest) {
        self.layout.apply(request);
    }

    fn listen(&self, events: Callback<DockHostEvent>) {
        *self.layout.inner().events.borrow_mut() = Some(events);
    }

    fn place(&self, bodies: DockBodies) {
        let inner = self.layout.inner();
        *inner.bodies.borrow_mut() = Some(bodies);
        inner.placed.notify();
        let joined = inner.bars_link.borrow().is_some();
        if let Some(bars) = self.bars.clone().filter(|_| !joined) {
            join_bars(self.layout, bars);
        }
    }

    fn withdraw(&self) {
        if self.layout.declared.is_alive() {
            self.layout.tabs.reconcile([]);
            self.layout.declared.set(None);
        }
    }

    fn view(&self) -> Option<NodeId> {
        let layout = self.layout;
        let style = self.style.clone();
        Some(view! {
            <HostedDock layout style />
        })
    }
}

#[component]
fn HostedDock(layout: DockHostLayout, style: HostStyle) -> NodeId {
    let HostStyle {
        api,
        stack_below,
        beside_from,
        short_below,
        short_narrower_than,
        drag_modifier,
        tab_keys,
        menu,
        splitter_thickness,
        splitter_reach,
        tab_spacing,
        back_shade,
        page_edge,
        icon_sidebar_width,
        inset,
        tab,
        frame,
        over,
        fullscreen,
        away,
        loading,
        chrome,
        plate,
        bar,
        splitter,
        strip,
        grip,
        preview,
        stack,
        switcher,
        switch,
        dialog_chrome,
        dialog_sheet,
        curves,
        window_border,
        bar_margin,
        bar_band,
    } = style;
    let inner = layout.inner();
    inner.dock.set(Some(api));
    let declared = layout.declared;
    let placed = inner.placed;
    let (bars_hosted, bars_taken) = (inner.bars_hosted, inner.bars_taken);
    let bars_joined = inner.bars_link.borrow().is_some();
    let lifted = create_memo(move || {
        declared.with(|declared| {
            let declared = declared.as_ref();
            declared.map_or_else(Vec::new, |declared| declared.declaration.lifted.clone())
        })
    });
    let lifted_as = move |tab: TabId| {
        lifted.with(|lifted| lifted.iter().find(|lifted| lifted.tab == tab).cloned())
    };
    let title = Func::new(move |tab: TabId| {
        let title = layout.declared_tab(tab, |tab| tab.title.clone());
        title
            .or_else(|| Some(lifted_as(tab)?.title))
            .unwrap_or_default()
    });
    let icon = Func::new(move |tab: TabId| {
        let icon = layout.declared_tab(tab, |tab| tab.icon);
        icon.unwrap_or_else(|| lifted_as(tab)?.icon)
    });
    let picture =
        Func::new(move |tab: TabId| layout.declared_tab(tab, |tab| tab.picture.clone())?);
    let unread =
        Func::new(move |tab: TabId| layout.declared_tab(tab, |tab| tab.unread).unwrap_or(0));
    let notice =
        Func::new(
            move |tab: TabId| match layout.declared_tab(tab, |tab| tab.notice.clone()) {
                Some(notice) => notice,
                None => declared.with(|declared| declared.as_ref()?.dialog(tab)?.notice.clone()),
            },
        );
    let may_fullscreen = Func::new(move |tab: TabId| {
        layout.declared_tab(tab, |tab| tab.may_fullscreen) == Some(true)
    });
    let may_hide = Func::new(move |tab: TabId| layout.may_hide(tab));
    let closable =
        Func::new(move |tab: TabId| layout.declared_tab(tab, |tab| tab.closable) == Some(true));
    let adds = Func::new(move |tab: TabId| layout.declared_tab(tab, |tab| tab.adds) == Some(true));
    let may_rename =
        Func::new(move |tab: TabId| layout.declared_tab(tab, |tab| tab.may_rename) == Some(true));
    let back_closes = Func::new(move |tab: TabId| layout.declared_tab(tab, |tab| tab.back_closes));
    let path = Func::new(move |tab: TabId| {
        let path = layout.declared_tab(tab, |tab| tab.path.clone());
        path.unwrap_or_default()
    });
    let group_title = Func::new(move |group: GroupId| {
        let key = layout
            .state
            .with(|state| state.group_key(group).map(str::to_owned))?;
        if let Some(host) = joined_host(&key) {
            return Some(title.call(host));
        }
        declared.with(|declared| {
            declared
                .as_ref()?
                .declaration
                .group_title(&key)
                .map(str::to_owned)
        })
    });
    let place = move |tab: TabId| {
        let node = layout.body(tab);
        let framed = declared.with_untracked(|declared| {
            declared
                .as_ref()
                .is_some_and(|declared| declared.frames(tab))
        });
        let node = match &frame {
            Some(frame) if framed => frame.call(node),
            _ => node,
        };
        if bars_joined {
            let covers = create_memo(move || {
                bars_hosted.with(|hosted| {
                    let hosted = hosted.as_ref();
                    hosted.map_or_else(Vec::new, |hosted| hosted.covers_of(tab))
                })
            });
            keep_clear(node, covers);
        }
        node
    };
    let content = RenderFn::new(move |tab: TabId| {
        let known = move || {
            placed.track();
            layout.inner().bodies.borrow().is_some()
                && declared.with(|declared| {
                    declared
                        .as_ref()
                        .is_some_and(|declared| declared.knows(tab))
                })
        };
        if untrack(known) {
            return place(tab);
        }
        let ready = create_memo(known);
        view! {
            <Show
                value={ready}
                fallback={|| view! {
                    <Frame />
                }}
            >|| {
                place(tab)
            }</Show>
        }
        .into_output()
    });
    let empty = RenderFn::new(move |leaf: LeafId| {
        let key = layout
            .state
            .with_untracked(|state| state.pane_key(leaf).map(str::to_owned));
        let bodies = layout.inner().bodies.borrow().clone();
        let built = key
            .zip(bodies)
            .and_then(|(key, bodies)| bodies.empty.call(key));
        built.unwrap_or_else(|| {
            view! {
                <Frame />
            }
        })
    });
    let held_hosts = inner.hosts;
    let hosts = create_memo(move || held_hosts.get());
    let dialogs = create_memo(move || {
        let held: Vec<(TabId, TabId)> = declared.with(|declared| {
            declared.as_ref().map_or_else(Vec::new, |declared| {
                declared
                    .declaration
                    .dialogs
                    .iter()
                    .map(|dialog| (dialog.tab, dialog.parent))
                    .collect()
            })
        });
        layout.state.with(|state| {
            held.into_iter()
                .map(|(dialog, parent)| (dialog, state.shown_of(parent)))
                .collect::<Vec<_>>()
        })
    });
    let dialog = Func::new(move |tab: TabId| layout.held_dialog(tab));
    let bar_beside = Func::new(move |bar: TabId| {
        declared.with(|declared| {
            let bar = declared.as_ref().and_then(|declared| declared.bar(bar));
            bar.is_some_and(|bar| bar.placement.is_beside())
        })
    });
    let tab_key = Func::new(move |tab: TabId| {
        let key = layout.declared_tab(tab, |tab| tab.key.clone());
        key.or_else(|| {
            declared.with(|declared| {
                let key = &declared.as_ref()?.dialog(tab)?.key;
                (!key.is_empty()).then(|| key.clone())
            })
        })
    });
    let closed = create_memo(move || {
        declared.with(|declared| {
            let declared = declared.as_ref();
            declared.map_or_else(Vec::new, |declared| declared.declaration.closed.clone())
        })
    });
    view! {
        <Dock
            config={DockConfig {
                closed,
                lifted,
                api,
                state: Binding::from(layout.state),
                on_close: Callback::new(move |tab: TabId| layout.tell(DockHostEvent::Close(tab))),
                on_add: Callback::new(move |tab: TabId| layout.tell(DockHostEvent::Add(tab))),
                on_rename: Callback::new(move |(tab, name)| {
                    layout.tell(DockHostEvent::Rename(tab, name));
                }),
                on_open: Callback::new(move |tab: TabId| layout.tell(DockHostEvent::Open(tab))),
                title,
                group_title,
                hosts,
                icon,
                picture,
                unread,
                notice,
                may_fullscreen,
                may_hide,
                closable,
                adds,
                may_rename,
                back_closes,
                path,
                on_path: Callback::new(move |(tab, place)| {
                    layout.tell(DockHostEvent::GoTo(tab, place));
                }),
                menu,
                stack_below,
                beside_from,
                short_below,
                short_narrower_than,
                mode: layout.mode,
                drag_modifier,
                tab_keys,
                splitter_thickness,
                splitter_reach,
                tab_spacing,
                back_shade: create_memo(move || back_shade.get()),
                page_edge,
                icon_sidebar_width,
                inset,
                tab,
                content,
                empty,
                over,
                fullscreen,
                away,
                loading,
                chrome,
                plate,
                bar,
                splitter,
                strip,
                grip,
                preview,
                stack,
                switcher,
                switch,
                dialogs,
                dialog,
                dialog_chrome,
                dialog_sheet,
                curves,
                window_border,
                bar_margin,
                bar_band,
                covers: layout.covers,
                shown_bar: layout.carried_bar,
                attention: layout.attention,
                reveal: layout.reveal,
                area: layout.area,
                displays: layout.displays,
                works: layout.works,
                cramped: layout.cramped,
                areas: create_memo(move || layout.given_areas()),
                holding_page: layout.holding_page,
                left_behind: layout.left_behind,
                lingering: layout.lingering,
                bars_lent: bars_joined.then(|| crate::unstyled::BarsLent {
                    hosted: create_memo(move || bars_hosted.get()),
                    taken: bars_taken,
                    request: Callback::new(move |request: DockRequest| layout.apply(request)),
                }),
                bar_beside,
                tab_key,
            }}
        />
    }
}

impl DockHostLayout {
    /// Puts each bar the host holds where that has it, so it is there already as the host lets go of
    /// it and until the host shows it again. One in a window there opens none here, and takes no room
    /// from the page, as it takes none there.
    fn place_bars_as(self, hosted: &DockHosted) {
        self.edit(|state| {
            for bar in state.bars() {
                let (Some(own), Some(held)) = (state.bar_placement(bar), hosted.bar_placement(bar))
                else {
                    continue;
                };
                let placement = match held.is_window() && !own.is_window() {
                    true => DockBarPlacement::Over(held.edge(), held.align()),
                    false => held,
                };
                state.set_bar_placement(bar, placement);
                state.set_bar_hidden(bar, hosted.state.is_bar_hidden(bar));
            }
        });
    }
}

fn join_bars(layout: DockHostLayout, link: Rc<dyn DockHostLink>) {
    let inner = layout.inner();
    *inner.bars_link.borrow_mut() = Some(Rc::clone(&link));
    let hosted = link.hosted();
    let held = inner.bars_hosted;
    create_effect(move || {
        let hosted = hosted.get();
        untrack(|| {
            if let Some(hosted) = &hosted {
                layout.place_bars_as(hosted);
            }
            held.set(hosted);
        });
    });
    let declaring = Rc::clone(&link);
    let declared = layout.declared;
    create_effect(move || {
        let lent = declared.with(|declared| {
            let mut declaration = declared.as_ref()?.declaration.clone();
            declaration.spec.bars.retain(|bar| bar.owner.is_some());
            declaration.bars.retain(|bar| bar.owner.is_some());
            (!declaration.bars.is_empty()).then_some(declaration)
        });
        untrack(|| match lent {
            Some(declaration) => declaring.declare(declaration),
            None => declaring.withdraw(),
        });
    });
    let dock = move || layout.inner().dock.get().and_then(|dock| dock.try_get());
    let taken = inner.bars_taken;
    if let Some(scope) = owner_scope() {
        link.place(DockBodies {
            scope,
            // One panel per bar: the dock's own, shown here while the host holds it.
            body: RenderFn::new(move |bar: TabId| {
                dock()
                    .and_then(|dock| dock.0.lent_bar(bar))
                    .unwrap_or_else(|| layout.body(bar))
            }),
            empty: RenderFn::new(|_: String| None),
            lent: RenderFn::new(move |bar: TabId| {
                let placed = |state: &DockState| state.bar_placement(bar);
                let placed = layout.state.with_untracked(placed)?;
                Some((dock()?.0.bar_panel(bar)?, placed.direction()))
            }),
            shows: Callback::new(move |(bar, shows): (TabId, bool)| {
                if taken.is_alive() {
                    taken.update(|taken| match shows {
                        true => taken.insert(bar),
                        false => taken.remove(&bar),
                    });
                }
            }),
            hosts: create_memo(Vec::new),
        });
    }
    let kept = layout.inner;
    on_cleanup(move || {
        link.withdraw();
        if let Some(inner) = kept.try_value() {
            inner.bars_link.borrow_mut().take();
            if inner.bars_hosted.is_alive() {
                inner.bars_hosted.set(None);
            }
        }
    });
}

/// Lays out and draws the `Docking` below it, in its place, and owns the tree, drags and keyboard.
/// Given `bars` (or inside a `DockHost` that was), it is joined by bars only: it declares its owned
/// bars to that link and draws none of them while the link hosts them. `drag_modifier` (none by
/// default) turns a drag anywhere in a floating window into a move, and a secondary drag into a
/// resize, while those modifiers are held. `tab_keys` are the chords of Next tab and Previous tab
/// (`DockTabKeys::CTRL` by default).
#[component]
pub fn DockHost(
    #[prop(default = DockHostLayout::new())] layout: DockHostLayout,
    #[prop(default = ComponentRef::new())] api: ComponentRef<DockApi>,
    bars: Option<Rc<dyn DockHostLink>>,
    #[prop(default = 0.0)] stack_below: f32,
    /// How wide a dock has a pane with a first page (`DockPane`) beside the others from.
    #[prop(default = 0.0)]
    beside_from: f32,
    #[prop(default = 0.0)] short_below: f32,
    #[prop(default = 0.0)] short_narrower_than: f32,
    #[prop(default = None)] drag_modifier: Prop<Option<Modifiers>>,
    #[prop(default = DockTabKeys::CTRL)] tab_keys: Prop<DockTabKeys>,
    menu: RenderFn<PopupHandle, NodeId>,
    splitter_thickness: f32,
    #[prop(default = 0.0)] splitter_reach: f32,
    tab_spacing: f32,
    back_shade: Prop<Color>,
    page_edge: RenderFn<Beside, NodeId>,
    icon_sidebar_width: Memo<f32>,
    #[prop(default = 0.0)] inset: Prop<f32>,
    tab: RenderFn<DockTabHandle, NodeId>,
    frame: Option<RenderFn<NodeId, NodeId>>,
    over: RenderFn<NodeId, NodeId>,
    fullscreen: Option<RenderFn<NodeId, NodeId>>,
    away: Option<RenderFn<DockAwayHandle, NodeId>>,
    loading: Option<RenderFn<DockCoverHandle, NodeId>>,
    chrome: Option<RenderFn<DockChromeHandle, NodeId>>,
    plate: Option<RenderFn<DockPlateHandle, NodeId>>,
    bar: Option<RenderFn<DockBarHandle, NodeId>>,
    splitter: Option<RenderFn<DockSplitterHandle, NodeId>>,
    strip: Option<RenderFn<DockStripHandle, NodeId>>,
    grip: Option<RenderFn<DockGripHandle, NodeId>>,
    preview: Option<RenderFn<DockPreviewHandle, NodeId>>,
    stack: Option<RenderFn<DockStackHandle, NodeId>>,
    switcher: Option<RenderFn<DockSwitcherHandle, NodeId>>,
    switch: Option<RenderFn<DockSwitchHandle, NodeId>>,
    dialog_chrome: Option<RenderFn<DockDialogHandle, NodeId>>,
    dialog_sheet: Option<RenderFn<DockDialogSheetHandle, NodeId>>,
    curves: DockCurves,
    #[prop(default = 0.0)] window_border: f32,
    #[prop(default = 0.0)] bar_margin: f32,
    bar_band: Option<RenderFn<DockBarBandHandle, NodeId>>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    let joined =
        use_context::<DockHostSlot>().is_some_and(|slot| !slot.is_local() && !slot.is_claimed());
    if joined {
        return content.call();
    }
    let style = HostStyle {
        api,
        stack_below,
        beside_from,
        short_below,
        short_narrower_than,
        drag_modifier,
        tab_keys,
        menu,
        splitter_thickness,
        splitter_reach,
        tab_spacing,
        back_shade,
        page_edge,
        icon_sidebar_width,
        inset,
        tab,
        frame,
        over,
        fullscreen,
        away,
        loading,
        chrome,
        plate,
        bar,
        splitter,
        strip,
        grip,
        preview,
        stack,
        switcher,
        switch,
        dialog_chrome,
        dialog_sheet,
        curves,
        window_border,
        bar_margin,
        bar_band,
    };
    // One whose owner has it stay after all is a tab again.
    let left_behind = create_memo(move || {
        let mut left_behind = layout.left_behind.get();
        left_behind.retain(|tab| layout.declared_tab(*tab, |tab| tab.back_closes) == Some(true));
        left_behind
    });
    create_effect(move || layout.left_behind.set(left_behind.get()));
    let structure = create_memo(move || {
        layout.declared.with(|declared| {
            let declaration = &declared.as_ref()?.declaration;
            Some(left_behind.with(|left_behind| Structure::of(declaration, left_behind)))
        })
    });
    create_effect(move || {
        let Some(structure) = structure.get() else {
            return;
        };
        untrack(|| {
            layout.reconcile(&structure);
            *layout.inner().structure.borrow_mut() = Some(structure);
        });
    });
    create_effect(move || layout.refresh_dialogs());
    let areas = create_memo(move || layout.areas());
    create_effect(move || {
        areas.track();
        untrack(|| layout.snap_again());
    });
    create_effect(move || layout.open_windows());
    let hosted = create_memo(move || Some(layout.hosted_now()));
    let bars = bars.or_else(|| use_context::<BarsAbove>().map(|above| above.0));
    if let Some(bars) = &bars {
        provide_context(BarsAbove(Rc::clone(bars)));
    }
    let link = Rc::new(LocalLink {
        layout,
        hosted,
        style,
        bars,
    });
    provide_context(DockJoin::none());
    provide_context(DockHostSlot::local(link));
    content.call()
}
