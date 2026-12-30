use std::collections::{BTreeMap, BTreeSet};

use be_wasm_schema::Schema;
use uuid::Uuid;

use crate::items::ItemsState;
use crate::rebase::Spot;
use crate::references::{names, names_only};
use crate::schema::AcceptsEntry;
use crate::{
    Anchor, Change, Encoded, Fields, Items, KeptField, Kind, Malformed, Misread, Object, ObjectId,
    Objects, Place, Sequence, Shape, Touched, Value, stored,
};
use be_lib_sequence::State;
use be_lib_sequence::marks::{Rich, RichState};

/// Where each sequence's elements are, for a replica that joins (`Document::session_state`).
#[derive(Default, Schema)]
#[schema(unfrozen)]
struct Session {
    texts: BTreeMap<Place, State>,
    lists: BTreeMap<Place, ItemsState>,
    riches: BTreeMap<Place, RichState>,
    series: BTreeMap<Place, State>,
}

/// What `Tree::session_state`'s bytes are.
pub(crate) fn session_schema() -> String {
    be_wasm_schema::Descriptor::of::<Session>().to_string()
}

#[derive(Clone, Debug, Default)]
pub struct Tree {
    objects: Objects,
    /// Every object that holds what this build does not read (`Object::misread`), and some that no
    /// longer do or are gone.
    unread: BTreeSet<ObjectId>,
}

impl PartialEq for Tree {
    fn eq(&self, other: &Self) -> bool {
        self.objects == other.objects
    }
}

impl Eq for Tree {}

impl Tree {
    pub(crate) fn from_objects(objects: impl IntoIterator<Item = (ObjectId, Object)>) -> Self {
        let mut tree = Self::default();
        tree.hold(objects);
        tree
    }

    /// Holds each of `objects`, in place of the one of its id.
    fn hold(&mut self, objects: impl IntoIterator<Item = (ObjectId, Object)>) {
        for (id, object) in objects {
            self.objects.insert(id, object);
            self.note(id);
        }
    }

    /// Notes `id` if this build does not read all it holds, after what it keeps may have changed.
    fn note(&mut self, id: ObjectId) {
        if self.misread(id).is_some() {
            self.unread.insert(id);
        }
    }

    /// Why this build does not read all some object holds, if there is one: newer when any is.
    pub(crate) fn any_misread(&self) -> Option<Misread> {
        self.unread.iter().filter_map(|id| self.misread(*id)).max()
    }

    pub fn objects(&self) -> &Objects {
        &self.objects
    }

    pub(crate) fn session_state(&self) -> Vec<u8> {
        let mut session = Session::default();
        for (place, value) in self.places() {
            match value {
                Value::Text(sequence) if !sequence.is_fresh() => {
                    session.texts.insert(place, sequence.state());
                }
                Value::List(items) if !items.is_fresh() => {
                    session.lists.insert(place, items.state());
                }
                Value::Rich(rich) if !rich.is_fresh() => {
                    session.riches.insert(place, rich.state());
                }
                Value::Series(sequence) if !sequence.is_fresh() => {
                    session.series.insert(place, sequence.state());
                }
                _ => {}
            }
        }
        if session.texts.is_empty()
            && session.lists.is_empty()
            && session.riches.is_empty()
            && session.series.is_empty()
        {
            return Vec::new();
        }
        be_wasm_schema::encode(&session).expect(stored::ENCODES)
    }

    pub(crate) fn adopt_session_state(&mut self, bytes: &[u8]) -> Result<(), Malformed> {
        let Session {
            texts,
            lists,
            riches,
            series,
        } = match bytes.is_empty() {
            true => Session::default(),
            false => be_wasm_schema::decode(bytes).map_err(|_| Malformed)?,
        };
        let mut adopted = Vec::new();
        for (place, state) in texts {
            let Some(Value::Text(held)) = self.value(place.object, place.field) else {
                return Err(Malformed);
            };
            let sequence = Sequence::from_state(state, &held.visible()).map_err(|_| Malformed)?;
            adopted.push((place, Value::Text(Box::new(sequence))));
        }
        for (place, state) in lists {
            let Some(Value::List(held)) = self.value(place.object, place.field) else {
                return Err(Malformed);
            };
            let items = Items::from_state(state, &held.ids()).map_err(|_| Malformed)?;
            adopted.push((place, Value::List(Box::new(items))));
        }
        for (place, state) in riches {
            let Some(Value::Rich(held)) = self.value(place.object, place.field) else {
                return Err(Malformed);
            };
            let rich = Rich::from_state(state, &held.text.visible()).map_err(|_| Malformed)?;
            if !stored::sound_rich(&rich) {
                return Err(Malformed);
            }
            adopted.push((place, Value::Rich(Box::new(rich))));
        }
        for (place, state) in series {
            let Some(Value::Series(held)) = self.value(place.object, place.field) else {
                return Err(Malformed);
            };
            let sequence = Sequence::from_state(state, &held.visible()).map_err(|_| Malformed)?;
            adopted.push((place, Value::Series(Box::new(sequence))));
        }
        self.refresh_sequences();
        for (place, value) in adopted {
            self.set_value(place.object, place.field, value);
        }
        Ok(())
    }

    fn places(&self) -> impl Iterator<Item = (Place, &Value)> {
        self.objects.iter().flat_map(|(id, object)| {
            object
                .fields
                .iter()
                .enumerate()
                .filter_map(move |(index, value)| {
                    u16::try_from(index)
                        .ok()
                        .map(|field| (Place { object: *id, field }, value))
                })
        })
    }

    pub(crate) fn refresh_sequences(&mut self) {
        for object in self.objects.values_mut() {
            refresh(&mut object.fields);
        }
    }

    pub(crate) fn list_ids(&self, place: Place) -> Vec<ObjectId> {
        self.list(place).map(Items::ids).unwrap_or_default()
    }

    pub fn contains(&self, id: ObjectId) -> bool {
        self.objects.contains_key(&id)
    }

    pub fn object(&self, id: ObjectId) -> Option<&Object> {
        self.objects.get(&id)
    }

    /// Why this build does not read all `id` holds, if it does not (`Object::misread`).
    pub fn misread(&self, id: ObjectId) -> Option<Misread> {
        self.object(id).and_then(Object::misread)
    }

    /// Whether `id` takes no change (`Object::is_locked`).
    pub fn is_locked(&self, id: ObjectId) -> bool {
        self.object(id).is_some_and(Object::is_locked)
    }

    pub fn fields(&self, id: ObjectId) -> Option<&Fields> {
        self.objects.get(&id).map(|object| &object.fields)
    }

    /// Whether `change`, of what is not locked, may be made: what it puts in could be
    /// saved (`stored::sound_change`), and nothing ends up nested too deep. Every replica
    /// applies the same changes to the same tree, so each decides alike.
    fn permits(&self, root: fn() -> Kind, change: &Change) -> bool {
        let shape = || {
            let Change::Series { object, field, .. } = change else {
                return None;
            };
            let mut kind = self.kind_of(root, *object)?;
            let field = usize::from(*field);
            (field < kind.properties.len()).then(|| kind.properties.swap_remove(field).shape)
        };
        if !stored::sound_change(change, shape) {
            return false;
        }
        match change {
            Change::Reshape {
                object,
                field,
                bounds,
                ..
            } => {
                matches!(self.value(*object, *field), Some(Value::Grid(held)) if held.takes(*bounds))
            }
            Change::Insert { place, objects, .. } => {
                self.listed(root, *place).is_some_and(|kind| {
                    stored::sound_objects(kind, objects, self.depth(place.object) + 1)
                })
            }
            Change::Set {
                object,
                field,
                list,
                ..
            }
            | Change::SetIf {
                object,
                field,
                list,
                ..
            } => {
                let parent = || self.object(*object).and_then(Object::parent);
                match self.is_placed(root, *object, *field) {
                    true => list.is_some() && parent() == *list,
                    false => list.is_none(),
                }
            }
            Change::Move {
                object,
                place,
                placed,
                ..
            } => {
                self.same_kind(root, *object, *place)
                    && self.places_at(root, *object, *place, placed)
                    && self.nests_at(*object, *place)
            }
            Change::Remove { object, held } | Change::RemoveIf { object, held, .. } => self
                .nested(root, *object)
                .iter()
                .all(|inside| held.contains(inside)),
            _ => true,
        }
    }

    /// Whether what `change` changes is locked: the object, or the entry of a map (`locks_entry`).
    pub(crate) fn locks(&self, root: fn() -> Kind, change: &Change) -> bool {
        let locked = |id: &ObjectId| self.objects.get(id).is_some_and(Object::is_locked);
        let parent_locked = |id: &ObjectId| {
            self.objects
                .get(id)
                .and_then(|held| held.parent)
                .is_some_and(|parent| locked(&parent.object))
        };
        match change {
            Change::Set { object, .. }
            | Change::SetIf { object, .. }
            | Change::Add { object, .. }
            | Change::Paint { object, .. }
            | Change::Stamp { object, .. }
            | Change::Text { object, .. }
            | Change::Mark { object, .. }
            | Change::Unmark { object, .. }
            | Change::Reshape { object, .. }
            | Change::Series { object, .. } => locked(object),
            Change::Put {
                object, field, key, ..
            }
            | Change::PutIf {
                object, field, key, ..
            } => locked(object) || self.locks_entry(root, *object, *field, key),
            Change::Insert { place, .. } | Change::MoveRange { place, .. } => locked(&place.object),
            Change::Remove { object, .. } | Change::RemoveIf { object, .. } => {
                parent_locked(object)
            }
            Change::Move {
                object,
                place,
                placed,
                ..
            } => {
                parent_locked(object)
                    || locked(&place.object)
                    || (!placed.is_empty() && locked(object))
            }
        }
    }

    /// Whether a map holds an entry for `key` that only a newer build reads: writing over it would
    /// lose what that made. A damaged one is lost already.
    fn locks_entry(&self, root: fn() -> Kind, object: ObjectId, field: u16, key: &[u8]) -> bool {
        let Some(Value::Map(entries)) = self.value(object, field) else {
            return false;
        };
        entries.get(key).is_some_and(|held| {
            let accepts = self.map_accepts(root, object, field);
            accepts.is_some_and(|accepts| accepts(key, held) == Err(Misread::Newer))
        })
    }

    /// Why this build does not read what of `object`, which holds a reference to `block`, holds it,
    /// if it does not (`Document::unread_naming`).
    pub(crate) fn unread_naming(
        &self,
        root: fn() -> Kind,
        object: ObjectId,
        block: Uuid,
    ) -> Option<Misread> {
        let held = self.object(object)?;
        if held.is_locked() {
            return Some(Misread::Newer);
        }
        let kept = held.kept.fields.values();
        let kept = kept
            .filter(|field| names(&field.bytes, block))
            .filter_map(|field| field.misread);
        let entries = self.unread_entries(root, object, block);
        kept.chain(entries.map(|(.., misread)| misread)).max()
    }

    /// The changes that drop what is damaged of `object` and names `block` and no other
    /// (`Document::drop_naming`).
    pub(crate) fn drop_naming(
        &self,
        root: fn() -> Kind,
        object: ObjectId,
        block: Uuid,
        out: &mut Vec<Change>,
    ) {
        for (field, key, value, misread) in self.unread_entries(root, object, block) {
            if misread == Misread::Damaged && names_only(key, block) && names_only(value, block) {
                out.push(Change::PutIf {
                    object,
                    field,
                    key: key.clone(),
                    expected: Some(value.clone()),
                    value: None,
                });
            }
        }
        let Some(held) = self.object(object) else {
            return;
        };
        let naming = |(id, field): (&u32, &KeptField)| {
            let goes = field.misread == Some(Misread::Damaged)
                && names(&field.bytes, block)
                && names_only(&field.bytes, block);
            goes.then_some(*id)
        };
        for id in held.kept.fields.iter().filter_map(naming) {
            let kind = self.kind_of(root, object);
            let index = kind.and_then(|kind| kind.properties.iter().position(|own| own.id == id));
            let Some(field) = index.and_then(|index| u16::try_from(index).ok()) else {
                continue;
            };
            // The blank it reads as.
            let blank = match self.value(object, field) {
                Some(Value::Register(held)) => held.clone(),
                _ => Encoded::default(),
            };
            out.push(Change::SetIf {
                object,
                field,
                list: None,
                expected: blank.clone(),
                value: blank,
            });
        }
    }

    /// The entries of the maps of `object` that name `block` and this build does not read: the
    /// map's field, the key, the value, and why.
    fn unread_entries(
        &self,
        root: fn() -> Kind,
        object: ObjectId,
        block: Uuid,
    ) -> impl Iterator<Item = (u16, &Encoded, &Encoded, Misread)> {
        let fields = self.object(object).map(|held| held.fields.iter().zip(0..));
        fields
            .into_iter()
            .flatten()
            .flat_map(move |(value, field)| {
                let entries = match value {
                    Value::Map(entries) => Some(entries),
                    _ => None,
                };
                let naming = move |(key, value): &(&Encoded, &Encoded)| {
                    names(key, block) || names(value, block)
                };
                let naming = entries.into_iter().flatten().filter(naming);
                naming.filter_map(move |(key, value)| {
                    let accepts = self.map_accepts(root, object, field)?;
                    let misread = accepts(key, value).err()?;
                    Some((field, key, value, misread))
                })
            })
    }

    /// What says whether the types of the map in `field` of `object` read an entry.
    fn map_accepts(
        &self,
        root: fn() -> Kind,
        object: ObjectId,
        field: u16,
    ) -> Option<AcceptsEntry> {
        let kind = self.kind_of(root, object)?;
        match kind.properties.get(usize::from(field))?.shape {
            Shape::Map { accepts } => Some(accepts),
            _ => None,
        }
    }

    fn same_kind(&self, root: fn() -> Kind, object: ObjectId, place: Place) -> bool {
        let Some(from) = self.objects.get(&object).and_then(|held| held.parent) else {
            return false;
        };
        if from == place {
            return true;
        }
        let kind = |place| self.listed_kind(root, place);
        kind(from).is_some_and(|from| kind(place) == Some(from))
    }

    /// Whether a move of `object` to `place` tells what it has to of its `Placed` fields.
    fn places_at(
        &self,
        root: fn() -> Kind,
        object: ObjectId,
        place: Place,
        placed: &BTreeMap<u16, Encoded>,
    ) -> bool {
        if self.object(object).and_then(Object::parent) == Some(place) {
            return placed.is_empty();
        }
        self.listed(root, place)
            .is_some_and(|kind| kind().placed().iter().eq(placed.keys()))
    }

    fn is_placed(&self, root: fn() -> Kind, object: ObjectId, field: u16) -> bool {
        let kind = self.kind_of(root, object);
        kind.is_some_and(|kind| kind.placed().contains(&field))
    }

    /// The values of the `Placed` fields of `object`, one of the list at `place`.
    pub(crate) fn placed(
        &self,
        root: fn() -> Kind,
        place: Place,
        object: ObjectId,
    ) -> BTreeMap<u16, Encoded> {
        let fields = self.listed(root, place).map(|kind| kind().placed());
        let value = |field| match self.value(object, field) {
            Some(Value::Register(held)) => Some((field, held.clone())),
            _ => None,
        };
        fields.into_iter().flatten().filter_map(value).collect()
    }

    /// The objects of its own kind `object` holds, and those they hold.
    pub(crate) fn nested(&self, root: fn() -> Kind, object: ObjectId) -> BTreeSet<ObjectId> {
        let holds = |held: &Object| {
            let mut fields = held.fields.iter();
            fields.any(|value| matches!(value, Value::List(items) if !items.is_empty()))
        };
        // Only one that holds something is asked what kind it is.
        if !self.object(object).is_some_and(holds) {
            return BTreeSet::new();
        }
        let kind = self.kind_of(root, object);
        nested(&self.objects, kind, object)
    }

    /// What `Document::removal` answers.
    pub(crate) fn removal(
        &self,
        root: fn() -> Kind,
        object: ObjectId,
        leaving: &[ObjectId],
    ) -> Change {
        let mut held = self.nested(root, object);
        for left in leaving.iter().filter(|left| **left != object) {
            if held.remove(left) {
                let along = self.nested(root, *left);
                held.retain(|id| !along.contains(id));
            }
        }
        Change::Remove { object, held }
    }

    fn listed_kind(&self, root: fn() -> Kind, place: Place) -> Option<&'static str> {
        self.listed(root, place).map(|child| child().name)
    }

    /// The kind of the objects the list at `place` holds.
    fn listed(&self, root: fn() -> Kind, place: Place) -> Option<fn() -> Kind> {
        let kind = self.kind_of(root, place.object)?;
        match kind.properties.get(usize::from(place.field))?.shape {
            Shape::List(child) => Some(child),
            _ => None,
        }
    }

    /// How many objects `object` is inside.
    pub(crate) fn depth(&self, object: ObjectId) -> usize {
        std::iter::successors(self.parent(object), |id| self.parent(*id)).count()
    }

    fn parent(&self, object: ObjectId) -> Option<ObjectId> {
        Some(self.objects.get(&object)?.parent?.object)
    }

    /// The nearest object of the kind `name` that `object` is, or is in.
    pub(crate) fn within(
        &self,
        root: fn() -> Kind,
        object: ObjectId,
        name: &str,
    ) -> Option<ObjectId> {
        std::iter::successors(Some(object), |id| self.parent(*id)).find(|id| {
            self.kind_of(root, *id)
                .is_some_and(|kind| kind.name == name)
        })
    }

    /// Whether `object` and all it holds can be saved in the list at `place`.
    fn nests_at(&self, object: ObjectId, place: Place) -> bool {
        self.parent(object) == Some(place.object)
            || self.nests(object, self.depth(place.object) + 1)
    }

    /// Whether `object` and all it holds, nothing if it isn't there yet, can be saved `depth` below
    /// the root.
    pub(crate) fn nests(&self, object: ObjectId, depth: usize) -> bool {
        let mut pending = vec![(object, depth)];
        while let Some((id, depth)) = pending.pop() {
            if depth > stored::DEEPEST_OBJECTS {
                return false;
            }
            let Some(held) = self.objects.get(&id) else {
                continue;
            };
            if !stored::kept_fits(&held.kept, depth) {
                return false;
            }
            for value in held.fields.iter() {
                if let Value::List(items) = value {
                    pending.extend(items.iter().map(|child| (*child, depth + 1)));
                }
            }
        }
        true
    }

    /// Puts every object nested deeper than a document may be further up, until none is:
    /// objects nest so deep only through one of their own kind, and the nearest above it that is
    /// one makes way for it, so it lands right behind that. Returns how many it moved.
    pub(crate) fn lift(&mut self, root: fn() -> Kind) -> usize {
        let mut moved = 0;
        while !self.nests(ObjectId::ROOT, 0)
            && let Some((object, behind)) = self.too_deep(root)
        {
            let places =
                [object, behind].map(|id| self.objects.get(&id).and_then(|object| object.parent));
            let [Some(from), Some(to)] = places else {
                break;
            };
            let mut left = self.list_ids(from);
            left.retain(|id| *id != object);
            self.set_list(from, left);
            let mut items = self.list_ids(to);
            let at = items.iter().position(|id| *id == behind);
            items.insert(at.map_or(items.len(), |at| at + 1), object);
            self.set_list(to, items);
            if let Some(held) = self.objects.get_mut(&object) {
                held.parent = Some(to);
            }
            moved += 1;
        }
        moved
    }

    /// Drops what is kept of each list that holds items after all, as saving would.
    pub(crate) fn drop_filled(&mut self, root: fn() -> Kind) {
        let unread: Vec<ObjectId> = self.unread.iter().copied().collect();
        for id in unread {
            let Some(kind) = self.kind_of(root, id) else {
                continue;
            };
            if let Some(held) = self.objects.get_mut(&id) {
                for (value, property) in held.fields.iter().zip(&kind.properties) {
                    if matches!(value, Value::List(items) if !items.is_empty()) {
                        held.kept.fields.remove(&property.id);
                    }
                }
            }
        }
    }

    /// Of the first path of objects that nests too deep, the lowest two of one kind, the lower
    /// first.
    fn too_deep(&self, root: fn() -> Kind) -> Option<(ObjectId, ObjectId)> {
        struct Step {
            id: ObjectId,
            kind: fn() -> Kind,
            depth: usize,
        }
        let mut path: Vec<(ObjectId, &'static str)> = Vec::new();
        let mut pending = vec![Step {
            id: ObjectId::ROOT,
            kind: root,
            depth: 0,
        }];
        while let Some(Step { id, kind, depth }) = pending.pop() {
            let Some(object) = self.objects.get(&id) else {
                continue;
            };
            let kind = kind();
            path.truncate(depth);
            path.push((id, kind.name));
            if depth > stored::DEEPEST_OBJECTS || !stored::kept_fits(&object.kept, depth) {
                // The root is in no list to be put behind it.
                let pair = (1..path.len()).rev().find_map(|low| {
                    (1..low)
                        .rev()
                        .find(|high| path[*high].1 == path[low].1)
                        .map(|high| (path[low].0, path[high].0))
                });
                if pair.is_some() {
                    return pair;
                }
            }
            for (value, property) in object.fields.iter().zip(&kind.properties).rev() {
                if let (Value::List(items), Shape::List(child)) = (value, &property.shape) {
                    let steps = items.ids().into_iter().rev();
                    pending.extend(steps.map(|id| Step {
                        id,
                        kind: *child,
                        depth: depth + 1,
                    }));
                }
            }
        }
        None
    }

    /// Whether the list at `place` is marked `#[model(merge_appends)]`.
    pub(crate) fn merges_appends(&self, root: fn() -> Kind, place: Place) -> bool {
        self.kind_of(root, place.object)
            .and_then(|kind| {
                kind.properties
                    .get(usize::from(place.field))
                    .map(|property| property.merge_appends)
            })
            .unwrap_or(false)
    }

    pub(crate) fn kind_of(&self, root: fn() -> Kind, object: ObjectId) -> Option<Kind> {
        let mut fields = Vec::new();
        let mut cursor = object;
        while cursor != ObjectId::ROOT {
            let parent = self.objects.get(&cursor)?.parent?;
            fields.push(parent.field);
            cursor = parent.object;
        }
        let mut kind = root();
        for field in fields.into_iter().rev() {
            let Shape::List(child) = kind.properties.get(usize::from(field))?.shape else {
                return None;
            };
            kind = child();
        }
        Some(kind)
    }

    pub(crate) fn apply(&mut self, root: fn() -> Kind, change: &Change) -> bool {
        !self.locks(root, change) && self.apply_to_locked(root, change)
    }

    /// `apply`, whatever is locked: for a tree made to show what another holds.
    pub(crate) fn apply_to_locked(&mut self, root: fn() -> Kind, change: &Change) -> bool {
        if !self.permits(root, change) {
            return false;
        }
        let made = self.make(change);
        if !self.write_over(root, change, made) && !made {
            return false;
        }
        // What loading would not read is held at once as loading holds it, so a replica that
        // made the change and one that loaded it since lock the same objects.
        match change {
            Change::Set { object, field, .. } | Change::SetIf { object, field, .. } => {
                if let Some(kind) = self.kind_of(root, *object)
                    && let Some(held) = self.objects.get_mut(object)
                {
                    stored::keep_unread(held, usize::from(*field), &kind);
                    self.note(*object);
                }
            }
            Change::Insert { place, objects, .. } => {
                if let (Some(kind), Some((top, _))) = (self.listed(root, *place), objects.first()) {
                    self.keep_unread_under(*top, kind);
                }
            }
            Change::Move { object, placed, .. } if !placed.is_empty() => {
                if let Some(kind) = self.kind_of(root, *object)
                    && let Some(held) = self.objects.get_mut(object)
                {
                    for index in placed.keys().map(|field| usize::from(*field)) {
                        if let Some(property) = kind.properties.get(index) {
                            held.kept.fields.remove(&property.id);
                        }
                        stored::keep_unread(held, index, &kind);
                    }
                    self.note(*object);
                }
            }
            _ => {}
        }
        true
    }

    /// Drops what is kept of the field `change` writes in, if that is damaged, and says whether it
    /// did. One `made` nothing of does so when it sets the field to what it reads as: for one that
    /// is no register, to nothing.
    fn write_over(&mut self, root: fn() -> Kind, change: &Change, made: bool) -> bool {
        let Some(place) = change.written() else {
            return false;
        };
        let Some(id) = self.damaged(root, place) else {
            return false;
        };
        let sets = || match (change, self.value(place.object, place.field)) {
            (Change::Set { value, .. }, Some(Value::Register(held))) => held == value,
            (Change::Set { value, .. }, Some(_)) => value.is_empty(),
            (
                Change::SetIf {
                    expected, value, ..
                },
                Some(Value::Register(held)),
            ) => held == value && expected == value,
            (
                Change::SetIf {
                    expected, value, ..
                },
                Some(_),
            ) => value.is_empty() && expected.is_empty(),
            _ => false,
        };
        (made || sets())
            && self
                .objects
                .get_mut(&place.object)
                .is_some_and(|held| held.kept.fields.remove(&id).is_some())
    }

    /// The id of the field at `place` if what is kept of it is damaged.
    pub(crate) fn damaged(&self, root: fn() -> Kind, place: Place) -> Option<u32> {
        let kept = &self.object(place.object)?.kept.fields;
        let damaged = |field: &KeptField| field.misread == Some(Misread::Damaged);
        // Only one that holds any is asked what kind it is.
        kept.values().any(damaged).then_some(())?;
        let kind = self.kind_of(root, place.object)?;
        let id = kind.properties.get(usize::from(place.field))?.id;
        kept.get(&id).is_some_and(damaged).then_some(id)
    }

    /// Keeps unread in each object what `other` does in the same one, and nothing else.
    pub(crate) fn keep_as(&mut self, other: &Self) {
        for (id, wanted) in other.objects.iter() {
            if self
                .object(*id)
                .is_some_and(|held| held.kept != wanted.kept)
                && let Some(held) = self.objects.get_mut(id)
            {
                held.kept = wanted.kept.clone();
                self.note(*id);
            }
        }
    }

    /// Holds what loading would not read of `top`, a `kind`, and all it holds as loading does.
    fn keep_unread_under(&mut self, top: ObjectId, kind: fn() -> Kind) {
        let mut pending = vec![(vec![top], kind)];
        while let Some((ids, kind)) = pending.pop() {
            let kind = kind();
            for id in ids {
                let Some(object) = self.objects.get_mut(&id) else {
                    continue;
                };
                for index in 0..object.fields.len() {
                    stored::keep_unread(object, index, &kind);
                }
                if object.misread().is_some() {
                    self.unread.insert(id);
                }
                for (value, property) in object.fields.iter().zip(&kind.properties) {
                    if let (Value::List(items), Shape::List(child)) = (value, &property.shape)
                        && !items.is_empty()
                    {
                        pending.push((items.ids(), *child));
                    }
                }
            }
        }
    }

    /// Makes `change`, which is permitted.
    fn make(&mut self, change: &Change) -> bool {
        match change {
            Change::Set {
                object,
                field,
                value,
                ..
            } => match self.value(*object, *field) {
                Some(Value::Register(held)) if held != value => {
                    self.set_value(*object, *field, Value::Register(value.clone()))
                }
                _ => false,
            },
            Change::SetIf {
                object,
                field,
                expected,
                value,
                ..
            } => match self.value(*object, *field) {
                Some(Value::Register(held)) if held == expected && held != value => {
                    self.set_value(*object, *field, Value::Register(value.clone()))
                }
                _ => false,
            },
            Change::Add { object, field, by } => match self.value(*object, *field) {
                Some(Value::Count(held)) if *by != 0 => {
                    let count = Value::Count(held.saturating_add(*by));
                    self.set_value(*object, *field, count)
                }
                _ => false,
            },
            Change::Put {
                object,
                field,
                key,
                value,
            } => self.put(*object, *field, key, None, value.as_ref()),
            Change::PutIf {
                object,
                field,
                key,
                expected,
                value,
            } => self.put(
                *object,
                *field,
                key,
                Some(expected.as_ref()),
                value.as_ref(),
            ),
            Change::Paint {
                object,
                field,
                cells,
            } => match self.value_mut(*object, *field) {
                Some(Value::Grid(held)) => held.paint(cells),
                _ => false,
            },
            Change::Reshape {
                object,
                field,
                expected,
                bounds,
                cells,
            } => match self.value_mut(*object, *field) {
                Some(Value::Grid(held))
                    if expected.is_none_or(|expected| expected == held.bounds()) =>
                {
                    let reshaped = held.reshape(*bounds);
                    held.paint(cells) || reshaped
                }
                _ => false,
            },
            Change::Insert {
                place,
                anchor,
                client,
                objects,
            } => self.insert(*place, *anchor, *client, objects),
            Change::Stamp {
                object,
                field,
                key,
                stamped,
            } => match self.value_mut(*object, *field) {
                Some(Value::Latest(entries)) => crate::latest::stamp(entries, key, stamped),
                _ => false,
            },
            Change::Text { object, field, op } => match self.value_mut(*object, *field) {
                Some(Value::Text(sequence)) => sequence.apply(op).is_some(),
                Some(Value::Rich(rich)) => rich.apply(op).is_some(),
                _ => false,
            },
            Change::Mark {
                object,
                field,
                mark,
            } => match self.value_mut(*object, *field) {
                Some(Value::Rich(rich)) => rich.mark(mark.clone()),
                _ => false,
            },
            Change::Unmark { object, field, id } => match self.value_mut(*object, *field) {
                Some(Value::Rich(rich)) => rich.unmark(*id).is_some(),
                _ => false,
            },
            Change::Series { object, field, op } => match self.value_mut(*object, *field) {
                Some(Value::Series(sequence)) => sequence.apply(op).is_some(),
                _ => false,
            },
            Change::Remove { object, .. } => self.remove(*object),
            Change::RemoveIf {
                object, expected, ..
            } => self.holds(*object, expected) && self.remove(*object),
            Change::Move {
                object,
                place,
                anchor,
                client,
                placed,
            } => {
                let mut made = self.relocate(*object, *place, *anchor, *client);
                let there = self.object(*object).and_then(Object::parent) == Some(*place);
                for (field, value) in placed.iter().filter(|_| there) {
                    if matches!(self.value(*object, *field), Some(Value::Register(held)) if held != value)
                    {
                        made |= self.set_value(*object, *field, Value::Register(value.clone()));
                    }
                }
                made
            }
            Change::MoveRange {
                place,
                objects,
                anchor,
            } => self.list_mut(*place).is_some_and(|items| {
                let after = items.resolve(*anchor);
                items.shift_range(objects, after)
            }),
        }
    }

    pub(crate) fn inverse(&self, root: fn() -> Kind, change: &Change) -> Option<(Change, Change)> {
        if self.locks(root, change) || !self.permits(root, change) {
            return None;
        }
        match change {
            Change::Set {
                object,
                field,
                list,
                value,
            } => {
                let Some(Value::Register(held)) = self.value(*object, *field) else {
                    return None;
                };
                (held != value).then(|| conditional(*object, *field, *list, held, value))
            }
            Change::SetIf {
                object,
                field,
                list,
                expected,
                value,
            } => {
                let Some(Value::Register(held)) = self.value(*object, *field) else {
                    return None;
                };
                (held == expected && held != value)
                    .then(|| conditional(*object, *field, *list, held, value))
            }
            Change::Add { object, field, by } => {
                let Some(Value::Count(_)) = self.value(*object, *field) else {
                    return None;
                };
                (*by != 0).then(|| {
                    (
                        Change::Add {
                            object: *object,
                            field: *field,
                            by: by.saturating_neg(),
                        },
                        change.clone(),
                    )
                })
            }
            Change::Put {
                object,
                field,
                key,
                value,
            } => {
                let Some(Value::Map(entries)) = self.value(*object, *field) else {
                    return None;
                };
                let held = entries.get(key);
                (held != value.as_ref())
                    .then(|| conditional_entry(*object, *field, key, held, value.as_ref()))
            }
            Change::PutIf {
                object,
                field,
                key,
                expected,
                value,
            } => {
                let Some(Value::Map(entries)) = self.value(*object, *field) else {
                    return None;
                };
                let held = entries.get(key);
                (held == expected.as_ref() && held != value.as_ref())
                    .then(|| conditional_entry(*object, *field, key, held, value.as_ref()))
            }
            Change::Paint {
                object,
                field,
                cells,
            } => {
                let Some(Value::Grid(held)) = self.value(*object, *field) else {
                    return None;
                };
                let (back, forward) = held.inverse_paint(cells);
                (!forward.is_empty()).then_some({
                    (
                        Change::Paint {
                            object: *object,
                            field: *field,
                            cells: back,
                        },
                        Change::Paint {
                            object: *object,
                            field: *field,
                            cells: forward,
                        },
                    )
                })
            }
            Change::Reshape {
                object,
                field,
                expected,
                bounds,
                cells,
            } => {
                let Some(Value::Grid(held)) = self.value(*object, *field) else {
                    return None;
                };
                let before = held.bounds();
                if expected.is_some_and(|expected| expected != before) {
                    return None;
                }
                let mut reshaped = held.clone();
                reshaped.reshape(*bounds);
                let (overwritten, painted) = reshaped.inverse_paint(cells);
                if before == *bounds && painted.is_empty() {
                    return None;
                }
                let mut restored = held.outside(*bounds);
                restored.extend(overwritten);
                Some((
                    Change::Reshape {
                        object: *object,
                        field: *field,
                        expected: Some(*bounds),
                        bounds: before,
                        cells: restored,
                    },
                    Change::Reshape {
                        object: *object,
                        field: *field,
                        expected: Some(before),
                        bounds: *bounds,
                        cells: painted,
                    },
                ))
            }
            Change::Stamp { .. } => None,
            Change::Text { object, field, op } => {
                let sequence = match self.value(*object, *field) {
                    Some(Value::Text(sequence)) => sequence,
                    Some(Value::Rich(rich)) => &rich.text,
                    _ => return None,
                };
                let (back, forward) = sequence.inverse(op)?;
                Some((
                    Change::Text {
                        object: *object,
                        field: *field,
                        op: back,
                    },
                    Change::Text {
                        object: *object,
                        field: *field,
                        op: forward,
                    },
                ))
            }
            Change::Mark {
                object,
                field,
                mark,
            } => {
                let Some(Value::Rich(rich)) = self.value(*object, *field) else {
                    return None;
                };
                rich.marks.get(mark.id).is_none().then(|| {
                    (
                        Change::Unmark {
                            object: *object,
                            field: *field,
                            id: mark.id,
                        },
                        change.clone(),
                    )
                })
            }
            Change::Unmark { object, field, id } => {
                let Some(Value::Rich(rich)) = self.value(*object, *field) else {
                    return None;
                };
                let held = rich.marks.get(*id)?;
                Some((
                    Change::Mark {
                        object: *object,
                        field: *field,
                        mark: held.clone(),
                    },
                    change.clone(),
                ))
            }
            Change::Series { object, field, op } => {
                let Some(Value::Series(sequence)) = self.value(*object, *field) else {
                    return None;
                };
                let (back, forward) = sequence.inverse(op)?;
                Some((
                    Change::Series {
                        object: *object,
                        field: *field,
                        op: back,
                    },
                    Change::Series {
                        object: *object,
                        field: *field,
                        op: forward,
                    },
                ))
            }
            Change::Insert { place, objects, .. } => {
                let (top, _) = objects.first()?;
                (!self.contains(*top) && self.list(*place).is_some()).then(|| {
                    let inserted: Objects = objects.iter().cloned().collect();
                    let kind = self.listed(root, *place).map(|kind| kind());
                    let removal = Change::Remove {
                        object: *top,
                        held: nested(&inserted, kind, *top),
                    };
                    (removal, change.clone())
                })
            }
            Change::Remove { object, .. } | Change::RemoveIf { object, .. } => {
                if let Change::RemoveIf { expected, .. } = change
                    && !self.holds(*object, expected)
                {
                    return None;
                }
                let place = self.objects.get(object)?.parent?;
                Some((
                    Change::Insert {
                        place,
                        anchor: self.anchor_of(*object, place),
                        client: crate::local_client(),
                        objects: self.subtree(*object),
                    },
                    change.clone(),
                ))
            }
            Change::Move {
                object,
                place,
                anchor,
                client,
                placed,
            } => self.inverse_move(*object, *place, *anchor, *client, placed),
            Change::MoveRange {
                place,
                objects,
                anchor,
            } => {
                let items = self.list(*place)?;
                let after = items.resolve(*anchor);
                let first = *objects.first()?;
                items.shifts_range(objects, after).then(|| {
                    let range = |anchor| Change::MoveRange {
                        place: *place,
                        objects: objects.clone(),
                        anchor,
                    };
                    (
                        range(items.anchor_of(first)),
                        range(after.map_or(Anchor::Start, Anchor::Behind)),
                    )
                })
            }
        }
    }

    fn inverse_move(
        &self,
        object: ObjectId,
        place: Place,
        anchor: Anchor,
        client: u64,
        placed: &BTreeMap<u16, Encoded>,
    ) -> Option<(Change, Change)> {
        let from = self.objects.get(&object)?.parent?;
        if !self.can_move(object, place) || anchor == Anchor::After(object) {
            return None;
        }
        let items = self.list(place)?;
        let after = items.resolve(anchor);
        let mut before = BTreeMap::new();
        for field in placed.keys() {
            if let Some(Value::Register(held)) = self.value(object, *field) {
                before.insert(*field, held.clone());
            }
        }
        if from == place && items.stays(object, after) {
            return None;
        }
        Some((
            Change::Move {
                object,
                place: from,
                anchor: self.anchor_of(object, from),
                client,
                placed: before,
            },
            Change::Move {
                object,
                place,
                anchor: after.map_or(Anchor::Start, Anchor::Behind),
                client,
                placed: placed.clone(),
            },
        ))
    }

    pub(crate) fn touched(&self, change: &Change, out: &mut Vec<Touched>) {
        match change {
            Change::Set { object, field, .. }
            | Change::SetIf { object, field, .. }
            | Change::Add { object, field, .. }
            | Change::Put { object, field, .. }
            | Change::PutIf { object, field, .. }
            | Change::Paint { object, field, .. }
            | Change::Reshape { object, field, .. }
            | Change::Stamp { object, field, .. }
            | Change::Text { object, field, .. }
            | Change::Mark { object, field, .. }
            | Change::Unmark { object, field, .. }
            | Change::Series { object, field, .. } => {
                out.push(Touched::Field(*object, *field));
                self.touch_up(*object, out);
            }
            Change::Insert { place, objects, .. } => {
                self.touch_place(*place, out);
                out.extend(objects.iter().map(|(id, _)| Touched::Subtree(*id)));
            }
            Change::Remove { object, .. } | Change::RemoveIf { object, .. } => {
                if let Some(place) = self.objects.get(object).and_then(|held| held.parent) {
                    self.touch_place(place, out);
                }
                out.extend(self.subtree_ids(*object).into_iter().map(Touched::Subtree));
            }
            Change::Move {
                object,
                place,
                placed,
                ..
            } => {
                out.extend(placed.keys().map(|field| Touched::Field(*object, *field)));
                if !placed.is_empty() {
                    out.push(Touched::Subtree(*object));
                }
                if let Some(from) = self.objects.get(object).and_then(|held| held.parent) {
                    self.touch_place(from, out);
                    // The list it joins has it anew.
                    if from != *place {
                        out.push(Touched::Subtree(*object));
                    }
                }
                self.touch_place(*place, out);
            }
            Change::MoveRange { place, .. } => self.touch_place(*place, out),
        }
    }

    fn touch_place(&self, place: Place, out: &mut Vec<Touched>) {
        out.push(Touched::Field(place.object, place.field));
        self.touch_up(place.object, out);
    }

    fn touch_up(&self, object: ObjectId, out: &mut Vec<Touched>) {
        let mut cursor = Some(object);
        while let Some(id) = cursor {
            out.push(Touched::Subtree(id));
            cursor = self
                .objects
                .get(&id)
                .and_then(|held| held.parent)
                .map(|parent| parent.object);
        }
    }

    pub(crate) fn fields_of(&self, object: ObjectId) -> Option<&Fields> {
        Some(&self.objects.get(&object)?.fields)
    }

    /// Whether `top` and all in it are here and in `other` with the same values.
    pub(crate) fn same_subtree(&self, other: &Self, top: ObjectId) -> bool {
        let read = |tree: &Self| {
            tree.subtree(top)
                .into_iter()
                .map(|(id, mut object)| {
                    refresh(&mut object.fields);
                    (id, object.fields)
                })
                .collect::<Vec<_>>()
        };
        let here = read(self);
        !here.is_empty() && here == read(other)
    }

    pub(crate) fn subtree(&self, top: ObjectId) -> Vec<(ObjectId, Object)> {
        let mut out = Vec::new();
        let mut pending = vec![top];
        while let Some(id) = pending.pop() {
            let Some(object) = self.objects.get(&id) else {
                continue;
            };
            for value in object.fields.iter().rev() {
                if let Value::List(children) = value {
                    pending.extend(children.ids().into_iter().rev());
                }
            }
            out.push((id, object.clone()));
        }
        out
    }

    pub(crate) fn touch_spot(&self, spot: Spot, out: &mut Vec<Touched>) {
        match spot {
            Spot::Field(object, field) => {
                out.push(Touched::Field(object, field));
                self.touch_up(object, out);
            }
            Spot::Object(object) => {
                if let Some(held) = self.objects.get(&object) {
                    out.extend((0..held.fields.len()).filter_map(|index| {
                        u16::try_from(index)
                            .ok()
                            .map(|field| Touched::Field(object, field))
                    }));
                    if let Some(parent) = held.parent {
                        self.touch_place(parent, out);
                    }
                }
                self.touch_up(object, out);
            }
        }
    }

    pub(crate) fn restore(&mut self, spot: Spot, from: &Tree) {
        let object = spot.object();
        if let Spot::Field(_, field) = spot
            && let (Some(held), Some(source)) =
                (self.objects.get_mut(&object), from.objects.get(&object))
            && held.fields.share(usize::from(field), &source.fields)
        {
            if held.kept != source.kept {
                held.kept.clone_from(&source.kept);
                self.note(object);
            }
            return;
        }
        match from.objects.get(&object) {
            Some(source) => {
                self.hold([(object, source.clone())]);
            }
            None => {
                self.objects.remove(&object);
            }
        }
    }

    pub(crate) fn subtree_ids(&self, top: ObjectId) -> Vec<ObjectId> {
        let mut out = Vec::new();
        let mut pending = vec![top];
        while let Some(id) = pending.pop() {
            let Some(object) = self.objects.get(&id) else {
                continue;
            };
            for value in object.fields.iter().rev() {
                if let Value::List(children) = value {
                    let start = pending.len();
                    pending.extend(children.iter().copied());
                    pending[start..].reverse();
                }
            }
            out.push(id);
        }
        out
    }

    /// Whether `object` holds `expected` and nothing beside it: what this build does not read of it
    /// counts.
    fn holds(&self, object: ObjectId, expected: &Fields) -> bool {
        self.objects
            .get(&object)
            .is_some_and(|held| held.kept.fields.is_empty() && held.fields == *expected)
    }

    pub(crate) fn value(&self, object: ObjectId, field: u16) -> Option<&Value> {
        self.objects.get(&object)?.fields.get(usize::from(field))
    }

    pub(crate) fn value_mut(&mut self, object: ObjectId, field: u16) -> Option<&mut Value> {
        self.objects
            .get_mut(&object)?
            .fields
            .get_mut(usize::from(field))
    }

    /// Makes a field `value`, without a copy of what it held if that is shared.
    fn set_value(&mut self, object: ObjectId, field: u16, value: Value) -> bool {
        self.objects
            .get_mut(&object)
            .is_some_and(|held| held.fields.set(usize::from(field), value))
    }

    fn list(&self, place: Place) -> Option<&Items> {
        match self.value(place.object, place.field)? {
            Value::List(items) => Some(items),
            _ => None,
        }
    }

    fn list_mut(&mut self, place: Place) -> Option<&mut Items> {
        match self.value_mut(place.object, place.field)? {
            Value::List(items) => Some(items),
            _ => None,
        }
    }

    fn anchor_of(&self, object: ObjectId, place: Place) -> Anchor {
        self.list(place)
            .map_or(Anchor::End, |items| items.anchor_of(object))
    }

    fn detach(&mut self, id: ObjectId) {
        let Some(place) = self.objects.get(&id).and_then(|object| object.parent) else {
            return;
        };
        if let Some(items) = self.list_mut(place) {
            items.remove(id);
        }
    }

    fn insert(
        &mut self,
        place: Place,
        anchor: Anchor,
        client: u64,
        objects: &[(ObjectId, Object)],
    ) -> bool {
        let Some((top, _)) = objects.first() else {
            return false;
        };
        let Some(after) = self.list(place).and_then(|items| items.admit(*top, anchor)) else {
            return false;
        };
        if self.contains(*top) {
            return false;
        }
        let mut inside: Objects = objects
            .iter()
            .enumerate()
            .map(|(index, (id, object))| {
                let mut object = object.clone();
                if index == 0 {
                    object.parent = Some(place);
                }
                refresh(&mut object.fields);
                (*id, object)
            })
            .collect();
        if inside.len() != objects.len() || !whole(&inside, *top) {
            return false;
        }
        if inside.keys().any(|id| self.contains(*id)) {
            self.leave_out(&mut inside, *top);
        }
        if !self
            .list_mut(place)
            .is_some_and(|items| items.insert(*top, client, after))
        {
            return false;
        }
        self.hold(inside);
        true
    }

    /// Takes from `inside`, about to be put in, what is here already, with what that holds: it was
    /// moved out of `top` before `top` was removed, so an undo of the removal puts back the rest.
    fn leave_out(&self, inside: &mut Objects, top: ObjectId) {
        let mut left = Objects::new();
        let mut pending = vec![top];
        while let Some(mut object) = pending.pop().map(|id| (id, inside.remove(&id))) {
            let Some(held) = &mut object.1 else {
                continue;
            };
            held.fields = held.fields.mapped(|_, value| {
                let Value::List(items) = value else {
                    return None;
                };
                let kept: Vec<ObjectId> = (items.iter().copied())
                    .filter(|id| !self.contains(*id))
                    .collect();
                pending.extend(&kept);
                (kept.len() != items.len())
                    .then(|| Value::List(Box::new(Items::from_ids(kept.into_iter()))))
            });
            left.extend(object.1.map(|held| (object.0, held)));
        }
        *inside = left;
    }

    pub(crate) fn remove(&mut self, object: ObjectId) -> bool {
        if object == ObjectId::ROOT || !self.contains(object) {
            return false;
        }
        self.detach(object);
        for id in self.subtree_ids(object) {
            self.objects.remove(&id);
        }
        true
    }

    fn can_move(&self, object: ObjectId, place: Place) -> bool {
        if object == ObjectId::ROOT || !self.contains(object) || self.list(place).is_none() {
            return false;
        }
        let mut cursor = Some(place.object);
        while let Some(id) = cursor {
            if id == object {
                return false;
            }
            cursor = self
                .objects
                .get(&id)
                .and_then(|held| held.parent)
                .map(|parent| parent.object);
        }
        true
    }

    fn relocate(&mut self, object: ObjectId, place: Place, anchor: Anchor, client: u64) -> bool {
        if !self.can_move(object, place) || anchor == Anchor::After(object) {
            return false;
        }
        let from = self.objects.get(&object).and_then(|held| held.parent);
        if from == Some(place) {
            let Some(items) = self.list_mut(place) else {
                return false;
            };
            let after = items.resolve(anchor);
            return items.shift(object, after);
        }
        let Some(after) = self
            .list(place)
            .and_then(|items| items.admit(object, anchor))
        else {
            return false;
        };
        self.detach(object);
        if let Some(held) = self.objects.get_mut(&object) {
            held.parent = Some(place);
        }
        self.list_mut(place)
            .is_some_and(|items| items.insert(object, client, after))
    }

    pub(crate) fn children_by_place(&self) -> BTreeMap<Place, Vec<ObjectId>> {
        let mut children: BTreeMap<Place, Vec<ObjectId>> = BTreeMap::new();
        for (id, object) in &self.objects {
            if let Some(parent) = object.parent {
                children.entry(parent).or_default().push(*id);
            }
        }
        children
    }

    pub(crate) fn set_list(&mut self, place: Place, items: Vec<ObjectId>) {
        let same = |held: &Items| held.is_fresh() && held.iter().eq(&items);
        if self.list(place).is_some_and(same) {
            return;
        }
        if self.list(place).is_some() {
            let items = Value::List(Box::new(Items::from_ids(items)));
            self.set_value(place.object, place.field, items);
        }
    }

    /// Gives `key` of a map `value`, or removes it: only where it is as `expected`, if given.
    /// What changes nothing is found out first, so that the map stays shared.
    fn put(
        &mut self,
        object: ObjectId,
        field: u16,
        key: &[u8],
        expected: Option<Option<&Encoded>>,
        value: Option<&Encoded>,
    ) -> bool {
        let Some(Value::Map(entries)) = self.value(object, field) else {
            return false;
        };
        let held = entries.get(key);
        if held == value || expected.is_some_and(|expected| held != expected) {
            return false;
        }
        let Some(Value::Map(entries)) = self.value_mut(object, field) else {
            return false;
        };
        match value {
            Some(value) => entries.insert(key.into(), value.clone()),
            None => entries.remove(key),
        };
        true
    }
}

/// Those of `objects` of `object`'s own `kind` that it holds, and those they hold.
fn nested(objects: &Objects, kind: Option<Kind>, object: ObjectId) -> BTreeSet<ObjectId> {
    let fields = kind.map(|kind| kind.nesting()).unwrap_or_default();
    let mut inside = BTreeSet::new();
    let mut pending = vec![object];
    while let Some(id) = pending.pop() {
        for field in &fields {
            let held = objects.get(&id).map(|held| &held.fields);
            if let Some(Value::List(items)) = held.and_then(|held| held.get(usize::from(*field))) {
                pending.extend(items.iter().copied().filter(|id| inside.insert(*id)));
            }
        }
    }
    inside
}

fn conditional(
    object: ObjectId,
    field: u16,
    list: Option<Place>,
    before: &[u8],
    after: &[u8],
) -> (Change, Change) {
    (
        Change::SetIf {
            object,
            field,
            list,
            expected: after.into(),
            value: before.into(),
        },
        Change::SetIf {
            object,
            field,
            list,
            expected: before.into(),
            value: after.into(),
        },
    )
}

fn conditional_entry(
    object: ObjectId,
    field: u16,
    key: &[u8],
    before: Option<&Encoded>,
    after: Option<&Encoded>,
) -> (Change, Change) {
    (
        Change::PutIf {
            object,
            field,
            key: key.into(),
            expected: after.cloned(),
            value: before.cloned(),
        },
        Change::PutIf {
            object,
            field,
            key: key.into(),
            expected: before.cloned(),
            value: after.cloned(),
        },
    )
}

fn whole(inside: &Objects, top: ObjectId) -> bool {
    inside.iter().all(|(id, object)| {
        let listed = object
            .fields
            .iter()
            .enumerate()
            .all(|(index, value)| match value {
                Value::List(items) => {
                    let place = u16::try_from(index)
                        .ok()
                        .map(|field| Place { object: *id, field });
                    items.iter().all(|child| {
                        *child != top
                            && inside
                                .get(child)
                                .is_some_and(|held| held.parent.is_some() && held.parent == place)
                    })
                }
                _ => true,
            });
        let held = *id == top
            || object.parent.is_some_and(|parent| {
                inside
                    .get(&parent.object)
                    .and_then(|holder| holder.fields.get(usize::from(parent.field)))
                    .is_some_and(|value| match value {
                        Value::List(items) => items.index_of(*id).is_some(),
                        _ => false,
                    })
            });
        listed && held
    })
}

fn refresh(fields: &mut Fields) {
    for index in 0..fields.len() {
        let refreshed = match &fields[index] {
            Value::Text(sequence) if !sequence.is_fresh() => {
                Value::Text(Box::new(sequence.refreshed()))
            }
            Value::List(items) if !items.is_fresh() => Value::List(Box::new(items.refreshed())),
            Value::Rich(rich) if !rich.is_fresh() => Value::Rich(Box::new(rich.refreshed())),
            Value::Series(sequence) if !sequence.is_fresh() => {
                Value::Series(Box::new(sequence.refreshed()))
            }
            _ => continue,
        };
        fields.set(index, refreshed);
    }
}
