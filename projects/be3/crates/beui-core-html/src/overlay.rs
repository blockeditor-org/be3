use be_lib_stable_hash::HashMap;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use beui_tree::reactive::Callback;
#[cfg(target_arch = "wasm32")]
use beui_types::layer::{StackKey, stack_key};
use beui_types::{Color, InertBelow, LayerLevel, Placement, Rect};

use crate::css::px;
use crate::document::{set_attribute, set_style, style_value};
use crate::node::{NodeId, NodeRef};

pub use beui_types::layer::OverlayAnchor;

const PLACED: [&str; 12] = [
    "position-anchor",
    "position-area",
    "position-try-fallbacks",
    "top",
    "left",
    "right",
    "bottom",
    "translate",
    "width",
    "height",
    "max-width",
    "max-height",
];

thread_local! {
    static LAYERS: RefCell<HashMap<NodeId, Weak<Layer>>> = RefCell::default();
    static OPEN: RefCell<Vec<Weak<Layer>>> = RefCell::default();
    static NEXT: Cell<u32> = const { Cell::new(0) };
    static INERT: RefCell<HashMap<NodeId, usize>> = RefCell::default();
    /// Bumped each time the layers change (`layers_revision`).
    static REVISION: beui_reactive::OwnedSignal<u64> = beui_reactive::OwnedSignal::new(0);
}

/// Changes each time a layer opens, closes, is raised or changes how it stacks or blocks.
pub fn layers_revision() -> beui_reactive::ReadSignal<u64> {
    REVISION.with(|revision| revision.read_only())
}

fn publish_layers() {
    forget_stacked();
    REVISION.with(|revision| {
        use beui_reactive::Set;
        revision.update(|revision| *revision += 1);
    });
}

fn make_inert(node: NodeId, inert: bool) {
    let shown = INERT.with(|held| {
        let mut held = held.borrow_mut();
        let count = held.entry(node).or_default();
        match inert {
            true => *count += 1,
            false => *count = count.saturating_sub(1),
        }
        let shown = *count > 0;
        if !shown {
            held.remove(&node);
        }
        shown
    });
    set_attribute(node, "inert", shown.then(String::new));
}

pub struct Parts {
    pub host: NodeId,
    pub dialog: NodeId,
    pub proxy: NodeId,
    pub beak: NodeId,
}

/// How an open layer treats input, from the mechanisms it was given: whether it takes input,
/// and what it makes inert beneath it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LayerKind {
    Inert,
    Pass,
    BlocksParent,
    BlocksAll,
}

impl LayerKind {
    pub fn of(inert_below: InertBelow, takes_input: bool) -> LayerKind {
        match (takes_input, inert_below) {
            (false, _) => LayerKind::Inert,
            (true, InertBelow::Nothing) => LayerKind::Pass,
            (true, InertBelow::Owner) => LayerKind::BlocksParent,
            (true, InertBelow::Everything) => LayerKind::BlocksAll,
        }
    }
}

pub struct Layer {
    parts: Parts,
    name: String,
    anchor: RefCell<OverlayAnchor>,
    placement: Cell<Placement>,
    inert_below: Cell<InertBelow>,
    takes_input: Cell<bool>,
    /// The node in its content that shuts presses out, on a layer that then takes no input.
    shuts_out: Cell<Option<NodeId>>,
    /// The nodes in its content that alone take the pointer, if it is in pieces.
    pieces: RefCell<Option<Vec<NodeId>>>,
    /// Whether it is on its way out: told what shuts presses out, be it built or not.
    leaves: Cell<bool>,
    level: Cell<LayerLevel>,
    contains_focus: Cell<bool>,
    trigger: Cell<Option<NodeRef>>,
    pointer: Option<NodeRef>,
    reach: Cell<f32>,
    wanted: Cell<bool>,
    /// Hears Escape while the focus is in it, and says whether it took it: a report.
    on_escape: Cell<Callback<(), bool>>,
    /// Hears a press outside it, and whether it fell on its trigger: a report.
    on_press_outside: Cell<Callback<bool>>,
    inert: Cell<Option<NodeId>>,
    #[cfg(target_arch = "wasm32")]
    shown_modal: Cell<bool>,
    #[cfg(target_arch = "wasm32")]
    web: RefCell<web::Held>,
}

/// A layer for `parts`. Nested layers go with the layer they sit in, which the browser does
/// itself, so nothing reports a close with the parent (`_closed_with_parent`).
pub fn layer(
    parts: Parts,
    pointer: Option<NodeRef>,
    _closed_with_parent: Callback<()>,
) -> Rc<Layer> {
    let index = NEXT.with(|next| next.replace(next.get() + 1));
    set_attribute(parts.dialog, "class", Some("beui-overlay".to_owned()));
    set_attribute(parts.dialog, "role", Some("generic".to_owned()));
    set_style(parts.host, "display", Some("contents".to_owned()));
    crate::document::set_insets(parts.host, crate::insets::Role::Apart);
    for (property, value) in [
        ("position", "fixed"),
        ("opacity", "0"),
        ("pointer-events", "none"),
    ] {
        set_style(parts.proxy, property, Some(value.to_owned()));
    }
    set_attribute(parts.beak, "class", Some("beui-beak".to_owned()));
    set_attribute(parts.beak, "hidden", Some(String::new()));
    let layer = Rc::new(Layer {
        name: format!("--beui-overlay-{index}"),
        parts,
        anchor: RefCell::default(),
        placement: Cell::new(Placement::BELOW_START),
        inert_below: Cell::new(InertBelow::Everything),
        takes_input: Cell::new(true),
        shuts_out: Cell::new(None),
        pieces: RefCell::default(),
        leaves: Cell::new(false),
        level: Cell::new(LayerLevel::Normal),
        contains_focus: Cell::new(true),
        trigger: Cell::new(None),
        pointer,
        reach: Cell::new(0.0),
        wanted: Cell::new(false),
        on_escape: Cell::new(Callback::empty()),
        on_press_outside: Cell::new(Callback::empty()),
        inert: Cell::new(None),
        #[cfg(target_arch = "wasm32")]
        shown_modal: Cell::new(false),
        #[cfg(target_arch = "wasm32")]
        web: RefCell::default(),
    });
    LAYERS.with(|held| {
        let mut held = held.borrow_mut();
        held.retain(|_, layer| layer.strong_count() > 0);
        held.insert(layer.parts.host, Rc::downgrade(&layer));
    });
    let pass = Rc::clone(&layer);
    crate::frame::on_layout(Rc::new(move || pass.lay_out()));
    layer
}

pub fn find(node: NodeId) -> Option<Rc<Layer>> {
    LAYERS.with(|held| held.borrow().get(&node).and_then(Weak::upgrade))
}

#[cfg(target_arch = "wasm32")]
fn open_layers() -> Vec<Rc<Layer>> {
    OPEN.with(|open| {
        let mut open = open.borrow_mut();
        open.retain(|layer| layer.upgrade().is_some_and(|layer| layer.wanted.get()));
        open.iter().filter_map(Weak::upgrade).collect()
    })
}

#[cfg(target_arch = "wasm32")]
pub fn stacked_layers() -> Vec<(NodeId, Rect)> {
    stacked()
        .iter()
        .filter(|layer| layer.kind() != LayerKind::Inert)
        .filter_map(|layer| {
            Some((
                layer.parts.dialog,
                crate::measure::window_rect(layer.parts.dialog)?,
            ))
        })
        .collect()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn stacked_layers() -> Vec<(NodeId, Rect)> {
    Vec::new()
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    /// `stacked`, worked out once until the layers change or the next frame starts: each fact
    /// a listener asks for reads it, and working it out is quadratic in the open layers.
    static STACKED: RefCell<Option<Vec<Weak<Layer>>>> = const { RefCell::new(None) };
}

/// Forgets the order the layers stack in, to be worked out again when next asked: what changes
/// which dialog holds a layer (its content filled or emptied) calls it.
pub fn forget_stacked() {
    #[cfg(target_arch = "wasm32")]
    STACKED.with(|held| held.borrow_mut().take());
}

/// The open layers bottom first, in the order they stack.
#[cfg(target_arch = "wasm32")]
pub(crate) fn stacked() -> Vec<Rc<Layer>> {
    let held = STACKED.with(|held| {
        held.borrow()
            .as_ref()
            .map(|held| held.iter().filter_map(Weak::upgrade).collect::<Vec<_>>())
    });
    if let Some(held) = held {
        return held;
    }
    let order = stack_order();
    STACKED.with(|held| *held.borrow_mut() = Some(order.iter().map(Rc::downgrade).collect()));
    order
}

#[cfg(target_arch = "wasm32")]
/// The open layers in the order they stack, as natively: each by the chain of open layers it sits
/// in, outermost first, then itself. The chain's highest level comes first, so a popover inside
/// a dialog stacks with the dialog, above what the dialog is above; then, step by step along the
/// chain, a layer that blocks everything above one that doesn't, then the one opened later.
fn stack_order() -> Vec<Rc<Layer>> {
    let open = open_layers();
    let hosts: Vec<_> = open
        .iter()
        .map(|layer| crate::dom::element(layer.parts.host))
        .collect();
    let dialogs: Vec<_> = open
        .iter()
        .map(|layer| crate::dom::element(layer.parts.dialog))
        .collect();
    let within = |outer: usize, inner: usize| {
        outer != inner
            && matches!(
                (&dialogs[outer], &hosts[inner]),
                (Some(dialog), Some(host)) if dialog.contains(Some(host.as_ref()))
            )
    };
    let mut keyed: Vec<(StackKey<usize>, usize)> = (0..open.len())
        .map(|index| {
            let mut chain: Vec<(usize, usize)> = (0..open.len())
                .filter(|outer| within(*outer, index))
                .map(|outer| {
                    let depth = (0..open.len())
                        .filter(|other| within(*other, outer))
                        .count();
                    (depth, outer)
                })
                .collect();
            chain.sort();
            let outer = chain.into_iter().map(|(_, outer)| outer);
            let key = stack_key(outer.chain([index]).map(|at| {
                let blocks = open[at].inert_below.get() == InertBelow::Everything;
                (open[at].level.get(), blocks, at)
            }));
            (key, index)
        })
        .collect();
    keyed.sort();
    keyed
        .into_iter()
        .map(|(_, index)| Rc::clone(&open[index]))
        .collect()
}

impl Drop for Layer {
    fn drop(&mut self) {
        if let Some(held) = self.inert.take() {
            make_inert(held, false);
        }
        // A layer that goes while it is shown (its owner dropped it as it closed, before the
        // pass that hides it) gives the focus back as hiding it would, and is a layer change.
        #[cfg(target_arch = "wasm32")]
        web::let_go(self.web.get_mut());
        if self.wanted.get() {
            publish_layers();
        }
    }
}

fn anchor_name(node: NodeId) -> String {
    format!("--beui-anchor-{}-{}", node.index(), node.generation())
}

impl Layer {
    pub fn dialog(&self) -> NodeId {
        self.parts.dialog
    }

    /// How it treats input, from its mechanisms.
    pub fn kind(&self) -> LayerKind {
        LayerKind::of(self.inert_below.get(), self.takes_input())
    }

    /// Whether it takes input itself: a layer that only shuts presses out takes none.
    fn takes_input(&self) -> bool {
        self.takes_input.get() && !self.leaves.get()
    }

    pub fn host(&self) -> NodeId {
        self.parts.host
    }

    pub fn is_open(&self) -> bool {
        self.wanted.get()
    }

    pub fn blocks_all(&self) -> bool {
        self.kind() == LayerKind::BlocksAll
    }

    pub fn set_anchor(&self, anchor: OverlayAnchor) {
        *self.anchor.borrow_mut() = anchor;
        self.place();
        self.sync_inert();
    }

    pub fn set_placement(&self, placement: Placement) {
        self.placement.set(placement);
        self.place();
    }

    pub fn set_scrim(&self, scrim: Option<Color>) {
        set_style(
            self.parts.dialog,
            "--beui-scrim",
            scrim
                .filter(|scrim| !scrim.is_clear())
                .map(crate::css::color),
        );
    }

    pub fn set_inert_below(&self, inert_below: InertBelow) {
        self.inert_below.set(inert_below);
        self.kind_changed();
    }

    pub fn set_takes_input(&self, takes_input: bool) {
        self.takes_input.set(takes_input);
        self.kind_changed();
    }

    pub fn set_shuts_out(&self, node: Option<NodeRef>) {
        self.leaves.set(node.is_some());
        let node = node
            .and_then(|node| node.try_get())
            .and_then(crate::document::boxed);
        for (node, shuts) in [(self.shuts_out.replace(node), false), (node, true)] {
            if let Some(node) = node {
                set_attribute(node, "data-beui-shuts-out", shuts.then(String::new));
            }
        }
        self.kind_changed();
    }

    pub fn set_pieces(&self, pieces: Option<Vec<NodeRef>>) {
        let pieces = pieces.map(|pieces| {
            let pieces = pieces.iter().filter_map(NodeRef::try_get);
            pieces.filter_map(crate::document::boxed).collect()
        });
        let was = self.pieces.replace(pieces);
        let held = self.pieces.borrow();
        for (nodes, marked) in [(&was, false), (&*held, true)] {
            for node in nodes.iter().flatten() {
                set_attribute(*node, "data-beui-piece", marked.then(String::new));
            }
        }
        drop(held);
        self.kind_changed();
    }

    fn kind_changed(&self) {
        forget_stacked();
        let kind = self.kind();
        crate::back::layers_changed();
        publish_layers();
        let class = match kind {
            LayerKind::Inert => "beui-overlay beui-inert",
            _ if self.pieces.borrow().is_some() => "beui-overlay beui-pieces",
            _ => "beui-overlay",
        };
        set_attribute(self.parts.dialog, "class", Some(class.to_owned()));
        self.sync_attributes();
        self.sync_inert();
        crate::frame::request_frame();
    }

    pub fn set_level(&self, level: LayerLevel) {
        if self.level.replace(level) != level {
            forget_stacked();
            publish_layers();
        }
        crate::frame::request_frame();
    }

    pub fn set_contains_focus(&self, contains_focus: bool) {
        self.contains_focus.set(contains_focus);
    }

    /// The control that opens it: a press on it is left to it, so it toggles the layer.
    pub fn set_trigger(&self, trigger: Option<NodeRef>) {
        self.trigger.set(trigger);
    }

    pub fn set_on_escape(&self, on_escape: Callback<(), bool>) {
        self.on_escape.set(on_escape);
    }

    pub fn set_on_press_outside(&self, on_press_outside: Callback<bool>) {
        self.on_press_outside.set(on_press_outside);
    }

    /// Escape reported to it; whether it was taken.
    pub fn report_escape(&self) -> bool {
        self.on_escape.get().call(())
    }

    pub fn set_beak(&self, reach: f32) {
        self.reach.set(reach.max(0.0));
        self.place_beak();
    }

    pub fn show(&self, shown: bool) {
        if self.wanted.replace(shown) == shown {
            return;
        }
        if shown {
            let weak = self.weak();
            OPEN.with(|open| open.borrow_mut().push(weak));
        }
        forget_stacked();
        self.sync_attributes();
        self.sync_inert();
        self.place();
        crate::back::layers_changed();
        publish_layers();
        crate::frame::request_frame();
    }

    fn weak(&self) -> Weak<Layer> {
        find(self.parts.host).map_or_else(Weak::new, |layer| Rc::downgrade(&layer))
    }

    pub fn raise(&self) {
        let weak = self.weak();
        OPEN.with(|open| {
            let mut open = open.borrow_mut();
            open.retain(|layer| !std::ptr::eq(layer.as_ptr(), self));
            open.push(weak);
        });
        forget_stacked();
        #[cfg(target_arch = "wasm32")]
        {
            self.web.borrow_mut().shown = None;
        }
        crate::back::layers_changed();
        publish_layers();
        crate::frame::request_frame();
    }

    pub fn close(&self) {
        self.show(false);
    }

    fn sync_attributes(&self) {
        let dialog = self.parts.dialog;
        set_attribute(
            dialog,
            "popover",
            (!self.blocks_all()).then(|| "manual".to_owned()),
        );
        if !crate::frame::started() {
            set_attribute(dialog, "open", self.wanted.get().then(String::new));
        }
    }

    fn blocked(&self) -> Option<NodeId> {
        if !self.wanted.get() || self.kind() != LayerKind::BlocksParent {
            return None;
        }
        let blocked = match self.anchor.borrow().clone() {
            OverlayAnchor::Node(node) | OverlayAnchor::Pinned { node, .. } => node.try_get()?,
            OverlayAnchor::Point(_) | OverlayAnchor::Rect(_) | OverlayAnchor::Control(_) => {
                return None;
            }
        };
        let holds_layer = crate::document::element(blocked)
            .zip(crate::document::element(self.parts.host))
            .is_none_or(|(blocked, host)| blocked.find(&|node| node.is(&host)).is_some());
        (!holds_layer).then_some(blocked)
    }

    fn sync_inert(&self) {
        let blocked = self.blocked();
        let held = self.inert.replace(blocked);
        if held == blocked {
            return;
        }
        if let Some(held) = held {
            make_inert(held, false);
        }
        if let Some(blocked) = blocked {
            make_inert(blocked, true);
        }
    }

    fn anchor_target(&self) -> Option<String> {
        let anchor = self.anchor.borrow().clone();
        let rect = match anchor {
            OverlayAnchor::Node(node) => {
                let node = crate::document::boxed(node.try_get()?)?;
                let name = anchor_name(node);
                set_style(node, "anchor-name", Some(name.clone()));
                return Some(name);
            }
            OverlayAnchor::Point(point) => Rect::from_min_size(point, beui_types::Vec2::ZERO),
            OverlayAnchor::Rect(rect)
            | OverlayAnchor::Control(rect)
            | OverlayAnchor::Pinned { rect, .. } => rect,
        };
        let proxy = self.parts.proxy;
        set_style(proxy, "anchor-name", Some(self.name.clone()));
        set_style(proxy, "left", Some(px(rect.left())));
        set_style(proxy, "top", Some(px(rect.top())));
        set_style(proxy, "width", Some(px(rect.width())));
        set_style(proxy, "height", Some(px(rect.height())));
        Some(self.name.clone())
    }

    fn place(&self) {
        if !self.wanted.get() {
            return;
        }
        let name = self.anchor_target();
        let placement = self.placement.get();
        let styles = anchored_styles(placement, name.as_deref());
        for property in PLACED {
            // `measured` places a menu: leave where it put it, or each placing would move it
            // and ask for another frame.
            if measured_placement(placement) && matches!(property, "left" | "top") {
                continue;
            }
            let value = styles
                .iter()
                .find(|(name, _)| *name == property)
                .map(|(_, value)| value.clone());
            set_style(self.parts.dialog, property, value);
        }
        self.place_beak();
    }

    fn place_beak(&self) {
        let beak = self.parts.beak;
        let reach = self.reach.get();
        let shown = reach > 0.0
            && matches!(self.placement.get(), Placement::Beside { side, .. } if side.vertical());
        set_attribute(beak, "hidden", (!shown).then(String::new));
        if !shown {
            return;
        }
        let bubble = self.pointer.as_ref().and_then(NodeRef::try_get);
        let copied = |property: &str| bubble.and_then(|bubble| style_value(bubble, property));
        let size = reach * std::f32::consts::SQRT_2;
        set_style(beak, "--beui-beak", Some(px(size)));
        set_style(beak, "background-color", copied("background-color"));
        set_style(beak, "border", copied("outline"));
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn lay_out(&self) -> bool {
        let _ = (
            self.level.get(),
            self.contains_focus.get(),
            self.trigger.get(),
        );
        false
    }

    #[cfg(target_arch = "wasm32")]
    fn lay_out(&self) -> bool {
        web::lay_out(self)
    }
}

fn anchored_styles(placement: Placement, name: Option<&str>) -> Vec<(&'static str, String)> {
    let mut styles: Vec<(&'static str, String)> = Vec::new();
    let mut put = |property: &'static str, value: String| styles.push((property, value));
    match placement {
        Placement::Center => {
            put("top", "50%".to_owned());
            put("left", "50%".to_owned());
            put("translate", "-50% -50%".to_owned());
            put("max-width", "100vw".to_owned());
            put("max-height", "100vh".to_owned());
            return styles;
        }
        Placement::Fill | Placement::Edge(_) => {
            for side in ["top", "left", "right", "bottom"] {
                put(side, "0".to_owned());
            }
            put("width", "100vw".to_owned());
            put("height", "100vh".to_owned());
            return styles;
        }
        _ => {}
    }
    let Some(name) = name else {
        put("top", "0".to_owned());
        put("left", "0".to_owned());
        return styles;
    };
    put("position-anchor", name.to_owned());
    match placement {
        Placement::At => {
            put("top", "anchor(top)".to_owned());
            put("left", "anchor(left)".to_owned());
        }
        Placement::Over(inset) => {
            put("top", format!("calc(anchor(top) - {inset}px)"));
            put("left", format!("calc(anchor(left) - {inset}px)"));
        }
        Placement::Around | Placement::CenterOn => {
            put("top", "anchor(center)".to_owned());
            put("left", "anchor(center)".to_owned());
            put("translate", "-50% -50%".to_owned());
        }
        // CSS anchor positioning flips but cannot cover the anchor, and its fallbacks re-align
        // a box rather than shift it, so menus and `Beside` overlays are placed from their
        // measured size (`measured`, `layer::resolve_rect`) as the native core places them:
        // the same flips, shifts and margins, though an open one follows a DOM scroller under
        // its anchor only when beui lays out again. `max-content` keeps that size its own
        // wherever it last stood: a fixed box of automatic width shrinks to the room right of
        // its `left`.
        Placement::Menu(_) | Placement::Beside { .. } => {
            put("width", "max-content".to_owned());
            put("max-width", "100vw".to_owned());
        }
        Placement::InsideTop => {
            put("top", "anchor(top)".to_owned());
            put("left", "anchor(center)".to_owned());
            put("translate", "-50% 0".to_owned());
        }
        Placement::InsideTopStart => {
            put("top", "anchor(top)".to_owned());
            put("left", "anchor(left)".to_owned());
        }
        Placement::InsideTopEnd => {
            put("top", "anchor(top)".to_owned());
            put("right", "anchor(right)".to_owned());
        }
        Placement::InsideBottom => {
            put("bottom", "anchor(bottom)".to_owned());
            put("left", "anchor(center)".to_owned());
            put("translate", "-50% 0".to_owned());
        }
        Placement::InsideBottomStart => {
            put("bottom", "anchor(bottom)".to_owned());
            put("left", "anchor(left)".to_owned());
        }
        Placement::InsideBottomEnd => {
            put("bottom", "anchor(bottom)".to_owned());
            put("right", "anchor(right)".to_owned());
        }
        Placement::Center | Placement::Fill | Placement::Edge(_) => {}
    }
    styles
}

/// Whether an overlay at `placement` is placed from its measured size through
/// `layer::resolve_rect` rather than by CSS anchor positioning.
fn measured_placement(placement: Placement) -> bool {
    matches!(placement, Placement::Menu(_) | Placement::Beside { .. })
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use super::LayerKind;
    use beui_types::{Placement, Rect, Vec2, pos2};
    use wasm_bindgen::{JsCast, JsValue};

    use super::{Layer, OverlayAnchor, PLACED, open_layers};
    use crate::css::px;
    use crate::document::set_style;
    use crate::dom::Listener;
    use crate::node::NodeRef;

    #[derive(Default)]
    pub(super) struct Held {
        pub(super) shown: Option<bool>,
        dialog: Option<web_sys::Element>,
        returns_to: Option<web_sys::HtmlElement>,
        /// On its way out, so the focus was given back.
        left: bool,
        listeners: Vec<Listener>,
    }

    thread_local! {
        static GLOBAL: RefCell<Vec<Listener>> = RefCell::default();
        static ANCHORS: Cell<Option<bool>> = const { Cell::new(None) };
    }

    fn supported(
        held: &'static std::thread::LocalKey<Cell<Option<bool>>>,
        property: &str,
        value: &str,
    ) -> bool {
        held.with(|held| match held.get() {
            Some(known) => known,
            None => {
                let known = crate::dom::css_supports(property, value);
                held.set(Some(known));
                known
            }
        })
    }

    fn anchors_supported() -> bool {
        supported(&ANCHORS, "anchor-name", "--beui")
    }

    /// Gives the focus back to where it was before the layer showed, if the layer is shown and
    /// held the focus (or the focus was lost to the page): the layer is going.
    pub(super) fn let_go(held: &mut Held) {
        if held.shown.take().is_some() {
            give_back(held);
        }
    }

    fn active() -> Option<web_sys::HtmlElement> {
        let active = crate::dom::document()?.active_element()?;
        crate::ime::holder(active).dyn_into().ok()
    }

    fn give_back(held: &mut Held) {
        let Some(returns_to) = held
            .returns_to
            .take()
            .filter(|element| element.is_connected())
        else {
            return;
        };
        let active = crate::dom::document().and_then(|document| document.active_element());
        let inside = held
            .dialog
            .as_ref()
            .is_some_and(|dialog| within(dialog, active.as_ref().map(AsRef::as_ref)));
        let lost = active.is_none_or(|active| active.tag_name() == "BODY");
        if inside || lost {
            let _ = returns_to.focus();
            // Beneath a modal layer still open nothing takes it, so it is given back later.
            if self::active().as_ref() != Some(&returns_to) {
                held.returns_to = Some(returns_to);
            }
        }
    }

    fn within(element: &web_sys::Element, target: Option<&web_sys::Node>) -> bool {
        target.is_some_and(|target| element.contains(Some(target)))
    }

    fn pressed(event: web_sys::Event) {
        let Some(event) = event.dyn_ref::<web_sys::PointerEvent>() else {
            return;
        };
        let target = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Node>().ok());
        let point = pos2(event.client_x() as f32, event.client_y() as f32);
        for layer in open_layers().into_iter().rev() {
            let Some(dialog) = crate::dom::element(layer.parts.dialog) else {
                continue;
            };
            let dialog_node: &web_sys::Node = dialog.as_ref();
            let inside = match target.as_ref() == Some(dialog_node) {
                true => crate::dom::client_rect(&dialog).contains(point),
                false => within(&dialog, target.as_ref()),
            };
            if inside {
                break;
            }
            let on_trigger = layer
                .trigger
                .get()
                .as_ref()
                .and_then(NodeRef::try_get)
                .and_then(crate::dom::element)
                .is_some_and(|trigger| within(&trigger, target.as_ref()))
                || (matches!(*layer.anchor.borrow(), OverlayAnchor::Control(_))
                    && anchor_rect(&layer).is_some_and(|rect| rect.contains(point)));
            layer.on_press_outside.get().call(on_trigger);
            if shown_modal(&layer) {
                break;
            }
        }
        beui_reactive::flush();
    }

    fn shown_modal(layer: &Layer) -> bool {
        layer.shown_modal.get()
    }

    fn within_blocking(dialog: &web_sys::Element) -> bool {
        let Some(outer) = dialog
            .parent_element()
            .and_then(|parent| parent.closest(".beui-overlay").ok().flatten())
        else {
            return false;
        };
        open_layers().iter().any(|other| {
            other.blocks_all()
                && other.wanted.get()
                && crate::dom::element(other.parts.dialog).as_ref() == Some(&outer)
        })
    }

    fn keyed(event: web_sys::Event) {
        let Some(key) = event.dyn_ref::<web_sys::KeyboardEvent>() else {
            return;
        };
        if key.key() != "Escape" || event.default_prevented() {
            return;
        }
        if report_escape(key) {
            event.prevent_default();
        }
        beui_reactive::flush();
    }

    /// Escape reported to the topmost layer the focus is in, or to the page's layer listener
    /// while the focus is in none; whether the key is spent: whoever heard it took it, or the
    /// layer is a `<dialog>` shown modal, whose `cancel` would report the same Escape again.
    fn report_escape(key: &web_sys::KeyboardEvent) -> bool {
        let target = key
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Node>().ok());
        let holding = open_layers().into_iter().rev().find(|layer| {
            crate::dom::element(layer.parts.dialog)
                .is_some_and(|dialog| within(&dialog, target.as_ref()))
        });
        match holding {
            Some(layer) => layer.report_escape() || shown_modal(&layer),
            None => crate::back::report(beui_types::LayerReport::Escape).unwrap_or(false),
        }
    }

    fn focused(event: web_sys::Event) {
        let target = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Node>().ok());
        let top = open_layers()
            .into_iter()
            .rev()
            .find(|layer| layer.kind() != LayerKind::Inert);
        let Some(layer) = top.filter(|layer| layer.contains_focus.get() && !shown_modal(layer))
        else {
            return;
        };
        let Some(dialog) = crate::dom::element(layer.parts.dialog) else {
            return;
        };
        if within(&dialog, target.as_ref()) {
            return;
        }
        let wanted = crate::focus::wanted()
            .and_then(crate::dom::dom)
            .is_some_and(|wanted| dialog.contains(Some(&wanted)));
        if wanted {
            crate::focus::apply_wanted();
            return;
        }
        let first = dialog
            .query_selector("[tabindex], a[href], button, input, select, textarea")
            .ok()
            .flatten()
            .and_then(|first| first.dyn_into::<web_sys::HtmlElement>().ok());
        if let Some(first) = first {
            let _ = first.focus();
        }
    }

    fn listen_globally() {
        GLOBAL.with(|global| {
            let mut global = global.borrow_mut();
            if !global.is_empty() {
                return;
            }
            let (Some(window), Some(document)) = (crate::dom::window(), crate::dom::document())
            else {
                return;
            };
            global.push(crate::dom::listen(
                document.as_ref(),
                "pointerdown",
                true,
                pressed,
            ));
            global.push(crate::dom::listen(window.as_ref(), "keydown", false, keyed));
            global.push(crate::dom::listen(
                document.as_ref(),
                "focusin",
                true,
                focused,
            ));
        });
    }

    fn attach(layer: &Layer, held: &mut Held, dialog: &web_sys::Element) {
        if held.dialog.as_ref() == Some(dialog) {
            return;
        }
        let host = layer.parts.host;
        let cancel = crate::dom::listen(
            dialog.as_ref(),
            "cancel",
            false,
            move |event: web_sys::Event| {
                // A modal dialog's own Escape is a report like any other: the browser does not
                // close it.
                event.prevent_default();
                if let Some(layer) = super::find(host) {
                    layer.report_escape();
                }
                beui_reactive::flush();
            },
        );
        // The browser closed it (a modal dialog's close request), so it is shown again. A
        // `close` from showing it again over a layer that opened later (`raise_above` closes
        // and reopens it) arrives once it is open again, and is no close: heeding it would
        // show it again each frame.
        let closing = dialog.clone();
        let close =
            crate::dom::listen(dialog.as_ref(), "close", false, move |_: web_sys::Event| {
                if state(&closing).is_some() {
                    return;
                }
                if let Some(layer) = super::find(host) {
                    layer.web.borrow_mut().shown = None;
                }
                crate::frame::request_frame();
            });
        held.listeners = vec![cancel, close];
        held.dialog = Some(dialog.clone());
        held.shown = None;
    }

    fn state(dialog: &web_sys::Element) -> Option<bool> {
        let matches = |selector: &str| dialog.matches(selector).unwrap_or(false);
        if matches(":modal") {
            Some(true)
        } else if matches(":popover-open") {
            Some(false)
        } else {
            None
        }
    }

    fn hide(dialog: &web_sys::Element) {
        let value = JsValue::from(dialog);
        match state(dialog) {
            Some(true) => {
                crate::dom::call(&value, "close", &[]);
            }
            Some(false) => {
                crate::dom::call(&value, "hidePopover", &[]);
            }
            None => {}
        }
        let _ = dialog.remove_attribute("open");
    }

    fn show(dialog: &web_sys::Element, modal: bool) {
        hide(dialog);
        let value = JsValue::from(dialog);
        let _ = dialog.set_attribute("inert", "");
        match modal {
            true => {
                let _ = dialog.remove_attribute("popover");
                crate::dom::call(&value, "showModal", &[]);
            }
            false => {
                let _ = dialog.set_attribute("popover", "manual");
                crate::dom::call(&value, "showPopover", &[]);
            }
        }
        let _ = dialog.remove_attribute("inert");
        crate::focus::apply_wanted();
    }

    fn anchor_rect(layer: &Layer) -> Option<Rect> {
        let origin = crate::dom::origin();
        let shifted = |rect: Rect| rect.translate(Vec2::new(origin.x, origin.y));
        let anchor = layer.anchor.borrow().clone();
        match anchor {
            OverlayAnchor::Node(node) => node
                .try_get()
                .and_then(crate::dom::element)
                .map(|element| crate::dom::client_rect(&element)),
            OverlayAnchor::Point(point) => Some(shifted(Rect::from_min_size(point, Vec2::ZERO))),
            OverlayAnchor::Rect(rect)
            | OverlayAnchor::Control(rect)
            | OverlayAnchor::Pinned { rect, .. } => Some(shifted(rect)),
        }
    }

    /// Holds a menu, a `Beside` overlay and an `Inside*` one (toasts) to the room it gets, as the
    /// native core measures it in that room: an `Inside*` one gets the anchor's part of the
    /// window, so on a narrow window it narrows, its text wrapping, rather than running past
    /// the window's edge.
    fn fit(layer: &Layer) {
        let placement = layer.placement.get();
        if !super::measured_placement(placement) && !placement.inside() {
            return;
        }
        let Some(anchor) = anchor_rect(layer) else {
            return;
        };
        let room = beui_types::layer::room(crate::dom::viewport(), anchor, placement);
        set_style(layer.parts.dialog, "max-width", Some(px(room.x)));
        set_style(layer.parts.dialog, "max-height", Some(px(room.y)));
    }

    fn measured(layer: &Layer, dialog: &web_sys::Element) {
        let placement = layer.placement.get();
        if matches!(
            placement,
            Placement::Center | Placement::Fill | Placement::Edge(_)
        ) {
            return;
        }
        let Some(anchor) = anchor_rect(layer) else {
            return;
        };
        if !super::measured_placement(placement) {
            for property in PLACED {
                if !matches!(property, "width" | "height" | "max-width" | "max-height") {
                    set_style(layer.parts.dialog, property, None);
                }
            }
        }
        let size = crate::dom::client_rect(dialog).size();
        let rect = beui_types::layer::resolve_rect(crate::dom::viewport(), anchor, placement, size);
        set_style(layer.parts.dialog, "left", Some(px(rect.left())));
        set_style(layer.parts.dialog, "top", Some(px(rect.top())));
    }

    fn point_beak(layer: &Layer, dialog: &web_sys::Element) {
        let Some(beak) = crate::dom::element(layer.parts.beak) else {
            return;
        };
        if beak.has_attribute("hidden") {
            return;
        }
        let Some(anchor) = anchor_rect(layer) else {
            return;
        };
        let rect = crate::dom::client_rect(dialog);
        let size = layer.reach.get() * std::f32::consts::SQRT_2;
        set_style(
            layer.parts.beak,
            "left",
            Some(px(anchor.center().x - rect.left() - size / 2.0)),
        );
        let (top, bottom) = match (rect.top() >= anchor.bottom(), rect.bottom() <= anchor.top()) {
            (true, _) => (Some(px(-size / 2.0)), None),
            (false, true) => (None, Some(px(-size / 2.0))),
            (false, false) => (None, None),
        };
        set_style(layer.parts.beak, "top", top);
        set_style(layer.parts.beak, "bottom", bottom);
    }

    /// Shows again every layer that stacks above `layer`, so the browser's top layer keeps
    /// them over it.
    fn raise_above(layer: &Layer) {
        let stacked = super::stacked();
        let Some(at) = stacked
            .iter()
            .position(|other| std::ptr::eq(Rc::as_ptr(other), layer))
        else {
            return;
        };
        for other in &stacked[at + 1..] {
            other.web.borrow_mut().shown = None;
            crate::frame::request_frame();
        }
    }

    fn anchored_above(layer: &Layer) -> bool {
        let Some(node) = layer.anchor.borrow().node() else {
            return false;
        };
        let Some(anchor) = node.try_get().and_then(crate::dom::dom) else {
            return false;
        };
        let open = open_layers();
        let Some(index) = open
            .iter()
            .position(|other| std::ptr::eq(Rc::as_ptr(other), layer))
        else {
            return false;
        };
        open[index + 1..].iter().any(|other| {
            crate::dom::dom(other.parts.dialog).is_some_and(|dialog| dialog.contains(Some(&anchor)))
        })
    }

    pub(super) fn lay_out(layer: &Layer) -> bool {
        let Some(dialog) = crate::dom::element(layer.parts.dialog) else {
            return false;
        };
        if !dialog.is_connected() {
            return false;
        }
        if layer.wanted.get() && anchored_above(layer) {
            layer.raise();
        }
        let wanted = layer
            .wanted
            .get()
            .then(|| layer.blocks_all() && !within_blocking(&dialog));
        layer.shown_modal.set(wanted == Some(true));
        let mut held = layer.web.borrow_mut();
        attach(layer, &mut held, &dialog);
        let mut changed = false;
        let leaves = wanted.is_some() && layer.leaves.get();
        let turned = std::mem::replace(&mut held.left, leaves) != leaves;
        if wanted.is_some() && !leaves && (turned || held.shown.is_none()) {
            let active = self::active();
            if !within(&dialog, active.as_ref().map(AsRef::as_ref)) {
                held.returns_to = active;
            }
        }
        if held.shown != wanted || state(&dialog) != wanted {
            let active = crate::dom::document().and_then(|document| document.active_element());
            let inside = active
                .as_ref()
                .is_some_and(|active| within(&dialog, Some(active.as_ref())));
            match wanted {
                Some(modal) => {
                    listen_globally();
                    show(&dialog, modal);
                }
                None => {
                    hide(&dialog);
                    let returns_to = held.returns_to.take();
                    let lost = crate::dom::document()
                        .and_then(|document| document.active_element())
                        .is_none_or(|active| active.tag_name() == "BODY");
                    if (inside || lost)
                        && let Some(element) = returns_to.filter(|element| element.is_connected())
                    {
                        let _ = element.focus();
                    }
                }
            }
            held.shown = wanted;
            changed = true;
        }
        // On its way out it gives the focus back at once, not as it is gone, but only now that it
        // is not modal, as nothing beneath a modal one takes it.
        if leaves && turned {
            give_back(&mut held);
        }
        drop(held);
        if changed && wanted.is_some() {
            raise_above(layer);
        }
        if wanted.is_none() {
            return changed;
        }
        fit(layer);
        let anchors = anchors_supported();
        if !anchors || super::measured_placement(layer.placement.get()) {
            measured(layer, &dialog);
        }
        point_beak(layer, &dialog);
        changed
    }
}

#[cfg(test)]
mod tests;

/// The open layers, bottom to top, as facts a listener decides over: each layer's parent is the
/// open layer whose dialog holds it. O(n²) in the open layers, which is fine for a query a
/// listener makes when it hears a report, not for anything run per frame or per event.
#[cfg(target_arch = "wasm32")]
pub fn open_layer_facts() -> Vec<beui_types::OpenLayer> {
    let stacked = stacked();
    stacked
        .iter()
        .map(|layer| {
            let host = crate::dom::element(layer.parts.host);
            let parent = stacked
                .iter()
                .filter(|other| !Rc::ptr_eq(other, layer))
                .filter(|other| {
                    let dialog = crate::dom::element(other.parts.dialog);
                    matches!((&dialog, &host), (Some(dialog), Some(host)) if dialog.contains(Some(host)))
                })
                .last()
                .map(|other| other.parts.host);
            beui_types::OpenLayer {
                overlay: layer.parts.host,
                parent,
                reach: beui_types::BackReach::Within,
                inert_below: layer.inert_below.get(),
                takes_input: layer.takes_input(),
            }
        })
        .collect()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn open_layer_facts() -> Vec<beui_types::OpenLayer> {
    Vec::new()
}

/// The topmost open layer whose dialog holds `node`, `None` in the page itself.
#[cfg(target_arch = "wasm32")]
pub fn layer_containing(node: NodeId) -> Option<NodeId> {
    let element = crate::dom::element(node)?;
    stacked()
        .into_iter()
        .rev()
        .find(|layer| {
            crate::dom::element(layer.parts.dialog)
                .is_some_and(|dialog| dialog.contains(Some(element.as_ref())))
        })
        .map(|layer| layer.parts.host)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn layer_containing(_node: NodeId) -> Option<NodeId> {
    None
}

/// Whether `node`'s element is in the page and shown (not hidden kept-alive content).
#[cfg(target_arch = "wasm32")]
pub fn node_shown(node: NodeId) -> bool {
    let Some(element) = crate::dom::element(node) else {
        return false;
    };
    element.is_connected()
        && crate::dom::call(element.as_ref(), "checkVisibility", &[])
            .is_none_or(|shown| shown.is_truthy())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn node_shown(node: NodeId) -> bool {
    crate::document::contains(node)
}
