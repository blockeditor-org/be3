use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use be_lib_stable_hash::{HashMap, HashSet};
use be_sdk_beui::ContentProjection;
use be_sdk_beui::be_block_content::{ObjectId, Touched};
use be_sdk_beui::beui::Rect;
use be_sdk_beui::beui::reactive::*;
use be_type_infinite_canvas::{
    Canvas, CanvasArea, CanvasEntity, CanvasPoint, CanvasRaster, CanvasReader, CanvasWithin, Entity,
};
use uuid::Uuid;

use super::paint::drawn_bounds;
use super::stand_in::StandIn;
use crate::geometry::{WorldRect, entity_bounds};
use be_type_infinite_canvas::CanvasContent;

/// The ids a caller holds, such as those selected.
type Selection = std::collections::HashSet<Uuid>;

/// The entities selected as they are, in the order the canvas draws them.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct Selected {
    /// Each with all it holds: none of them is in another.
    pub(crate) whole: Rc<Vec<CanvasEntity>>,
    /// The same with what they hold for a group, which has no look of its own.
    pub(crate) members: Rc<Vec<CanvasEntity>>,
}

/// Where an entity is among the others.
#[derive(Clone, Copy, PartialEq)]
struct Stands {
    holder: Option<Uuid>,
    /// What it makes of what is on its plane, if it is a frame, whatever it is in and wherever.
    plane: Option<CanvasWithin>,
    /// Its box around what it holds (`CanvasReader::around_unread`).
    around: Option<CanvasArea>,
}

/// One entity as it is on its plane (`Plane`).
#[derive(Clone, Copy)]
pub(crate) struct EntitySignals {
    stands: Memo<Stands>,
    /// Without a group's box, which follows no change of what the group holds.
    held: Memo<Option<CanvasEntity>>,
    /// What it makes of what it holds, on the plane of that.
    holds: Memo<Option<CanvasWithin>>,
    /// Where the plane it has lies on its own.
    origin: Memo<CanvasPoint>,
    drawn: Memo<Option<CanvasEntity>>,
    raster: Memo<Option<CanvasRaster>>,
}

impl EntitySignals {
    /// The entity as it is drawn on its plane.
    pub(crate) fn drawn(&self) -> Memo<Option<CanvasEntity>> {
        self.drawn
    }

    pub(crate) fn origin(&self) -> Memo<CanvasPoint> {
        self.origin
    }

    pub(crate) fn raster(&self) -> Memo<Option<CanvasRaster>> {
        self.raster
    }
}

/// The signals of one entity, kept while something watches it: a canvas of many thousands makes
/// them for those it shows alone, and reads the rest from its content.
struct Slot {
    signals: EntitySignals,
    watchers: usize,
    _scope: Scope,
}

struct Slots {
    content: ContentProjection<CanvasContent>,
    owner: ScopeContext,
    slots: RefCell<HashMap<Uuid, Slot>>,
    released: RefCell<HashSet<Uuid>>,
    catalog: RefCell<Catalog>,
    /// The `least` the window was chosen for (`Entities::show`).
    window_for: Cell<f32>,
    /// The entities that have nodes (`Entities::shown`).
    built: RefCell<HashSet<Uuid>>,
    /// The entities edited a few at a time since the window was chosen, by anyone: what a person
    /// is making or holding, which is built whatever its size.
    edited: RefCell<HashSet<Uuid>>,
    /// Lets go of the signals nothing watches any more, once what stopped watching has run.
    sweeping: Cell<Option<Timer>>,
    /// Sets of entities read as they change (`Entities::among`), each with a count of the edits
    /// that touched one of its entities.
    followed: RefCell<Vec<(Signal<Selection>, Signal<u64>)>>,
}

#[derive(Clone, Copy)]
pub(crate) struct Entities {
    slots: Stored<Slots>,
    /// Every entity, in the order they are drawn: what one holds follows it.
    ids: Memo<Vec<Uuid>>,
    /// The same but for the draft, each with how many others hold it.
    nested: Memo<Vec<(Uuid, usize)>>,
    /// Counts the changes to what entities are called by.
    renamed: Signal<u64>,
    frames: Signal<Vec<CanvasEntity>>,
    embedding: Signal<Vec<Embedding>>,
    extent: Signal<Option<WorldRect>>,
    /// An entity of this canvas's own, not written yet: a new text box until its first
    /// keystroke. It is listed, drawn and hit like a written one, last, and peers never see it.
    draft: Signal<Option<CanvasEntity>>,
    drafted: Memo<Option<Uuid>>,
    /// The part of the world whose entities are shown.
    window: Signal<Option<WorldRect>>,
    /// Counts the changes to which entities are in the window, or to their order.
    crossed: Signal<u64>,
    /// Counts the edits of entities a stand-in is shown for.
    stood_in: Signal<u64>,
}

/// An entity that shows a block.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Embedding {
    pub(crate) id: Uuid,
    /// The longer of its sides, in the world's units.
    pub(crate) side: f32,
}

/// The size on screen from which a block is shown by its app, and not as its card alone, which
/// says as much of one that small, and from which what it shows takes input.
pub(crate) const LEAST_EMBEDDED: f32 = 24.0;

/// The longer side of `entity`, which shows a block, in the world's units.
pub(crate) fn embedded_side(entity: &CanvasEntity) -> f32 {
    entity.transform().size.x.max(entity.transform().size.y)
}

/// What the canvas draws, in order.
#[derive(Clone)]
pub(crate) enum Piece {
    Built(Uuid),
    /// The entities from this one on that have no nodes.
    StandIns(Uuid, Vec<Rc<StandIn>>),
    /// The plane of this frame, and what is drawn on it in that part of it.
    Plane(Uuid, Rect, Vec<Piece>),
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(crate) enum PieceKey {
    Built(Uuid),
    StandIns(Uuid),
    Plane(Uuid),
}

impl Piece {
    pub(crate) fn key(&self) -> PieceKey {
        match self {
            Self::Built(id) => PieceKey::Built(*id),
            Self::StandIns(first, _) => PieceKey::StandIns(*first),
            Self::Plane(frame, ..) => PieceKey::Plane(*frame),
        }
    }

    /// Adds the entities that have nodes among `pieces` to `ids`.
    pub(crate) fn built(pieces: &[Self], ids: &mut std::collections::HashSet<Uuid>) {
        for piece in pieces {
            match piece {
                Self::Built(id) => {
                    ids.insert(*id);
                }
                Self::StandIns(..) => {}
                Self::Plane(_, _, held) => Self::built(held, ids),
            }
        }
    }
}

impl PartialEq for Piece {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::StandIns(first, run), Self::StandIns(other_first, other)) => {
                first == other_first
                    && run.len() == other.len()
                    && run
                        .iter()
                        .zip(other)
                        .all(|(run, other)| Rc::ptr_eq(run, other))
            }
            (Self::Plane(frame, at, held), Self::Plane(other_frame, other_at, other)) => {
                (frame, at, held) == (other_frame, other_at, other)
            }
            _ => self.key() == other.key(),
        }
    }
}

#[derive(Default)]
struct Wanted {
    /// What is in the window.
    inside: HashSet<Uuid>,
    /// What to build nodes and signals for.
    built: HashSet<Uuid>,
    /// Those of them to build in this very frame.
    held: HashSet<Uuid>,
    /// All of it, and what is still built, in the order it is drawn.
    order: Vec<Uuid>,
}

/// Which step of sizes `length` is in, two of them to a doubling.
fn size_step(length: f32) -> i32 {
    (length.max(f32::MIN_POSITIVE).log2() * 2.0).floor() as i32
}

/// The size in the world of what is `on_screen` long at a camera's `scale`, or up to a step
/// larger: it changes a few times in a zoom, not in each of its frames.
pub(crate) fn stepped(on_screen: f32, scale: f32) -> f32 {
    on_screen / ((scale.max(f32::MIN_POSITIVE).log2() * 2.0).ceil() / 2.0).exp2()
}

struct Listed {
    /// The frame whose plane it is on, None for the canvas itself.
    plane: Option<Uuid>,
    frame: bool,
    /// The longer of its sides, if it shows a block.
    embeds: Option<f32>,
    /// What it draws on its plane (`drawn_bounds`).
    drawn: WorldRect,
    /// What it follows: what it is bound to, and the frames only one of the two is in.
    targets: Vec<Uuid>,
    /// What is drawn for it without nodes, None for nothing.
    stand_in: Option<Rc<StandIn>>,
}

#[derive(Clone, Copy, PartialEq)]
struct Edge(f32);

impl Eq for Edge {}

impl PartialOrd for Edge {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Edge {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

#[derive(Default)]
struct Edges([BTreeMap<Edge, usize>; 4]);

impl Edges {
    fn sides(bounds: WorldRect) -> [Edge; 4] {
        [bounds.min.x, bounds.min.y, bounds.max.x, bounds.max.y].map(Edge)
    }

    fn add(&mut self, bounds: WorldRect) {
        for (side, edge) in self.0.iter_mut().zip(Self::sides(bounds)) {
            *side.entry(edge).or_default() += 1;
        }
    }

    fn remove(&mut self, bounds: WorldRect) {
        for (side, edge) in self.0.iter_mut().zip(Self::sides(bounds)) {
            if let Some(count) = side.get_mut(&edge) {
                *count -= 1;
                if *count == 0 {
                    side.remove(&edge);
                }
            }
        }
    }

    fn extent(&self) -> Option<WorldRect> {
        let [left, top, right, bottom] = &self.0;
        Some(WorldRect {
            min: CanvasPoint::new(left.first_key_value()?.0.0, top.first_key_value()?.0.0),
            max: CanvasPoint::new(right.last_key_value()?.0.0, bottom.last_key_value()?.0.0),
        })
    }
}

const CELL: f32 = 256.0;

/// How many entities a frame builds or lets go of at most: each takes some 0.05 ms.
const AT_ONCE: usize = 30;

/// How many entities are built at most, the largest first.
const MOST_BUILT: usize = 2_000;

/// How long a view that builds in one frame is left alone first.
const REST: Duration = Duration::from_millis(200);

/// About how many stand-ins follow one another in one drawing.
const RUN: usize = 256;

#[derive(Default)]
struct Cells(HashMap<(i32, i32), HashSet<Uuid>>);

impl Cells {
    fn covering(rect: WorldRect) -> impl Iterator<Item = (i32, i32)> {
        let cell = |at: f32| (at / CELL).floor().clamp(i32::MIN as f32, i32::MAX as f32) as i32;
        let (left, top) = (cell(rect.min.x), cell(rect.min.y));
        let (right, bottom) = (cell(rect.max.x), cell(rect.max.y));
        (left..=right).flat_map(move |x| (top..=bottom).map(move |y| (x, y)))
    }

    fn add(&mut self, id: Uuid, rect: WorldRect) {
        for at in Self::covering(rect) {
            self.0.entry(at).or_default().insert(id);
        }
    }

    fn remove(&mut self, id: Uuid, rect: WorldRect) {
        for at in Self::covering(rect) {
            if let Some(held) = self.0.get_mut(&at) {
                held.remove(&id);
                if held.is_empty() {
                    self.0.remove(&at);
                }
            }
        }
    }

    /// What is in the cells `rect` is in, or None where those are more than hold anything.
    fn near(&self, rect: WorldRect) -> Option<HashSet<Uuid>> {
        let across = (rect.max.x - rect.min.x) / CELL + 1.0;
        let down = (rect.max.y - rect.min.y) / CELL + 1.0;
        (across * down <= self.0.len() as f32).then(|| {
            let cells = Self::covering(rect).filter_map(|at| self.0.get(&at));
            cells.flatten().copied().collect()
        })
    }
}

/// What a frame holds is told from the frame's place and drawn beneath one node, its plane, so that
/// moving the frame changes none of it. What a group holds is on the plane the group is on.
#[derive(Default)]
struct Plane {
    /// The frame whose plane the frame is on.
    around: Option<Uuid>,
    /// Where it lies on the canvas.
    origin: CanvasPoint,
    /// The part of it whose entities are shown: more than the canvas's window shows of it, so that
    /// few of the frames of a drag change what is in it.
    window: Option<WorldRect>,
    cells: Cells,
    edges: Edges,
}

impl Plane {
    /// Follows the canvas's `window`; answers whether its own is another.
    fn look(&mut self, window: Option<WorldRect>) -> bool {
        let seen = window.map(|window| window.moved(-self.origin.x, -self.origin.y));
        if let (Some(held), Some(seen)) = (self.window, seen)
            && held.contains_rect(seen)
        {
            return false;
        }
        let window = seen.map(|seen| seen.grown(0.25));
        std::mem::replace(&mut self.window, window) != window
    }
}

#[derive(Default)]
struct Catalog {
    /// Every entity but the groups, which draw nothing.
    listed: HashMap<Uuid, Listed>,
    /// The canvas itself, and each frame that holds something.
    planes: HashMap<Option<Uuid>, Plane>,
    bound_by: HashMap<Uuid, HashSet<Uuid>>,
    framing: HashSet<Uuid>,
    embedders: HashSet<Uuid>,
    frames: Vec<CanvasEntity>,
    embedding: Vec<Embedding>,
    /// How many entities were looked at, by it or by a walk of what holds them.
    visited: usize,
}

struct Catalogued {
    frames: Vec<CanvasEntity>,
    embedding: Vec<Embedding>,
    extent: Option<WorldRect>,
    /// Whether an entity came into the window or left it, or some changed their order.
    crossed: bool,
    changed: HashSet<Uuid>,
    /// The entities in the order they are drawn, each with how many others hold it, if that changed.
    reordered: Option<Vec<(Uuid, usize)>>,
}

/// What is drawn on each plane, as it is put together (`Entities::pieces`).
#[derive(Default)]
struct Laid(HashMap<Option<Uuid>, LaidOn>);

#[derive(Default)]
struct LaidOn {
    pieces: Vec<Piece>,
    run: Option<(Uuid, Vec<Rc<StandIn>>)>,
}

impl LaidOn {
    fn end_run(&mut self) {
        let ended = (self.run.take()).map(|(first, run)| Piece::StandIns(first, run));
        self.pieces.extend(ended);
    }
}

impl Laid {
    /// What is on `plane`, whose own place is after what is there on the one around it.
    fn on(&mut self, plane: Option<Uuid>, catalog: &Catalog) -> &mut LaidOn {
        if let Some(frame) = plane
            && !self.0.contains_key(&plane)
        {
            let around = catalog.planes.get(&plane).and_then(|plane| plane.around);
            let on = self.on(around, catalog);
            on.end_run();
            on.pieces.push(Piece::Plane(frame, Rect::ZERO, Vec::new()));
        }
        self.0.entry(plane).or_default()
    }

    fn take(&mut self, plane: Option<Uuid>, catalog: &Catalog) -> Vec<Piece> {
        let mut on = self.0.remove(&plane).unwrap_or_default();
        on.end_run();
        let mut pieces = on.pieces;
        for piece in &mut pieces {
            if let Piece::Plane(frame, window, held) = piece {
                let plane = catalog.planes.get(&Some(*frame));
                *window = plane
                    .and_then(|plane| plane.window)
                    .map_or(Rect::ZERO, |window| window.rect());
                *held = self.take(Some(*frame), catalog);
            }
        }
        pieces
    }
}

fn sum_of<'a>(frames: impl Iterator<Item = &'a EntitySignals>) -> CanvasPoint {
    frames.fold(CanvasPoint::default(), |sum, frame| {
        let at = frame.origin.get();
        CanvasPoint::new(sum.x + at.x, sum.y + at.y)
    })
}

impl Listed {
    /// The longer side of what it draws.
    fn side(&self) -> f32 {
        let size = self.drawn.size();
        size.x.max(size.y)
    }
}

/// The entity whose change of place, or of whether it shows or is locked, changes what it holds,
/// and whether it is its place alone.
fn holding(touched: &Touched) -> Option<(Uuid, bool)> {
    let fields = [
        Entity::ROTATION.index(),
        Entity::HIDDEN.index(),
        Entity::LOCKED.index(),
    ];
    match touched {
        Touched::Field(object, _) if *object == ObjectId::ROOT => None,
        Touched::Field(object, field) if *field == Entity::POSITION.index() => {
            Some((object.as_uuid(), true))
        }
        Touched::Field(object, field) if fields.contains(field) => Some((object.as_uuid(), false)),
        _ => None,
    }
}

/// Adds `id` and what is on the plane it is on by being in it to `moved`.
fn moved_with(content: &CanvasContent, id: Uuid, moved: &mut HashSet<Uuid>) {
    moved.insert(id);
    if !CanvasReader::new(content).is_frame(id) {
        for held in Canvas::held_by(content, Some(id)) {
            moved_with(content, held, moved);
        }
    }
}

/// The frames `id` is in, the nearest first.
fn frames_around(content: &CanvasContent, id: Uuid) -> impl Iterator<Item = Uuid> {
    let reader = CanvasReader::new(content);
    Canvas::holders(content, id).filter(move |holder| reader.is_frame(*holder))
}

/// The entity something of which changed besides what it holds.
fn touched_itself(touched: &Touched) -> Option<Uuid> {
    match touched {
        Touched::Field(object, field) if *field != Entity::CHILDREN.index() => {
            Some(object.as_uuid())
        }
        _ => None,
    }
}

/// Whether it is something an entity's row says of it (`Entities::named`). What is put in or taken
/// out is another entity.
fn is_name(touched: &Touched) -> bool {
    let fields = [
        Entity::SHAPE.index(),
        Entity::TEXT.index(),
        Entity::PLACEHOLDER.index(),
        Entity::BLOCK.index(),
        Entity::START_ARROWHEAD.index(),
        Entity::END_ARROWHEAD.index(),
        Entity::HIDDEN.index(),
    ];
    match touched {
        Touched::Field(_, field) => fields.contains(field),
        Touched::Everything => true,
        Touched::Subtree(_) => false,
    }
}

/// Whether it is a list of entities.
fn is_list(touched: &Touched) -> bool {
    match touched {
        Touched::Field(ObjectId::ROOT, field) => *field == Canvas::ENTITIES.index(),
        Touched::Field(_, field) => *field == Entity::CHILDREN.index(),
        _ => false,
    }
}

impl Catalog {
    fn is_in_window(&self, listed: Option<&Listed>) -> bool {
        listed.is_some_and(|listed| {
            let window = self
                .planes
                .get(&listed.plane)
                .and_then(|plane| plane.window);
            window.is_some_and(|window| window.touches(listed.drawn))
        })
    }

    /// What is drawn in the windows of the planes.
    fn inside(&self) -> HashSet<Uuid> {
        self.drawn_in(|plane| plane.window)
    }

    /// What draws in `rect` of the canvas.
    fn touching(&self, rect: WorldRect) -> HashSet<Uuid> {
        self.drawn_in(|plane| Some(rect.moved(-plane.origin.x, -plane.origin.y)))
    }

    /// What draws in the part of each plane that `part` tells.
    fn drawn_in(&self, part: impl Fn(&Plane) -> Option<WorldRect>) -> HashSet<Uuid> {
        let mut found = HashSet::default();
        // The planes with fewer cells than their part, looked through together.
        let mut wide = HashMap::<Option<Uuid>, WorldRect>::default();
        for (id, plane) in &self.planes {
            let Some(rect) = part(plane) else { continue };
            match plane.cells.near(rect) {
                Some(mut near) => {
                    near.retain(|id| {
                        let listed = self.listed.get(id);
                        listed.is_some_and(|listed| rect.touches(listed.drawn))
                    });
                    match found.is_empty() {
                        true => found = near,
                        false => found.extend(near),
                    }
                }
                None => {
                    wide.insert(*id, rect);
                }
            }
        }
        if !wide.is_empty() {
            let touches = |listed: &Listed| {
                let rect = wide.get(&listed.plane);
                rect.is_some_and(|rect| rect.touches(listed.drawn))
            };
            let listed = self.listed.iter().filter(|(_, listed)| touches(listed));
            found.extend(listed.map(|(id, _)| *id));
        }
        found
    }

    /// Follows the canvas's `window`; answers whether what is shown is another.
    fn look(&mut self, window: Option<WorldRect>) -> bool {
        let mut other = false;
        for (id, plane) in &mut self.planes {
            other |= match id {
                Some(_) => plane.look(window),
                None => std::mem::replace(&mut plane.window, window) != window,
            };
        }
        other
    }

    /// The plane `id`, made if it is not there yet.
    fn plane(
        &mut self,
        id: Option<Uuid>,
        reader: &CanvasReader,
        content: &CanvasContent,
        window: Option<WorldRect>,
    ) -> &mut Plane {
        self.planes.entry(id).or_insert_with(|| {
            let mut plane = Plane::default();
            match id {
                Some(id) => {
                    plane.around = frames_around(content, id).next();
                    plane.origin = reader.origin(id);
                    plane.look(window);
                }
                None => plane.window = window,
            }
            plane
        })
    }

    /// Lets go of what is known of `id`.
    fn unlist(&mut self, id: Uuid) -> Option<Listed> {
        self.framing.remove(&id);
        self.embedders.remove(&id);
        let was = self.listed.remove(&id)?;
        if let Some(plane) = self.planes.get_mut(&was.plane) {
            plane.edges.remove(was.drawn);
            plane.cells.remove(id, was.drawn);
        }
        for target in &was.targets {
            if let Some(followers) = self.bound_by.get_mut(target) {
                followers.remove(&id);
                if followers.is_empty() {
                    self.bound_by.remove(target);
                }
            }
        }
        Some(was)
    }

    /// Follows what changed in the content, whose `window` is shown.
    fn refresh(
        &mut self,
        content: &CanvasContent,
        touched: &[Touched],
        window: Option<WorldRect>,
    ) -> Catalogued {
        let everything = touched.contains(&Touched::Everything);
        let mut changed: HashSet<Uuid> = match everything {
            true => (Canvas::ids(content).into_iter())
                .chain(self.listed.keys().copied())
                .collect(),
            false => {
                let own: HashSet<Uuid> = touched.iter().filter_map(touched_itself).collect();
                // What a frame holds is no change of the frame.
                let around = |id: &Uuid| {
                    !own.contains(id)
                        && self.framing.contains(id)
                        && Canvas::holder_of(content, *id).is_some()
                };
                (touched.iter())
                    .filter_map(|touched| match touched {
                        Touched::Subtree(id) if *id != ObjectId::ROOT => Some(id.as_uuid()),
                        _ => None,
                    })
                    .filter(|id| !around(id))
                    .collect()
            }
        };
        for (holder, by_place) in touched.iter().filter_map(holding) {
            match by_place {
                true => moved_with(content, holder, &mut changed),
                false => changed.extend(Canvas::with_held(content, holder)),
            }
        }
        let followers: Vec<Uuid> = changed
            .iter()
            .filter_map(|id| self.bound_by.get(id))
            .flatten()
            .copied()
            .collect();
        changed.extend(followers);
        let reordered = everything || touched.iter().any(is_list);
        let reader = CanvasReader::new(content);
        let mut kinds_changed = reordered;
        let mut crossed = reordered;
        if reordered
            || changed
                .iter()
                .any(|id| self.planes.contains_key(&Some(*id)))
        {
            for (id, plane) in &mut self.planes {
                if let Some(id) = id {
                    plane.around = frames_around(content, *id).next();
                    plane.origin = reader.origin(*id);
                    crossed |= plane.look(window);
                }
            }
        }
        for id in &changed {
            let was_shown = self.is_in_window(self.listed.get(id));
            let was = self.unlist(*id);
            let entity = reader.outline(*id).filter(|entity| !entity.is_group());
            let Some(mut entity) = entity else {
                kinds_changed |= was.is_some();
                crossed |= was_shown;
                continue;
            };
            self.visited += 1;
            entity.follow(|target| reader.outline(target));
            let around: Vec<Uuid> = frames_around(content, *id).collect();
            let bound = entity.bindings.iter().flatten();
            let bound: Vec<Uuid> = bound.map(|binding| binding.entity).collect();
            let mut targets = bound.clone();
            for target in bound {
                let others: Vec<Uuid> = frames_around(content, target).collect();
                let apart = |(these, those): (&Vec<Uuid>, &Vec<Uuid>)| {
                    let these = these.iter().filter(|id| !those.contains(id));
                    these.copied().collect::<Vec<_>>()
                };
                targets.extend(apart((&around, &others)));
                targets.extend(apart((&others, &around)));
            }
            let on = around.first().copied();
            let origin = self.plane(on, &reader, content, window).origin;
            let entity = entity.carried(CanvasPoint::new(-origin.x, -origin.y));
            let listed = Listed {
                plane: on,
                frame: entity.is_frame(),
                embeds: (entity.block.is_some() && entity.shape.embeds_block())
                    .then(|| embedded_side(&entity)),
                drawn: drawn_bounds(&entity),
                targets,
                stand_in: StandIn::of(&entity).map(Rc::new),
            };
            crossed |= was_shown != self.is_in_window(Some(&listed))
                || was.as_ref().is_some_and(|was| {
                    was_shown
                        && (was.plane != listed.plane
                            || size_step(was.side()) != size_step(listed.side()))
                });
            kinds_changed |= listed.frame
                || was.is_none_or(|was| (was.frame, was.embeds) != (listed.frame, listed.embeds));
            if listed.frame {
                self.framing.insert(*id);
            }
            if listed.embeds.is_some() {
                self.embedders.insert(*id);
            }
            let plane = self.plane(on, &reader, content, window);
            plane.edges.add(listed.drawn);
            plane.cells.add(*id, listed.drawn);
            for target in &listed.targets {
                self.bound_by.entry(*target).or_default().insert(*id);
            }
            self.listed.insert(*id, listed);
        }
        self.planes
            .retain(|id, plane| id.is_none() || !plane.cells.0.is_empty());
        if kinds_changed {
            self.frames = Canvas::in_order(content, self.framing.iter().copied())
                .into_iter()
                .filter_map(|id| reader.entity(id))
                .collect();
            self.embedding = Canvas::in_order(content, self.embedders.iter().copied())
                .into_iter()
                .filter_map(|id| {
                    let side = self.listed.get(&id)?.embeds?;
                    Some(Embedding { id, side })
                })
                .collect();
        }
        let extents = self.planes.values().filter_map(|plane| {
            let extent = plane.edges.extent()?;
            Some(extent.moved(plane.origin.x, plane.origin.y))
        });
        Catalogued {
            frames: self.frames.clone(),
            embedding: self.embedding.clone(),
            extent: extents.reduce(WorldRect::union),
            crossed,
            changed,
            reordered: reordered.then(|| Canvas::nested(content)),
        }
    }
}

impl Entities {
    pub(crate) fn new(content: ContentProjection<CanvasContent>) -> Self {
        let objects = content.ids(ObjectId::ROOT, Canvas::ENTITIES);
        let draft: Signal<Option<CanvasEntity>> = create_signal(None);
        let drafted = create_memo(move || draft.with(|draft| draft.as_ref().map(|draft| draft.id)));
        let listed = create_signal(Vec::new());
        let nested = create_memo(move || {
            // That the content arrived.
            objects.track();
            listed.get()
        });
        let ids = create_memo(move || {
            let mut ids: Vec<Uuid> =
                nested.with(|nested| nested.iter().map(|(id, _)| *id).collect());
            if let Some(drafted) = drafted.get()
                && !ids.contains(&drafted)
            {
                ids.push(drafted);
            }
            ids
        });
        let slots = store(Slots {
            content,
            owner: owner_scope().expect("the canvas entities are made in a scope"),
            slots: RefCell::default(),
            released: RefCell::default(),
            catalog: RefCell::new(Catalog::default()),
            window_for: Cell::default(),
            built: RefCell::default(),
            edited: RefCell::default(),
            sweeping: Cell::default(),
            followed: RefCell::new(Vec::new()),
        });
        let entities = Self {
            slots,
            ids,
            nested,
            renamed: create_signal(0),
            frames: create_signal(Vec::new()),
            embedding: create_signal(Vec::new()),
            extent: create_signal(None),
            draft,
            drafted,
            window: create_signal(None),
            crossed: create_signal(0),
            stood_in: create_signal(0),
        };
        content.on_touched(Touched::Subtree(ObjectId::ROOT), move |content, touched| {
            let Some(slots) = entities.slots.try_value() else {
                return;
            };
            if touched.iter().any(is_name) {
                entities.renamed.update(|renamed| *renamed += 1);
            }
            let window = entities.window.get_untracked();
            let mut catalogued = slots.catalog.borrow_mut().refresh(content, touched, window);
            let reordered = catalogued.reordered.take();
            let shows_stand_in = {
                let (catalog, built) = (slots.catalog.borrow(), slots.built.borrow());
                let mut changed = catalogued.changed.iter();
                changed
                    .any(|id| !built.contains(id) && catalog.is_in_window(catalog.listed.get(id)))
            };
            let few = catalogued.changed.len() <= AT_ONCE;
            if few {
                slots.edited.borrow_mut().extend(&catalogued.changed);
            }
            if catalogued.crossed || (few && shows_stand_in) {
                entities.crossed.update(|crossed| *crossed += 1);
            } else if shows_stand_in {
                entities.stood_in.update(|edits| *edits += 1);
            }
            // What is on the plane of a frame moves with that.
            let carries = {
                let catalog = slots.catalog.borrow();
                let planes = catalog.planes.keys().flatten();
                planes
                    .filter(|id| catalogued.changed.contains(*id))
                    .copied()
                    .collect::<Vec<_>>()
            };
            let carried =
                |id: &Uuid| Canvas::holders(content, *id).any(|holder| carries.contains(&holder));
            for (ids, edits) in &*slots.followed.borrow() {
                if reordered.is_some()
                    || ids.with_untracked(|ids| {
                        catalogued.changed.iter().any(|id| ids.contains(id))
                            || (!carries.is_empty() && ids.iter().any(carried))
                    })
                {
                    edits.update(|edits| *edits += 1);
                }
            }
            if entities
                .frames
                .with_untracked(|held| *held != catalogued.frames)
            {
                entities.frames.set(catalogued.frames);
            }
            if entities
                .embedding
                .with_untracked(|held| *held != catalogued.embedding)
            {
                entities.embedding.set(catalogued.embedding);
            }
            entities.extent.set(catalogued.extent);
            if let Some(mut draft) = entities.draft_untracked() {
                CanvasReader::new(content).follow_holder(&mut draft);
                if entities.draft_untracked().as_ref() != Some(&draft) {
                    entities.draft.set(Some(draft));
                }
            }
            if let Some(reordered) = reordered {
                listed.set(reordered);
            }
        });
        entities
    }

    pub(crate) fn ids(&self) -> Memo<Vec<Uuid>> {
        self.ids
    }

    /// Every entity written, in the order they are drawn, each with how many others hold it.
    pub(crate) fn nested(&self) -> Memo<Vec<(Uuid, usize)>> {
        self.nested
    }

    pub(crate) fn is_frame(&self, id: Uuid) -> bool {
        self.read(|content| CanvasReader::new(content).is_frame(id))
    }

    /// The entity `id` with what it is called by, and no more: cheap to ask of every entity.
    pub(crate) fn named(&self, id: Uuid) -> Option<CanvasEntity> {
        self.renamed.track();
        if self.drafted.get() == Some(id) {
            return self.draft.get();
        }
        self.read(|content| CanvasReader::new(content).named(id))
    }

    /// The draft entity's id, when there is one (`draft`).
    pub(crate) fn drafted(&self) -> Memo<Option<Uuid>> {
        self.drafted
    }

    /// The draft entity's id, when there is one, untracked.
    pub(crate) fn drafted_untracked(&self) -> Option<Uuid> {
        self.drafted.get_untracked()
    }

    /// Holds `entity` as the canvas's draft, or drops the draft.
    pub(crate) fn set_draft(&self, entity: Option<CanvasEntity>) {
        self.draft.set(entity);
    }

    /// Changes the draft to `entity` when it has the draft's id; answers whether it had.
    pub(crate) fn redraft(&self, entity: &CanvasEntity) -> bool {
        if self.drafted_untracked() != Some(entity.id) {
            return false;
        }
        self.draft.set(Some(entity.clone()));
        true
    }

    pub(crate) fn draft_untracked(&self) -> Option<CanvasEntity> {
        self.draft.get_untracked()
    }

    pub(crate) fn track_edits(&self) {
        self.slots.value().content.track();
    }

    pub(crate) fn watch(&self, id: Uuid) -> EntitySignals {
        let signals = self.signals(id);
        let slots = self.slots.value();
        if let Some(slot) = slots.slots.borrow_mut().get_mut(&id) {
            slot.watchers += 1;
        }
        let entities = *self;
        on_cleanup(move || entities.unwatch(id));
        signals
    }

    pub(crate) fn get(&self, id: Uuid) -> Option<CanvasEntity> {
        let entity = self.watch(id).drawn.get()?;
        let origin = self.origin(entity.holder());
        Some(entity.carried(origin))
    }

    /// The frames that are `holder` or hold it, the nearest first.
    fn frames_from(&self, holder: Option<Uuid>) -> Vec<EntitySignals> {
        let mut frames = Vec::new();
        let mut next = holder;
        while let Some(holder) = next {
            let signals = self.watch(holder);
            let stands = signals.stands.get();
            if stands.plane.is_some() {
                frames.push(signals);
            }
            next = stands.holder;
        }
        frames
    }

    /// Where the plane of what is in `holder` lies on the canvas.
    fn origin(&self, holder: Option<Uuid>) -> CanvasPoint {
        sum_of(self.frames_from(holder).iter())
    }

    /// Where the plane of what is in `other` lies on that of what is in `holder`: a frame both are
    /// in is not asked where it is.
    fn origin_from(&self, holder: Option<Uuid>, other: Option<Uuid>) -> CanvasPoint {
        let (mut these, mut others) = (self.frames_from(holder), self.frames_from(other));
        while let (Some(this), Some(other)) = (these.last(), others.last())
            && this.origin == other.origin
        {
            these.pop();
            others.pop();
        }
        let (this, other) = (sum_of(these.iter()), sum_of(others.iter()));
        CanvasPoint::new(other.x - this.x, other.y - this.y)
    }

    /// The entity `id` as it is now, read from the content.
    pub(crate) fn get_untracked(&self, id: Uuid) -> Option<CanvasEntity> {
        self.each_untracked([id]).pop()
    }

    /// The entities `ids` as they are now, without those there are not.
    pub(crate) fn each_untracked(&self, ids: impl IntoIterator<Item = Uuid>) -> Vec<CanvasEntity> {
        let draft = self.draft_untracked();
        let drafted = |id: Uuid| draft.clone().filter(|draft| draft.id == id);
        self.read(|content| {
            let reader = CanvasReader::new(content);
            (ids.into_iter())
                .filter_map(|id| {
                    let mut entity = reader.entity(id).or_else(|| drafted(id))?;
                    entity.follow(|target| reader.outline(target).or_else(|| drafted(target)));
                    Some(entity)
                })
                .collect()
        })
    }

    pub(crate) fn read<T>(&self, read: impl FnOnce(&CanvasContent) -> T) -> T {
        self.slots.value().content.live().visible(read)
    }

    pub(crate) fn all(&self) -> Vec<CanvasEntity> {
        self.track_edits();
        self.draft.track();
        self.ids.track();
        self.all_untracked()
    }

    /// Every entity, read from the content: what a person asks for once, not what a gesture does
    /// at each of its moves.
    pub(crate) fn all_untracked(&self) -> Vec<CanvasEntity> {
        self.each_untracked(self.ids.get_untracked())
    }

    /// `ids` in the order the canvas draws them, the draft last, without those it does not hold.
    fn listed_untracked(&self, ids: impl IntoIterator<Item = Uuid>) -> Vec<Uuid> {
        let drafted = self.drafted_untracked();
        let mut holds_draft = false;
        let written = ids.into_iter().filter(|id| {
            let draft = Some(*id) == drafted;
            holds_draft |= draft;
            !draft
        });
        let mut listed = self.read(|content| Canvas::in_order(content, written));
        if holds_draft {
            listed.extend(drafted);
        }
        listed
    }

    pub(crate) fn among_untracked(&self, ids: &Selection) -> Vec<CanvasEntity> {
        self.each_untracked(self.listed_untracked(ids.iter().copied()))
    }

    /// Those `ids` select: without what another of them holds.
    fn selected_untracked(&self, ids: &Selection) -> Selected {
        let whole = self.outer(ids);
        let whole = Rc::new(self.each_untracked(self.listed_untracked(whole)));
        if !whole.iter().any(CanvasEntity::is_group) {
            let members = Rc::clone(&whole);
            return Selected { whole, members };
        }
        // What anything else holds goes along with that, not beside it.
        fn add(reader: &CanvasReader, content: &CanvasContent, id: Uuid, members: &mut Vec<Uuid>) {
            if !reader.is_group(id) {
                return members.push(id);
            }
            for held in Canvas::held_by(content, Some(id)) {
                add(reader, content, held, members);
            }
        }
        let members: Vec<Uuid> = self.read(|content| {
            let reader = CanvasReader::new(content);
            let mut members = Vec::new();
            for entity in whole.iter() {
                add(&reader, content, entity.id, &mut members);
            }
            members
        });
        let members = Rc::new(self.each_untracked(members));
        Selected { whole, members }
    }

    /// `entities` with all they hold, each before what it holds.
    pub(crate) fn with_held<'a>(
        &self,
        entities: impl IntoIterator<Item = &'a CanvasEntity>,
    ) -> Vec<CanvasEntity> {
        let ids: Vec<Uuid> = (entities.into_iter())
            .flat_map(|entity| self.read(|content| Canvas::with_held(content, entity.id)))
            .collect();
        self.each_untracked(ids)
    }

    /// What of `entities` and all they hold goes when they are taken off the canvas: what is locked
    /// stays, and so does what else than a group holds it; a group goes with what of it does.
    pub(crate) fn leaving(&self, entities: &[CanvasEntity]) -> Vec<CanvasEntity> {
        let held = self.with_held(entities);
        let (mut leaving, staying): (Vec<_>, Vec<_>) =
            held.into_iter().partition(|entity| entity.is_removable());
        let around = |entities: &mut dyn Iterator<Item = &CanvasEntity>| -> HashSet<Uuid> {
            self.read(|content| {
                (entities.flat_map(|entity| Canvas::holders(content, entity.id))).collect()
            })
        };
        let kept = around(&mut staying.iter());
        let filled = around(&mut leaving.iter().filter(|entity| !entity.is_group()));
        leaving.retain(|entity| match entity.is_group() {
            true => filled.contains(&entity.id),
            false => !kept.contains(&entity.id),
        });
        leaving
    }

    /// The entities `ids` select as they change: read again only for an edit of one of them or of
    /// something they hold, or of the order.
    pub(crate) fn among(&self, ids: Signal<Selection>) -> Memo<Selected> {
        let entities = *self;
        let edits = create_signal(0);
        self.slots.value().followed.borrow_mut().push((ids, edits));
        create_memo(move || {
            edits.track();
            entities.draft.track();
            ids.with(|ids| entities.selected_untracked(ids))
        })
    }

    /// The groups `id` is in, the nearest first.
    pub(crate) fn groups_untracked(&self, id: Uuid) -> Vec<Uuid> {
        self.read(|content| {
            let reader = CanvasReader::new(content);
            Canvas::holders(content, id)
                .take_while(|holder| reader.is_group(*holder))
                .collect()
        })
    }

    /// What `id` is in, from the outermost down.
    pub(crate) fn holders_untracked(&self, id: Uuid) -> Vec<Uuid> {
        let mut holders: Vec<Uuid> = self.read(|content| Canvas::holders(content, id).collect());
        holders.reverse();
        holders
    }

    /// `ids` without what another of them holds.
    pub(crate) fn outer(&self, ids: &Selection) -> Selection {
        self.read(|content| {
            let holds =
                |id: &Uuid| Canvas::holders(content, *id).any(|holder| ids.contains(&holder));
            ids.iter().copied().filter(|id| !holds(id)).collect()
        })
    }

    /// The topmost unlocked frame at `at`, but for `without` and what is in one of those: it takes
    /// what is drawn or dropped there.
    pub(crate) fn frame_under(&self, at: CanvasPoint, without: &Selection) -> Option<Uuid> {
        self.frames.with_untracked(|frames| {
            let takes = |frame: &&CanvasEntity| {
                !frame.is_hidden()
                    && !frame.is_locked()
                    && entity_bounds(frame).contains(at)
                    && !without.contains(&frame.id)
                    && self.read(|content| {
                        !Canvas::holders(content, frame.id).any(|holder| without.contains(&holder))
                    })
            };
            frames.iter().rev().find(takes).map(|frame| frame.id)
        })
    }

    /// Puts `entity`, not on the canvas yet, into the nearest unlocked holder of `of` that is no
    /// group: what is made of something else is a member of no group.
    pub(crate) fn put_beside(&self, entity: &mut CanvasEntity, of: Uuid) {
        self.read(|content| {
            let reader = CanvasReader::new(content);
            let takes = |holder: &Uuid| {
                let holder = reader.outline(*holder);
                holder.is_some_and(|holder| !holder.is_group() && !holder.is_locked())
            };
            if let Some(holder) = Canvas::holders(content, of).find(takes) {
                reader.put_into(entity, holder);
            }
        });
    }

    pub(crate) fn is_group(&self, id: Uuid) -> bool {
        self.read(|content| CanvasReader::new(content).is_group(id))
    }

    /// What `holder`, or the canvas itself, holds, in the order it is drawn.
    pub(crate) fn held_by(&self, holder: Option<Uuid>) -> Vec<Uuid> {
        let held = self.read(|content| Canvas::held_by(content, holder));
        self.slots.value().catalog.borrow_mut().visited += held.len();
        held
    }

    /// What the canvas itself holds, in the order it is drawn, the draft last.
    pub(crate) fn outermost_untracked(&self) -> Vec<Uuid> {
        let mut held = self.held_by(None);
        held.extend(self.drafted_untracked());
        held
    }

    /// The entities that show a block.
    pub(crate) fn embedding(&self) -> ReadSignal<Vec<Embedding>> {
        self.embedding.read_only()
    }

    pub(crate) fn first_frame(&self) -> Option<CanvasEntity> {
        self.frames.with(|frames| frames.first().cloned())
    }

    pub(crate) fn frames(&self) -> ReadSignal<Vec<CanvasEntity>> {
        self.frames.read_only()
    }

    /// Shows the entities around `view` (`shown`), building none that draws less than `least`: in
    /// more than the view, so that a pan finds the next ones there. The window stays while the
    /// view is in it and `least` the same, so that few of the frames of a pan or a zoom change it.
    pub(crate) fn show(&self, view: Option<WorldRect>, least: f32) {
        let slots = self.slots.value();
        let held = self.window.get_untracked();
        if let (Some(held), Some(view)) = (held, view)
            && slots.window_for.get() == least
            && held.contains_rect(view)
        {
            return;
        }
        slots.window_for.set(least);
        slots.edited.borrow_mut().clear();
        let window = view.map(|view| view.grown(0.5));
        slots.catalog.borrow_mut().look(window);
        self.window.set(window);
    }

    /// The part of the world whose entities are shown.
    pub(crate) fn window(&self) -> ReadSignal<Option<WorldRect>> {
        self.window.read_only()
    }

    /// What to show: what is in the window, and `pinned`.
    fn wanted(&self, pinned: Memo<Vec<Uuid>>, least: Memo<f32>) -> Wanted {
        // The draft, and that the content arrived.
        self.ids.track();
        self.crossed.track();
        let window = self.window.get();
        let slots = self.slots.value();
        let catalog = slots.catalog.borrow();
        let mut inside = catalog.inside();
        self.draft.with_untracked(|draft| {
            if let (Some(draft), Some(window)) = (draft, window)
                && window.touches(drawn_bounds(draft))
            {
                inside.insert(draft.id);
            }
        });
        let mut held: HashSet<Uuid> = pinned.get().into_iter().collect();
        held.extend(self.drafted.get());
        held.extend(slots.edited.borrow().intersection(&inside));
        let mut built = held.clone();
        let least = least.get();
        if least == 0.0 || inside.len() <= MOST_BUILT {
            built.extend(&inside);
        } else {
            // How many there are of each size, in steps from `least` up.
            let least = size_step(least);
            let step = |id: &Uuid| Some(size_step(catalog.listed.get(id)?.side()));
            let mut sizes = BTreeMap::<i32, usize>::new();
            for size in inside.iter().filter_map(step).filter(|size| *size >= least) {
                *sizes.entry(size).or_default() += 1;
            }
            let mut count = 0;
            let fit = sizes.iter().rev().take_while(|(_, of_size)| {
                count += **of_size;
                count <= MOST_BUILT
            });
            if let Some((from, _)) = fit.last() {
                let large = |id: &Uuid| step(id).is_some_and(|size| size >= *from);
                built.extend(inside.iter().copied().filter(large));
            }
        }
        drop(catalog);
        let mut has_nodes = slots.built.borrow_mut();
        let mut all = inside.clone();
        all.extend(built.iter().chain(&*has_nodes));
        // Most of them are read off the whole list faster than each is found in it.
        let count = all.len();
        let order: Vec<Uuid> = match self.ids.with_untracked(Vec::len) < count * 8 {
            true => self.ids.with_untracked(|ids| {
                let listed = ids.iter().filter(|id| all.contains(id));
                listed.copied().collect()
            }),
            false => self.listed_untracked(all),
        };
        if order.len() < count {
            let listed: HashSet<Uuid> = order.iter().copied().collect();
            has_nodes.retain(|id| listed.contains(id));
        }
        Wanted {
            inside,
            built,
            held,
            order,
        }
    }

    /// The entities to show, in the order they are drawn. All are built where there are no more
    /// than `MOST_BUILT`, or `least` is none; of more, those of `least` or more in the world's
    /// units, the largest first. `AT_ONCE` are built or let go of in each frame, `view`'s first.
    /// What a zoom brings into view may be the whole canvas, which would hold a frame up and be
    /// slow to move. The others are drawn by their stand-ins. What a person is making or holding
    /// is built at once. A preview, which is drawn once, builds them all at once, and without
    /// motion, as on e-paper, they are built in one frame when the view rests.
    pub(crate) fn shown(
        &self,
        pinned: Memo<Vec<Uuid>>,
        view: Memo<Option<WorldRect>>,
        least: Memo<f32>,
        preview: bool,
    ) -> ReadSignal<Vec<Piece>> {
        let entities = *self;
        let sweeping = create_timer(move || {
            entities.sweep();
            None
        });
        self.slots.value().sweeping.set(Some(sweeping));
        let shown = create_signal(Vec::new());
        let wanted = store(RefCell::new(Wanted::default()));
        let show = move || {
            let pieces = wanted.with(|wanted| entities.pieces(&wanted.borrow()));
            shown.set(pieces);
        };
        // Whether there is more to do in the next frame.
        let build = move || {
            let slots = entities.slots.value();
            let more = {
                let wanted = wanted.value();
                let (wanted, mut built) = (wanted.borrow(), slots.built.borrow_mut());
                let mut left = match preview || !motion().animates() {
                    true => usize::MAX,
                    false => AT_ONCE,
                };
                let missing = wanted.order.iter().filter(|id| wanted.built.contains(id));
                let missing: Vec<Uuid> =
                    missing.filter(|id| !built.contains(id)).copied().collect();
                let mut more = missing.len() > left;
                if more {
                    let seen = view.get_untracked().map(|view| entities.touching(view));
                    let seen = seen.unwrap_or_default();
                    let (first, later): (Vec<Uuid>, Vec<Uuid>) =
                        missing.into_iter().partition(|id| seen.contains(id));
                    built.extend(first.into_iter().chain(later).take(left));
                    left = 0;
                } else {
                    left -= missing.len();
                    built.extend(missing);
                }
                // In order, so that those let go of follow one another in one run.
                let stale = wanted.order.iter().filter(|id| !wanted.built.contains(id));
                let stale: Vec<Uuid> = stale.filter(|id| built.contains(id)).copied().collect();
                more |= stale.len() > left;
                for id in stale.iter().take(left) {
                    built.remove(id);
                }
                more
            };
            show();
            more
        };
        // Its first turn comes in the frame that starts it, which has the stand-ins to draw.
        let started = StoredCell::new(false);
        let next = create_timer(move || {
            let more = started.replace(false) || build();
            more.then_some(Duration::ZERO)
        });
        create_effect(move || {
            let now = entities.wanted(pinned, least);
            untrack(|| {
                let changed = {
                    let slots = entities.slots.value();
                    let mut built = slots.built.borrow_mut();
                    built.extend(&now.held);
                    built.symmetric_difference(&now.built).count()
                };
                wanted.with(|wanted| wanted.replace(now));
                match preview || changed <= AT_ONCE {
                    true => {
                        next.stop();
                        build();
                    }
                    false => {
                        show();
                        let animates = motion().animates();
                        started.set(animates);
                        next.restart(match animates {
                            true => Duration::ZERO,
                            false => REST,
                        });
                    }
                }
            });
        });
        create_effect_on(move || entities.stood_in.track(), move |_, _| show());
        shown.read_only()
    }

    /// What is `wanted`, each built or in a run of stand-ins between two that are, on its plane.
    fn pieces(&self, wanted: &Wanted) -> Vec<Piece> {
        let slots = self.slots.value();
        let built = slots.built.borrow();
        let draft = self.draft_untracked();
        // One not written yet is on the plane it is to be on, or its nodes would not outlast that.
        // Nothing else may be there.
        let drafted_on = draft.as_ref().and_then(|draft| {
            let holder = draft.holder()?;
            let window = self.window.get_untracked();
            let mut catalog = slots.catalog.borrow_mut();
            self.read(|content| {
                let reader = CanvasReader::new(content);
                let holders = std::iter::once(holder).chain(Canvas::holders(content, holder));
                let frames: Vec<Uuid> = holders.filter(|id| reader.is_frame(*id)).collect();
                for frame in &frames {
                    catalog.plane(Some(*frame), &reader, content, window);
                }
                frames.first().copied()
            })
        });
        let catalog = slots.catalog.borrow();
        let mut laid = Laid::default();
        for id in &wanted.order {
            let listed = catalog.listed.get(id);
            let plane = match listed {
                Some(listed) => listed.plane,
                None => drafted_on.filter(|_| draft.as_ref().is_some_and(|draft| draft.id == *id)),
            };
            if built.contains(id) {
                let on = laid.on(plane, &catalog);
                on.end_run();
                on.pieces.push(Piece::Built(*id));
                continue;
            }
            if !wanted.inside.contains(id) {
                continue;
            }
            if let Some(stand_in) = listed.and_then(|listed| listed.stand_in.as_ref()) {
                let on = laid.on(plane, &catalog);
                // Where a run ends goes by the ids in it, so that one more leaves the others alone.
                if id.as_u128() % RUN as u128 == 0 {
                    on.end_run();
                }
                let (_, run) = on.run.get_or_insert_with(|| (*id, Vec::new()));
                run.push(Rc::clone(stand_in));
            }
        }
        laid.take(None, &catalog)
    }

    fn touching(&self, rect: WorldRect) -> HashSet<Uuid> {
        let slots = self.slots.value();
        let catalog = slots.catalog.borrow();
        let mut touching = catalog.touching(rect);
        self.draft.with_untracked(|draft| {
            if let Some(draft) = draft
                && rect.touches(drawn_bounds(draft))
            {
                touching.insert(draft.id);
            }
        });
        touching
    }

    /// The entities that draw in `rect`, in the order they are drawn.
    pub(crate) fn near_untracked(&self, rect: WorldRect) -> Vec<CanvasEntity> {
        self.each_untracked(self.listed_untracked(self.touching(rect)))
    }

    /// What lies wholly within `frame` of what holds that too, but what is locked, in the order it is
    /// drawn.
    pub(crate) fn lying_in(&self, frame: Uuid) -> Vec<Uuid> {
        let Some(framed) = self.get_untracked(frame) else {
            return Vec::new();
        };
        let area = entity_bounds(&framed);
        let mut within = self.lying_on(frame);
        within.retain(|entity| !entity.is_locked() && area.contains_rect(entity_bounds(entity)));
        within.iter().map(|entity| entity.id).collect()
    }

    /// What touches `frame` of what holds that too, in the order it is drawn.
    pub(crate) fn lying_on(&self, frame: Uuid) -> Vec<CanvasEntity> {
        let Some(framed) = self.get_untracked(frame) else {
            return Vec::new();
        };
        let area = entity_bounds(&framed);
        let beside: Selection = self.read(|content| {
            let drawn = self.touching(area).into_iter();
            // A group draws nothing itself.
            let beside = |id| {
                std::iter::once(id)
                    .chain(Canvas::holders(content, id))
                    .find(|id| Canvas::holder_of(content, *id) == Some(framed.holder()))
            };
            drawn.filter_map(beside).filter(|id| *id != frame).collect()
        });
        let mut beside = self.among_untracked(&beside);
        beside.retain(|entity| !entity.is_hidden());
        beside
    }

    /// What the entities draw, the draft among them (`drawn_bounds`).
    pub(crate) fn extent(&self) -> Option<WorldRect> {
        let drafted = self.draft.with(|draft| draft.as_ref().map(drawn_bounds));
        match (self.extent.get(), drafted) {
            (Some(extent), Some(drafted)) => Some(extent.union(drafted)),
            (extent, drafted) => extent.or(drafted),
        }
    }

    #[cfg(test)]
    pub(crate) fn catalogued(&self) -> usize {
        self.slots.value().catalog.borrow().visited
    }

    fn followed(&self, mut entity: CanvasEntity) -> CanvasEntity {
        if entity.bindings.iter().any(Option::is_some) {
            let holder = entity.holder();
            entity.follow(|id| {
                let target = self.watch(id).held.get()?;
                let origin = self.origin_from(holder, target.holder());
                Some(target.carried(origin))
            });
        }
        entity
    }

    fn signals(&self, id: Uuid) -> EntitySignals {
        let slots = self.slots.value();
        if let Some(slot) = slots.slots.borrow().get(&id) {
            return slot.signals;
        }
        let scope = slots
            .owner
            .child()
            .expect("the canvas outlives its entities");
        let content = slots.content;
        let entities = *self;
        let draft = self.draft;
        let signals = untrack(|| {
            scope.run(|| {
                let object = ObjectId::from_uuid(id);
                let object_held = content.object::<Entity>(object);
                let stands = content.project_on(Touched::Subtree(object), move |content| {
                    let reader = CanvasReader::new(content);
                    Stands {
                        holder: Canvas::holder_of(content, id).flatten(),
                        plane: (reader.is_frame(id)).then(|| reader.alone(id).from_origin()),
                        around: reader.around_unread(id),
                    }
                });
                let within = create_memo(move || entities.watch(stands.get().holder?).holds.get());
                let held = create_memo(move || {
                    let within = within.get().unwrap_or_default();
                    let around = stands.get().around;
                    object_held
                        .with(|entity| entity.as_ref()?.view_in(object, within, around))
                        .or_else(|| {
                            let draft = draft.with(|draft| {
                                let draft = draft.as_ref().filter(|draft| draft.id == id);
                                draft.cloned()
                            })?;
                            let origin = entities.origin(draft.holder());
                            Some(draft.carried(CanvasPoint::new(-origin.x, -origin.y)))
                        })
                });
                let made = move || held.with(|held| Some(held.as_ref()?.holds()));
                // A frame's without asking where it is: a move would have all it holds look whether
                // it changed.
                let holds = create_memo(move || match stands.get().plane {
                    Some(alone) => {
                        let within = within.get().unwrap_or_default();
                        Some(within.holding(alone).from_origin())
                    }
                    None => made(),
                });
                let origin = create_memo(move || made().unwrap_or_default().origin());
                let drawn = create_memo(move || Some(entities.followed(held.get()?)));
                let raster = create_memo(move || {
                    object_held.with(|entity| entity.as_ref().and_then(Entity::raster))
                });
                EntitySignals {
                    stands,
                    held,
                    holds,
                    origin,
                    drawn,
                    raster,
                }
            })
        });
        slots.slots.borrow_mut().insert(
            id,
            Slot {
                signals,
                watchers: 0,
                _scope: scope,
            },
        );
        signals
    }

    fn unwatch(&self, id: Uuid) {
        let Some(slots) = self.slots.try_value() else {
            return;
        };
        if let Some(slot) = slots.slots.borrow_mut().get_mut(&id) {
            slot.watchers = slot.watchers.saturating_sub(1);
        }
        slots.released.borrow_mut().insert(id);
        if let Some(sweeping) = slots.sweeping.get() {
            sweeping.start(Duration::ZERO);
        }
    }

    /// Lets go of the signals nothing watches any more: not at once, as what stopped watching may
    /// be a computation about to run again.
    fn sweep(&self) {
        let Some(slots) = self.slots.try_value() else {
            return;
        };
        let released: Vec<Uuid> = slots.released.borrow_mut().drain().collect();
        let idle: Vec<Slot> = {
            let mut map = slots.slots.borrow_mut();
            released
                .iter()
                .filter_map(|id| match map.get(id)?.watchers {
                    0 => map.remove(id),
                    _ => None,
                })
                .collect()
        };
        drop(idle);
    }
}
