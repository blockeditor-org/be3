//! A document's input state: where the focus is and is going, what the keyboard and the
//! input method hold, and where the pointer last was. The code that moves it is in `focus.rs`,
//! `input.rs` and `interact`; this is only what they keep between frames.

use beui_reactive::Get;
use beui_types::{Key, KeyChord, Modifiers, NodeId, Pos2, WindowId};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Instant;

use crate::document::Acted;

/// Hears a tap by so many fingers at once, and says whether it took it.
pub type FingerTap = dyn Fn(usize) -> bool;
pub type FingerRefused = dyn Fn();

/// A document's input state (`Document::input`): views read and follow it through these
/// methods; its fields are the document's own and private to beui-core.
pub struct DocumentInput {
    pub(crate) focused: Option<NodeId>,
    pub(crate) focus_before: Option<NodeId>,
    pub(crate) composed: String,
    pub(crate) keyboard_held: bool,
    pub(crate) touched: ::beui_reactive::OwnedSignal<bool>,
    pub(crate) finger_pressed: bool,
    pub(crate) keys_at_hand: bool,
    pub(crate) keyboard_asks: u32,
    /// What had the focus as the document asked for a paste, until it is answered or the person
    /// presses a key.
    pub(crate) paste_for: Option<Option<NodeId>>,
    /// Whether the paste being handled is one the document asked for.
    pub(crate) paste_asked: bool,
    pub(crate) activated: Option<NodeId>,
    pub(crate) activation_key: Option<Key>,
    pub(crate) screen_pointer: Option<Pos2>,
    pub(crate) last_pointer: Option<beui_types::PointerSample>,
    pub(crate) acted: Acted,
    /// Whether a key held repeats, or a pointer that is down moves: a scroll asked to go somewhere
    /// is there at once then, as what follows the hand must not lag behind it.
    pub(crate) held: bool,
    /// The frame, by its clock, that last took a press or its release, or a key pressed: what
    /// moves the focus in it does so for a person.
    pub(crate) pressed_in: Option<Instant>,
    pub(crate) focus_dirty: bool,
    pub(crate) focus_wanted: Option<NodeId>,
    /// A root to move the focus into once it has focusables, as of a layout pass, and which of
    /// them in order (`Document::focus_into_nth`), or none for a window's own start
    /// (`Document::focus_window`).
    pub(crate) focus_into: Option<(NodeId, u64, Option<usize>)>,
    pub(crate) focus_visible: ::beui_reactive::OwnedSignal<bool>,
    pub(crate) focus_watched: ::beui_reactive::OwnedSignal<Option<NodeId>>,
    pub(crate) tapping: Option<Key>,
    pub(crate) keyboard: ::beui_reactive::OwnedSignal<bool>,
    /// The window its host says has the keyboard (`WindowReport::Focused`), in a document whose
    /// host reports its windows' keyboard; none otherwise.
    pub(crate) keyboard_window: ::beui_reactive::OwnedSignal<Option<beui_types::WindowId>>,
    pub(crate) modifiers: ::beui_reactive::OwnedSignal<Modifiers>,
    pub(crate) intercepted_keys: ::beui_reactive::OwnedSignal<Vec<KeyChord>>,
    pub(crate) tab_hands_on: Cell<bool>,
    finger_taps: RefCell<Vec<(WindowId, Weak<FingerTap>)>>,
    fingers_refused: RefCell<Vec<(WindowId, Weak<FingerRefused>)>>,
}

impl DocumentInput {
    /// The node that has the focus now.
    pub fn focused(&self) -> Option<NodeId> {
        self.focused
    }

    /// The node that has the focus, as it changes.
    pub fn watch_focused(&self) -> ::beui_reactive::ReadSignal<Option<NodeId>> {
        self.focus_watched.read_only()
    }

    /// Whether the focus shows its ring (it moved by keyboard), as it changes.
    pub fn watch_focus_visible(&self) -> ::beui_reactive::ReadSignal<bool> {
        self.focus_visible.read_only()
    }

    /// Whether a node that takes text has the keyboard now.
    pub fn has_keyboard(&self) -> bool {
        self.keyboard.get_untracked()
    }

    /// Whether a node that takes text has the keyboard, as it changes.
    pub fn watch_keyboard(&self) -> ::beui_reactive::ReadSignal<bool> {
        self.keyboard.read_only()
    }

    /// The window its host says has the keyboard, as it changes: none in a document whose host
    /// does not report its windows' keyboard, or while none of them has it.
    pub fn watch_keyboard_window(
        &self,
    ) -> ::beui_reactive::ReadSignal<Option<beui_types::WindowId>> {
        self.keyboard_window.read_only()
    }

    /// Whether the last press was a touch rather than a mouse's.
    pub fn touched(&self) -> bool {
        self.touched.get_untracked()
    }

    /// Whether a finger, not a mouse or a pen, made the last touch.
    pub fn touched_by_finger(&self) -> bool {
        self.finger_pressed && self.touched()
    }

    /// Whether what was last pressed was a mouse's button or a key, not a finger, a pen, a
    /// controller or a screen reader's action.
    pub fn keys_at_hand(&self) -> bool {
        self.keys_at_hand
    }

    /// The modifier keys held, as they change.
    pub fn watch_modifiers(&self) -> ::beui_reactive::ReadSignal<Modifiers> {
        self.modifiers.read_only()
    }

    /// Where the keys the document intercepts before the platform are set.
    pub fn intercepted_keys_writer(&self) -> ::beui_reactive::Signal<Vec<KeyChord>> {
        self.intercepted_keys.handle()
    }

    /// The keys the document intercepts before the platform acts on them.
    pub fn intercepted_keys(&self) -> Vec<KeyChord> {
        self.intercepted_keys.get_untracked()
    }

    /// Makes Tab hand on at the ends of the document's base layer rather than wrap, for a
    /// document that is one of several its window shows (a root's own surface beside its
    /// apps'): Tab past its last stop, or Shift+Tab past its first, leaves it with no focus and
    /// says so in the window's requests (`tabbed_past`), for its host to move the keyboard on.
    /// A layer that traps the focus (a dialog, a menu) still wraps.
    pub fn set_tab_hands_on(&self, hands_on: bool) {
        self.tab_hands_on.set(hands_on);
    }

    /// Has `tap` hear taps by several fingers in `window` for as long as it is held.
    pub fn register_finger_tap(&self, window: WindowId, tap: Weak<FingerTap>) {
        self.finger_taps.borrow_mut().push((window, tap));
    }

    /// Who hears a tap by several fingers in `window`, until one takes it.
    pub(crate) fn finger_taps(&self, window: WindowId) -> Vec<Rc<FingerTap>> {
        let mut taps = self.finger_taps.borrow_mut();
        taps.retain(|(_, tap)| tap.strong_count() > 0);
        let there = taps.iter().filter(|(held, _)| *held == window);
        there.filter_map(|(_, tap)| tap.upgrade()).collect()
    }

    /// Has `refused` hear each finger in `window` kept off a surface one draws on, as canvas touch
    /// is off, for as long as it is held.
    pub fn register_finger_refused(&self, window: WindowId, refused: Weak<FingerRefused>) {
        self.fingers_refused.borrow_mut().push((window, refused));
    }

    /// Who hears a finger kept off in `window`.
    pub(crate) fn fingers_refused(&self, window: WindowId) -> Vec<Rc<FingerRefused>> {
        let mut heard = self.fingers_refused.borrow_mut();
        heard.retain(|(_, refused)| refused.strong_count() > 0);
        let there = heard.iter().filter(|(held, _)| *held == window);
        there.filter_map(|(_, refused)| refused.upgrade()).collect()
    }

    pub(crate) fn new() -> Self {
        Self {
            focused: None,
            focus_before: None,
            composed: String::new(),
            keyboard_held: false,
            touched: ::beui_reactive::OwnedSignal::new(false),
            finger_pressed: false,
            keys_at_hand: false,
            keyboard_asks: 0,
            paste_for: None,
            paste_asked: false,
            activated: None,
            activation_key: None,
            screen_pointer: None,
            last_pointer: None,
            acted: Acted::Nothing,
            held: false,
            pressed_in: None,
            focus_dirty: false,
            focus_wanted: None,
            focus_into: None,
            focus_visible: ::beui_reactive::OwnedSignal::new(false),
            focus_watched: ::beui_reactive::OwnedSignal::new(None),
            tapping: None,
            keyboard: ::beui_reactive::OwnedSignal::new(true),
            keyboard_window: ::beui_reactive::OwnedSignal::new(None),
            modifiers: ::beui_reactive::OwnedSignal::new(Modifiers::NONE),
            intercepted_keys: ::beui_reactive::OwnedSignal::new(Vec::new()),
            tab_hands_on: Cell::new(false),
            finger_taps: RefCell::default(),
            fingers_refused: RefCell::default(),
        }
    }
}
