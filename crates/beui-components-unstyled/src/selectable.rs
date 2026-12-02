//! `Selectable`: text in it can be selected and copied. Natively the selection is drawn here,
//! over the text nodes and long lists under it (`native`); on the web it is the browser's own,
//! over a region the browser may select in (`browser`). Picked by `CORE`.

mod browser;
mod native;

use beui_view::actions::Chord;
use beui_view::reactive::{component, view};
use beui_view::reactive::{Callback, Child, ComponentRef, NodeId, Prop};
use beui_view::types::{Color, Key, Rect};
use beui_view::{CORE, Core};

pub const COPY_KEY: Chord = Chord::ctrl(Key::C);
pub const SELECT_ALL_KEY: Chord = Chord::ctrl(Key::A);

/// A `Selectable`'s selection: what is selected, and asking it to select everything.
#[derive(Clone, Copy, Default)]
pub struct SelectableState {
    native: native::State,
    browser: browser::State,
}

impl SelectableState {
    pub fn selected_text(&self) -> String {
        match CORE {
            Core::Native => self.native.selected_text(),
            Core::Html => self.browser.selected_text(),
        }
    }

    pub fn select_all(&self) {
        match CORE {
            Core::Native => self.native.select_all(),
            Core::Html => self.browser.select_all(),
        }
    }
}

/// Puts what `state` has selected on the clipboard, if anything.
pub fn copy_selection(state: SelectableState) {
    match CORE {
        Core::Native => native::copy_selection(state.native),
        Core::Html => browser::copy_selection(state.browser),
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
    match CORE {
        Core::Native => view! {
            <native::NativeSelectable
                children
                state={state.native}
                color
                handle_color
                caret_width
                copy_key
                select_all_key
                on_toolbar
            />
        },
        Core::Html => browser::selectable(children, state.browser, copy_key, select_all_key),
    }
}
