use std::{collections::BTreeMap, marker::PhantomData, ops::Deref};

use be_wasm_schema::{Decode, Encode, Schema};

use crate::stored::{decode, encode};
use crate::{
    Anchor, Change, Encoded, Items, Misread, Model, Object, ObjectId, Place, Reading, Shape, Value,
    schema,
};

/// A field of a `Model`: a register (any `Schema` type with a default), or a collection that
/// merges item by item.
pub trait Field: Sized {
    /// The type its bytes in a document are those of.
    type Stored: Encode;

    /// Whether it drops a value it cannot read, of a type that may gain such ones
    /// (`#[schema(grows)]`): the derive refuses the field.
    const DROPS: bool = false;

    fn from_stored(stored: Self::Stored) -> Self;

    fn blank() -> Value;

    /// What it reads as until it is set, encoded, unless the descriptor of `Stored` tells: recorded
    /// of a frozen type as the field's default, since a field that is blank is not saved.
    fn unset() -> Option<Vec<u8>> {
        None
    }

    fn shape() -> Shape;

    fn read(reading: Reading<'_>, value: &Value) -> Self;

    fn reread(self, reading: Reading<'_>, value: &Value) -> Self {
        Self::read(reading, value)
    }

    fn write(&self, owner: ObjectId, field: u16, out: &mut Vec<(ObjectId, Object)>) -> Value;
}

/// A value that changes whole. Where a missing field of it decodes, its `Default` is what that
/// decodes as.
pub trait Register: Encode + for<'a> Decode<'a> + Clone + PartialEq + Default {}

impl<T: Encode + for<'a> Decode<'a> + Clone + PartialEq + Default> Register for T {}

/// A field a view reads and compares whole, woken when the field itself changes: any but a
/// `List`, whose items change without it.
#[diagnostic::on_unimplemented(
    message = "a view cannot read a `{Self}` as one field",
    note = "a `List` changes with the items in it, which a read of the field alone would miss: read it with `keyed` (item by item), `objects` (whole) or `ids` (the order)",
    note = "any other type of field implements `ReadWhole`"
)]
pub trait ReadWhole: Field {}

impl<T: Register> ReadWhole for T {}

impl<T: Register> Field for T {
    type Stored = T;

    fn from_stored(stored: T) -> Self {
        stored
    }

    fn blank() -> Value {
        debug_assert!(
            T::absent().is_none_or(|absent| absent == T::default()),
            "{}: its Default is not what a missing field of it reads as (#[schema(default)])",
            std::any::type_name::<T>()
        );
        Value::Register(encode(&T::default()))
    }

    fn unset() -> Option<Vec<u8>> {
        schema::untold_default::<T>()
    }

    fn shape() -> Shape {
        Shape::Register {
            accepts: schema::accepts::<T>,
            placed: false,
        }
    }

    fn read(_reading: Reading<'_>, value: &Value) -> Self {
        match value {
            Value::Register(bytes) => decode(bytes).unwrap_or_default(),
            _ => T::default(),
        }
    }

    fn write(&self, _owner: ObjectId, _field: u16, _out: &mut Vec<(ObjectId, Object)>) -> Value {
        Value::Register(encode(self))
    }
}

/// A register whose value means something only in the list its object is in, as a position within
/// what holds the object does. So it goes with the list: a write names the list it was made for
/// (`FieldRef::set_in_list`) and is refused once the object is in another, a move to another list brings
/// the value the object has there (`Change::placing`), both landing or neither, and a merge takes
/// the value from a side that has the object in the list the merge has it in.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Placed<T>(pub T);

impl<T: Register> ReadWhole for Placed<T> {}

impl<T: Register> Field for Placed<T> {
    type Stored = T;

    fn from_stored(stored: T) -> Self {
        Self(stored)
    }

    fn blank() -> Value {
        T::blank()
    }

    fn unset() -> Option<Vec<u8>> {
        T::unset()
    }

    fn shape() -> Shape {
        Shape::Register {
            accepts: schema::accepts::<T>,
            placed: true,
        }
    }

    fn read(reading: Reading<'_>, value: &Value) -> Self {
        Self(T::read(reading, value))
    }

    fn write(&self, owner: ObjectId, field: u16, out: &mut Vec<(ObjectId, Object)>) -> Value {
        self.0.write(owner, field, out)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Count(pub i64);

impl Count {
    pub const fn get(self) -> i64 {
        self.0
    }
}

impl ReadWhole for Count {}

impl Field for Count {
    type Stored = i64;

    fn from_stored(stored: i64) -> Self {
        Self(stored)
    }

    fn blank() -> Value {
        Value::Count(0)
    }

    fn shape() -> Shape {
        Shape::Count
    }

    fn read(_reading: Reading<'_>, value: &Value) -> Self {
        match value {
            Value::Count(count) => Self(*count),
            _ => Self(0),
        }
    }

    fn write(&self, _owner: ObjectId, _field: u16, _out: &mut Vec<(ObjectId, Object)>) -> Value {
        Value::Count(self.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(
    frozen,
    drops_unknown = "an item is its object, whose fields are kept where that is read"
)]
pub struct Item<T> {
    pub id: ObjectId,
    pub value: T,
}

impl<T> Deref for Item<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct List<T> {
    items: Vec<Item<T>>,
}

impl<T> Default for List<T> {
    fn default() -> Self {
        Self { items: Vec::new() }
    }
}

impl<T> List<T> {
    pub fn with_ids(items: impl IntoIterator<Item = (ObjectId, T)>) -> Self {
        Self {
            items: items
                .into_iter()
                .map(|(id, value)| Item { id, value })
                .collect(),
        }
    }

    pub fn get(&self, id: ObjectId) -> Option<&Item<T>> {
        self.items.iter().find(|item| item.id == id)
    }

    pub fn last_id(&self) -> Option<ObjectId> {
        self.items.last().map(|item| item.id)
    }

    pub fn get_index(&self, index: usize) -> Option<&Item<T>> {
        self.items.get(index)
    }
}

impl<T> Deref for List<T> {
    type Target = [Item<T>];

    fn deref(&self) -> &[Item<T>] {
        &self.items
    }
}

impl<T> FromIterator<T> for List<T> {
    fn from_iter<I: IntoIterator<Item = T>>(values: I) -> Self {
        Self {
            items: values
                .into_iter()
                .map(|value| Item {
                    id: ObjectId::new(),
                    value,
                })
                .collect(),
        }
    }
}

/// What `#[model(merge_appends)]` may mark: a `List`. The derive requires it, so the attribute
/// on any other field is a compile error rather than ignored.
#[diagnostic::on_unimplemented(message = "`#[model(merge_appends)]` marks only a `List` field")]
pub trait MergesAppends {}

impl<T> MergesAppends for List<T> {}

impl<T: Model> Field for List<T> {
    type Stored = Vec<Item<T>>;

    fn from_stored(items: Vec<Item<T>>) -> Self {
        Self { items }
    }

    fn blank() -> Value {
        Value::List(Box::new(Items::default()))
    }

    fn shape() -> Shape {
        Shape::List(T::kind)
    }

    fn read(reading: Reading<'_>, value: &Value) -> Self {
        let Value::List(ids) = value else {
            return Self::default();
        };
        if reading.leaves_out::<T>() {
            return Self::default();
        }
        Self {
            items: ids
                .iter()
                .map(|id| Item {
                    id: *id,
                    value: T::read(reading, *id),
                })
                .collect(),
        }
    }

    fn write(&self, owner: ObjectId, field: u16, out: &mut Vec<(ObjectId, Object)>) -> Value {
        let place = Place {
            object: owner,
            field,
        };
        for item in &self.items {
            item.value.write(item.id, Some(place), out);
        }
        Value::List(Box::new(self.items.iter().map(|item| item.id).collect()))
    }
}

pub struct FieldRef<M, F> {
    index: u16,
    marker: PhantomData<fn() -> (M, F)>,
}

impl<M, F> Clone for FieldRef<M, F> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M, F> Copy for FieldRef<M, F> {}

impl<M, F> FieldRef<M, F> {
    pub const fn new(index: u16) -> Self {
        Self {
            index,
            marker: PhantomData,
        }
    }

    pub const fn index(self) -> u16 {
        self.index
    }

    pub const fn of(self, object: ObjectId) -> Place {
        Place {
            object,
            field: self.index,
        }
    }
}

impl<M, F: Register> FieldRef<M, F> {
    pub fn set(self, object: ObjectId, value: &F) -> Change {
        Change::Set {
            object,
            field: self.index,
            list: None,
            value: encode(value),
        }
    }

    /// Sets the field where it still holds `expected` by the time the change is made.
    pub fn set_if(self, object: ObjectId, expected: &F, value: &F) -> Change {
        Change::SetIf {
            object,
            field: self.index,
            list: None,
            expected: encode(expected),
            value: encode(value),
        }
    }

    /// Writes `value` into this field of `object` before it is inserted, for content that
    /// settles a field as part of the insert, so the value lands exactly when the insert does.
    /// An object without the field is left as it is.
    pub fn set_in(self, object: &mut Object, value: &F) {
        object
            .fields
            .set(usize::from(self.index), Value::Register(encode(value)));
    }
}

impl<M, T: Register> FieldRef<M, Placed<T>> {
    /// Sets this field of `object` for as long as it is in `list`.
    pub fn set_in_list(self, list: Place, object: ObjectId, value: &T) -> Change {
        Change::Set {
            object,
            field: self.index,
            list: Some(list),
            value: encode(value),
        }
    }
}

impl<M> FieldRef<M, Count> {
    pub fn add(self, object: ObjectId, by: i64) -> Change {
        Change::Add {
            object,
            field: self.index,
            by,
        }
    }
}

impl<M, T: Model> FieldRef<M, List<T>> {
    pub fn insert(self, owner: ObjectId, anchor: Anchor, value: &T) -> (ObjectId, Change) {
        let id = ObjectId::new();
        (id, self.insert_as(id, owner, anchor, value))
    }

    pub fn insert_as(self, id: ObjectId, owner: ObjectId, anchor: Anchor, value: &T) -> Change {
        let place = self.of(owner);
        let mut objects = Vec::new();
        value.write(id, Some(place), &mut objects);
        Change::Insert {
            place,
            anchor,
            client: crate::local_client(),
            objects,
        }
    }

    /// Moves `object` here. One with `Placed` fields has the value of each in this list told
    /// (`Change::placing`), or it moves only within the list it is in.
    pub fn move_into(self, owner: ObjectId, anchor: Anchor, object: ObjectId) -> Change {
        Change::Move {
            object,
            place: self.of(owner),
            anchor,
            client: crate::local_client(),
            placed: BTreeMap::new(),
        }
    }

    /// Moves the items from `first` to `last`, both included, to behind `anchor`, in one
    /// change (`Change::MoveRange`).
    pub fn move_range(self, owner: ObjectId, objects: Vec<ObjectId>, anchor: Anchor) -> Change {
        Change::MoveRange {
            place: self.of(owner),
            objects,
            anchor,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Map<K, V> {
    entries: BTreeMap<K, V>,
    unread: BTreeMap<K, (Misread, Encoded)>,
}

impl<K: Ord, V> Map<K, V> {
    /// Why this build does not read the entry of `key`, if it does not. Such a one is kept as it
    /// is and is none of the entries. One a newer build made takes no change; a damaged one may be
    /// written over, or removed.
    pub fn misread(&self, key: &K) -> Option<Misread> {
        self.unread.get(key).map(|(misread, _)| *misread)
    }

    /// The keys whose entries this build does not read, and why (`misread`).
    pub fn unread(&self) -> impl Iterator<Item = (&K, Misread)> {
        self.unread
            .iter()
            .map(|(key, (misread, _))| (key, *misread))
    }

    /// Puts an entry in this copy, or takes it out with none. A document takes `FieldRef::put`.
    pub fn set(&mut self, key: K, value: Option<V>) {
        self.unread.remove(&key);
        match value {
            Some(value) => self.entries.insert(key, value),
            None => self.entries.remove(&key),
        };
    }
}

impl<K, V> Default for Map<K, V> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            unread: BTreeMap::new(),
        }
    }
}

impl<K, V> Deref for Map<K, V> {
    type Target = BTreeMap<K, V>;

    fn deref(&self) -> &BTreeMap<K, V> {
        &self.entries
    }
}

impl<K: Ord, V> FromIterator<(K, V)> for Map<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(entries: I) -> Self {
        Self {
            entries: entries.into_iter().collect(),
            unread: BTreeMap::new(),
        }
    }
}

impl<K, V> ReadWhole for Map<K, V> where Self: Field {}

impl<K, V> Field for Map<K, V>
where
    K: Encode + for<'a> Decode<'a> + Ord,
    V: Encode + for<'a> Decode<'a>,
{
    type Stored = BTreeMap<K, V>;

    fn from_stored(entries: BTreeMap<K, V>) -> Self {
        entries.into_iter().collect()
    }

    fn blank() -> Value {
        Value::Map(BTreeMap::new())
    }

    // An entry whose key does not read is left out of what an app is shown.
    const DROPS: bool = K::GROWS;

    fn shape() -> Shape {
        Shape::Map {
            accepts: schema::accepts_entry::<K, V>,
        }
    }

    fn read(_reading: Reading<'_>, value: &Value) -> Self {
        let Value::Map(entries) = value else {
            return Self::default();
        };
        let mut read = Self::default();
        for (key, value) in entries {
            // No edit names a key this build does not read, so nothing is written over it.
            let Ok(key) = decode(key) else { continue };
            match decode(value) {
                Ok(value) => read.entries.insert(key, value).map(drop),
                Err(misread) => {
                    let kept = (misread, value.clone());
                    read.unread.insert(key, kept).map(drop)
                }
            };
        }
        read
    }

    fn write(&self, _owner: ObjectId, _field: u16, _out: &mut Vec<(ObjectId, Object)>) -> Value {
        Value::Map(
            self.entries
                .iter()
                .map(|(key, value)| (encode(key), encode(value)))
                .chain((self.unread.iter()).map(|(key, (_, value))| (encode(key), value.clone())))
                .collect(),
        )
    }
}

impl<M, K: Encode, V: Encode> FieldRef<M, Map<K, V>> {
    pub fn put(self, object: ObjectId, key: &K, value: Option<&V>) -> Change {
        Change::Put {
            object,
            field: self.index,
            key: encode(key),
            value: value.map(encode),
        }
    }
}
