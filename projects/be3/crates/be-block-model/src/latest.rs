use std::{collections::BTreeMap, marker::PhantomData, ops::Deref};

use be_wasm_schema::{Decode, Encode, Schema};
use uuid::Uuid;

use crate::stored::{decode, decode_item, encode, encode_item};
use crate::{
    Change, Encoded, Field, FieldRef, Object, ObjectId, ReadWhole, Reading, Shape, Value, schema,
};

/// What orders writes to a `Latest` or a `LatestMap` key: its time, then its origin, and the
/// highest is kept, live or in a merge. A write is made after the one it replaces (`after`,
/// `LatestMap::next`), so the later write wins. `Stamp::default()` is the stamp of nothing
/// held, which every write is made after, not one to write with.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct Stamp {
    pub(crate) time: u64,
    pub(crate) origin: Uuid,
}

impl Stamp {
    pub const fn time(self) -> u64 {
        self.time
    }

    pub const fn origin(self) -> Uuid {
        self.origin
    }

    /// A stamp after this one.
    pub fn after(self, time: u64, origin: Uuid) -> Self {
        Self {
            time: time.max(self.time.saturating_add(1)),
            origin,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Stamped {
    pub stamp: Stamp,
    pub value: Option<Encoded>,
}

pub(crate) fn stamp(
    entries: &mut BTreeMap<Encoded, Stamped>,
    key: &[u8],
    stamped: &Stamped,
) -> bool {
    if entries
        .get(key)
        .is_some_and(|held| held.stamp >= stamped.stamp)
    {
        return false;
    }
    entries.insert(key.into(), stamped.clone());
    true
}

pub(crate) fn merge(
    ours: &BTreeMap<Encoded, Stamped>,
    theirs: &BTreeMap<Encoded, Stamped>,
) -> BTreeMap<Encoded, Stamped> {
    let mut merged = ours.clone();
    for (key, stamped) in theirs {
        stamp(&mut merged, key, stamped);
    }
    merged
}

/// `merge` toward `theirs` (`Document::merged_toward`): each key whose value `theirs` changed
/// from `base` holds theirs, whatever the stamps, stamped past what `ours` holds there as
/// `Document::changes_to` stamps it; every other key as `ours` holds it, whatever theirs'
/// stamp.
pub(crate) fn merged_toward(
    base: &BTreeMap<Encoded, Stamped>,
    ours: &BTreeMap<Encoded, Stamped>,
    theirs: &BTreeMap<Encoded, Stamped>,
) -> BTreeMap<Encoded, Stamped> {
    let value = |stamped: Option<&Stamped>| stamped.and_then(|stamped| stamped.value.clone());
    let mut merged = ours.clone();
    let keys: std::collections::BTreeSet<_> = base.keys().chain(theirs.keys()).collect();
    for key in keys {
        let (before, wanted, held) = (base.get(key), theirs.get(key), ours.get(key));
        if value(before) == value(wanted) || value(held) == value(wanted) {
            continue;
        }
        let stamp = match (held, wanted) {
            (Some(held), Some(wanted)) if wanted.stamp > held.stamp => wanted.stamp,
            (Some(held), wanted) => held.stamp.after(
                wanted.map_or(0, |wanted| wanted.stamp.time),
                wanted.map(|wanted| wanted.stamp.origin).unwrap_or_default(),
            ),
            (None, Some(wanted)) => wanted.stamp,
            (None, None) => continue,
        };
        merged.insert(
            key.clone(),
            Stamped {
                stamp,
                value: value(wanted),
            },
        );
    }
    merged
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Latest<T> {
    stamp: Stamp,
    value: T,
}

impl<T> Latest<T> {
    pub const fn stamp(&self) -> Stamp {
        self.stamp
    }

    pub fn next(&self, time: u64, origin: Uuid) -> Stamp {
        self.stamp.after(time, origin)
    }
}

impl<T> Deref for Latest<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

/// An entry as it is written: the key of a `LatestMap`, or none of a `Latest`, its stamp, and
/// its value, or none for a key removed since.
#[derive(Schema)]
#[schema(
    frozen,
    drops_unknown = "it tells how an entry is written, which the document reads and writes itself"
)]
pub struct Written<K, V> {
    key: K,
    time: u64,
    origin: Uuid,
    value: Option<V>,
}

impl<T> ReadWhole for Latest<T> where Self: Field {}

impl<T: Encode + for<'a> Decode<'a> + Default> Field for Latest<T> {
    type Stored = Vec<Written<(), T>>;

    const DROPS: bool = T::GROWS;

    fn from_stored(entries: Self::Stored) -> Self {
        entries
            .into_iter()
            .next()
            .map(|entry| Self {
                stamp: Stamp {
                    time: entry.time,
                    origin: entry.origin,
                },
                value: entry.value.unwrap_or_default(),
            })
            .unwrap_or_default()
    }

    fn blank() -> Value {
        Value::Latest(BTreeMap::new())
    }

    fn unset() -> Option<Vec<u8>> {
        schema::untold_default::<T>()
    }

    fn shape() -> Shape {
        Shape::Latest
    }

    fn read(_reading: Reading<'_>, value: &Value) -> Self {
        let Value::Latest(entries) = value else {
            return Self {
                stamp: Stamp::default(),
                value: T::default(),
            };
        };
        let held = entries.get([].as_slice());
        Self {
            stamp: held.map(|held| held.stamp).unwrap_or_default(),
            value: held
                .and_then(|held| held.value.as_deref())
                .and_then(decode_item)
                .unwrap_or_default(),
        }
    }

    fn write(&self, _owner: ObjectId, _field: u16, _out: &mut Vec<(ObjectId, Object)>) -> Value {
        Value::Latest(
            [(
                Encoded::default(),
                Stamped {
                    stamp: self.stamp,
                    value: Some(encode_item(&self.value)),
                },
            )]
            .into_iter()
            .collect(),
        )
    }
}

impl<M, T: Encode> FieldRef<M, Latest<T>> {
    pub fn set(self, object: ObjectId, value: &T, stamp: Stamp) -> Change {
        Change::Stamp {
            object,
            field: self.index(),
            key: Encoded::default(),
            stamped: Stamped {
                stamp,
                value: Some(encode_item(value)),
            },
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LatestMap<K, V> {
    entries: BTreeMap<K, V>,
    stamps: BTreeMap<K, Stamp>,
    marker: PhantomData<fn() -> V>,
}

impl<K, V> Default for LatestMap<K, V> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            stamps: BTreeMap::new(),
            marker: PhantomData,
        }
    }
}

impl<K: Ord, V> LatestMap<K, V> {
    pub fn stamp(&self, key: &K) -> Stamp {
        self.stamps.get(key).copied().unwrap_or_default()
    }

    pub fn next(&self, key: &K, time: u64, origin: Uuid) -> Stamp {
        self.stamp(key).after(time, origin)
    }

    /// Whether `key` was ever written, with a value or without (removed).
    pub fn written(&self, key: &K) -> bool {
        self.stamps.contains_key(key)
    }

    /// Every key ever written, with its value, or none for a key removed since.
    pub fn written_entries(&self) -> impl Iterator<Item = (&K, Option<&V>)> {
        self.stamps.keys().map(|key| (key, self.entries.get(key)))
    }

    /// The keys in `range` ever written, in order, each with its value or none for one
    /// removed since.
    pub fn written_range<R: std::ops::RangeBounds<K>>(
        &self,
        range: R,
    ) -> impl Iterator<Item = (&K, Option<&V>)> {
        self.stamps
            .range(range)
            .map(|(key, _)| (key, self.entries.get(key)))
    }
}

impl<K, V> Deref for LatestMap<K, V> {
    type Target = BTreeMap<K, V>;

    fn deref(&self) -> &BTreeMap<K, V> {
        &self.entries
    }
}

impl<K, V> ReadWhole for LatestMap<K, V> where Self: Field {}

impl<K, V> Field for LatestMap<K, V>
where
    K: Encode + for<'a> Decode<'a> + Ord + Clone,
    V: Encode + for<'a> Decode<'a>,
{
    type Stored = Vec<Written<K, V>>;

    const DROPS: bool = K::GROWS || V::GROWS;

    fn from_stored(entries: Self::Stored) -> Self {
        let mut map = Self::default();
        for entry in entries {
            let stamp = Stamp {
                time: entry.time,
                origin: entry.origin,
            };
            map.stamps.insert(entry.key.clone(), stamp);
            if let Some(value) = entry.value {
                map.entries.insert(entry.key, value);
            }
        }
        map
    }

    fn blank() -> Value {
        Value::Latest(BTreeMap::new())
    }

    fn shape() -> Shape {
        Shape::Latest
    }

    fn read(_reading: Reading<'_>, value: &Value) -> Self {
        let Value::Latest(held) = value else {
            return Self::default();
        };
        let mut map = Self::default();
        for (key, stamped) in held {
            let Ok(key) = decode::<K>(key) else {
                continue;
            };
            map.stamps.insert(key.clone(), stamped.stamp);
            if let Some(value) = stamped.value.as_deref().and_then(decode_item) {
                map.entries.insert(key, value);
            }
        }
        map
    }

    fn write(&self, _owner: ObjectId, _field: u16, _out: &mut Vec<(ObjectId, Object)>) -> Value {
        Value::Latest(
            self.stamps
                .iter()
                .map(|(key, stamp)| {
                    (
                        encode(key),
                        Stamped {
                            stamp: *stamp,
                            value: self.entries.get(key).map(encode_item),
                        },
                    )
                })
                .collect(),
        )
    }
}

impl<M, K: Encode, V: Encode> FieldRef<M, LatestMap<K, V>> {
    pub fn put(self, object: ObjectId, key: &K, value: Option<&V>, stamp: Stamp) -> Change {
        Change::Stamp {
            object,
            field: self.index(),
            key: encode(key),
            stamped: Stamped {
                stamp,
                value: value.map(encode_item),
            },
        }
    }
}
