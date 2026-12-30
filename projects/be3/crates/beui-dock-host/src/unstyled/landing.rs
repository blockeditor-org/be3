//! A tab the dock has yet to have, carried over it (`DockHostLayout::carry_new`): what is dragged is
//! opened only once it is dropped, and its tab then goes where that was.

use beui_view::drag::Carry;
use beui_view::reactive::*;
use beui_view::types::Rect;

use super::{DockDragged, State};
use beui_dock_state::{DockDrop, DockState, Entry, TabId};

/// What stands for the tab in the places it is carried over, whose own id is given as it opens.
pub(super) const NEW_TAB: TabId = TabId::new(u64::MAX);

/// Where the last such tab was dropped.
#[derive(Default)]
pub(super) struct Landing {
    /// How many were dropped, which numbers their places.
    dropped: u64,
    /// The place of the last, until its tab is there.
    drop: Option<DockDrop>,
    /// The tabs there were as it was dropped: one of them moves there, and any other opens there.
    held: Vec<TabId>,
    /// The tab to land there, until the dock has it.
    tab: Option<TabId>,
    /// Whether `landed` told of it.
    told: bool,
}

impl DockDragged {
    /// Whether it is a tab the dock has yet to have.
    pub(super) fn is_new(self) -> bool {
        self == Self::Entry(Entry::Tab(NEW_TAB))
    }
}

impl State {
    pub(super) fn carry_new(&self, title: String) -> Carry {
        self.new_title.set(title);
        Carry::new(self.carry(DockDragged::Entry(Entry::Tab(NEW_TAB)))).item(Rect::ZERO)
    }

    /// Keeps `drop` for the tab that is to open there.
    pub(super) fn dropped_new(&self, drop: DockDrop) {
        let landing = self.landing.value();
        let mut landing = landing.borrow_mut();
        *landing = Landing {
            dropped: landing.dropped + 1,
            drop: Some(drop),
            held: self.state.with_untracked(DockState::all_tabs),
            tab: None,
            told: false,
        };
    }

    pub(super) fn landed(&self) -> Option<u64> {
        let landing = self.landing.value();
        let mut landing = landing.borrow_mut();
        let fresh = landing.drop.is_some() && !std::mem::replace(&mut landing.told, true);
        fresh.then_some(landing.dropped)
    }

    /// Puts the document of `tab` at `place`, at once or as the dock has it, unless something was
    /// dropped since.
    pub(super) fn land(&self, tab: TabId, place: u64) {
        {
            let landing = self.landing.value();
            let mut landing = landing.borrow_mut();
            if landing.dropped != place {
                return;
            }
            landing.tab = Some(tab);
        }
        self.edit(|state| self.land_in(state));
    }

    /// Puts the tab that is to land where it does, once `state` has it, and that place still.
    pub(super) fn land_in(&self, state: &mut DockState) {
        let landing = self.landing.value();
        let mut landing = landing.borrow_mut();
        let Some(tab) = landing.tab.map(|tab| state.shown_of(tab)) else {
            return;
        };
        if !state.contains(tab) {
            return;
        }
        landing.tab = None;
        let drop = landing.drop.take();
        let Some(drop) = drop else {
            return;
        };
        let entry = state.documents_of(Entry::Tab(tab)).shown();
        match landing.held.contains(&tab) {
            true => state.drop_entry(entry, drop),
            false => state.land(entry, drop),
        }
    }
}
