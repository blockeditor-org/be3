//! The platform escape: a browser's element in the tree. Only the HTML core has it, for the
//! components whose HTML form is the browser's own element
//! (projects/be3/decisions/beui_platform_escape_only_for_browser_elements.md).

use std::cell::{Cell, RefCell};

use crate::reactive::{Child, Get, IntoPropValue, NodeId, Prop, create_binding};
use crate::types::{Color, FontId};
use beui_core_html::css;
use beui_core_html::document::{adopt, element, set_style};

pub use beui_core_html::{beui_html, jump};

#[derive(Default)]
pub struct Escape {
    styles: RefCell<Vec<(&'static str, Prop<Option<String>>)>>,
    moves: Cell<bool>,
}

impl Escape {
    pub fn embed(&self, child: Child) -> beui_html::Node {
        element(child).expect("an embedded child is built first")
    }

    pub fn style<M1>(
        &self,
        property: &'static str,
        value: impl IntoPropValue<Prop<Option<String>>, M1>,
    ) {
        self.styles
            .borrow_mut()
            .push((property, value.into_prop_value()));
    }

    /// The element moves what it holds, as a scroller does (`beui_view::measure::measure`).
    pub fn moves(&self) {
        self.moves.set(true);
    }

    pub fn color(color: Color) -> String {
        css::color(color)
    }

    pub fn font(font: FontId) -> String {
        css::font(font)
    }
}

pub fn html_escape(build: impl FnOnce(&Escape) -> beui_html::Node) -> NodeId {
    let escape = Escape::default();
    let root = build(&escape);
    let node = adopt("Escape", root);
    for (property, value) in escape.styles.take() {
        create_binding(move || set_style(node, property, value.get()));
    }
    if escape.moves.get() {
        beui_core_html::measure::set_moves(node);
    }
    node
}
