use be_lib_geometry::{Pos2, pos2};
use be_lib_ui_types::input::{ImeEvent, Input, Timed};
use be_lib_ui_types::{Key, Modifiers};
use be_wasm_root_api::LockState;

use super::*;

/// The middle of each display's password field, in its window's pixels.
const MAIN_FIELD: Pos2 = pos2(400.0, 355.0);
const SECOND_FIELD: Pos2 = pos2(400.0, 410.0);

/// A root on the first display, and on the second while it is plugged in.
struct Two {
    root: Root,
    time: u64,
    /// The root's window on the second.
    window: WindowId,
    plugged: bool,
}

impl Two {
    /// Hands the root `events` in its window on the second display, or in the host's, and answers
    /// the password its lock screens handed the host within a few frames.
    fn heard(&mut self, on_second: bool, events: &[Timed]) -> Option<String> {
        let (window, scale) = match on_second {
            true => (Some(self.window.raw()), 2.0),
            false => (None, 1.0),
        };
        self.root
            .input(window, scale, be_lib_ui_types::input::encode(events))
            .expect("the root takes input");
        self.frames()
    }

    /// Shows the session locked, as its host does again once it refused a password, or not yet.
    fn show_lock(&mut self, locked: bool) {
        self.root.show_lock(LockState {
            generation: 0,
            available: true,
            locked,
            checking: false,
            refused: None,
            user: "Ada Lovelace".to_owned(),
            power: Vec::new(),
            retry_at: None,
        });
    }

    fn frames(&mut self) -> Option<String> {
        let (further, opened) = match self.plugged {
            true => (vec![second()], vec![(self.window, second().size)]),
            false => (Vec::new(), Vec::new()),
        };
        let mut unlock = None;
        for _ in 0..6 {
            frame_on(&mut self.root, &mut self.time, &further, &opened, &[]);
            unlock = unlock.or_else(|| self.root.take_unlock());
        }
        unlock.and_then(|typed| typed.as_str().map(str::to_owned))
    }
}

fn typed(text: &str) -> Timed {
    Input::Ime(ImeEvent::CommitText(text.to_owned())).into()
}

/// `text` typed, then Enter.
fn entered(text: &str) -> Vec<Timed> {
    let enter = chord(Key::Enter, Modifiers::NONE);
    std::iter::once(typed(text)).chain(enter).collect()
}

/// Locked with two displays, a press on either's password field gives that lock screen the
/// keyboard. Once the display of the one that has it goes, the other has it.
#[test]
fn a_lock_screen_on_each_display_takes_its_presses_and_keeps_the_keyboard() {
    let mut root = embedding();
    let mut time = 0;
    let done = frame_on(&mut root, &mut time, &[second()], &[], &[]);
    let [WindowRequest::Open { window, .. }] = asked(&done)[..] else {
        panic!("a window on the second display");
    };
    let mut two = Two {
        root,
        time,
        window,
        plugged: true,
    };
    two.show_lock(false);
    two.frames();
    two.heard(true, &chord(Key::L, Modifiers::LOGO));
    assert!(
        two.root.take_lock_asked(),
        "Super+L in the second display's window locks as in the first's"
    );
    two.show_lock(true);
    two.frames();

    // Each field keeps what was typed in it, so what one hands the host is what reached it.
    two.heard(true, &click(SECOND_FIELD));
    two.heard(true, &[typed("second")]);
    two.heard(false, &click(MAIN_FIELD));
    assert_eq!(
        two.heard(false, &entered("main")).as_deref(),
        Some("main"),
        "a press on the first display's lock screen reaches it"
    );
    two.show_lock(true);
    two.heard(true, &click(SECOND_FIELD));
    // The press, right after the last there, selected what it held.
    assert_eq!(
        two.heard(true, &entered("second's")).as_deref(),
        Some("second's"),
        "and one on the second's reaches that"
    );

    // The second display goes, with the keyboard in its lock screen.
    two.show_lock(true);
    two.plugged = false;
    two.frames();
    assert_eq!(
        two.heard(false, &entered("left")).as_deref(),
        Some("left"),
        "the lock screen left has the keyboard"
    );
}
