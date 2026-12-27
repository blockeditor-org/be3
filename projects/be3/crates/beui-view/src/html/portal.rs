use crate::components::portal::PortalProps;
use crate::reactive::NodeId;
use crate::reactive::on_cleanup;
use beui_core_html::document::{create, set_insets, set_style};
use beui_core_html::insets::Role;

use super::bind;

pub(crate) fn portal(props: PortalProps) -> NodeId {
    let PortalProps { node } = props;
    let element = create("Portal", "div");
    set_style(element, "display", Some("grid".to_owned()));
    set_style(
        element,
        "grid-template",
        Some("minmax(0, 1fr) / minmax(0, 1fr)".to_owned()),
    );
    set_insets(element, Role::Passes);
    let portal = beui_core_html::portal::portal(element);
    let held = portal.clone();
    bind(node, move |node| held.hold(node));
    on_cleanup(move || portal.release());
    element
}
