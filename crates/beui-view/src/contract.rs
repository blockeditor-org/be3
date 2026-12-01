//! The contract between beui-view's shared components and a core: what each core must
//! give to build the base nodes. A component builds its node's props from its `Prop`s and
//! hands them to [`Active`], the core this build chose (`--cfg beui_html`), so a change to
//! a node's props, or a core missing a node, fails to compile on both cores at once.

use crate::components::drawing::DrawingProps;
use crate::components::frame::FrameProps;
use crate::components::grid::GridProps;
use crate::components::layers::LayersProps;
use crate::components::list::ListProps;
use crate::components::offset::OffsetProps;
use crate::components::portal::PortalProps;
use crate::components::replica::ReplicaProps;
use crate::components::root::{Root, RootProps};
use crate::components::text::{TextItem, TextItemProps, TextProps};
use crate::components::virtual_list::VirtualListProps;
use crate::components::canvas::{CanvasItem, CanvasItemProps, CanvasProps};
use crate::reactive::NodeId;
use std::hash::Hash;

/// One method per base node, each taking that node's props and returning the node it
/// built in the current document.
pub(crate) trait Core {
    fn frame(props: FrameProps) -> NodeId;
    fn list(props: ListProps) -> NodeId;
    /// An empty node a `Spacer` places in a list.
    fn spacer() -> NodeId;
    fn layers(props: LayersProps) -> NodeId;
    fn grid(props: GridProps) -> NodeId;
    fn offset(props: OffsetProps) -> NodeId;
    fn drawing(props: DrawingProps) -> NodeId;
    fn text(props: TextProps) -> NodeId;
    /// A node placed in a text's flow, and what the text keeps beside it.
    fn text_item(props: TextItemProps) -> TextItem;
    fn canvas(props: CanvasProps) -> NodeId;
    /// A node placed on a canvas, and what the canvas keeps beside it.
    fn canvas_item(props: CanvasItemProps) -> CanvasItem;
    fn virtual_list<K: Clone + Hash + Eq + 'static>(props: VirtualListProps<K>) -> NodeId;
    fn portal(props: PortalProps) -> NodeId;
    fn replica(props: ReplicaProps) -> NodeId;
    fn root(props: RootProps) -> Root;

    /// Sorts `nodes` into document order: each before what it holds, and siblings in the
    /// order their parent places them (natively the retained tree, on HTML the page's
    /// elements). Nodes not in the document go last, in the order given.
    fn sort_in_document_order(nodes: &mut [NodeId]);
}

#[cfg(not(beui_html))]
pub(crate) type Active = crate::core::Native;
#[cfg(beui_html)]
pub(crate) type Active = crate::core::Html;
