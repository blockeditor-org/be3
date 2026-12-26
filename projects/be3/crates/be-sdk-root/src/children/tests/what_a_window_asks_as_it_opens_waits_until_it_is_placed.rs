use std::cell::Cell;

use be_wasm_host_types::{WindowMenuAsk, WindowState};

use super::*;
use crate::children::windows::{WindowAsk, Windows};

fn window(minimized: u64, menu: Option<u64>) -> WindowState {
    WindowState {
        title: String::new(),
        icon: None,
        group: String::new(),
        raised: 0,
        rung: 0,
        minimized,
        fullscreen: false,
        unresponsive: false,
        notice: None,
        menu_asked: menu.map(|asked| WindowMenuAsk {
            asked,
            x: 4.0,
            y: 5.0,
        }),
        grab_asked: None,
        intrinsic: None,
        asks: Default::default(),
    }
}

#[test]
fn what_a_window_asks_as_it_opens_waits_until_it_is_placed() {
    let mut windows = Windows::default();
    let placed = Cell::new(vec![1]);
    let take = |windows: &mut Windows| {
        let shown = placed.take();
        let asked = windows.take(|window| shown.contains(&window));
        placed.set(shown);
        asked
    };
    windows.hear(vec![(1, window(3, Some(2)))]);
    assert_eq!(
        take(&mut windows),
        [],
        "what a window asked before the root watched them is old"
    );

    windows.hear(vec![
        (1, window(3, Some(3))),
        (2, window(1, None)),
        (3, window(1, None)),
    ]);
    let menu = WindowAsk::Menu(pos2(4.0, 5.0));
    assert_eq!(
        take(&mut windows),
        [(1, menu)],
        "the others are nowhere yet"
    );

    // The third goes before it was ever placed.
    windows.hear(vec![(1, window(3, Some(3))), (2, window(1, None))]);
    assert_eq!(take(&mut windows), []);
    placed.set(vec![1, 2]);
    assert_eq!(take(&mut windows), [(2, WindowAsk::Hide)]);
    assert_eq!(take(&mut windows), [], "each is told once");

    placed.set(vec![1]);
    windows.hear(vec![(1, window(3, Some(3))), (2, window(2, None))]);
    assert_eq!(
        take(&mut windows),
        [(2, WindowAsk::Hide)],
        "one placed before waits for nothing"
    );
}
