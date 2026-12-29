use be_lib_layers::{LayerId, Surface};
use be_lib_ui_types::KeyChord;
use be_lib_ui_types::input::{Input, Key, Keystroke, Modifiers};

use be_sdk_api::EditorInstanceId;

use super::{Handed, HandsTo, Hearer, Intercepting, Interceptor, Taking};
use crate::Delivery;

const ROOT: LayerId = LayerId(0);
const SESSION: LayerId = LayerId(7);
const SESSION_SURFACE: Surface = Surface::Screen {
    instance: 3,
    surface: 1,
};
const PALETTE: LayerId = LayerId(9);
const PALETTE_SURFACE: Surface = Surface::Root(5);

const CTRL: Modifiers = Modifiers {
    ctrl: true,
    ..Modifiers::NONE
};
const CTRL_SHIFT: Modifiers = Modifiers {
    ctrl: true,
    shift: true,
    ..Modifiers::NONE
};

fn tab(pressed: bool) -> Input {
    Input::Key(Keystroke {
        key: Some(Key::Tab),
        pressed,
        repeat: false,
        evdev: None,
        text: None,
    })
}

fn to(target: LayerId, surface: Surface, input: Input, modifiers: Modifiers) -> Delivery {
    Delivery {
        target,
        surface,
        input,
        time: None,
        modifiers,
        over: None,
    }
}

/// The session's editor intercepts Ctrl+Tab and Ctrl+Shift+Tab, as the workspace does.
/// Where the session's chords go: to `screen`.
fn session(screen: Option<Handed>) -> HandsTo {
    HandsTo {
        editors: vec![screen],
        by: None,
    }
}

/// An editor that takes `chords`.
fn taking(chords: &[(Key, Modifiers)]) -> Taking {
    let chords = chords.iter().map(|(key, held)| KeyChord::new(*key, *held));
    Taking {
        editor: (3, EditorInstanceId(1)),
        chords: chords.collect(),
        taps: Vec::new(),
    }
}

fn intercepting() -> Intercepting {
    Intercepting {
        editors: vec![taking(&[(Key::Tab, CTRL), (Key::Tab, CTRL_SHIFT)])],
        ..Intercepting::default()
    }
}

mod a_chord_goes_to_the_innermost_editor_around_the_focus_that_takes_it;
mod a_chord_handed_to_the_focus_keeps_its_place_among_what_follows;
mod a_chord_the_roots_dock_takes_goes_to_it_before_the_session;
mod a_modifier_pressed_and_let_go_alone_is_a_tap;
mod a_shell_keeps_ctrl_and_a_letter_from_the_roots_dock;
mod a_tap_is_handed_on_unless_another_view_of_the_app_heard_its_keys;
mod a_view_that_wants_every_key_loses_them_to_super_escape_alone;
mod escape_puts_down_what_is_carried_past_a_view_that_wants_every_key;
mod the_session_hears_only_the_modifiers_let_go_after_its_chord;

const PROGRAM: LayerId = LayerId(9);
const PROGRAM_SURFACE: Surface = Surface::Host(4);
/// The input each layer hears of `key` pressed with `held`, which the router handed the root's
/// layer.
fn pressed(
    keys: &mut Intercepting,
    hearer: Hearer,
    key: Key,
    held: Modifiers,
) -> Vec<(LayerId, Input)> {
    let press = Input::Key(Keystroke {
        key: Some(key),
        pressed: true,
        repeat: false,
        evdev: None,
        text: None,
    });
    let screen = Some(Handed::Screen(SESSION, SESSION_SURFACE));
    let routed = vec![to(ROOT, Surface::Root(0), press, held)];
    let heard = keys.hand(None, ROOT, session(screen), hearer, routed, None);
    let heard = heard.into_iter();
    heard
        .map(|delivery| (delivery.target, delivery.input))
        .filter(|(_, input)| !matches!(input, Input::Modifiers(_)))
        .collect()
}
