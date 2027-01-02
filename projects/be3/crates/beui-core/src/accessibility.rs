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

/// Why accessibility looks at a node: what tells of a change says which it is, so no node is
/// described to find out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Mark(u8);

impl Mark {
    /// It has another place or size; what it is has not changed, nor what it holds.
    pub(crate) const MOVED: Self = Self(1);
    /// What it says of itself changed.
    pub(crate) const OWN: Self = Self(1 << 1);
    /// It may hold other nodes, or in another order.
    pub(crate) const LISTS: Self = Self(1 << 2);
    /// What was kept of it is gone (`AccessibilityTree::forget`).
    const LOST: Self = Self(1 << 3);
    /// All it holds may be in another part.
    const PARTS: Self = Self(1 << 4);

    fn has(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// What is to be looked at of a node in `pass`: itself, for `mark`, and those it lists in `within`.
#[derive(Default)]
struct Marked {
    pass: u64,
    mark: Mark,
    within: Vec<NodeId>,
}

#[derive(Default)]
pub struct AccessibilityTree {
    root: Option<NodeId>,
    entries: NodeMap<Entry>,
    spaces: HashMap<SpaceId, Entry>,
    /// What lists each node: the node it is in, or a space inside that.
    parents: NodeMap<SpaceId>,
    marks: NodeMap<Marked>,
    gathered: NodeMap<Gathering>,
    detached: NodeMap<Spot>,
    /// The spaces that are not within what describes them, as an escaped overlay's is not (it is
    /// the screen's), with where each was told to be: it moves there as either of them does.
    adrift: HashMap<SpaceId, SpaceTransform>,
    moved: Vec<SpaceId>,
    pass: u64,
    focus: Option<AccessNodeId>,
    changed: Vec<SpaceId>,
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

impl Spot {
    /// Whether a node here is told to be where it is in `other`: it says where it is in what lists
    /// it, and that tells itself of listing it.
    fn told_as(self, other: Self) -> bool {
        (self.at, self.scale) == (other.at, other.scale)
    }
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

/// What a node says to what lists it once it was looked at.
#[derive(Clone, Copy, Default)]
struct Told {
    /// Whether what it adds to the list may be other than it was.
    changed: bool,
    /// Whether a node in it went to another part, so what lists it is sent again.
    parted: bool,
    /// Whether nodes came or went in it, which what holds it may read (`reads_within`).
    within: bool,
}

/// What was found of the nodes in one, with their list if it may have changed.
#[derive(Default)]
struct Looked {
    children: Option<Vec<AccessNodeId>>,
    parted: bool,
    within: bool,
}

/// The described nodes in one that has no node of its own.
struct Gathering {
    children: Vec<AccessNodeId>,
    key: Spot,
}

impl AccessibilityTree {
    /// Has `id` looked at for `mark`, and so what lists it, up to the root.
    pub(crate) fn mark(&mut self, id: NodeId, mark: Mark, arena: &Arena) {
        if self.root.is_none() {
            return;
        }
        let mut current = id;
        let mut first = self.stamp(id, mark);
        while first {
            let parent = self.parents.get(&current).map(|parent| parent.node());
            let Some(parent) = parent.or_else(|| arena.parent(current)) else {
                return;
            };
            first = self.stamp(parent, Mark::default());
            let marked = self.marks.get_mut(&parent);
            marked.expect("it was just stamped").within.push(current);
            current = parent;
        }
    }

    /// Whether `id` was not marked yet.
    fn stamp(&mut self, id: NodeId, mark: Mark) -> bool {
        let pass = self.pass;
        let marked = self.marks.get_or_default(id);
        let first = marked.pass != pass;
        if first {
            marked.pass = pass;
            marked.mark = Mark::default();
            marked.within.clear();
        }
        marked.mark = marked.mark.and(mark);
        first
    }

    fn marked(&self, id: NodeId) -> bool {
        self.marks
            .get(&id)
            .is_some_and(|marked| marked.pass == self.pass)
    }

    /// What `id` was marked for, which it no longer is.
    fn take_marks(&mut self, id: NodeId) -> (Mark, Vec<NodeId>) {
        let pass = self.pass;
        let marked = self.marks.get_mut(&id);
        match marked.filter(|marked| marked.pass == pass) {
            Some(marked) => {
                marked.pass = pass.wrapping_sub(1);
                (marked.mark, std::mem::take(&mut marked.within))
            }
            None => (Mark::default(), Vec::new()),
        }
    }

    /// `id` was placed in `parent`, which may be another node than listed it as the tree was
    /// looked at last.
    pub(crate) fn mark_placed(&mut self, id: NodeId, parent: Option<NodeId>, arena: &Arena) {
        if let Some(parent) = parent {
            let held = self.parents.get(&id).map(|held| held.node());
            if held != Some(parent) {
                self.parents.insert(id, SpaceId::of(parent));
            }
        }
        self.mark(id, Mark::MOVED, arena);
    }

    pub fn move_space(&mut self, space: SpaceId) {
        if self.root.is_some() {
            self.moved.push(space);
        }
    }

    /// Lets go of what is kept of `id` alone, which is no longer placed or stands for another.
    pub fn forget(&mut self, id: NodeId, arena: &Arena) {
        self.mark(id, Mark::LOST, arena);
        self.drop_kept(id);
        self.parents.remove(&id);
    }

    /// Whether nodes may have come or gone in one marked for `mark`, that holds the marked `dirty`,
    /// none of them shown; they are no longer marked.
    fn take_relisted(&mut self, mark: Mark, mut dirty: Vec<NodeId>) -> bool {
        let relists = Mark::LISTS.and(Mark::LOST);
        let mut relisted = mark.has(relists);
        while let Some(id) = dirty.pop() {
            let (mark, within) = self.take_marks(id);
            relisted |= mark.has(relists);
            dirty.extend(within);
        }
        relisted
    }

    /// Whether anything was kept of `id`, let go of now.
    fn drop_kept(&mut self, id: NodeId) -> bool {
        let described = self.entries.remove(&id).is_some();
        let gathered = self.gathered.remove(&id).is_some();
        self.detached.remove(&id);
        self.spanning.remove(&id);
        if self.parted.contains_key(&id) {
            Rc::make_mut(&mut self.parted).remove(&id);
        }
        self.drop_spaces(id);
        described || gathered
    }

    fn drop_spaces(&mut self, id: NodeId) {
        if !self.spaces.is_empty() {
            for slot in 1..SPACE_SLOTS {
                self.spaces.remove(&SpaceId::inside(id, slot as u8));
            }
        }
    }

    /// Lets go of `ids`, which no longer show, and of all in them; whether anything was kept.
    fn let_go(&mut self, mut ids: Vec<NodeId>, arena: &Arena) -> bool {
        let mut any = false;
        while let Some(id) = ids.pop() {
            if self.drop_kept(id) {
                any = true;
                if let Some(element) = arena.try_get(id) {
                    element.for_each_child(&mut |child| ids.push(child));
                }
            }
        }
        any
    }

    /// Whether `id` was looked at and shows.
    fn known(&self, id: NodeId) -> bool {
        self.entries.contains_key(&id) || self.gathered.contains_key(&id)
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
            let mut above = self.parents.get(overlay).map(|above| above.node());
            while let Some(id) = above {
                let inside = (1..SPACE_SLOTS).map(|slot| SpaceId::inside(id, slot as u8));
                let mut described: Vec<SpaceId> = inside.chain([SpaceId::of(id)]).collect();
                described.retain(|key| self.entry(*key).is_some());
                if !described.is_empty() {
                    self.changed.extend(described);
                    break;
                }
                above = self.parents.get(&id).map(|above| above.node());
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

    fn entry(&self, key: SpaceId) -> Option<&Entry> {
        match key.slot() {
            0 => self.entries.get(&key.node()),
            _ => self.spaces.get(&key),
        }
    }

    fn entry_mut(&mut self, key: SpaceId) -> Option<&mut Entry> {
        match key.slot() {
            0 => self.entries.get_mut(&key.node()),
            _ => self.spaces.get_mut(&key),
        }
    }

    /// The first thing found kept other than `fresh`, made from nothing, has it, and of which node.
    pub(crate) fn differs_from(&self, fresh: &Self) -> Option<(Option<NodeId>, String)> {
        // Equal properties may be in another order.
        let same = |kept: &Node, fresh: &Node| {
            kept == fresh || format!("{kept:?}") == format!("{fresh:?}")
        };
        let ids = |tree: &Self| {
            let entries = tree.entries.iter().map(|(id, _)| SpaceId::of(id));
            let spaces = tree.spaces.keys().copied();
            entries.chain(spaces).collect::<HashSet<SpaceId>>()
        };
        for id in ids(self).union(&ids(fresh)) {
            let of = |tree: &Self| tree.entry(*id).map(|entry| entry.node.clone());
            let (kept, fresh) = (of(self), of(fresh));
            if !matches!((&kept, &fresh), (Some(kept), Some(fresh)) if same(kept, fresh)) {
                let why = format!("{id:?} is kept as {kept:?} and made as {fresh:?}");
                return Some((Some(id.node()), why));
            }
        }
        let held = self.gathered.iter().chain(fresh.gathered.iter());
        for (id, _) in held {
            let of = |tree: &Self| tree.gathered.get(&id).map(|held| held.children.clone());
            let (kept, fresh) = (of(self), of(fresh));
            if kept != fresh {
                let why = format!("it is kept holding {kept:?} and made holding {fresh:?}");
                return Some((Some(id), why));
            }
        }
        (self.focus != fresh.focus).then(|| {
            let why = format!(
                "the focus is kept at {:?}, made at {:?}",
                self.focus, fresh.focus
            );
            (None, why)
        })
    }

    /// Tells where the spaces that moved are now, those `adrift` among them.
    fn follow_moved_spaces(&mut self, document: &Document) {
        let mut moved = std::mem::take(&mut self.moved);
        let spaces = &self.spaces;
        self.adrift.retain(|space, held| {
            let Some(entry) = spaces.get(space) else {
                return false;
            };
            let now = document.rects.between(Some(*space), entry.key.frame);
            if std::mem::replace(held, now) != now {
                moved.push(*space);
            }
            true
        });
        for space in moved {
            if let Some(entry) = self.spaces.get_mut(&space)
                && document.place_space(&mut entry.node, space, entry.key)
            {
                let frame = entry.key.frame;
                self.changed.push(space);
                self.note_adrift(space, frame, &document.rects);
            }
        }
    }

    /// Keeps where `space` is in `frame`, which describes it, if it is not within that.
    fn note_adrift(&mut self, space: SpaceId, frame: Option<SpaceId>, rects: &Rects) {
        if rects.is_within(space, frame) {
            self.adrift.remove(&space);
        } else {
            let at = rects.between(Some(space), frame);
            self.adrift.insert(space, at);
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
            .chain(self.tree.spaces.values().map(|entry| &entry.node))
    }
}

/// What `Pass::look_within` looks at in a node.
struct Look {
    mark: Mark,
    /// Those of what it lists that were marked.
    dirty: Vec<NodeId>,
    /// Whether what it holds is placed by something else than it was.
    afresh: bool,
    /// Whether what it holds may be in another part.
    parts: bool,
}

struct Pass<'a> {
    document: &'a Document,
    tree: &'a mut AccessibilityTree,
    work: Work,
}

/// How many nodes a pass described and visited.
#[derive(Default)]
struct Work {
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

    /// Looks at `id`, which `parent` lists, for what it was marked for, and at what was marked in it.
    fn visit(&mut self, id: NodeId, parent: Option<SpaceId>, frame: Frame, force: bool) -> Told {
        let document = self.document;
        self.work.walked += 1;
        let (mark, dirty) = self.tree.take_marks(id);
        if !document.arena.contains(id) {
            return Told {
                changed: true,
                within: true,
                parted: false,
            };
        }
        let mut told = Told {
            changed: mark.has(Mark::LOST),
            within: mark.has(Mark::LOST),
            parted: false,
        };
        if let Some(parent) = parent {
            told.changed |= self.tree.parents.insert(id, parent) != Some(parent);
        }
        let element = document.arena.get(id);
        let overlay = element.as_any().downcast_ref::<OverlayNode>();
        let shows = !document.is_inert(id) && overlay.is_none_or(OverlayNode::is_open);
        let placed = document.rects.placed(&id).filter(|_| shows);
        let Some((mut key, size)) = placed.and_then(|placed| self.locate(id, placed, frame)) else {
            let gone = self.tree.let_go(vec![id], &document.arena);
            told.changed |= gone;
            told.within |= gone | self.tree.take_relisted(mark, dirty);
            return told;
        };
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
            told.parted = true;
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
        let look = Look {
            mark,
            dirty,
            afresh: false,
            parts: frame.afresh || (moved && spanning.is_some()) || mark.has(Mark::PARTS),
        };

        let inert = self.tree.inert.contains(&id);
        let explicit = document.accessibility.get(&id);
        let before = self.tree.entries.contains_key(&id);
        let again = mark.has(Mark::OWN.and(Mark::LISTS)) || !self.tree.known(id);
        let texts = element
            .as_any()
            .downcast_ref::<TextNode>()
            .filter(|_| again);
        let text = texts.and_then(TextNode::accessible_text);
        let described = match again {
            true => {
                let named = !document.node_test_ids(id).is_empty();
                explicit.is_some() || text.is_some() || named || force || layered || inert
            }
            false => before,
        };
        if !described {
            self.tree.entries.remove(&id);
            let held = self.tree.gathered.remove(&id);
            let within = Frame {
                space: key.frame,
                shift: key.at.to_vec2(),
                scale: key.scale,
                walk: Some(SpaceId::of(id)),
                ..frame
            };
            let afresh = held.as_ref().is_none_or(|held| held.key != key);
            let looked = self.look_within(id, within, Look { afresh, ..look });
            told.parted |= looked.parted;
            told.within |= looked.within || (held.is_none() && !before);
            let children = match (looked.children, held) {
                (Some(children), Some(held)) => {
                    told.changed |= held.children != children;
                    children
                }
                (Some(children), None) => {
                    told.changed = true;
                    children
                }
                (None, held) => held.map(|held| held.children).unwrap_or_default(),
            };
            self.tree.gathered.insert(id, Gathering { children, key });
            return told;
        }

        let wrapped = self.tree.gathered.remove(&id).is_some();
        told.changed |= !before;
        let looked = match inert {
            true => {
                let mut children = Vec::new();
                element.for_each_child(&mut |child| children.push(child));
                self.tree.let_go(children, &document.arena);
                self.tree.drop_spaces(id);
                Looked {
                    children: Some(Vec::new()),
                    ..Looked::default()
                }
            }
            false => {
                let within = frame.within(SpaceId::of(id));
                let afresh = !before;
                self.look_within(id, within, Look { afresh, ..look })
            }
        };
        told.within |= looked.within || !(before || wrapped);
        let own = !before
            || mark.has(Mark::OWN)
            || texts.is_some()
            || (looked.within && explicit.is_some_and(reads_within));
        let held = self.tree.entries.get_mut(&id);
        if let Some(entry) = held
            && !own
        {
            let mut changed = looked.parted;
            if let Some(children) = looked.children
                && entry.node.children() != children
            {
                entry.node.set_children(children);
                changed = true;
            }
            let placed = std::mem::replace(&mut entry.key, key);
            if mark.has(Mark::MOVED) || !placed.told_as(key) {
                place(&mut entry.node, key, size);
                changed = true;
            }
            if changed {
                self.tree.changed.push(SpaceId::of(id));
            }
            return told;
        }
        let held = self.tree.entries.remove(&id);
        let view = held.as_ref().and_then(|held| held.view);
        let children = looked.children;
        let children = children.or_else(|| Some(held?.node.children().to_vec()));
        self.work.described += 1;
        let children = children.unwrap_or_default();
        let mut node = document.describe(id, key, size, explicit, text.as_deref(), children);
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
        self.tree.entries.insert(id, Entry { node, key, view });
        self.tree.changed.push(SpaceId::of(id));
        told
    }

    /// Looks at the nodes `id` holds that were marked, and at all of them where `look` says so.
    /// What it lists is put together again only once one of them adds something else to it.
    fn look_within(&mut self, id: NodeId, frame: Frame, mut look: Look) -> Looked {
        let document = self.document;
        let inside = |child: NodeId| {
            let space = document.rects.placed(&child)?.space?;
            (space.node() == id && space.slot() > 0).then_some(space)
        };
        let mut parted = [false; SPACE_SLOTS];
        let mut within = false;
        let mut look_at = |pass: &mut Self, child: NodeId| {
            let (list, frame) = match inside(child) {
                Some(space) => (space, frame.within(space)),
                None => (SpaceId::of(id), frame),
            };
            let told = pass.visit(child, Some(list), frame, false);
            parted[list.slot() as usize] |= told.parted;
            within |= told.within;
            told.changed || (told.parted && list.slot() > 0)
        };
        let mut relist = look.afresh || look.parts || look.mark.has(Mark::LISTS);
        let mut left = false;
        for child in &look.dirty {
            match document.arena.parent(*child) == Some(id) {
                true if !relist => relist = look_at(self, *child),
                true => {}
                false => {
                    relist = true;
                    left = true;
                }
            }
        }
        if !relist {
            if look.mark.has(Mark::MOVED) {
                self.place_spaces(id);
            }
            return Looked {
                children: None,
                parted: parted[0],
                within,
            };
        }

        let mut children = Vec::new();
        document
            .arena
            .get(id)
            .for_each_shown_child(&mut |child| children.push(child));
        for child in &children {
            let afresh = look.afresh && inside(*child).is_none();
            if afresh || look.parts || self.tree.marked(*child) || !self.tree.known(*child) {
                look_at(self, *child);
            }
        }
        // What is left does not show, though what holds it may read it (`reads_within`).
        within |= self
            .tree
            .take_relisted(look.mark, std::mem::take(&mut look.dirty));
        let key = Spot {
            frame: frame.space,
            at: Pos2::ZERO + frame.shift,
            scale: frame.scale,
        };
        let mut lists: [Option<Vec<AccessNodeId>>; SPACE_SLOTS] = Default::default();
        for child in &children {
            if let Some(space) = inside(*child) {
                let list = lists[space.slot() as usize].get_or_insert_default();
                self.add(*child, list);
            }
        }
        let mut entered = [false; SPACE_SLOTS];
        let mut listed = Vec::new();
        for child in &children {
            let Some(space) = inside(*child) else {
                self.add(*child, &mut listed);
                continue;
            };
            let slot = space.slot() as usize;
            if std::mem::replace(&mut entered[slot], true) {
                continue;
            }
            let list = lists[slot].take().unwrap_or_default();
            match self.settle_space(space, key, list, &look, parted[slot]) {
                Ok(()) => listed.push(document.access_space_id(space)),
                Err(list) => {
                    listed.extend(list);
                    parted[0] |= parted[slot];
                }
            }
        }
        for (slot, entered) in entered.into_iter().enumerate().skip(1) {
            if !entered && !self.tree.spaces.is_empty() {
                self.tree.spaces.remove(&SpaceId::inside(id, slot as u8));
            }
        }
        Looked {
            children: Some(listed),
            parted: parted[0],
            within: within || left,
        }
    }

    /// Adds the nodes `id` is described by to `list`.
    fn add(&self, id: NodeId, list: &mut Vec<AccessNodeId>) {
        if self.tree.entries.contains_key(&id) {
            list.push(self.document.access_node_id(id));
        } else if let Some(held) = self.tree.gathered.get(&id) {
            list.extend_from_slice(&held.children);
        }
    }

    /// Has `space`'s node hold `children`, which are given back where it has none.
    fn settle_space(
        &mut self,
        space: SpaceId,
        key: Spot,
        children: Vec<AccessNodeId>,
        look: &Look,
        parted: bool,
    ) -> Result<(), Vec<AccessNodeId>> {
        let document = self.document;
        if let Some(entry) = self.tree.spaces.get_mut(&space) {
            let moved = look.mark.has(Mark::MOVED) || !entry.key.told_as(key);
            if moved && !document.place_space(&mut entry.node, space, key) {
                self.tree.spaces.remove(&space);
                return Err(children);
            }
            let reframed = std::mem::replace(&mut entry.key, key).frame != key.frame;
            let relisted = entry.node.children() != children;
            if relisted {
                entry.node.set_children(children);
            }
            if moved || relisted || parted {
                self.tree.changed.push(space);
            }
            if moved || reframed {
                self.tree.note_adrift(space, key.frame, &document.rects);
            }
            return Ok(());
        }
        let mut node = Node::new(Role::GenericContainer);
        if !document.place_space(&mut node, space, key) {
            return Err(children);
        }
        node.set_children(children);
        let view = None;
        self.tree.spaces.insert(space, Entry { node, key, view });
        self.tree.changed.push(space);
        self.tree.note_adrift(space, key.frame, &document.rects);
        Ok(())
    }

    /// Tells how much of its spaces `host` shows, as it has another size.
    fn place_spaces(&mut self, host: NodeId) {
        if !self.tree.spaces.is_empty() {
            let spaces = (1..SPACE_SLOTS).map(|slot| SpaceId::inside(host, slot as u8));
            self.tree.moved.extend(spaces);
        }
    }
}

fn detached_spot(rects: &Rects, id: NodeId, frame: Option<SpaceId>) -> Option<Spot> {
    let placed = rects.placed(&id)?;
    let to_frame = rects.between(placed.space, frame);
    Some(Spot {
        frame,
        at: to_frame.pos(placed.rect.min),
        scale: to_frame.scale,
    })
}

impl Document {
    fn refresh_accessibility(&self) -> Option<AccessNodeId> {
        let mut tree = self.accessibility_tree.borrow_mut();
        let (root, work) = self.refresh_tree(&mut tree);
        self.work.note_described(work.described, work.walked);
        if crate::paint_tools::installed_paint_tools().is_some() {
            let mut fresh = AccessibilityTree::default();
            let (fresh_root, _) = self.refresh_tree(&mut fresh);
            assert_eq!(root, fresh_root, "the root of the kept accessibility tree");
            self.verify_accessibility(&tree, &fresh);
        }
        root
    }

    /// Brings `tree` up to date with the document.
    fn refresh_tree(&self, tree: &mut AccessibilityTree) -> (Option<AccessNodeId>, Work) {
        let mut work = Work::default();
        let Some(root) = self.root else {
            tree.reset();
            return (None, work);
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
            tree.mark(root, Mark::PARTS, &self.arena);
        }
        if !tree.parts.is_empty() {
            let moved: Vec<NodeId> = tree.moved.iter().map(|space| space.node()).collect();
            for id in moved {
                if tree.spanning.contains_key(&id) {
                    tree.mark(id, Mark::PARTS, &self.arena);
                }
            }
        }
        for (id, mark) in self.arena.take_marked() {
            tree.mark(id, mark, &self.arena);
        }
        let moved: Vec<NodeId> = tree
            .detached
            .iter()
            .filter(|(id, spot)| detached_spot(&self.rects, *id, spot.frame) != Some(**spot))
            .map(|(id, _)| id)
            .collect();
        for id in moved {
            tree.mark(id, Mark::MOVED, &self.arena);
        }
        let inert = self.inert_roots();
        let held = std::mem::replace(&mut tree.inert, inert);
        let toggled: Vec<NodeId> = held.symmetric_difference(&tree.inert).copied().collect();
        for id in toggled {
            if self.arena.contains(id) {
                tree.mark(id, Mark::OWN.and(Mark::LISTS), &self.arena);
            }
        }
        let scale = self.pixels_per_point();
        let rescaled = tree.scale.replace(scale) != Some(scale);

        if tree.marked(root) || !tree.known(root) {
            let mut pass = Pass {
                document: self,
                tree,
                work: Work::default(),
            };
            pass.visit(root, None, Frame::SCREEN, true);
            work = pass.work;
            tree.focus = self.described_focus(tree);
        }
        tree.follow_moved_spaces(self);
        tree.pass = tree.pass.wrapping_add(1);
        if !tree.entries.contains_key(&root) {
            tree.reset();
            return (None, work);
        }
        if rescaled {
            tree.changed.push(SpaceId::of(root));
        }
        (Some(self.access_node_id(root)), work)
    }

    /// The outermost node that stands for the one with the focus.
    fn described_focus(&self, tree: &AccessibilityTree) -> Option<AccessNodeId> {
        let focused = self.input.focused?;
        let mut found = None;
        let mut current = Some(focused);
        for _ in 0..ANCESTOR_LIMIT {
            let Some(id) = current.filter(|id| self.arena.contains(*id)) else {
                break;
            };
            if !tree.known(id) || tree.inert.contains(&id) {
                found = None;
            }
            let stands = match self.accessibility.get(&id) {
                Some(node) => {
                    !node.is_disabled()
                        && bridges_focus(node)
                        && self.first_focusable_within(id) == Some(focused)
                }
                None => id == focused,
            };
            if stands && tree.entries.contains_key(&id) {
                found = Some(self.access_node_id(id));
            }
            current = tree.parents.get(&id).map(|parent| parent.node());
        }
        found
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
                        .map(|(space, entry)| (self.access_space_id(*space), &entry.node)),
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
        let mut windows = HashMap::default();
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
                Some((View::Window(self.window_among(node, &mut windows)), None))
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
            // Only an overlay takes what it holds elsewhere: whatever else is listed is where that is.
            let goes_along = |child: AccessNodeId| {
                parting.parts.is_empty()
                    && self.local_key(child).is_some_and(|key| {
                        let overlay = self.arena.kind_of::<OverlayNode>(key.node());
                        key.slot() > 0 || overlay.is_none()
                    })
            };
            for child in &children {
                let there = match goes_along(*child) {
                    true => Some((view, head)),
                    false => view_of(*child),
                };
                let Some((own, own_head)) = there else {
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
        let host = space.node();
        let (Some(_), Some(placed)) = (self.rects.space_of(space), self.rects.placed(&host)) else {
            return false;
        };
        let to_frame = self.rects.between(Some(space), key.frame);
        let at = to_frame.offset;
        node.set_transform(
            Affine::translate((at.x as f64, at.y as f64)) * Affine::scale(to_frame.scale as f64),
        );
        let to_host = self.rects.between(Some(space), Some(SpaceId::of(host)));
        let seen = to_host.local_rect(Rect::from_min_size(Pos2::ZERO, placed.rect.size()));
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
        children: Vec<AccessNodeId>,
    ) -> Node {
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
        place(&mut node, key, size);
        node.set_children(children);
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
                if bridges_focus(&node)
                    && let Some(focusable) = self.first_focusable_within(id)
                {
                    node.add_action(Action::Focus);
                    if self.focusable_can_activate(focusable) {
                        node.add_action(Action::Click);
                    }
                }
            }
        } else if self.input.focused == Some(id) {
            node.add_action(Action::Focus);
        }
        node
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
            // What a reader or a driver goes on with is kept in view, as by hand.
            self.reveal(target, None, beui_types::OffsetMove::Puts);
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
                | (u64::from(self.arena.identity(id)) << GENERATION_SHIFT)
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
            .filter(|local| (id.0 >> GENERATION_SHIFT) as u8 == self.arena.identity(*local))?;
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

/// Puts `node` where `key` says, at `size`.
fn place(node: &mut Node, key: Spot, size: Vec2) {
    let offset = Affine::translate((key.at.x as f64, key.at.y as f64));
    if key.scale != 1.0 {
        node.set_transform(offset * Affine::scale(key.scale as f64));
    } else if key.at != Pos2::ZERO {
        node.set_transform(offset);
    } else {
        node.clear_transform();
    }
    node.set_bounds(AccessRect::new(0.0, 0.0, size.x.into(), size.y.into()));
}

/// Whether the focusable in `node` is reached through it.
fn bridges_focus(node: &Node) -> bool {
    node.supports_action(Action::Focus)
        || node.supports_action(Action::Click)
        || is_focusable_control(node.role())
}

/// Whether what `Document::describe` says of `node` is read from what it holds.
fn reads_within(node: &Node) -> bool {
    bridges_focus(node) || node.active_descendant().is_some()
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
