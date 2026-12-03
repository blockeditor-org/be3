//! A document's input state: where the focus is and is going, what the keyboard and the
//! input method hold, and where the pointer last was. The code that moves it is in `focus.rs`,
//! `input.rs` and `interact`; this is only what they keep between frames.

use beui_types::{Key, KeyChord, Modifiers, NodeId, Pos2};

use crate::document::Acted;

pub(crate) struct DocumentInput {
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
    pub(crate) input_frames: u64,
    pub(crate) modifiers: ::beui_reactive::OwnedSignal<Modifiers>,
    pub(crate) intercepted_keys: ::beui_reactive::OwnedSignal<Vec<KeyChord>>,
}

impl DocumentInput {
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
            input_frames: 0,
            modifiers: ::beui_reactive::OwnedSignal::new(Modifiers::NONE),
            intercepted_keys: ::beui_reactive::OwnedSignal::new(Vec::new()),
        }
    }
}
