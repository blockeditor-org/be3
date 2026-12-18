//! A document's input state: where the focus is and is going, what the keyboard and the
//! input method hold, and where the pointer last was. The code that moves it is in `focus.rs`,
//! `input.rs` and `interact`; this is only what they keep between frames.

use beui_reactive::{Get, Set};
use beui_types::{Key, KeyChord, Modifiers, NodeId, Pos2};

use crate::document::Acted;

/// A document's input state (`Document::input`): views read and follow it through these
/// methods; its fields are the document's own and private to beui-core.
pub struct DocumentInput {
    pub(crate) focused: Option<NodeId>,
    pub(crate) focus_before: Option<NodeId>,
    pub(crate) composed: String,
    pub(crate) keyboard_held: bool,
    pub(crate) touched: ::beui_reactive::OwnedSignal<bool>,
    pub(crate) finger_pressed: bool,
    pub(crate) keyboard_asks: u32,
    pub(crate) activated: Option<NodeId>,
    pub(crate) activation_key: Option<Key>,
    pub(crate) screen_pointer: Option<Pos2>,
    pub(crate) last_pointer: Option<beui_types::PointerSample>,
    pub(crate) acted: Acted,
    pub(crate) focus_dirty: bool,
    pub(crate) focus_wanted: Option<NodeId>,
    /// A root to move the focus into once it has focusables, as of a layout pass, and which of
    /// them in order (`Document::focus_into_nth`).
    pub(crate) focus_into: Option<(NodeId, u64, usize)>,
    pub(crate) focus_visible: ::beui_reactive::OwnedSignal<bool>,
    pub(crate) focus_watched: ::beui_reactive::OwnedSignal<Option<NodeId>>,
    pub(crate) tapping: Option<Key>,
    pub(crate) keyboard: ::beui_reactive::OwnedSignal<bool>,
    /// The window its host says has the keyboard (`WindowReport::Focused`), in a document whose
    /// host reports its windows' keyboard; none otherwise.
    pub(crate) keyboard_window: ::beui_reactive::OwnedSignal<Option<beui_types::WindowId>>,
    pub(crate) input_frames: u64,
    pub(crate) modifiers: ::beui_reactive::OwnedSignal<Modifiers>,
    pub(crate) intercepted_keys: ::beui_reactive::OwnedSignal<Vec<KeyChord>>,
}

impl DocumentInput {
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

    /// How many frames carried the person's input (`Document::note_input`).
    pub fn frames(&self) -> u64 {
        self.input_frames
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

    /// Sets the modifier keys held, as a driver or a host that took the keys itself does.
    pub fn set_modifiers(&self, modifiers: Modifiers) {
        self.modifiers.set(modifiers);
    }

    pub(crate) fn new() -> Self {
        Self {
            focused: None,
            focus_before: None,
            composed: String::new(),
            keyboard_held: false,
            touched: ::beui_reactive::OwnedSignal::new(false),
            finger_pressed: false,
            keyboard_asks: 0,
            activated: None,
            activation_key: None,
            screen_pointer: None,
            last_pointer: None,
            acted: Acted::Nothing,
            focus_dirty: false,
            focus_wanted: None,
            focus_into: None,
            focus_visible: ::beui_reactive::OwnedSignal::new(false),
            focus_watched: ::beui_reactive::OwnedSignal::new(None),
            tapping: None,
            keyboard: ::beui_reactive::OwnedSignal::new(true),
            keyboard_window: ::beui_reactive::OwnedSignal::new(None),
            input_frames: 0,
            modifiers: ::beui_reactive::OwnedSignal::new(Modifiers::NONE),
            intercepted_keys: ::beui_reactive::OwnedSignal::new(Vec::new()),
        }
    }
}
