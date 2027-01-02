use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Direction, Sides};

use super::HeldElement;
use crate::{InputKind, TextAreaGeometry};

/// There is none natively.
pub(crate) enum Element {}

impl Element {
    pub(crate) fn string(&self, _property: &str) -> Option<String> {
        match *self {}
    }

    pub(crate) fn number(&self, _property: &str) -> Option<f64> {
        match *self {}
    }

    pub(crate) fn set_number(&self, _property: &str, _value: f64) {
        match *self {}
    }
}

pub(crate) fn stands(_scroll: NodeId) {}

pub(crate) fn jumped(_scroll: NodeId, _direction: Direction, _from: f32) {}

pub(crate) fn taken(_press: beui_view::types::KeyPress) -> bool {
    false
}

#[component]
pub(crate) fn Post(
    name: Prop<String>,
    value: Memo<Option<String>>,
    disabled: Memo<bool>,
    children: Child,
) -> NodeId {
    let _ = (name, value, disabled);
    children
}

#[component]
pub(crate) fn Form(
    action: Prop<String>,
    hidden: Vec<(&'static str, String)>,
    on_submit: Callback<()>,
    children: Child,
) -> NodeId {
    let _ = (action, hidden, on_submit);
    children
}

#[component]
pub(crate) fn Link(href: Memo<Option<String>>, disabled: Memo<bool>, children: Child) -> NodeId {
    let _ = (href, disabled);
    children
}

#[component]
pub(crate) fn SubmitButton(disabled: Memo<bool>, content: Option<NodeId>) -> Option<NodeId> {
    let _ = disabled;
    content
}

#[component]
pub(crate) fn Field(
    element: HeldElement,
    value: Binding<String>,
    kind: Prop<InputKind>,
    name: Prop<String>,
    autocomplete: Prop<String>,
    placeholder: Prop<String>,
    label: Prop<Option<String>>,
    disabled: Memo<bool>,
    keyboard_on_focus: bool,
    geometry: Memo<TextAreaGeometry>,
    on_submit: Callback<String>,
) -> Option<NodeId> {
    let _ = (
        element,
        value,
        kind,
        name,
        autocomplete,
        placeholder,
        label,
        disabled,
        keyboard_on_focus,
        geometry,
        on_submit,
    );
    None
}

#[component]
pub(crate) fn Scroller(
    element: HeldElement,
    direction: Prop<Direction>,
    insets: Memo<Sides>,
    barred: Prop<bool>,
    focused: Signal<bool>,
    on_scroll: Callback<()>,
    children: Child,
) -> NodeId {
    let _ = (element, direction, insets, barred, focused, on_scroll);
    children
}
