use std::cell::Ref;
use std::rc::Rc;

use be_lib_stable_hash::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering};

use accesskit::{
    Action, ActionData, ActionRequest, Affine, Node, NodeId as AccessNodeId, Rect as AccessRect,
    Role, Tree, TreeId, TreeUpdate,
};

use crate::base::offset::OffsetNode;
use crate::base::overlay::OverlayNode;
use crate::focus::focus_of;
use beui_types::Direction;

pub const LAYER_CLASS: &str = "beui-layer";
pub const TEST_ID_SEPARATOR: char = '\u{1f}';
use crate::base::text::TextNode;
use crate::document::Document;
use crate::layer::LayerKind;
use crate::node::{
    ANCESTOR_LIMIT, Arena, NodeMap, Placed, Rects, SPACE_SLOTS, SpaceId, SpaceTransform,
};
use beui_types::NodeId;
use beui_types::WindowId;
use beui_types::{Key, KeyPress, Modifiers};
use beui_types::{Pos2, Rect, Vec2};

pub const WINDOW_NODE: AccessNodeId = AccessNodeId(0);
/// A node's id is `document << DOCUMENT_SHIFT | local`: each document numbers its own nodes.
pub const DOCUMENT_SHIFT: u32 = 40;
const GENERATION_SHIFT: u32 = 32;
const SLOT_SHIFT: u32 = 30;
const SLOT_MASK: u32 = 0b11;
const INDEX_MASK: u32 = (1 << SLOT_SHIFT) - 1;
/// How far what fills a part may reach past it, in points: by rounding alone.
const PART_SLACK: f32 = 0.5;
const FALLBACK_NUMERIC_STEP: f64 = 0.05;
static NEXT_DOCUMENT_ID: AtomicU32 = AtomicU32::new(1);

#[derive(Clone)]
pub struct Fragment {
    pub nodes: Vec<(AccessNodeId, Node)>,
    pub root: AccessNodeId,
    pub focus: Option<AccessNodeId>,
    pub windows: Vec<(AccessNodeId, WindowId)>,
    pub window_roots: Vec<(WindowId, AccessNodeId)>,
    pub focus_window: Option<WindowId>,
    pub focus_layer: Option<u64>,
    pub escaped: Vec<(AccessNodeId, u64)>,
    pub escaped_roots: Vec<(u64, AccessNodeId)>,
    /// Each escaped layer's frame: where its overlay is drawn in its window.
    pub escaped_frames: Vec<(u64, SpaceTransform)>,
}

impl Fragment {
    /// A fragment of a single tree under `root`, as an app's grafted screen is: in no window or
    /// layer of its own.
    pub fn new(
        nodes: Vec<(AccessNodeId, Node)>,
        root: AccessNodeId,
        focus: Option<AccessNodeId>,
    ) -> Self {
        Self {
            nodes,
            root,
            focus,
            windows: Vec::new(),
            window_roots: Vec::new(),
            focus_window: None,
            focus_layer: None,
            escaped: Vec::new(),
            escaped_roots: Vec::new(),
            escaped_frames: Vec::new(),
        }
    }

    pub fn scale(&mut self, scale: f32) {
        let root = self.root;
        for (id, node) in &mut self.nodes {
            if *id == root {
                let local = node.transform().copied().unwrap_or(Affine::IDENTITY);
                node.set_transform(Affine::scale(scale.into()) * local);
            }
        }
    }
}

pub fn next_document_id() -> u32 {
    NEXT_DOCUMENT_ID.fetch_add(1, Ordering::Relaxed)
}

pub fn reference(id: NodeId) -> AccessNodeId {
    AccessNodeId((u64::from(id.generation() as u8) << GENERATION_SHIFT) | u64::from(id.index()))
}

pub fn document_of(id: AccessNodeId) -> u64 {
    id.0 >> DOCUMENT_SHIFT
}

pub fn tree_update(
    title: &str,
    viewport: Vec2,
    scale: f32,
    fragments: Vec<Fragment>,
) -> TreeUpdate {
    let mut root = Node::new(Role::Window);
    root.set_label(title);
    root.set_bounds(AccessRect::new(
        0.0,
        0.0,
        viewport.x.into(),
        viewport.y.into(),
    ));
    root.set_transform(Affine::scale(scale.into()));
    root.set_children(
        fragments
            .iter()
            .map(|fragment| fragment.root)
            .collect::<Vec<_>>(),
    );
    let focus = fragments
        .iter()
        .find_map(|fragment| fragment.focus)
        .unwrap_or(WINDOW_NODE);
    let mut nodes = vec![(WINDOW_NODE, root)];
    nodes.extend(fragments.into_iter().flat_map(|fragment| fragment.nodes));
    TreeUpdate {
        nodes,
        tree: Some(Tree {
            root: WINDOW_NODE,
            toolkit_name: Some("beui".to_owned()),
            toolkit_version: Some(env!("CARGO_PKG_VERSION").to_owned()),
        }),
        tree_id: TreeId::ROOT,
        focus,
    }
}

pub fn window_tree_update(
    window: WindowId,
    title: &str,
    viewport: Vec2,
    scale: f32,
    fragments: &[Fragment],
) -> TreeUpdate {
    let roots: Vec<AccessNodeId> = fragments
        .iter()
        .flat_map(|fragment| &fragment.window_roots)
        .filter(|(held, _)| *held == window)
        .map(|(_, root)| *root)
        .collect();
    let mut root = Node::new(Role::Window);
    root.set_label(title);
    root.set_bounds(AccessRect::new(
        0.0,
        0.0,
        viewport.x.into(),
        viewport.y.into(),
    ));
    root.set_transform(Affine::scale(scale.into()));
    root.set_children(roots);
    let focus = fragments
        .iter()
        .filter(|fragment| fragment.focus_window == Some(window) && fragment.focus_layer.is_none())
        .find_map(|fragment| fragment.focus)
        .unwrap_or(WINDOW_NODE);
    let other_roots = view_roots(fragments);
    let mut nodes = vec![(WINDOW_NODE, root)];
    for fragment in fragments {
        // What no other window or layer holds is in the main one.
        let elsewhere = fragment.escaped.iter().map(|(id, _)| (*id, None));
        let others = fragment.windows.iter().map(|(id, held)| (*id, Some(*held)));
        let views: HashMap<AccessNodeId, Option<WindowId>> = others.chain(elsewhere).collect();
        let main = Some(WindowId::MAIN);
        nodes.extend(
            fragment
                .nodes
                .iter()
                .filter(|(id, _)| views.get(id).copied().unwrap_or(main) == Some(window))
                .map(|(id, node)| (*id, own_children(node, &other_roots))),
        );
    }
    TreeUpdate {
        nodes,
        tree: Some(Tree {
            root: WINDOW_NODE,
            toolkit_name: Some("beui".to_owned()),
            toolkit_version: Some(env!("CARGO_PKG_VERSION").to_owned()),
        }),
        tree_id: TreeId::ROOT,
        focus,
    }
}

/// Every node that roots a view's tree (`Fragment::window_roots`, `Fragment::escaped_roots`):
/// each is left out of the children of the node above it, which is in another view.
fn view_roots(fragments: &[Fragment]) -> HashSet<AccessNodeId> {
    fragments
        .iter()
        .flat_map(|fragment| {
            let windows = fragment.window_roots.iter().map(|(_, root)| *root);
            windows.chain(fragment.escaped_roots.iter().map(|(_, root)| *root))
        })
        .collect()
}

/// `node` with only the children in its own view: those rooting another view left out.
fn own_children(node: &Node, roots: &HashSet<AccessNodeId>) -> Node {
    let mut node = node.clone();
    if node.children().iter().any(|child| roots.contains(child)) {
        let kept: Vec<AccessNodeId> = node
            .children()
            .iter()
            .copied()
            .filter(|child| !roots.contains(child))
            .collect();
        node.set_children(kept);
    }
    node
}

pub fn escaped_tree_update(
    layer: u64,
    viewport: Vec2,
    to_view: (Vec2, Vec2),
    fragments: &[Fragment],
) -> Option<TreeUpdate> {
    let (to_view, to_view_axes) = to_view;
    let frame = fragments.iter().find_map(|fragment| {
        fragment
            .escaped_frames
            .iter()
            .find(|(held, _)| *held == layer)
            .map(|(_, frame)| *frame)
    })?;
    let roots: Vec<AccessNodeId> = fragments
        .iter()
        .flat_map(|fragment| &fragment.escaped_roots)
        .filter(|(held, _)| *held == layer)
        .map(|(_, root)| *root)
        .collect();
    let scale = Vec2::new(to_view_axes.x * frame.scale, to_view_axes.y * frame.scale);
    let offset = Vec2::new(
        to_view.x + to_view_axes.x * frame.offset.x,
        to_view.y + to_view_axes.y * frame.offset.y,
    );
    let inverse = |at: f32, offset: f32, scale: f32| match scale.abs() > f32::EPSILON {
        true => f64::from((at - offset) / scale),
        false => 0.0,
    };
    let mut window = Node::new(Role::Window);
    window.set_bounds(AccessRect::new(
        inverse(0.0, offset.x, scale.x),
        inverse(0.0, offset.y, scale.y),
        inverse(viewport.x, offset.x, scale.x),
        inverse(viewport.y, offset.y, scale.y),
    ));
    window.set_transform(Affine::new([
        f64::from(scale.x),
        0.0,
        0.0,
        f64::from(scale.y),
        f64::from(offset.x),
        f64::from(offset.y),
    ]));
    window.set_children(roots);
    let focus = fragments
        .iter()
        .filter(|fragment| fragment.focus_layer == Some(layer))
        .find_map(|fragment| fragment.focus)
        .unwrap_or(WINDOW_NODE);
    let other_roots = view_roots(fragments);
    let mut nodes = vec![(WINDOW_NODE, window)];
    for fragment in fragments {
        let inside = fragment.escaped.iter().filter(|(_, held)| *held == layer);
        let inside: HashSet<AccessNodeId> = inside.map(|(id, _)| *id).collect();
        nodes.extend(
            fragment
                .nodes
                .iter()
                .filter(|(id, _)| inside.contains(id))
                .map(|(id, node)| (*id, own_children(node, &other_roots))),
        );
    }
    Some(TreeUpdate {
        nodes,
        tree: Some(Tree {
            root: WINDOW_NODE,
            toolkit_name: Some("beui".to_owned()),
            toolkit_version: Some(env!("CARGO_PKG_VERSION").to_owned()),
        }),
        tree_id: TreeId::ROOT,
        focus,
    })
}

#[derive(Default)]
pub struct AccessibilityTree {
    root: Option<NodeId>,
    entries: NodeMap<Entry>,
    spaces: HashMap<SpaceId, (Entry, u64)>,
    parents: NodeMap<NodeId>,
    marks: NodeMap<u64>,
    reached: NodeMap<u64>,
    gathered: NodeMap<Gathering>,
    detached: NodeMap<Spot>,
    moved: Vec<SpaceId>,
    pass: u64,
    focus: Option<AccessNodeId>,
    changed: Vec<SpaceId>,
    orphaned: Vec<AccessNodeId>,
    scale: Option<f32>,
    inert: HashSet<NodeId>,
    /// The nodes that root a view's tree, in the order the whole tree has them: each node whose
    /// parent is in another view, or that has none (`Document::split_into_views`).
    roots: Vec<(AccessNodeId, View)>,
    /// `roots` and the nodes that hold them, as they were put in order last.
    rooted: HashSet<NodeId>,
    /// What each surface the document is drawn on shows of it, while it is drawn on several
    /// (`Accessibility::set_parts`): each, by its number, a view of its own.
    parts: Rc<[(u64, Rect)]>,
    /// The outermost nodes that show in one part alone, but for overlays, with that part: what
    /// they hold is in it.
    parted: Rc<NodeMap<u64>>,
    /// The nodes that are in no one part, with where each was as what it holds was looked at.
    spanning: NodeMap<Rect>,
}

/// Where a node of a document whose windows or escaped layers are each a view of their own is
/// described: in a window's tree, or in an escaped layer's. A part's is a layer's by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum View {
    Window(WindowId),
    Layer(u64),
}

#[derive(Clone, Copy, PartialEq)]
struct Spot {
    frame: Option<SpaceId>,
    at: Pos2,
    scale: f32,
}

#[derive(Clone, Copy)]
struct Frame {
    space: Option<SpaceId>,
    shift: Vec2,
    scale: f32,
    walk: Option<SpaceId>,
    /// Whether what holds it is in one part (`AccessibilityTree::parts`).
    parted: bool,
    /// Whether that changed, so all of it is worked out anew.
    afresh: bool,
}

impl Frame {
    const SCREEN: Self = Self {
        space: None,
        shift: Vec2::ZERO,
        scale: 1.0,
        walk: None,
        parted: false,
        afresh: false,
    };

    fn within(self, space: SpaceId) -> Self {
        Self {
            space: Some(space),
            shift: Vec2::ZERO,
            scale: 1.0,
            walk: Some(space),
            ..self
        }
    }
}

struct Entry {
    node: Node,
    focus: Option<AccessNodeId>,
    key: Spot,
    /// The view it was sent in last, none for the main window's
    /// (`Document::split_into_views`).
    view: Option<View>,
}

/// Which view each node sent is in, and the nodes that root each view's tree
/// (`Document::split_into_views`).
#[derive(Default)]
struct Views {
    windows: Vec<(AccessNodeId, WindowId)>,
    window_roots: Vec<(WindowId, AccessNodeId)>,
    escaped: Vec<(AccessNodeId, u64)>,
    escaped_roots: Vec<(u64, AccessNodeId)>,
}

/// Which part each node of a document drawn on several surfaces is described in
/// (`AccessibilityTree::parts`): with the overlay holding it, in the one that shows most in, else
/// with the outermost node holding it that shows in one alone. What shows in several is in the
/// first.
struct Parting<'a> {
    document: &'a Document,
    parts: Rc<[(u64, Rect)]>,
    parted: Rc<NodeMap<u64>>,
    overlays: HashMap<NodeId, u64>,
}

impl Parting<'_> {
    fn first(&self) -> u64 {
        self.parts.first().map_or(0, |(part, _)| *part)
    }

    /// The part `node` is in, and what it is there with.
    fn of(&self, node: NodeId) -> (u64, Option<NodeId>) {
        let mut outermost = (self.first(), None);
        let mut current = Some(node);
        for _ in 0..ANCESTOR_LIMIT {
            let Some(id) = current else {
                break;
            };
            if let Some(part) = self.overlays.get(&id) {
                return (*part, Some(id));
            }
            if let Some(part) = self.parted.get(&id) {
                outermost = (*part, Some(id));
            }
            current = self.document.arena.parent(id);
        }
        outermost
    }
}

#[derive(Default)]
struct Gathered {
    children: Vec<AccessNodeId>,
    focus: Option<AccessNodeId>,
    /// Whether one of them went to another part, so what lists them is sent again.
    parted: bool,
}

struct Gathering {
    children: Vec<AccessNodeId>,
    focus: Option<AccessNodeId>,
    key: Spot,
}

impl AccessibilityTree {
    pub fn mark(&mut self, id: NodeId, arena: &Arena) {
        if self.root.is_none() {
            return;
        }
        let mut current = Some(id);
        while let Some(node) = current {
            if self.marks.get(&node) == Some(&self.pass) {
                return;
            }
            self.marks.insert(node, self.pass);
            current = self
                .parents
                .get(&node)
                .copied()
                .or_else(|| arena.parent(node));
        }
    }

    pub fn mark_placed(&mut self, id: NodeId, parent: Option<NodeId>, arena: &Arena) {
        if let Some(parent) = parent
            && !self.parents.contains_key(&id)
        {
            self.parents.insert(id, parent);
        }
        self.mark(id, arena);
    }

    pub fn move_space(&mut self, space: SpaceId) {
        if self.root.is_some() {
            self.moved.push(space);
        }
    }

    pub fn forget(&mut self, id: NodeId, arena: &Arena) {
        self.mark(id, arena);
        if let Some(entry) = self.entries.remove(&id) {
            self.orphaned.extend_from_slice(entry.node.children());
        }
        self.parents.remove(&id);
        self.marks.remove(&id);
        self.reached.remove(&id);
        self.gathered.remove(&id);
        self.detached.remove(&id);
        self.spanning.remove(&id);
        if self.parted.contains_key(&id) {
            Rc::make_mut(&mut self.parted).remove(&id);
        }
        if !self.spaces.is_empty() {
            for slot in 1..SPACE_SLOTS {
                if let Some((entry, _)) = self.spaces.remove(&SpaceId::inside(id, slot as u8)) {
                    self.orphaned.extend_from_slice(entry.node.children());
                }
            }
        }
    }

    pub fn reset(&mut self) {
        if self.root.is_some() || !self.changed.is_empty() || !self.moved.is_empty() {
            let pass = self.pass;
            *self = Self {
                pass,
                ..Self::default()
            };
        }
    }

    /// Tells of `overlays` again, each now in another view, and of what lists each: what an
    /// overlay holds follows it there (`Document::split_into_views`).
    pub(crate) fn regroup(&mut self, overlays: &[NodeId]) {
        for overlay in overlays {
            if !self.entries.contains_key(overlay) {
                continue;
            }
            self.changed.push(SpaceId::of(*overlay));
            // A node may be described by its own node, by that of a space in it, or by neither.
            let mut above = self.parents.get(overlay).copied();
            while let Some(id) = above {
                let inside = (1..SPACE_SLOTS).map(|slot| SpaceId::inside(id, slot as u8));
                let mut described: Vec<SpaceId> = inside.chain([SpaceId::of(id)]).collect();
                described.retain(|key| self.entry(*key).is_some());
                if !described.is_empty() {
                    self.changed.extend(described);
                    break;
                }
                above = self.parents.get(&id).copied();
            }
        }
    }

    /// The part all of `rect` is in.
    fn part_holding(&self, rect: Option<Rect>) -> Option<u64> {
        let rect = rect?;
        let mut parts = self.parts.iter();
        let held = parts.find(|(_, part)| part.expand(PART_SLACK).contains_rect(rect));
        held.map(|(part, _)| *part)
    }

    fn stale(&self, id: NodeId) -> bool {
        self.marks.get(&id) == Some(&self.pass)
    }

    fn entry(&self, key: SpaceId) -> Option<&Entry> {
        match key.slot() {
            0 => self.entries.get(&key.node()),
            _ => self.spaces.get(&key).map(|(entry, _)| entry),
        }
    }

    fn entry_mut(&mut self, key: SpaceId) -> Option<&mut Entry> {
        match key.slot() {
            0 => self.entries.get_mut(&key.node()),
            _ => self.spaces.get_mut(&key).map(|(entry, _)| entry),
        }
    }

    fn reached(&self, key: SpaceId) -> bool {
        match key.slot() {
            0 => self.reached.get(&key.node()) == Some(&self.pass),
            _ => self
                .spaces
                .get(&key)
                .is_some_and(|(_, reached)| *reached == self.pass),
        }
    }

    fn remove_entry(&mut self, key: SpaceId) -> Option<Entry> {
        match key.slot() {
            0 => self.entries.remove(&key.node()),
            _ => self.spaces.remove(&key).map(|(entry, _)| entry),
        }
    }

    fn purge(&mut self, document: &Document, dropped: Vec<SpaceId>) {
        let mut pending = dropped;
        while let Some(key) = pending.pop() {
            if self.reached(key) {
                continue;
            }
            if let Some(entry) = self.remove_entry(key) {
                pending.extend(
                    entry
                        .node
                        .children()
                        .iter()
                        .filter_map(|child| document.local_key(*child)),
                );
            }
        }
    }

    fn follow_moved_spaces(&mut self, document: &Document) {
        for space in std::mem::take(&mut self.moved) {
            let Some((entry, _)) = self.spaces.get_mut(&space) else {
                continue;
            };
            let mut node = entry.node.clone();
            if !document.place_space(&mut node, space, entry.key) {
                continue;
            }
            if node != entry.node {
                entry.node = node;
                self.changed.push(space);
            }
        }
    }
}

pub struct AccessibilityView<'a> {
    document: &'a Document,
    tree: Ref<'a, AccessibilityTree>,
    root: AccessNodeId,
}

impl AccessibilityView<'_> {
    pub fn root(&self) -> AccessNodeId {
        self.root
    }

    pub fn get(&self, id: &AccessNodeId) -> Option<&Node> {
        let local = self.document.local_key(*id)?;
        self.tree.entry(local).map(|entry| &entry.node)
    }

    pub fn focus(&self) -> Option<AccessNodeId> {
        self.tree.focus
    }

    pub fn id_of(&self, node: NodeId) -> AccessNodeId {
        let described = self.document.described_within(node).unwrap_or(node);
        self.document.access_node_id(described)
    }

    pub fn len(&self) -> usize {
        self.tree.entries.iter().count() + self.tree.spaces.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.tree
            .entries
            .iter()
            .map(|(_, entry)| &entry.node)
            .chain(self.tree.spaces.values().map(|(entry, _)| &entry.node))
    }
}

struct Pass<'a> {
    document: &'a Document,
    tree: &'a mut AccessibilityTree,
    dropped: Vec<SpaceId>,
    described: usize,
    walked: usize,
}

impl Pass<'_> {
    fn locate(&mut self, id: NodeId, placed: Placed, frame: Frame) -> Option<(Spot, Vec2)> {
        let rects = &self.document.rects;
        if placed.space == frame.walk {
            self.tree.detached.remove(&id);
            let key = Spot {
                frame: frame.space,
                at: Pos2::ZERO + frame.shift + placed.rect.min.to_vec2() * frame.scale,
                scale: frame.scale,
            };
            return Some((key, placed.rect.size()));
        }
        let key = detached_spot(rects, id, frame.space)?;
        self.tree.detached.insert(id, key);
        Some((key, placed.rect.size()))
    }

    fn visit(
        &mut self,
        id: NodeId,
        parent: Option<NodeId>,
        frame: Frame,
        force: bool,
        out: &mut Gathered,
    ) {
        let document = self.document;
        if !document.arena.contains(id) {
            return;
        }
        self.walked += 1;
        if let Some(parent) = parent {
            self.tree.parents.insert(id, parent);
        }
        let Some(placed) = document.rects.placed(&id) else {
            return;
        };
        let Some((mut key, size)) = self.locate(id, placed, frame) else {
            return;
        };
        let element = document.arena.get(id);
        if element
            .as_any()
            .downcast_ref::<crate::base::frame::FrameNode>()
            .is_some_and(|frame| frame.accessibility_hidden)
        {
            return;
        }
        let overlay = element.as_any().downcast_ref::<OverlayNode>();
        if overlay.is_some_and(|node| !node.is_open()) {
            return;
        }
        if overlay
            .and_then(|node| node.window.as_ref())
            .is_some_and(|window| document.hosts_window(window))
            && let Some(own) = detached_spot(&document.rects, id, None)
        {
            key.at = own.at;
        }
        let layered = overlay.is_some();
        let own_part = match frame.parted || layered {
            true => None,
            false => self.tree.part_holding(document.rects.get(&id)),
        };
        let part_before = self.tree.parted.get(&id).copied();
        if part_before != own_part {
            out.parted = true;
            let parted = Rc::make_mut(&mut self.tree.parted);
            match own_part {
                Some(part) => _ = parted.insert(id, part),
                None => _ = parted.remove(&id),
            }
        }
        let parts = !self.tree.parts.is_empty();
        // What heads a view is placed by itself, as nothing above it is in that view.
        if parts
            && (layered || own_part.is_some())
            && let Some(own) = detached_spot(&document.rects, id, None)
        {
            key = own;
            self.tree.detached.insert(id, own);
        }
        let frame = Frame {
            parted: parts && (frame.parted || layered || own_part.is_some()),
            afresh: frame.afresh || part_before.is_some() != own_part.is_some(),
            ..frame
        };
        // One in no one part takes what it holds from one to another as it moves, though it moves
        // with what holds it and so is as it was there.
        let rect = document.rects.get(&id);
        let spanning = rect.filter(|_| parts && !frame.parted);
        let moved = self.tree.spanning.get(&id) != spanning.as_ref();
        if moved {
            match spanning {
                Some(rect) => _ = self.tree.spanning.insert(id, rect),
                None => _ = self.tree.spanning.remove(&id),
            }
        }
        let stale = frame.afresh || (moved && spanning.is_some()) || self.tree.stale(id);

        let inert = self.tree.inert.contains(&id);
        let explicit = document.accessibility.get(&id);
        let text = element
            .as_any()
            .downcast_ref::<TextNode>()
            .and_then(TextNode::accessible_text);
        let named = !document.node_test_ids(id).is_empty();
        if explicit.is_none() && text.is_none() && !named && !force && !layered && !inert {
            if !stale
                && let Some(held) = self.tree.gathered.get(&id)
                && held.key == key
            {
                let pass = self.tree.pass;
                for child in &held.children {
                    match document.local_key(*child) {
                        Some(local) if local.slot() == 0 => {
                            self.tree.reached.insert(local.node(), pass);
                        }
                        Some(local) => {
                            if let Some((_, reached)) = self.tree.spaces.get_mut(&local) {
                                *reached = pass;
                            }
                        }
                        None => {}
                    }
                }
                out.children.extend_from_slice(&held.children);
                if held.focus.is_some() {
                    out.focus = held.focus;
                }
                return;
            }
            let mut inner = Gathered::default();
            let within = Frame {
                space: key.frame,
                shift: key.at.to_vec2(),
                scale: key.scale,
                walk: Some(SpaceId::of(id)),
                ..frame
            };
            self.visit_children(id, within, &mut inner);
            out.children.extend_from_slice(&inner.children);
            out.parted |= inner.parted;
            if inner.focus.is_some() {
                out.focus = inner.focus;
            }
            self.tree.gathered.insert(
                id,
                Gathering {
                    children: inner.children,
                    focus: inner.focus,
                    key,
                },
            );
            return;
        }

        let access = document.access_node_id(id);
        self.tree.reached.insert(id, self.tree.pass);
        out.children.push(access);
        if !stale
            && let Some(entry) = self.tree.entries.get(&id)
            && entry.key == key
        {
            if entry.focus.is_some() {
                out.focus = entry.focus;
            }
            return;
        }

        let mut inner = Gathered::default();
        if !inert {
            self.visit_children(id, frame.within(SpaceId::of(id)), &mut inner);
        }
        let resent = inner.parted;
        self.described += 1;
        let (mut node, focus) = document.describe(id, key, size, explicit, text.as_deref(), inner);
        if let Some(description) = document.description(id)
            && node.description().is_none()
            && node.label() != Some(description)
        {
            node.set_description(description.to_owned());
        }
        if layered {
            node.set_class_name(LAYER_CLASS);
        }
        if inert {
            node.set_hidden();
            node.clear_actions();
        }
        if focus.is_some() {
            out.focus = focus;
        }
        self.settle(SpaceId::of(id), node, focus, key);
        if resent {
            self.tree.changed.push(SpaceId::of(id));
        }
    }

    fn visit_children(&mut self, id: NodeId, frame: Frame, out: &mut Gathered) {
        let document = self.document;
        let mut children = Vec::new();
        document
            .arena
            .get(id)
            .for_each_shown_child(&mut |child| children.push(child));
        let inside = |child: NodeId| {
            document
                .rects
                .placed(&child)
                .and_then(|placed| placed.space)
                .filter(|space| space.node() == id && space.slot() > 0)
        };
        let mut entered = [false; SPACE_SLOTS];
        for (index, child) in children.iter().enumerate() {
            let Some(space) = inside(*child) else {
                self.visit(*child, Some(id), frame, false, out);
                continue;
            };
            if std::mem::replace(&mut entered[space.slot() as usize], true) {
                continue;
            }
            let members: Vec<NodeId> = children[index..]
                .iter()
                .copied()
                .filter(|child| inside(*child) == Some(space))
                .collect();
            self.visit_space(space, &members, frame, out);
        }
    }

    fn visit_space(
        &mut self,
        space: SpaceId,
        members: &[NodeId],
        frame: Frame,
        out: &mut Gathered,
    ) {
        let document = self.document;
        let key = Spot {
            frame: frame.space,
            at: Pos2::ZERO + frame.shift,
            scale: frame.scale,
        };
        let mut inner = Gathered::default();
        for member in members {
            self.visit(
                *member,
                Some(space.node()),
                frame.within(space),
                false,
                &mut inner,
            );
        }
        let mut node = Node::new(Role::GenericContainer);
        if !document.place_space(&mut node, space, key) {
            out.children.extend(inner.children);
            out.parted |= inner.parted;
            return;
        }
        node.set_children(inner.children);
        out.children.push(document.access_space_id(space));
        if inner.focus.is_some() {
            out.focus = inner.focus;
        }
        self.settle(space, node, inner.focus, key);
        if inner.parted {
            self.tree.changed.push(space);
        }
    }

    fn settle(&mut self, local: SpaceId, node: Node, focus: Option<AccessNodeId>, key: Spot) {
        let document = self.document;
        match self.tree.entry(local) {
            Some(old) if old.node == node => {}
            Some(old) => {
                if old.node.children() != node.children() {
                    self.dropped.extend(
                        old.node
                            .children()
                            .iter()
                            .filter_map(|child| document.local_key(*child)),
                    );
                }
                self.tree.changed.push(local);
            }
            None => self.tree.changed.push(local),
        }
        let view = self.tree.entry(local).and_then(|old| old.view);
        let entry = Entry {
            node,
            focus,
            key,
            view,
        };
        match local.slot() {
            0 => {
                self.tree.entries.insert(local.node(), entry);
            }
            _ => {
                self.tree.spaces.insert(local, (entry, self.tree.pass));
            }
        }
    }
}

fn detached_spot(rects: &Rects, id: NodeId, frame: Option<SpaceId>) -> Option<Spot> {
    let shown = rects.get(&id)?;
    let around = rects.transform(frame);
    Some(Spot {
        frame,
        at: around.local_pos(shown.min),
        scale: rects.scale_of(&id) / around.scale,
    })
}

impl Document {
    fn refresh_accessibility(&self) -> Option<AccessNodeId> {
        let mut tree = self.accessibility_tree.borrow_mut();
        let Some(root) = self.root else {
            tree.reset();
            return None;
        };
        if tree.root != Some(root) {
            tree.reset();
            tree.root = Some(root);
        }
        let parts = self
            .context()
            .map(|context| context.accessibility().parts());
        if let Some(parts) = parts.filter(|parts| *parts != tree.parts) {
            if parts.is_empty() != tree.parts.is_empty() {
                tree.reset();
                tree.root = Some(root);
            }
            tree.parts = parts;
            // Looks again at what each of them holds.
            tree.spanning = NodeMap::default();
            tree.mark(root, &self.arena);
        }
        if !tree.parts.is_empty() {
            let moved: Vec<NodeId> = tree.moved.iter().map(|space| space.node()).collect();
            for id in moved {
                if tree.spanning.contains_key(&id) {
                    tree.mark(id, &self.arena);
                }
            }
        }
        for id in self.arena.changed() {
            tree.mark(*id, &self.arena);
        }
        let moved: Vec<NodeId> = tree
            .detached
            .iter()
            .filter(|(id, spot)| detached_spot(&self.rects, *id, spot.frame) != Some(**spot))
            .map(|(id, _)| id)
            .collect();
        for id in moved {
            tree.mark(id, &self.arena);
        }
        let inert = self.inert_roots();
        let held = std::mem::replace(&mut tree.inert, inert);
        let mut toggled: Vec<NodeId> = held.symmetric_difference(&tree.inert).copied().collect();
        while let Some(id) = toggled.pop() {
            if self.arena.contains(id) {
                tree.mark(id, &self.arena);
                self.arena
                    .get(id)
                    .for_each_shown_child(&mut |child| toggled.push(child));
            }
        }
        let scale = self.pixels_per_point();
        let rescaled = tree.scale.replace(scale) != Some(scale);

        let mut pass = Pass {
            document: self,
            tree: &mut tree,
            dropped: Vec::new(),
            described: 0,
            walked: 0,
        };
        let mut top = Gathered::default();
        pass.visit(root, None, Frame::SCREEN, true, &mut top);
        let (mut dropped, described, walked) = (pass.dropped, pass.described, pass.walked);
        self.work.note_described(described, walked);
        dropped.extend(
            std::mem::take(&mut tree.orphaned)
                .into_iter()
                .filter_map(|child| self.local_key(child)),
        );
        tree.purge(self, dropped);
        tree.follow_moved_spaces(self);
        tree.pass = tree.pass.wrapping_add(1);
        tree.focus = top.focus;
        let Some(access) = top.children.first().copied() else {
            tree.reset();
            return None;
        };
        if rescaled {
            tree.changed.push(SpaceId::of(root));
        }
        Some(access)
    }

    fn inert_roots(&self) -> HashSet<NodeId> {
        let layers = self.layers();
        if !layers.iter().any(|layer| layer.modal)
            && !layers
                .iter()
                .any(|layer| layer.kind == LayerKind::BlocksParent)
        {
            return HashSet::default();
        }
        let open = self.open_overlays();
        let mut kept = HashSet::default();
        for overlay in open.iter().filter(|overlay| !self.inert(overlay.id())) {
            let mut current = Some(overlay.id());
            while let Some(id) = current {
                if !kept.insert(id) || Some(id) == self.root {
                    break;
                }
                current = self.arena.parent(id);
            }
        }
        let mut candidates: Vec<NodeId> = open.iter().map(|overlay| overlay.id()).collect();
        candidates.extend(
            layers
                .iter()
                .filter(|layer| layer.kind == LayerKind::BlocksParent)
                .filter_map(|layer| layer.hangs_from),
        );
        for id in &kept {
            if self.inert(*id) {
                self.arena
                    .get(*id)
                    .for_each_shown_child(&mut |child| candidates.push(child));
            }
        }
        candidates
            .into_iter()
            .filter(|id| !kept.contains(id) && self.inert(*id))
            .collect()
    }

    /// What to tell of the document this frame: its whole tree if `full`, else what changed of it
    /// and the whole of each of the `asked` windows (`Accessibility::describe_whole`).
    pub fn accessibility_update(&self, full: bool, asked: &[WindowId]) -> Option<Fragment> {
        let root = self.refresh_accessibility()?;
        let mut tree = self.accessibility_tree.borrow_mut();
        let mut changed = std::mem::take(&mut tree.changed);
        let mut nodes: Vec<(AccessNodeId, Node)> = if full {
            let held: HashMap<AccessNodeId, &Node> = tree
                .entries
                .iter()
                .map(|(id, entry)| (self.access_node_id(id), &entry.node))
                .chain(
                    tree.spaces
                        .iter()
                        .map(|(space, (entry, _))| (self.access_space_id(*space), &entry.node)),
                )
                .collect();
            attached(&held, root)
        } else {
            changed.sort_unstable_by_key(|key| {
                (key.node().index(), key.node().generation(), key.slot())
            });
            changed.dedup();
            changed
                .into_iter()
                .filter_map(|key| {
                    let entry = tree.entry(key)?;
                    Some((self.access_space_id(key), entry.node.clone()))
                })
                .collect()
        };
        if !full && !asked.is_empty() {
            self.add_views(&tree, root, asked, &mut nodes);
        }
        drop(tree);
        let (parts, split) = {
            let tree = self.accessibility_tree.borrow();
            // What is one view again still has to be told of what was in another.
            (!tree.parts.is_empty(), tree.roots.len() > 1)
        };
        let views = match split || parts || self.opens_windows() || self.escapes.any() {
            true => self.split_into_views(&mut nodes, root, full),
            false => Views::default(),
        };
        let escaped_frames = self.escaped_frames();
        let focus = self.accessibility_tree.borrow().focus;
        let focused = focus.and_then(|focus| self.local_key(focus));
        let focus_window = focused.map(|focus| self.window_of(focus.node()));
        let focus_layer = focused.and_then(|focus| match parts {
            true => Some(self.parting().of(focus.node()).0),
            false => self.escape_holding(focus.node()),
        });
        Some(Fragment {
            nodes,
            root,
            focus,
            windows: views.windows,
            window_roots: views.window_roots,
            focus_window,
            focus_layer,
            escaped: views.escaped,
            escaped_roots: views.escaped_roots,
            escaped_frames,
        })
    }

    /// Adds what `nodes` lacks of the `asked` windows, as they were split last: what went to one
    /// since is added as it is split (`split_into_views`).
    fn add_views(
        &self,
        tree: &AccessibilityTree,
        root: AccessNodeId,
        asked: &[WindowId],
        nodes: &mut Vec<(AccessNodeId, Node)>,
    ) {
        let mut roots: HashMap<AccessNodeId, View> = tree.roots.iter().copied().collect();
        roots.entry(root).or_insert(View::Window(WindowId::MAIN));
        let mut sent: HashSet<AccessNodeId> = nodes.iter().map(|(id, _)| *id).collect();
        let mut pending: Vec<AccessNodeId> = roots
            .iter()
            .filter(|(_, view)| matches!(view, View::Window(window) if asked.contains(window)))
            .map(|(id, _)| *id)
            .collect();
        while let Some(id) = pending.pop() {
            let Some(entry) = self.local_key(id).and_then(|key| tree.entry(key)) else {
                continue;
            };
            let children = entry.node.children().iter().copied();
            pending.extend(children.filter(|child| !roots.contains_key(child)));
            if sent.insert(id) {
                nodes.push((id, entry.node.clone()));
            }
        }
    }

    /// Which view each of `nodes` is in, and the nodes that root each view's tree: those whose
    /// parent is in another view, or that have none, whether or not the window's or layer's
    /// own node is described. The roots are kept across frames (`AccessibilityTree::roots`),
    /// worked out anew from a `full` update and otherwise followed through the nodes it sends:
    /// a node sent says again which of its children are in its own view. A node that moved to
    /// another view is added to `nodes` with all it holds, though nothing of it changed: that
    /// view's tree was never sent it.
    ///
    /// Drawn on several surfaces, the document is a view for each (`Parting`).
    fn split_into_views(
        &self,
        nodes: &mut Vec<(AccessNodeId, Node)>,
        root: AccessNodeId,
        full: bool,
    ) -> Views {
        let escapes = self.escapes.any();
        let parting = self.parting();
        // Each node's view, and what heads it there where the document is parted.
        let mut seen: HashMap<AccessNodeId, Option<(View, Option<NodeId>)>> = HashMap::default();
        let mut view_of = |id: AccessNodeId| {
            *seen.entry(id).or_insert_with(|| {
                let node = self.local_key(id)?.node();
                if !parting.parts.is_empty() {
                    let (part, head) = parting.of(node);
                    return Some((View::Layer(part), head));
                }
                if escapes && let Some(layer) = self.escape_holding(node) {
                    return Some((View::Layer(layer), None));
                }
                Some((View::Window(self.window_of(node)), None))
            })
        };
        let mut views = Views::default();
        let mut tree = self.accessibility_tree.borrow_mut();
        let mut roots = std::mem::take(&mut tree.roots);
        if full {
            roots.clear();
        }
        if !roots.iter().any(|(held, _)| *held == root)
            && let Some((view, _)) = view_of(root)
        {
            roots.insert(0, (root, view));
        }
        let mut sent: HashSet<AccessNodeId> = nodes.iter().map(|(id, _)| *id).collect();
        // An overlay that went to another part goes there whole, though it may not have changed,
        // and so does what is in no one part once another is the first.
        let whole = parting.overlays.iter().map(|(id, part)| (*id, *part));
        let first = tree.root.filter(|_| !parting.parts.is_empty());
        let first = first.map(|top| (top, parting.of(top).0));
        for (node, part) in whole.chain(first) {
            let id = self.access_node_id(node);
            if let Some(entry) = tree.entries.get(&node)
                && entry.view != Some(View::Layer(part))
                && sent.insert(id)
            {
                nodes.push((id, entry.node.clone()));
            }
        }
        let mut reordered = full;
        let mut at = 0;
        while let Some((id, node)) = nodes.get(at) {
            let (id, children) = (*id, node.children().to_vec());
            at += 1;
            let key = self.local_key(id);
            reordered |= key.is_some_and(|key| tree.rooted.contains(&key.node()));
            let Some((view, head)) = view_of(id) else {
                continue;
            };
            if let Some(root) = roots.iter_mut().find(|(held, _)| *held == id) {
                root.1 = view;
            }
            match view {
                View::Window(window) if !window.is_main() => views.windows.push((id, window)),
                View::Window(_) => {}
                View::Layer(layer) => views.escaped.push((id, layer)),
            }
            if let Some(entry) = self.local_key(id).and_then(|key| tree.entry_mut(key)) {
                entry.view = Some(view);
            }
            for child in &children {
                let Some((own, own_head)) = view_of(*child) else {
                    continue;
                };
                if !sent.contains(child)
                    && let Some(entry) = self.local_key(*child).and_then(|key| tree.entry(key))
                    && entry.view.unwrap_or(View::Window(WindowId::MAIN)) != own
                {
                    sent.insert(*child);
                    nodes.push((*child, entry.node.clone()));
                }
                let at = roots.iter().position(|(held, _)| held == child);
                match ((own, own_head) != (view, head), at) {
                    (true, Some(at)) => roots[at].1 = own,
                    (true, None) => {
                        roots.push((*child, own));
                        reordered = true;
                    }
                    (false, Some(at)) => {
                        roots.remove(at);
                    }
                    (false, None) => {}
                }
            }
        }
        // A root no longer described is no longer one.
        roots.retain(|(id, _)| {
            self.local_key(*id)
                .is_some_and(|key| tree.entry(key).is_some())
        });
        if reordered && roots.len() > 1 {
            (roots, tree.rooted) = self.in_tree_order(&tree, root, &roots);
        }
        for (id, view) in &roots {
            match *view {
                View::Window(window) => views.window_roots.push((window, *id)),
                View::Layer(layer) => views.escaped_roots.push((layer, *id)),
            }
        }
        tree.roots = roots;
        views
    }

    /// `roots` in the order the tree under `top` has them, and the nodes that are or hold one.
    fn in_tree_order(
        &self,
        tree: &AccessibilityTree,
        top: AccessNodeId,
        roots: &[(AccessNodeId, View)],
    ) -> (Vec<(AccessNodeId, View)>, HashSet<NodeId>) {
        let mut rooted: HashSet<NodeId> = HashSet::default();
        for (root, _) in roots {
            let mut current = self.local_key(*root).map(|key| key.node());
            while let Some(id) = current.filter(|id| rooted.insert(*id)) {
                current = self.arena.parent(id);
            }
        }
        let views: HashMap<AccessNodeId, View> = roots.iter().copied().collect();
        let mut ordered = Vec::new();
        let mut pending = vec![top];
        while let Some(id) = pending.pop() {
            let key = self.local_key(id);
            let Some(key) = key.filter(|key| rooted.contains(&key.node())) else {
                continue;
            };
            ordered.extend(views.get(&id).map(|view| (id, *view)));
            if let Some(entry) = tree.entry(key) {
                pending.extend(entry.node.children().iter().rev());
            }
        }
        (ordered, rooted)
    }

    /// Which part each open overlay shows most in, and what the main tree's parts are.
    fn parting(&self) -> Parting<'_> {
        let tree = self.accessibility_tree.borrow();
        let parts = Rc::clone(&tree.parts);
        let overlays = match parts.is_empty() {
            true => Vec::new(),
            false => self.open_overlays(),
        };
        let overlays = overlays.into_iter().map(|overlay| {
            let content = self
                .content_of_overlay(overlay.id())
                .unwrap_or(overlay.id());
            let rect = self.rects.get(&content).unwrap_or(Rect::ZERO);
            let shown = |part: &Rect| {
                let shown = part.intersect(rect);
                shown.width().max(0.0) * shown.height().max(0.0)
            };
            let mut most = (parts.first().map_or(0, |(part, _)| *part), 0.0);
            for (part, area) in parts.iter() {
                if shown(area) > most.1 {
                    most = (*part, shown(area));
                }
            }
            (overlay.id(), most.0)
        });
        Parting {
            document: self,
            overlays: overlays.collect(),
            parted: Rc::clone(&tree.parted),
            parts,
        }
    }

    /// Each escaped layer's frame: where its overlay, described, is drawn in its window.
    fn escaped_frames(&self) -> Vec<(u64, SpaceTransform)> {
        let parts = Rc::clone(&self.accessibility_tree.borrow().parts);
        if !parts.is_empty() {
            let parts = parts.iter();
            return parts
                .map(|(part, _)| (*part, SpaceTransform::IDENTITY))
                .collect();
        }
        if !self.escapes.any() {
            return Vec::new();
        }
        let tree = self.accessibility_tree.borrow();
        self.escapes
            .overlays()
            .filter_map(|(overlay, layer)| {
                let entry = tree.entries.get(&overlay)?;
                Some((layer, self.rects.transform(entry.key.frame)))
            })
            .collect()
    }

    pub fn accessibility_view(&self) -> Option<AccessibilityView<'_>> {
        let root = self.refresh_accessibility()?;
        Some(AccessibilityView {
            document: self,
            tree: self.accessibility_tree.borrow(),
            root,
        })
    }

    fn place_space(&self, node: &mut Node, space: SpaceId, key: Spot) -> bool {
        let (Some(_), Some(host)) = (self.rects.space_of(space), self.rects.get(&space.node()))
        else {
            return false;
        };
        let around = self.rects.transform(key.frame);
        let inner = self.rects.transform(Some(space));
        let at = around.local_pos(Pos2::ZERO + inner.offset);
        let scale = inner.scale / around.scale;
        node.set_transform(
            Affine::translate((at.x as f64, at.y as f64)) * Affine::scale(scale as f64),
        );
        let seen = inner.local_rect(host);
        node.set_bounds(AccessRect::new(
            seen.min.x as f64,
            seen.min.y as f64,
            seen.max.x as f64,
            seen.max.y as f64,
        ));
        true
    }

    fn describe(
        &self,
        id: NodeId,
        key: Spot,
        size: Vec2,
        explicit: Option<&Node>,
        text: Option<&str>,
        inner: Gathered,
    ) -> (Node, Option<AccessNodeId>) {
        let mut focus = inner.focus;
        let mut node = if let Some(node) = explicit {
            let mut node = node.clone();
            self.resolve_references(&mut node);
            if let Some(text) = text
                && node.label().is_none()
                && node.value().is_none()
            {
                match node.role() {
                    Role::Label => node.set_value(text),
                    _ => node.set_label(text),
                }
            }
            node
        } else if let Some(text) = text {
            let mut node = Node::new(Role::Label);
            node.set_value(text);
            node
        } else {
            Node::new(Role::GenericContainer)
        };
        let offset = key.at.to_vec2();
        if key.scale != 1.0 {
            node.set_transform(
                Affine::translate((offset.x as f64, offset.y as f64))
                    * Affine::scale(key.scale as f64),
            );
        } else if offset != Vec2::ZERO {
            node.set_transform(Affine::translate((offset.x as f64, offset.y as f64)));
        }
        node.set_bounds(AccessRect::new(0.0, 0.0, size.x.into(), size.y.into()));
        node.set_children(inner.children);
        let test_ids = self.node_test_ids(id);
        if !test_ids.is_empty() {
            node.set_author_id(test_ids.join(&TEST_ID_SEPARATOR.to_string()));
        }

        if explicit.is_some() {
            if node.is_disabled() {
                node.clear_actions();
            } else {
                if matches!(node.role(), Role::Slider | Role::SpinButton) {
                    node.add_action(Action::Increment);
                    node.add_action(Action::Decrement);
                    node.add_action(Action::SetValue);
                }
                if is_text_input(node.role()) {
                    node.add_action(Action::ReplaceSelectedText);
                    node.add_action(Action::SetValue);
                }
                let bridges_focus = node.supports_action(Action::Focus)
                    || node.supports_action(Action::Click)
                    || is_focusable_control(node.role());
                if bridges_focus && let Some(focusable) = self.first_focusable_within(id) {
                    node.add_action(Action::Focus);
                    if self.focusable_can_activate(focusable) {
                        node.add_action(Action::Click);
                    }
                    if self.input.focused == Some(focusable) {
                        focus = Some(self.access_node_id(id));
                    }
                }
            }
        } else if self.input.focused == Some(id) {
            node.add_action(Action::Focus);
            focus = Some(self.access_node_id(id));
        }
        (node, focus)
    }

    fn resolve_references(&self, node: &mut Node) {
        let Some(referenced) = node.active_descendant() else {
            return;
        };
        if document_of(referenced) != 0 {
            return;
        }
        let local = self
            .arena
            .id_at(referenced.0 as u32 & INDEX_MASK)
            .filter(|local| (referenced.0 >> GENERATION_SHIFT) as u8 == local.generation() as u8);
        match local.and_then(|local| self.described_within(local)) {
            Some(local) => node.set_active_descendant(self.access_node_id(local)),
            None => node.clear_active_descendant(),
        }
    }

    pub(crate) fn handle_accessibility_action(&mut self, request: ActionRequest) -> bool {
        let Some(target) = self.local_node_id(request.target_node) else {
            return false;
        };
        if !self.contains(target) || self.inert(target) {
            return true;
        }
        if request.action == Action::ScrollIntoView {
            self.reveal_node(target);
            return true;
        }
        if self
            .accessibility
            .get(&target)
            .is_some_and(Node::is_disabled)
        {
            return true;
        }
        let focusable = self.first_focusable_within(target);
        let refocus = request.action == Action::Focus && focusable == self.input.focused;
        if !refocus {
            self.set_focus_visible(true);
        }
        match request.action {
            Action::Focus => {
                if let Some(focusable) = focusable {
                    self.update_focus(Some(focusable));
                }
            }
            Action::Blur => {
                if focusable == self.input.focused {
                    self.update_focus(None);
                }
            }
            Action::Click => {
                self.input.keys_at_hand = false;
                if let Some(focusable) = focusable {
                    self.press_focus(Some(focusable));
                    self.activate_focusable(focusable);
                }
            }
            Action::Increment => {
                if let Some(focusable) = focusable {
                    self.step_focusable(focusable, 1.0);
                }
            }
            Action::Decrement => {
                if let Some(focusable) = focusable {
                    self.step_focusable(focusable, -1.0);
                }
            }
            Action::ReplaceSelectedText => {
                if let (Some(focusable), Some(ActionData::Value(value))) = (focusable, request.data)
                {
                    self.update_focus(Some(focusable));
                    self.text_focused(&value);
                }
            }
            Action::SetValue => match (focusable, request.data) {
                (Some(focusable), Some(ActionData::Value(value))) => {
                    self.update_focus(Some(focusable));
                    self.key_focused(KeyPress {
                        key: Key::A,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::CTRL,
                    });
                    self.text_focused(&value);
                }
                (Some(focusable), Some(ActionData::NumericValue(value))) => {
                    let node = self.accessibility.get(&target);
                    let current = node.and_then(Node::numeric_value).unwrap_or(value);
                    let step = node
                        .and_then(Node::numeric_value_step)
                        .filter(|step| step.is_finite() && *step > 0.0)
                        .unwrap_or(FALLBACK_NUMERIC_STEP);
                    self.step_focusable(focusable, ((value - current) / step) as f32);
                }
                _ => {}
            },
            Action::ScrollUp
            | Action::ScrollDown
            | Action::ScrollLeft
            | Action::ScrollRight
            | Action::SetScrollOffset => {
                if let Some(scroll) = self.first_offset_within(target)
                    && let Some(position) = self.offset_position(scroll)
                {
                    let direction = self.arena.get_as::<OffsetNode>(scroll).direction;
                    let offset = match (request.action, request.data, direction) {
                        (Action::ScrollUp, _, Direction::Vertical)
                        | (Action::ScrollLeft, _, Direction::Horizontal) => {
                            position.offset - position.clear()
                        }
                        (Action::ScrollDown, _, Direction::Vertical)
                        | (Action::ScrollRight, _, Direction::Horizontal) => {
                            position.offset + position.clear()
                        }
                        (
                            Action::SetScrollOffset,
                            Some(ActionData::SetScrollOffset(point)),
                            Direction::Vertical,
                        ) => point.y as f32,
                        (
                            Action::SetScrollOffset,
                            Some(ActionData::SetScrollOffset(point)),
                            Direction::Horizontal,
                        ) => point.x as f32,
                        _ => position.offset,
                    };
                    self.set_offset_value(scroll, offset.clamp(0.0, position.max_offset()));
                }
            }
            _ => {}
        }
        true
    }

    fn access_node_id(&self, id: NodeId) -> AccessNodeId {
        self.access_space_id(SpaceId::of(id))
    }

    fn access_space_id(&self, key: SpaceId) -> AccessNodeId {
        let id = key.node();
        AccessNodeId(
            ((self.accessibility_id as u64) << DOCUMENT_SHIFT)
                | (u64::from(id.generation() as u8) << GENERATION_SHIFT)
                | (u64::from(key.slot()) << SLOT_SHIFT)
                | u64::from(id.index()),
        )
    }

    fn local_key(&self, id: AccessNodeId) -> Option<SpaceId> {
        if document_of(id) != self.accessibility_id as u64 {
            return None;
        }
        let local = self
            .arena
            .id_at(id.0 as u32 & INDEX_MASK)
            .filter(|local| (id.0 >> GENERATION_SHIFT) as u8 == local.generation() as u8)?;
        Some(match (id.0 >> SLOT_SHIFT) as u32 & SLOT_MASK {
            0 => SpaceId::of(local),
            slot => SpaceId::inside(local, slot as u8),
        })
    }

    pub fn local_node_id(&self, id: AccessNodeId) -> Option<NodeId> {
        self.local_key(id).map(SpaceId::node)
    }

    pub(crate) fn described_within(&self, id: NodeId) -> Option<NodeId> {
        if self.accessibility.get(&id).is_some() {
            return Some(id);
        }
        self.arena
            .get(id)
            .children()
            .into_iter()
            .find_map(|child| self.described_within(child))
    }

    fn first_focusable_within(&self, id: NodeId) -> Option<NodeId> {
        let element = self.arena.get(id);
        if focus_of(element).is_some() {
            return Some(id);
        }
        element
            .children()
            .into_iter()
            .find_map(|child| self.first_focusable_within(child))
    }

    fn focusable_can_activate(&self, id: NodeId) -> bool {
        focus_of(self.arena.get(id)).is_some_and(|focus| !focus.on_activate.is_empty())
    }
}

fn is_text_input(role: Role) -> bool {
    matches!(
        role,
        Role::TextInput
            | Role::MultilineTextInput
            | Role::SearchInput
            | Role::EmailInput
            | Role::NumberInput
            | Role::PasswordInput
            | Role::PhoneNumberInput
            | Role::UrlInput
    )
}

fn is_focusable_control(role: Role) -> bool {
    matches!(
        role,
        Role::TreeItem
            | Role::GridCell
            | Role::ListBoxOption
            | Role::MenuItem
            | Role::CheckBox
            | Role::RadioButton
            | Role::Button
            | Role::DefaultButton
            | Role::Switch
            | Role::ComboBox
            | Role::EditableComboBox
            | Role::DisclosureTriangle
            | Role::MenuItemCheckBox
            | Role::MenuItemRadio
            | Role::Slider
            | Role::SpinButton
            | Role::Tab
            | Role::Link
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::SearchInput
            | Role::EmailInput
            | Role::NumberInput
            | Role::PasswordInput
            | Role::PhoneNumberInput
            | Role::UrlInput
    )
}

fn attached(held: &HashMap<AccessNodeId, &Node>, root: AccessNodeId) -> Vec<(AccessNodeId, Node)> {
    let mut reached = HashSet::default();
    let mut nodes = Vec::new();
    let mut pending = vec![root];
    while let Some(id) = pending.pop() {
        let Some(node) = held.get(&id).filter(|_| reached.insert(id)) else {
            continue;
        };
        pending.extend(node.children().iter().copied());
        nodes.push((id, (*node).clone()));
    }
    nodes
}

#[cfg(test)]
mod tests;
