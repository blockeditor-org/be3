//! The document as its stored whole, one message of its root's fields, and back.
//!
//! Every value of a tree is held as bytes: a field of a message, numbered 1, as be-wasm-schema
//! encodes any value alone. So the bytes say what they are, and a field a newer build added is
//! written back as it was read.

use std::collections::{BTreeMap, HashMap, HashSet};

use be_wasm_schema::{
    Decode, Encode, Error, ErrorKind, Items as RawItems, Key, ListForm, MAX_DEPTH, Number, Reader,
    Wire, Writer,
};
use uuid::Uuid;

use crate::{
    Change, Encoded, Fields, Items, Kept, KeptField, Kind, Misread, Object, ObjectId, Place, SeqOp,
    Sequence, Shape, Tree, Value,
    latest::{Stamp, Stamped},
    marks,
    parts::Whole,
};

/// The deepest objects nest below the root, and the deepest a value one of their fields holds
/// nests messages and lists: together, with the three levels each object takes (its list, its
/// item and its fields) and the two a map's entry does, within the format's own `MAX_DEPTH`, so
/// whatever a document holds loads again and `references` walks it. An edit past either is
/// refused (`Tree::permits`), and a merge puts what it nested too deep further up
/// (`Tree::lift`).
pub(crate) const DEEPEST_OBJECTS: usize = 30;
const DEEPEST_VALUE: u32 = 32;
const _: () = assert!(1 + 3 * DEEPEST_OBJECTS as u32 + 2 + DEEPEST_VALUE <= MAX_DEPTH);

/// Encoding fails only for a value nested past `MAX_DEPTH`.
pub(crate) const ENCODES: &str = "a value nests as its type does";

/// `value` as the field it is stored as, whatever holds it: a register, a key, a map's value.
/// Nothing when it is what a missing field reads as.
pub(crate) fn encode<T: Encode>(value: &T) -> Encoded {
    let mut w = Writer::new();
    value.encode_field(Key::new(1), &mut w).expect(ENCODES);
    w.into_bytes().into()
}

pub(crate) fn decode<T: for<'a> Decode<'a>>(bytes: &[u8]) -> Result<T, Misread> {
    be_wasm_schema::decode_held(bytes).map_err(|error| Misread::of(&error))
}

/// `value` as an item that is there even when it holds nothing: what a `Latest` holds.
pub(crate) fn encode_item<T: Encode>(value: &T) -> Encoded {
    be_wasm_schema::encode(value).expect(ENCODES).into()
}

pub(crate) fn decode_item<T: for<'a> Decode<'a>>(bytes: &[u8]) -> Option<T> {
    be_wasm_schema::decode(bytes).ok()
}

/// `value` as a series' item, as `load_series` reads it back: a number at its type's width, as a
/// list packs it, and a message of only defaults as one that is empty.
pub(crate) fn encode_series_item<T: Encode>(value: &T) -> Encoded {
    let mut w = Writer::new();
    w.key(Key::new(1), T::WIRE);
    w.value(value).expect(ENCODES);
    let bytes = w.into_bytes();
    let (key, wire, contents) = held(&bytes).expect("the field just written");
    hold(key, wire, contents)
}

/// The one field `bytes` (as `encode` and `encode_item` give) holds, if any.
fn held(bytes: &[u8]) -> Option<(Key, Wire, &[u8])> {
    Reader::new(bytes).raw_field().ok()
}

/// A field as `encode` and `encode_item` give it.
fn hold(key: Key, wire: Wire, contents: &[u8]) -> Encoded {
    Encoded::field(Key { id: 1, ..key }, wire, contents)
}

/// Whether `bytes` are what `encode` gives of some value: nothing, or the one field, which walks
/// to its end and nests at most `DEEPEST_VALUE` levels. Told from the bytes alone, never from
/// whether their type reads them, so every replica takes or refuses them alike.
fn sound_field(bytes: &[u8]) -> bool {
    bytes.is_empty() || sound_item(bytes)
}

/// `sound_field` of an item, which is never nothing.
fn sound_item(bytes: &[u8]) -> bool {
    let mut reader = Reader::new(bytes);
    let Ok((key, wire, _)) = reader.raw_field() else {
        return false;
    };
    key == Key::new(1)
        && reader.is_empty()
        && match wire.nests() || wire.has_length() {
            true => be_wasm_schema::levels(bytes).is_ok_and(|levels| levels <= DEEPEST_VALUE),
            false => true,
        }
}

fn sound_stamped(stamped: &Stamped) -> bool {
    stamped.value.as_deref().is_none_or(sound_item)
}

fn sound_mark(value: &marks::Value) -> bool {
    match value {
        marks::Value::Other(_) => sound_field(&encode(value)),
        _ => true,
    }
}

/// Whether `items` can be a series' written as `form` and `wire` say.
fn sound_items<'a>(
    mut items: impl Iterator<Item = &'a Encoded>,
    form: ListForm,
    wire: Wire,
) -> bool {
    items.all(|item| {
        let Some((_, found, contents)) = held(item).filter(|_| sound_item(item)) else {
            return false;
        };
        // An empty message is written as nothing; a list of nothings is refused as it loads.
        let fits = found == wire || (found == Wire::Empty && wire == Wire::Message);
        fits && wire != Wire::Empty
            && match form {
                ListForm::Items => true,
                ListForm::Packed(number) => contents.len() == number.size(),
                ListForm::Bytes => contents.len() == 1,
            }
    })
}

/// Whether the bytes `change` puts in a document are such as saving one expects: what an edit
/// holds came from a peer, and is checked before any of it is applied. `shape` is that of the
/// field it changes. An insert's objects are `sound_objects`'s to check.
pub(crate) fn sound_change(change: &Change, shape: impl Fn() -> Option<Shape>) -> bool {
    match change {
        Change::Set { value, .. } | Change::SetIf { value, .. } => sound_field(value),
        Change::Move { placed, .. } => placed.values().all(|value| sound_field(value)),
        Change::Put { key, value, .. } | Change::PutIf { key, value, .. } => {
            sound_field(key) && value.as_deref().is_none_or(sound_field)
        }
        Change::Stamp { key, stamped, .. } => sound_field(key) && sound_stamped(stamped),
        Change::Mark { mark, .. } => mark.op.value.as_ref().is_none_or(sound_mark),
        Change::Series { op, .. } => match (op, shape()) {
            (
                SeqOp::Insert { items, .. }
                | SeqOp::Append { items, .. }
                | SeqOp::Undelete { items, .. }
                | SeqOp::Replace { items, .. }
                | SeqOp::Swap { items, .. },
                Some(Shape::Series { form, wire }),
            ) => sound_items(items.iter(), form, wire),
            (SeqOp::Delete { .. } | SeqOp::Move { .. }, _) => true,
            _ => false,
        },
        _ => true,
    }
}

/// Whether `value` is one saving a field of `shape` expects (`sound_change`).
fn sound(value: &Value, shape: &Shape) -> bool {
    match (value, shape) {
        (Value::Register(bytes), Shape::Register { .. }) => sound_field(bytes),
        (Value::Map(entries), Shape::Map { .. }) => entries
            .iter()
            .all(|(key, value)| sound_field(key) && sound_field(value)),
        (Value::Latest(entries), Shape::Latest) => entries
            .iter()
            .all(|(key, stamped)| sound_field(key) && sound_stamped(stamped)),
        (Value::Series(items), Shape::Series { form, wire }) => {
            sound_items(items.iter(), *form, *wire)
        }
        (Value::Rich(rich), Shape::Rich) => sound_rich(rich),
        (Value::Grid(cells), Shape::Grid) => cells.takes(cells.bounds()),
        (Value::Count(_), Shape::Count)
        | (Value::Text(_), Shape::Text)
        | (Value::List(_), Shape::List(_)) => true,
        _ => false,
    }
}

pub(crate) fn sound_rich(rich: &marks::Rich) -> bool {
    rich.marks
        .marks()
        .iter()
        .all(|mark| mark.op.value.as_ref().is_none_or(sound_mark))
}

/// Whether what was kept for a newer build in an object `depth` below the root can be written
/// back there.
pub(crate) fn kept_fits(kept: &Kept, depth: usize) -> bool {
    fits(kept, depth).is_ok()
}

/// `kept_fits`, or why not.
fn fits(kept: &Kept, depth: usize) -> Result<(), Misread> {
    for field in kept.fields.values() {
        let levels = be_wasm_schema::levels(&field.bytes)?;
        if 3 * depth as u32 + 1 + levels > MAX_DEPTH {
            return Err(Misread::Newer);
        }
    }
    Ok(())
}

/// Whether `objects`, an insert's, the first of them a `kind` put `depth` below the root, are
/// such as saving expects: every value sound, none nested too deep, each inside the first, and
/// what they keep for a newer build what loading them would keep.
pub(crate) fn sound_objects(
    kind: fn() -> Kind,
    objects: &[(ObjectId, Object)],
    depth: usize,
) -> bool {
    let by_id: HashMap<ObjectId, &Object> =
        objects.iter().map(|(id, object)| (*id, object)).collect();
    let Some((top, _)) = objects.first() else {
        return false;
    };
    let mut met = 0;
    let mut pending = vec![(vec![*top], kind, depth)];
    while let Some((ids, kind, depth)) = pending.pop() {
        if depth > DEEPEST_OBJECTS {
            return false;
        }
        let kind = kind();
        let blank = Fields::from((kind.blank)());
        for id in ids {
            let Some(object) = by_id.get(&id) else {
                return false;
            };
            met += 1;
            let as_loaded = |(id, field): (&u32, &KeptField)| {
                let mut reader = Reader::new(&field.bytes);
                let Ok((key, wire, contents)) = reader.raw_field() else {
                    return false;
                };
                let known = kind.properties.iter().position(|held| held.id == *id);
                key.id == 1
                    && reader.is_empty()
                    && match known {
                        Some(index) => {
                            let shape = &kind.properties[index].shape;
                            field.misread.is_some()
                                && object.fields.same_at(index, &blank)
                                && field.misread == misread(wire, contents, shape)
                        }
                        None => {
                            field.misread == key.critical.then_some(Misread::Newer)
                                && !kind.retired.contains(id)
                        }
                    }
            };
            if met > objects.len()
                || object.fields.len() > kind.properties.len()
                || object.kept.fields.contains_key(&0)
                || !object.kept.fields.iter().all(as_loaded)
                || !kept_fits(&object.kept, depth)
            {
                return false;
            }
            for (value, property) in object.fields.iter().zip(&kind.properties) {
                if !sound(value, &property.shape) {
                    return false;
                }
                if let (Value::List(items), Shape::List(child)) = (value, &property.shape)
                    && !items.is_empty()
                {
                    pending.push((items.ids(), *child, depth + 1));
                }
            }
        }
    }
    met == objects.len()
}

/// Holds `object`'s field `index` as loading what is saved of it would when it is a register whose
/// type does not read what it was set to: blank, with what it was set to kept.
pub(crate) fn keep_unread(object: &mut Object, index: usize, kind: &Kind) {
    let (Some(Value::Register(bytes)), Some(property)) =
        (object.fields.get(index), kind.properties.get(index))
    else {
        return;
    };
    let Shape::Register { accepts, .. } = property.shape else {
        return;
    };
    let Err(misread) = accepts(bytes) else {
        return;
    };
    let key = Key::flagged(1, property.critical, false);
    if let Some((_, wire, contents)) = held(bytes) {
        let bytes = hold(key, wire, contents);
        object.kept.fields.insert(
            property.id,
            KeptField {
                bytes,
                misread: Some(misread),
            },
        );
        object.fields.set(index, (kind.blank)().swap_remove(index));
    }
}

/// The field `bytes` holds, as the field `key` names.
fn rekeyed(bytes: &[u8], key: Key, w: &mut Writer) {
    if let Some((_, wire, contents)) = held(bytes) {
        w.raw_field(key, wire, contents);
    }
}

/// `contents`, a value of wire type `wire`, as a `T` alone.
fn alone<T: for<'a> Decode<'a>>(wire: Wire, contents: &[u8]) -> Result<T, Misread> {
    be_wasm_schema::decode_raw(wire, contents).map_err(|error| Misread::of(&error))
}

/// A kind's fields as they are written: by id.
struct Layout {
    kind: Kind,
    blank: Fields,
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
            blank: (kind.blank)().into(),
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

/// The document as its root's type encodes: a message of its root's fields.
pub(crate) fn document(tree: &Tree, kind: Kind) -> Result<Vec<u8>, Error> {
    let mut w = Writer::new();
    w.message(Key::new(1), |w| root(tree, kind, w))?;
    Ok(w.into_bytes())
}

/// The fields of the document's root.
pub(crate) fn root(tree: &Tree, kind: Kind, w: &mut Writer) -> Result<(), Error> {
    object(tree, ObjectId::ROOT, &Layout::of(kind), 0, w)
}

/// An object's fields by id, those still blank left out, among what was kept for a newer build.
fn object(
    tree: &Tree,
    id: ObjectId,
    layout: &Layout,
    depth: usize,
    w: &mut Writer,
) -> Result<(), Error> {
    if depth > DEEPEST_OBJECTS {
        return Err(ErrorKind::TooDeep.into());
    }
    let Some(held) = tree.object(id) else {
        return Ok(());
    };
    let mut kept = held.kept.fields.iter().peekable();
    for (id, index) in &layout.by_id {
        while let Some((below, field)) = kept.next_if(|(kept, _)| *kept < id) {
            keep(*below, field, w);
        }
        let own = kept.next_if(|(kept, _)| *kept == id);
        let property = &layout.kind.properties[*index];
        match held.fields.get(*index) {
            Some(value) if !held.fields.same_at(*index, &layout.blank) => {
                let key = Key::flagged(*id, property.critical, false);
                field(tree, value, &property.shape, key, depth, w)?;
            }
            // What this build could not read stays as it was until it is written over.
            _ => {
                if let Some((id, field)) = own {
                    keep(*id, field, w);
                }
            }
        }
    }
    kept.for_each(|(id, field)| keep(*id, field, w));
    Ok(())
}

fn keep(id: u32, field: &KeptField, w: &mut Writer) {
    if let Some((key, wire, contents)) = held(&field.bytes) {
        w.raw_field(Key { id, ..key }, wire, contents);
    }
}

fn field(
    tree: &Tree,
    value: &Value,
    shape: &Shape,
    key: Key,
    depth: usize,
    w: &mut Writer,
) -> Result<(), Error> {
    match value {
        Value::Register(bytes) => {
            rekeyed(bytes, key, w);
            Ok(())
        }
        Value::Count(count) => w.field(key, count),
        Value::Text(sequence) => {
            w.raw_field(key, Wire::Bytes, &sequence.items());
            Ok(())
        }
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
            out.list_header(Wire::Message, items.len());
            for id in items.iter() {
                let mut fields = Writer::new();
                object(tree, *id, &layout, depth + 1, &mut fields)?;
                let fields = fields.into_bytes();
                out.length(Wire::Message, |w| {
                    w.field(Key::new(1), id)?;
                    if !fields.is_empty() {
                        w.raw_field(Key::new(2), Wire::Message, &fields);
                    }
                    Ok(())
                })?;
            }
            w.raw_field(key, Wire::List, &out.into_bytes());
            Ok(())
        }
        Value::Map(entries) => list(entries.iter(), key, w, |(key, value), w| {
            w.bytes(key);
            rekeyed(value, Key::new(2), w);
            Ok(())
        }),
        Value::Latest(entries) => list(entries.iter(), key, w, |(key, stamped), w| {
            w.bytes(key);
            stamped.stamp.time.encode_field(Key::new(2), w)?;
            stamped.stamp.origin.encode_field(Key::new(3), w)?;
            if let Some(value) = &stamped.value {
                rekeyed(value, Key::new(4), w);
            }
            Ok(())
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
        w.list_header(Wire::Message, entries.len());
        for entry in entries {
            w.length(Wire::Message, |w| write(entry, w))?;
        }
        Ok(())
    })
    .map(drop)
}

/// A series as a list of its items, or their packed numbers or bytes when they are those.
fn series(items: &Sequence<Encoded>, shape: &Shape, key: Key, w: &mut Writer) -> Result<(), Error> {
    let Shape::Series { form, wire } = shape else {
        return Ok(());
    };
    w.key(key, form.wire());
    w.length(form.wire(), |w| {
        match form {
            ListForm::Items => w.list_header(*wire, items.len()),
            ListForm::Packed(number) => w.bytes(&[*number as u8]),
            ListForm::Bytes => {}
        }
        for item in items.iter() {
            let contents = held(item).map_or(&[][..], |(.., contents)| contents);
            match form {
                ListForm::Items => w.raw_value(*wire, contents),
                ListForm::Packed(_) | ListForm::Bytes => w.bytes(contents),
            }
        }
        Ok(())
    })
    .map(drop)
}

/// A document from its stored whole (`document`).
pub(crate) fn load(whole: &Whole, kind: Kind) -> Result<Tree, Misread> {
    let levels = Some(whole.levels);
    match be_wasm_schema::Value::outermost(&whole.bytes)? {
        be_wasm_schema::Value::Message(fields) => load_root(fields.bytes, levels, kind),
        be_wasm_schema::Value::Empty => load_root(&[], levels, kind),
        _ => Err(Misread::Damaged),
    }
}

/// A document from the fields of its root, and the most `levels` of its values (`Whole`) where it
/// was walked.
pub(crate) fn load_root(fields: &[u8], levels: Option<u32>, kind: Kind) -> Result<Tree, Misread> {
    let mut loading = Loading {
        shallow: levels.is_some_and(|levels| levels <= DEEPEST_VALUE),
        ..Loading::default()
    };
    loading.object(fields, &Layout::of(kind), ObjectId::ROOT, None, 0)?;
    Ok(Tree::from_objects(loading.objects))
}

#[derive(Default)]
struct Loading {
    /// In the order the bytes hold them.
    objects: Vec<(ObjectId, Object)>,
    taken: HashSet<ObjectId>,
    /// Which fields of the objects being read were given.
    seen: Vec<bool>,
    /// Whether every value in the bytes was walked and nests no deeper than `DEEPEST_VALUE`, so
    /// none is walked again on its own. One answer for the whole document, whose objects take
    /// three levels each: objects some ten deep, or one value too deep, have all of it walked
    /// again, a fifth to a third more than the load takes without.
    shallow: bool,
}

/// The items of a list of messages, each its fields' bytes.
fn messages(wire: Wire, contents: &[u8]) -> Result<Vec<&[u8]>, Misread> {
    listing(wire, contents, Wire::Message)?.collect()
}

/// Up to how many entries a map is built by putting one after another in it, which allocates only
/// the one node they fit: a document may hold many small maps. More are collected, which sorts
/// them first and fills each node.
const FEW: usize = 11;

/// The entries of a map, each as `read` gives it. Refused when one is unreadable, or a key is
/// given twice.
fn entries<T>(
    wire: Wire,
    contents: &[u8],
    read: impl Fn(&[u8]) -> Result<(Encoded, T), Misread>,
) -> Result<BTreeMap<Encoded, T>, Misread> {
    let items = listing(wire, contents, Wire::Message)?;
    let count = items.left;
    let read = items.map(|item| read(item?));
    let entries: BTreeMap<_, _> = match count <= FEW {
        true => {
            let mut entries = BTreeMap::new();
            for entry in read {
                let (key, value) = entry?;
                entries.insert(key, value);
            }
            entries
        }
        false => read.collect::<Result<_, Misread>>()?,
    };
    (entries.len() == count)
        .then_some(entries)
        .ok_or(Misread::Damaged)
}

/// Reads a list's contents item by item.
struct Listing<'a> {
    reader: Reader<'a>,
    wire: Wire,
    left: usize,
}

/// The items of a list of `item`, a value of type `wire`.
fn listing(wire: Wire, contents: &[u8], item: Wire) -> Result<Listing<'_>, Misread> {
    if wire != Wire::List {
        return Err(Misread::Damaged);
    }
    let items = RawItems::of(contents)?;
    if items.wire != item {
        return Err(Misread::Damaged);
    }
    Ok(Listing {
        reader: Reader::new(items.bytes),
        wire: items.wire,
        left: items.count,
    })
}

impl<'a> Iterator for Listing<'a> {
    type Item = Result<&'a [u8], Misread>;

    /// The next item, `None` after the last, refused when what is left is no list.
    fn next(&mut self) -> Option<Self::Item> {
        // Also refuses items that take no bytes, of which a few bytes could claim billions.
        if (self.left == 0) != self.reader.is_empty() {
            return Some(Err(Misread::Damaged));
        }
        self.left = self.left.checked_sub(1)?;
        Some(self.reader.raw_value(self.wire).map_err(Misread::from))
    }
}

/// A message's fields by id, each as `encode` gives it, keeping only `N` first ids. Refused when
/// one is given twice, or another must be understood.
fn fields<const N: usize>(message: &[u8]) -> Result<[Encoded; N], Misread> {
    let mut out: [Encoded; N] = std::array::from_fn(|_| Encoded::default());
    let mut reader = Reader::new(message);
    while !reader.is_empty() {
        let (key, wire, contents) = reader.raw_field()?;
        match (key.id as usize)
            .checked_sub(1)
            .and_then(|slot| out.get_mut(slot))
        {
            Some(slot) if !slot.is_empty() => return Err(Misread::Damaged),
            Some(slot) => *slot = hold(Key::new(1), wire, contents),
            None if key.critical => return Err(Misread::Newer),
            None => {}
        }
    }
    Ok(out)
}

/// The value of a field of `shape`, but for a list of objects, or why this build cannot read it.
fn plain(wire: Wire, contents: &[u8], shape: &Shape) -> Result<Value, Misread> {
    Ok(match shape {
        Shape::Register { accepts, .. } => {
            let bytes = hold(Key::new(1), wire, contents);
            accepts(&bytes)?;
            Value::Register(bytes)
        }
        Shape::Count => Value::Count(alone(wire, contents)?),
        Shape::Text => (wire == Wire::Bytes)
            .then(|| Value::Text(Box::new(Sequence::from_items(contents.to_vec()))))
            .ok_or(Misread::Damaged)?,
        Shape::Rich => Value::Rich(Box::new(alone(wire, contents)?)),
        Shape::Grid => Value::Grid(alone(wire, contents)?),
        Shape::Series { form, wire: item } => Value::Series(Box::new(Sequence::from_items(
            load_series(wire, contents, *form, *item)?,
        ))),
        // An entry its type does not read is held as it is (`Map::unread`).
        Shape::Map { .. } => Value::Map(entries(wire, contents, |entry| {
            fields::<2>(entry).map(|[key, value]| (key, value))
        })?),
        Shape::Latest => Value::Latest(entries(wire, contents, load_stamped)?),
        Shape::List(_) => return Err(Misread::Damaged),
    })
}

/// Why this build does not read a stored field of `shape`, if it does not.
fn misread(wire: Wire, contents: &[u8], shape: &Shape) -> Option<Misread> {
    match shape {
        Shape::List(_) => messages(wire, contents).err(),
        _ => plain(wire, contents, shape).err(),
    }
}

impl Loading {
    fn object(
        &mut self,
        message: &[u8],
        layout: &Layout,
        id: ObjectId,
        parent: Option<Place>,
        depth: usize,
    ) -> Result<(), Misread> {
        if depth > DEEPEST_OBJECTS {
            return Err(Misread::Newer);
        }
        let mut fields = layout.blank.clone();
        let mut kept = Kept::default();
        // This object's stretch of `seen`, gone again once its fields are read.
        let seen = self.seen.len();
        self.seen.resize(seen + fields.len(), false);
        let mut reader = Reader::new(message);
        while !reader.is_empty() {
            let (key, wire, contents) = reader.raw_field()?;
            if layout.kind.retired.contains(&key.id) {
                continue;
            }
            let index = layout.index(key.id);
            if let Some(index) = index
                && std::mem::replace(&mut self.seen[seen + index], true)
            {
                return Err(Misread::Damaged);
            }
            let misread = match index {
                Some(index) => {
                    let field = u16::try_from(index).map_err(|_| Misread::Damaged)?;
                    let place = Place { object: id, field };
                    let shape = &layout.kind.properties[index].shape;
                    match self.field(wire, contents, shape, place, depth)? {
                        Ok(value) => {
                            fields.set(index, value);
                            continue;
                        }
                        Err(misread) => Some(misread),
                    }
                }
                None => key.critical.then_some(Misread::Newer),
            };
            let field = KeptField {
                bytes: hold(key, wire, contents),
                misread,
            };
            if kept.fields.insert(key.id, field).is_some() {
                return Err(Misread::Damaged);
            }
        }
        self.seen.truncate(seen);
        debug_assert!(!self.shallow || fits(&kept, depth).is_ok());
        if !self.shallow {
            fits(&kept, depth)?;
        }
        let object = Object {
            parent,
            fields,
            kept,
        };
        self.objects.push((id, object));
        Ok(())
    }

    /// A field's value, or why it is not one this build can read. What cannot be written back
    /// fails the whole document.
    fn field(
        &mut self,
        wire: Wire,
        contents: &[u8],
        shape: &Shape,
        place: Place,
        depth: usize,
    ) -> Result<Result<Value, Misread>, Misread> {
        let Shape::List(child) = shape else {
            let value = plain(wire, contents, shape);
            return match value
                .as_ref()
                .map_or(true, |value| self.sound(value, shape))
            {
                true => Ok(value),
                // Too deep, unless it does not even walk.
                false => be_wasm_schema::levels(&hold(Key::new(1), wire, contents))
                    .map_or_else(|error| Err(error.into()), |_| Err(Misread::Newer)),
            };
        };
        let items = match messages(wire, contents) {
            Ok(items) => items,
            Err(why) => return Ok(Err(why)),
        };
        let layout = Layout::of(child());
        let mut ids = Vec::with_capacity(items.len());
        for (index, item) in items.into_iter().enumerate() {
            let (mut id, mut value) = (None, None);
            let mut identified = false;
            let mut reader = Reader::new(item);
            while !reader.is_empty() {
                match reader.raw_field()? {
                    (Key { id: 1, .. }, wire, contents) if !identified => {
                        identified = true;
                        id = alone(wire, contents).ok();
                    }
                    (Key { id: 2, .. }, Wire::Message | Wire::Empty, contents)
                        if value.is_none() =>
                    {
                        value = Some(contents);
                    }
                    (Key { id: 1 | 2, .. }, ..) => return Err(Misread::Damaged),
                    (Key { critical: true, .. }, ..) => return Err(Misread::Newer),
                    _ => {}
                }
            }
            let id = id
                .filter(|id| *id != ObjectId::ROOT && !self.taken.contains(id))
                .unwrap_or_else(|| self.derived(place, index));
            // Taken while what it holds loads, so nothing inside takes its id.
            self.taken.insert(id);
            self.object(
                value.unwrap_or_default(),
                &layout,
                id,
                Some(place),
                depth + 1,
            )?;
            ids.push(id);
        }
        Ok(Ok(Value::List(Box::new(Items::from_distinct(ids)))))
    }

    /// `sound` of a value just loaded, which is one of its shape: what is left to tell is that what
    /// it holds as bytes walks, and what no walk tells.
    fn sound(&self, value: &Value, shape: &Shape) -> bool {
        let told = self.shallow && !matches!(value, Value::Rich(_) | Value::Grid(_));
        debug_assert!(!told || sound(value, shape));
        told || sound(value, shape)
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
            if id != ObjectId::ROOT && !self.taken.contains(&id) {
                return id;
            }
            attempt += 1;
        }
    }
}

/// A series' items, each as `encode_series_item` gives it, from the list `series` wrote of items of
/// wire type `item`.
fn load_series(
    wire: Wire,
    contents: &[u8],
    form: ListForm,
    item: Wire,
) -> Result<Vec<Encoded>, Misread> {
    if wire != form.wire() {
        return Err(Misread::Damaged);
    }
    let held = |contents: &[u8]| hold(Key::new(1), item, contents);
    match form {
        ListForm::Items => {
            let items = listing(wire, contents, item)?;
            // Each takes a byte at least, or the list is refused, whatever it claims to hold.
            let mut out = Vec::with_capacity(items.left.min(contents.len()));
            for contents in items {
                out.push(held(contents?));
            }
            Ok(out)
        }
        ListForm::Packed(number) => {
            let (&found, numbers) = contents.split_first().ok_or(Misread::Damaged)?;
            let found = Number::of(found).ok_or(Misread::Newer)?;
            let items = numbers.chunks_exact(found.size());
            if !items.remainder().is_empty() {
                return Err(Misread::Damaged);
            }
            if found == number {
                Ok(items.map(held).collect())
            } else if number.widens(found) {
                let wide = items.map(|item| held(&number.widened(found, item)));
                Ok(wide.collect())
            } else {
                let expected = number;
                Err(Error::new(ErrorKind::Number { expected, found }).into())
            }
        }
        ListForm::Bytes => Ok(contents.chunks_exact(1).map(held).collect()),
    }
}

/// An entry of a `Latest` or a `LatestMap` (`latest::Written`): its key, stamp and value.
fn load_stamped(entry: &[u8]) -> Result<(Encoded, Stamped), Misread> {
    let [key, time, origin, value] = fields::<4>(entry)?;
    Ok((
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
