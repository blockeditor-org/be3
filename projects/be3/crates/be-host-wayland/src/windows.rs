use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use be_lib_window_system::event::FileDrag;
use beui::reactive::*;
use beui::{CursorIcon, CursorImage, ForwardedInput, Image, Input, Rect, Vec2};

use crate::render::WindowPicture;
use crate::state::{Grab, WindowId};

/// What a window was handed.
pub(crate) enum Delivered {
    /// Its input, with the window the host said the pointer is over.
    Input(ForwardedInput, Option<WindowId>),
    Files(Vec<FileDrag>),
}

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
    /// Whether something else than the compositor started its program, which is then never killed.
    pub foreign: bool,
    pub launch: Option<u64>,
    pub command: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Command {
    Configure(WindowId),
    Close(WindowId),
    End(WindowId),
    Launch(Launch),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    pub arguments: Vec<String>,
    pub working_dir: Option<String>,
    pub tag: Option<u64>,
}

/// What a window that is open shows and asks for.
#[derive(Default)]
struct Window {
    picture: Option<Rc<WindowPicture>>,
    painted: Rc<Cell<bool>>,
    /// Where the host shows it; `None` where it no longer does.
    placed: Option<Placed>,
    /// Whether the host has shown it (`suspended`).
    shown: bool,
    /// What it was delivered so far (`deliver`), while the host shows it.
    catch: beui::Catch,
    raised: u64,
    rung: u64,
    minimized: u64,
    menu: Option<(u64, Vec2)>,
    grab: Option<(u64, Grab)>,
}

/// Where the host shows a window (`Windows::place`): its size, in its own logical pixels, and
/// the transform from them to the host window's points, which moves it and may zoom or turn it
/// (a root's layer for it).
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
    windows: RefCell<HashMap<WindowId, Window>>,
    commands: RefCell<Vec<Command>>,
    input: RefCell<Vec<(WindowId, Delivered)>>,
    fullscreen_requests: RefCell<Vec<(WindowId, bool)>>,
    activate: Cell<Option<WindowId>>,
    focused: Cell<Option<WindowId>>,
    typing: Cell<Option<(WindowId, u64)>>,
    refocused: Cell<bool>,
    list: Signal<Vec<WindowInfo>>,
    revision: Signal<u64>,
    cursor: Signal<CursorIcon>,
    cursor_image: Signal<Option<CursorImage>>,
}

#[derive(Clone, Copy)]
pub struct Windows(Stored<Inner>);

impl Windows {
    pub fn new() -> Self {
        let list = create_signal(Vec::new());
        let cursor = create_signal(CursorIcon::Default);
        let cursor_image = create_signal(None);
        let revision = create_signal(0);
        Self(store(Inner {
            windows: RefCell::new(HashMap::new()),
            commands: RefCell::new(Vec::new()),
            input: RefCell::new(Vec::new()),
            fullscreen_requests: RefCell::new(Vec::new()),
            activate: Cell::new(None),
            focused: Cell::new(None),
            typing: Cell::new(None),
            refocused: Cell::new(false),
            list,
            revision,
            cursor,
            cursor_image,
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

    /// What `read` reads of `id`, while it is open.
    fn of<T>(&self, id: WindowId, read: impl FnOnce(&Window) -> T) -> Option<T> {
        self.0.value().windows.borrow().get(&id).map(read)
    }

    /// `id` asks for something, while it is open, which the host hears as a change.
    fn asked(&self, id: WindowId, ask: impl FnOnce(&mut Window)) {
        let inner = self.0.value();
        let asked = inner.windows.borrow_mut().get_mut(&id).map(ask);
        if asked.is_some() {
            self.changed();
        }
    }

    pub fn cursor(&self) -> ReadSignal<CursorIcon> {
        let inner = self.0.value();
        inner.cursor.read_only()
    }

    pub fn cursor_image(&self) -> ReadSignal<Option<CursorImage>> {
        let inner = self.0.value();
        inner.cursor_image.read_only()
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
        self.pressed(self.blocked_by(id).unwrap_or(id));
    }

    pub(crate) fn pressed(&self, id: WindowId) {
        self.asked(id, |window| window.raised += 1);
    }

    pub fn raised(&self, id: WindowId) -> u64 {
        self.of(id, |window| window.raised).unwrap_or_default()
    }

    pub(crate) fn ring(&self, id: WindowId) {
        self.asked(id, |window| window.rung += 1);
    }

    pub fn rung(&self, id: WindowId) -> u64 {
        self.of(id, |window| window.rung).unwrap_or_default()
    }

    pub(crate) fn ask_grab(&self, id: WindowId, grab: Grab) {
        self.asked(id, |window| {
            window.grab = Some((window.grab.map_or(0, |(asked, _)| asked) + 1, grab));
        });
    }

    /// The move or resize `id`'s program last asked for from a press it holds, and how many it
    /// asked for.
    pub fn grab(&self, id: WindowId) -> Option<(u64, Grab)> {
        self.of(id, |window| window.grab).flatten()
    }

    pub(crate) fn ask_menu(&self, id: WindowId, at: Vec2) {
        self.asked(id, |window| {
            window.menu = Some((window.menu.map_or(0, |(asked, _)| asked) + 1, at));
        });
    }

    pub fn menu(&self, id: WindowId) -> Option<(u64, Vec2)> {
        self.of(id, |window| window.menu).flatten()
    }

    pub(crate) fn minimize(&self, id: WindowId) {
        self.asked(id, |window| window.minimized += 1);
    }

    pub fn minimized(&self, id: WindowId) -> u64 {
        self.of(id, |window| window.minimized).unwrap_or_default()
    }

    /// Whether the host showed `id` and no longer does.
    pub fn suspended(&self, id: WindowId) -> bool {
        self.of(id, |window| window.shown && window.placed.is_none())
            .unwrap_or_default()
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

    /// Ends the program of `id`, which stopped responding, with whatever it had not saved. One that
    /// answered since goes on.
    pub fn end_program(&self, id: WindowId) {
        self.push(Command::End(id));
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
        inner.windows.borrow_mut().insert(id, Window::default());
    }

    /// The host has the platform's keyboard again, so what is copied outside it may have changed.
    pub fn refocused(&self) {
        self.0.value().refocused.set(true);
    }

    pub(crate) fn take_refocused(&self) -> bool {
        self.0.value().refocused.take()
    }

    pub(crate) fn set_typing(&self, typing: Option<(WindowId, u64)>) {
        if self.0.value().typing.replace(typing) != typing {
            self.changed();
        }
    }

    /// How many times programs asked for the on-screen keyboard, while `id` has the keyboard
    /// and a text field that takes what it types.
    pub fn typing(&self, id: WindowId) -> Option<u64> {
        let (typing, asks) = self.0.value().typing.get()?;
        (typing == id).then_some(asks)
    }

    pub(crate) fn forget(&self, id: WindowId) {
        let inner = self.0.value();
        inner.windows.borrow_mut().remove(&id);
        if inner.focused.get() == Some(id) {
            inner.focused.set(None);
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

    /// `id` drew `picture`, where the host shows it.
    pub(crate) fn draw(&self, id: WindowId, picture: Option<Rc<WindowPicture>>) {
        let inner = self.0.value();
        if let Some(window) = inner.windows.borrow_mut().get_mut(&id) {
            window.picture = picture;
        }
    }

    /// What `id` shows, its own surfaces and then its popups', where each is in the window,
    /// kept while it is placed (`place`). A new picture each time it draws anew.
    pub fn picture(&self, id: WindowId) -> Option<Rc<WindowPicture>> {
        self.of(id, |window| window.picture.clone()).flatten()
    }

    /// Shows `id` as `placed` says: configured to its size, and its popups kept on the screen
    /// as it shows there, zoomed or turned. `None` lets go of it, and of the keyboard and every
    /// pointer that presses on it or is over it, since the host's router tells a layer that went
    /// nothing: placed again, it has no focus until that router gives it one.
    pub fn place(&self, id: WindowId, placed: Option<Placed>) {
        if placed.is_none() && self.placed(id).is_some() {
            let now = Instant::now();
            let gone = [Input::PointersCancelled, Input::PointerLeft].map(|input| (input, now));
            self.deliver(id, gone, None);
        }
        let inner = self.0.value();
        {
            let mut windows = inner.windows.borrow_mut();
            let Some(window) = windows
                .get_mut(&id)
                .filter(|window| window.placed != placed)
            else {
                return;
            };
            window.placed = placed;
            window.shown = true;
            if placed.is_none() {
                window.picture = None;
                window.catch = beui::Catch::default();
            }
        }
        if placed.is_none() && self.focused() == Some(id) {
            self.focus(id, false);
        }
        self.push(Command::Configure(id));
    }

    /// Hands `id` what the host's router delivered to it: a focus it got or lost, then the rest
    /// of the input. `over` is another window the pointer is over while a press on `id` holds
    /// it, which a drag the program began enters.
    pub fn deliver(
        &self,
        id: WindowId,
        input: impl IntoIterator<Item = (Input, Instant)>,
        over: Option<WindowId>,
    ) {
        let inner = self.0.value();
        let caught = inner.windows.borrow_mut().get_mut(&id).map(|window| {
            let size = window
                .placed
                .map_or(Vec2::ZERO, |placed| placed.rect().size());
            window.catch.caught(input, beui::WindowId::MAIN, size)
        });
        let Some(mut input) = caught else {
            return;
        };
        input.events.retain(|event| match event {
            beui::Forwarded::Focus(focused) => {
                self.focus(id, *focused);
                false
            }
            _ => true,
        });
        if !input.events.is_empty() {
            let delivered = Delivered::Input(input, over);
            inner.input.borrow_mut().push((id, delivered));
        }
    }

    /// What files dragged from outside the host do over `id` after what it was delivered so far,
    /// those dropped together at once.
    pub fn drag_files(&self, id: WindowId, drags: Vec<FileDrag>) {
        let inner = self.0.value();
        inner.input.borrow_mut().push((id, Delivered::Files(drags)));
    }

    pub(crate) fn painted(&self, id: WindowId) -> Option<Rc<Cell<bool>>> {
        self.of(id, |window| window.painted.clone())
    }

    pub(crate) fn take_painted(&self) -> Vec<WindowId> {
        let inner = self.0.value();
        inner
            .windows
            .borrow()
            .iter()
            .filter(|(_, window)| window.painted.replace(false))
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

    pub fn rect(&self, id: WindowId) -> Option<Rect> {
        Some(self.placed(id)?.rect())
    }

    pub(crate) fn placed(&self, id: WindowId) -> Option<Placed> {
        self.of(id, |window| window.placed).flatten()
    }

    /// What each window was handed (`deliver`, `drag_files`), in order.
    pub(crate) fn take_input(&self) -> Vec<(WindowId, Delivered)> {
        let inner = self.0.value();
        std::mem::take(&mut *inner.input.borrow_mut())
    }

    pub(crate) fn focus(&self, id: WindowId, focused: bool) {
        let inner = self.0.value();
        if focused && let Some(dialog) = self.blocked_by(id) {
            self.raise(dialog);
        }
        let was = inner.focused.get();
        if focused {
            inner.focused.set(Some(id));
        } else if was == Some(id) {
            inner.focused.set(None);
        }
        if inner.focused.get() != was {
            self.changed();
        }
        self.push(Command::Configure(id));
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
