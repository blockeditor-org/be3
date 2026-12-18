use crate::components::layers::LayersProps;
use beui_core::current::with_document;
use beui_core::document::Document;
use beui_types::NodeId;

pub(crate) fn layers(props: LayersProps) -> NodeId {
    let LayersProps { children } = props;
    let layers = with_document(Document::create_layers);
    children.mount(layers);
    layers.id()
}
