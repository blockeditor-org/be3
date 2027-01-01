//! What an editor drags out of itself, as the tab it is or would be (`DockLiftedTab`): one the dock has
//! moves as any other, and one that is not open yet is asked for once it is dropped, and lands there.

use beui_view::drag::{Carry, CarryScrolls};
use beui_view::reactive::*;
use beui_view::types::Rect;

use super::{DockDragged, State};
use beui_dock_state::{DockDrop, DockState, Entry, TabId};

/// A tab asked for, and where it was dropped: it is drawn there, as if carried still.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Landing {
    pub(super) tab: TabId,
    pub(super) drop: DockDrop,
}

impl Landing {
    pub(super) fn dragged(&self) -> DockDragged {
        DockDragged::Lifted(Entry::Tab(self.tab))
    }
}

impl State {
    /// What a carry of `entry` is on the board: an editor's, while one drags it, or the dock's own.
    /// Tracked.
    pub(super) fn dragged_as(&self, entry: Entry) -> DockDragged {
        match self.carries(DockDragged::Lifted(entry)) {
            true => DockDragged::Lifted(entry),
            false => DockDragged::Entry(entry),
        }
    }

    fn lifted_tab(&self, lifted: u64) -> Option<TabId> {
        self.lifted.with_untracked(|held| {
            let mut held = held.iter();
            held.find(|held| held.lifted == lifted).map(|held| held.tab)
        })
    }

    pub(super) fn asks_for(&self, lifted: u64) -> bool {
        let landing = self.landing.get_untracked();
        landing.is_some_and(|landing| self.lifted_tab(lifted) == Some(landing.tab))
    }

    pub(super) fn carry_lifted(&self, lifted: u64) -> Option<Carry> {
        let tab = self.lifted_tab(lifted)?;
        let entry = self.state.with_untracked(|state| state.document_of(tab));
        let entry = entry.unwrap_or(Entry::Tab(tab));
        Some(
            Carry::new(self.carry(DockDragged::Lifted(entry)))
                .item(Rect::ZERO)
                .scrolls(CarryScrolls::Lists),
        )
    }

    /// Puts the tab that was asked for where it was dropped, once `state` has it, or lets go of it, once
    /// it is not among the `lifted` either.
    pub(super) fn land_in(&self, state: &mut DockState, lifted: &[TabId]) {
        let Some(Landing { tab, drop }) = self.landing.get_untracked() else {
            return;
        };
        let shown = state.shown_of(tab);
        if state.contains(shown) {
            // With all its documents, where it opened as a tab of several.
            let whole = state.documents_of(Entry::Tab(shown)).tab;
            state.land(whole, drop);
        } else if lifted.contains(&tab) {
            return;
        }
        self.landing.set(None);
    }
}
