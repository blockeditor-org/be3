use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use beui::reactive::*;
use beui::{CursorIcon, CursorImage, ForwardedInput, Image, NodeId, Rect, Vec2, native::Drawing};

use crate::render::WindowPicture;
use crate::state::{Grab, WindowId};

#[derive(Clone, Debug, PartialEq)]
pub struct WindowInfo {
    pub id: WindowId,
    pub title: String,
    pub program_id: String,
    pub parent: Option<WindowId>,
    pub modal: bool,
    /// The size the window last picked itself, else the size it shows at; zero while that is a
    /// placeholder commit (`state.rs`, `PLACEHOLDER_SIDE`).
    pub size: Vec2,
    pub drawn: Vec2,
    pub min_size: Vec2,
    pub max_size: Vec2,
    /// The program asked to be maximized (xdg `set_maximized`, X11 `_NET_WM_STATE_MAXIMIZED_*`).
    pub maximized: bool,
    pub fullscreen: Option<Rect>,
    pub responding: bool,
    pub icon: Option<Image>,
    pub inhibits_shortcuts: bool,
    pub pointer: Option<crate::pointer::HeldPointer>,
    pub launch: Option<u64>,
    pub command: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Command {
    Configure(WindowId),
    Close(WindowId),
    RestoreShortcuts(WindowId),
    Launch(Launch),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    pub arguments: Vec<String>,
    pub working_dir: Option<String>,
    pub tag: Option<u64>,
}

#[derive(Clone, PartialEq)]
pub struct Popups {
    pub rect: Rect,
    pub areas: Vec<Rect>,
    pub drawing: Drawing,
}

/// What a window's surfaces drew last (`Compositor::drawing`): its view's drawing, its popups',
/// and the whole of it for a host that composites it itself (`Windows::picture`).
#[derive(Default)]
pub(crate) struct Drawn {
    pub(crate) drawing: Option<Drawing>,
    pub(crate) popups: Option<Popups>,
    pub(crate) picture: Option<Rc<WindowPicture>>,
}

#[derive(Clone)]
pub struct WindowSignals {
    pub drawing: Signal<Option<Drawing>>,
    pub popups: Signal<Option<Popups>>,
    pub focused: Signal<bool>,
    pub(crate) asks: Signal<u64>,
    pub(crate) grabs: Signal<(u64, Option<Grab>)>,
    pub(crate) typing: Signal<Option<u32>>,
    pub(crate) answered: Rc<Cell<u64>>,
    pub(crate) painted: Rc<Cell<bool>>,
    pub(crate) picture: Rc<RefCell<Option<Rc<WindowPicture>>>>,
    pub(crate) owner: Rc<Scope>,
}

#[derive(Clone, Default, PartialEq)]
struct View {
    rect: Option<Rect>,
    /// From its own logical pixels to the host window's points, where a host that composites
    /// it itself shows it zoomed or turned (`place`); else it shows upright at `rect`.
    to_host: Option<be_lib_layers::Affine>,
    catchers: Vec<NodeId>,
    popups: Vec<NodeId>,
    mounts: u32,
    /// Placed by a host that composites it itself (`place`), with no view: it keeps a picture
    /// of the whole window (`picture`).
    composited: bool,
}

/// Where a host that composites a window itself shows it (`Windows::place`): its size, in its
/// own logical pixels, and the transform from them to the host window's points, which moves it
/// and may zoom or turn it (a root's layer for it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub size: Vec2,
    pub to_host: be_lib_layers::Affine,
}

impl Placed {
    /// Shown upright and unscaled at `rect`.
    pub fn upright(rect: Rect) -> Self {
        Self {
            size: rect.size(),
            to_host: be_lib_layers::Affine::from_axes(
                beui::vec2(1.0, 0.0),
                beui::vec2(0.0, 1.0),
                rect.min,
            ),
        }
    }

    /// Where its corner shows, at its size: the rect it is configured to and takes input in, in
    /// its own pixels from that corner.
    fn rect(&self) -> Rect {
        Rect::from_min_size(self.to_host.apply(beui::Pos2::ZERO), self.size)
    }
}

struct Inner {
    windows: RefCell<HashMap<WindowId, WindowSignals>>,
    scope: ScopeContext,
    views: RefCell<HashMap<WindowId, View>>,
    commands: RefCell<Vec<Command>>,
    input: RefCell<Vec<(WindowId, ForwardedInput, Option<WindowId>)>>,
    fullscreen_requests: RefCell<Vec<(WindowId, bool)>>,
    activate: Cell<Option<WindowId>>,
    focused: Cell<Option<WindowId>>,
    handover: Cell<Option<WindowId>>,
    raised: RefCell<HashMap<WindowId, u64>>,
    rung: RefCell<HashMap<WindowId, u64>>,
    menus: RefCell<HashMap<WindowId, (u64, Vec2)>>,
    minimized: RefCell<HashMap<WindowId, u64>>,
    placed: RefCell<Vec<WindowId>>,
    list: Signal<Vec<WindowInfo>>,
    revision: Signal<u64>,
    cursor: Signal<CursorIcon>,
    cursor_image: Signal<Option<CursorImage>>,
    idle: Signal<bool>,
}

#[derive(Clone, Copy)]
pub struct Windows(Stored<Inner>);

impl Windows {
    pub fn new() -> Self {
        let list = create_signal(Vec::new());
        let cursor = create_signal(CursorIcon::Default);
        let cursor_image = create_signal(None);
        let idle = create_signal(false);
        let revision = create_signal(0);
        Self(store(Inner {
            windows: RefCell::new(HashMap::new()),
            scope: owner_scope().expect("windows are made inside a scope"),
            views: RefCell::new(HashMap::new()),
            commands: RefCell::new(Vec::new()),
            input: RefCell::new(Vec::new()),
            fullscreen_requests: RefCell::new(Vec::new()),
            activate: Cell::new(None),
            focused: Cell::new(None),
            handover: Cell::new(None),
            raised: RefCell::new(HashMap::new()),
            rung: RefCell::new(HashMap::new()),
            menus: RefCell::new(HashMap::new()),
            minimized: RefCell::new(HashMap::new()),
            placed: RefCell::new(Vec::new()),
            list,
            revision,
            cursor,
            cursor_image,
            idle,
        }))
    }

    pub fn list(&self) -> ReadSignal<Vec<WindowInfo>> {
        let inner = self.0.value();
        inner.list.read_only()
    }

    pub fn revision(&self) -> u64 {
        let inner = self.0.value();
        inner.revision.get_untracked()
    }

    pub fn changes(&self) -> ReadSignal<u64> {
        let inner = self.0.value();
        inner.revision.read_only()
    }

    fn changed(&self) {
        let inner = self.0.value();
        inner.revision.update(|revision| *revision += 1);
    }

    pub fn signals(&self, id: WindowId) -> Option<WindowSignals> {
        let inner = self.0.value();
        inner.windows.borrow().get(&id).cloned()
    }

    pub fn cursor(&self) -> ReadSignal<CursorIcon> {
        let inner = self.0.value();
        inner.cursor.read_only()
    }

    pub fn cursor_image(&self) -> ReadSignal<Option<CursorImage>> {
        let inner = self.0.value();
        inner.cursor_image.read_only()
    }

    pub fn idle(&self) -> ReadSignal<bool> {
        let inner = self.0.value();
        inner.idle.read_only()
    }

    pub(crate) fn set_idle(&self, idle: bool) {
        let inner = self.0.value();
        inner.idle.set(idle);
    }

    pub fn request_fullscreen(&self, id: WindowId, fullscreen: bool) {
        let inner = self.0.value();
        inner
            .fullscreen_requests
            .borrow_mut()
            .push((id, fullscreen));
    }

    pub(crate) fn take_fullscreen_requests(&self) -> Vec<(WindowId, bool)> {
        let inner = self.0.value();
        std::mem::take(&mut *inner.fullscreen_requests.borrow_mut())
    }

    pub fn activate(&self, id: WindowId) {
        let inner = self.0.value();
        inner.activate.set(Some(id));
    }

    pub(crate) fn take_activation(&self) -> Option<WindowId> {
        let inner = self.0.value();
        inner.activate.take()
    }

    pub(crate) fn raise(&self, id: WindowId) {
        let inner = self.0.value();
        let id = self.blocked_by(id).unwrap_or(id);
        let Some(signals) = self.signals(id) else {
            return;
        };
        signals.asks.update(|asks| *asks += 1);
        *inner.raised.borrow_mut().entry(id).or_default() += 1;
        self.changed();
    }

    pub(crate) fn pressed(&self, id: WindowId) {
        if self.signals(id).is_none() {
            return;
        }
        let inner = self.0.value();
        *inner.raised.borrow_mut().entry(id).or_default() += 1;
        self.changed();
    }

    pub fn raised(&self, id: WindowId) -> u64 {
        let inner = self.0.value();
        inner.raised.borrow().get(&id).copied().unwrap_or_default()
    }

    pub(crate) fn ring(&self, id: WindowId) {
        let inner = self.0.value();
        *inner.rung.borrow_mut().entry(id).or_default() += 1;
        self.changed();
    }

    pub fn rung(&self, id: WindowId) -> u64 {
        let inner = self.0.value();
        inner.rung.borrow().get(&id).copied().unwrap_or_default()
    }

    pub(crate) fn grab(&self, id: WindowId, grab: Grab) {
        if let Some(signals) = self.signals(id) {
            signals
                .grabs
                .update(|(asked, held)| (*asked, *held) = (*asked + 1, Some(grab)));
        }
    }

    pub(crate) fn ask_menu(&self, id: WindowId, at: Vec2) {
        let inner = self.0.value();
        let mut menus = inner.menus.borrow_mut();
        let asked = menus.get(&id).map_or(0, |(asked, _)| *asked) + 1;
        menus.insert(id, (asked, at));
        self.changed();
    }

    pub fn menu(&self, id: WindowId) -> Option<(u64, Vec2)> {
        let inner = self.0.value();
        inner.menus.borrow().get(&id).copied()
    }

    pub(crate) fn minimize(&self, id: WindowId) {
        if self.signals(id).is_none() {
            return;
        }
        let inner = self.0.value();
        *inner.minimized.borrow_mut().entry(id).or_default() += 1;
        self.changed();
    }

    pub fn minimized(&self, id: WindowId) -> u64 {
        let inner = self.0.value();
        inner
            .minimized
            .borrow()
            .get(&id)
            .copied()
            .unwrap_or_default()
    }

    pub fn suspended(&self, id: WindowId) -> bool {
        let inner = self.0.value();
        inner.placed.borrow().contains(&id) && !inner.views.borrow().contains_key(&id)
    }

    pub fn blocked_by(&self, id: WindowId) -> Option<WindowId> {
        let inner = self.0.value();
        inner
            .list
            .with_untracked(|list| crate::dialog::modal_dialog(list, id))
    }

    pub fn close(&self, id: WindowId) {
        self.push(Command::Close(id));
    }

    pub fn restore_shortcuts(&self) {
        if let Some(id) = self.focused() {
            self.push(Command::RestoreShortcuts(id));
        }
    }

    pub fn run(&self, launch: Launch) {
        self.push(Command::Launch(launch));
    }

    pub(crate) fn set_cursor(&self, cursor: CursorIcon, image: Option<CursorImage>) {
        let inner = self.0.value();
        inner.cursor.set(cursor);
        inner.cursor_image.set(image);
    }

    pub(crate) fn open(&self, id: WindowId) {
        let inner = self.0.value();
        let Some(owner) = inner.scope.child() else {
            return;
        };
        let owner = Rc::new(owner);
        let signals = owner.run(|| WindowSignals {
            drawing: create_signal(None),
            popups: create_signal(None),
            focused: create_signal(false),
            asks: create_signal(1),
            grabs: create_signal((0, None)),
            typing: create_signal(None),
            answered: Rc::new(Cell::new(0)),
            painted: Rc::new(Cell::new(false)),
            picture: Rc::default(),
            owner: owner.clone(),
        });
        inner.windows.borrow_mut().insert(id, signals);
    }

    pub(crate) fn set_typing(&self, typing: Option<(WindowId, u64)>) {
        let inner = self.0.value();
        for (id, signals) in inner.windows.borrow().iter() {
            let asks = typing
                .filter(|(window, _)| window == id)
                .map(|(_, asks)| asks as u32);
            signals.typing.set(asks);
        }
    }

    pub(crate) fn forget(&self, id: WindowId) {
        let inner = self.0.value();
        inner.windows.borrow_mut().remove(&id);
        inner.views.borrow_mut().remove(&id);
        inner.raised.borrow_mut().remove(&id);
        inner.rung.borrow_mut().remove(&id);
        inner.menus.borrow_mut().remove(&id);
        inner.minimized.borrow_mut().remove(&id);
        inner.placed.borrow_mut().retain(|held| *held != id);
        if inner.focused.get() == Some(id) {
            inner.focused.set(None);
        }
        if inner.handover.get() == Some(id) {
            inner.handover.set(None);
        }
    }

    /// Lists `list` as the windows the compositor has, for a test of what reads them with no
    /// program running.
    pub fn list_for_testing(&self, list: Vec<WindowInfo>) {
        self.set_list(list);
    }

    pub(crate) fn set_list(&self, list: Vec<WindowInfo>) {
        let inner = self.0.value();
        if inner.list.get_untracked() != list {
            self.changed();
            inner.list.set(list);
        }
    }

    pub(crate) fn listed_drawn(&self, id: WindowId) -> Option<Vec2> {
        let inner = self.0.value();
        inner.list.with_untracked(|list| {
            list.iter()
                .find(|info| info.id == id)
                .map(|info| info.drawn)
        })
    }

    pub(crate) fn draw(&self, id: WindowId, drawn: Drawn) {
        if let Some(signals) = self.signals(id) {
            signals.drawing.set(drawn.drawing);
            signals.popups.set(drawn.popups);
            *signals.picture.borrow_mut() = drawn.picture;
        }
    }

    /// What `id` shows, its own surfaces and then its popups', where each is in the window: what
    /// a host that composites the window itself draws, as its `WindowView` draws it, kept while
    /// it is placed so (`place`). A new picture each time it draws anew.
    pub fn picture(&self, id: WindowId) -> Option<Rc<WindowPicture>> {
        self.signals(id)?.picture.borrow().clone()
    }

    /// Shows `id` as `placed` says, as a host that composites it itself places it, with no
    /// `WindowView`: configured to its size as a view laid out there would be, and its popups
    /// kept on the screen as it shows there, zoomed or turned. `None` lets go of it, as a view's
    /// going does. A window is placed this way or by its views, never both: the mount this
    /// places is its own.
    pub fn place(&self, id: WindowId, placed: Option<Placed>) {
        let composited = {
            let inner = self.0.value();
            let views = inner.views.borrow();
            let view = views.get(&id);
            debug_assert!(
                view.is_none_or(|view| view.composited || view.mounts == 0),
                "a window placed without a view has no view placing it"
            );
            view.is_some_and(|view| view.composited)
        };
        match (placed, composited) {
            (Some(at), composited) => {
                if !composited {
                    self.mounted(id);
                    let inner = self.0.value();
                    inner.views.borrow_mut().entry(id).or_default().composited = true;
                }
                self.placed_as(id, at.rect(), Some(at.to_host));
            }
            // Let go of, it lets go of the keyboard too, as a view going does
            // (`unmounted_focused`): the host's router tells a layer that went nothing. Placed
            // again, it starts with no focus, until that router gives it one.
            (None, true) => {
                if self.focused() == Some(id) {
                    self.focus(id, false);
                }
                self.unplaced(id, [None, None]);
                if let Some(signals) = self.signals(id) {
                    signals.picture.borrow_mut().take();
                }
            }
            (None, false) => {}
        }
    }

    /// Hands `id`, placed by a host that composites it itself (`place`), what that host's
    /// router delivered to it, as its view's catcher hands it what it catches: a focus it got
    /// or lost, then the rest of the input.
    /// `over` is another window it places the pointer is over while a press on `id` holds it,
    /// the input's positions in its pixels: a drag the program began enters it.
    pub fn deliver(&self, id: WindowId, mut input: ForwardedInput, over: Option<WindowId>) {
        input.events.retain(|event| match event {
            beui::Forwarded::Focus(focused) => {
                self.focus(id, *focused);
                false
            }
            _ => true,
        });
        if !input.events.is_empty() {
            let inner = self.0.value();
            inner.input.borrow_mut().push((id, input, over));
        }
    }

    /// Whether a host that composites `id` itself placed it (`place`).
    pub(crate) fn composited(&self, id: WindowId) -> bool {
        let inner = self.0.value();
        inner
            .views
            .borrow()
            .get(&id)
            .is_some_and(|view| view.composited)
    }

    pub(crate) fn take_painted(&self) -> Vec<WindowId> {
        let inner = self.0.value();
        inner
            .windows
            .borrow()
            .iter()
            .filter(|(_, signals)| signals.painted.replace(false))
            .map(|(id, _)| *id)
            .collect()
    }

    pub(crate) fn push(&self, command: Command) {
        let inner = self.0.value();
        inner.commands.borrow_mut().push(command);
    }

    pub(crate) fn take_commands(&self) -> Vec<Command> {
        let inner = self.0.value();
        std::mem::take(&mut *inner.commands.borrow_mut())
    }

    pub(crate) fn placed(&self, id: WindowId, rect: Rect) {
        self.placed_as(id, rect, None);
    }

    fn placed_as(&self, id: WindowId, rect: Rect, to_host: Option<be_lib_layers::Affine>) {
        let inner = self.0.value();
        let mut views = inner.views.borrow_mut();
        let view = views.entry(id).or_default();
        let changed = view.rect != Some(rect) || view.to_host != to_host;
        view.rect = Some(rect);
        view.to_host = to_host;
        drop(views);
        let mut placed = inner.placed.borrow_mut();
        if !placed.contains(&id) {
            placed.push(id);
        }
        drop(placed);
        if changed {
            self.push(Command::Configure(id));
        }
    }

    pub(crate) fn mounted(&self, id: WindowId) {
        let inner = self.0.value();
        inner.views.borrow_mut().entry(id).or_default().mounts += 1;
    }

    pub(crate) fn caught_by(&self, id: WindowId, catcher: NodeId) {
        let inner = self.0.value();
        let mut views = inner.views.borrow_mut();
        let catchers = &mut views.entry(id).or_default().catchers;
        if !catchers.contains(&catcher) {
            catchers.push(catcher);
        }
    }

    pub(crate) fn popups_caught_by(&self, id: WindowId, catcher: NodeId) {
        let inner = self.0.value();
        let mut views = inner.views.borrow_mut();
        let popups = &mut views.entry(id).or_default().popups;
        if !popups.contains(&catcher) {
            popups.push(catcher);
        }
    }

    pub(crate) fn caught_at(&self, catcher: NodeId) -> Option<(WindowId, Rect)> {
        let inner = self.0.value();
        inner
            .views
            .borrow()
            .iter()
            .find(|(_, view)| view.catchers.contains(&catcher) || view.popups.contains(&catcher))
            .and_then(|(id, view)| Some((*id, view.rect?)))
    }

    pub(crate) fn unplaced(&self, id: WindowId, nodes: [Option<NodeId>; 2]) {
        let inner = self.0.value();
        let mut views = inner.views.borrow_mut();
        let Some(view) = views.get_mut(&id) else {
            return;
        };
        view.mounts = view.mounts.saturating_sub(1);
        view.catchers.retain(|node| !nodes.contains(&Some(*node)));
        view.popups.retain(|node| !nodes.contains(&Some(*node)));
        if view.mounts == 0 {
            views.remove(&id);
            drop(views);
            self.push(Command::Configure(id));
        }
    }

    pub fn rect(&self, id: WindowId) -> Option<Rect> {
        let inner = self.0.value();
        inner.views.borrow().get(&id).and_then(|view| view.rect)
    }

    /// From `id`'s own logical pixels to the host window's points, where it is placed: zoomed or
    /// turned as its host shows it (`place`), else moved to its rect.
    pub(crate) fn to_host(&self, id: WindowId) -> Option<be_lib_layers::Affine> {
        let inner = self.0.value();
        let views = inner.views.borrow();
        let view = views.get(&id)?;
        view.to_host.or_else(|| {
            view.rect.map(|rect| {
                be_lib_layers::Affine::from_axes(
                    beui::vec2(1.0, 0.0),
                    beui::vec2(0.0, 1.0),
                    rect.min,
                )
            })
        })
    }

    pub(crate) fn forward(&self, id: WindowId, input: ForwardedInput) {
        let inner = self.0.value();
        inner.input.borrow_mut().push((id, input, None));
    }

    /// What was forwarded to each window, with the window a host that composites them itself
    /// said the pointer is over (`deliver`).
    pub(crate) fn take_input(&self) -> Vec<(WindowId, ForwardedInput, Option<WindowId>)> {
        let inner = self.0.value();
        std::mem::take(&mut *inner.input.borrow_mut())
    }

    pub(crate) fn focus(&self, id: WindowId, focused: bool) {
        let inner = self.0.value();
        if focused && let Some(dialog) = self.blocked_by(id) {
            self.raise(dialog);
        }
        if let Some(signals) = self.signals(id) {
            signals.focused.set(focused);
        }
        let was = inner.focused.get();
        if focused {
            if let Some(left) = inner.handover.take().filter(|left| *left != id)
                && let Some(signals) = self.signals(left)
            {
                signals.answered.set(signals.asks.get_untracked());
            }
            inner.focused.set(Some(id));
        } else if was == Some(id) {
            inner.focused.set(None);
        }
        if inner.focused.get() != was {
            self.changed();
        }
        self.push(Command::Configure(id));
    }

    pub(crate) fn unmounted_focused(&self, id: WindowId) {
        self.focus(id, false);
        let Some(signals) = self.signals(id) else {
            return;
        };
        let inner = self.0.value();
        inner.handover.set(Some(id));
        signals.asks.update(|asks| *asks += 1);
    }

    pub fn focused(&self) -> Option<WindowId> {
        let inner = self.0.value();
        inner.focused.get()
    }
}

impl Default for Windows {
    fn default() -> Self {
        Self::new()
    }
}
