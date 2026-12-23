//! The program windows the host shows (`host.windows`), as the root hears each change: a window
//! child's placer hears its status worded from what its window says of itself
//! (`shown-child.window`), so the root tells it again as that changes.

use std::{cell::RefCell, rc::Rc};

use be_lib_geometry::{Pos2, pos2};
use be_lib_stable_hash::HashMap;
use be_lib_ui_types::{WindowEdge, WindowRequests};
use be_wasm_host_types::WindowState;
use be_wasm_root_api::host::guest as host;

#[derive(Default)]
struct Windows {
    /// Whether the root watches them yet.
    watching: bool,
    /// What each window says of itself, by its id, as the host last told.
    states: HashMap<u64, WindowState>,
    /// What each asked of the window that shows it since `take_asks`.
    asked: Vec<(u64, WindowAsk)>,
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

/// What a window that said `before` asks as it says `now`.
fn asks_between(before: &WindowState, now: &WindowState) -> impl Iterator<Item = WindowAsk> {
    let (grab, menu) = (now.grab_asked, now.menu_asked);
    let grab = grab.filter(|grab| before.grab_asked.map(|held| held.asked) != Some(grab.asked));
    let menu = menu.filter(|menu| before.menu_asked.map(|held| held.asked) != Some(menu.asked));
    let grab = grab.map(|grab| WindowAsk::Carry(grab.edge));
    let menu = menu.map(|menu| WindowAsk::Menu(pos2(menu.x, menu.y)));
    let hide = (now.minimized > before.minimized).then_some(WindowAsk::Hide);
    grab.into_iter().chain(menu).chain(hide)
}

thread_local! {
    static WINDOWS: RefCell<Windows> = RefCell::new(Windows::default());
}

/// What the window `window` says of itself, as the host last told: none while it tells nothing
/// of it. The first call starts watching them, waking the root (`wake`) as each change comes.
pub(super) fn state(window: u64, wake: &Rc<dyn Fn()>) -> Option<WindowState> {
    let start = WINDOWS.with_borrow_mut(|windows| !std::mem::replace(&mut windows.watching, true));
    if start {
        let wake = Rc::clone(wake);
        be_wasm_ops::guest::spawn(async move {
            let mut seen = 0;
            // A host that stopped answering stops the root too.
            while let Ok(told) = host::windows(seen).await {
                seen = told.generation;
                WINDOWS.with_borrow_mut(|windows| {
                    let states: HashMap<u64, WindowState> = told
                        .windows
                        .into_iter()
                        .map(|window| (window.id, window.state))
                        .collect();
                    // A window told of the first time asked what it did before: nothing now.
                    for (window, now) in &states {
                        if let Some(before) = windows.states.get(window) {
                            let asks = asks_between(before, now).map(|ask| (*window, ask));
                            windows.asked.extend(asks);
                        }
                    }
                    windows.states = states;
                });
                wake();
            }
        });
    }
    WINDOWS.with_borrow(|windows| windows.states.get(&window).cloned())
}

/// What the program window `window` asks of the window that shows it, as the host last told.
pub(crate) fn asks(window: u64) -> Option<WindowRequests> {
    WINDOWS.with_borrow(|windows| Some(windows.states.get(&window)?.asks.clone()))
}

/// What the program windows asked since the last call of the windows that show them.
pub(super) fn take_asks() -> Vec<(u64, WindowAsk)> {
    WINDOWS.with_borrow_mut(|windows| std::mem::take(&mut windows.asked))
}
