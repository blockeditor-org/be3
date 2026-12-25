use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use be_lib_stable_hash::{HashMap, HashSet};
use be_sdk_beui::ContentProjection;
use be_sdk_beui::be_block_content::be_block_model::Place;
use be_sdk_beui::be_block_content::{ObjectId, Touched};
use be_sdk_beui::beui::reactive::*;
use be_type_infinite_canvas::{
    Canvas, CanvasEntity, CanvasPoint, CanvasRaster, CanvasShape, CanvasStyle, CanvasTransform,
    Entity,
};
use uuid::Uuid;

use super::paint::drawn_bounds;
use super::stand_in::StandIn;
use crate::geometry::{WorldRect, entity_bounds};
use be_type_infinite_canvas::CanvasContent;

/// The ids a caller holds, such as those selected.
type Selection = std::collections::HashSet<Uuid>;

#[derive(Clone, Copy)]
pub(crate) struct EntitySignals {
    held: Memo<Option<CanvasEntity>>,
    stored: Memo<Option<CanvasEntity>>,
    raster: Memo<Option<CanvasRaster>>,
}

impl EntitySignals {
    pub(crate) fn stored(&self) -> Memo<Option<CanvasEntity>> {
        self.stored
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
    /// The size step from which the window's entities were last wanted built.
    built_from: Cell<i32>,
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
    ids: Memo<Vec<Uuid>>,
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

/// What the canvas draws, in order.
#[derive(Clone)]
pub(crate) enum Piece {
    Built(Uuid),
    /// The entities from this one on that have no nodes.
    StandIns(Uuid, Vec<Rc<StandIn>>),
}

impl Piece {
    pub(crate) fn key(&self) -> (bool, Uuid) {
        match self {
            Self::Built(id) => (true, *id),
            Self::StandIns(first, _) => (false, *first),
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
    frame: bool,
    /// The longer of its sides, if it shows a block.
    embeds: Option<f32>,
    /// What it draws (`drawn_bounds`).
    drawn: WorldRect,
    targets: Vec<Uuid>,
    group: Option<Uuid>,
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

/// How much further what is built already goes past a limit before it is let go of.
pub(crate) const HELD: f32 = 0.75;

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

#[derive(Default)]
struct Catalog {
    listed: HashMap<Uuid, Listed>,
    cells: Cells,
    bound_by: HashMap<Uuid, HashSet<Uuid>>,
    edges: Edges,
    framing: HashSet<Uuid>,
    embedders: HashSet<Uuid>,
    groups: HashMap<Uuid, Selection>,
    frames: Vec<CanvasEntity>,
    embedding: Vec<Embedding>,
    visited: usize,
}

struct Catalogued {
    frames: Vec<CanvasEntity>,
    embedding: Vec<Embedding>,
    extent: Option<WorldRect>,
    /// Whether an entity came into the window or left it, or some changed their order.
    crossed: bool,
    changed: HashSet<Uuid>,
    reordered: bool,
}

impl Listed {
    /// The longer side of what it draws.
    fn side(&self) -> f32 {
        let size = self.drawn.size();
        size.x.max(size.y)
    }
}

fn is_in(listed: Option<&Listed>, window: Option<WorldRect>) -> bool {
    listed
        .zip(window)
        .is_some_and(|(listed, window)| window.touches(listed.drawn))
}

const LIST: Place = Place {
    object: ObjectId::ROOT,
    field: Canvas::ENTITIES.index(),
};

/// The entity `id` as the content holds it, its ends where they were left (`CanvasEntity::follow`).
fn entity_in(content: &CanvasContent, id: Uuid) -> Option<CanvasEntity> {
    let object = ObjectId::from_uuid(id);
    content.read::<Entity>(object)?.view(object)
}

fn index_in(content: &CanvasContent, id: Uuid) -> Option<usize> {
    content.index_of(ObjectId::ROOT, Canvas::ENTITIES, ObjectId::from_uuid(id))
}

/// `ids` in the order the canvas lists them, without those it does not.
fn in_order(content: &CanvasContent, ids: impl IntoIterator<Item = Uuid>) -> Vec<Uuid> {
    let mut listed: Vec<(usize, Uuid)> = ids
        .into_iter()
        .filter_map(|id| Some((index_in(content, id)?, id)))
        .collect();
    listed.sort_unstable();
    listed.into_iter().map(|(_, id)| id).collect()
}

/// What the catalog and a stand-in are made of: the entity without what only its nodes show.
fn outline(content: &CanvasContent, id: Uuid) -> Option<CanvasEntity> {
    let object = ObjectId::from_uuid(id);
    if content.tree().object(object)?.parent() != Some(LIST) {
        return None;
    }
    let fields = content.fields_of(object);
    let transform = CanvasTransform::new(
        fields.field(Entity::CENTER),
        fields.field(Entity::SIZE),
        fields.field(Entity::ROTATION),
    );
    let shape = fields.field(Entity::SHAPE)?;
    Some(CanvasEntity {
        id,
        transform,
        shape,
        points: fields.field(Entity::POINTS).into_vec(),
        points_frame: fields.field(Entity::POINTS_FRAME),
        bindings: [
            fields.field(Entity::START_BINDING),
            fields.field(Entity::END_BINDING),
        ],
        block: fields.field(Entity::BLOCK).map(|block| block.0),
        scale: 1.0,
        pressures: Vec::new(),
        text: match shape {
            CanvasShape::Path => fields.field(Entity::TEXT),
            _ => Default::default(),
        },
        placeholder: String::new(),
        text_style: Default::default(),
        style: CanvasStyle {
            stroke_color: fields.field(Entity::STROKE_COLOR),
            stroke_width: fields.field(Entity::STROKE_WIDTH),
            fill: fields.field(Entity::FILL),
            fill_color: fields.field(Entity::FILL_COLOR),
            opacity: fields.field(Entity::OPACITY),
            corner_radius: fields.field(Entity::CORNER_RADIUS),
            look: fields.field(Entity::LOOK),
            roughness: fields.field(Entity::ROUGHNESS),
            text_size: fields.field(Entity::TEXT_SIZE),
            start_arrowhead: fields.field(Entity::START_ARROWHEAD),
            end_arrowhead: fields.field(Entity::END_ARROWHEAD),
            ..Default::default()
        },
        hidden: fields.field(Entity::HIDDEN),
        group_id: fields.field(Entity::GROUP_ID),
        locked: false,
        components: Vec::new(),
    })
}

impl Catalog {
    /// Follows what changed in the content, whose `window` is shown.
    fn refresh(
        &mut self,
        content: &CanvasContent,
        touched: &[Touched],
        window: Option<WorldRect>,
    ) -> Catalogued {
        let everything = touched.contains(&Touched::Everything);
        let mut changed: HashSet<Uuid> = match everything {
            true => content
                .ids(ObjectId::ROOT, Canvas::ENTITIES)
                .into_iter()
                .map(ObjectId::as_uuid)
                .chain(self.listed.keys().copied())
                .collect(),
            false => touched
                .iter()
                .filter_map(|touched| match touched {
                    Touched::Subtree(id) if *id != ObjectId::ROOT => Some(id.as_uuid()),
                    _ => None,
                })
                .collect(),
        };
        let followers: Vec<Uuid> = changed
            .iter()
            .filter_map(|id| self.bound_by.get(id))
            .flatten()
            .copied()
            .collect();
        changed.extend(followers);
        let reordered = touched.contains(&Touched::Field(ObjectId::ROOT, LIST.field));
        let reordered = everything || reordered;
        let mut kinds_changed = reordered;
        let mut crossed = reordered;
        let shown = |listed: Option<&Listed>| is_in(listed, window);
        for id in &changed {
            let was = self.listed.remove(id);
            self.framing.remove(id);
            self.embedders.remove(id);
            if let Some(was) = &was {
                self.edges.remove(was.drawn);
                self.cells.remove(*id, was.drawn);
                for target in &was.targets {
                    if let Some(followers) = self.bound_by.get_mut(target) {
                        followers.remove(id);
                        if followers.is_empty() {
                            self.bound_by.remove(target);
                        }
                    }
                }
                if let Some(group) = was.group
                    && let Some(members) = self.groups.get_mut(&group)
                {
                    members.remove(id);
                    if members.is_empty() {
                        self.groups.remove(&group);
                    }
                }
            }
            let Some(mut entity) = outline(content, *id) else {
                kinds_changed |= was.is_some();
                crossed |= shown(was.as_ref());
                continue;
            };
            self.visited += 1;
            entity.follow(|target| outline(content, target));
            let listed = Listed {
                frame: entity.is_frame(),
                embeds: (entity.block.is_some() && entity.shape.embeds_block())
                    .then(|| entity.transform.size.x.max(entity.transform.size.y)),
                drawn: drawn_bounds(&entity),
                targets: entity
                    .bindings
                    .iter()
                    .flatten()
                    .map(|binding| binding.entity)
                    .collect(),
                group: entity.group_id,
                stand_in: StandIn::of(&entity).map(Rc::new),
            };
            crossed |= shown(was.as_ref()) != shown(Some(&listed))
                || was.as_ref().is_some_and(|was| {
                    shown(Some(was)) && size_step(was.side()) != size_step(listed.side())
                });
            kinds_changed |= listed.frame
                || was.is_none_or(|was| (was.frame, was.embeds) != (listed.frame, listed.embeds));
            if listed.frame {
                self.framing.insert(*id);
            }
            if listed.embeds.is_some() {
                self.embedders.insert(*id);
            }
            self.edges.add(listed.drawn);
            self.cells.add(*id, listed.drawn);
            if let Some(group) = listed.group {
                self.groups.entry(group).or_default().insert(*id);
            }
            for target in &listed.targets {
                self.bound_by.entry(*target).or_default().insert(*id);
            }
            self.listed.insert(*id, listed);
        }
        if kinds_changed {
            self.frames = in_order(content, self.framing.iter().copied())
                .into_iter()
                .filter_map(|id| entity_in(content, id))
                .collect();
            self.embedding = in_order(content, self.embedders.iter().copied())
                .into_iter()
                .filter_map(|id| {
                    let side = self.listed.get(&id)?.embeds?;
                    Some(Embedding { id, side })
                })
                .collect();
        }
        Catalogued {
            frames: self.frames.clone(),
            embedding: self.embedding.clone(),
            extent: self.edges.extent(),
            crossed,
            changed,
            reordered,
        }
    }
}

impl Entities {
    pub(crate) fn new(content: ContentProjection<CanvasContent>) -> Self {
        let objects = content.ids(ObjectId::ROOT, Canvas::ENTITIES);
        let draft: Signal<Option<CanvasEntity>> = create_signal(None);
        let drafted = create_memo(move || draft.with(|draft| draft.as_ref().map(|draft| draft.id)));
        let ids = create_memo(move || {
            let mut ids = objects.with(|ids| ids.iter().map(|id| id.as_uuid()).collect::<Vec<_>>());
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
            built_from: Cell::new(i32::MAX),
            edited: RefCell::default(),
            sweeping: Cell::default(),
            followed: RefCell::new(Vec::new()),
        });
        let entities = Self {
            slots,
            ids,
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
            let window = entities.window.get_untracked();
            let catalogued = slots.catalog.borrow_mut().refresh(content, touched, window);
            let shows_stand_in = {
                let (catalog, built) = (slots.catalog.borrow(), slots.built.borrow());
                let mut changed = catalogued.changed.iter();
                changed.any(|id| !built.contains(id) && is_in(catalog.listed.get(id), window))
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
            for (ids, edits) in &*slots.followed.borrow() {
                if catalogued.reordered
                    || ids
                        .with_untracked(|ids| catalogued.changed.iter().any(|id| ids.contains(id)))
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
        });
        entities
    }

    pub(crate) fn ids(&self) -> Memo<Vec<Uuid>> {
        self.ids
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
        self.watch(id).stored.get()
    }

    /// The entity `id` as it is now, read from the content.
    pub(crate) fn get_untracked(&self, id: Uuid) -> Option<CanvasEntity> {
        let mut entity = self.held_untracked(id)?;
        if entity.bindings.iter().any(Option::is_some) {
            entity.follow(|target| self.held_untracked(target));
        }
        Some(entity)
    }

    fn held_untracked(&self, id: Uuid) -> Option<CanvasEntity> {
        self.read(|content| entity_in(content, id))
            .or_else(|| self.draft_untracked().filter(|draft| draft.id == id))
    }

    fn read<T>(&self, read: impl FnOnce(&CanvasContent) -> T) -> T {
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
        self.ids.with_untracked(|ids| {
            ids.iter()
                .filter_map(|id| self.get_untracked(*id))
                .collect()
        })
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
        let mut listed = self.read(|content| in_order(content, written));
        if holds_draft {
            listed.extend(drafted);
        }
        listed
    }

    pub(crate) fn among_untracked(&self, ids: &Selection) -> Vec<CanvasEntity> {
        self.listed_untracked(ids.iter().copied())
            .into_iter()
            .filter_map(|id| self.get_untracked(id))
            .collect()
    }

    /// The entities of `ids` as they change, in the order the canvas draws them: read again only
    /// for an edit of one of them, or of the order.
    pub(crate) fn among(&self, ids: Signal<Selection>) -> Memo<Rc<Vec<CanvasEntity>>> {
        let entities = *self;
        let edits = create_signal(0);
        self.slots.value().followed.borrow_mut().push((ids, edits));
        create_memo(move || {
            edits.track();
            entities.draft.track();
            Rc::new(ids.with(|ids| entities.among_untracked(ids)))
        })
    }

    /// Where the canvas lists `id`, the draft last.
    pub(crate) fn index_untracked(&self, id: Uuid) -> Option<usize> {
        match self.drafted_untracked() == Some(id) {
            true => self.ids.with_untracked(Vec::len).checked_sub(1),
            false => self.read(|content| index_in(content, id)),
        }
    }

    /// The group `id` is in.
    pub(crate) fn group_untracked(&self, id: Uuid) -> Option<Uuid> {
        self.slots.value().catalog.borrow().listed.get(&id)?.group
    }

    /// The entities in `group`.
    pub(crate) fn grouped_untracked(&self, group: Uuid) -> Selection {
        let slots = self.slots.value();
        let catalog = slots.catalog.borrow();
        catalog.groups.get(&group).cloned().unwrap_or_default()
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
        self.window.set(view.map(|view| view.grown(0.5)));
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
        let inside = match self.window.get() {
            Some(window) => self.touching(window),
            None => HashSet::default(),
        };
        let slots = self.slots.value();
        let catalog = slots.catalog.borrow();
        let mut held: HashSet<Uuid> = pinned.get().into_iter().collect();
        held.extend(self.drafted.get());
        held.extend(slots.edited.borrow().intersection(&inside));
        // How many there are of each size, in steps from `least` up.
        let least = least.get();
        let all = least == 0.0;
        let least = size_step(least);
        let mut sizes = BTreeMap::<i32, usize>::new();
        let size_of = |id: &Uuid| Some(size_step(catalog.listed.get(id)?.side()).max(least - 1));
        for size in inside.iter().filter_map(size_of) {
            *sizes.entry(size).or_default() += 1;
        }
        // Those built already stay for a few more, rather than come and go with one of them.
        let before = slots.built_from.get();
        let mut count = 0;
        let built_from = sizes
            .range(least..)
            .rev()
            .take_while(|(size, of_size)| {
                count += **of_size;
                let most = match **size >= before {
                    true => MOST_BUILT as f32 / HELD,
                    false => MOST_BUILT as f32,
                };
                all || count as f32 <= most
            })
            .last()
            .map_or(i32::MAX, |(size, _)| *size);
        slots.built_from.set(built_from);
        let mut built = held.clone();
        let large = |id: &Uuid| size_of(id).is_some_and(|size| size >= built_from);
        built.extend(inside.iter().copied().filter(large));
        drop(catalog);
        let mut has_nodes = slots.built.borrow_mut();
        // Small ones that have nodes keep them while there is room, so that a zoom out over a
        // board of few, and back in, builds nothing again.
        let small = has_nodes
            .intersection(&inside)
            .filter(|id| !built.contains(id));
        let small: Vec<Uuid> = small.copied().collect();
        if built.len() + small.len() <= MOST_BUILT {
            built.extend(small);
        }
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

    /// The entities to show, in the order they are drawn. Those of `least` or more in the
    /// world's units are built, `AT_ONCE` more in each frame, `view`'s first, and those wanted no
    /// more let go of as slowly; of more than `MOST_BUILT`, the largest, unless `least` is none.
    /// Smaller ones stay built while there is room.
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

    /// What is `wanted`, each built or in a run of stand-ins between two that are.
    fn pieces(&self, wanted: &Wanted) -> Vec<Piece> {
        let slots = self.slots.value();
        let built = slots.built.borrow();
        let catalog = slots.catalog.borrow();
        let mut pieces = Vec::new();
        let mut run: Option<(Uuid, Vec<Rc<StandIn>>)> = None;
        let end = |run: &mut Option<(Uuid, Vec<Rc<StandIn>>)>, pieces: &mut Vec<Piece>| {
            let ended = run.take().map(|(first, run)| Piece::StandIns(first, run));
            pieces.extend(ended);
        };
        for id in &wanted.order {
            if built.contains(id) {
                end(&mut run, &mut pieces);
                pieces.push(Piece::Built(*id));
                continue;
            }
            if !wanted.inside.contains(id) {
                continue;
            }
            // Where a run ends goes by the ids in it, so that one more leaves the others alone.
            if id.as_u128() % RUN as u128 == 0 {
                end(&mut run, &mut pieces);
            }
            let listed = catalog.listed.get(id);
            if let Some(stand_in) = listed.and_then(|listed| listed.stand_in.as_ref()) {
                let (_, run) = run.get_or_insert_with(|| (*id, Vec::new()));
                run.push(Rc::clone(stand_in));
            }
        }
        end(&mut run, &mut pieces);
        pieces
    }

    fn touching(&self, rect: WorldRect) -> HashSet<Uuid> {
        let slots = self.slots.value();
        let catalog = slots.catalog.borrow();
        let touches = |listed: &Listed| rect.touches(listed.drawn);
        let mut touching = match catalog.cells.near(rect) {
            Some(mut near) => {
                near.retain(|id| catalog.listed.get(id).is_some_and(touches));
                near
            }
            None => {
                let listed = catalog.listed.iter().filter(|(_, listed)| touches(listed));
                listed.map(|(id, _)| *id).collect()
            }
        };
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
        self.listed_untracked(self.touching(rect))
            .into_iter()
            .filter_map(|id| self.get_untracked(id))
            .collect()
    }

    /// Whether the canvas holds anything to show: a frame or another entity.
    pub(crate) fn shows_anything(&self) -> bool {
        self.first_frame().is_some() || self.extent().is_some()
    }

    pub(crate) fn region(&self) -> WorldRect {
        crate::geometry::embedded_region(
            self.first_frame().as_ref().map(entity_bounds),
            self.extent(),
        )
    }

    /// What the entities draw, the draft among them (`drawn_bounds`).
    fn extent(&self) -> Option<WorldRect> {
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

    fn followed(
        &self,
        mut entity: CanvasEntity,
        target: fn(EntitySignals) -> Memo<Option<CanvasEntity>>,
    ) -> CanvasEntity {
        if entity.bindings.iter().any(Option::is_some) {
            entity.follow(|id| target(self.watch(id)).get());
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
                let held = create_memo(move || {
                    object_held
                        .with(|entity| entity.as_ref()?.view(object))
                        .or_else(|| {
                            draft.with(|draft| draft.clone().filter(|draft| draft.id == id))
                        })
                });
                let stored = create_memo(move || {
                    Some(entities.followed(held.get()?, |signals| signals.held))
                });
                let raster = create_memo(move || {
                    object_held.with(|entity| entity.as_ref().and_then(Entity::raster))
                });
                EntitySignals {
                    held,
                    stored,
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
