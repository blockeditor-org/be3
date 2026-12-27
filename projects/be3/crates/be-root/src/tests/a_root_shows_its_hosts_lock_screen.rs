use be_lib_geometry::{Rect, pos2};
use be_lib_ui_types::input::{ImeEvent, Input};
use be_lib_ui_types::{ImeArea, Key, Modifiers};
use be_wasm_host_types::Notice;
use be_wasm_root_api::{ImeShown, LockState, PowerAction};

use super::*;
use crate::{DIALOG_LAYER, LOCK_LAYER, LOCK_SURFACE, TOAST_LAYER};

fn locked(refused: Option<&str>, retry_at: Option<u64>) -> LockState {
    LockState {
        generation: 0,
        available: true,
        locked: true,
        checking: false,
        refused: refused.map(str::to_owned),
        user: "Ada Lovelace".to_owned(),
        power: vec![PowerAction::Suspend, PowerAction::PowerOff],
        retry_at,
    }
}

/// Types `text` through the input method and presses Enter, and answers the password the root
/// hands its host for it.
fn unlocks_with(root: &mut Root, time: &mut u64, text: &str) -> Password {
    let mut events: Vec<be_lib_ui_types::input::Timed> =
        [ImeEvent::Enabled, ImeEvent::CommitText(text.to_owned())]
            .into_iter()
            .map(|event| Input::Ime(event).into())
            .collect();
    events.extend(chord(Key::Enter, Modifiers::NONE));
    hand(root, time, events);
    root.take_unlock()
        .expect("the password is handed to the host")
}

/// Where the field a frame's input method edits is.
fn field(done: &FrameDone) -> Option<Rect> {
    match &done.main().ime {
        ImeShown::At(area) => Some(
            ImeArea::decode(area)
                .expect("the input method's area reads back")
                .rect,
        ),
        _ => None,
    }
}

/// The lock screen over everything while the session is locked: it takes the focus and every
/// press from what lies under it, hides the toasts, and hands its host each password as typed,
/// once. Unlocked, what was under it is as it was, the focus where it was too.
#[test]
fn a_root_shows_its_hosts_lock_screen() {
    let mut root = embedding();
    step(&mut root, 0);
    let mut time = NO_SESSION;
    assert!(
        !step(&mut root, time).locked,
        "a frame without the lock screen is not marked locked"
    );

    // The agents' field has the focus, and a notice shows, when the session locks.
    let _ = menu(&mut root, &mut time, Entry::Agents);
    let in_dialog = (0..6)
        .find_map(|_| {
            hand(&mut root, &mut time, chord(Key::Tab, Modifiers::NONE));
            time += 1;
            field(&step(&mut root, time))
        })
        .expect("Tab reaches the dialog's field");
    root.show_notices(vec![Notice {
        id: 1,
        message: "Only the owner can rename this folder.".to_owned(),
        failure: true,
        report: None,
        link: None,
    }]);
    let _ = until(
        &mut root,
        &mut time,
        Vec::new(),
        "the notice shows",
        |done| layer_of(done, TOAST_LAYER).is_some(),
    );

    // The host locks the session, which shows the lock screen over everything, its field
    // taking the input method.
    root.show_lock(locked(None, None));
    let locked_frame = until(
        &mut root,
        &mut time,
        Vec::new(),
        "the lock screen shows, its password field taking the input method",
        |done| {
            layer_of(done, LOCK_LAYER).is_some()
                && field(done).is_some_and(|field| field != in_dialog)
        },
    );
    assert_eq!(
        shown(&locked_frame).last(),
        Some(&LOCK_LAYER),
        "over everything"
    );
    assert!(
        locked_frame.locked,
        "a frame that drew the lock screen says so, which the host waits for"
    );
    assert!(
        layer_of(&locked_frame, TOAST_LAYER).is_none(),
        "no toast shows over the lock screen"
    );
    let lock = layer_of(&locked_frame, LOCK_LAYER).expect("the lock screen shows");
    assert!(
        lock.input.captures && lock.input.focuses,
        "the lock screen takes every press and the focus"
    );
    let layers = LayerList::decode(
        locked_frame
            .layers
            .as_deref()
            .expect("the root host fills in the layers"),
    )
    .expect("the frame is a layer list");
    let (width, height) = WINDOW;
    for at in [
        in_dialog.center(),
        pos2(1.0, 1.0),
        pos2(width - 1.0, height - 1.0),
    ] {
        assert_eq!(
            layers.windows[0]
                .layers
                .iter()
                .rev()
                .find(|layer| layer.shown && layer.takes(at))
                .map(|layer| layer.id),
            Some(LOCK_LAYER),
            "a press at {at:?} lands on the lock screen"
        );
    }

    // What is typed is handed to the host as typed.
    assert_eq!(
        unlocks_with(&mut root, &mut time, "hunter2").as_str(),
        Some("hunter2")
    );

    // The host refuses it and makes the person wait, which the lock screen counts down.
    root.show_lock(locked(
        Some("That password is not right."),
        Some(time + 5_000_000_000),
    ));
    beui_paint_snapshot::assert_painting(
        "a_root_shows_its_hosts_lock_screen",
        painting_of(&mut root, &mut time, LOCK_SURFACE),
    );

    // The wait over, the right one unlocks it: the lock screen goes, the toast shows again and
    // the focus is back in the dialog's field.
    root.show_lock(locked(Some("That password is not right."), None));
    assert_eq!(
        unlocks_with(&mut root, &mut time, "correct").as_str(),
        Some("correct"),
        "the field was cleared as the first was handed over"
    );
    root.show_lock(LockState {
        locked: false,
        ..locked(None, None)
    });
    let unlocked = until(
        &mut root,
        &mut time,
        Vec::new(),
        "once unlocked, the lock screen goes and the dialog's field has the focus back",
        |done| layer_of(done, LOCK_LAYER).is_none() && field(done) == Some(in_dialog),
    );
    assert!(
        layer_of(&unlocked, DIALOG_LAYER).is_some() && layer_of(&unlocked, TOAST_LAYER).is_some(),
        "the dialog and the notice show again"
    );
}
