use crate::components::layers::LayersProps;
use beui_core::current::with_document;
use beui_types::NodeId;

pub(crate) fn layers(props: LayersProps) -> NodeId {
    let LayersProps { children, apart } = props;
    let layers = with_document(|document| document.create_layers(apart));
    children.mount(layers);
    layers.id()
}
