use std::cell::{Cell, RefCell};

use crate::escape::Escape;
use crate::reactive::{Child, Get, NodeId, Prop, create_binding};
use crate::types::{Color, FontId};
use beui_core_html::beui_html::Node;
use beui_core_html::css;
use beui_core_html::document::{adopt, element, set_style};

#[derive(Default)]
pub(crate) struct Inner {
    styles: RefCell<Vec<(&'static str, Prop<Option<String>>)>>,
    moves: Cell<bool>,
}

pub(crate) fn embed(_inner: &Inner, child: Child) -> Node {
    element(child).expect("an embedded child is built first")
}

pub(crate) fn style(inner: &Inner, property: &'static str, value: Prop<Option<String>>) {
    inner.styles.borrow_mut().push((property, value));
}

pub(crate) fn moves(inner: &Inner) {
    inner.moves.set(true);
}

pub(crate) fn color(color: Color) -> String {
    css::color(color)
}

pub(crate) fn font(font: FontId) -> String {
    css::font(font)
}

pub(crate) fn html_escape(build: impl FnOnce(&Escape) -> Node) -> NodeId {
    let escape = Escape(Inner::default());
    let root = build(&escape);
    let node = adopt("Escape", root);
    for (property, value) in escape.0.styles.take() {
        create_binding(move || set_style(node, property, value.get()));
    }
    if escape.0.moves.get() {
        beui_core_html::measure::set_moves(node);
    }
    node
}
