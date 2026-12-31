use std::cell::RefCell;

use super::*;

/// Reads the entities of a content where they show: through what holds them, whose place it works
/// out once.
pub struct CanvasReader<'a> {
    content: &'a CanvasContent,
    holders: RefCell<HashMap<Uuid, CanvasWithin>>,
}

impl<'a> CanvasReader<'a> {
    pub fn new(content: &'a CanvasContent) -> Self {
        Self {
            content,
            holders: RefCell::default(),
        }
    }

    /// The entity `id`, its ends where they were left (`CanvasEntity::follow`).
    /// None for a group that holds nothing (`Canvas::ids`).
    pub fn entity(&self, id: Uuid) -> Option<CanvasEntity> {
        let mut entity = self.unboxed(id)?;
        if entity.is_group() {
            if Canvas::with_held(self.content, id).is_empty() {
                return None;
            }
            entity.area = self.around_held(&entity, self.edges_in(id));
        }
        Some(entity)
    }

    /// The entity `id`, without the box of a group, which is around all that holds.
    pub(super) fn unboxed(&self, id: Uuid) -> Option<CanvasEntity> {
        let object = ObjectId::from_uuid(id);
        let within = self.within(Canvas::holder_of(self.content, id)?);
        let held = self.content.read_alone::<Entity>(object)?;
        held.view_in(object, within, self.around_unread(id))
    }

    /// The entity `id` as it shows.
    pub fn shown(&self, id: Uuid) -> Option<CanvasEntity> {
        let mut entity = self.entity(id)?;
        entity.follow(|id| self.outline(id));
        Some(entity)
    }

    /// What tells where the entity `id` is and how it looks from afar: without the words, the
    /// components and whatever else only its nodes show, and without the box of a group, for
    /// asking of every entity.
    pub fn outline(&self, id: Uuid) -> Option<CanvasEntity> {
        let object = ObjectId::from_uuid(id);
        let within = self.within(Canvas::holder_of(self.content, id)?);
        let fields = self.content.fields_of(object);
        let Some(shape) = fields.field(Entity::SHAPE) else {
            let held = self.content.read_alone::<Entity>(object)?;
            return held.view_in(object, within, self.around_unread(id));
        };
        let entity = CanvasEntity {
            position: fields.field(Entity::POSITION).0,
            rotation: fields.field(Entity::ROTATION).0,
            within,
            area: fields.field(Entity::AREA),
            path: (fields.field(Entity::PATH).iter())
                .map(|point| point.view(point.id))
                .collect(),
            stroke: PenStep::samples(&fields.field(Entity::STROKE)),
            stretch: fields.field(Entity::STRETCH),
            bindings: [
                fields.field(Entity::START_BINDING),
                fields.field(Entity::END_BINDING),
            ],
            block: fields.field(Entity::BLOCK).map(|block| block.0),
            text: match shape {
                CanvasShape::Path => fields.field(Entity::TEXT),
                _ => RichText::default(),
            },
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
                ..CanvasStyle::default()
            },
            hidden: fields.field(Entity::HIDDEN),
            locked: fields.field(Entity::LOCKED),
            misread: self.content.tree().misread(object),
            ..CanvasEntity::blank(id, shape)
        };
        Some(entity.settled())
    }

    /// What the entity `id` is called by, its shape, words and block, and whether it is hidden, for
    /// asking of every entity.
    pub fn named(&self, id: Uuid) -> Option<CanvasEntity> {
        let object = ObjectId::from_uuid(id);
        let fields = self.content.fields_of(object);
        let Some(shape) = fields.field(Entity::SHAPE) else {
            return self.outline(id);
        };
        Some(CanvasEntity {
            block: fields.field(Entity::BLOCK).map(|block| block.0),
            text: fields.field(Entity::TEXT),
            placeholder: fields.field(Entity::PLACEHOLDER),
            style: CanvasStyle {
                start_arrowhead: fields.field(Entity::START_ARROWHEAD),
                end_arrowhead: fields.field(Entity::END_ARROWHEAD),
                ..CanvasStyle::default()
            },
            within: self.within(Canvas::holder_of(self.content, id)?),
            hidden: fields.field(Entity::HIDDEN),
            misread: self.content.tree().misread(object),
            ..CanvasEntity::blank(id, shape)
        })
    }

    pub fn is_group(&self, id: Uuid) -> bool {
        Canvas::is_group(self.content, id)
    }

    pub fn is_frame(&self, id: Uuid) -> bool {
        let shape = (self.content.fields_of(ObjectId::from_uuid(id))).field(Entity::SHAPE);
        shape == Some(CanvasShape::Frame)
    }

    /// Puts `entity`, not on the canvas yet, into `holder`, where it shows.
    pub fn put_into(&self, entity: &mut CanvasEntity, holder: Uuid) {
        entity.put_within(self.within(Some(holder)));
    }

    /// Has `entity`, not on the canvas yet, be where what is to hold it has come to since, or on the
    /// canvas itself where that was removed.
    pub fn follow_holder(&self, entity: &mut CanvasEntity) {
        let Some(holder) = entity.holder() else {
            return;
        };
        match Canvas::holder_of(self.content, holder) {
            Some(_) => entity.within = self.within(Some(holder)),
            None => entity.let_out(),
        }
    }

    /// Where the place of `holder` is on the canvas.
    pub fn origin(&self, holder: Uuid) -> CanvasPoint {
        self.within(Some(holder)).origin()
    }

    /// What `holder`, or the canvas itself, makes of what it holds.
    pub(super) fn within(&self, holder: Option<Uuid>) -> CanvasWithin {
        let Some(holder) = holder else {
            return CanvasWithin::default();
        };
        if let Some(within) = self.holders.borrow().get(&holder) {
            return *within;
        }
        let around = Canvas::holder_of(self.content, holder).map(|around| self.within(around));
        let within = around.map_or_else(CanvasWithin::default, |around| {
            around.holding(self.alone(holder))
        });
        self.holders.borrow_mut().insert(holder, within);
        within
    }

    /// What `holder` makes of what it holds whatever it is in, by its place alone: its box may be
    /// around that.
    pub fn alone(&self, holder: Uuid) -> CanvasWithin {
        let object = ObjectId::from_uuid(holder);
        let fields = self.content.fields_of(object);
        let holder = CanvasEntity {
            position: fields.field(Entity::POSITION).0,
            rotation: fields.field(Entity::ROTATION).0,
            hidden: fields.field(Entity::HIDDEN),
            locked: fields.field(Entity::LOCKED),
            misread: self.content.tree().misread(object),
            ..CanvasEntity::blank(holder, CanvasShape::Group)
        };
        holder.settled().holds()
    }

    /// The box around the points of the entity `id` and what it holds, if it is of a kind this
    /// build does not know and says no box of its own.
    pub fn around_unread(&self, id: Uuid) -> Option<CanvasArea> {
        let object = ObjectId::from_uuid(id);
        let fields = self.content.fields_of(object);
        let unread =
            fields.field(Entity::SHAPE).is_none() && self.content.tree().misread(object).is_some();
        if !unread || fields.field(Entity::AREA) != CanvasArea::default() {
            return None;
        }
        let within = self.within(Canvas::holder_of(self.content, id)?);
        let held = self.content.read_alone::<Entity>(object)?;
        let entity = held.view_in(object, within, None)?;
        let mut edges = self.edges_in(id);
        if entity.area != CanvasArea::default() {
            edges.extend(entity.edges());
        }
        Some(self.around_held(&entity, edges))
    }

    /// The box around `edges` of the canvas in the space of `holder`.
    fn around_held(&self, holder: &CanvasEntity, edges: Vec<CanvasPoint>) -> CanvasArea {
        let space = holder.space();
        CanvasArea::around(edges.into_iter().map(|at| space.inside(at)))
    }

    /// The edges of what the entity `id` holds.
    fn edges_in(&self, id: Uuid) -> Vec<CanvasPoint> {
        let held = Canvas::held_by(self.content, Some(id)).into_iter();
        held.flat_map(|id| match self.is_group(id) {
            true => self.edges_in(id),
            false => self.edges_of(id),
        })
        .collect()
    }

    fn edges_of(&self, id: Uuid) -> Vec<CanvasPoint> {
        let Some(mut entity) = self.outline(id) else {
            return Vec::new();
        };
        entity.follow(|id| self.outline(id));
        entity.edges()
    }

    /// The changes that put `ids` behind `anchor` into `holder`, or onto the canvas itself, where
    /// they show, or none if that nests them too deep. `within` is what the holder makes of them.
    pub(super) fn moved(
        &self,
        ids: &[Uuid],
        holder: Option<Uuid>,
        mut anchor: Anchor,
        within: CanvasWithin,
    ) -> Vec<Change> {
        let mut changes = Vec::new();
        for id in ids {
            let Some(mut entity) = self.outline(*id) else {
                continue;
            };
            let object = ObjectId::from_uuid(*id);
            let mut change = Canvas::move_to(holder, anchor, object);
            if entity.holder() != holder {
                entity.put_within(within);
                change = change
                    .placing(Entity::POSITION, &entity.position)
                    .placing(Entity::ROTATION, &entity.rotation);
            }
            changes.push(change);
            anchor = Anchor::After(object);
        }
        changes
    }

    /// `InfiniteCanvasOperation::Group`.
    pub(super) fn grouped(&self, id: Uuid, ids: &[Uuid]) -> Edit {
        let top = ids.last().copied();
        let Some((top, holder)) =
            top.and_then(|top| Some((top, Canvas::holder_of(self.content, top)?)))
        else {
            return Edit::default();
        };
        let edges = ids.iter().flat_map(|id| match self.is_group(*id) {
            true => self.edges_in(*id),
            false => self.edges_of(*id),
        });
        let middle = CanvasArea::around(edges).center();
        let transform = CanvasTransform::new(middle, CanvasPoint::default(), 0.0);
        let mut group = CanvasEntity::new(CanvasShape::Group, transform).with_id(id);
        group.put_within(self.within(holder));
        let above = Anchor::After(ObjectId::from_uuid(top));
        let made = Canvas::insert_in(holder, above, id, &Entity::of(&group));
        let mut changes = vec![made];
        changes.extend(self.moved(ids, Some(id), Anchor::End, group.holds()));
        changes.extend(Canvas::emptied(self.content, ids, holder.as_slice()));
        Edit(changes)
    }
}
