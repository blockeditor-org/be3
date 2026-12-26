//! The program windows the host shows (`host.windows`), as the root hears each change: a window
//! child's placer hears its status worded from what its window says of itself
//! (`shown-child.window`), so the root tells it again as that changes.

use std::{cell::RefCell, rc::Rc};

use be_lib_geometry::{Pos2, pos2};
use be_lib_stable_hash::{HashMap, HashSet};
use be_lib_ui_types::{WindowEdge, WindowRequests};
use be_wasm_host_types::WindowState;
use be_wasm_root_api::host::guest as host;

use crate::changes::changed;

#[derive(Default)]
pub(super) struct Windows {
    /// Whether the root watches them yet.
    watching: bool,
    /// Whether the host answered yet.
    heard: bool,
    /// What each window says of itself, by its id, as the host last told.
    states: HashMap<u64, WindowState>,
    /// What each asked of the window that shows it since `take_asks`.
    asked: Vec<(u64, WindowAsk)>,
    /// Those that opened and were placed nowhere yet: what one asks waits until it is.
    unplaced: HashSet<u64>,
}

impl Windows {
    /// Takes what the host told of its windows. What one asked before the first answer it asked of
    /// a root before this one: nothing now.
    pub(super) fn hear(&mut self, told: Vec<(u64, WindowState)>) {
        let states: HashMap<u64, WindowState> = told.into_iter().collect();
        if std::mem::replace(&mut self.heard, true) {
            for (window, now) in &states {
                let before = self.states.get(window);
                if before.is_none() {
                    self.unplaced.insert(*window);
                }
                let asks = asks_between(before, now).map(|ask| (*window, ask));
                self.asked.extend(asks);
            }
        }
        self.states = states;
        self.unplaced
            .retain(|window| self.states.contains_key(window));
    }

    /// What the windows asked since the last call, but for one that opened and `placed` says is
    /// placed nowhere yet, whose asks wait.
    pub(super) fn take(&mut self, placed: impl Fn(u64) -> bool) -> Vec<(u64, WindowAsk)> {
        self.unplaced.retain(|window| !placed(*window));
        let asked = std::mem::take(&mut self.asked).into_iter();
        let asked = asked.filter(|(window, _)| self.states.contains_key(window));
        let (waiting, asked) = asked.partition(|(window, _)| self.unplaced.contains(window));
        self.asked = waiting;
        asked
    }
}

/// What a program window asks of the dock window that shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowAsk {
    /// To be moved, or resized by an edge or corner, by the press it holds.
    Carry(Option<WindowEdge>),
    /// For its tab's menu, at a point: as the program asks, of its own.
    Menu(Pos2),
    /// To be minimized.
    Hide,
}

/// What a window that said `before`, none as it opens, asks as it says `now`.
fn asks_between(
    before: Option<&WindowState>,
    now: &WindowState,
) -> impl Iterator<Item = WindowAsk> {
    let grabbed = before.and_then(|before| Some(before.grab_asked?.asked));
    let opened = before.and_then(|before| Some(before.menu_asked?.asked));
    let grab = now.grab_asked.filter(|grab| grabbed != Some(grab.asked));
    let menu = now.menu_asked.filter(|menu| opened != Some(menu.asked));
    let grab = grab.map(|grab| WindowAsk::Carry(grab.edge));
    let menu = menu.map(|menu| WindowAsk::Menu(pos2(menu.x, menu.y)));
    let minimized = before.map_or(0, |before| before.minimized);
    let hide = (now.minimized > minimized).then_some(WindowAsk::Hide);
    grab.into_iter().chain(menu).chain(hide)
}

thread_local! {
    static WINDOWS: RefCell<Windows> = RefCell::new(Windows::default());
}

/// Starts watching them, once, waking the root (`wake`) as each change comes.
pub(super) fn watch(wake: &Rc<dyn Fn()>) {
    let start = WINDOWS.with_borrow_mut(|windows| !std::mem::replace(&mut windows.watching, true));
    if start {
        let wake = Rc::clone(wake);
        be_wasm_ops::guest::spawn(async move {
            let mut seen = 0;
            // A host that stopped answering stops the root too.
            while let Ok(told) = host::windows(seen).await {
                seen = told.generation;
                let told = told.windows.into_iter();
                let told = told.map(|window| (window.id, window.state)).collect();
                WINDOWS.with_borrow_mut(|windows| windows.hear(told));
                changed();
                wake();
            }
        });
    }
}

/// What the window `window` says of itself, as the host last told: none while it tells nothing
/// of it.
pub(super) fn state(window: u64) -> Option<WindowState> {
    WINDOWS.with_borrow(|windows| windows.states.get(&window).cloned())
}

/// What the program window `window` asks of the window that shows it, as the host last told.
pub(crate) fn asks(window: u64) -> Option<WindowRequests> {
    WINDOWS.with_borrow(|windows| Some(windows.states.get(&window)?.asks.clone()))
}

/// What the program windows asked since the last call of the windows that show them
/// (`Windows::take`).
pub(super) fn take_asks(placed: impl Fn(u64) -> bool) -> Vec<(u64, WindowAsk)> {
    WINDOWS.with_borrow_mut(|windows| windows.take(placed))
}
