use be_lib_stable_hash::HashMap;
use be_wasm_schema::Schema;
use beui::canvas::Portal;
use beui::styled::{MenuNode, menu_action};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use crate::LiveExt;
use be_sdk::{EditorHost, ViewId, ViewRef};
use be_sdk_api as api;
use be_sdk_api::{
    ChildId, ChildTree, DockNodeId, DockRefusal, DockTabPath, DockTreeNode, ViewState,
};
use be_sdk_beui_dock::{
    BarBody, BodyOf, ChildBody, DockBarRoom, HostsChildren, TabKeys, declaration_to_api,
    host_child, hosted_from_api, kept_nodes, own_arrange, own_arranged, own_edit, own_state,
    request_to_api, spec_panes, tab_menu,
};
use beui::NodeId;
use beui::dock::{
    DockBarControl, DockBarPane, DockBodies, DockDeclaration, DockHostEvent, DockHostLink,
    DockHostSlot, DockHosted, DockMenus, DockRequest, DockSpec, DockSpecBar, DockState,
    DockTabControl, DockTabMenu, DockingSnapshot, TabId, dock_menu,
};
use beui::reactive::*;
use beui::styled::OverlaysWithin;
use beui::styled::WindowHandle;

use crate::child::{ChildDockTab, run_actions};
use crate::{Editor, Subregion};

mod saved;

const EMPTY_BODIES: u64 = 1 << 62;
const BAR_ROOM: f32 = 4096.0;

pub(crate) struct DockedTabs {
    /// The dock of the editor's frame.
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
    /// Whether the host holds the dock (`heard_hosted`).
    held: Cell<bool>,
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
            held: Cell::new(false),
        }
    }
}

/// `content` in a `DockHost` that hosts the dock it declares, and that dock's bars with the
/// platform's through `bars`.
#[component]
fn HostedHere(bars: Rc<dyn DockHostLink>, content: Box<dyn FnOnce() -> NodeId>) -> NodeId {
    let content = Cell::new(Some(content));
    view! {
        <beui::dock_host::styled::DockHost
            bars={Some(bars)}
            content={move || (content.take().expect("a dock host builds its content once"))()}
        />
    }
}

impl Drop for DockedTabs {
    fn drop(&mut self) {
        self.forget_windows(|_| true);
    }
}

impl DockedTabs {
    pub(crate) fn provide_slot(
        self: &Rc<Self>,
        host: &EditorHost,
        editor: Editor,
        frame: ReadSignal<Vec<MenuNode>>,
        docked: bool,
    ) {
        let frame = create_memo(move || match editor.frame_child_menu() {
            Some(child) => child.get(),
            None => frame.get(),
        });
        let link = self.link(host.clone(), editor, frame, docked);
        provide_context(saved::keeper(
            host.clone(),
            editor,
            self.kept.handle(),
            Rc::downgrade(&link),
        ));
        beui::dock::provide_dock_chrome(editor.chrome_shown().signal());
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
        let content: Box<dyn FnOnce() -> NodeId> = Box::new(content);
        beui::reactive::view! {
            <HostedHere bars content />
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

    fn link(
        self: &Rc<Self>,
        host: EditorHost,
        editor: Editor,
        frame: Memo<Vec<MenuNode>>,
        docked: bool,
    ) -> Rc<ProtocolLink> {
        let link = Rc::new_cyclic(|this| ProtocolLink {
            this: Weak::clone(this),
            host,
            docked,
            pushed: editor.dock_changes(),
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
            bar_bodies: OwnedSignal::new(HashMap::default()),
            declares: OwnedTrigger::new(),
            declaring: OwnedSignal::new(false),
            saving: saved::Saving::default(),
            menued: RefCell::default(),
            held: RefCell::default(),
            keys: RefCell::default(),
            worked: RefCell::default(),
            restoring: RefCell::default(),
            arranged: Cell::new(0),
            first: Cell::new(None),
            edited: OwnedTrigger::new(),
            refused: Cell::new(false),
        });
        *self.link.borrow_mut() = Some(Rc::clone(&link));
        let menus = link.menus.handle();
        let bar_bodies = link.bar_bodies.read_only();
        let menued = Rc::downgrade(&link);
        create_effect_on(
            move || {
                frame.with(|frame| crate::beui_frame::published_menu(frame));
                bar_bodies.track();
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
        let picking = Rc::downgrade(self);
        let pushed = link.pushed;
        let picks = link.host.clone();
        create_effect(move || {
            pushed.track();
            if !docked {
                return;
            }
            let taken = untrack(|| picks.take_view_menu_picks());
            let Some(tabs) = picking.upgrade() else {
                return;
            };
            for (view, id) in taken {
                let tab = TabId::new(view.0);
                if let Some(link) = tabs.link_of(tab) {
                    untrack(|| link.pick(tab, &id));
                }
            }
        });
        // What the root changed may have undone a change made here before it was heard: the dock is
        // worked into the tree again.
        let heard = Rc::downgrade(&link);
        create_effect(move || {
            pushed.track();
            if let Some(link) = heard.upgrade() {
                untrack(|| link.work());
            }
        });
        let tabs = Rc::downgrade(self);
        let held = Rc::downgrade(&link);
        on_cleanup(move || {
            let Some(tabs) = tabs.upgrade() else {
                return;
            };
            if let Some(link) = held.upgrade() {
                for view in link.menued.take() {
                    link.host.set_menu(view, ViewState::default());
                }
                tabs.link
                    .borrow_mut()
                    .take_if(|kept| Rc::ptr_eq(kept, &link));
                tabs.bump();
            }
        });
        link
    }

    /// The editor's dock where it has `tab`: a tab, a dialog, a bar or an empty pane's body.
    fn link_of(&self, tab: TabId) -> Option<Rc<ProtocolLink>> {
        let link = self.link.borrow();
        link.as_ref().filter(|link| link.has(tab)).cloned()
    }

    fn panel(&self, tab: TabId, window: Option<WindowHandle>) -> Option<NodeId> {
        self.link_of(tab)?.panel(tab, window)
    }

    /// Measures each bar as long as it would be with room for all of it: what the dock hosting this
    /// one gives it where it has that room, known from the frame that declares the bar. A bar given
    /// less is laid out in what it has (`BarPanel`), so its layout does not say. One of an editor
    /// that shows its dock itself and only lends its bars is measured once it is asked for.
    pub(crate) fn measure_bars(
        &self,
        document: &mut beui::native::Document,
        context: &beui::native::Context,
    ) {
        let link = self.link.borrow().clone();
        if let Some(link) = link {
            let bodies = link.bar_bodies.handle();
            for tab in link.bars() {
                if !link.docked && !link.panels.borrow().contains_key(&tab) {
                    continue;
                }
                let measured = beui::native::with_reactive_scope(document, || {
                    link.panel(tab, None)?;
                    link.panels.borrow().get(&tab)?.bar
                })
                .and_then(|bar| document.measure_node(context, bar, beui::Vec2::splat(BAR_ROOM)));
                let Some((size, direction)) = measured.zip(link.bar_direction(tab)) else {
                    continue;
                };
                let known = bodies.with_untracked(|bodies| bodies.get(&tab).copied());
                if known.map(|bar| (bar.size, bar.direction)) != Some((size, direction)) {
                    beui::native::with_reactive_scope(document, || {
                        bodies.update(|bodies| {
                            let bar = bodies.entry(tab).or_default();
                            (bar.size, bar.direction) = (size, direction);
                        });
                    });
                }
            }
        }
    }

    fn leave(&self, tab: TabId, window: WindowHandle) {
        if let Some(link) = self.link_of(tab) {
            link.leave(tab, window);
        }
    }

    pub(crate) fn is_bar(&self, tab: u64) -> bool {
        let link = self.link.borrow();
        let link = link.as_ref();
        link.is_some_and(|link| link.declares_bar(TabId::new(tab)))
    }

    pub(crate) fn window_id(&self, tab: u64) -> beui::WindowId {
        *self
            .windows
            .borrow_mut()
            .entry(tab)
            .or_insert_with(beui::WindowId::next)
    }

    /// The tab's window that shows what the editor itself opens, where its dock is joined in
    /// another: the one that asked, else the one with the keyboard, else the first in sight.
    pub(crate) fn presenting(&self, host: &EditorHost) -> Option<beui::WindowId> {
        self.revision.handle().track();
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

    /// Forgets the windows of the tabs the dock no longer holds, as the host says it holds it
    /// (`kept`, its tabs and what else stays the dock's): one it said it held and now lets go of
    /// (an editor whose dock no longer joins, `DockUpdate::Hosted` with none) holds none of its
    /// tabs any more, so each of their windows goes, not only once the editor goes. One not
    /// hosted yet says nothing of them.
    pub(crate) fn heard_hosted(&self, kept: Option<Vec<TabId>>) {
        let held = self.held.replace(kept.is_some());
        if held || kept.is_some() {
            let kept = kept.unwrap_or_default();
            self.forget_windows(|tab| !kept.contains(&TabId::new(tab)));
        }
    }

    /// Forgets the windows of the tabs `gone` says are gone for good, in the document too
    /// (`Document::forget_window`): a tab's window keeps its id, and the focus it had, only
    /// while the tab is in the dock.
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
    bar_bodies: OwnedSignal<HashMap<TabId, BarBody>>,
    declares: OwnedTrigger,
    declaring: OwnedSignal<bool>,
    saving: saved::Saving,
    menued: RefCell<Vec<ViewId>>,
    /// The tabs the host last said it holds.
    held: RefCell<Vec<TabId>>,
    keys: RefCell<TabKeys>,
    /// What was last worked into the tree, and the tree then.
    worked: RefCell<Option<(DockSpec, Vec<DockTreeNode>)>>,
    /// The layout asked for that is yet to be worked into the tree.
    restoring: RefCell<Option<DockState>>,
    /// The count of the layout last taken with what is declared.
    arranged: Cell<u64>,
    /// The tab that had the focus in the layout the dock started with.
    first: Cell<Option<TabId>>,
    /// Fires once the dock changed its tree itself.
    edited: OwnedTrigger,
    refused: Cell<bool>,
}

impl ProtocolLink {
    fn bars(&self) -> Vec<TabId> {
        let declared = self.declared.borrow();
        let bars = declared.iter().flat_map(|declared| &declared.bars);
        bars.map(|bar| bar.tab).collect()
    }

    fn declares_bar(&self, tab: TabId) -> bool {
        let declared = self.declared.borrow();
        let declared = declared.as_ref();
        declared.is_some_and(|declared| declared.bar(tab).is_some())
    }

    /// Whether `tab` is a tab, a dialog, a bar or an empty pane's body of what is declared.
    fn declares(&self, tab: TabId) -> bool {
        let declared = self.declared.borrow();
        let declares = declared.as_ref().is_some_and(|declared| {
            declared.tabs.iter().any(|held| held.tab == tab)
                || declared.dialogs.iter().any(|dialog| dialog.tab == tab)
        });
        declares || self.declares_bar(tab) || self.empty_key(tab).is_some()
    }

    /// Whether `tab` is one of this dock's: one it declares, or one gone from what is declared
    /// whose panel stays (`keep`).
    fn has(&self, tab: TabId) -> bool {
        self.declares(tab) || self.panels.borrow().contains_key(&tab)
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

    /// Works what the dock declares, or the layout it is to have, into its layout tree.
    fn work(&self) {
        let declared = self.declared.borrow();
        let Some(declaration) = declared.as_ref() else {
            return;
        };
        let held = self.host.dock_nodes();
        let restoring = self.restoring.take();
        let worked = self.worked.take();
        let same = |(spec, nodes): &(DockSpec, Vec<DockTreeNode>)| {
            *spec == declaration.spec && *nodes == held
        };
        let arranged = declaration.arranged.as_ref();
        let arranged = arranged.filter(|(count, _)| self.arranged.replace(*count) != *count);
        if restoring.is_none() && arranged.is_none() && worked.as_ref().is_some_and(same) {
            self.worked.replace(worked);
            return;
        }
        let keys = declaration.described();
        let keys: TabKeys = keys.map(|tab| (tab.tab, tab.key.clone())).collect();
        let before = own_state(&held, &keys);
        let anew = restoring.is_some();
        if let Some(restoring) = &restoring {
            self.first.set(restoring.focused_tab());
        }
        let mut state = match (restoring, arranged) {
            (Some(restoring), _) => restoring,
            (None, Some((_, layout))) => layout.clone().following(&before),
            (None, None) => before.clone(),
        };
        let hosts = declaration.hosts.iter();
        let hosts: Vec<_> = hosts
            .map(|host| (host.tab.tab, host.root.clone(), host.focus))
            .collect();
        let was = worked.as_ref().filter(|_| !anew);
        state.work_in(&declaration.spec, &hosts, was.map(|(spec, _)| spec));
        let empties = self.empties.borrow();
        let empty = |key: &str| {
            let mut panes = spec_panes(&declaration.spec).into_iter();
            let kept = panes.any(|pane| pane.keep && pane.key == key);
            empties.get(key).copied().filter(|_| kept)
        };
        let opens = |key: &str| {
            let mut windows = declaration.spec.windows.iter();
            let window = windows.find(|window| window.key == key)?;
            before.surface_by_key(key).is_none().then_some(window.opens)
        };
        let was = self.keys.borrow();
        let (put, gone) = own_edit(&held, &was, &keys, &state, anew, &empty, &opens);
        drop(was);
        let changed = self.host.edit_dock(put, gone);
        self.keys.replace(keys);
        self.worked
            .replace(Some((declaration.spec.clone(), self.host.dock_nodes())));
        drop(declared);
        if anew {
            let arranged = own_arranged(&state);
            self.host.request_dock(api::DockRequest::Arrange(arranged));
        }
        match changed {
            Ok(true) => self.edited.notify(),
            Ok(false) => {}
            Err(why) if self.refused.replace(true) => _ = why,
            Err(why) => eprintln!("the dock's layout was not changed: {why:?}"),
        }
    }

    /// The dock as its tree and the root have it.
    fn shown(&self) -> Option<DockHosted> {
        let hosted = self.host.dock_hosted()?;
        let state = own_state(&self.host.dock_nodes(), &self.keys.borrow());
        Some(hosted_from_api(&hosted, &state))
    }

    /// Gives each pane that stays while it holds no tab the view it shows then.
    fn number_empties(&self) {
        if let Some(declaration) = self.declared.borrow().as_ref() {
            let panes = spec_panes(&declaration.spec).into_iter();
            for pane in panes.filter(|pane| pane.keep) {
                self.empty_body(&pane.key);
            }
        }
    }

    fn send(&self) {
        let declared = self.declared.borrow();
        let Some(declaration) = declared.as_ref() else {
            return;
        };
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
        let bodies = self.bar_bodies.handle();
        let body = |bar: TabId| {
            bodies
                .with_untracked(|bodies| bodies.get(&bar).copied())
                .unwrap_or_default()
        };
        let block_type = self.host.block_type();
        let kind = |kind: &str| match block_type {
            Some(block_type) => format!("{}/{kind}", block_type.simple()),
            None => kind.to_owned(),
        };
        let keys = self.keys.borrow();
        let mut declared = declaration_to_api(declaration, &keys, &body, &kind);
        if let Some(first) = self.first.get() {
            declared.focus = Some(DockTabPath::own(first.value()));
        }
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
        self.host.declare_dock(Some(declared));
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
        let bar_bodies = self.bar_bodies.handle();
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
            let within = bar.map(|_| OverlaysWithin::new());
            if let Some(within) = within {
                provide_context(within);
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
            let Some(within) = within else {
                return Some(body);
            };
            content = Some(body);
            let open = create_memo(move || within.any());
            Some(view! {
                <BarPanel body tab open bodies={bar_bodies} />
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

    /// The direction `bar` is laid out along: that of the edge the host has it at, or it declared.
    fn bar_direction(&self, bar: TabId) -> Option<beui::Direction> {
        let hosted = self.watched.get().and_then(|hosted| {
            hosted.with_untracked(|hosted| hosted.as_ref()?.state.bar_placement(bar))
        });
        let declared = || {
            let declared = self.declared.borrow();
            Some(declared.as_ref()?.bar(bar)?.placement)
        };
        hosted
            .or_else(declared)
            .map(|placement| placement.direction())
    }

    /// The tabs that stay this dock's while the host holds `held`: those, the ones that still have
    /// a panel (`keep`), the dialogs and bars it declared, and its empty panes'.
    fn kept_tabs(&self, held: &[TabId]) -> Vec<TabId> {
        let mut tabs = held.to_vec();
        tabs.extend(self.panels.borrow().keys().copied());
        if let Some(declaration) = self.declared.borrow().as_ref() {
            tabs.extend(declaration.dialogs.iter().map(|dialog| dialog.tab));
            tabs.extend(declaration.bars.iter().map(|bar| bar.tab));
        }
        tabs.extend(self.empties.borrow().values().copied().map(TabId::new));
        tabs
    }

    /// Drops the panels of the tabs the host let go of, now that it holds `held`, and of those no
    /// longer declared. A tab declared that the host has yet to say it holds keeps its panel, whose
    /// body may show first, and so does one whose body hosts a joined dock, which the host holds
    /// the tabs of in its place.
    fn keep(&self, held: &[TabId]) {
        let before = self.held.replace(held.to_vec());
        let hosts = match self.bodies.borrow().as_ref() {
            Some(bodies) => bodies.hosts.get_untracked(),
            None => Vec::new(),
        };
        let gone: Vec<TabId> = {
            let panels = self.panels.borrow();
            panels
                .keys()
                .filter(|tab| !held.contains(tab) && !hosts.contains(tab))
                .filter(|tab| before.contains(tab) || !self.declares(**tab))
                .copied()
                .collect()
        };
        let dropped: Vec<Panel> = {
            let mut panels = self.panels.borrow_mut();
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

/// A bar's `body` in its view, as long as it needs (`DockedTabs::measure_bars`) or, given less, as
/// long as the view, where its surface scrolls.
#[component]
fn BarPanel(
    body: NodeId,
    tab: TabId,
    /// Whether something opened from it shows.
    open: Memo<bool>,
    bodies: Signal<HashMap<TabId, BarBody>>,
) -> NodeId {
    use beui::styled::{List, Space};
    create_effect(move || {
        let open = open.get();
        if bodies.with_untracked(|bodies| bodies.get(&tab).is_some_and(|bar| bar.open) != open) {
            bodies.update(|bodies| bodies.entry(tab).or_default().open = open);
        }
    });
    view! {
        <List direction=beui::Direction::Vertical align=beui::Align::Start spacing=Space::None>
            <ListItem shrink=1.0>
                <List
                    direction=beui::Direction::Horizontal
                    align=beui::Align::Start
                    spacing=Space::None
                >
                    <ListItem shrink=1.0>
                        <Portal node={Some(body)} />
                    </ListItem>
                </List>
            </ListItem>
        </List>
    }
}

fn own(tab: &DockTabPath) -> Option<TabId> {
    tab.is_own().then(|| TabId::new(tab.tab))
}

impl DockHostLink for ProtocolLink {
    fn declare(&self, declaration: DockDeclaration) {
        *self.declared.borrow_mut() = Some(declaration);
        self.number_empties();
        self.work();
        self.send();
        self.declares.notify();
        if !self.declaring.get_untracked() {
            self.declaring.set(true);
        }
    }

    fn hosted(&self) -> Memo<Option<DockHosted>> {
        let link = Weak::clone(&self.this);
        let pushed = self.pushed;
        let edited = self.edited.handle();
        create_memo(move || {
            pushed.track();
            edited.track();
            link.upgrade()?.shown()
        })
    }

    fn request(&self, request: DockRequest) {
        if let DockRequest::Restore(mut state) = request {
            state.mark_restored();
            self.restoring.replace(Some(state));
            self.work();
            return;
        }
        if let Some(request) = request_to_api(&request) {
            self.host.request_dock(request);
        }
    }

    fn listen(&self, events: Callback<DockHostEvent>) {
        let host = self.host.clone();
        let pushed = self.pushed;
        create_effect(move || {
            pushed.track();
            for event in untrack(|| host.take_dock_events()) {
                if let Some(tab) = own(event.tab()) {
                    let event = match event {
                        api::DockTabEvent::Close(_) => DockHostEvent::Close(tab),
                        api::DockTabEvent::Add(_) => DockHostEvent::Add(tab),
                        api::DockTabEvent::Reopen(_) => DockHostEvent::Reopen(tab),
                    };
                    untrack(|| events.call(event));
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
        if let Some(tabs) = self.tabs.upgrade() {
            tabs.bump();
        }
        let this = Weak::clone(&self.this);
        // Which tabs host a joined dock changes with what is declared.
        let declares = self.declares.handle();
        create_effect(move || {
            declares.track();
            let held = hosted.with(|hosted| hosted.as_ref().map(|hosted| hosted.tabs.clone()));
            if let Some(link) = this.upgrade() {
                untrack(|| link.keep(held.as_deref().unwrap_or_default()));
                if let Some(docked) = link.tabs.upgrade() {
                    let kept = held.as_deref().map(|held| link.kept_tabs(held));
                    docked.heard_hosted(kept);
                }
            }
        });
        self.bump();
    }

    fn withdraw(&self) {
        self.declared.borrow_mut().take();
        self.host.declare_dock(None);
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

struct EditorDocks(EditorHost);

impl HostsChildren for EditorDocks {
    fn declared(&self, child: ChildId) -> Option<Rc<api::DockDeclaration>> {
        self.0.child_dock(child)
    }

    fn trees(&self, child: ChildId) -> Vec<ChildTree> {
        self.0.child_dock_trees(child)
    }

    fn take_edited(&self, child: ChildId) -> bool {
        self.0.take_child_dock_edited(child)
    }

    fn change(
        &self,
        tree: u64,
        put: Vec<DockTreeNode>,
        gone: Vec<DockNodeId>,
    ) -> Result<(), DockRefusal> {
        self.0.change_child_dock(tree, put, gone)
    }

    fn take_requests(&self, child: ChildId) -> Vec<api::DockRequest> {
        self.0.take_child_dock_requests(child)
    }

    fn host(&self, child: ChildId, hold: api::DockHold) {
        self.0.host_child_dock(child, hold);
    }

    fn tell(&self, child: ChildId, event: api::DockTabEvent) {
        self.0.tell_child_dock(child, event);
    }
}

pub(crate) fn bridge_child_dock(
    editor: Editor,
    link: Rc<dyn DockHostLink>,
    placed: Memo<Option<crate::SubregionContent>>,
    state: ReadSignal<crate::ChildState>,
    docked_tab: Option<RenderFn<ChildDockTab, NodeId>>,
) {
    let host = editor.host();
    let pushed = editor.dock_changes();
    // The child placed last: one no longer placed stays in the dock that hosts it.
    let child = create_signal(None::<ChildId>);
    let leaving = host.clone();
    create_effect(move || {
        let placed = state.with(|state| state.child);
        let before = child.get_untracked();
        if placed.is_some() && placed != before {
            // The tab shows another child now: the one before is let go.
            if let Some(before) = before {
                leaving.host_child_dock(before, api::DockHold::Released);
            }
            child.set(placed);
        }
    });
    let (letting_go, withdrawn) = (host.clone(), Rc::clone(&link));
    // The dock has the child's place, where another it is to show would be placed: the child goes
    // and the place is back.
    create_effect_on_change(
        move || placed.get(),
        move |_, _| {
            if let Some(before) = child.get_untracked() {
                letting_go.host_child_dock(before, api::DockHold::Released);
                child.set(None);
                withdrawn.withdraw();
            }
        },
    );
    let docks: Rc<dyn HostsChildren> = Rc::new(EditorDocks(host));
    let bars = Rc::clone(&docks);
    let body = RenderFn::new(move |ChildBody { shown, of, owner }: ChildBody| {
        if let (BodyOf::Bar, Some(shown)) = (of, shown.clone()) {
            let body = view! {
                <DockTabBody editor shown={Some(shown.clone())} />
            };
            let docks = Rc::clone(&bars);
            return view! {
                <DockBarRoom docks heard=pushed shown body />
            };
        }
        let menu = (of == BodyOf::Tab)
            .then(|| tab_menu(Rc::clone(&bars), pushed, run_actions(editor), shown.clone()));
        let body = view! {
            <DockTabBody editor shown />
        };
        match (menu, docked_tab) {
            (None, _) => body,
            (Some(menu), Some(framed)) => framed.call(ChildDockTab { menu, body, owner }),
            (Some(menu), None) => {
                dock_menu(menu);
                body
            }
        }
    });
    host_child(docks, pushed, child.read_only(), link, body);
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

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct SavedDockLayout {
    keys: Vec<SavedKey>,
    nodes: Vec<DockTreeNode>,
    arranged: api::DockArranged,
    recent: Vec<u64>,
    bars: Vec<SavedBarPlace>,
}

/// The number a session declares a tab or bar by, and its id in the dock, which the rest of the
/// layout is saved in: a dock this one is joined in may name it by that id in its own
/// (`SavedBarPlace`), which it could not translate.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct SavedKey {
    key: u64,
    tab: u64,
}

/// What `arranged`'s bars cannot say: a pane of a dock joined below this one, named through the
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

/// The tabs of `state`, each known as its number, which a session keeps.
fn numbered(state: &DockState) -> TabKeys {
    let outside = state.outside().iter().map(|outside| outside.tab);
    let tabs = state.all_tabs().into_iter().chain(outside);
    // A dock joined in place of a tab is of a run: the tab is kept in its place.
    tabs.map(|tab| (tab, tab.value().to_string())).collect()
}

impl SavedDockLayout {
    pub fn of(snapshot: &DockingSnapshot<TabId>) -> Self {
        let state = snapshot.state();
        let spec = state.spec();
        let keys = snapshot.keys().map(|(key, tab)| SavedKey {
            key: key.value(),
            tab: tab.value(),
        });
        Self {
            keys: keys.collect(),
            bars: spec.bars.iter().filter_map(SavedBarPlace::of).collect(),
            nodes: kept_nodes(state, &numbered(state)),
            arranged: own_arranged(state),
            recent: state.recent_tabs().iter().map(|tab| tab.value()).collect(),
        }
    }

    pub fn snapshot(&self) -> DockingSnapshot<TabId> {
        let keys = self.nodes.iter().filter_map(|node| {
            let api::DockNodeId::Own(name) = &node.id else {
                return None;
            };
            let number = name.strip_prefix("tab:")?;
            Some((TabId::new(number.parse().ok()?), number.to_owned()))
        });
        let state = own_state(&self.nodes, &keys.collect());
        let mut spec = own_arrange(&state, &self.arranged, &mut own).spec();
        for place in &self.bars {
            place.apply(&mut spec);
        }
        // The tab shown last had the focus.
        spec.focus = self.recent.first().copied().map(TabId::new);
        let mut state = DockState::from_spec(&spec);
        state.keep_recent(self.recent.iter().copied().map(TabId::new));
        let keys = self.keys.iter();
        DockingSnapshot::new(
            state,
            keys.map(|saved| (TabId::new(saved.key), TabId::new(saved.tab))),
        )
    }
}

#[cfg(test)]
mod tests;
