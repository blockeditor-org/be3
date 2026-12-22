//! The browser's selection on the HTML core; the native selection's registry has nothing here.

use std::rc::Rc;

use crate::selection::{Beyond, SelectableRows, SelectionItem};
use crate::types::{NodeId, Pos2};

pub(crate) fn rows_of(_list: NodeId) -> Option<Rc<dyn SelectableRows>> {
    None
}

pub(crate) fn selection_items(_root: NodeId) -> Vec<SelectionItem> {
    Vec::new()
}

pub(crate) fn side_by_side(_first: NodeId, _second: NodeId) -> bool {
    false
}

pub(crate) fn texts_under(_root: NodeId) -> Vec<NodeId> {
    Vec::new()
}

pub(crate) fn scroll_toward(_node: NodeId, pos: Pos2, _rate: f32) -> Beyond {
    Beyond {
        inside: pos,
        scrolled: false,
    }
}

pub(crate) fn browser_selected_text(region: NodeId) -> String {
    beui_core_html::nodes::selected_text(region)
}

pub(crate) fn browser_select_all(region: NodeId) {
    beui_core_html::nodes::select_all(region);
}

pub(crate) fn browser_selection_region(children: NodeId) -> NodeId {
    let region = beui_core_html::document::wrap("Selectable", children);
    for property in ["-webkit-user-select", "user-select"] {
        beui_core_html::document::set_style(region, property, Some("text".to_owned()));
    }
    region
}
