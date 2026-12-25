use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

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
use crate::geometry::{WorldRect, entity_bounds};
use be_type_infinite_canvas::CanvasContent;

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
    /// Sets of entities read as they change (`Entities::among`), each with a count of the edits
    /// that touched one of its entities.
    followed: RefCell<Vec<(Signal<HashSet<Uuid>>, Signal<u64>)>>,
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
}

/// An entity that shows a block.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Embedding {
    pub(crate) id: Uuid,
    /// The longer of its sides, in the world's units.
    pub(crate) side: f32,
}

struct Listed {
    frame: bool,
    /// The longer of its sides, if it shows a block.
    embeds: Option<f32>,
    /// What it draws (`drawn_bounds`).
    drawn: WorldRect,
    targets: Vec<Uuid>,
    group: Option<Uuid>,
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

/// How many entities a frame builds at most.
const AT_ONCE: usize = 100;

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

    fn near(&self, rect: WorldRect) -> HashSet<Uuid> {
        let across = (rect.max.x - rect.min.x) / CELL + 1.0;
        let down = (rect.max.y - rect.min.y) / CELL + 1.0;
        // Far out there are more cells to look in than hold anything.
        match across * down > self.0.len() as f32 {
            true => self.0.values().flatten().copied().collect(),
            false => Self::covering(rect)
                .filter_map(|at| self.0.get(&at))
                .flatten()
                .copied()
                .collect(),
        }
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
    groups: HashMap<Uuid, HashSet<Uuid>>,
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

fn outline(content: &CanvasContent, id: Uuid) -> Option<CanvasEntity> {
    let object = ObjectId::from_uuid(id);
    if content.tree().object(object)?.parent() != Some(LIST) {
        return None;
    }
    let transform = CanvasTransform::new(
        content.field(object, Entity::CENTER),
        content.field(object, Entity::SIZE),
        content.field(object, Entity::ROTATION),
    );
    let shape = content.field(object, Entity::SHAPE)?;
    let points = match shape {
        CanvasShape::Freehand => Vec::new(),
        _ => content.field(object, Entity::POINTS).into_vec(),
    };
    Some(CanvasEntity {
        id,
        transform,
        shape,
        points,
        points_frame: content.field(object, Entity::POINTS_FRAME),
        bindings: [
            content.field(object, Entity::START_BINDING),
            content.field(object, Entity::END_BINDING),
        ],
        block: content.field(object, Entity::BLOCK).map(|block| block.0),
        scale: 1.0,
        pressures: Vec::new(),
        text: match shape {
            CanvasShape::Path => content.field(object, Entity::TEXT),
            _ => Default::default(),
        },
        placeholder: String::new(),
        text_style: Default::default(),
        style: CanvasStyle {
            stroke_width: content.field(object, Entity::STROKE_WIDTH),
            look: content.field(object, Entity::LOOK),
            roughness: content.field(object, Entity::ROUGHNESS),
            text_size: content.field(object, Entity::TEXT_SIZE),
            start_arrowhead: content.field(object, Entity::START_ARROWHEAD),
            end_arrowhead: content.field(object, Entity::END_ARROWHEAD),
            ..Default::default()
        },
        hidden: false,
        group_id: content.field(object, Entity::GROUP_ID),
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
        let shown = |listed: Option<&Listed>| {
            listed
                .zip(window)
                .is_some_and(|(listed, window)| window.touches(listed.drawn))
        };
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
            };
            crossed |= shown(was.as_ref()) != shown(Some(&listed));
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
            slots: RefCell::new(HashMap::new()),
            released: RefCell::new(HashSet::new()),
            catalog: RefCell::new(Catalog::default()),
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
        };
        content.on_touched(Touched::Subtree(ObjectId::ROOT), move |content, touched| {
            let Some(slots) = entities.slots.try_value() else {
                return;
            };
            let window = entities.window.get_untracked();
            let catalogued = slots.catalog.borrow_mut().refresh(content, touched, window);
            if catalogued.crossed {
                entities.crossed.update(|crossed| *crossed += 1);
            }
            for (ids, edits) in &*slots.followed.borrow() {
                if catalogued.reordered
                    || ids.with_untracked(|ids| !ids.is_disjoint(&catalogued.changed))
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
        create_effect_on(
            move || {
                content.track();
                draft.track();
                entities.window.track();
            },
            move |_, _| entities.sweep(),
        );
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

    pub(crate) fn among_untracked(&self, ids: &HashSet<Uuid>) -> Vec<CanvasEntity> {
        self.listed_untracked(ids.iter().copied())
            .into_iter()
            .filter_map(|id| self.get_untracked(id))
            .collect()
    }

    /// The entities of `ids` as they change, in the order the canvas draws them: read again only
    /// for an edit of one of them, or of the order.
    pub(crate) fn among(&self, ids: Signal<HashSet<Uuid>>) -> Memo<Rc<Vec<CanvasEntity>>> {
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
    pub(crate) fn grouped_untracked(&self, group: Uuid) -> HashSet<Uuid> {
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

    /// Shows the entities in `window` (`shown`).
    pub(crate) fn show(&self, window: Option<WorldRect>) {
        self.window.set(window);
    }

    /// The part of the world whose entities are shown.
    pub(crate) fn window(&self) -> ReadSignal<Option<WorldRect>> {
        self.window.read_only()
    }

    /// The entities to show: those in the window, and `pinned`.
    fn wanted(&self, pinned: Memo<Vec<Uuid>>) -> HashSet<Uuid> {
        // The draft, and that the content arrived.
        self.ids.track();
        self.crossed.track();
        let mut wanted = match self.window.get() {
            Some(window) => self.touching(window),
            None => HashSet::new(),
        };
        wanted.extend(pinned.get());
        wanted
    }

    /// The entities to build, in the order they are drawn: those `wanted`, `AT_ONCE` more in each
    /// frame, `view`'s first, and those wanted no more let go of as slowly. What a zoom brings
    /// into view may be the whole canvas, which would hold a frame up. A preview, which is drawn
    /// once, builds them all at once.
    pub(crate) fn shown(
        &self,
        pinned: Memo<Vec<Uuid>>,
        view: Memo<Option<WorldRect>>,
        preview: bool,
    ) -> ReadSignal<Vec<Uuid>> {
        let entities = *self;
        let shown = create_signal(Vec::new());
        let built = store(RefCell::new(HashSet::<Uuid>::new()));
        let wanted = store(RefCell::new(HashSet::<Uuid>::new()));
        // Whether there is more to do in the next frame.
        let build = move || {
            let (built, wanted) = (built.value(), wanted.value());
            let (mut built, wanted) = (built.borrow_mut(), wanted.borrow());
            let mut left = match preview {
                true => usize::MAX,
                false => AT_ONCE,
            };
            let missing: HashSet<Uuid> = wanted.difference(&built).copied().collect();
            let mut more = missing.len() > left;
            if more {
                let seen = view.get_untracked().map(|view| entities.touching(view));
                let seen = seen.unwrap_or_default();
                let (first, later): (Vec<Uuid>, Vec<Uuid>) = entities
                    .listed_untracked(missing)
                    .into_iter()
                    .partition(|id| seen.contains(id));
                built.extend(first.into_iter().chain(later).take(left));
                left = 0;
            } else {
                left -= missing.len();
                built.extend(missing);
            }
            let stale: Vec<Uuid> = built.difference(&wanted).copied().collect();
            more |= stale.len() > left;
            for id in stale.iter().take(left) {
                built.remove(id);
            }
            shown.set(entities.listed_untracked(built.iter().copied()));
            more
        };
        let next = create_timer(move || build().then_some(Duration::ZERO));
        create_effect(move || {
            let now = entities.wanted(pinned);
            untrack(|| {
                let changed = built.with(|built| built.borrow().symmetric_difference(&now).count());
                wanted.with(|wanted| wanted.replace(now));
                match preview || changed <= AT_ONCE {
                    true => {
                        next.stop();
                        build();
                    }
                    // The timer's turn comes in this frame, which would build twice as many.
                    false => next.start(Duration::ZERO),
                }
            });
        });
        shown.read_only()
    }

    fn touching(&self, rect: WorldRect) -> HashSet<Uuid> {
        let slots = self.slots.value();
        let catalog = slots.catalog.borrow();
        let mut touching = catalog.cells.near(rect);
        touching.retain(|id| {
            catalog
                .listed
                .get(id)
                .is_some_and(|listed| rect.touches(listed.drawn))
        });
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
