use crate::base::overlay::OverlayNode;
use crate::document::Document;
use crate::node::NodeOf;
use be_lib_stable_hash::HashMap;
use beui_tree::callback::Callback;
use beui_types::BackGesture;
use beui_types::NodeId;
use beui_types::WindowId;
use beui_types::{Pos2, Rect};

use crate::node::ANCESTOR_LIMIT;

use beui_types::layer::{StackKey, stack_key};
use beui_types::{
    AboveEmbeds, BackReach, InertBelow, KeptClear, LayerLevel, LayerReport, OpenLayer,
};

#[derive(Default)]
pub struct OpenLayers {
    open: Vec<Opened>,
    next: u64,
    generation: u64,
    cache: std::cell::RefCell<Option<(LayersKey, Layers)>>,
    /// The windows' own layers asked for of those in `cache` (`Layers::of_window`).
    windows: std::cell::RefCell<Vec<(WindowId, Option<Layers>)>>,
}

type LayersKey = (u64, u64, Option<NodeId>);

impl OpenLayers {
    pub(crate) fn changed(&mut self) {
        self.generation += 1;
    }

    /// Whether `within` takes the overlay of a layer that is not gone yet.
    pub(crate) fn holds(&self, within: &mut dyn FnMut(NodeId) -> bool) -> bool {
        self.open.iter().any(|opened| within(opened.overlay.id()))
    }

    /// `Layers::of_window` of `layers`, the cached ones.
    pub(crate) fn of_window(&self, layers: &Layers, window: WindowId) -> Option<Layers> {
        let mut windows = self.windows.borrow_mut();
        if let Some((_, held)) = windows.iter().find(|(held, _)| *held == window) {
            return held.clone();
        }
        let own = layers.of_window(window);
        windows.push((window, own.clone()));
        own
    }

    /// Moves whenever a layer opens, closes or moves.
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }
}

struct Opened {
    overlay: NodeOf<OverlayNode>,
    seq: u64,
}

/// How an open layer treats input, from the mechanisms its overlay was given: whether it takes
/// input, and what it makes inert beneath it (`InertBelow`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LayerKind {
    /// Takes no input at all.
    Inert,
    /// Takes the pointer where its content is; everything around stays live.
    Pass,
    /// Makes the node it hangs from inert.
    BlocksParent,
    /// Makes everything beneath it inert.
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

#[derive(Clone, Debug)]
pub struct Layer {
    pub overlay: Option<NodeOf<OverlayNode>>,
    pub parent: Option<usize>,
    pub hangs_from: Option<NodeId>,
    pub content: Option<NodeId>,
    pub kind: LayerKind,
    /// The node that still shuts presses out of what is beneath it in an `Inert` one.
    pub(crate) shuts_out: Option<NodeId>,
    /// What there is of its content to what is beneath it, where that isn't all of it.
    pub(crate) pieces: Option<Vec<NodeId>>,
    pub level: LayerLevel,
    pub traps: bool,
    /// Hears a press outside itself as a report (`set_overlay_on_press_outside`) rather than
    /// being asked to close.
    pub reports_outside: bool,
    pub modal: bool,
    pub window: WindowId,
    pub escapes: bool,
}

impl Layer {
    pub fn blocks_all(&self) -> bool {
        self.kind == LayerKind::BlocksAll
    }

    /// Whether a press outside it reaches it, as a report.
    pub fn hears_outside(&self) -> bool {
        self.reports_outside
    }
}

type Hanging = (
    NodeOf<OverlayNode>,
    Option<NodeOf<OverlayNode>>,
    Option<NodeId>,
);

#[derive(Clone)]
pub struct Layers(std::rc::Rc<[Layer]>);

impl std::ops::Deref for Layers {
    type Target = [Layer];

    fn deref(&self) -> &[Layer] {
        &self.0
    }
}

impl Layers {
    pub fn index_of(&self, overlay: NodeOf<OverlayNode>) -> Option<usize> {
        self.0
            .iter()
            .position(|layer| layer.overlay == Some(overlay))
    }

    pub fn keyboard(&self) -> usize {
        self.0.iter().rposition(|layer| layer.traps).unwrap_or(0)
    }

    pub fn blocking(&self) -> usize {
        self.0.iter().rposition(Layer::blocks_all).unwrap_or(0)
    }

    pub fn reachable(&self, index: usize) -> bool {
        self.reachable_past(index, self.blocking())
    }

    pub fn exposed(&self, index: usize) -> bool {
        let modal = self.0.iter().rposition(|layer| layer.modal).unwrap_or(0);
        self.reachable_past(index, modal)
    }

    fn reachable_past(&self, index: usize, blocking: usize) -> bool {
        if index >= blocking {
            return true;
        }
        let mut chain = self.0[blocking].parent;
        while let Some(at) = chain.filter(|at| *at > 0) {
            if at == index {
                return true;
            }
            if !self.0[at].blocks_all() {
                return false;
            }
            chain = self.0[at].parent;
        }
        false
    }

    pub fn takes_keyboard(&self) -> bool {
        self.keyboard() > 0
    }

    pub fn has_windows(&self) -> bool {
        self.0.iter().any(|layer| !layer.window.is_main())
    }

    pub fn of_window(&self, window: WindowId) -> Option<Layers> {
        if window.is_main() && !self.has_windows() {
            return Some(self.clone());
        }
        let kept: Vec<usize> = (0..self.0.len())
            .filter(|index| self.0[*index].window == window)
            .collect();
        let first = *kept.first()?;
        let layers: Vec<Layer> = kept
            .iter()
            .map(|index| {
                let mut layer = self.0[*index].clone();
                layer.parent = layer
                    .parent
                    .and_then(|parent| kept.iter().position(|kept| *kept == parent));
                if *index == first {
                    layer.parent = None;
                    layer.kind = LayerKind::Pass;
                }
                layer
            })
            .collect();
        Some(Layers(layers.into()))
    }

    pub fn within(&self, index: usize, ancestor: usize) -> bool {
        let mut current = Some(index);
        while let Some(at) = current {
            if at == ancestor {
                return true;
            }
            current = self.0[at].parent;
        }
        false
    }
}

impl Document {
    pub(crate) fn open_overlays(&self) -> Vec<NodeOf<OverlayNode>> {
        self.layer_state
            .open
            .iter()
            .map(|opened| opened.overlay)
            .filter(|overlay| self.contains(*overlay) && self.arena.get_as(*overlay).open)
            .collect()
    }

    pub(crate) fn layers_changed(&mut self) {
        self.layer_state.generation += 1;
        self.input.focus_dirty = true;
        self.publish_layers();
        for overlay in self.open_overlays() {
            self.arena.invalidate_node(overlay);
        }
    }

    pub(crate) fn is_within(&self, node: NodeId, ancestor: NodeId) -> bool {
        let mut current = node;
        for _ in 0..ANCESTOR_LIMIT {
            if current == ancestor {
                return true;
            }
            if Some(current) == self.root {
                return false;
            }
            match self.arena.parent(current) {
                Some(parent) => current = parent,
                None => return false,
            }
        }
        false
    }

    fn host_layer(
        &self,
        start: Option<NodeId>,
        own: NodeOf<OverlayNode>,
        open: &[NodeOf<OverlayNode>],
    ) -> Option<NodeOf<OverlayNode>> {
        let mut current = start;
        for _ in 0..ANCESTOR_LIMIT {
            let id = current?;
            if id != own.id()
                && let Some(found) = open.iter().find(|overlay| overlay.id() == id)
            {
                return Some(*found);
            }
            current = self.arena.parent(id);
        }
        None
    }

    /// Every open layer as a tree flattened bottom to top, the document root first. A
    /// layer's parent holds the node it hangs from. Among siblings, those that block
    /// everything sit above those that don't, then by when opened or raised
    /// (`raise_overlay`), so raising a window never lifts it over a dialog; a higher
    /// `LayerLevel` lifts a layer and everything above it (`stack_key`). Paint, hit testing,
    /// focus, Escape, back and key dispatch all walk it. Cached until the tree or the layers
    /// change.
    pub fn layers(&self) -> Layers {
        let key = (self.arena.revision, self.layer_state.generation, self.root);
        if let Some((cached, layers)) = &*self.layer_state.cache.borrow()
            && *cached == key
            && layers.iter().skip(1).all(|layer| {
                layer.overlay.is_some_and(|overlay| self.contains(overlay))
                    && layer.hangs_from.is_none_or(|from| self.contains(from))
            })
        {
            return layers.clone();
        }
        let layers = self.build_layers();
        *self.layer_state.cache.borrow_mut() = Some((key, layers.clone()));
        self.layer_state.windows.borrow_mut().clear();
        layers
    }

    fn build_layers(&self) -> Layers {
        let open = self.open_overlays();
        let mut entries: Vec<Hanging> = Vec::with_capacity(open.len());
        for overlay in &open {
            let node = self.arena.get_as::<OverlayNode>(*overlay);
            let hangs_from = node
                .anchor_node()
                .filter(|anchor| self.contains(*anchor))
                .or_else(|| self.arena.parent(overlay.id()));
            let parent = self.host_layer(hangs_from, *overlay, &open);
            entries.push((*overlay, parent, hangs_from));
        }
        let seq_of = |overlay: NodeOf<OverlayNode>| {
            self.layer_state
                .open
                .iter()
                .find(|opened| opened.overlay == overlay)
                .map_or(0, |opened| opened.seq)
        };
        let parent_of = |overlay: NodeOf<OverlayNode>| {
            entries
                .iter()
                .find(|(id, _, _)| *id == overlay)
                .and_then(|(_, parent, _)| *parent)
        };
        let mut keyed: Vec<(StackKey<u64>, usize)> = Vec::with_capacity(entries.len());
        for (index, (overlay, _, _)) in entries.iter().enumerate() {
            let mut chain = vec![*overlay];
            let mut current = parent_of(*overlay);
            while let Some(parent) = current {
                if chain.contains(&parent) || chain.len() > open.len() {
                    break;
                }
                chain.push(parent);
                current = parent_of(parent);
            }
            chain.reverse();
            let key = stack_key(chain.iter().map(|overlay| {
                let node = self.arena.get_as::<OverlayNode>(*overlay);
                let blocks = node.inert_below == InertBelow::Everything;
                (node.level, blocks, seq_of(*overlay))
            }));
            keyed.push((key, index));
        }
        keyed.sort();
        let mut layers = Vec::with_capacity(keyed.len() + 1);
        layers.push(Layer {
            overlay: None,
            parent: None,
            hangs_from: None,
            content: self.root,
            kind: LayerKind::Pass,
            shuts_out: None,
            pieces: None,
            level: LayerLevel::Normal,
            traps: false,
            reports_outside: false,
            modal: false,
            window: WindowId::MAIN,
            escapes: false,
        });
        for ((level, _), index) in &keyed {
            let (overlay, _, hangs_from) = entries[*index];
            let node = self.arena.get_as::<OverlayNode>(overlay);
            layers.push(Layer {
                overlay: Some(overlay),
                parent: None,
                hangs_from,
                content: node.content,
                kind: node.kind(),
                shuts_out: node.shuts_out(),
                pieces: node.pieces(),
                level: *level,
                traps: node.contains_focus && node.kind() != LayerKind::Inert,
                reports_outside: !node.on_press_outside.is_empty(),
                modal: node.kind() == LayerKind::BlocksAll && node.scrimmed(),
                window: self
                    .real_window(overlay)
                    .or_else(|| self.shown_in(overlay))
                    .unwrap_or(WindowId::MAIN),
                escapes: false,
            });
        }
        let mut escaped = Vec::new();
        for at in 1..layers.len() {
            let overlay = layers[at]
                .overlay
                .expect("only the root layer has no overlay");
            layers[at].parent = Some(
                parent_of(overlay)
                    .and_then(|parent| {
                        layers
                            .iter()
                            .position(|layer| layer.overlay == Some(parent))
                    })
                    .unwrap_or(0),
            );
            if layers[at].window.is_main()
                && self.shown_in(overlay).is_none()
                && let Some(parent) = layers[at].parent
            {
                layers[at].window = layers[parent].window;
            }
            // What escapes is drawn over all that stays in the window, so what stacks over it,
            // by a level that keeps it there, leaves the window as well.
            let window = layers[at].window;
            let over = layers[at].level > LayerLevel::Normal && escaped.contains(&window);
            let placement = self.arena.get_as::<OverlayNode>(overlay).placement();
            layers[at].escapes = self.real_window(overlay).is_none()
                && self
                    .layer_space(window)
                    .is_some_and(|space| space.covered || placement.escapes() || over);
            if layers[at].escapes {
                escaped.push(window);
            }
        }
        Layers(layers.into())
    }

    pub fn layer_of(&self, layers: &Layers, node: NodeId) -> Option<usize> {
        self.layer_near(layers, node, None)
    }

    /// As `layer_of`, where many nodes are asked of: `seen` is as in `window_among`.
    pub(crate) fn layer_among(
        &self,
        layers: &Layers,
        node: NodeId,
        seen: &mut HashMap<NodeId, Option<usize>>,
    ) -> Option<usize> {
        self.layer_near(layers, node, Some(seen))
    }

    fn layer_near(
        &self,
        layers: &Layers,
        node: NodeId,
        seen: Option<&mut HashMap<NodeId, Option<usize>>>,
    ) -> Option<usize> {
        let layer = self.arena.nearest(node, seen, |id| {
            let overlay = self.arena.kind_of::<OverlayNode>(id);
            overlay
                .map(|overlay| layers.index_of(overlay))
                .or((Some(id) == self.root).then_some(Some(0)))
        });
        layer.flatten()
    }

    pub fn open_overlay(&mut self, overlay: NodeOf<OverlayNode>) {
        if self.arena.get_as::<OverlayNode>(overlay).open {
            return;
        }
        let traps = self.arena.get_as::<OverlayNode>(overlay).contains_focus;
        self.push_scope(overlay.id(), traps);
        let node = self.arena.get_mut_as::<OverlayNode>(overlay);
        node.open = true;
        self.layer_state
            .open
            .retain(|opened| opened.overlay != overlay);
        self.layer_state.open.push(Opened { overlay, seq: 0 });
        self.raise_layer(overlay);
        self.layers_changed();
        self.redirect_blocked_focus();
    }

    /// Raises the layer and every layer it hangs in (an inert layer rises alone, so a
    /// tooltip leaves a covered window where it was), and asks the host to `Raise` a hosted
    /// window, so the host stacks windows as the document does.
    pub fn raise_overlay(&mut self, overlay: NodeId) {
        if let Some(overlay) = self.arena.kind_of::<OverlayNode>(overlay)
            && self.is_overlay_open(overlay.id())
        {
            self.raise_layer(overlay);
            if let Some(window) = self.real_window(overlay) {
                self.request_window(beui_types::WindowRequest::Raise(window));
            }
        }
    }

    fn raise_layer(&mut self, overlay: NodeOf<OverlayNode>) {
        let layers = self.layers();
        let Some(index) = layers.index_of(overlay) else {
            return;
        };
        let mut chain = vec![];
        let mut current = Some(index);
        let alone = layers[index].kind == LayerKind::Inert;
        while let Some(at) = current.filter(|at| *at > 0) {
            chain.push(layers[at].overlay.expect("not the root layer"));
            current = layers[at].parent.filter(|_| !alone);
        }
        for raised in chain.into_iter().rev() {
            let next = self.layer_state.next;
            self.layer_state.next += 1;
            if let Some(opened) = self
                .layer_state
                .open
                .iter_mut()
                .find(|opened| opened.overlay == raised)
                && opened.seq != next
            {
                opened.seq = next;
                self.layer_state.generation += 1;
                self.arena.invalidate_node(raised);
            }
        }
    }

    pub fn close_overlay(&mut self, overlay: NodeOf<OverlayNode>) {
        self.end_layer(overlay);
    }

    fn end_layer(&mut self, overlay: NodeOf<OverlayNode>) {
        if !self.contains(overlay) || !self.arena.get_as::<OverlayNode>(overlay).open {
            return;
        }
        let nested: Vec<NodeOf<OverlayNode>> = self
            .open_overlays()
            .into_iter()
            .filter(|other| *other != overlay && self.is_within(other.id(), overlay.id()))
            .collect();
        for id in std::iter::once(overlay).chain(nested.iter().copied()) {
            let node = self.arena.get_mut_as::<OverlayNode>(id);
            node.open = false;
            node.content = None;
        }
        self.layer_state
            .open
            .retain(|opened| opened.overlay != overlay && !nested.contains(&opened.overlay));
        self.layers_changed();
        for id in &nested {
            self.forget_focus_scope(id.id());
        }
        self.pop_scope(overlay.id());
        for id in nested {
            if self.contains(id) {
                let closed = self.arena.get_as::<OverlayNode>(id).on_closed_with_parent;
                self.lend(|| closed.call(()));
            }
        }
    }

    pub(crate) fn forget_layer(&mut self, id: NodeId) {
        self.layer_state.changed();
        self.layer_state
            .open
            .retain(|opened| opened.overlay.id() != id);
    }

    /// Whether `node` is shown in the document: reachable from the root through children that
    /// list it, inside no closed overlay (not kept-alive content that nothing shows).
    pub fn live(&self, node: NodeId) -> bool {
        let mut id = node;
        for _ in 0..ANCESTOR_LIMIT {
            if Some(id) == self.root {
                return true;
            }
            // A virtual list building its rows as it is laid out is out of the arena: it is no
            // overlay, and shows them.
            let closed = self.arena.try_get(id).is_some_and(|element| {
                element
                    .as_any()
                    .downcast_ref::<OverlayNode>()
                    .is_some_and(|overlay| !overlay.open)
            });
            if closed {
                return false;
            }
            let Some(parent) = self.arena.parent(id) else {
                return false;
            };
            let listed = self.arena.try_get(parent).is_none_or(|parent| {
                let mut listed = false;
                parent.for_each_child(&mut |child| listed |= child == id);
                listed
            });
            if !listed {
                return false;
            }
            id = parent;
        }
        false
    }

    /// Reports a press outside each of `layers`, with whether it went on to the layer's trigger
    /// (`triggered`).
    pub(crate) fn press_outside(
        &mut self,
        layers: &[NodeOf<OverlayNode>],
        triggered: &[NodeOf<OverlayNode>],
    ) {
        for overlay in layers {
            if !self.is_overlay_open(overlay.id()) {
                continue;
            }
            if !self.reports_outside(*overlay) {
                continue;
            }
            self.escapes.asked(*overlay);
            let on_trigger = triggered.contains(overlay);
            let report = self.arena.get_as::<OverlayNode>(*overlay).on_press_outside;
            self.lend(|| report.call(on_trigger));
        }
    }

    /// Whether `overlay` hears a press outside it as a report.
    pub(crate) fn reports_outside(&self, overlay: NodeOf<OverlayNode>) -> bool {
        self.contains(overlay)
            && !self
                .arena
                .get_as::<OverlayNode>(overlay)
                .on_press_outside
                .is_empty()
    }

    /// Hands the document's layer listener what its layers hear as a whole (back, and Escape
    /// with the focus in no layer). The core reports; the listener decides (projects/be3/guides/beui/overlays.md).
    pub fn set_layer_listener(&mut self, listener: Callback<LayerReport, bool>) {
        self.layer_listener = listener;
    }

    /// Whether something in the document takes back now, as its layer listener says: the
    /// window then tells the platform it handles back.
    pub fn set_wants_back(&mut self, wants: bool) {
        self.wants_back = wants;
    }

    /// Whether back is taken now, as the layer listener last said.
    pub fn wants_back(&self) -> bool {
        self.wants_back
    }

    /// Escape, reported to the layer the focus is in, or to the layer listener while the focus
    /// is in none; whether whoever heard it took it.
    pub(crate) fn report_escape(&mut self) -> bool {
        let layers = self.layers();
        let layer = self
            .input
            .focused
            .and_then(|focused| self.layer_of(&layers, focused))
            .filter(|index| *index > 0)
            .and_then(|index| layers[index].overlay);
        if let Some(overlay) = layer {
            let report = self.arena.get_as::<OverlayNode>(overlay).on_escape;
            if !report.is_empty() {
                return self.lend(|| report.call(()));
            }
            return false;
        }
        let listener = self.layer_listener;
        !listener.is_empty() && self.lend(|| listener.call(LayerReport::Escape))
    }

    /// Back, every phase of a gesture, reported to the layer listener, which decides what it
    /// reaches. While something is carried, it puts that down instead, as Escape does.
    pub fn back(&mut self, gesture: BackGesture) {
        if gesture != BackGesture::Cancelled
            && let Some(drags) = self.drags.clone()
            && drags.carrying()
        {
            if gesture == BackGesture::Invoked {
                self.lend(|| drags.cancel());
            }
            return;
        }
        let listener = self.layer_listener;
        if !listener.is_empty() {
            self.lend(|| listener.call(LayerReport::Back(gesture)));
        }
    }

    /// The open layers, bottom to top, as facts a listener decides over.
    pub fn open_layers(&self) -> Vec<OpenLayer> {
        let layers = self.layers();
        let top_level = |window| match self.stands_alone(window) {
            true => window,
            false => WindowId::MAIN,
        };
        let front = self.context().map(|ctx| ctx.windows().front());
        let front = front.map_or(WindowId::MAIN, top_level);
        layers
            .iter()
            .filter_map(|layer| {
                let overlay = layer.overlay?;
                let parent = layer
                    .parent
                    .and_then(|parent| layers[parent].overlay)
                    .map(|parent| parent.id());
                let node = self.arena.get_as::<OverlayNode>(overlay);
                Some(OpenLayer {
                    overlay: overlay.id(),
                    parent,
                    reach: match top_level(layer.window) == front {
                        false => BackReach::Elsewhere,
                        true if node
                            .window
                            .as_ref()
                            .is_some_and(|window| window.id == front) =>
                        {
                            BackReach::Window
                        }
                        true => BackReach::Within,
                    },
                    inert_below: node.inert_below,
                    takes_input: node.takes_input(),
                })
            })
            .collect()
    }

    /// The open layer `node` is in, `None` for the document's own content or a node in none.
    pub fn layer_containing(&self, node: NodeId) -> Option<NodeId> {
        let layers = self.layers();
        let index = self.layer_of(&layers, node)?;
        layers[index].overlay.map(|overlay| overlay.id())
    }

    fn focus_blocker<'a>(&self, layers: &'a Layers, node: NodeId) -> Option<&'a Layer> {
        layers.iter().find(|layer| {
            layer.kind == LayerKind::BlocksParent
                && layer
                    .hangs_from
                    .is_some_and(|blocked| self.is_within(node, blocked))
                && layer
                    .overlay
                    .is_some_and(|overlay| !self.is_within(node, overlay.id()))
        })
    }

    pub(crate) fn inert(&self, node: NodeId) -> bool {
        let reachable = self
            .window_layers(self.window_of(node))
            .is_some_and(|layers| {
                self.layer_of(&layers, node)
                    .is_some_and(|layer| layers.exposed(layer))
            });
        !reachable || self.focus_blocked(&self.layers(), node)
    }

    pub(crate) fn focus_blocked(&self, layers: &Layers, node: NodeId) -> bool {
        self.focus_blocker(layers, node).is_some()
    }

    pub(crate) fn blocked_focus_redirect(
        &self,
        layers: &Layers,
        node: NodeId,
    ) -> Option<Option<NodeId>> {
        let mut node = node;
        let mut visited = Vec::new();
        loop {
            let blocker = self.focus_blocker(layers, node)?;
            let overlay = blocker.overlay?;
            if visited.contains(&overlay) {
                return Some(None);
            }
            visited.push(overlay);
            let Some(content) = self.overlay_content(overlay) else {
                return Some(None);
            };
            let content = match self.input.focus_into {
                Some((into, _, _)) if self.contains(into) && self.is_within(into, content) => into,
                _ => content,
            };
            match self.focusables_within(content).first().copied() {
                Some(first) => node = first,
                None => return Some(None),
            }
            if !self.focus_blocked(layers, node) {
                return Some(Some(node));
            }
        }
    }

    pub(crate) fn blocked_roots(&self, layers: &Layers) -> Vec<NodeId> {
        layers
            .iter()
            .filter(|layer| layer.kind == LayerKind::BlocksParent)
            .filter_map(|layer| layer.hangs_from)
            .collect()
    }

    pub(crate) fn redirect_blocked_focus(&mut self) {
        let Some(focused) = self.input.focused else {
            return;
        };
        let layers = self.layers();
        if let Some(redirect) = self.blocked_focus_redirect(&layers, focused) {
            self.update_focus(redirect);
        }
    }

    /// Where `layer` keeps input from what is beneath it: an `Inert` one only at the node that
    /// shuts presses out.
    pub fn layer_covers(&self, layer: &Layer) -> Vec<Rect> {
        if layer.kind == LayerKind::Inert {
            let panel = layer.shuts_out.and_then(|node| self.node_rect(node));
            return panel.into_iter().filter(Rect::is_positive).collect();
        }
        if let Some(pieces) = &layer.pieces {
            let pieces = pieces.iter().filter_map(|piece| self.node_rect(*piece));
            return pieces.filter(Rect::is_positive).collect();
        }
        let Some(content) = layer.content.and_then(|content| self.node_rect(content)) else {
            return Vec::new();
        };
        let scrim = layer
            .overlay
            .filter(|overlay| self.arena.get_as::<OverlayNode>(*overlay).scrim_covers())
            .and_then(|overlay| self.node_rect(self.overlay_scrim(overlay)));
        let blocked = layer
            .hangs_from
            .filter(|_| layer.kind == LayerKind::BlocksParent)
            .and_then(|node| self.node_rect(node));
        let covers = match (layer.kind, scrim.or(blocked)) {
            (LayerKind::BlocksAll, Some(scrim)) => vec![scrim.union(content)],
            (_, Some(scrim)) => vec![scrim, content],
            (_, None) => vec![content],
        };
        covers.into_iter().filter(Rect::is_positive).collect()
    }

    pub(crate) fn layer_paints(&self, layer: &Layer) -> Vec<Rect> {
        let Some(content) = layer.content.and_then(|content| self.node_rect(content)) else {
            return Vec::new();
        };
        let scrim = layer
            .overlay
            .filter(|_| !layer.escapes)
            .filter(|overlay| self.arena.get_as::<OverlayNode>(*overlay).dims())
            .and_then(|overlay| self.node_rect(self.overlay_scrim(overlay)));
        scrim
            .into_iter()
            .chain([content])
            .filter(Rect::is_positive)
            .collect()
    }

    fn window_overlays(&self, window: WindowId) -> Vec<(usize, Layer)> {
        let own = self.window_node(window);
        self.layers()
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, layer)| layer.window == window && !layer.escapes)
            .filter(|(_, layer)| own.is_none() || layer.overlay != own)
            .map(|(index, layer)| (index, layer.clone()))
            .collect()
    }

    /// Leaves out the windows of its own over the window: they take their own input and are
    /// drawn over it, so a cover of the whole window (a dialog's) is not lifted over its dialog.
    pub fn overlay_rects(&self, window: WindowId) -> Vec<Rect> {
        let over = self.windows_over(window);
        self.window_overlays(window)
            .iter()
            .flat_map(|(_, layer)| self.layer_covers(layer))
            .chain(self.above_embeds_in(window, false).map(|(_, rect)| rect))
            .flat_map(|rect| outside(rect, &over))
            .collect()
    }

    /// Only what the window's overlays paint over what other documents show in it, plus nodes
    /// marked `Paints`: their content, no scrim, which dims this document alone. `overlay_rects`
    /// is where they take input. Escaped layers are in neither.
    pub fn overlay_painted_rects(&self, window: WindowId) -> Vec<Rect> {
        let over = self.windows_over(window);
        self.window_overlays(window)
            .iter()
            .filter_map(|(_, layer)| self.node_rect(layer.content?))
            .filter(Rect::is_positive)
            .chain(self.above_embeds_in(window, true).map(|(_, rect)| rect))
            .flat_map(|rect| outside(rect, &over))
            .collect()
    }

    /// The nodes marked `above_embeds` among `overlay_rects`: marks over the window's own
    /// embeds (a dock splitter), not overlays, so a host keeps what it draws above the
    /// window's content (other windows) above them.
    pub fn mark_rects(&self, window: WindowId) -> Vec<Rect> {
        self.marks_in(window, false)
    }

    /// The marks among `overlay_painted_rects` (`AboveEmbeds::Paints`).
    pub fn mark_painted_rects(&self, window: WindowId) -> Vec<Rect> {
        self.marks_in(window, true)
    }

    fn marks_in(&self, window: WindowId, painted: bool) -> Vec<Rect> {
        self.above_embeds_in(window, painted)
            .map(|(_, rect)| rect)
            .collect()
    }

    pub fn set_above_embeds(&mut self, node: NodeId, above: Option<AboveEmbeds>) {
        match above {
            Some(above) => self.above_embeds.insert(node, above),
            None => self.above_embeds.remove(&node),
        };
    }

    fn above_embeds_in(
        &self,
        window: WindowId,
        painted: bool,
    ) -> impl Iterator<Item = (NodeId, Rect)> + '_ {
        let mut found: Vec<(Vec<usize>, NodeId, Rect)> = self
            .above_embeds
            .iter()
            .filter(|(node, _)| self.arena.contains(**node))
            .filter(move |(node, above)| match painted {
                true => **above != AboveEmbeds::Reaches,
                false => !self.is_inert(**node),
            })
            .filter(move |(node, _)| self.window_of(**node) == window)
            .filter_map(|(node, _)| Some((*node, self.node_rect(*node)?)))
            .filter(|(_, rect)| rect.is_positive())
            .map(|(node, rect)| (self.paint_order(node), node, rect))
            .collect();
        found.sort_by(|(left, ..), (right, ..)| left.cmp(right));
        found.into_iter().map(|(_, node, rect)| (node, rect))
    }

    pub fn set_kept_clear(&mut self, node: NodeId, kept: Option<KeptClear>) {
        match kept {
            Some(kept) => self.clear_of.insert(node, kept),
            None => self.clear_of.remove(&node),
        };
    }

    /// The controls of `window` that `keep_clear` marks, in its points, but for what left it in
    /// a layer of its own (`EscapedLayer::kept_clear`): what its host keeps clear of.
    pub fn kept_clear(&self, window: WindowId) -> Vec<Rect> {
        self.kept_clear_in(window, |node, kept| {
            *kept == KeptClear::Control && self.escape_holding(node).is_none()
        })
    }

    /// What `keep_clear` says of `window` of the nodes `of` picks.
    pub(crate) fn kept_clear_in(
        &self,
        window: WindowId,
        of: impl Fn(NodeId, &KeptClear) -> bool,
    ) -> Vec<Rect> {
        let mut nodes: Vec<(Vec<usize>, NodeId, &KeptClear)> = self
            .clear_of
            .iter()
            .filter(|(node, _)| self.arena.contains(**node) && self.window_of(**node) == window)
            .filter(|(node, kept)| of(**node, kept))
            .map(|(node, kept)| (self.paint_order(*node), *node, kept))
            .collect();
        nodes.sort_by(|(left, ..), (right, ..)| left.cmp(right));
        nodes
            .into_iter()
            .filter_map(|(_, node, kept)| Some((self.node_rect(node)?, kept)))
            .flat_map(|(at, kept)| match kept {
                KeptClear::Control => vec![at],
                KeptClear::HostCovers(parts) => {
                    let parts = parts.iter();
                    parts.map(|part| part.translate(at.min.to_vec2())).collect()
                }
            })
            .filter(Rect::is_positive)
            .collect()
    }

    pub fn floating_rects(&self, window: WindowId) -> Vec<Rect> {
        self.window_overlays(window)
            .iter()
            .filter(|(_, layer)| layer.kind == LayerKind::Pass)
            .filter_map(|(_, layer)| self.node_rect(layer.content?))
            .collect()
    }

    /// What covers embeds in `window`, by paint order: the overlays, and nodes marked
    /// `above_embeds`, so a mark covers only embeds painted before it.
    pub fn overlay_layers(&self, window: WindowId) -> Vec<(Vec<usize>, Rect)> {
        let mut layers: Vec<(Vec<usize>, Rect)> = self
            .window_overlays(window)
            .iter()
            .flat_map(|(index, layer)| {
                self.layer_covers(layer)
                    .into_iter()
                    .map(move |cover| (vec![*index], cover))
            })
            .chain(
                self.above_embeds_in(window, false)
                    .map(|(node, rect)| (self.paint_order(node), rect)),
            )
            .collect();
        layers.sort_by(|(left, _), (right, _)| left.cmp(right));
        layers
    }

    /// Where `node` is drawn among all the document draws: later is over earlier.
    pub fn paint_order(&self, node: NodeId) -> Vec<usize> {
        self.order_by(&self.layers(), node, |parent, child| {
            let siblings = self.arena.get(parent).pointer_children(self);
            let mut siblings = siblings.iter();
            siblings.position(|sibling| *sibling == child)
        })
    }

    /// The `paint_order` of each of `nodes`, which looks up the places of all the children of a
    /// parent above them once.
    pub fn paint_orders(&self, nodes: &[NodeId]) -> Vec<Vec<usize>> {
        let layers = self.layers();
        let mut places: HashMap<NodeId, HashMap<NodeId, usize>> = HashMap::default();
        let mut place = |parent, child| {
            let siblings = places.entry(parent).or_insert_with(|| {
                let siblings = self.arena.get(parent).pointer_children(self);
                siblings.iter().copied().zip(0..).collect()
            });
            siblings.get(&child).copied()
        };
        let orders = nodes.iter();
        orders
            .map(|node| self.order_by(&layers, *node, &mut place))
            .collect()
    }

    /// The `paint_order` of `node`, where `place` says which of a parent's children one is.
    fn order_by(
        &self,
        layers: &Layers,
        node: NodeId,
        mut place: impl FnMut(NodeId, NodeId) -> Option<usize>,
    ) -> Vec<usize> {
        let mut path = Vec::new();
        let mut current = node;
        let layer = loop {
            if let Some(overlay) = self.arena.kind_of::<OverlayNode>(current)
                && let Some(index) = layers.index_of(overlay)
            {
                break index;
            }
            let Some(parent) = self.arena.parent(current) else {
                break 0;
            };
            path.push(place(parent, current).unwrap_or_default());
            current = parent;
        };
        path.push(layer);
        path.reverse();
        path
    }

    pub(crate) fn in_blocked(
        &self,
        layers: &Layers,
        at: usize,
        node: Option<NodeId>,
        pos: Pos2,
    ) -> Option<NodeOf<OverlayNode>> {
        layers
            .iter()
            .enumerate()
            .skip(at + 1)
            .find_map(|(_, layer)| {
                if layer.kind != LayerKind::BlocksParent {
                    return None;
                }
                let blocked = layer.hangs_from?;
                let inside = node.is_some_and(|node| self.is_within(node, blocked))
                    || (self.layer_of(layers, blocked) == Some(at)
                        && self
                            .rects
                            .visible(&blocked)
                            .is_some_and(|rect| rect.contains_half_open(pos)));
                inside.then_some(layer.overlay?)
            })
    }
}

/// The parts of `rect` outside every rect of `holes`, as at most four rects per hole.
fn outside(rect: Rect, holes: &[Rect]) -> Vec<Rect> {
    let mut parts = vec![rect];
    for hole in holes.iter().filter(|hole| hole.is_positive()) {
        parts = parts
            .into_iter()
            .flat_map(|part| {
                let cut = part.intersect(*hole);
                if !cut.is_positive() {
                    return vec![part];
                }
                [
                    Rect::from_min_max(part.min, Pos2::new(part.max.x, cut.min.y)),
                    Rect::from_min_max(Pos2::new(part.min.x, cut.max.y), part.max),
                    Rect::from_min_max(
                        Pos2::new(part.min.x, cut.min.y),
                        Pos2::new(cut.min.x, cut.max.y),
                    ),
                    Rect::from_min_max(
                        Pos2::new(cut.max.x, cut.min.y),
                        Pos2::new(part.max.x, cut.max.y),
                    ),
                ]
                .into_iter()
                .filter(Rect::is_positive)
                .collect()
            })
            .collect();
    }
    parts
}
