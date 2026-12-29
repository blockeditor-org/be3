use crate::components::layers::LayersProps;
use crate::reactive::NodeId;
use beui_core_html::document::{create, set_attribute, set_insets, set_style};
use beui_core_html::insets::Role;
use beui_core_html::tree::{LayersKind, host};

pub(crate) fn layers(props: LayersProps) -> NodeId {
    let LayersProps { children, apart } = props;
    if apart {
        let overlays = create("Overlays", "div");
        // No box, so no size, and no gap in a list.
        set_style(overlays, "display", Some("contents".to_owned()));
        set_insets(overlays, Role::Apart);
        children.mount(host::<LayersKind>(overlays));
        return overlays;
    }
    let layers = create("Layers", "div");
    set_attribute(layers, "class", Some("beui-layers".to_owned()));
    set_style(layers, "display", Some("grid".to_owned()));
    set_style(
        layers,
        "grid-template",
        Some("minmax(0, 1fr) / minmax(0, 1fr)".to_owned()),
    );
    set_insets(layers, Role::Passes);
    children.mount(host::<LayersKind>(layers));
    layers
}
