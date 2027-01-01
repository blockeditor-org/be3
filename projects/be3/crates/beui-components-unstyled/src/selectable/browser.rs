//! The web's `Selectable`: the browser's own selection, over a region it may select in.

use crate::actions::Chord;
use crate::secrets::Copies;
use be_lib_window_system::clip::Clip;
use beui_view::reactive::*;
use beui_view::selection::{browser_select_all, browser_selected_text, browser_selection_region};
use beui_view::types::KeyPhase;

#[derive(Clone, Copy)]
pub struct State(NodeRef);

impl Default for State {
    fn default() -> Self {
        Self(NodeRef::new())
    }
}

impl State {
    pub(super) fn selected_text(&self) -> String {
        self.0
            .try_get()
            .map(browser_selected_text)
            .unwrap_or_default()
    }

    pub(super) fn select_all(&self) {
        if let Some(region) = self.0.try_get() {
            browser_select_all(region);
        }
    }
}

pub(super) fn copy_selection(state: State) {
    let text = state.selected_text();
    if !text.is_empty() {
        Copies::default().copy(Clip::text(text));
    }
}

pub(super) fn selectable(
    children: NodeId,
    state: State,
    copy_key: Prop<Option<Chord>>,
    select_all_key: Prop<Option<Chord>>,
) -> NodeId {
    let region = browser_selection_region(children);
    state.0.fill(region);
    on_key(
        KeyAt::Node(state.0),
        KeyPhase::Bubble,
        KeyReveal::Focus,
        move |event| {
            event.press().is_some_and(|press| {
                if copy_key
                    .get_untracked()
                    .is_some_and(|chord| chord.matches(press))
                {
                    copy_selection(state);
                    return true;
                }
                if select_all_key
                    .get_untracked()
                    .is_some_and(|chord| chord.matches(press))
                {
                    state.select_all();
                    return true;
                }
                false
            })
        },
    );
    region
}
