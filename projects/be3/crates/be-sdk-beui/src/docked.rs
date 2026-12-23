use be_lib_stable_hash::HashMap;
use be_wasm_schema::Schema;
use beui::canvas::{Canvas, CanvasItem, Portal};
use beui::styled::{MenuNode, menu_action};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use be_sdk::{EditorHost, Pushed, ViewId, ViewRef};
use be_sdk_api as api;
use be_sdk_api::{
    ChildId, DockTabPath, ViewState,
    shell_types::{ActionOf, DockedTab},
};
use beui::NodeId;
use beui::dock::SplitSize;
use beui::dock::{
    DockAlign, DockBarControl, DockBarMove, DockBarPane, DockBarPlacement, DockBodies, DockCompact,
    DockDeclaration, DockDeclaredBar, DockDeclaredDialog, DockDeclaredGroup, DockDeclaredHost,
    DockDeclaredTab, DockDragStage, DockEdge, DockHostEvent, DockHostLink, DockHostSlot,
    DockHosted, DockMapping, DockMode, DockOutside, DockOutsidePlace, DockRequest, DockSpec,
    DockSpecBar, DockSpecEntry, DockSpecHome, DockSpecNode, DockSpecPane, DockSpecPlace,
    DockSpecWindow, DockState, DockVisit, DockingSnapshot, TabId, joined_host, joined_key,
};
use beui::dock::{DockMenus, DockTabControl, DockTabMenu, dock_menu};
use beui::icons::Glyph;
use beui::reactive::*;
use beui::styled::WindowHandle;
use uuid::Uuid;

use crate::child::{ChildDockTab, MenuMirror};
use crate::{Editor, Subregion};

mod saved;

const EMPTY_BODIES: u64 = 1 << 62;
const BAR_ROOM: f32 = 4096.0;
const EMPTY_BAR: beui::Vec2 = beui::vec2(1.0, 1.0);

pub(crate) struct DockedTabs {
    link: RefCell<Option<Rc<ProtocolLink>>>,
    revision: OwnedTrigger,
    slot: RefCell<Option<DockHostSlot>>,
    bars: RefCell<Option<Rc<dyn DockHostLink>>>,
    /// Whether the editor's dock kept itself in the frame (`saved::keeper`): it has one, so its
    /// frame is built again as the host docks or undocks it (`key`). A dock shown only after the
    /// frame was first built (its block loading) says so then, which `key` hears.
    kept: OwnedSignal<bool>,
    built: Cell<Option<bool>>,
    asking: OwnedSignal<Option<TabId>>,
    windows: RefCell<HashMap<u64, beui::WindowId>>,
    /// Whether the host has said it holds the dock since it last let it go (`heard_hosted`).
    hosted: Cell<bool>,
}

impl Default for DockedTabs {
    fn default() -> Self {
        Self {
            link: RefCell::default(),
            revision: OwnedTrigger::new(),
            slot: RefCell::default(),
            bars: RefCell::default(),
            kept: OwnedSignal::new(false),
            built: Cell::new(None),
            asking: OwnedSignal::new(None),
            windows: RefCell::default(),
            hosted: Cell::new(false),
        }
    }
}

impl Drop for DockedTabs {
    fn drop(&mut self) {
        self.forget_windows(|_| true);
    }
}

impl DockedTabs {
    pub(crate) fn provide_slot(
        &self,
        link: Rc<dyn DockHostLink>,
        docked: bool,
        host: &EditorHost,
        editor: Editor,
    ) {
        let joined = self
            .link
            .borrow()
            .as_ref()
            .map(Rc::downgrade)
            .unwrap_or_default();
        provide_context(saved::keeper(
            host.clone(),
            editor,
            self.kept.handle(),
            joined,
        ));
        beui::dock::provide_dock_chrome(editor.chrome_shown());
        self.built.set(Some(docked));
        match docked {
            true => {
                let slot = DockHostSlot::new(link);
                *self.slot.borrow_mut() = Some(slot.clone());
                *self.bars.borrow_mut() = None;
                provide_context(slot);
            }
            false => {
                *self.slot.borrow_mut() = None;
                *self.bars.borrow_mut() = Some(link);
            }
        }
    }

    pub(crate) fn hosting(&self, content: impl FnOnce() -> beui::NodeId + 'static) -> beui::NodeId {
        let Some(bars) = self.bars.borrow().clone() else {
            return content();
        };
        let content = Cell::new(Some(content));
        beui::reactive::view! {
            <beui::dock_host::styled::DockHost
                bars={Some(bars)}
                content={move || (content.take().expect("a dock host builds its content once"))()}
            />
        }
    }

    pub(crate) fn key(&self, docked: bool) -> bool {
        let asked = self.kept.get() || self.slot.borrow().as_ref().is_some_and(DockHostSlot::asked);
        match (asked, self.built.get()) {
            (false, Some(built)) => built,
            _ => docked,
        }
    }

    fn bump(&self) {
        self.revision.notify();
    }

    pub(crate) fn link(
        self: &Rc<Self>,
        host: EditorHost,
        editor: Editor,
        frame: ReadSignal<Vec<MenuNode>>,
        docked: bool,
    ) -> Rc<dyn DockHostLink> {
        let frame = create_memo(move || match editor.frame_child_menu() {
            Some(child) => child.get(),
            None => frame.get(),
        });
        let link = Rc::new_cyclic(|this| ProtocolLink {
            this: Weak::clone(this),
            host,
            view: ViewId::MAIN,
            docked,
            pushed: editor.pushed(Pushed::Docks),
            tabs: Rc::downgrade(self),
            bodies: RefCell::default(),
            placings: Cell::new(0),
            panels: RefCell::default(),
            menus: OwnedSignal::new(DockMenus::default()),
            frame,
            declared: RefCell::default(),
            watched: Cell::new(None),
            empties: RefCell::default(),
            asking: self.asking.handle(),
            bar_sizes: OwnedSignal::new(HashMap::default()),
            declares: OwnedTrigger::new(),
            declaring: OwnedSignal::new(false),
            saving: saved::Saving::default(),
            menued: RefCell::default(),
        });
        *self.link.borrow_mut() = Some(Rc::clone(&link));
        let menus = link.menus.handle();
        let sizes = link.bar_sizes.read_only();
        let menued = Rc::downgrade(&link);
        create_effect_on(
            move || {
                frame.with(|frame| crate::beui_frame::published_menu(frame));
                sizes.track();
                menus.with(|menus| {
                    for (_, items) in menus.values() {
                        items.with(|items| crate::beui_frame::published_menu(items));
                    }
                });
            },
            move |_, _| {
                if let Some(link) = menued.upgrade() {
                    link.send();
                }
            },
        );
        let picking = Rc::downgrade(&link);
        let pushed = link.pushed;
        let picks = link.host.clone();
        create_effect(move || {
            pushed.track();
            if !docked {
                return;
            }
            let taken = untrack(|| picks.take_view_menu_picks());
            if let Some(link) = picking.upgrade() {
                for (view, id) in taken {
                    untrack(|| link.pick(TabId::new(view.0), &id));
                }
            }
        });
        let tabs = Rc::downgrade(self);
        let held = Rc::downgrade(&link);
        on_cleanup(move || {
            let Some(tabs) = tabs.upgrade() else {
                return;
            };
            let mine = tabs
                .link
                .borrow()
                .as_ref()
                .is_some_and(|link| Weak::ptr_eq(&Rc::downgrade(link), &held));
            if mine {
                if let Some(link) = held.upgrade() {
                    for view in link.menued.take() {
                        link.host.set_menu(view, ViewState::default());
                    }
                }
                tabs.link.borrow_mut().take();
                tabs.bump();
            }
        });
        link
    }

    fn panel(&self, tab: TabId, window: Option<WindowHandle>) -> Option<NodeId> {
        let link = self.link.borrow().clone()?;
        link.panel(tab, window)
    }

    /// Measures each bar declared with no size, so the dock hosting this one has its size from the
    /// frame that declares it and need not show the bar's view first to hear it.
    pub(crate) fn measure_bars(
        &self,
        document: &mut beui::native::Document,
        context: &beui::native::Context,
    ) {
        let link = self.link.borrow().clone();
        let Some(link) = link.filter(|link| link.docked) else {
            return;
        };
        let sizes = link.bar_sizes.handle();
        for tab in link.unsized_bars() {
            let measured = beui::native::with_reactive_scope(document, || {
                link.panel(tab, None)?;
                link.panels.borrow().get(&tab)?.bar
            })
            .and_then(|bar| document.measure_node(context, bar, beui::Vec2::splat(BAR_ROOM)));
            if let Some(size) = measured.filter(|size| size.x > 0.0 && size.y > 0.0) {
                beui::native::with_reactive_scope(document, || {
                    sizes.update(|sizes| {
                        sizes.insert(tab, size);
                    });
                });
            }
        }
    }

    fn leave(&self, tab: TabId, window: WindowHandle) {
        if let Some(link) = self.link.borrow().clone() {
            link.leave(tab, window);
        }
    }

    pub(crate) fn is_bar(&self, tab: u64) -> bool {
        self.link.borrow().as_ref().is_some_and(|link| {
            link.declared
                .borrow()
                .as_ref()
                .is_some_and(|declared| declared.bar(TabId::new(tab)).is_some())
        })
    }

    pub(crate) fn window_id(&self, tab: u64) -> beui::WindowId {
        *self
            .windows
            .borrow_mut()
            .entry(tab)
            .or_insert_with(beui::WindowId::next)
    }

    pub(crate) fn presenting(&self, host: &EditorHost) -> Option<beui::WindowId> {
        let asking = self.asking.get();
        let link = self.link.borrow().clone()?;
        let hosted = link.watched.get()?.get()?;
        let tab = asking
            .or(hosted.focused)
            .filter(|tab| hosted.visible.contains(tab))
            .or_else(|| hosted.visible.first().copied())?;
        crate::module::Module::of(host)?.window(ViewRef {
            instance: host.instance()?,
            view: ViewId(tab.value()),
        })
    }

    /// Forgets the windows of the tabs `gone` says are gone for good, in the document too
    /// (`Document::forget_window`): a tab's window keeps its id, and the focus it had, only
    /// while the tab is in the dock.
    /// Forgets the windows of the tabs the dock no longer holds, as the host says it holds it
    /// (`kept`, its tabs and what else stays the dock's): one it said it held and now lets go of
    /// (an editor whose dock no longer joins, `DockUpdate::Hosted` with none) holds none of its
    /// tabs any more, so each of their windows goes, not only once the editor goes. One not
    /// hosted yet says nothing of them.
    pub(crate) fn heard_hosted(&self, kept: Option<&[TabId]>) {
        match kept {
            Some(kept) => {
                self.hosted.set(true);
                self.forget_windows(|tab| !kept.contains(&TabId::new(tab)));
            }
            None if self.hosted.replace(false) => self.forget_windows(|_| true),
            None => {}
        }
    }

    fn forget_windows(&self, gone: impl Fn(u64) -> bool) {
        let forgotten: Vec<beui::WindowId> = {
            let mut windows = self.windows.borrow_mut();
            let tabs: Vec<u64> = windows.keys().copied().filter(|tab| gone(*tab)).collect();
            tabs.into_iter()
                .filter_map(|tab| windows.remove(&tab))
                .collect()
        };
        for window in forgotten {
            beui::native::try_with_document(|document| document.forget_window(window));
        }
    }

    pub(crate) fn release(&self) {
        if self.asking.get_untracked().is_some() {
            self.asking.handle().set(None);
        }
    }
}

#[component]
pub(crate) fn DockedTabBody(tabs: Rc<DockedTabs>, tab: u64) -> NodeId {
    let revised = tabs.revision.handle();
    let node = create_signal(None);
    let window = beui::styled::use_window();
    let left = Rc::clone(&tabs);
    create_effect(move || {
        revised.track();
        let panel = untrack(|| tabs.panel(TabId::new(tab), window));
        node.set(panel);
    });
    on_cleanup(move || {
        if let Some(window) = window {
            left.leave(TabId::new(tab), window);
        }
    });
    view! {
        <beui::styled::List spacing=beui::styled::Space::None>
            <ListItem grow=1.0>
                <beui::canvas::Portal node={node} />
            </ListItem>
        </beui::styled::List>
    }
}

struct Panel {
    node: NodeId,
    /// A bar's own content, which it is as large as.
    bar: Option<NodeId>,
    window: Option<Signal<Option<WindowHandle>>>,
    _scope: Scope,
}

struct ProtocolLink {
    this: Weak<ProtocolLink>,
    host: EditorHost,
    view: ViewId,
    docked: bool,
    pushed: Trigger,
    tabs: Weak<DockedTabs>,
    bodies: RefCell<Option<DockBodies>>,
    placings: Cell<u64>,
    panels: RefCell<HashMap<TabId, Panel>>,
    menus: OwnedSignal<DockMenus>,
    frame: Memo<Vec<MenuNode>>,
    declared: RefCell<Option<DockDeclaration>>,
    watched: Cell<Option<Memo<Option<DockHosted>>>>,
    empties: RefCell<HashMap<String, u64>>,
    asking: Signal<Option<TabId>>,
    bar_sizes: OwnedSignal<HashMap<TabId, beui::Vec2>>,
    declares: OwnedTrigger,
    declaring: OwnedSignal<bool>,
    saving: saved::Saving,
    menued: RefCell<Vec<ViewId>>,
}

impl ProtocolLink {
    fn unsized_bars(&self) -> Vec<TabId> {
        let sizes = self.bar_sizes.handle();
        self.declared
            .borrow()
            .iter()
            .flat_map(|declared| &declared.bars)
            .map(|bar| bar.tab)
            .filter(|tab| sizes.with_untracked(|sizes| !sizes.contains_key(tab)))
            .collect()
    }

    fn empty_body(&self, key: &str) -> u64 {
        let mut empties = self.empties.borrow_mut();
        let next = EMPTY_BODIES + empties.len() as u64;
        *empties.entry(key.to_owned()).or_insert(next)
    }

    fn empty_key(&self, tab: TabId) -> Option<String> {
        self.empties
            .borrow()
            .iter()
            .find(|(_, held)| **held == tab.value())
            .map(|(key, _)| key.clone())
    }

    fn pick(&self, tab: TabId, id: &str) {
        let menus = self.menus.handle();
        let own = menus.with_untracked(|menus| {
            menus
                .get(&tab)
                .and_then(|(_, items)| menu_action(&items.get_untracked(), id))
        });
        let Some(action) = own.or_else(|| menu_action(&self.frame.get_untracked(), id)) else {
            return;
        };
        self.asking.set(Some(tab));
        action.run();
    }

    fn send(&self) {
        let declared = self.declared.borrow();
        let Some(declaration) = declared.as_ref() else {
            return;
        };
        for pane in spec_panes(&declaration.spec)
            .into_iter()
            .filter(|pane| pane.keep)
        {
            self.empty_body(&pane.key);
        }
        let empties = self.empties.borrow().clone();
        let menus = self.menus.handle();
        let frame = self.frame.get_untracked();
        let menu = |tab: TabId| {
            let mut nodes = menus.with_untracked(|menus| {
                menus
                    .get(&tab)
                    .map(|(_, items)| items.get_untracked())
                    .unwrap_or_default()
            });
            if !nodes.is_empty() && !frame.is_empty() {
                nodes.push(MenuNode::Separator);
            }
            nodes.extend(frame.iter().cloned());
            crate::beui_frame::published_menu(&nodes)
        };
        let empty = |pane: &DockSpecPane| {
            pane.keep
                .then(|| empties.get(&pane.key).copied())
                .flatten()
                .map(DockTabPath::own)
        };
        let sizes = self.bar_sizes.handle();
        let size = |bar: TabId| {
            sizes
                .with_untracked(|sizes| sizes.get(&bar).copied())
                .unwrap_or(beui::Vec2::ZERO)
        };
        let block_type = self.host.block_type();
        let kind = |kind: &str| match block_type {
            Some(block_type) => format!("{}/{kind}", block_type.simple()),
            None => kind.to_owned(),
        };
        let declared = declaration_to_api(declaration, &Own, &empty, &size, &kind);
        let views: Vec<ViewId> = match self.docked {
            true => declared
                .tabs
                .iter()
                .map(|tab| ViewId(tab.tab.tab))
                .collect(),
            false => Vec::new(),
        };
        for view in &views {
            self.host.set_menu(*view, menu(TabId::new(view.0)));
        }
        for gone in self.menued.replace(views.clone()) {
            if !views.contains(&gone) {
                self.host.set_menu(gone, ViewState::default());
            }
        }
        self.host.declare_dock(self.view, Some(declared));
    }

    fn bump(&self) {
        if let Some(tabs) = self.tabs.upgrade() {
            tabs.bump();
        }
    }

    fn panel(&self, tab: TabId, window: Option<WindowHandle>) -> Option<NodeId> {
        if let Some(panel) = self.panels.borrow().get(&tab) {
            if let (Some(shown), Some(window)) = (panel.window, window) {
                shown.set(Some(window));
            }
            return Some(panel.node);
        }
        let bodies = self.bodies.borrow().clone()?;
        let scope = bodies.scope.child()?;
        let menu = DockTabMenu {
            tab,
            menu: self.menus.handle(),
        };
        let this = Weak::clone(&self.this);
        let watched = self.watched.get();
        let empty = self.empty_key(tab);
        let bar = self
            .declared
            .borrow()
            .as_ref()
            .and_then(|declared| declared.bar(tab))
            .map(|bar| bar.placement);
        let sizes = self.bar_sizes.handle();
        let id = match window {
            Some(window) => Some(window.id),
            None if bar.is_some() => self.tabs.upgrade().map(|tabs| tabs.window_id(tab.value())),
            None => None,
        };
        let mut shown = None;
        let mut content = None;
        let panel = scope.context().run(|| {
            if let Some(id) = id {
                let current = create_signal(window);
                shown = Some(current);
                provide_context(WindowHandle::following(id, move || current.get()));
            }
            if let Some(key) = empty {
                return bodies.empty.call(key);
            }
            provide_context(menu);
            let request = Callback::new(move |request: DockRequest| {
                if let Some(link) = this.upgrade() {
                    link.request(request);
                }
            });
            if let Some(hosted) = watched {
                provide_context(DockTabControl::hosted(tab, hosted, request));
                if let Some(declared) = bar {
                    provide_context(DockBarControl::hosted(tab, declared, hosted, request));
                }
            }
            let body = bodies.body.call(tab);
            if let (Some(hosted), None) = (watched, bar) {
                let covers = create_memo(move || {
                    hosted.with(|hosted| {
                        hosted.as_ref().map_or_else(Vec::new, |hosted| {
                            hosted
                                .covers
                                .iter()
                                .filter(|(covered, _)| *covered == tab)
                                .map(|(_, rect)| *rect)
                                .collect::<Vec<_>>()
                        })
                    })
                });
                keep_clear(body, covers);
            }
            let measured = RenderFn::new(move |body: NodeId| {
                view! {
                    <MeasuredBar body tab sizes />
                }
            });
            content = bar.map(|_| body);
            Some(match bar {
                Some(_) => measured.call(body),
                None => body,
            })
        })?;
        self.panels.borrow_mut().insert(
            tab,
            Panel {
                node: panel,
                bar: content,
                window: shown,
                _scope: scope,
            },
        );
        Some(panel)
    }

    fn leave(&self, tab: TabId, window: WindowHandle) {
        let shown = self
            .panels
            .borrow()
            .get(&tab)
            .and_then(|panel| panel.window);
        if let Some(shown) = shown
            && shown.get_untracked() == Some(window)
        {
            shown.set(None);
        }
    }

    /// The tabs a dock holding `tabs` keeps a panel for: those, the bodies the host places, the
    /// dialogs and bars it declared, and its empty panes'.
    fn kept_tabs(&self, tabs: &[TabId]) -> Vec<TabId> {
        let mut tabs = tabs.to_vec();
        if let Some(bodies) = self.bodies.borrow().as_ref() {
            tabs.extend(bodies.hosts.get_untracked());
        }
        if let Some(declaration) = self.declared.borrow().as_ref() {
            tabs.extend(declaration.dialogs.iter().map(|dialog| dialog.tab));
            tabs.extend(declaration.bars.iter().map(|bar| bar.tab));
        }
        tabs.extend(self.empties.borrow().values().copied().map(TabId::new));
        tabs
    }

    fn keep(&self, tabs: &[TabId]) {
        let tabs = self.kept_tabs(tabs);
        let dropped: Vec<Panel> = {
            let mut panels = self.panels.borrow_mut();
            let gone: Vec<TabId> = panels
                .keys()
                .filter(|tab| !tabs.contains(tab))
                .copied()
                .collect();
            gone.into_iter()
                .filter_map(|tab| panels.remove(&tab))
                .collect()
        };
        if !dropped.is_empty() {
            drop(dropped);
            self.bump();
        }
    }
}

#[component]
fn MeasuredBar(body: NodeId, tab: TabId, sizes: Signal<HashMap<TabId, beui::Vec2>>) -> NodeId {
    use beui::styled::{List, Space};
    let measured = measure(body);
    create_effect(move || {
        let Some(size) = measured.get().map(|measured| measured.size) else {
            return;
        };
        if sizes.with_untracked(|sizes| sizes.get(&tab) != Some(&size)) {
            sizes.update(|sizes| {
                sizes.insert(tab, size);
            });
        }
    });
    view! {
        <Canvas>
            <CanvasItem x=0.0 y=0.0 width=BAR_ROOM height=BAR_ROOM clip=false>
                <List
                    direction=beui::Direction::Vertical
                    align=beui::Align::Start
                    spacing=Space::None
                >
                    <List
                        direction=beui::Direction::Horizontal
                        align=beui::Align::Start
                        spacing=Space::None
                    >
                        <Portal node={Some(body)} />
                    </List>
                </List>
            </CanvasItem>
        </Canvas>
    }
}

fn own(tab: &DockTabPath) -> Option<TabId> {
    tab.is_own().then(|| TabId::new(tab.tab))
}

/// How what a dock names crosses to the host: its tabs as paths, and the group each hosting tab
/// gave way to (`joined_key`).
pub(crate) trait Names {
    fn path(&self, tab: TabId) -> Option<DockTabPath>;
    /// The group in `host`'s place: its key, and the child it was spliced from, if one was.
    fn joined(&self, host: TabId) -> (String, Option<ChildId>);

    fn group(&self, key: &str) -> String {
        joined_host(key).map_or_else(|| key.to_owned(), |host| self.joined(host).0)
    }
}

/// An instance's names for its own dock.
pub(crate) struct Own;

impl Names for Own {
    fn path(&self, tab: TabId) -> Option<DockTabPath> {
        Some(DockTabPath::own(tab.value()))
    }

    fn joined(&self, host: TabId) -> (String, Option<ChildId>) {
        (joined_key(host), None)
    }
}

impl DockHostLink for ProtocolLink {
    fn declare(&self, declaration: DockDeclaration) {
        *self.declared.borrow_mut() = Some(declaration);
        self.send();
        self.declares.notify();
        if !self.declaring.get_untracked() {
            self.declaring.set(true);
        }
    }

    fn hosted(&self) -> Memo<Option<DockHosted>> {
        let host = self.host.clone();
        let view = self.view;
        let pushed = self.pushed;
        create_memo(move || {
            pushed.track();
            let hosted = host.dock_hosted(view)?;
            Some(hosted_from_api(&hosted, &mut |path| own(path)))
        })
    }

    fn request(&self, request: DockRequest) {
        if let Some(request) = request_to_api(&request, &Own) {
            self.host.request_dock(self.view, request);
        }
    }

    fn listen(&self, events: Callback<DockHostEvent>) {
        let host = self.host.clone();
        let view = self.view;
        let pushed = self.pushed;
        create_effect(move || {
            pushed.track();
            for tab in untrack(|| host.take_dock_closes(view)) {
                if let Some(tab) = own(&tab) {
                    untrack(|| events.call(DockHostEvent::Close(tab)));
                }
            }
        });
    }

    fn place(&self, bodies: DockBodies) {
        let placed = self.placings.get() + 1;
        self.placings.set(placed);
        *self.bodies.borrow_mut() = Some(bodies);
        let leaving = Weak::clone(&self.this);
        on_cleanup(move || {
            if let Some(link) = leaving.upgrade() {
                link.unplace(placed);
            }
        });
        let hosted = self.hosted();
        self.watched.set(Some(hosted));
        let this = Weak::clone(&self.this);
        let hosts = self.bodies.borrow().as_ref().map(|bodies| bodies.hosts);
        create_effect(move || {
            if let Some(hosts) = hosts {
                hosts.track();
            }
            let held = hosted.with(|hosted| hosted.as_ref().map(|hosted| hosted.tabs.clone()));
            if let Some(link) = this.upgrade() {
                untrack(|| link.keep(held.as_deref().unwrap_or_default()));
                if let Some(docked) = link.tabs.upgrade() {
                    let kept = held.as_deref().map(|held| link.kept_tabs(held));
                    docked.heard_hosted(kept.as_deref());
                }
            }
        });
        self.bump();
    }

    fn withdraw(&self) {
        self.declared.borrow_mut().take();
        self.host.declare_dock(self.view, None);
        if self.declaring.get_untracked() {
            self.declaring.set(false);
        }
    }
}

impl ProtocolLink {
    fn unplace(&self, placed: u64) {
        if self.placings.get() != placed {
            return;
        }
        self.bodies.borrow_mut().take();
        let panels = std::mem::take(&mut *self.panels.borrow_mut());
        drop(panels);
        self.bump();
    }
}

#[derive(Default)]
struct Paths {
    tabs: HashMap<DockTabPath, TabId>,
    paths: HashMap<TabId, DockTabPath>,
    joined: HashMap<TabId, (String, Option<ChildId>)>,
    next: u64,
}

impl Paths {
    fn tab(&mut self, path: &DockTabPath) -> TabId {
        if let Some(tab) = self.tabs.get(path) {
            return *tab;
        }
        self.next += 1;
        let tab = TabId::new(self.next);
        self.tabs.insert(path.clone(), tab);
        self.paths.insert(tab, path.clone());
        tab
    }
}

impl Names for Paths {
    fn path(&self, tab: TabId) -> Option<DockTabPath> {
        self.paths.get(&tab).cloned()
    }

    fn joined(&self, host: TabId) -> (String, Option<ChildId>) {
        self.joined
            .get(&host)
            .cloned()
            .unwrap_or_else(|| (joined_key(host), None))
    }
}

/// The tab that gave way to the dock of the descendant `owner` leads to.
fn hosting_tab(nodes: &api::DockNodes, owner: &[ChildId]) -> Option<DockTabPath> {
    fn find(node: &api::DockNode, child: ChildId) -> Option<(&api::DockGroup, &api::DockNode)> {
        match node {
            api::DockNode::Split { first, second, .. } => {
                find(first, child).or_else(|| find(second, child))
            }
            api::DockNode::Pane { entries, .. } => entries.iter().find_map(|entry| match entry {
                api::DockEntry::Tab(_) => None,
                api::DockEntry::Group { group, root } if group.child == Some(child) => {
                    Some((group, root.as_ref()))
                }
                api::DockEntry::Group { root, .. } => find(root, child),
            }),
        }
    }
    let roots: Vec<&api::DockNode> = nodes
        .main
        .iter()
        .chain(
            nodes
                .windows
                .iter()
                .filter_map(|window| window.root.as_ref()),
        )
        .collect();
    let (first, rest) = owner.split_first()?;
    let (mut group, mut root) = roots.iter().find_map(|root| find(root, *first))?;
    for child in rest {
        (group, root) = find(root, *child)?;
    }
    group.host.clone()
}

pub(crate) fn bridge_child_dock(
    editor: Editor,
    link: Rc<dyn DockHostLink>,
    state: ReadSignal<crate::ChildState>,
    docked_tab: Option<RenderFn<ChildDockTab, NodeId>>,
) {
    let host = editor.host();
    let pushed = editor.pushed(Pushed::Docks);
    let child = create_signal(None::<ChildId>);
    let last = Rc::new(Cell::new(None::<ChildId>));
    {
        let last = Rc::clone(&last);
        let leaving = host.clone();
        create_effect(move || {
            let placed = state.with(|state| state.child);
            if placed.is_some() && placed != last.get() {
                // The tab shows another child now: the one before is let go.
                if let Some(before) = last.replace(placed) {
                    leaving.host_child_dock(before, api::DockHold::Released);
                }
                child.set(placed);
            }
        });
    }
    let paths = Rc::new(RefCell::new(Paths::default()));
    let hosted = link.hosted();
    {
        let link = Rc::clone(&link);
        let host = host.clone();
        let paths = Rc::clone(&paths);
        let declared = RefCell::new(None::<(ChildId, DockDeclaration)>);
        // Declares what the child declares to the dock, then takes its requests, in one effect
        // so that the dock hears a declaration before the requests heard with it: effects woken
        // by one change run in no set order (projects/be3/guides/reactive.md, "When things run"). It tracks
        // `pushed` for requests and declarations heard, `hosted` for what the root hosts, since
        // a descendant's restore waits until the root hosts the group it replaces, and `child`
        // for the child placed. It declares only a declaration that changed, so what the root
        // hosts changing does not declare it again.
        create_effect(move || {
            pushed.track();
            hosted.track();
            let Some(child) = child.get() else {
                return;
            };
            untrack(|| {
                let declaration = host.child_dock(child);
                let converted = declaration.as_ref().and_then(|declaration| {
                    declaration_from_api(declaration, &mut paths.borrow_mut())
                });
                match converted {
                    Some(converted) => {
                        let fresh = declared
                            .borrow()
                            .as_ref()
                            .is_none_or(|(held, last)| *held != child || *last != converted);
                        if fresh {
                            declared.replace(Some((child, converted.clone())));
                            link.declare(converted);
                        }
                    }
                    None if declared.take().is_some() => link.withdraw(),
                    None => {}
                }
                host.take_child_dock_requests(child, |owner, request| {
                    let request = match (owner.is_empty(), &declaration) {
                        (true, _) => Ok(request_from_api(request, &mut paths.borrow_mut())),
                        (false, Some(declaration)) => {
                            nested_restore(hosted, declaration, owner, request, &paths)
                        }
                        (false, None) => Ok(None),
                    };
                    match request {
                        Ok(Some(request)) => link.request(request),
                        Ok(None) => {}
                        Err(Waiting) => return false,
                    }
                    true
                });
            });
        });
    }
    {
        let host = host.clone();
        let paths = Rc::clone(&paths);
        create_effect(move || {
            let Some(child) = child.get() else {
                return;
            };
            let hosted = hosted.get();
            untrack(|| {
                let paths = paths.borrow();
                let hold = match hosted {
                    Some(hosted) => api::DockHold::Hosted(hosted_to_api(&hosted, &*paths)),
                    None => api::DockHold::Placing,
                };
                host.host_child_dock(child, hold);
            });
        });
    }
    {
        let host = host.clone();
        let paths = Rc::clone(&paths);
        let closing = Rc::clone(&last);
        link.listen(Callback::new(move |event: DockHostEvent| {
            let DockHostEvent::Close(tab) = event;
            let path = paths.borrow().path(tab);
            if let (Some(child), Some(path)) = (closing.get(), path) {
                host.close_child_dock_tab(child, path);
            }
        }));
    }
    if let Some(scope) = owner_scope() {
        let paths = Rc::clone(&paths);
        let shown = Rc::clone(&last);
        let declared = host.clone();
        let menus = host.clone();
        let host = host.clone();
        let body = RenderFn::new(move |tab: TabId| {
            let path = paths.borrow().path(tab);
            let child = shown.get();
            let declaration = child.and_then(|child| untrack(|| declared.child_dock(child)));
            let dialog = declaration
                .as_ref()
                .zip(path.as_ref())
                .is_some_and(|(declaration, path)| declaration.dialog(path).is_some());
            let bar = declaration
                .as_ref()
                .zip(path.as_ref())
                .is_some_and(|(declaration, path)| declaration.bar(path).is_some());
            if let (true, Some(shown)) = (bar, child.zip(path.clone())) {
                let host = declared.clone();
                return view! {
                    <DockBarBody editor host pushed shown />
                };
            }
            let owner = declaration
                .as_ref()
                .zip(path.as_ref())
                .and_then(|(declaration, path)| {
                    declaration.owner_block(&path.via).map(Uuid::from_bytes)
                });
            let menu = tab_menu(editor, menus.clone(), pushed, child, path.clone());
            let shown = child.zip(path);
            let body = view! {
                <DockTabBody editor shown />
            };
            match (dialog, docked_tab) {
                (true, _) => body,
                (false, Some(framed)) => framed.call(ChildDockTab { menu, body, owner }),
                (false, None) => {
                    dock_menu(menu);
                    body
                }
            }
        });
        let emptied = Rc::clone(&last);
        let empty = RenderFn::new(move |key: String| {
            let child = emptied.get()?;
            let declaration = untrack(|| host.child_dock(child))?;
            let nodes = declaration.nest().ok()?;
            let path = nodes
                .panes()
                .into_iter()
                .find(|pane| pane.key == key)?
                .empty
                .clone()?;
            let shown = Some((child, path));
            Some(view! {
                <DockTabBody editor shown />
            })
        });
        link.place(DockBodies {
            scope,
            body,
            empty,
            hosts: create_memo(Vec::new),
        });
    }
    on_cleanup(move || {
        if let Some(child) = last.get() {
            host.host_child_dock(child, api::DockHold::Released);
        }
        link.withdraw();
    });
}

#[component]
fn DockBarBody(
    editor: Editor,
    host: EditorHost,
    pushed: Trigger,
    shown: (ChildId, DockTabPath),
) -> NodeId {
    let (child, path) = shown.clone();
    // The bar's size as it measured, and whether it runs across (along a top or bottom edge) where
    // it docks at an edge.
    let declared = create_memo(move || {
        pushed.track();
        let bar = untrack(|| host.child_dock(child))
            .and_then(|declaration| declaration.bar(&path).cloned());
        let size = bar
            .as_ref()
            .map(|bar| bar.size)
            .filter(|size| size.x > 0.0 && size.y > 0.0)
            .unwrap_or(EMPTY_BAR);
        let across = bar.and_then(|bar| match bar.placement {
            api::DockBarPlacement::Over(at) | api::DockBarPlacement::Beside(at) => Some(matches!(
                at.edge,
                api::DockEdge::Top | api::DockEdge::Bottom
            )),
            api::DockBarPlacement::Window(_) => None,
        });
        (size, across)
    });
    let shown = Some(shown);
    // Along the edge it docks at, the bar is at most as long as it measured, so a band shorter
    // than the bar (a phone's) squeezes it and its surface scrolls, rather than cutting it off;
    // across, and in a window of its own, it is the size it measured.
    let length = move |extent: f32, squeezed: bool| match squeezed {
        true => beui::styled::Length::Extent(beui::Extent::at_most(extent)),
        false => beui::styled::Length::Size(beui::styled::Size::Custom(extent)),
    };
    view! {
        <beui::styled::Frame
            width={move || {
                let (size, across) = declared.get();
                length(size.x, across == Some(true))
            }}
            height={move || {
                let (size, across) = declared.get();
                length(size.y, across == Some(false))
            }}
        >
            <DockTabBody editor shown />
        </beui::styled::Frame>
    }
}

#[component]
fn DockTabBody(editor: Editor, shown: Option<(ChildId, DockTabPath)>) -> NodeId {
    let placed = shown.map(|(child, path)| crate::SubregionContent::DockTab(path.through(child)));
    view! {
        <beui::styled::List spacing=beui::styled::Space::None>
            <ListItem grow=1.0>
                <Subregion
                    editor={editor}
                    placed={Prop::Static(placed)}
                    mode=api::ChildMode::Live
                />
            </ListItem>
        </beui::styled::List>
    }
}

fn tab_menu(
    editor: Editor,
    host: EditorHost,
    pushed: Trigger,
    child: Option<ChildId>,
    path: Option<DockTabPath>,
) -> Memo<Vec<MenuNode>> {
    let nodes = create_signal(Vec::<MenuNode>::new());
    let mirror = RefCell::new(MenuMirror::new(editor));
    let shown = child.zip(path);
    create_effect(move || {
        pushed.track();
        let Some((child, path)) = shown.clone() else {
            return;
        };
        let view = untrack(|| host.child_dock(child))
            .and_then(|declaration| declaration.tab(&path).map(|tab| tab.view.clone()))
            .unwrap_or_default();
        let of = ActionOf::DockTab(DockedTab { child, tab: path });
        let updated = mirror.borrow_mut().update(Some(of), &view);
        if let Some(updated) = updated {
            untrack(|| nodes.set(updated));
        }
    });
    create_memo(move || nodes.get())
}

/// A descendant's restore of a group the root has yet to host.
struct Waiting;

/// The root's request for what a descendant of the child asked: `None` when it asks for
/// nothing the root can do, as a restore of a group the child no longer declares.
fn nested_restore(
    hosted: Memo<Option<DockHosted>>,
    declaration: &api::DockDeclaration,
    owner: &[ChildId],
    request: &api::DockRequest,
    paths: &Rc<RefCell<Paths>>,
) -> Result<Option<DockRequest>, Waiting> {
    let api::DockRequest::Restore(layout) = request else {
        return Ok(request_from_api(request, &mut paths.borrow_mut()));
    };
    let Some(host) = declaration
        .nest()
        .ok()
        .and_then(|nodes| hosting_tab(&nodes, owner))
    else {
        return Ok(None);
    };
    let mut state = hosted.get_untracked().ok_or(Waiting)?.state;
    let group = joined_key(paths.borrow_mut().tab(&host));
    let found = state.find_group(&group).ok_or(Waiting)?;
    let from = {
        let mut paths = paths.borrow_mut();
        DockState::from_spec(&layout_to_spec(layout, &mut |path| Some(paths.tab(path))))
    };
    state.graft(
        found,
        &from,
        &DockMapping {
            tab: &|tab| Some(tab),
            key: &|key| Some(key.to_owned()),
            group: &|_| None,
            pane: None,
        },
    );
    Ok(Some(DockRequest::Restore(state)))
}

type TabOf<'a> = &'a mut dyn FnMut(&DockTabPath) -> Option<TabId>;

fn direction_to_api(direction: beui::Direction) -> api::DockDirection {
    match direction {
        beui::Direction::Horizontal => api::DockDirection::Horizontal,
        beui::Direction::Vertical => api::DockDirection::Vertical,
    }
}

fn direction_from_api(direction: api::DockDirection) -> beui::Direction {
    match direction {
        api::DockDirection::Horizontal => beui::Direction::Horizontal,
        api::DockDirection::Vertical => beui::Direction::Vertical,
    }
}

fn size_to_api(size: SplitSize) -> api::DockSplitSize {
    match size {
        SplitSize::Fraction(fraction) => api::DockSplitSize::Fraction(fraction),
        SplitSize::First(points) => api::DockSplitSize::First(points),
        SplitSize::Second(points) => api::DockSplitSize::Second(points),
    }
}

fn size_from_api(size: api::DockSplitSize) -> SplitSize {
    match size {
        api::DockSplitSize::Fraction(fraction) => SplitSize::Fraction(fraction),
        api::DockSplitSize::First(points) => SplitSize::First(points),
        api::DockSplitSize::Second(points) => SplitSize::Second(points),
    }
}

fn spec_panes(spec: &DockSpec) -> Vec<&DockSpecPane> {
    fn walk<'a>(node: &'a DockSpecNode, out: &mut Vec<&'a DockSpecPane>) {
        match node {
            DockSpecNode::Split { first, second, .. } => {
                walk(first, out);
                walk(second, out);
            }
            DockSpecNode::Pane(pane) => {
                out.push(pane);
                for entry in &pane.entries {
                    if let DockSpecEntry::Group { root, .. } = entry {
                        walk(root, out);
                    }
                }
            }
        }
    }
    let mut panes = Vec::new();
    for root in spec.main.iter().chain(
        spec.windows
            .iter()
            .filter_map(|window| window.root.as_ref()),
    ) {
        walk(root, &mut panes);
    }
    panes
}

type EmptyOf<'a> = &'a dyn Fn(&DockSpecPane) -> Option<DockTabPath>;

fn spec_node(node: &DockSpecNode, names: &dyn Names, empty: EmptyOf<'_>) -> api::DockNode {
    match node {
        DockSpecNode::Split {
            key,
            direction,
            size,
            first,
            second,
        } => api::DockNode::Split {
            split: api::DockSplit {
                key: key.clone(),
                direction: direction_to_api(*direction),
                size: size_to_api(*size),
            },
            first: Box::new(spec_node(first, names, empty)),
            second: Box::new(spec_node(second, names, empty)),
        },
        DockSpecNode::Pane(pane) => {
            let mut kept = Vec::new();
            let mut shown = None;
            for (index, entry) in pane.entries.iter().enumerate() {
                let entry = match entry {
                    DockSpecEntry::Tab(tab) => names.path(*tab).map(api::DockEntry::Tab),
                    DockSpecEntry::Group { key, pinned, root } => Some(api::DockEntry::Group {
                        group: api::DockGroup {
                            key: names.group(key),
                            pinned: *pinned,
                            host: joined_host(key).and_then(|host| names.path(host)),
                            child: joined_host(key).and_then(|host| names.joined(host).1),
                            title: String::new(),
                        },
                        root: Box::new(spec_node(root, names, empty)),
                    }),
                };
                if let Some(entry) = entry {
                    if index == pane.active {
                        shown = Some(kept.len() as u32);
                    }
                    kept.push(entry);
                }
            }
            api::DockNode::Pane {
                pane: api::DockPane {
                    key: pane.key.clone(),
                    active: shown.or((!kept.is_empty()).then_some(0)),
                    vertical: pane.vertical,
                    icons_only: pane.icons_only,
                    sidebar: pane.sidebar,
                    keep: pane.keep,
                    area: pane.area.clone(),
                    empty: empty(pane),
                    bare: pane.bare,
                    hide_empty_bar: pane.hide_empty_bar,
                },
                entries: kept,
            }
        }
    }
}

/// Names each group as the declaration does (`DockDeclaredGroup`), so a group's title reaches the
/// host as it came from it.
fn title_groups(node: &mut api::DockNode, title: &dyn Fn(&str) -> Option<String>) {
    match node {
        api::DockNode::Split { first, second, .. } => {
            title_groups(first, title);
            title_groups(second, title);
        }
        api::DockNode::Pane { entries, .. } => {
            for entry in entries {
                if let api::DockEntry::Group { group, root } = entry {
                    if let Some(named) = title(&group.key) {
                        group.title = named;
                    }
                    title_groups(root, title);
                }
            }
        }
    }
}

fn spec_nodes(spec: &DockSpec, names: &dyn Names, empty: EmptyOf<'_>) -> api::DockNodes {
    api::DockNodes {
        main: spec.main.as_ref().map(|main| spec_node(main, names, empty)),
        windows: spec
            .windows
            .iter()
            .map(|window| api::DockFloating {
                window: api::DockWindow {
                    key: window.key.clone(),
                    rect: window.rect,
                    placed: window.placed.clone(),
                    hidden: window.hidden,
                },
                root: window
                    .root
                    .as_ref()
                    .map(|root| spec_node(root, names, empty)),
            })
            .collect(),
    }
}

pub(crate) fn declaration_to_api(
    declaration: &DockDeclaration,
    names: &dyn Names,
    empty: EmptyOf<'_>,
    size: &dyn Fn(TabId) -> beui::Vec2,
    kind: &dyn Fn(&str) -> String,
) -> api::DockDeclaration {
    let spec = &declaration.spec;
    let mut nodes = spec_nodes(spec, names, empty);
    let title = |key: &str| declaration.group_title(key).map(str::to_owned);
    if let Some(main) = &mut nodes.main {
        title_groups(main, &title);
    }
    for window in &mut nodes.windows {
        if let Some(root) = &mut window.root {
            title_groups(root, &title);
        }
    }
    api::DockDeclaration {
        tree: api::DockTree::flatten(&nodes, spec.focus.and_then(|tab| names.path(tab))),
        tabs: declaration
            .described()
            .filter_map(|tab| {
                Some(api::DockTab {
                    tab: names.path(tab.tab)?,
                    key: tab.key.clone(),
                    title: tab.title.clone(),
                    glyph: tab
                        .icon
                        .map(|icon| icon.as_str().to_owned())
                        .unwrap_or_default(),
                    closable: tab.closable,
                    back_closes: tab.back_closes,
                    unread: tab.unread,
                    view: ViewState::default(),
                })
            })
            .collect(),
        dialogs: declaration
            .dialogs
            .iter()
            .filter_map(|dialog| {
                Some(api::DockDialog {
                    tab: names.path(dialog.tab)?,
                    parent: names.path(dialog.parent)?,
                    title: dialog.title.clone(),
                    glyph: dialog
                        .icon
                        .map(|icon| icon.as_str().to_owned())
                        .unwrap_or_default(),
                    size: dialog.size,
                    modal: dialog.modal,
                    dismiss_on_outside_press: dialog.dismiss_on_outside_press,
                    closable: dialog.closable,
                })
            })
            .collect(),
        bars: declaration
            .bars
            .iter()
            .filter_map(|bar| {
                Some(api::DockBar {
                    tab: names.path(bar.tab)?,
                    key: bar.key.clone(),
                    kind: kind(&bar.kind),
                    owner: match bar.owner {
                        Some(owner) => Some(names.path(owner)?),
                        None => None,
                    },
                    placement: placement_to_api(bar.placement),
                    size: size(bar.tab),
                    pane: bar.pane.and_then(|tab| names.path(tab)),
                })
            })
            .collect(),
    }
}

fn api_node(node: &api::DockNode, tab: TabOf<'_>) -> DockSpecNode {
    match node {
        api::DockNode::Split {
            split,
            first,
            second,
        } => DockSpecNode::Split {
            key: split.key.clone(),
            direction: direction_from_api(split.direction),
            size: size_from_api(split.size),
            first: Box::new(api_node(first, tab)),
            second: Box::new(api_node(second, tab)),
        },
        api::DockNode::Pane { pane, entries } => {
            let mut kept = Vec::new();
            let mut active = 0;
            for (index, entry) in entries.iter().enumerate() {
                let entry = match entry {
                    api::DockEntry::Tab(path) => tab(path).map(DockSpecEntry::Tab),
                    api::DockEntry::Group { group, root } => Some(DockSpecEntry::Group {
                        key: group
                            .host
                            .as_ref()
                            .and_then(&mut *tab)
                            .map_or_else(|| group.key.clone(), joined_key),
                        pinned: group.pinned,
                        root: Box::new(api_node(root, tab)),
                    }),
                };
                if let Some(entry) = entry {
                    if pane.active == Some(index as u32) {
                        active = kept.len();
                    }
                    kept.push(entry);
                }
            }
            DockSpecNode::Pane(DockSpecPane {
                key: pane.key.clone(),
                entries: kept,
                active,
                vertical: pane.vertical,
                icons_only: pane.icons_only,
                sidebar: pane.sidebar,
                keep: pane.keep,
                area: pane.area.clone(),
                bare: pane.bare,
                hide_empty_bar: pane.hide_empty_bar,
            })
        }
    }
}

fn nodes_spec(nodes: &api::DockNodes, tab: TabOf<'_>) -> DockSpec {
    DockSpec {
        main: nodes.main.as_ref().map(|main| api_node(main, tab)),
        windows: nodes
            .windows
            .iter()
            .map(|window| DockSpecWindow {
                key: window.window.key.clone(),
                rect: window.window.rect,
                placed: window.window.placed.clone(),
                hidden: window.window.hidden,
                root: window.root.as_ref().map(|root| api_node(root, tab)),
            })
            .collect(),
        ..DockSpec::default()
    }
}

fn declaration_from_api(
    declaration: &api::DockDeclaration,
    paths: &mut Paths,
) -> Option<DockDeclaration> {
    let nodes = declaration.nest().ok()?;
    let spec = nodes_spec(&nodes, &mut |path| Some(paths.tab(path)));
    let spec = DockSpec {
        focus: declaration
            .tree
            .focus
            .as_ref()
            .map(|focus| paths.tab(focus)),
        ..spec
    };
    let mut tabs: Vec<DockDeclaredTab> = declaration
        .tabs
        .iter()
        .map(|tab| DockDeclaredTab {
            tab: paths.tab(&tab.tab),
            key: tab.key.clone(),
            title: tab.title.clone(),
            icon: Glyph::from_codepoint(&tab.glyph),
            picture: None,
            closable: tab.closable,
            back_closes: tab.back_closes,
            unread: tab.unread,
            group: None,
        })
        .collect();
    let dialogs = declaration
        .dialogs
        .iter()
        .map(|dialog| DockDeclaredDialog {
            tab: paths.tab(&dialog.tab),
            key: String::new(),
            parent: paths.tab(&dialog.parent),
            title: dialog.title.clone(),
            icon: Glyph::from_codepoint(&dialog.glyph),
            size: dialog.size,
            modal: dialog.modal,
            dismiss_on_outside_press: dialog.dismiss_on_outside_press,
            closable: dialog.closable,
        })
        .collect();
    let bars = declaration
        .bars
        .iter()
        .map(|bar| DockDeclaredBar {
            tab: paths.tab(&bar.tab),
            key: bar.key.clone(),
            kind: bar.kind.clone(),
            owner: bar.owner.as_ref().map(|owner| paths.tab(owner)),
            placement: placement_from_api(&bar.placement),
            pane: bar.pane.as_ref().map(|pane| paths.tab(pane)),
        })
        .collect();
    let groups = nodes
        .groups()
        .into_iter()
        .filter(|group| !group.title.is_empty())
        .map(|group| DockDeclaredGroup {
            key: group.key.clone(),
            title: group.title.clone(),
        })
        .collect();
    for group in nodes.groups() {
        if let Some(host) = &group.host {
            let host = paths.tab(host);
            paths.joined.insert(host, (group.key.clone(), group.child));
        }
    }
    let hosts = joined_roots(&spec)
        .into_iter()
        .filter_map(|(host, root)| {
            let tab = tabs.iter().position(|tab| tab.tab == host)?;
            Some(DockDeclaredHost {
                tab: tabs.remove(tab),
                root: root.clone(),
                focus: None,
            })
        })
        .collect();
    Some(DockDeclaration {
        spec,
        tabs,
        dialogs,
        bars,
        groups,
        hosts,
    })
}

/// The groups of `spec` that took a tab's place (`joined_key`), innermost first.
fn joined_roots(spec: &DockSpec) -> Vec<(TabId, &DockSpecNode)> {
    let mut roots = Vec::new();
    for pane in spec_panes(spec) {
        for entry in &pane.entries {
            if let DockSpecEntry::Group { key, root, .. } = entry
                && let Some(host) = joined_host(key)
            {
                roots.push((host, &**root));
            }
        }
    }
    roots.reverse();
    roots
}

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct SavedDockLayout {
    layout: api::DockLayout,
    recent: Vec<u64>,
    history: Vec<(u64, u64, bool)>,
    bars: Vec<SavedBarPlace>,
}

/// What `layout`'s bars cannot say: a pane of a dock joined below this one, named through the
/// tabs hosting it (`via`, with `pane` that dock's own id), and where the bar was among its pane's
/// bars across layers (`DockSpecBar::slot`).
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct SavedBarPlace {
    bar: u64,
    via: Vec<u64>,
    pane: u64,
    slot: Option<u64>,
}

impl SavedBarPlace {
    fn of(bar: &DockSpecBar) -> Option<Self> {
        let deeper = bar.pane.as_ref().filter(|pane| !pane.via.is_empty());
        if deeper.is_none() && bar.slot.is_none() {
            return None;
        }
        Some(Self {
            bar: bar.bar.value(),
            via: deeper.map_or_else(Vec::new, |pane| {
                pane.via.iter().map(|tab| tab.value()).collect()
            }),
            pane: deeper.map_or(0, |pane| pane.tab.value()),
            slot: bar.slot.map(|slot| slot as u64),
        })
    }

    fn apply(&self, spec: &mut DockSpec) {
        let Some(bar) = spec.bars.iter_mut().find(|bar| bar.bar.value() == self.bar) else {
            return;
        };
        if !self.via.is_empty() {
            bar.pane = Some(DockBarPane {
                via: self.via.iter().copied().map(TabId::new).collect(),
                tab: TabId::new(self.pane),
            });
        }
        bar.slot = self.slot.map(|slot| slot as usize);
    }
}

impl SavedDockLayout {
    pub fn of(snapshot: &DockingSnapshot<TabId>) -> Self {
        let state = snapshot.state();
        let spec = state.spec();
        Self {
            bars: spec.bars.iter().filter_map(SavedBarPlace::of).collect(),
            layout: spec_to_layout(&spec, &Own),
            recent: state.recent_tabs().iter().map(|tab| tab.value()).collect(),
            history: state
                .history()
                .iter()
                .map(|visit| (visit.from.value(), visit.to.value(), visit.opened))
                .collect(),
        }
    }

    pub fn snapshot(&self) -> DockingSnapshot<TabId> {
        let mut spec = layout_to_spec(&self.layout, &mut |path| {
            path.is_own().then(|| TabId::new(path.tab))
        });
        for place in &self.bars {
            place.apply(&mut spec);
        }
        let mut state = DockState::from_spec(&spec);
        state.keep_visits(
            self.recent.iter().copied().map(TabId::new).collect(),
            self.history
                .iter()
                .map(|&(from, to, opened)| DockVisit {
                    from: TabId::new(from),
                    to: TabId::new(to),
                    opened,
                })
                .collect(),
        );
        let mut tabs = state.all_tabs();
        tabs.extend(state.bars());
        tabs.extend(state.outside().iter().map(|outside| outside.tab));
        tabs.sort();
        tabs.dedup();
        DockingSnapshot::new(state, tabs.into_iter().map(|tab| (tab, tab)))
    }

    pub fn map_tabs(&self, map: impl Fn(TabId) -> TabId) -> Self {
        let spec = layout_to_spec(&self.layout, &mut |path| {
            path.is_own().then(|| map(TabId::new(path.tab)))
        });
        let mapped = |tab: u64| map(TabId::new(tab)).value();
        Self {
            bars: self
                .bars
                .iter()
                .map(|place| SavedBarPlace {
                    bar: mapped(place.bar),
                    via: place
                        .via
                        .iter()
                        .enumerate()
                        .map(|(at, &tab)| if at == 0 { mapped(tab) } else { tab })
                        .collect(),
                    ..place.clone()
                })
                .collect(),
            layout: spec_to_layout(&spec, &Own),
            recent: self.recent.iter().map(|&tab| mapped(tab)).collect(),
            history: self
                .history
                .iter()
                .map(|&(from, to, opened)| (mapped(from), mapped(to), opened))
                .collect(),
        }
    }
}

fn spec_to_layout(spec: &DockSpec, names: &dyn Names) -> api::DockLayout {
    let nodes = spec_nodes(spec, names, &|_| None);
    api::DockLayout {
        tree: api::DockTree::flatten(&nodes, spec.focus.and_then(|tab| names.path(tab))),
        homes: spec
            .homes
            .iter()
            .filter_map(|home| {
                Some(api::DockHome {
                    tab: names.path(home.tab)?,
                    place: api_place(&home.place, names),
                })
            })
            .collect(),
        bars: spec
            .bars
            .iter()
            .filter_map(|bar| {
                Some(api::DockPlacedBar {
                    bar: names.path(bar.bar)?,
                    owner: match bar.owner {
                        Some(owner) => Some(names.path(owner)?),
                        None => None,
                    },
                    placement: placement_to_api(bar.placement),
                    hidden: bar.hidden,
                    pane: bar
                        .pane
                        .as_ref()
                        .and_then(DockBarPane::resolved)
                        .and_then(|tab| names.path(tab)),
                })
            })
            .collect(),
        outside: spec
            .outside
            .iter()
            .filter_map(|outside| {
                Some(api::DockOutside {
                    tab: names.path(outside.tab)?,
                    place: match &outside.place {
                        DockOutsidePlace::Pane { key, index } => {
                            api::DockOutsidePlace::Pane(api::DockOutsidePane {
                                key: key.clone(),
                                index: *index as u32,
                            })
                        }
                        DockOutsidePlace::Window { rect } => api::DockOutsidePlace::Window(*rect),
                    },
                })
            })
            .collect(),
        unlocked: spec
            .unlocked
            .iter()
            .map(|place| api_place(place, names))
            .collect(),
        compact: spec
            .compact
            .iter()
            .filter_map(|compact| {
                Some(api::DockCompact {
                    stage: names.path(compact.stage)?,
                    shown: compact.shown.and_then(|tab| names.path(tab)),
                    portrait: compact.portrait,
                    landscape: compact.landscape,
                    folded: compact.folded,
                })
            })
            .collect(),
        auto_hidden: spec.auto_hidden.iter().copied().map(edge_to_api).collect(),
    }
}

fn api_place(place: &DockSpecPlace, names: &dyn Names) -> api::DockPlace {
    match place {
        DockSpecPlace::Area(area) => api::DockPlace::Area(area.clone()),
        DockSpecPlace::Group(group) => api::DockPlace::Group(names.group(group)),
    }
}

/// `joined` pairs the key of each group that took a tab's place with what it is keyed here.
fn spec_place(place: &api::DockPlace, joined: &[(String, String)]) -> DockSpecPlace {
    match place {
        api::DockPlace::Area(area) => DockSpecPlace::Area(area.clone()),
        api::DockPlace::Group(group) => DockSpecPlace::Group(
            joined
                .iter()
                .find(|(key, _)| key == group)
                .map_or_else(|| group.clone(), |(_, here)| here.clone()),
        ),
    }
}

fn layout_to_spec(layout: &api::DockLayout, tab: TabOf<'_>) -> DockSpec {
    let Ok(nodes) = layout.tree.nest() else {
        return DockSpec::default();
    };
    let spec = nodes_spec(&nodes, tab);
    let joined: Vec<(String, String)> = nodes
        .groups()
        .into_iter()
        .filter_map(|group| {
            let host = tab(group.host.as_ref()?)?;
            Some((group.key.clone(), joined_key(host)))
        })
        .collect();
    DockSpec {
        focus: layout.tree.focus.as_ref().and_then(&mut *tab),
        homes: layout
            .homes
            .iter()
            .filter_map(|home| {
                Some(DockSpecHome {
                    tab: tab(&home.tab)?,
                    place: spec_place(&home.place, &joined),
                })
            })
            .collect(),
        bars: layout
            .bars
            .iter()
            .filter_map(|bar| {
                Some(DockSpecBar {
                    bar: tab(&bar.bar)?,
                    owner: match &bar.owner {
                        Some(owner) => Some(tab(owner)?),
                        None => None,
                    },
                    placement: placement_from_api(&bar.placement),
                    hidden: bar.hidden,
                    pane: bar.pane.as_ref().and_then(&mut *tab).map(DockBarPane::own),
                    slot: None,
                })
            })
            .collect(),
        outside: layout
            .outside
            .iter()
            .filter_map(|outside| {
                Some(DockOutside {
                    tab: tab(&outside.tab)?,
                    place: match &outside.place {
                        api::DockOutsidePlace::Pane(pane) => DockOutsidePlace::Pane {
                            key: pane.key.clone(),
                            index: pane.index as usize,
                        },
                        api::DockOutsidePlace::Window(rect) => {
                            DockOutsidePlace::Window { rect: *rect }
                        }
                    },
                })
            })
            .collect(),
        unlocked: layout
            .unlocked
            .iter()
            .map(|place| spec_place(place, &joined))
            .collect(),
        compact: layout
            .compact
            .iter()
            .filter_map(|compact| {
                Some(DockCompact {
                    stage: tab(&compact.stage)?,
                    shown: compact.shown.as_ref().and_then(&mut *tab),
                    portrait: compact.portrait,
                    landscape: compact.landscape,
                    folded: compact.folded,
                })
            })
            .collect(),
        auto_hidden: layout
            .auto_hidden
            .iter()
            .copied()
            .map(edge_from_api)
            .collect(),
        ..spec
    }
}

fn hosted_from_api(hosted: &api::DockHosted, tab: TabOf<'_>) -> DockHosted {
    let state = DockState::from_spec(&layout_to_spec(&hosted.layout, tab));
    let mut list =
        |paths: &[DockTabPath]| -> Vec<TabId> { paths.iter().filter_map(&mut *tab).collect() };
    let tabs = list(&hosted.tabs);
    let visible = list(&hosted.visible);
    let covers = hosted
        .covers
        .iter()
        .filter_map(|cover| Some((tab(&cover.tab)?, cover.rect)))
        .collect();
    DockHosted {
        state,
        tabs,
        focused: hosted.focused.as_ref().and_then(&mut *tab),
        shown: hosted.shown.as_ref().and_then(&mut *tab),
        visible,
        fullscreen: hosted.fullscreen.as_ref().and_then(&mut *tab),
        mode: match hosted.mode {
            api::DockMode::Tiled => DockMode::Tiled,
            api::DockMode::Compact => DockMode::Compact,
            api::DockMode::Stacked => DockMode::Stacked,
        },
        covers,
    }
}

fn hosted_to_api(hosted: &DockHosted, names: &dyn Names) -> api::DockHosted {
    let list = |tabs: &[TabId]| tabs.iter().filter_map(|tab| names.path(*tab)).collect();
    api::DockHosted {
        layout: spec_to_layout(&hosted.state.spec(), names),
        tabs: list(&hosted.tabs),
        focused: hosted.focused.and_then(|tab| names.path(tab)),
        shown: hosted.shown.and_then(|tab| names.path(tab)),
        visible: list(&hosted.visible),
        fullscreen: hosted.fullscreen.and_then(|tab| names.path(tab)),
        mode: match hosted.mode {
            DockMode::Tiled => api::DockMode::Tiled,
            DockMode::Compact => api::DockMode::Compact,
            DockMode::Stacked => api::DockMode::Stacked,
        },
        covers: hosted
            .covers
            .iter()
            .filter_map(|(tab, rect)| {
                Some(api::DockCover {
                    tab: names.path(*tab)?,
                    rect: *rect,
                })
            })
            .collect(),
        // The host counts restores (`EditorHost::take_child_dock_requests`).
        restored: 0,
    }
}

fn request_to_api(request: &DockRequest, names: &dyn Names) -> Option<api::DockRequest> {
    Some(match request {
        DockRequest::Show(tab) => api::DockRequest::Show(names.path(*tab)?),
        DockRequest::Restore(state) => {
            api::DockRequest::Restore(spec_to_layout(&state.spec(), names))
        }
        DockRequest::Fullscreen(None) => api::DockRequest::Fullscreen(None),
        DockRequest::Fullscreen(Some((tab, area))) => {
            api::DockRequest::Fullscreen(Some(api::DockFullscreen {
                tab: names.path(*tab)?,
                area: *area,
            }))
        }
        DockRequest::PlaceBar(bar, placement) => api::DockRequest::PlaceBar(api::DockBarPlace {
            bar: names.path(*bar)?,
            placement: placement.map(placement_to_api),
        }),
        DockRequest::HideBar(bar, hidden) => api::DockRequest::HideBar(api::DockBarHide {
            bar: names.path(*bar)?,
            hidden: *hidden,
        }),
        DockRequest::MoveBar(bar, moved) => api::DockRequest::MoveBar(api::DockBarMove {
            bar: names.path(*bar)?,
            at: moved.at,
            stage: match moved.stage {
                DockDragStage::Move => api::DockDragStage::Move,
                DockDragStage::Drop => api::DockDragStage::Drop,
                DockDragStage::Cancel => api::DockDragStage::Cancel,
            },
        }),
    })
}

fn request_from_api(request: &api::DockRequest, paths: &mut Paths) -> Option<DockRequest> {
    Some(match request {
        api::DockRequest::Show(tab) => DockRequest::Show(paths.tab(tab)),
        api::DockRequest::Restore(layout) => {
            DockRequest::Restore(DockState::from_spec(&layout_to_spec(layout, &mut |path| {
                Some(paths.tab(path))
            })))
        }
        api::DockRequest::Fullscreen(None) => DockRequest::Fullscreen(None),
        api::DockRequest::Fullscreen(Some(fullscreen)) => {
            DockRequest::Fullscreen(Some((paths.tab(&fullscreen.tab), fullscreen.area)))
        }
        api::DockRequest::PlaceBar(place) => DockRequest::PlaceBar(
            paths.tab(&place.bar),
            place.placement.as_ref().map(placement_from_api),
        ),
        api::DockRequest::HideBar(hide) => DockRequest::HideBar(paths.tab(&hide.bar), hide.hidden),
        api::DockRequest::MoveBar(moved) => DockRequest::MoveBar(
            paths.tab(&moved.bar),
            DockBarMove {
                at: moved.at,
                stage: match moved.stage {
                    api::DockDragStage::Move => DockDragStage::Move,
                    api::DockDragStage::Drop => DockDragStage::Drop,
                    api::DockDragStage::Cancel => DockDragStage::Cancel,
                },
            },
        ),
    })
}

fn edge_to_api(edge: DockEdge) -> api::DockEdge {
    match edge {
        DockEdge::Top => api::DockEdge::Top,
        DockEdge::Bottom => api::DockEdge::Bottom,
        DockEdge::Left => api::DockEdge::Left,
        DockEdge::Right => api::DockEdge::Right,
    }
}

fn edge_from_api(edge: api::DockEdge) -> DockEdge {
    match edge {
        api::DockEdge::Top => DockEdge::Top,
        api::DockEdge::Bottom => DockEdge::Bottom,
        api::DockEdge::Left => DockEdge::Left,
        api::DockEdge::Right => DockEdge::Right,
    }
}

fn placement_to_api(placement: DockBarPlacement) -> api::DockBarPlacement {
    let at = |edge: DockEdge, align: DockAlign| api::DockBarEdge {
        edge: edge_to_api(edge),
        align: match align {
            DockAlign::Start => api::DockAlign::Start,
            DockAlign::Center => api::DockAlign::Center,
            DockAlign::End => api::DockAlign::End,
        },
    };
    match placement {
        DockBarPlacement::Over(edge, align) => api::DockBarPlacement::Over(at(edge, align)),
        DockBarPlacement::Beside(edge, align) => api::DockBarPlacement::Beside(at(edge, align)),
        DockBarPlacement::Window { edge, origin } => {
            api::DockBarPlacement::Window(api::DockBarWindow {
                edge: edge_to_api(edge),
                origin,
            })
        }
    }
}

fn placement_from_api(placement: &api::DockBarPlacement) -> DockBarPlacement {
    let align = |at: &api::DockBarEdge| match at.align {
        api::DockAlign::Start => DockAlign::Start,
        api::DockAlign::Center => DockAlign::Center,
        api::DockAlign::End => DockAlign::End,
    };
    match placement {
        api::DockBarPlacement::Over(at) => {
            DockBarPlacement::Over(edge_from_api(at.edge), align(at))
        }
        api::DockBarPlacement::Beside(at) => {
            DockBarPlacement::Beside(edge_from_api(at.edge), align(at))
        }
        api::DockBarPlacement::Window(window) => DockBarPlacement::Window {
            edge: edge_from_api(window.edge),
            origin: window.origin,
        },
    }
}

#[cfg(test)]
mod tests;
