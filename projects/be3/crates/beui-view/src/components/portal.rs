use crate::contract::{Active, Backend};
use crate::reactive::NodeId;
use crate::reactive::Prop;
use crate::reactive::component;

#[component]
pub fn Portal(#[prop(default = None)] node: Prop<Option<NodeId>>) -> NodeId {
    Active::portal(PortalProps { node })
}

/// What a core is handed to build a [`Portal`].
pub(crate) struct PortalProps {
    pub(crate) node: Prop<Option<NodeId>>,
}
