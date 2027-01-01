//! The contract between beui-view's shared components and a core: what each core must
//! give to build the base nodes and answer about them. A component builds its node's props from its `Prop`s and
//! hands them to [`Active`], the core this build chose (`--cfg beui_html`), so a change to
//! a node's props, or a core missing a node, fails to compile on both cores at once.

use crate::actions_host::RunRequested;
use crate::components::canvas::{CanvasItem, CanvasItemProps, CanvasProps};
use crate::components::drawing::DrawingProps;
use crate::components::frame::FrameProps;
use crate::components::grid::GridProps;
use crate::components::interactive::InteractiveProps;
use crate::components::layers::LayersProps;
use crate::components::list::ListProps;
use crate::components::offset::OffsetProps;
use crate::components::overlay::OverlayProps;
use crate::components::portal::PortalProps;
use crate::components::replica::ReplicaProps;
use crate::components::root::{Root, RootProps};
use crate::components::text::{TextItem, TextItemProps, TextProps};
use crate::components::virtual_list::VirtualListProps;
use crate::reactive::Callback;
use crate::reactive::NodeId;
use crate::reactive::ReadSignal;
use crate::reactive::{KeyAt, KeyEvent};
use crate::types::input::KeyChord;
use crate::types::{ActionGroup, KeyPhase, WindowId};
use crate::types::{CaretHandle, Color, OffsetMove, Rect, ScrollPosition};
use crate::types::{LayerReport, OpenLayer};
use std::any::Any;
use std::hash::Hash;
use std::ops::Range;
use std::rc::{Rc, Weak};

/// One method per base node, each taking that node's props and returning what its component
/// returns (the node it built in the current document, or that node with what its parent
/// keeps beside it), then the node services both cores give. The name differs from the public
/// `beui::Core` enum, which says which core a build chose.
pub(crate) trait Backend: ActionsHost {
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
    fn interactive(props: InteractiveProps) -> NodeId;
    fn overlay(props: OverlayProps) -> NodeId;
    fn portal(props: PortalProps) -> NodeId;
    fn replica(props: ReplicaProps) -> NodeId;
    fn root(props: RootProps) -> Root;

    /// Sorts `nodes` into document order: each before what it holds, and siblings in the
    /// order their parent places them (natively the retained tree, on HTML the page's
    /// elements). Nodes not in the document go last, in the order given.
    fn sort_in_document_order(nodes: &mut [NodeId]);

    /// Hands the document's layer listener what its layers hear as a whole: back, and Escape
    /// with the focus in no layer. A core reports facts and decides nothing.
    fn set_layer_listener(listener: Callback<LayerReport, bool>);
    /// Whether the layer listener takes back now, which the window tells the platform.
    fn set_wants_back(wants: bool);
    /// The open layers, bottom to top.
    fn open_layers() -> Vec<OpenLayer>;
    /// The open layer `node` is in, `None` for the document's own content.
    fn layer_containing(node: NodeId) -> Option<NodeId>;
    /// Whether `node` is shown in the document now, not in content nothing shows.
    fn node_shown(node: NodeId) -> bool;
    /// Changes each time a layer opens, closes, is raised or changes how it stacks or blocks.
    fn layers_revision() -> ReadSignal<u64>;

    /// Where `node` was laid out in what moves it (`measure::measure`).
    fn measure(node: NodeId) -> ReadSignal<Option<Rect>>;
    /// Where `node` is in its window (`measure::window_rect`).
    fn window_rect(node: NodeId) -> Option<Rect>;
    /// The part of it nothing around it cuts off (`measure::visible_rect`).
    fn visible_rect(node: NodeId) -> Option<Rect>;
    /// `window_rect`, tracked (`measure::follow_window_rect`).
    fn follow_window_rect(node: NodeId) -> Option<Rect>;

    // What `nodes::TreeNode` asks of a node; its doc says what each does.
    fn node_exists(node: NodeId) -> bool;
    fn node_children(node: NodeId) -> Vec<NodeId>;
    fn node_focus(node: NodeId);
    fn node_focus_into(node: NodeId);
    fn node_keep_row(node: NodeId, kept: bool);
    fn node_focus_is_within(node: NodeId) -> bool;
    fn node_focus_pending_within(node: NodeId) -> bool;
    fn node_focusables_within(node: NodeId) -> Vec<NodeId>;
    fn node_tab_stops_within(node: NodeId) -> Vec<NodeId>;
    fn node_raise_overlay(node: NodeId);
    fn node_close_overlay(node: NodeId);
    fn node_is_overlay_open(node: NodeId) -> bool;
    fn node_reveal(node: NodeId);
    fn node_reveal_part(node: NodeId, part: crate::types::Rect);
    fn node_first_offset_within(node: NodeId) -> Option<NodeId>;
    fn node_offset(node: NodeId) -> Option<f32>;
    fn node_scroll_position(node: NodeId) -> Option<ScrollPosition>;
    fn node_enclosing_scroll(node: NodeId) -> Option<ScrollPosition>;
    fn node_offsets_around(node: NodeId) -> Vec<NodeId>;
    fn node_drive_offset(node: NodeId, value: f32, how: OffsetMove);
    fn node_offset_to_end(node: NodeId, how: OffsetMove);
    fn node_on_steer(node: NodeId, handler: impl FnMut(()) + 'static);
    fn node_row_offset<K: Clone + Hash + Eq + 'static>(node: NodeId, key: &K) -> Option<f32>;
    fn node_texts_within(node: NodeId) -> Vec<NodeId>;
    fn node_text(node: NodeId) -> String;
    fn node_set_text_selection(node: NodeId, selection: Option<(Range<usize>, Color)>);
    fn node_set_text_selection_handles(node: NodeId, handles: Vec<(usize, CaretHandle, Color)>);
}

/// What the action registry (`crate::actions`) asks of a document, which each core answers its
/// own way: the focus path, the view with the keyboard and which window hosts which, listening for keys,
/// running requested actions, publishing groups and intercepted keys, and the document's scope.
/// `crate::actions_host` reaches the active core's.
pub(crate) trait ActionsHost {
    /// The focused node and its ancestors, innermost first.
    fn focus_ancestry() -> Vec<NodeId>;
    /// Whether `window` is of the view that has the keyboard.
    fn in_key_view(window: WindowId) -> bool;
    /// Whether both windows are of one view.
    fn in_one_view(one: WindowId, other: WindowId) -> bool;
    /// Which window hosts which, as (hosted, host) pairs.
    fn window_hosts() -> Vec<(WindowId, WindowId)>;
    /// The focused node, as it changes.
    fn watch_focused() -> ReadSignal<Option<NodeId>>;
    /// Which window hosts which, as it changes; None where a core has no such windows.
    fn watch_window_hosts() -> Option<ReadSignal<Vec<(WindowId, WindowId)>>>;
    /// Listens for keys at `at` in `phase` for as long as `handler` lives.
    fn listen_keys(at: KeyAt, phase: KeyPhase, handler: Weak<dyn Fn(KeyEvent) -> bool>);
    /// Registers `run` to run the actions the document is asked for, as long as what it
    /// answers is held.
    fn register(run: Rc<RunRequested>) -> Rc<dyn Any>;
    /// A function that publishes this frame's action groups to the document.
    fn publish_actions() -> Box<dyn Fn(Vec<ActionGroup>)>;
    /// A function that sets the key chords the document takes before anything focused sees them.
    fn intercepted_keys() -> Box<dyn Fn(Vec<KeyChord>)>;
    /// Runs `run` in the document's reactive scope.
    fn in_document_scope(run: Box<dyn FnOnce()>);
}

#[cfg(not(beui_html))]
pub(crate) type Active = crate::core::Native;
#[cfg(beui_html)]
pub(crate) type Active = crate::core::Html;
