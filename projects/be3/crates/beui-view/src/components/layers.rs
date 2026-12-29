use crate::contract::{Active, Backend};
use crate::reactive::Children;
use crate::reactive::NodeId;
use crate::reactive::component;
pub use crate::types::tree::Layer;

/// Lays every child over the same box, sized to the largest, later children on top.
/// Pointer input reaches only the topmost catcher under the pointer (and the catchers
/// around it), never one in a layer beneath.
#[component]
pub fn Layers(children: Children<Layer>) -> NodeId {
    Active::layers(LayersProps {
        children,
        apart: false,
    })
}

/// Holds overlays and windows alone, for a component that shows in one of several: like a bare
/// `Overlay` it takes no place where it is built, and no spacing in a list.
#[component]
pub fn Overlays(children: Children<Layer>) -> NodeId {
    Active::layers(LayersProps {
        children,
        apart: true,
    })
}

/// What a core is handed to build a [`Layers`] or an [`Overlays`].
pub(crate) struct LayersProps {
    pub(crate) children: Children<Layer>,
    /// Whether all it holds shows elsewhere (`Overlays`).
    pub(crate) apart: bool,
}
