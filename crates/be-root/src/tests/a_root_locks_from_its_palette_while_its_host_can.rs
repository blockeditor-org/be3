use be_lib_ui_types::input::{ImeEvent, Input};
use be_lib_ui_types::{Key, Modifiers};
use be_wasm_root_api::LockState;

use super::*;
use crate::PALETTE_LAYER;

fn lock(available: bool) -> LockState {
    LockState {
        generation: 0,
        available,
        locked: false,
        checking: false,
        refused: None,
        user: "Ada Lovelace".to_owned(),
        power: Vec::new(),
        retry_at: None,
    }
}

/// Opens the palette, types `typed` into it and presses Enter on the first row it finds;
/// answers whether the root asked its host to lock within a few frames.
fn pick_asks_lock(root: &mut Root, time: &mut u64, typed: &str) -> bool {
    let opened = chord(
        Key::P,
        Modifiers {
            shift: true,
            ..Modifiers::CTRL
        },
    );
    let _ = until(root, time, opened, "the palette opens", |done| {
        layer_of(done, PALETTE_LAYER).is_some()
    });
    let events: Vec<be_lib_ui_types::input::Timed> =
        [ImeEvent::Enabled, ImeEvent::CommitText(typed.to_owned())]
            .into_iter()
            .map(|event| Input::Ime(event).into())
            .collect();
    hand(root, time, events);
    hand(root, time, chord(Key::Enter, Modifiers::NONE));
    let asked = (0..6).any(|_| {
        *time += 1;
        step(root, *time);
        root.take_lock_asked()
    });
    hand(root, time, chord(Key::Escape, Modifiers::NONE));
    asked
}

#[test]
fn a_root_locks_from_its_palette_while_its_host_can() {
    let mut root = embedding();
    let mut time = 1;
    step(&mut root, time);

    // A host that cannot lock offers no Lock among the palette's rows.
    root.show_lock(lock(false));
    hand(&mut root, &mut time, Vec::new());
    assert!(
        !pick_asks_lock(&mut root, &mut time, "Lock the screen"),
        "the palette offers no Lock while the host cannot lock"
    );

    // One that can is asked to by the palette's Lock, as by Super+L.
    root.show_lock(lock(true));
    hand(&mut root, &mut time, Vec::new());
    assert!(
        pick_asks_lock(&mut root, &mut time, "Lock the screen"),
        "the palette's Lock asks the host to lock the session"
    );
}
