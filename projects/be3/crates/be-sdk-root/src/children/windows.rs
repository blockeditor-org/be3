//! The program windows the host shows (`host.windows`), as the root hears each change: a window
//! child's placer hears its status worded from what its window says of itself
//! (`shown-child.window`), so the root tells it again as that changes.

use std::{cell::RefCell, rc::Rc};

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
    /// The last ask of each to be moved or resized that was acted on (`take_grabs`).
    grabbed: HashMap<u64, u64>,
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
                    windows.states = told
                        .windows
                        .into_iter()
                        .map(|window| (window.id, window.state))
                        .collect();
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

/// The program windows that asked since the last call to be moved, or resized by an edge or
/// corner, by the press they hold.
pub(super) fn take_grabs() -> Vec<(u64, Option<WindowEdge>)> {
    WINDOWS.with_borrow_mut(|windows| {
        let Windows {
            states, grabbed, ..
        } = windows;
        grabbed.retain(|window, _| states.contains_key(window));
        let mut grabs = Vec::new();
        for (window, state) in states {
            if let Some(ask) = state.grab_asked
                && grabbed.insert(*window, ask.asked) != Some(ask.asked)
            {
                grabs.push((*window, ask.edge));
            }
        }
        grabs
    })
}
