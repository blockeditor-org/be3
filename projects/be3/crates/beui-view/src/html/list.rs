use crate::components::list::ListProps;
use crate::reactive::{Get, NodeId, create_binding};
use crate::types::Justify;
use beui_core_html::css;
use beui_core_html::document::{create, set_direction, set_insets, set_style, set_wraps};
use beui_core_html::insets::Role;
use beui_core_html::tree::{ListKind, host};

use super::bind;

pub(crate) fn list(props: ListProps) -> NodeId {
    let ListProps {
        direction,
        align,
        justify,
        wrap,
        spacing,
        children,
    } = props;
    let list = create("List", "div");
    set_style(list, "display", Some("flex".to_owned()));
    bind(direction, move |direction| {
        set_direction(list, direction);
        set_style(
            list,
            "flex-direction",
            Some(css::flex_direction(direction).to_owned()),
        );
    });
    bind(align, move |align| {
        set_style(list, "align-items", Some(css::align(align).to_owned()));
    });
    bind(justify, move |justify| {
        set_style(
            list,
            "justify-content",
            (justify != Justify::Start).then(|| css::justify(justify).to_owned()),
        );
    });
    bind(wrap, move |wrap| {
        set_wraps(list, wrap);
        set_style(list, "flex-wrap", wrap.then(|| "wrap".to_owned()));
    });
    create_binding(move || {
        // A wrapping list passes none: which child is at an edge changes with its width.
        let role = match wrap.get() {
            true => Role::Stops,
            false => Role::List(direction.get()),
        };
        set_insets(list, role);
    });
    bind(spacing, move |spacing| {
        set_style(list, "gap", (spacing != 0.0).then(|| css::px(spacing)));
    });
    children.mount(host::<ListKind>(list));
    list
}

pub(crate) fn spacer() -> NodeId {
    create("Spacer", "div")
}
