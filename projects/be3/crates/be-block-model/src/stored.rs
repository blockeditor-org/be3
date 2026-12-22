//! The document as its stored whole, one message of its root's fields, and back.
//!
//! Every value of a tree is held as bytes: what a register, a key, or a map's value encodes to
//! as field 1 of a message (`encode`), so the bytes say what they are and a field a newer build
//! added is written back as it was read.

use std::collections::BTreeMap;

use be_wasm_schema::{Decode, Encode, Error, Key, ListForm, Reader, Schema, Wire, Writer};
use uuid::Uuid;

use crate::{
    Items, Kept, KeptField, Kind, Malformed, Object, ObjectId, Objects, Place, Sequence, Shape,
    Tree, Value,
    latest::{Stamp, Stamped},
};

/// The deepest objects a stored document nests, which bounds how deep loading one recurses.
const DEEPEST_OBJECTS: usize = 100;

/// A value held on its own: a message of it as its one field, left out when it is what a
/// missing field reads as.
#[derive(Schema)]
#[schema(unfrozen)]
struct Held<T> {
    value: T,
}

/// `value` as the field it is stored as, whatever holds it: a register, a key, a map's value.
pub(crate) fn encode<T: Encode>(value: &T) -> Vec<u8> {
    be_wasm_schema::encode(&Held { value }).unwrap_or_default()
}

pub(crate) fn decode<T: for<'a> Decode<'a>>(bytes: &[u8]) -> Option<T> {
    be_wasm_schema::decode::<Held<T>>(bytes)
        .ok()
        .map(|held| held.value)
}

/// `value` as an item that is there even when it holds nothing: a series' item, or what a
/// `Latest` holds.
pub(crate) fn encode_item<T: Encode>(value: &T) -> Vec<u8> {
    be_wasm_schema::encode(&Some(value)).unwrap_or_default()
}

pub(crate) fn decode_item<T: for<'a> Decode<'a>>(bytes: &[u8]) -> Option<T> {
    be_wasm_schema::decode::<Option<T>>(bytes).ok().flatten()
}

/// The one field `bytes` (as `encode` and `encode_item` give) holds, if any.
fn held(bytes: &[u8]) -> Option<(Key, Wire, &[u8])> {
    Reader::new(bytes).raw_field().ok()
}

/// A field as `encode` and `encode_item` give it.
fn hold(key: Key, wire: Wire, contents: &[u8]) -> Result<Vec<u8>, Error> {
    let mut w = Writer::new();
    w.raw_field(Key { id: 1, ..key }, wire, contents)?;
    Ok(w.into_bytes())
}

/// The field `bytes` holds, as the field `key` names.
fn rekeyed(bytes: &[u8], key: Key, w: &mut Writer) -> Result<(), Error> {
    match held(bytes) {
        Some((_, wire, contents)) => w.raw_field(key, wire, contents),
        None => Ok(()),
    }
}

/// `contents`, a value of wire type `wire`, as a `T` alone.
fn alone<T: for<'a> Decode<'a>>(wire: Wire, contents: &[u8]) -> Option<T> {
    let fits = wire == T::WIRE || (wire == Wire::Empty && T::WIRE == Wire::Message);
    fits.then(|| be_wasm_schema::decode(contents).ok())?
}

/// A kind's fields as they are written: by id.
struct Layout {
    kind: Kind,
    blank: Vec<Value>,
    /// Each field's id and place in the object, by id.
    by_id: Vec<(u32, usize)>,
}

impl Layout {
    fn of(kind: Kind) -> Self {
        let mut by_id: Vec<(u32, usize)> = kind
            .properties
            .iter()
            .enumerate()
            .map(|(index, property)| (property.id, index))
            .collect();
        by_id.sort_unstable();
        Self {
            blank: (kind.blank)(),
            by_id,
            kind,
        }
    }

    fn index(&self, id: u32) -> Option<usize> {
        self.by_id
            .binary_search_by_key(&id, |(id, _)| *id)
            .ok()
            .map(|at| self.by_id[at].1)
    }
}

/// The document as one message: its root's fields.
pub(crate) fn document(tree: &Tree, kind: Kind) -> Vec<u8> {
    let mut w = Writer::new();
    object(tree, ObjectId::ROOT, &Layout::of(kind), &mut w)
        .expect("a document's values are under 4 GiB");
    w.into_bytes()
}

/// An object's fields by id, those still blank left out, among what was kept for a newer build.
fn object(tree: &Tree, id: ObjectId, layout: &Layout, w: &mut Writer) -> Result<(), Error> {
    let Some(held) = tree.object(id) else {
        return Ok(());
    };
    let mut kept = held.kept.fields.iter().peekable();
    for (id, index) in &layout.by_id {
        while let Some((below, field)) = kept.next_if(|(kept, _)| *kept < id) {
            keep(*below, field, w)?;
        }
        let own = kept.next_if(|(kept, _)| *kept == id);
        let property = &layout.kind.properties[*index];
        match held.fields.get(*index) {
            Some(value) if layout.blank.get(*index) != Some(value) => {
                let key = Key::flagged(*id, property.critical, false);
                field(tree, value, &property.shape, key, w)?;
            }
            // What this build could not read stays as it was until it is written over.
            _ => {
                if let Some((id, field)) = own {
                    keep(*id, field, w)?;
                }
            }
        }
    }
    kept.try_for_each(|(id, field)| keep(*id, field, w))
}

fn keep(id: u32, field: &KeptField, w: &mut Writer) -> Result<(), Error> {
    match held(&field.bytes) {
        Some((key, wire, contents)) => w.raw_field(Key { id, ..key }, wire, contents),
        None => Ok(()),
    }
}

fn field(
    tree: &Tree,
    value: &Value,
    shape: &Shape,
    key: Key,
    w: &mut Writer,
) -> Result<(), Error> {
    match value {
        Value::Register(bytes) => match held(bytes) {
            Some((_, wire, contents)) => w.raw_field(key, wire, contents),
            None => Ok(()),
        },
        Value::Count(count) => w.field(key, count),
        Value::Text(sequence) => w.raw_field(key, Wire::Bytes, &sequence.items()),
        Value::Rich(rich) => w.field(key, rich),
        Value::Grid(cells) => w.field(key, cells),
        Value::Series(items) => series(items, shape, key, w),
        Value::List(items) => {
            let Shape::List(child) = shape else {
                return Ok(());
            };
            let layout = Layout::of(child());
            // Written apart, so how deep objects nest is not held against the format's limit on
            // nested values.
            let mut out = Writer::new();
            out.list_header(Wire::Message, items.len())?;
            for id in items.iter() {
                let mut fields = Writer::new();
                object(tree, *id, &layout, &mut fields)?;
                let fields = fields.into_bytes();
                out.length(Wire::Message, |w| {
                    w.field(Key::new(1), id)?;
                    match fields.is_empty() {
                        true => Ok(()),
                        false => w.raw_field(Key::new(2), Wire::Message, &fields),
                    }
                })?;
            }
            w.raw_field(key, Wire::List, &out.into_bytes())
        }
        Value::Map(entries) => {
            let mut sorted: Vec<_> = entries
                .iter()
                .map(|(key, value)| (held(key).map_or(&[][..], |(.., bare)| bare), key, value))
                .collect();
            sorted.sort_unstable();
            list(sorted.into_iter(), key, w, |(_, key, value), w| {
                w.bytes(key);
                rekeyed(value, Key::new(2), w)
            })
        }
        Value::Latest(entries) => list(entries.iter(), key, w, |(key, stamped), w| {
            w.bytes(key);
            stamped.stamp.time.encode_field(Key::new(2), w)?;
            stamped.stamp.origin.encode_field(Key::new(3), w)?;
            match &stamped.value {
                Some(value) => rekeyed(value, Key::new(4), w),
                None => Ok(()),
            }
        }),
    }
}

/// A list of messages as the field `key` names, each entry's fields written by `write`.
fn list<T>(
    entries: impl ExactSizeIterator<Item = T>,
    key: Key,
    w: &mut Writer,
    write: impl Fn(T, &mut Writer) -> Result<(), Error>,
) -> Result<(), Error> {
    w.key(key, Wire::List);
    w.length(Wire::List, |w| {
        w.list_header(Wire::Message, entries.len())?;
        for entry in entries {
            w.length(Wire::Message, |w| write(entry, w))?;
        }
        Ok(())
    })
    .map(drop)
}

/// A series as a list of its items, or their packed numbers or bytes when they are those.
fn series(
    items: &Sequence<Vec<u8>>,
    shape: &Shape,
    key: Key,
    w: &mut Writer,
) -> Result<(), Error> {
    let Shape::Series { form, wire } = shape else {
        return Ok(());
    };
    w.key(key, form.wire());
    w.length(form.wire(), |w| {
        match form {
            ListForm::Items => w.list_header(*wire, items.len())?,
            ListForm::Packed(number) => w.bytes(&[*number as u8]),
            ListForm::Bytes => {}
        }
        for item in items.iter() {
            let contents = held(item).map_or(&[][..], |(.., contents)| contents);
            match form {
                ListForm::Items => w.raw_value(*wire, contents)?,
                ListForm::Packed(_) | ListForm::Bytes => w.bytes(contents),
            }
        }
        Ok(())
    })
    .map(drop)
}

/// A document from its stored whole.
pub(crate) fn load(bytes: &[u8], kind: Kind) -> Result<Tree, Malformed> {
    let mut loading = Loading::default();
    loading.object(bytes, &Layout::of(kind), ObjectId::ROOT, None, 0)?;
    Ok(Tree::from_objects(loading.objects))
}

#[derive(Default)]
struct Loading {
    objects: Objects,
}

/// The items of a list of messages, each its fields' bytes.
fn messages(wire: Wire, contents: &[u8]) -> Option<Vec<&[u8]>> {
    let mut items = listing(contents)
        .filter(|items| wire == Wire::List && items.wire == Wire::Message)?;
    let mut out = Vec::new();
    while let Some(item) = items.next()? {
        out.push(item);
    }
    Some(out)
}

/// Reads a list's contents item by item.
struct Listing<'a> {
    reader: Reader<'a>,
    wire: Wire,
    left: u32,
}

fn listing(contents: &[u8]) -> Option<Listing<'_>> {
    let (header, items) = contents.split_at_checked(5)?;
    Some(Listing {
        reader: Reader::new(items),
        wire: Wire::of(header[0])?,
        left: u32::from_le_bytes(header[1..].try_into().ok()?),
    })
}

impl<'a> Listing<'a> {
    /// The next item, `Some(None)` after the last, or `None` when what is left is no list.
    #[allow(clippy::option_option)]
    fn next(&mut self) -> Option<Option<&'a [u8]>> {
        if self.left == 0 {
            return self.reader.is_empty().then_some(None);
        }
        // Also refuses items that take no bytes, of which a few bytes could claim billions.
        if self.reader.is_empty() {
            return None;
        }
        self.left -= 1;
        self.reader.raw_value(self.wire).ok().map(Some)
    }
}

/// A message's fields by id, each as `encode` gives it, keeping only `N` first ids.
fn fields<const N: usize>(message: &[u8]) -> Option<[Vec<u8>; N]> {
    let mut out: [Vec<u8>; N] = std::array::from_fn(|_| Vec::new());
    let mut reader = Reader::new(message);
    while !reader.is_empty() {
        let (key, wire, contents) = reader.raw_field().ok()?;
        match (key.id as usize)
            .checked_sub(1)
            .and_then(|slot| out.get_mut(slot))
        {
            Some(slot) => *slot = hold(Key::new(1), wire, contents).ok()?,
            None if key.critical => return None,
            None => {}
        }
    }
    Some(out)
}

impl Loading {
    fn object(
        &mut self,
        message: &[u8],
        layout: &Layout,
        id: ObjectId,
        parent: Option<Place>,
        depth: usize,
    ) -> Result<(), Malformed> {
        if depth > DEEPEST_OBJECTS {
            return Err(Malformed);
        }
        let mut fields = layout.blank.clone();
        let mut kept = Kept::default();
        let mut reader = Reader::new(message);
        while !reader.is_empty() {
            let (key, wire, contents) = reader.raw_field().map_err(|_| Malformed)?;
            if layout.kind.retired.contains(&key.id) {
                continue;
            }
            let index = layout.index(key.id);
            if let Some(index) = index
                && let Ok(field) = u16::try_from(index)
            {
                let place = Place { object: id, field };
                let shape = &layout.kind.properties[index].shape;
                if let Some(value) = self.field(wire, contents, shape, place, depth)? {
                    fields[index] = value;
                    continue;
                }
            }
            if key.no_copy && !key.critical {
                continue;
            }
            let field = KeptField {
                bytes: hold(key, wire, contents).map_err(|_| Malformed)?,
                locks: key.critical || index.is_some(),
            };
            if kept.fields.insert(key.id, field).is_some() {
                return Err(Malformed);
            }
        }
        self.objects.insert(
            id,
            Object {
                parent,
                fields,
                kept,
            },
        );
        Ok(())
    }

    /// A field's value, or none when it is not one this build can read.
    fn field(
        &mut self,
        wire: Wire,
        contents: &[u8],
        shape: &Shape,
        place: Place,
        depth: usize,
    ) -> Result<Option<Value>, Malformed> {
        let plain = || -> Option<Value> {
            Some(match shape {
                Shape::Register { accepts } => {
                    let bytes = hold(Key::new(1), wire, contents).ok()?;
                    accepts(&bytes).then_some(Value::Register(bytes))?
                }
                Shape::Count => Value::Count(alone(wire, contents)?),
                Shape::Text => (wire == Wire::Bytes)
                    .then(|| Value::Text(Sequence::from_items(contents.to_vec())))?,
                Shape::Rich => Value::Rich(alone(wire, contents)?),
                Shape::Grid => Value::Grid(alone(wire, contents)?),
                Shape::Series { form, wire: item } => {
                    Value::Series(Sequence::from_items(load_series(wire, contents, *form, *item)?))
                }
                Shape::Map => Value::Map(
                    messages(wire, contents)?
                        .into_iter()
                        .map(|entry| fields::<2>(entry).map(|[key, value]| (key, value)))
                        .collect::<Option<_>>()?,
                ),
                Shape::Latest => Value::Latest(
                    messages(wire, contents)?
                        .into_iter()
                        .map(load_stamped)
                        .collect::<Option<BTreeMap<_, _>>>()?,
                ),
                Shape::List(_) => return None,
            })
        };
        let Shape::List(child) = shape else {
            return Ok(plain());
        };
        let Some(items) = messages(wire, contents) else {
            return Ok(None);
        };
        let layout = Layout::of(child());
        let mut ids = Vec::with_capacity(items.len());
        for (index, item) in items.into_iter().enumerate() {
            let (mut id, mut value) = (None, &[][..]);
            let mut reader = Reader::new(item);
            while !reader.is_empty() {
                match reader.raw_field().map_err(|_| Malformed)? {
                    (Key { id: 1, .. }, wire, contents) => id = alone(wire, contents),
                    (Key { id: 2, .. }, Wire::Message, contents) => value = contents,
                    (Key { critical: true, .. }, ..) => return Err(Malformed),
                    _ => {}
                }
            }
            let id = id
                .filter(|id| *id != ObjectId::ROOT && !self.objects.contains_key(id))
                .unwrap_or_else(|| self.derived(place, index));
            // Taken while what it holds loads, so nothing inside takes its id.
            self.objects.insert(id, Object::new(Some(place), Vec::new()));
            self.object(value, &layout, id, Some(place), depth + 1)?;
            ids.push(id);
        }
        Ok(Some(Value::List(Items::from_ids(ids))))
    }

    /// The id for an item stored without one, or with one already taken: derived from where the
    /// item sits, so every replica loading the same bytes gives it the same id and edits naming it
    /// land everywhere.
    fn derived(&self, place: Place, index: usize) -> ObjectId {
        let mut attempt = 0_u128;
        loop {
            let mut state = place.object.as_uuid().as_u128()
                ^ (u128::from(place.field) << 96)
                ^ ((index as u128) << 32)
                ^ attempt;
            state = mix(state);
            let id = ObjectId::from_uuid(Uuid::from_u128(state));
            if id != ObjectId::ROOT && !self.objects.contains_key(&id) {
                return id;
            }
            attempt += 1;
        }
    }
}

/// A series' items, each as `encode_item` gives it, from the list `series` wrote of items of
/// wire type `item`.
fn load_series(
    wire: Wire,
    contents: &[u8],
    form: ListForm,
    item: Wire,
) -> Option<Vec<Vec<u8>>> {
    if wire != form.wire() {
        return None;
    }
    let held = |contents: &[u8]| hold(Key::new(1), item, contents).ok();
    match form {
        ListForm::Items => {
            let mut items = listing(contents).filter(|items| items.wire == item)?;
            let mut out = Vec::new();
            while let Some(contents) = items.next()? {
                out.push(held(contents)?);
            }
            Some(out)
        }
        ListForm::Packed(number) => {
            let (&found, numbers) = contents.split_first()?;
            let items = numbers.chunks_exact(number.size());
            (found == number as u8 && items.remainder().is_empty())
                .then(|| items.map(held).collect())?
        }
        ListForm::Bytes => contents.chunks_exact(1).map(held).collect(),
    }
}

/// An entry of a `Latest` or a `LatestMap` (`latest::Written`): its key, stamp and value.
fn load_stamped(entry: &[u8]) -> Option<(Vec<u8>, Stamped)> {
    let [key, time, origin, value] = fields::<4>(entry)?;
    Some((
        key,
        Stamped {
            stamp: Stamp {
                time: decode(&time)?,
                origin: decode(&origin)?,
            },
            value: (!value.is_empty()).then_some(value),
        },
    ))
}

/// A bijective mix of 128 bits (xorshift-multiply rounds), spreading derived ids over the space.
fn mix(mut state: u128) -> u128 {
    for multiplier in [
        0x9e37_79b9_7f4a_7c15_f39c_c060_5ced_c835_u128,
        0xbf58_476d_1ce4_e5b9_94d0_49bb_1331_11eb_u128,
    ] {
        state ^= state >> 67;
        state = state.wrapping_mul(multiplier | 1);
    }
    state ^ (state >> 59)
}
