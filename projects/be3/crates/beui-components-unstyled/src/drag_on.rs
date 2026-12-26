//! A finger that selected a word with a double tap and drags on, which selects by words.

use beui_view::reactive::*;
use beui_view::types::{Area, FingerClaim, Pos2};

/// How many clicks select a word.
pub(crate) const WORD_CLICKS: u32 = 2;

/// How far the finger goes from where it landed before it drags on: past a slip as it lifts,
/// which leaves the word as it was selected.
const DISTANCE: f32 = 24.0;

#[derive(Clone, Copy, PartialEq)]
enum Finger {
    /// None is down on a word it selected.
    Away,
    Landed(Pos2),
    Dragging,
}

#[derive(Clone, Copy)]
pub(crate) struct DragOn(Signal<Finger>);

impl DragOn {
    pub(crate) fn new() -> Self {
        Self(create_signal(Finger::Away))
    }

    /// The finger that landed at `pos` selected a word.
    pub(crate) fn landed(self, pos: Pos2) {
        self.0.set(Finger::Landed(pos));
    }

    pub(crate) fn lifted(self) {
        if self.0.get_untracked() != Finger::Away {
            self.0.set(Finger::Away);
        }
    }

    /// Whether the finger, at `pos` now, drags the selection.
    pub(crate) fn drags(self, pos: Pos2) -> bool {
        match self.0.get_untracked() {
            Finger::Away => false,
            Finger::Landed(from) if from.distance(pos) < DISTANCE => false,
            Finger::Landed(_) => {
                self.0.set(Finger::Dragging);
                true
            }
            Finger::Dragging => true,
        }
    }

    /// What a selectable text takes of a finger: a hold on a handle, and all of one that selected
    /// a word, which scrolls nothing until it lifts.
    pub(crate) fn claim(self) -> FingerClaim {
        match self.0.get() {
            Finger::Away => FingerClaim::after_hold().within(Area::CaretHandles),
            Finger::Landed(_) | Finger::Dragging => FingerClaim::all().held(),
        }
    }
}
