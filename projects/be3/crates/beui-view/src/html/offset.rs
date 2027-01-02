use crate::components::offset::OffsetProps;
use crate::reactive::NodeId;
use crate::types::Direction;
use beui_core_html::css;
use beui_core_html::document::{append, create, set_placed_style, set_style};

use super::bind;

pub(crate) fn offset(props: OffsetProps) -> NodeId {
    let OffsetProps {
        offset,
        direction,
        fit,
        follow_end,
        insets,
        jumps,
        on_change,
        children,
    } = props;
    // A scroll that shows how it goes is the browser's own here (`beui_core_html::jump`).
    let _ = jumps;
    let node = create("Offset", "div");
    for (property, value) in [
        ("display", "flex"),
        ("overflow", "hidden"),
        ("overflow-anchor", "none"),
        ("isolation", "isolate"),
    ] {
        set_style(node, property, Some(value.to_owned()));
    }
    append(node, children);
    set_placed_style(children, "flex-shrink", Some("0".to_owned()));
    let scroller = beui_core_html::scroll::scroller(node, children, on_change);
    let held = scroller.clone();
    bind(direction, move |direction| {
        held.set_direction(direction);
        set_style(
            node,
            "flex-direction",
            Some(css::flex_direction(direction).to_owned()),
        );
        let (fill, other) = match direction {
            Direction::Horizontal => ("min-width", "min-height"),
            Direction::Vertical => ("min-height", "min-width"),
        };
        set_placed_style(children, fill, fit.then(|| "100%".to_owned()));
        set_placed_style(children, other, None);
    });
    let held = scroller.clone();
    bind(insets, move |insets| held.set_insets(insets));
    let held = scroller.clone();
    bind(follow_end, move |follows| held.set_follows_end(follows));
    bind(offset, move |offset| scroller.set_offset(offset));
    node
}
