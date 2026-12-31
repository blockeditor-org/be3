use be_lib_stable_hash::HashMap;
use be_wasm_schema::Schema;
use beui::canvas::Portal;
use beui::styled::{MenuNode, menu_action};
use beui::{Rect, WindowId};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use crate::LiveExt;
use be_sdk::toolkit::Toolkit;
use be_sdk::{FrameChrome, ViewId, ViewRef};
use be_sdk_api as api;
use be_sdk_api::{ChildId, DockTabPath, DockTreeNode, ViewState};
use be_sdk_beui_dock::{
    BarBody, BodyOf, ChildBody, DockBarRoom, TabKeys, declaration_to_api, host_child,
    hosted_from_api, kept_nodes, own_arrange, own_arranged, own_edit, own_state, request_to_api,
    spec_panes, tab_menu,
};
use beui::NodeId;
use beui::dock::{
    DockBarControl, DockBodies, DockChrome, DockDeclaration, DockHostEvent, DockHostLink,
    DockHostSlot, DockHosted, DockMenus, DockRequest, DockSpec, DockState, DockTabControl,
    DockTabMenu, DockingSnapshot, TabId, dock_menu,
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
    /// What several fingers that tap one of its views do, as in the editor's main view.
    taps: RefCell<Option<Rc<dyn Fn(usize) -> bool>>>,
    /// What a finger kept off one of its views does, as in the editor's main view.
    refused: RefCell<Option<Rc<dyn Fn()>>>,
    /// The size the host last showed each view of the dock's at.
    sizes: RefCell<HashMap<TabId, beui::Vec2>>,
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
            taps: RefCell::default(),
            refused: RefCell::default(),
            sizes: RefCell::default(),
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

fn tab_window(editor: Editor, tab: TabId) -> Option<beui::WindowId> {
    let toolkit = Toolkit::of(editor);
    crate::module::Module::of(toolkit)?.window(ViewRef {
        instance: toolkit.instance()?,
        view: ViewId(tab.value()),
    })
}

impl Drop for DockedTabs {
    fn drop(&mut self) {
        self.forget_windows(|_| true);
    }
}

impl DockedTabs {
    pub(crate) fn provide_slot(
        self: &Rc<Self>,
        editor: Editor,
        frame: ReadSignal<Vec<MenuNode>>,
        docked: bool,
    ) {
        let frame = create_memo(
            move || match crate::editor::state(editor).frame_child_menu() {
                Some(child) => child.get(),
                None => frame.get(),
            },
        );
        let link = self.link(editor, frame, docked);
        provide_context(saved::keeper(
            editor,
            self.kept.handle(),
            Rc::downgrade(&link),
        ));
        let chrome = editor.chrome().signal();
        beui::dock::provide_dock_chrome(create_memo(move || match chrome.get() {
            FrameChrome::Drawn => DockChrome::Shown,
            FrameChrome::Held => DockChrome::Held,
            FrameChrome::None => DockChrome::Hidden,
        }));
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

    /// Has `tap` hear several fingers that tap one of its views, each a window of its own.
    pub(crate) fn hear_taps(&self, tap: impl Fn(usize) -> bool + 'static) {
        self.taps.replace(Some(Rc::new(tap)));
    }

    /// Has `refused` hear a finger kept off one of its views (`on_finger_refused`).
    pub(crate) fn hear_refused(&self, refused: impl Fn() + 'static) {
        self.refused.replace(Some(Rc::new(refused)));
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
        editor: Editor,
        frame: Memo<Vec<MenuNode>>,
        docked: bool,
    ) -> Rc<ProtocolLink> {
        let link = Rc::new_cyclic(|this| ProtocolLink {
            this: Weak::clone(this),
            toolkit: Toolkit::of(editor),
            docked,
            pushed: crate::live::changes(&Toolkit::of(editor).dock_changes()),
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
            unturned: OwnedSignal::new(Vec::new()),
            former: RefCell::default(),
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
        let pushed = link.pushed;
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
                    link.toolkit.set_menu(view, ViewState::default());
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

    /// Runs what was picked in the menu of `tab`, by the control at `rect` in its points if one,
    /// while the dock has it.
    pub(crate) fn pick(&self, tab: TabId, id: &str, rect: Option<Rect>) {
        if let Some(link) = self.link_of(tab) {
            let window = self.window_id(tab.value());
            let control = rect.map(|rect| (rect, window));
            untrack(|| link.pick(tab, id, control));
        }
    }

    fn panel(&self, tab: TabId, window: Option<WindowHandle>) -> Option<NodeId> {
        self.link_of(tab)?.panel(tab, window)
    }

    /// Measures each bar as long as it would be with room for all of it: what the dock hosting this
    /// one gives it where it has that room, known from the frame that declares the bar. A bar given
    /// less is laid out in what it has (`BarPanel`), so its layout does not say.
    pub(crate) fn measure_bars(
        &self,
        document: &mut beui::native::Document,
        context: &beui::native::Context,
    ) {
        let link = self.link.borrow().clone();
        if let Some(link) = link {
            let bodies = link.bar_bodies.handle();
            // One still laid out as it was is measured as it will be.
            let unturned = link.unturned.get_untracked();
            link.leave_turned(document, Vec::new());
            for tab in link.bars() {
                let measured = beui::native::with_reactive_scope(document, || link.bar_node(tab))
                    .and_then(|(bar, along)| {
                        let room = beui::Vec2::splat(BAR_ROOM);
                        Some((document.measure_node(context, bar, room)?, along))
                    });
                let Some((size, direction)) = measured else {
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
            link.leave_turned(document, unturned);
        }
    }

    /// The host shows the view `tab` at `size`.
    pub(crate) fn shows(&self, tab: u64, size: beui::Vec2) {
        self.sizes.borrow_mut().insert(TabId::new(tab), size);
    }

    /// Lays out each bar along the direction its place has, but one whose view the host gives the
    /// shape it had along the other: that it still shows, so it is drawn as it was until the host,
    /// told how large it is turned (`measure_bars`), turns the view.
    pub(crate) fn turn_bars(&self, document: &mut beui::native::Document) {
        let Some(link) = self.link.borrow().clone() else {
            return;
        };
        let bodies = link.bar_bodies.get_untracked();
        let sizes = self.sizes.borrow();
        let mut former = link.former.borrow_mut();
        former.retain(|tab, _| bodies.contains_key(tab));
        let mut unturned = Vec::new();
        for (tab, body) in &bodies {
            let shown = |bar: &BarBody| sizes.get(tab).is_some_and(|view| bar.is_for(*view));
            match link.bar_direction(*tab) {
                Some(along) if along != body.direction => {
                    former.insert(*tab, *body);
                }
                _ if shown(body) => {
                    former.remove(tab);
                }
                _ => {}
            }
            if let Some(former) = former.get(tab).filter(|former| shown(former)) {
                unturned.push((*tab, former.direction));
            } else {
                former.remove(tab);
            }
        }
        drop((sizes, former));
        link.leave_turned(document, unturned);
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
    pub(crate) fn presenting(&self, editor: Editor) -> Option<beui::WindowId> {
        self.revision.handle().track();
        let asking = self.asking.get();
        let link = self.link.borrow().clone()?;
        let hosted = link.watched.get()?.get()?;
        let tab = asking
            .or(hosted.focused)
            .filter(|tab| hosted.visible.contains(tab))
            .or_else(|| hosted.visible.first().copied())?;
        tab_window(editor, tab)
    }

    /// The windows of its tabs in sight, where its dock is joined in another.
    pub(crate) fn in_sight(&self, editor: Editor) -> Vec<beui::WindowId> {
        self.revision.handle().track();
        let link = self.link.borrow().clone();
        let hosted = link.and_then(|link| link.watched.get()?.get());
        hosted.map_or_else(Vec::new, |hosted| {
            let tabs = hosted.visible.iter();
            tabs.filter_map(|tab| tab_window(editor, *tab)).collect()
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
        let mut sizes = self.sizes.borrow_mut();
        sizes.retain(|tab, _| !gone(tab.value()));
        drop(sizes);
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
    let tapped = Rc::clone(&tabs);
    on_finger_tap(move |fingers: usize| {
        let tap = tapped.taps.borrow().clone();
        tap.is_some_and(|tap| tap(fingers))
    });
    let kept_off = Rc::clone(&tabs);
    on_finger_refused(move || {
        let refused = kept_off.refused.borrow().clone();
        if let Some(refused) = refused {
            refused();
        }
    });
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
    toolkit: Toolkit,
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
    /// The bars laid out along another direction than their place has (`DockHosted::unturned`).
    unturned: OwnedSignal<Vec<(TabId, beui::Direction)>>,
    /// How each of those was measured along that.
    former: RefCell<HashMap<TabId, BarBody>>,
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

    /// Whether `tab` is a bar of a dock that shows itself, which lends it to its host. That has a
    /// panel only while the host shows it: a panel takes the bar from where it showed as it is
    /// built.
    fn lent(&self, tab: TabId) -> bool {
        !self.docked && self.declares_bar(tab)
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

    fn pick(&self, tab: TabId, id: &str, control: Option<(Rect, WindowId)>) {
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
        action.run_from(control);
    }

    /// Works what the dock declares, or the layout it is to have, into its layout tree.
    fn work(&self) {
        let declared = self.declared.borrow();
        let Some(declaration) = declared.as_ref() else {
            return;
        };
        let held = self.toolkit.dock_nodes();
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
        let edit = |anew| {
            let (put, gone) = own_edit(&held, &was, &keys, &state, anew, &empty, &opens);
            self.toolkit.edit_dock(put, gone)
        };
        // One refused would be refused from then on, as the next is made of the same tree.
        let changed = edit(anew).or_else(|why| {
            eprintln!("the dock is laid out anew, as a change of its layout was refused: {why:?}");
            edit(true)
        });
        drop(was);
        self.keys.replace(keys);
        self.worked
            .replace(Some((declaration.spec.clone(), self.toolkit.dock_nodes())));
        drop(declared);
        if anew {
            let arranged = own_arranged(&state);
            self.toolkit
                .request_dock(api::DockRequest::Arrange(arranged));
        }
        match changed {
            Ok(true) => self.edited.notify(),
            Ok(false) => {}
            Err(why) => eprintln!("the dock's layout was not changed: {why:?}"),
        }
    }

    /// The dock as its tree and the root have it.
    fn shown(&self) -> Option<DockHosted> {
        let hosted = self.toolkit.dock_hosted()?;
        let state = own_state(&self.toolkit.dock_nodes(), &self.keys.borrow());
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
        let keys = self.keys.borrow();
        let mut declared = declaration_to_api(declaration, &keys, &body);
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
            self.toolkit.set_menu(*view, menu(TabId::new(view.0)));
        }
        for gone in self.menued.replace(views.clone()) {
            if !views.contains(&gone) {
                self.toolkit.set_menu(gone, ViewState::default());
            }
        }
        self.toolkit.declare_dock(Some(declared));
    }

    fn bump(&self) {
        if let Some(tabs) = self.tabs.upgrade() {
            tabs.bump();
        }
    }

    fn panel(&self, tab: TabId, window: Option<WindowHandle>) -> Option<NodeId> {
        let bodies = self.bodies.borrow().clone()?;
        let shows_lent = window.is_some() && self.lent(tab);
        if shows_lent {
            // One made to be measured by showed the bar only from when it was built.
            let shown = |panel: &Panel| panel.window.is_some_and(|at| at.get_untracked().is_some());
            let mut panels = self.panels.borrow_mut();
            let measured = panels.get(&tab).is_some_and(|panel| !shown(panel));
            let dropped = measured.then(|| panels.remove(&tab));
            drop(panels);
            drop(dropped);
            bodies.shows.call((tab, true));
        }
        if let Some(panel) = self.panels.borrow().get(&tab) {
            if let (Some(shown), Some(window)) = (panel.window, window) {
                shown.set(Some(window));
            }
            return Some(panel.node);
        }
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
            if shows_lent {
                // However it goes, as its bar may be declared no longer by then.
                let shows = bodies.shows;
                on_cleanup(move || shows.call((tab, false)));
            }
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
                DockTabControl::hosted(tab, hosted, request).provide();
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
                        let hosted = hosted.as_ref();
                        hosted.map_or_else(Vec::new, |hosted| hosted.covers_of(tab))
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
            if !self.docked {
                let left = self.panels.borrow_mut().remove(&tab);
                drop(left);
            }
        }
    }

    fn leave_turned(
        &self,
        document: &mut beui::native::Document,
        unturned: Vec<(TabId, beui::Direction)>,
    ) {
        if self.unturned.with_untracked(|held| *held != unturned) {
            beui::native::with_reactive_scope(document, || self.unturned.set(unturned));
        }
    }

    /// What `bar` is measured by, and the direction that is laid out along. One the dock shows
    /// itself, which it lends to the host, is measured there: a panel of it made for the host would
    /// take it from where it shows, so that is not before the host holds it.
    fn bar_node(&self, bar: TabId) -> Option<(NodeId, beui::Direction)> {
        if !self.docked {
            let bodies = self.bodies.borrow().clone()?;
            if let Some(shown) = bodies.lent.call(bar) {
                return Some(shown);
            }
            if !self.lends(bar) {
                return None;
            }
        }
        self.panel(bar, None)?;
        let content = self.panels.borrow().get(&bar)?.bar?;
        Some((content, self.bar_direction(bar)?))
    }

    /// Whether the host holds `bar`, which it shows.
    fn lends(&self, bar: TabId) -> bool {
        self.watched.get().is_some_and(|hosted| {
            hosted.with_untracked(|hosted| {
                let held = |hosted: &DockHosted| hosted.state.bar_placement(bar).is_some();
                hosted.as_ref().is_some_and(held)
            })
        })
    }

    /// The direction `bar` is laid out along: that of the edge the host has it at, or it declared.
    fn bar_direction(&self, bar: TabId) -> Option<beui::Direction> {
        let hosted = self
            .watched
            .get()
            .and_then(|hosted| hosted.with_untracked(|hosted| hosted.as_ref()?.bar_placement(bar)));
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
    /// longer declared. A tab the host has yet to say it holds keeps its panel, whose body may show
    /// first, and so does one whose body hosts a joined dock.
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
        // The root shows a tab in the view its number names.
        let main = TabId::new(api::ViewId::MAIN.0);
        assert!(
            declaration.tabs.iter().all(|tab| tab.tab != main),
            "no tab is numbered as the main view is",
        );
        let comes = {
            let tabs = declaration.tabs.iter().map(|tab| tab.tab);
            let bars = declaration.bars.iter().map(|bar| bar.tab);
            let dialogs = declaration.dialogs.iter().map(|dialog| dialog.tab);
            (tabs.chain(bars).chain(dialogs)).any(|tab| !self.declares(tab))
        };
        *self.declared.borrow_mut() = Some(declaration);
        self.number_empties();
        self.work();
        self.send();
        // Its view may show already, with none of it.
        if comes {
            self.bump();
        }
        self.declares.notify();
        if !self.declaring.get_untracked() {
            self.declaring.set(true);
        }
    }

    fn hosted(&self) -> Memo<Option<DockHosted>> {
        let link = Weak::clone(&self.this);
        let pushed = self.pushed;
        let edited = self.edited.handle();
        let unturned = self.unturned.handle();
        create_memo(move || {
            pushed.track();
            edited.track();
            let shown = link.upgrade()?.shown()?;
            Some(DockHosted {
                unturned: unturned.get(),
                ..shown
            })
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
            self.toolkit.request_dock(request);
        }
    }

    fn listen(&self, events: Callback<DockHostEvent>) {
        let toolkit = self.toolkit;
        let pushed = self.pushed;
        create_effect(move || {
            pushed.track();
            for event in untrack(|| toolkit.take_dock_events()) {
                if let Some(tab) = own(event.tab()) {
                    let event = match event {
                        api::DockTabEvent::Close(_) => DockHostEvent::Close(tab),
                        api::DockTabEvent::Add(_) => DockHostEvent::Add(tab),
                        api::DockTabEvent::Open(_) => DockHostEvent::Open(tab),
                        api::DockTabEvent::GoTo(to) => DockHostEvent::GoTo(tab, to.place as usize),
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
        self.toolkit.declare_dock(None);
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
        self.watched.set(None);
        self.bodies.borrow_mut().take();
        // It goes with the scope that placed them, and frames go on asking for the bars' places.
        self.watched.set(None);
        let panels = std::mem::take(&mut *self.panels.borrow_mut());
        drop(panels);
        self.bump();
    }
}

pub(crate) fn bridge_child_dock(
    editor: Editor,
    link: Rc<dyn DockHostLink>,
    placed: Memo<Option<crate::SubregionContent>>,
    state: ReadSignal<crate::ChildState>,
    docked_tab: Option<RenderFn<ChildDockTab, NodeId>>,
) {
    let toolkit = Toolkit::of(editor);
    let pushed = crate::live::changes(&toolkit.dock_changes());
    let docks = toolkit.child_docks();
    let holding = Rc::clone(&docks);
    let release = Callback::new(move |child: ChildId| {
        holding.borrow_mut().host(child, api::DockHold::Released);
    });
    // The child placed last: one no longer placed stays in the dock that hosts it.
    let child = create_signal(None::<ChildId>);
    create_effect(move || {
        let placed = state.with(|state| state.child);
        let before = child.get_untracked();
        if placed.is_some() && placed != before {
            // The tab shows another child now: the one before is let go.
            if let Some(before) = before {
                release.call(before);
            }
            child.set(placed);
        }
    });
    let withdrawn = Rc::clone(&link);
    // The dock has the child's place, where another it is to show would be placed: the child goes
    // and the place is back.
    create_effect_on_change(
        move || placed.get(),
        move |_, _| {
            if let Some(before) = child.get_untracked() {
                release.call(before);
                child.set(None);
                withdrawn.withdraw();
            }
        },
    );
    let bars = Rc::clone(&docks);
    let body = RenderFn::new(
        move |ChildBody {
                  shown,
                  of,
                  owner,
                  aside,
              }: ChildBody| {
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
                (Some(menu), Some(framed)) => framed.call(ChildDockTab {
                    menu,
                    body,
                    owner,
                    aside,
                }),
                (Some(menu), None) => {
                    dock_menu(menu);
                    body
                }
            }
        },
    );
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
}

/// The number a session declares a tab or bar by, and its id in the dock, which the rest of the
/// layout is saved in.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct SavedKey {
    key: u64,
    tab: u64,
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
        let keys = snapshot.keys().map(|(key, tab)| SavedKey {
            key: key.value(),
            tab: tab.value(),
        });
        Self {
            keys: keys.collect(),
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
