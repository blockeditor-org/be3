//! `Selectable`: text in it can be selected and copied. Natively the selection is drawn here,
//! over the text nodes and long lists under it (`native`); on the web it is the browser's own,
//! over a region the browser may select in (`browser`). Picked by `CORE`.

mod browser;
mod native;

use beui_view::actions::Chord;
use beui_view::reactive::{Callback, Child, ComponentRef, NodeId, Prop};
use beui_view::reactive::{component, view};
use beui_view::types::{Color, Key, Rect};
use beui_view::{CORE, Core};

pub const COPY_KEY: Chord = Chord::ctrl(Key::C);
pub const SELECT_ALL_KEY: Chord = Chord::ctrl(Key::A);

/// A `Selectable`'s selection: what is selected, and asking it to select everything. It holds
/// the state of its core's selection only.
#[derive(Clone, Copy)]
pub enum SelectableState {
    #[doc(hidden)]
    Native(native::State),
    #[doc(hidden)]
    Browser(browser::State),
}

impl Default for SelectableState {
    fn default() -> Self {
        match CORE {
            Core::Native => Self::Native(native::State::default()),
            Core::Html => Self::Browser(browser::State::default()),
        }
    }
}

impl SelectableState {
    pub fn selected_text(&self) -> String {
        match self {
            Self::Native(state) => state.selected_text(),
            Self::Browser(state) => state.selected_text(),
        }
    }

    pub fn select_all(&self) {
        match self {
            Self::Native(state) => state.select_all(),
            Self::Browser(state) => state.select_all(),
        }
    }
}

/// Puts what `state` has selected on the clipboard, if anything.
pub fn copy_selection(state: SelectableState) {
    match state {
        SelectableState::Native(state) => native::copy_selection(state),
        SelectableState::Browser(state) => browser::copy_selection(state),
    }
}

#[component]
pub fn Selectable(
    #[prop(default = ComponentRef::new())] api: ComponentRef<SelectableState>,
    children: Child,
    #[prop(default = SelectableState::default())] state: SelectableState,
    color: Prop<Color>,
    handle_color: Prop<Color>,
    caret_width: Prop<f32>,
    #[prop(default = Some(COPY_KEY))] copy_key: Prop<Option<Chord>>,
    #[prop(default = Some(SELECT_ALL_KEY))] select_all_key: Prop<Option<Chord>>,
    on_toolbar: Callback<Option<Rect>>,
) -> NodeId {
    api.fill(state);
    match state {
        SelectableState::Native(state) => view! {
            <native::NativeSelectable
                children
                state
                color
                handle_color
                caret_width
                copy_key
                select_all_key
                on_toolbar
            />
        },
        SelectableState::Browser(state) => {
            browser::selectable(children, state, copy_key, select_all_key)
        }
    }
}
