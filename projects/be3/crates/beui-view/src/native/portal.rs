use crate::components::portal::PortalProps;
use crate::reactive::Get;
use crate::reactive::create_binding;
use crate::reactive::on_cleanup;
use beui_core::current::with_document;
use beui_core::document::Document;
use beui_types::NodeId;

pub(crate) fn portal(props: PortalProps) -> NodeId {
    let PortalProps { node } = props;
    let portal = with_document(Document::create_portal);
    create_binding(move || {
        let node = node.get();
        with_document(|document| document.set_portal_child(portal, node));
    });
    on_cleanup(move || {
        beui_core::current::try_with_document(|document| document.set_portal_child(portal, None));
    });
    portal.id()
}
