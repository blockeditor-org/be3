use std::any::Any;
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::ops::ControlFlow;

use be_lib_stable_hash::HashMap;

use crate::accessibility::Mark;
use crate::painter::Painter;
use beui_types::PixelGrid;
use beui_types::layout::{Direction, Sides};
use beui_types::{Pos2, Rect, Vec2, pos2};

use crate::document::Document;

use beui_types::NodeId;

#[derive(Default)]
struct Removals(RefCell<Vec<NodeId>>);

impl ::beui_reactive::Release for Removals {
    fn release(&self, key: u64) {
        self.0.borrow_mut().push(NodeId::from_key(key));
    }
}

pub struct NodeOf<T> {
    id: NodeId,
    kind: PhantomData<fn() -> T>,
}

impl<T> NodeOf<T> {
    pub fn id(self) -> NodeId {
        self.id
    }

    pub(crate) fn assumed(id: NodeId) -> Self {
        Self {
            id,
            kind: PhantomData,
        }
    }
}

impl<T> Clone for NodeOf<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for NodeOf<T> {}

impl<T> PartialEq for NodeOf<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl<T> Eq for NodeOf<T> {}

impl<T> std::hash::Hash for NodeOf<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

impl<T> std::fmt::Debug for NodeOf<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.id.fmt(f)
    }
}

impl<T> From<NodeOf<T>> for NodeId {
    fn from(node: NodeOf<T>) -> Self {
        node.id
    }
}

pub type Handler<V, R = ()> = Box<dyn FnMut(V) -> R>;
pub type ClickHandler = Box<dyn FnMut()>;

pub enum FocusChild {
    Node(NodeId),
    Unbuilt(std::ops::Range<usize>),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Outlined {
    pub inner: Rect,
    pub outer: Rect,
}

/// How a scroll takes a child of what it holds as the anchor it keeps in place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScrollAnchor {
    /// It may be the anchor: the first one in view is.
    Holds,
    /// It sticks to the edge of what scrolls it (CSS `position: sticky`), so it never is, as in
    /// CSS's scroll anchoring: it moves with the offset, so holding it in place would shift the
    /// offset again after every shift.
    Sticks,
    /// Rows are missing after it (`Sizing::rows_missing`): in view, what is shown after it is the
    /// anchor, so the rows that come in push that nowhere.
    RowsMissing,
}

pub trait Element: Any {
    /// Measurements are memoised per offer and dropped when the node or anything
    /// under it changes layout, so this must be a pure function of the node and its
    /// constraint. A size `s` measured at a bounded offer `a` also answers any bounded
    /// offer between `s` and `a`, and one measured unbounded answers an offer of
    /// exactly `s`: offering more room than the size may change it only when that room
    /// is unbounded. Measure each child a bounded number of times, through
    /// `layout::measure`, to keep a full layout linear.
    fn measure(&self, doc: &mut Document, painter: &Painter, available: Vec2) -> Vec2;

    /// `rect` is at the origin of the node's own space; the rects given to children
    /// are in that space too. May build the node's own subtree through
    /// `Document::build_within` (as `VirtualList` builds its rows). Reach children
    /// through `layout::layout`, which takes the element out of the arena while it runs.
    fn layout(&mut self, doc: &mut Document, painter: &Painter, rect: Rect, out: &Rects);

    /// Where the first line of text sits below the top, for `Align::Baseline` rows.
    /// A node wrapping one child forwards `layout::baseline`, adding its own shift.
    fn baseline(&self, _doc: &mut Document, _painter: &Painter, _available: Vec2) -> Option<f32> {
        None
    }

    /// The least width the node can be laid out at (a `Frame`'s `min_width`; a `Text` claims
    /// none, since it can wrap at any width). Read by a row only for its growing and shrinking
    /// children; memoised beside the measurements.
    fn min_width(&self, _doc: &mut Document, _painter: &Painter) -> f32 {
        0.0
    }

    /// Whether the node has a length of its own along `axis` that a stretching parent
    /// keeps (a `Frame` with a fraction width), so the parent places it at its measured
    /// length through `layout::stretched` instead of stretching it.
    fn sizes_itself(&self, _doc: &Document, _axis: Direction) -> bool {
        false
    }

    /// How short the node can be along `direction` without overflowing, for content
    /// longer than its scroll (like a flex box in `overflow: auto`). `None` counts
    /// its natural length. Unlike `min_width` it never undercounts. Walk the subtree
    /// once through `layout::least_length`, stopping at scrolls along the same axis,
    /// so a full layout stays linear.
    fn least_length(
        &self,
        _doc: &mut Document,
        _painter: &Painter,
        _direction: Direction,
        _cross: f32,
    ) -> Option<f32> {
        None
    }

    /// Runs again only when the node changed, its rect or painter changed, a child it
    /// paints moved, was culled or uncovered, or a repaint it asked for fell due;
    /// otherwise its last recorded shapes stand. So it may read only the node, `rect`,
    /// the painter and the rects its own layout gave its children. Open groups with
    /// the painter (`with_clip_rect`, `shifted`, `faded`) rather than clipping each
    /// shape, so damage can match children by id.
    fn paint(&self, doc: &Document, painter: &Painter, rects: &Rects, rect: Rect);

    /// Called in the same pass on every node placed last layout and not this one, so
    /// a node can release state for what is off screen (a `VirtualList` its rows). It
    /// may remove its own children; `layout` runs again if it is placed again.
    fn unplaced(&mut self, _doc: &mut Document) {}

    fn detached(&mut self, _doc: &mut Document) {}

    fn paints(&self) -> bool {
        true
    }

    /// True when the node's size cannot depend on its children (a fixed-size
    /// `Frame`, a `Canvas`): a change under it is laid out from its last rect and
    /// stops there. A node whose `measure` reads its children must return false, or
    /// its ancestors miss the change.
    fn relayout_boundary(&self) -> bool {
        false
    }

    /// Whether `paint` reads something `layout` works out, so being laid out again is
    /// a reason to repaint. Return false when it is not, to keep relayouts from
    /// repainting.
    fn paints_from_layout(&self) -> bool {
        true
    }

    /// Whether the node is collapsed: laid out at no size and drawing nothing where it is placed,
    /// it takes no spacing in a list either, as if it were not there. An overlay always is.
    fn collapsed(&self) -> bool {
        false
    }

    /// Whether anything is shown where the node is placed, as nothing is of an overlay or of what
    /// holds only overlays: a list's first and last insets go to what is.
    fn shows(&self, _doc: &Document) -> bool {
        !self.collapsed()
    }

    /// Hands `offer` each child with the insets the node passes it, `offered` those itself
    /// (`beui_types::insets`). One that says nothing passes none.
    fn pass_insets(&self, _doc: &Document, _offered: Sides, _offer: &mut dyn FnMut(NodeId, Sides)) {
    }

    /// The insets the node takes: its parent lays it out where it would be without them, and it
    /// reaches past that by these.
    fn taken_insets(&self) -> Sides {
        Sides::ZERO
    }

    /// Whether a scroll looking for its anchor (the node at the top of its viewport,
    /// held in place when rows above it change size) may walk through this node to
    /// its children, and how far from their places it laid them out: nothing for nodes that
    /// lay children out in place (`List`), its translation for a `Frame`, which moves what it
    /// holds without moving what is around it.
    fn scroll_anchor_shift(&self) -> Option<Vec2> {
        None
    }

    /// How far in its own padding put what it holds when it was laid out, for a scroll that
    /// walked through this node to its anchor. A change of it is not one the scroll makes up
    /// for, as in CSS: a gap that opens over the first row in view (`Parting`) pushes the row
    /// down rather than scrolling.
    fn scroll_anchor_inset(&self) -> Vec2 {
        Vec2::ZERO
    }

    /// Its children in order, and how a scroll looking for its anchor among them takes each.
    fn for_each_scroll_anchor(
        &self,
        visit: &mut dyn FnMut(NodeId, ScrollAnchor) -> ControlFlow<()>,
    ) {
        let mut on = ControlFlow::Continue(());
        self.for_each_child(&mut |child| {
            if on.is_continue() {
                on = visit(child, ScrollAnchor::Holds);
            }
        });
    }

    fn turns_children(&self) -> bool {
        false
    }

    fn children(&self) -> Vec<NodeId>;

    fn for_each_child(&self, visit: &mut dyn FnMut(NodeId)) {
        for child in self.children() {
            visit(child);
        }
    }

    fn for_each_shown_child(&self, visit: &mut dyn FnMut(NodeId)) {
        self.for_each_child(visit);
    }

    fn children_revision(&self) -> Option<u64> {
        None
    }

    /// Lets go of a child whose scope ended while this node still held it, so a node
    /// holding one child keeps it in an `Option`.
    fn remove_child(&mut self, child: NodeId);

    /// Lets Tab order run over children not built yet (a `VirtualList`'s unbuilt
    /// rows). Tab reaching them builds them one at a time with `build_for_focus`,
    /// from the end it comes in at, releasing each with `release_for_focus` until one
    /// has a tab stop, and gives up after 4096 (`TAB_BUILD_LIMIT`).
    fn focus_children(&self) -> Option<Vec<FocusChild>> {
        None
    }

    fn build_for_focus(
        &mut self,
        _doc: &mut Document,
        _id: NodeId,
        _index: usize,
    ) -> Option<NodeId> {
        None
    }

    fn release_for_focus(&mut self, _child: NodeId) -> Option<Box<dyn FnOnce()>> {
        None
    }

    /// Builds the next row a list has ready beyond those it shows, in a frame of its own
    /// (`Document::ready_rows`). Whether more are left to.
    fn build_ready(&mut self, _doc: &mut Document, _id: NodeId, _painter: &Painter) -> bool {
        false
    }

    fn live_children(&self) -> Vec<NodeId> {
        self.children()
    }

    /// The children that take a pointer, in the order they are drawn, the topmost last.
    fn pointer_children(&self, _doc: &Document) -> Vec<NodeId> {
        self.children()
    }

    fn borrowed(&self) -> Vec<NodeId> {
        Vec::new()
    }

    fn kind(&self) -> &'static str;

    fn ink(&self) -> Option<Rect> {
        None
    }

    fn outline(&self, _grid: PixelGrid, _rect: Rect) -> Option<Outlined> {
        None
    }

    fn detail(&self) -> Option<String> {
        None
    }

    fn properties(&self) -> Vec<(&'static str, String)> {
        Vec::new()
    }

    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

#[derive(Clone)]
pub struct NodeMap<T> {
    entries: Vec<Option<(u32, T)>>,
}

impl<T> Default for NodeMap<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<T> NodeMap<T> {
    pub fn get(&self, id: &NodeId) -> Option<&T> {
        match self.entries.get(id.index() as usize)? {
            Some((generation, value)) if *generation == id.generation() => Some(value),
            _ => None,
        }
    }

    pub fn get_mut(&mut self, id: &NodeId) -> Option<&mut T> {
        match self.entries.get_mut(id.index() as usize)? {
            Some((generation, value)) if *generation == id.generation() => Some(value),
            _ => None,
        }
    }

    pub fn contains_key(&self, id: &NodeId) -> bool {
        self.get(id).is_some()
    }

    pub fn insert(&mut self, id: NodeId, value: T) -> Option<T> {
        let slot = self.slot(id);
        match slot {
            Some((generation, _)) if *generation > id.generation() => None,
            _ => slot
                .replace((id.generation(), value))
                .filter(|(generation, _)| *generation == id.generation())
                .map(|(_, value)| value),
        }
    }

    pub fn clear(&mut self) {
        self.entries.fill_with(|| None);
    }

    pub fn remove(&mut self, id: &NodeId) -> Option<T> {
        let slot = self.entries.get_mut(id.index() as usize)?;
        match slot {
            Some((generation, _)) if *generation == id.generation() => {
                slot.take().map(|(_, value)| value)
            }
            _ => None,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (NodeId, &T)> {
        self.entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| {
                entry
                    .as_ref()
                    .map(|(generation, value)| (NodeId::new(index as u32, *generation), value))
            })
    }

    fn slot(&mut self, id: NodeId) -> &mut Option<(u32, T)> {
        let index = id.index() as usize;
        if index >= self.entries.len() {
            self.entries.resize_with(index + 1, || None);
        }
        &mut self.entries[index]
    }
}

impl<T: Default> NodeMap<T> {
    pub fn get_or_default(&mut self, id: NodeId) -> &mut T {
        let slot = self.slot(id);
        if slot
            .as_ref()
            .is_none_or(|(generation, _)| *generation != id.generation())
        {
            *slot = Some((id.generation(), T::default()));
        }
        &mut slot.as_mut().expect("the entry was just filled").1
    }
}

impl<T> std::ops::Index<&NodeId> for NodeMap<T> {
    type Output = T;

    fn index(&self, id: &NodeId) -> &T {
        self.get(id).expect("node was not placed")
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct SpaceId {
    node: NodeId,
    slot: u8,
}

impl SpaceId {
    pub fn of(node: NodeId) -> Self {
        Self { node, slot: 0 }
    }

    pub fn node(self) -> NodeId {
        self.node
    }

    pub fn slot(self) -> u8 {
        self.slot
    }

    pub fn inside(node: NodeId, slot: u8) -> Self {
        assert!(
            (1..SPACE_SLOTS as u8).contains(&slot),
            "a node has {} spaces inside it",
            SPACE_SLOTS - 1
        );
        Self { node, slot }
    }
}

pub(crate) const SPACE_SLOTS: usize = 4;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SpaceTransform {
    pub offset: Vec2,
    pub scale: f32,
}

impl SpaceTransform {
    pub const IDENTITY: Self = Self {
        offset: Vec2::ZERO,
        scale: 1.0,
    };

    pub fn pos(self, pos: Pos2) -> Pos2 {
        pos2(
            pos.x * self.scale + self.offset.x,
            pos.y * self.scale + self.offset.y,
        )
    }

    pub fn rect(self, rect: Rect) -> Rect {
        match self.scale == 1.0 {
            true => rect.translate(self.offset),
            false => rect.scaled(self.scale).translate(self.offset),
        }
    }

    pub fn local_pos(self, pos: Pos2) -> Pos2 {
        pos2(
            (pos.x - self.offset.x) / self.scale,
            (pos.y - self.offset.y) / self.scale,
        )
    }

    pub fn local_rect(self, rect: Rect) -> Rect {
        match self.scale == 1.0 {
            true => rect.translate(-self.offset),
            false => rect.translate(-self.offset).scaled(self.scale.recip()),
        }
    }

    fn within(self, translation: Vec2, scale: f32) -> Self {
        Self {
            offset: self.offset + translation * self.scale,
            scale: self.scale * scale,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placed {
    pub rect: Rect,
    pub space: Option<SpaceId>,
}

#[derive(Clone, Copy, PartialEq)]
struct Space {
    parent: Option<SpaceId>,
    translation: Vec2,
    scale: f32,
    clip: Rect,
}

type Resolved = (u64, SpaceTransform);

type ResolvedClip = (u64, Rect);

#[derive(Default)]
pub struct Rects {
    map: RefCell<NodeMap<Placed>>,
    spaces: RefCell<NodeMap<[Option<Space>; SPACE_SLOTS]>>,
    offsets: RefCell<NodeMap<[Option<Resolved>; SPACE_SLOTS]>>,
    clips: RefCell<NodeMap<[Option<ResolvedClip>; SPACE_SLOTS]>>,
    version: Cell<u64>,
    moves: Cell<u64>,
    chain: RefCell<Vec<(SpaceId, Vec2, f32)>>,
    clip_chain: RefCell<Vec<(SpaceId, Space)>>,
}

impl Rects {
    pub fn get(&self, id: &NodeId) -> Option<Rect> {
        let placed = self.placed(id)?;
        Some(self.transform(placed.space).rect(placed.rect))
    }

    pub fn scaled(&self, id: &NodeId) -> Option<(Rect, f32)> {
        let placed = self.placed(id)?;
        let transform = self.transform(placed.space);
        Some((transform.rect(placed.rect), transform.scale))
    }

    pub fn local_to_window(&self, id: &NodeId, local: Rect) -> Option<Rect> {
        let placed = self.placed(id)?;
        let transform = self.transform(placed.space);
        Some(transform.rect(local.translate(placed.rect.min.to_vec2())))
    }

    pub fn scale_of(&self, id: &NodeId) -> f32 {
        self.placed(id)
            .map_or(1.0, |placed| self.transform(placed.space).scale)
    }

    pub fn placed(&self, id: &NodeId) -> Option<Placed> {
        self.map.borrow().get(id).copied()
    }

    pub fn contains_key(&self, id: &NodeId) -> bool {
        self.map.borrow().contains_key(id)
    }

    pub fn insert(&self, id: NodeId, placed: Placed) -> Option<Placed> {
        let previous = self.map.borrow_mut().insert(id, placed);
        if previous != Some(placed) {
            self.bump();
        }
        previous
    }

    pub fn remove(&self, id: &NodeId) -> Option<Placed> {
        if self.spaces.borrow_mut().remove(id).is_some() {
            self.moves.set(self.moves.get().wrapping_add(1));
        }
        self.offsets.borrow_mut().remove(id);
        self.clips.borrow_mut().remove(id);
        let removed = self.map.borrow_mut().remove(id);
        if removed.is_some() {
            self.bump();
        }
        removed
    }

    pub fn set_space(
        &self,
        id: SpaceId,
        parent: Option<SpaceId>,
        translation: Vec2,
        clip: Rect,
    ) -> bool {
        self.set_scaled_space(id, parent, translation, 1.0, clip)
    }

    pub fn set_scaled_space(
        &self,
        id: SpaceId,
        parent: Option<SpaceId>,
        translation: Vec2,
        scale: f32,
        clip: Rect,
    ) -> bool {
        let space = Space {
            parent,
            translation,
            scale,
            clip,
        };
        let mut spaces = self.spaces.borrow_mut();
        let held = &mut spaces.get_or_default(id.node)[id.slot as usize];
        let moved = *held != Some(space);
        if moved {
            *held = Some(space);
            self.moves.set(self.moves.get().wrapping_add(1));
            self.bump();
        }
        moved
    }

    pub fn space_of(&self, id: SpaceId) -> Option<(Vec2, f32)> {
        self.space(id).map(|space| (space.translation, space.scale))
    }

    /// The space `id` sits in.
    pub fn space_above(&self, id: SpaceId) -> Option<SpaceId> {
        self.space(id)?.parent
    }

    fn space(&self, id: SpaceId) -> Option<Space> {
        self.spaces
            .borrow()
            .get(&id.node)
            .and_then(|slots| slots[id.slot as usize])
    }

    pub fn transform(&self, space: Option<SpaceId>) -> SpaceTransform {
        let stamp = self.moves.get();
        let mut chain = self.chain.borrow_mut();
        let mut current = space;
        let mut transform = SpaceTransform::IDENTITY;
        while let Some(id) = current {
            let held = self
                .offsets
                .borrow()
                .get(&id.node)
                .and_then(|slots| slots[id.slot as usize]);
            if let Some((held_stamp, resolved)) = held
                && held_stamp == stamp
            {
                transform = resolved;
                break;
            }
            let Some(space) = self.space(id) else {
                break;
            };
            if chain.len() >= ANCESTOR_LIMIT {
                break;
            }
            chain.push((id, space.translation, space.scale));
            current = space.parent;
        }
        let mut offsets = self.offsets.borrow_mut();
        for (id, translation, scale) in chain.drain(..).rev() {
            transform = transform.within(translation, scale);
            offsets.get_or_default(id.node)[id.slot as usize] = Some((stamp, transform));
        }
        transform
    }

    /// Whether `space` sits in `around`, or in one that does.
    pub(crate) fn is_within(&self, space: SpaceId, around: Option<SpaceId>) -> bool {
        let above =
            std::iter::successors(Some(Some(space)), |held| Some(self.space_above((*held)?)));
        above.take(ANCESTOR_LIMIT).any(|held| held == around)
    }

    /// From `space` to `to`: read off the spaces between the two alone where `to` is above, so that
    /// it stays the same to the bit as what holds both moves.
    pub(crate) fn between(&self, space: Option<SpaceId>, to: Option<SpaceId>) -> SpaceTransform {
        let mut transform = SpaceTransform::IDENTITY;
        let mut current = space;
        for _ in 0..ANCESTOR_LIMIT {
            if current == to {
                return transform;
            }
            let Some(held) = current.and_then(|id| self.space(id)) else {
                break;
            };
            transform = SpaceTransform {
                offset: transform.offset * held.scale + held.translation,
                scale: transform.scale * held.scale,
            };
            current = held.parent;
        }
        let (from, around) = (self.transform(space), self.transform(to));
        SpaceTransform {
            offset: around.local_pos(Pos2::ZERO + from.offset).to_vec2(),
            scale: from.scale / around.scale,
        }
    }

    pub fn space_clip(&self, space: Option<SpaceId>) -> Rect {
        let stamp = self.moves.get();
        let mut chain = self.clip_chain.borrow_mut();
        let mut current = space;
        let mut clip = Rect::EVERYTHING;
        while let Some(id) = current {
            let held = self
                .clips
                .borrow()
                .get(&id.node)
                .and_then(|slots| slots[id.slot as usize]);
            if let Some((held_stamp, resolved)) = held
                && held_stamp == stamp
            {
                clip = resolved;
                break;
            }
            let Some(space) = self.space(id) else {
                break;
            };
            if chain.len() >= ANCESTOR_LIMIT {
                break;
            }
            chain.push((id, space));
            current = space.parent;
        }
        let mut clips = self.clips.borrow_mut();
        for (id, held) in chain.drain(..).rev() {
            clip = clip.intersect(held.clip).translate(-held.translation);
            if held.scale != 1.0 {
                clip = clip.scaled(held.scale.recip());
            }
            clips.get_or_default(id.node)[id.slot as usize] = Some((stamp, clip));
        }
        clip
    }

    pub fn clips_above(&self, id: &NodeId) -> Vec<(SpaceId, Rect)> {
        let mut clips = Vec::new();
        let mut current = Some(SpaceId::of(*id));
        while let Some(id) = current {
            let Some(space) = self.space(id) else {
                break;
            };
            if clips.len() >= ANCESTOR_LIMIT {
                break;
            }
            clips.push((id, self.transform(space.parent).rect(space.clip)));
            current = space.parent;
        }
        clips
    }

    pub fn visible(&self, id: &NodeId) -> Option<Rect> {
        let rect = self.get(id)?;
        let own = Some(SpaceId::of(*id));
        let clip = self.transform(own).rect(self.space_clip(own));
        Some(rect.intersect(clip))
    }

    fn bump(&self) {
        self.version.set(self.version.get().wrapping_add(1));
    }

    pub fn version(&self) -> u64 {
        self.version.get()
    }
}

pub const ANCESTOR_LIMIT: usize = 4096;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Adoption {
    #[default]
    Settled,
    Queued,
    Taken,
}

#[derive(Default)]
pub struct Arena {
    nodes: Vec<Option<Box<dyn Element>>>,
    generations: Vec<u32>,
    /// How often each node was handed on (`Arena::renew`) since its slot was last taken.
    renewals: Vec<u32>,
    kinds: Vec<std::any::TypeId>,
    parents: RefCell<Vec<Option<NodeId>>>,
    owners: Vec<Option<::beui_reactive::ScopeContext>>,
    removed: Vec<bool>,
    removals: std::rc::Rc<Removals>,
    fence: Option<NodeId>,
    adopting: RefCell<Vec<NodeId>>,
    adoption: RefCell<Vec<Adoption>>,
    adopted: RefCell<Vec<Option<u64>>>,
    stale: Vec<bool>,
    unplaced: Vec<bool>,
    free: Vec<u32>,
    released: Vec<u32>,
    boundaries: Vec<NodeId>,
    mark_epoch: u64,
    marks: Vec<u64>,
    live: usize,
    pub revision: u64,
    pub layout_revision: u64,
    changed: Vec<NodeId>,
    relaid: Vec<NodeId>,
    repaints: Vec<NodeId>,
    everything: bool,
    reparented: Cell<bool>,
    moves: Cell<u64>,
    /// What accessibility has to look at, and for what (`accessibility::Mark`).
    marked: RefCell<Vec<(NodeId, Mark)>>,
    watched: Vec<NodeId>,
    watched_slots: Vec<bool>,
}

impl Arena {
    pub fn len(&self) -> usize {
        self.live
    }

    pub fn is_empty(&self) -> bool {
        self.live == 0
    }

    pub fn insert<T: Element>(&mut self, element: T) -> NodeOf<T> {
        let id = match self.free.pop() {
            Some(index) => {
                let slot = index as usize;
                self.nodes[slot] = Some(Box::new(element));
                self.kinds[slot] = std::any::TypeId::of::<T>();
                self.parents.get_mut()[slot] = None;
                self.owners[slot] = None;
                self.removed[slot] = false;
                self.stale[slot] = true;
                self.unplaced[slot] = true;
                self.marks[slot] = 0;
                self.adoption.get_mut()[slot] = Adoption::Settled;
                self.adopted.get_mut()[slot] = None;
                NodeId::new(index, self.generations[slot])
            }
            None => {
                let index = self.nodes.len() as u32;
                self.nodes.push(Some(Box::new(element)));
                self.generations.push(0);
                self.renewals.push(0);
                self.kinds.push(std::any::TypeId::of::<T>());
                self.parents.get_mut().push(None);
                self.owners.push(None);
                self.removed.push(false);
                self.stale.push(true);
                self.unplaced.push(true);
                self.marks.push(0);
                self.adoption.get_mut().push(Adoption::Settled);
                self.adopted.get_mut().push(None);
                NodeId::new(index, 0)
            }
        };
        self.live += 1;
        self.invalidate_node(id);
        self.own(id);
        NodeOf {
            id,
            kind: PhantomData,
        }
    }

    fn own(&mut self, id: NodeId) {
        let Some(owner) = ::beui_reactive::current_scope() else {
            return;
        };
        ::beui_reactive::on_release(self.removals.clone(), id.key());
        self.owners[id.index() as usize] = Some(owner);
    }

    pub(crate) fn take_removals(&self) -> Vec<NodeId> {
        std::mem::take(&mut *self.removals.0.borrow_mut())
    }

    pub(crate) fn give_back_removals(&self, mut removals: Vec<NodeId>) {
        removals.clear();
        let mut held = self.removals.0.borrow_mut();
        if held.is_empty() && held.capacity() < removals.capacity() {
            *held = removals;
        }
    }

    pub(crate) fn removals_pending(&self) -> bool {
        !self.removals.0.borrow().is_empty()
    }

    pub fn owner(&self, id: NodeId) -> Option<::beui_reactive::ScopeContext> {
        self.owners[self.slot(id)?].clone()
    }

    pub fn owned(&self, id: NodeId) -> bool {
        self.slot(id).is_some_and(|slot| {
            self.owners[slot]
                .as_ref()
                .is_some_and(|owner| owner.is_alive())
        })
    }

    fn slot(&self, id: NodeId) -> Option<usize> {
        let index = id.index() as usize;
        (self.generations.get(index) == Some(&id.generation())).then_some(index)
    }

    pub fn current(&self, id: NodeId) -> bool {
        self.slot(id).is_some()
    }

    pub fn id_at(&self, index: u32) -> Option<NodeId> {
        let generation = *self.generations.get(index as usize)?;
        Some(NodeId::new(index, generation))
    }

    pub fn contains(&self, id: impl Into<NodeId>) -> bool {
        let id = id.into();
        self.slot(id).is_some_and(|slot| self.nodes[slot].is_some())
    }

    fn element(&self, id: NodeId) -> Option<&dyn Element> {
        self.nodes[self.slot(id)?].as_deref()
    }

    fn element_mut(&mut self, id: NodeId) -> &mut dyn Element {
        let slot = self.slot(id).expect("node was removed");
        self.nodes[slot].as_deref_mut().expect("node was removed")
    }

    pub fn try_get(&self, id: impl Into<NodeId>) -> Option<&dyn Element> {
        self.element(id.into())
    }

    pub fn get(&self, id: impl Into<NodeId>) -> &dyn Element {
        let id = id.into();
        self.element(id).expect("node was removed")
    }

    pub fn get_mut(&mut self, id: impl Into<NodeId>) -> &mut dyn Element {
        let id = id.into();
        self.invalidate_node(id);
        self.element_mut(id)
    }

    /// For state the pointer dispatcher keeps (hovered, armed, panning) that nothing
    /// laid out, painted or published reads: marks nothing.
    pub fn state_mut(&mut self, id: impl Into<NodeId>) -> &mut dyn Element {
        self.element_mut(id.into())
    }

    /// For fields only `paint` reads: the node alone paints again, nothing is laid
    /// out. Marks the node, so call it only when the value changes.
    pub fn paint_mut_as<T: Element>(&mut self, node: NodeOf<T>) -> &mut T {
        self.repaint_node(node.id);
        self.downcast_mut(node)
    }

    /// As `state_mut`, for a node of a known kind (its handlers, a tab stop).
    pub fn state_mut_as<T: Element>(&mut self, node: NodeOf<T>) -> &mut T {
        self.downcast_mut(node)
    }

    /// Has accessibility describe `id` again, as what it says of itself changed: its role, label,
    /// text, test ids or focus. What a node holds and where it is placed is heard without it.
    pub(crate) fn describe_again(&self, id: NodeId) {
        self.marked.borrow_mut().push((id, Mark::OWN));
    }

    /// Tells accessibility that `id` shows other children than it did, or in another order, though
    /// it holds the same.
    pub(crate) fn shows_others(&self, id: NodeId) {
        self.marked.borrow_mut().push((id, Mark::LISTS));
    }

    pub(crate) fn take_marked(&self) -> Vec<(NodeId, Mark)> {
        self.adopt();
        std::mem::take(&mut *self.marked.borrow_mut())
    }

    pub(crate) fn downcast_mut<T: Element>(&mut self, node: NodeOf<T>) -> &mut T {
        self.element_mut(node.id)
            .as_any_mut()
            .downcast_mut::<T>()
            .expect("a node keeps the kind it was made as")
    }

    pub fn get_as<T: Element>(&self, node: NodeOf<T>) -> &T {
        self.get(node.id)
            .as_any()
            .downcast_ref::<T>()
            .expect("a node keeps the kind it was made as")
    }

    /// For anything `measure` or `layout` reads, including what `paint` reads through
    /// something layout computed: the node and its ancestors are laid out again.
    /// Marks the node, so call it only when the value changes.
    pub fn get_mut_as<T: Element>(&mut self, node: NodeOf<T>) -> &mut T {
        self.get_mut(node.id)
            .as_any_mut()
            .downcast_mut::<T>()
            .expect("a node keeps the kind it was made as")
    }

    pub fn made_as<T: Element>(&self, id: NodeId) -> Option<NodeOf<T>> {
        let slot = self.slot(id)?;
        (self.kinds[slot] == std::any::TypeId::of::<T>()).then_some(NodeOf {
            id,
            kind: PhantomData,
        })
    }

    pub fn taken(&self, id: NodeId) -> bool {
        self.slot(id).is_some_and(|slot| self.nodes[slot].is_none())
    }

    /// `None` for a node of another kind, for code holding only a `NodeId` (from a
    /// `NodeRef` or a tree walk).
    pub fn kind_of<T: Element>(&self, id: NodeId) -> Option<NodeOf<T>> {
        self.element(id)?.as_any().is::<T>().then_some(NodeOf {
            id,
            kind: PhantomData,
        })
    }

    pub fn take(&mut self, id: impl Into<NodeId>) -> Box<dyn Element> {
        let id = id.into();
        let slot = self.slot(id).expect("node was removed");
        self.nodes[slot].take().expect("node was removed")
    }

    pub fn put_back(&mut self, id: impl Into<NodeId>, element: Box<dyn Element>) {
        let id = id.into();
        let slot = self.slot(id).expect("node was removed");
        self.nodes[slot] = Some(element);
        if self.adoption.get_mut()[slot] == Adoption::Taken {
            self.queue_adoption(id);
        }
    }

    pub fn invalidate(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.layout_revision = self.layout_revision.wrapping_add(1);
        self.everything = true;
        self.stale.fill(true);
        self.unplaced.fill(true);
        self.boundaries.clear();
        self.forget_marks();
    }

    pub fn invalidate_node(&mut self, id: impl Into<NodeId>) {
        let id = id.into();
        self.layout_revision = self.layout_revision.wrapping_add(1);
        self.relaid.push(id);
        self.repaint_node(id);
        self.mark_stale(id);
        self.queue_adoption(id);
    }

    pub fn relayout_alone_mut_as<T: Element>(&mut self, node: NodeOf<T>) -> &mut T {
        let id = node.id;
        self.layout_revision = self.layout_revision.wrapping_add(1);
        self.relaid.push(id);
        self.repaint_node(id);
        if let Some(slot) = self.slot(id) {
            self.stale[slot] = true;
            self.unplaced[slot] = true;
            self.boundaries.push(id);
        }
        self.forget_marks();
        self.downcast_mut(node)
    }

    fn queue_adoption(&mut self, id: NodeId) {
        let Some(slot) = self.slot(id) else {
            return;
        };
        let adoption = &mut self.adoption.get_mut()[slot];
        if *adoption != Adoption::Queued {
            *adoption = Adoption::Queued;
            self.adopting.get_mut().push(id);
        }
    }

    pub fn repaint_node(&mut self, id: NodeId) {
        self.revision = self.revision.wrapping_add(1);
        self.changed.push(id);
        self.repaints.push(id);
    }

    pub fn note_relaid(&mut self, id: NodeId) {
        self.repaints.push(id);
    }

    pub fn take_repaints(&mut self) -> Vec<NodeId> {
        std::mem::take(&mut self.repaints)
    }

    fn mark_stale(&mut self, id: NodeId) {
        if self.adopt() {
            self.forget_marks();
        }
        let epoch = self.mark_epoch.wrapping_add(1);
        let mut current = Some(id);
        for _ in 0..ANCESTOR_LIMIT {
            let Some((node, slot)) = current.and_then(|node| Some((node, self.slot(node)?))) else {
                return;
            };
            if self.fence == Some(node) {
                return;
            }
            if node != id
                && self.nodes[slot]
                    .as_deref()
                    .is_some_and(Element::relayout_boundary)
            {
                self.unplaced[slot] = true;
                self.boundaries.push(node);
                return;
            }
            if self.marks[slot] == epoch {
                return;
            }
            self.marks[slot] = epoch;
            self.stale[slot] = true;
            self.unplaced[slot] = true;
            current = self.parents.get_mut()[slot];
        }
    }

    fn forget_marks(&mut self) {
        self.mark_epoch = self.mark_epoch.wrapping_add(1);
    }

    pub(crate) fn fence(&mut self, fence: Option<NodeId>) -> Option<NodeId> {
        self.forget_marks();
        std::mem::replace(&mut self.fence, fence)
    }

    pub fn take_boundaries(&mut self) -> Vec<NodeId> {
        let mut boundaries = std::mem::take(&mut self.boundaries);
        boundaries.sort_unstable_by_key(|id| (id.index(), id.generation()));
        boundaries.dedup();
        // Many are beside each other, as the cells of a row are.
        let mut depths = HashMap::default();
        boundaries.sort_by_cached_key(|id| {
            self.parent(*id)
                .map(|parent| *depths.entry(parent).or_insert_with(|| self.depth(parent)))
        });
        boundaries
    }

    /// Leaves `boundaries` to the next layout, as they changed after this one laid them out.
    pub fn keep_boundaries(&mut self, boundaries: Vec<NodeId>) {
        self.boundaries.extend(boundaries);
    }

    fn depth(&self, id: NodeId) -> usize {
        let mut depth = 0;
        let mut current = self.parent(id);
        while let Some(parent) = current
            && depth < ANCESTOR_LIMIT
        {
            depth += 1;
            current = self.parent(parent);
        }
        depth
    }

    pub fn stale(&self, id: NodeId) -> bool {
        self.slot(id).is_none_or(|slot| self.stale[slot])
    }

    pub fn clear_stale(&mut self, id: NodeId) {
        if let Some(slot) = self.slot(id) {
            self.stale[slot] = false;
        }
        self.forget_marks();
    }

    pub fn unplaced(&self, id: NodeId) -> bool {
        self.slot(id).is_none_or(|slot| self.unplaced[slot])
    }

    pub fn clear_unplaced(&mut self, id: NodeId) {
        if let Some(slot) = self.slot(id) {
            self.unplaced[slot] = false;
        }
        self.forget_marks();
    }

    fn adopt(&self) -> bool {
        !self.adopting.borrow().is_empty() && self.adopt_queued()
    }

    fn adopt_queued(&self) -> bool {
        let mut pending = std::mem::take(&mut *self.adopting.borrow_mut());
        let mut moved = false;
        let mut parents = self.parents.borrow_mut();
        let mut adoption = self.adoption.borrow_mut();
        let mut adopted = self.adopted.borrow_mut();
        for parent in pending.drain(..) {
            let Some(slot) = self.slot(parent) else {
                continue;
            };
            if adoption[slot] != Adoption::Queued {
                continue;
            }
            adoption[slot] = Adoption::Settled;
            if self.watched_slots.get(slot).copied().unwrap_or(false) {
                self.reparented.set(true);
            }
            if self.removed[slot] {
                continue;
            }
            let Some(element) = self.nodes[slot].as_deref() else {
                adoption[slot] = Adoption::Taken;
                continue;
            };
            let revision = element.children_revision();
            if revision.is_some() && adopted[slot] == revision {
                continue;
            }
            adopted[slot] = revision;
            self.marked.borrow_mut().push((parent, Mark::LISTS));
            element.for_each_child(&mut |child| {
                let Some(held) = self.slot(child).map(|slot| &mut parents[slot]) else {
                    return;
                };
                if *held != Some(parent) {
                    if held.replace(parent).is_some() {
                        self.moves.set(self.moves.get() + 1);
                    }
                    moved = true;
                }
            });
        }
        drop(parents);
        drop(adopted);
        let mut adopting = self.adopting.borrow_mut();
        if adopting.is_empty() {
            *adopting = pending;
        }
        if moved {
            self.reparented.set(true);
        }
        moved
    }

    pub fn adopt_children(&mut self, id: NodeId) {
        self.queue_adoption(id);
    }

    pub fn watch(&mut self, path: Vec<NodeId>) {
        for id in std::mem::take(&mut self.watched) {
            if let Some(watched) = self.watched_slots.get_mut(id.index() as usize) {
                *watched = false;
            }
        }
        self.watched_slots.resize(self.nodes.len(), false);
        for id in &path {
            if let Some(slot) = self.slot(*id) {
                self.watched_slots[slot] = true;
            }
        }
        self.watched = path;
    }

    pub fn take_reparented(&mut self) -> bool {
        self.adopt();
        self.reparented.replace(false)
    }

    /// Has what was read off the nodes above one be read again, as `node`, which may be one of them,
    /// changed: not for one in no tree yet, above which nothing was read.
    pub(crate) fn changed_above(&self, node: NodeId, root: Option<NodeId>) {
        if self.parent(node).is_some() || root == Some(node) {
            self.moves.set(self.moves.get() + 1);
        }
    }

    /// How often a node was found to have gone from one parent to another, or to have changed for
    /// what is in it (`changed_above`): what was read off the nodes above one up to the root holds
    /// until the next.
    pub(crate) fn moves(&self) -> u64 {
        self.adopt();
        self.moves.get()
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.adopt();
        self.parents.borrow()[self.slot(id)?]
            .filter(|parent| self.slot(*parent).is_some_and(|slot| !self.removed[slot]))
    }

    /// What the nearest of `node` and the nodes above it that `says` anything says. Where many are
    /// asked of, `seen` holds what was found so far, so what they share is gone over once.
    pub(crate) fn nearest<T: Copy>(
        &self,
        node: NodeId,
        seen: Option<&mut HashMap<NodeId, T>>,
        says: impl Fn(NodeId) -> Option<T>,
    ) -> Option<T> {
        let mut current = Some(node);
        let mut found = None;
        for _ in 0..ANCESTOR_LIMIT {
            let id = current?;
            let held = seen.as_ref().and_then(|seen| seen.get(&id).copied());
            found = held.or_else(|| says(id));
            if found.is_some() {
                break;
            }
            current = self.parent(id);
        }
        if let (Some(seen), Some(found)) = (seen, found) {
            // Most nodes are asked of once, and only the ones above them again.
            let mut passed = self.parent(node).filter(|_| current != Some(node));
            while let Some(id) = passed.filter(|_| passed != current) {
                seen.insert(id, found);
                passed = self.parent(id);
            }
        }
        found
    }

    pub fn relaid_len(&self) -> usize {
        self.relaid.len()
    }

    pub fn relaid_since(&self, watermark: usize) -> &[NodeId] {
        self.relaid.get(watermark..).unwrap_or_default()
    }

    pub fn take_changed(&mut self) -> Vec<NodeId> {
        self.relaid.clear();
        let mut changed = std::mem::take(&mut self.changed);
        changed.sort_unstable_by_key(|id| (id.index(), id.generation()));
        changed.dedup();
        changed
    }

    pub fn take_everything(&mut self) -> bool {
        std::mem::take(&mut self.everything)
    }

    pub fn remove(&mut self, id: NodeId) -> Option<Box<dyn Element>> {
        self.invalidate_node(id);
        let slot = self.slot(id)?;
        self.owners[slot] = None;
        let element = self.nodes[slot].take()?;
        self.removed[slot] = true;
        self.live -= 1;
        self.released.push(id.index());
        Some(element)
    }

    /// Makes `id` another node to who knows it by `identity`: it now shows another item.
    pub(crate) fn renew(&mut self, id: NodeId) {
        if let Some(slot) = self.slot(id) {
            self.renewals[slot] = self.renewals[slot].wrapping_add(1);
        }
    }

    /// Which of the nodes and items its slot has held `id` stands for now.
    pub(crate) fn identity(&self, id: NodeId) -> u8 {
        let renewals = self.slot(id).map_or(0, |slot| self.renewals[slot]);
        id.generation().wrapping_add(renewals) as u8
    }

    pub fn take_released(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.released)
    }

    pub fn recycle(&mut self, released: Vec<u32>) {
        for index in released {
            let slot = index as usize;
            if self.nodes[slot].is_some() {
                continue;
            }
            // Past every identity the node was described by.
            let renewals = std::mem::take(&mut self.renewals[slot]);
            self.generations[slot] = self.generations[slot].wrapping_add(renewals + 1);
            self.free.push(index);
        }
    }
}
