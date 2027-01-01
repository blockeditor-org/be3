use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::scroll::ROWS_MISSING;
use beui_html::Node;
use beui_tree::reactive::{
    ComponentContext, Get, IntoSlotHost, LazyChild, Prop, Reader, ScopeContext, Set, Signal,
    SlotHost, SlotId, create_effect, create_signal, current_component,
};
use beui_types::insets::{CLEAR_BOTTOM, CLEAR_LEFT, CLEAR_RIGHT, CLEAR_TOP};
pub use beui_types::node::BuildsNode;
use beui_types::node::{CoreHooks, install_core_hooks};
pub use beui_types::tree::{
    BareChild, CanvasKind, FromPlaced, GridKind, LayersKind, ListKind, Placed, PlacedItem,
};
use beui_types::{Align, Direction, ItemSize, Sizing, Sticky};

use crate::css::px;
use crate::document::{self, element, placed_element, set_placed_style};
use crate::node::{NodeId, NodeRef};

#[derive(Default)]
struct NodeBindings {
    target: Cell<Option<NodeId>>,
    states: RefCell<Vec<Box<dyn Any>>>,
    accessibility: RefCell<Option<accesskit::Node>>,
    rank: Cell<u64>,
    placed: RefCell<Option<Signal<bool>>>,
    node: RefCell<Option<NodeRef>>,
}

fn bindings() -> Rc<NodeBindings> {
    current_component().extension::<NodeBindings>()
}

pub fn component_node() -> NodeRef {
    let bindings = bindings();
    if let Some(node) = bindings.node.borrow().as_ref() {
        return *node;
    }
    let node = NodeRef::new();
    if let Some(target) = bindings.target.get() {
        node.fill(target);
    }
    bindings.node.replace(Some(node));
    node
}

pub fn component_placed() -> Reader<bool> {
    let bindings = bindings();
    if let Some(target) = bindings.target.get() {
        return crate::frame::watch_placed(target).into();
    }
    if let Some(placed) = bindings.placed.borrow().as_ref() {
        return placed.read_only().into();
    }
    let placed = create_signal(false);
    bindings.placed.replace(Some(placed));
    placed.read_only().into()
}

pub fn set_component_state<T: 'static>(state: T) {
    let bindings = bindings();
    match bindings.target.get() {
        Some(target) => document::set_state(target, Box::new(state)),
        None => bindings.states.borrow_mut().push(Box::new(state)),
    }
}

pub fn accessibility_reference(node: NodeId) -> accesskit::NodeId {
    accesskit::NodeId(node.key())
}

pub fn component_accessibility(node: Prop<accesskit::Node>) {
    let bindings = bindings();

    create_effect(move || {
        let node = node.get();
        match bindings.target.get() {
            Some(target) => document::set_accessibility(target, node, bindings.rank.get()),
            None => {
                bindings.accessibility.replace(Some(node));
            }
        }
    });
}

fn finish_component(root: NodeId, component: &ComponentContext, scope: &ScopeContext) {
    let Some(bindings) = component.find_extension::<NodeBindings>() else {
        return;
    };
    bindings.target.set(Some(root));
    bindings.rank.set(component.finish_order());
    if let Some(node) = bindings.node.borrow().as_ref() {
        node.fill(root);
    }
    if let Some(placed) = bindings.placed.take() {
        let watched = crate::frame::watch_placed(root);
        scope.run(|| create_effect(move || placed.set(watched.get())));
    }
    for state in bindings.states.take() {
        document::set_state(root, state);
    }
    if let Some(node) = bindings.accessibility.take() {
        document::set_accessibility(root, node, bindings.rank.get());
    }
}

pub(crate) fn install_hooks() {
    install_core_hooks(CoreHooks {
        fill_ref: document::fill_ref,
        finish_component,
        create_host,
    });
}

/// A host node (`create_host`): a `display: contents` element holding the one child control
/// flow swaps, passing its placed styles on to that child, so a fraction width or a grid span
/// set on the host reaches what it holds.
fn create_host(child: LazyChild<NodeId>) -> NodeId {
    let host = document::create("Host", "div");
    document::make_host(host);
    document::set_insets(host, crate::insets::Role::Passes);
    let slot: Rc<dyn SlotHost<NodeId>> = Rc::new(HostSlot {
        host,
        inner: node_host(host),
    });
    child.mount_in(slot);
    host
}

struct HostSlot {
    host: NodeId,
    inner: Rc<dyn SlotHost<NodeId>>,
}

impl SlotHost<NodeId> for HostSlot {
    fn append(&self, stored: NodeId) {
        document::set_host_child(self.host, Some(stored));
        self.inner.append(stored);
    }

    fn open(&self) -> SlotId {
        self.inner.open()
    }

    fn fill(&self, slot: SlotId, items: Vec<NodeId>) {
        document::set_host_child(self.host, items.first().copied());
        self.inner.fill(slot, items);
    }
}

pub trait ParentKind: beui_types::tree::ParentKind {
    fn place(parent: NodeId, child: NodeId, data: Self::Data);
}

struct ElementHost<P> {
    parent: NodeId,
    inner: Rc<dyn SlotHost<Node>>,
    kind: std::marker::PhantomData<fn() -> P>,
}

fn elements(nodes: Vec<NodeId>) -> Vec<Node> {
    nodes.into_iter().filter_map(placed_element).collect()
}

impl<P: ParentKind> SlotHost<Placed<P>> for ElementHost<P> {
    fn store(&self, child: Placed<P>) -> PlacedItem<P> {
        let Placed { node, data } = child;
        let parent = self.parent;
        let initial = data.get_untracked();
        match data {
            Prop::Static(data) => P::place(parent, node, data),
            Prop::Dynamic(read) => {
                create_effect(move || P::place(parent, node, read.get()));
            }
        }
        PlacedItem {
            node,
            data: initial,
        }
    }

    fn append(&self, stored: PlacedItem<P>) {
        if let Some(element) = placed_element(stored.node) {
            self.inner.append(element);
            crate::insets::changed();
        }
    }

    fn open(&self) -> SlotId {
        self.inner.open()
    }

    fn fill(&self, slot: SlotId, items: Vec<PlacedItem<P>>) {
        self.inner.fill(
            slot,
            elements(items.into_iter().map(|item| item.node).collect()),
        );
        crate::insets::changed();
    }
}

pub fn host<P: ParentKind>(parent: NodeId) -> Rc<dyn SlotHost<Placed<P>>> {
    let element = element(parent).expect("a parent is built before its children");
    Rc::new(ElementHost::<P> {
        parent,
        inner: IntoSlotHost::<Node>::into_slot_host(&element),
        kind: std::marker::PhantomData,
    })
}

pub type ListItem = Placed<ListKind>;

fn align_css(align: Align) -> &'static str {
    match align {
        Align::Start => "start",
        Align::Center => "center",
        Align::End => "end",
        Align::Stretch => "stretch",
        Align::Baseline => "baseline",
    }
}

/// A sticky item's `z-index`: over what scrolls under it, raised by its component or by its caret
/// handles (`beui_types::text::handles_rise`) or not.
const STICKY_RISE: u8 = 3;

impl ParentKind for ListKind {
    fn place(parent: NodeId, child: NodeId, sizing: Sizing) {
        let (min, max) = match document::direction(parent) {
            Direction::Horizontal => ("min-width", "max-width"),
            Direction::Vertical => ("min-height", "max-height"),
        };
        let flex = match sizing.size {
            ItemSize::Intrinsic => format!("0 {} auto", sizing.shrink),
            ItemSize::Fixed(length) => format!("0 {} {}", sizing.shrink, px(length)),
            // Without a least length it takes what it holds on a line of a wrapping list, and
            // shrinks only where it is alone on one too short for it.
            ItemSize::Grow(share) if sizing.min <= 0.0 && document::wraps(parent) => {
                format!("{share} 1 auto")
            }
            ItemSize::Grow(share) => format!("{share} {} 0%", sizing.shrink),
        };
        set_placed_style(child, "flex", Some(flex));
        let held_at_content = sizing.size == ItemSize::Intrinsic && sizing.shrink <= 0.0;
        set_placed_style(
            child,
            min,
            match sizing.whole {
                true => Some("auto".to_owned()),
                false => (sizing.min > 0.0 || !held_at_content).then(|| px(sizing.min)),
            },
        );
        set_placed_style(child, max, sizing.max.is_finite().then(|| px(sizing.max)));
        set_placed_style(
            child,
            "align-self",
            sizing.align.map(|align| align_css(align).to_owned()),
        );
        let edges = match document::direction(parent) {
            Direction::Horizontal => [("left", CLEAR_LEFT), ("right", CLEAR_RIGHT)],
            Direction::Vertical => [("top", CLEAR_TOP), ("bottom", CLEAR_BOTTOM)],
        };
        // A wrapping list sticks nothing, as natively.
        let sticky = sizing.sticky.filter(|_| !document::wraps(parent));
        let sticks = sticky.is_some();
        set_placed_style(child, "position", sticks.then(|| "sticky".to_owned()));
        for (to, (side, clear)) in [Sticky::Start, Sticky::End].into_iter().zip(edges) {
            let at = (sticky == Some(to)).then(|| format!("var({clear}, 0px)"));
            set_placed_style(child, side, at);
        }
        set_placed_style(child, "z-index", sticks.then(|| STICKY_RISE.to_string()));
        // What an `Offset` reads, which anchors itself, and what the browser does.
        let missing = sizing.rows_missing;
        set_placed_style(child, ROWS_MISSING, missing.then(|| "1".to_owned()));
        set_placed_style(child, "overflow-anchor", missing.then(|| "none".to_owned()));
    }
}

impl ParentKind for GridKind {
    fn place(_parent: NodeId, child: NodeId, span: usize) {
        document::set_span(child, span);
        set_placed_style(
            child,
            "grid-column",
            (span > 1).then(|| format!("span {span}")),
        );
    }
}

impl ParentKind for LayersKind {
    fn place(_parent: NodeId, child: NodeId, _: ()) {
        set_placed_style(child, "grid-area", Some("1 / 1".to_owned()));
        // What is raised in a layer stays in it, as natively.
        set_placed_style(child, "isolation", Some("isolate".to_owned()));
    }
}

impl ParentKind for CanvasKind {
    fn place(parent: NodeId, child: NodeId, _: ()) {
        crate::canvas::place(parent, child);
    }
}

pub struct FitKind;

impl beui_types::tree::ParentKind for FitKind {
    type Data = ();
}

impl ParentKind for FitKind {
    fn place(_parent: NodeId, _child: NodeId, _: ()) {}
}

impl BareChild for FitKind {
    fn bare() {}
}

pub struct TextKind;

impl beui_types::tree::ParentKind for TextKind {
    type Data = crate::text::TextSlot;
}

impl ParentKind for TextKind {
    fn place(_parent: NodeId, _child: NodeId, _slot: crate::text::TextSlot) {}
}

struct NodeHost {
    inner: Rc<dyn SlotHost<Node>>,
}

impl SlotHost<NodeId> for NodeHost {
    fn append(&self, stored: NodeId) {
        if let Some(element) = placed_element(stored) {
            self.inner.append(element);
            crate::insets::changed();
        }
    }

    fn open(&self) -> SlotId {
        self.inner.open()
    }

    fn fill(&self, slot: SlotId, items: Vec<NodeId>) {
        self.inner.fill(slot, elements(items));
        crate::insets::changed();
    }
}

pub fn node_host(parent: NodeId) -> Rc<dyn SlotHost<NodeId>> {
    let element = element(parent).expect("a parent is built before its children");
    Rc::new(NodeHost {
        inner: IntoSlotHost::<Node>::into_slot_host(&element),
    })
}
