use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Rect;
use beui_view::types::icons::Glyph;

use super::hosting::DockArea;
use super::{DockState, State, TabId, holding_area};

pub struct DockAwayHandle {
    pub title: Memo<String>,
    pub icon: Memo<Option<Glyph>>,
    pub leave: Callback<()>,
}

impl super::State {
    pub(super) fn fullscreen_tab(&self) -> Option<TabId> {
        self.state.with(DockState::fullscreen)
    }

    pub(super) fn fullscreen_in_front(&self) -> bool {
        self.state.with(|state| {
            state
                .fullscreen()
                .is_some_and(|fullscreen| state.focused_tab() == Some(fullscreen))
        })
    }

    /// Whether the full screen tab, in front, covers `area` of the dock's window.
    pub(super) fn fullscreen_covers(&self, area: Rect) -> bool {
        let over = self
            .fullscreen_area()
            .is_none_or(|covered| covered.intersects(area));
        over && self.fullscreen_in_front()
    }

    /// What the full screen tab covers, in the dock's window: the whole display its window is on
    /// (`DockHostLayout::set_displays`), or `None`, the dock, for a dock given none.
    pub(super) fn fullscreen_area(&self) -> Option<Rect> {
        let area = self.area_showing(self.state.with(DockState::fullscreen))?;
        Some(area.screen)
    }

    /// The area `tab`'s window is on, or the first where it is in none.
    pub(super) fn area_showing(&self, tab: Option<TabId>) -> Option<DockArea> {
        let origin = self.rect.get().min;
        let window = self.state.with(|state| {
            let window = state.window_rect(state.find(tab?)?.surface)?;
            Some(window.translate(origin.to_vec2()))
        });
        self.areas.with(|areas| {
            let Some(window) = window else {
                return areas.first().cloned();
            };
            holding_area(window, areas.iter().map(|area| (area.clone(), area.work)))
        })
    }

    pub(super) fn offers_fullscreen(&self, tab: TabId) -> bool {
        self.may_fullscreen.call(tab)
    }

    pub(super) fn away_from(&self, shown: Memo<Option<TabId>>) -> Memo<Option<TabId>> {
        let dock = *self;
        create_memo(move || {
            let away = dock.fullscreen_tab();
            shown.get().filter(|tab| away == Some(*tab))
        })
    }
}

#[component]
pub(super) fn DockAway(dock: State, gone: Memo<Option<TabId>>) -> NodeId {
    let title = create_memo(move || gone.get().map(|tab| dock.title(tab)).unwrap_or_default());
    let icon = create_memo(move || gone.get().map(|tab| dock.icon(tab)).unwrap_or_default());
    let leave = Callback::new(move |()| {
        if let Some(tab) = gone.get_untracked() {
            dock.leave_fullscreen(tab);
        }
    });
    dock.away.call(DockAwayHandle { title, icon, leave })
}
