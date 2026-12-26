//! What a core says about its open layers, for the component that owns the layer policy
//! (unstyled's). A core reports and keeps mechanisms; it never decides which layer closes
//! (projects/be3/guides/beui/overlays.md).

use crate::contract::{Active, Backend};
use crate::reactive::{Callback, NodeId, ReadSignal};
use crate::types::{LayerReport, OpenLayer};

/// Hands the document's layer listener back, and Escape while the focus is in no open layer
/// (each layer hears its own through `Overlay`'s `on_escape`). The listener says whether it
/// took what it heard. One per document: setting it again replaces it.
pub fn set_layer_listener(listener: Callback<LayerReport, bool>) {
    Active::set_layer_listener(listener);
}

/// Whether the layer listener takes back now: the window then tells the platform it handles
/// back (Android's back, the browser's history entry).
pub fn set_wants_back(wants: bool) {
    Active::set_wants_back(wants);
}

/// The open layers, bottom to top: a query for when a report is heard (O(n²) on the web), not
/// for anything run per frame.
pub fn open_layers() -> Vec<OpenLayer> {
    Active::open_layers()
}

/// The open layer `node` is in, `None` for the document's own content.
pub fn layer_containing(node: NodeId) -> Option<NodeId> {
    Active::layer_containing(node)
}

/// Changes each time a layer opens, closes, is raised or changes how it stacks or blocks: what
/// a listener deciding over `open_layers` and `layer_containing` tracks, so it never polls.
pub fn revision() -> ReadSignal<u64> {
    Active::layers_revision()
}

/// Whether `node` is shown in the document now: not in kept-alive content nothing shows, nor in
/// a closed layer. Kept-alive content showing or hiding, or a portal moving a node, is no layer
/// change and does not move `revision()`: a listener tracks kept content with `kept_shown()`
/// where what it watches was made.
pub fn node_shown(node: NodeId) -> bool {
    Active::node_shown(node)
}
