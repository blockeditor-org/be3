use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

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
    frame: Memo<bool>,
    embeds: Memo<bool>,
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
}

#[derive(Clone, Copy)]
pub(crate) struct Entities {
    slots: Stored<Slots>,
    ids: Memo<Vec<Uuid>>,
    order: Memo<HashMap<Uuid, usize>>,
    frames: Signal<Vec<Uuid>>,
    embedding: Signal<Vec<Uuid>>,
    extent: Signal<Option<WorldRect>>,
    /// An entity of this canvas's own, not written yet: a new text box until its first
    /// keystroke. It is listed, drawn and hit like a written one, last, and peers never see it.
    draft: Signal<Option<CanvasEntity>>,
    drafted: Memo<Option<Uuid>>,
}

struct Listed {
    frame: bool,
    embeds: bool,
    /// What it draws (`drawn_bounds`).
    drawn: WorldRect,
    targets: Vec<Uuid>,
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

fn touches(a: WorldRect, b: WorldRect) -> bool {
    a.min.x <= b.max.x && a.max.x >= b.min.x && a.min.y <= b.max.y && a.max.y >= b.min.y
}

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
        Self::covering(rect)
            .filter_map(|at| self.0.get(&at))
            .flatten()
            .copied()
            .collect()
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
    frames: Vec<Uuid>,
    embedding: Vec<Uuid>,
    visited: usize,
}

struct Catalogued {
    removed: Vec<Uuid>,
    frames: Vec<Uuid>,
    embedding: Vec<Uuid>,
    extent: Option<WorldRect>,
}

const LIST: Place = Place {
    object: ObjectId::ROOT,
    field: Canvas::ENTITIES.index(),
};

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
        block: None,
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
        group_id: None,
        locked: false,
        components: Vec::new(),
    })
}

impl Catalog {
    fn refresh(&mut self, content: &CanvasContent, touched: &[Touched]) -> Catalogued {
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
        let mut kinds_changed = everything;
        let mut removed = Vec::new();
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
            }
            let Some(mut entity) = outline(content, *id) else {
                kinds_changed |= was.is_some();
                if was.is_some() {
                    removed.push(*id);
                }
                continue;
            };
            self.visited += 1;
            entity.follow(|target| outline(content, target));
            let listed = Listed {
                frame: entity.is_frame(),
                embeds: entity.shape.embeds_block(),
                drawn: drawn_bounds(&entity),
                targets: entity
                    .bindings
                    .iter()
                    .flatten()
                    .map(|binding| binding.entity)
                    .collect(),
            };
            kinds_changed |=
                was.is_none_or(|was| (was.frame, was.embeds) != (listed.frame, listed.embeds));
            if listed.frame {
                self.framing.insert(*id);
            }
            if listed.embeds {
                self.embedders.insert(*id);
            }
            self.edges.add(listed.drawn);
            self.cells.add(*id, listed.drawn);
            for target in &listed.targets {
                self.bound_by.entry(*target).or_default().insert(*id);
            }
            self.listed.insert(*id, listed);
        }
        let reordered = touched.contains(&Touched::Field(ObjectId::ROOT, LIST.field));
        if kinds_changed || reordered {
            let order = |ids: &HashSet<Uuid>| {
                let mut ids: Vec<(usize, Uuid)> = ids
                    .iter()
                    .filter_map(|id| {
                        let index = content.index_of(
                            ObjectId::ROOT,
                            Canvas::ENTITIES,
                            ObjectId::from_uuid(*id),
                        )?;
                        Some((index, *id))
                    })
                    .collect();
                ids.sort_unstable();
                ids.into_iter().map(|(_, id)| id).collect::<Vec<_>>()
            };
            self.frames = order(&self.framing);
            self.embedding = order(&self.embedders);
        }
        Catalogued {
            removed,
            frames: self.frames.clone(),
            embedding: self.embedding.clone(),
            extent: self.edges.extent(),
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
        let order = create_memo(move || {
            ids.with(|ids| {
                ids.iter()
                    .enumerate()
                    .map(|(index, id)| (*id, index))
                    .collect::<HashMap<_, _>>()
            })
        });
        let slots = store(Slots {
            content,
            owner: owner_scope().expect("the canvas entities are made in a scope"),
            slots: RefCell::new(HashMap::new()),
            released: RefCell::new(HashSet::new()),
            catalog: RefCell::new(Catalog::default()),
        });
        let entities = Self {
            slots,
            ids,
            order,
            frames: create_signal(Vec::new()),
            embedding: create_signal(Vec::new()),
            extent: create_signal(None),
            draft,
            drafted,
        };
        content.on_touched(Touched::Subtree(ObjectId::ROOT), move |content, touched| {
            let Some(slots) = entities.slots.try_value() else {
                return;
            };
            let catalogued = slots.catalog.borrow_mut().refresh(content, touched);
            slots.released.borrow_mut().extend(catalogued.removed);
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
        create_effect_on(move || ids.track(), move |_, _| entities.sweep());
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
        if let Some(was) = self.drafted_untracked()
            && entity.as_ref().is_none_or(|entity| entity.id != was)
        {
            self.slots.value().released.borrow_mut().insert(was);
        }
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
        self.ids.track();
        self.signals(id).stored.get()
    }

    pub(crate) fn raster(&self, id: Uuid) -> Memo<Option<CanvasRaster>> {
        self.ids.track();
        self.signals(id).raster
    }

    pub(crate) fn get_untracked(&self, id: Uuid) -> Option<CanvasEntity> {
        untrack(|| self.get(id))
    }

    pub(crate) fn all(&self) -> Vec<CanvasEntity> {
        self.ids.with(|ids| {
            ids.iter()
                .filter_map(|id| self.signals(*id).stored.get())
                .collect()
        })
    }

    pub(crate) fn all_untracked(&self) -> Vec<CanvasEntity> {
        untrack(|| self.all())
    }

    pub(crate) fn among(&self, selection: &HashSet<Uuid>) -> Vec<CanvasEntity> {
        let mut listed: Vec<(usize, Uuid)> = self.order.with(|order| {
            selection
                .iter()
                .filter_map(|id| Some((*order.get(id)?, *id)))
                .collect()
        });
        listed.sort_unstable();
        listed
            .into_iter()
            .filter_map(|(_, id)| self.signals(id).stored.get())
            .collect()
    }

    pub(crate) fn embedding(&self) -> Vec<Uuid> {
        self.embedding.with(|ids| {
            ids.iter()
                .copied()
                .filter(|id| self.signals(*id).embeds.get())
                .collect()
        })
    }

    pub(crate) fn first_frame(&self) -> Option<CanvasEntity> {
        let first = self.frames.with(|frames| frames.first().copied())?;
        self.signals(first).stored.get()
    }

    pub(crate) fn frames(&self) -> Vec<CanvasEntity> {
        self.frames.with(|ids| {
            ids.iter()
                .map(|id| self.signals(*id))
                .filter(|signals| signals.frame.get())
                .filter_map(|signals| signals.stored.get())
                .collect()
        })
    }

    pub(crate) fn embedding_untracked(&self) -> Vec<Uuid> {
        self.embedding.get_untracked()
    }

    pub(crate) fn near_untracked(&self, rect: WorldRect) -> Vec<Uuid> {
        let mut near = self.slots.value().catalog.borrow().cells.near(rect);
        self.draft.with_untracked(|draft| {
            if let Some(draft) = draft
                && touches(drawn_bounds(draft), rect)
            {
                near.insert(draft.id);
            }
        });
        let mut listed: Vec<(usize, Uuid)> = self.order.with_untracked(|order| {
            near.into_iter()
                .filter_map(|id| Some((*order.get(&id)?, id)))
                .collect()
        });
        listed.sort_unstable();
        listed.into_iter().map(|(_, id)| id).collect()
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
                let frame = create_memo(move || {
                    held.with(|entity| entity.as_ref().is_some_and(CanvasEntity::is_frame))
                });
                let embeds = create_memo(move || {
                    held.with(|entity| {
                        entity.as_ref().is_some_and(|entity| {
                            entity.block.is_some() && entity.shape.embeds_block()
                        })
                    })
                });
                let raster = create_memo(move || {
                    object_held.with(|entity| entity.as_ref().and_then(Entity::raster))
                });
                EntitySignals {
                    held,
                    stored,
                    frame,
                    embeds,
                    raster,
                }
            })
        });
        if !slots.catalog.borrow().listed.contains_key(&id) {
            slots.released.borrow_mut().insert(id);
        }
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
        self.release(&slots, &[id]);
    }

    fn sweep(&self) {
        let Some(slots) = self.slots.try_value() else {
            return;
        };
        let released: Vec<Uuid> = slots.released.borrow_mut().drain().collect();
        self.release(&slots, &released);
    }

    fn release(&self, slots: &Slots, ids: &[Uuid]) {
        let drafted = self.drafted_untracked();
        let released: Vec<Slot> = {
            let catalog = slots.catalog.borrow();
            let mut map = slots.slots.borrow_mut();
            let idle: Vec<Uuid> = ids
                .iter()
                .filter(|id| !catalog.listed.contains_key(id) && Some(**id) != drafted)
                .filter(|id| map.get(id).is_some_and(|slot| slot.watchers == 0))
                .copied()
                .collect();
            idle.iter().filter_map(|id| map.remove(id)).collect()
        };
        drop(released);
    }
}
