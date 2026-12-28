use std::{
    collections::{BTreeMap, HashMap, HashSet},
    ops::Deref,
};

use be_wasm_schema::{Decode, Describer, Encode, Reference, Via, Wire, Writer};
use uuid::Uuid;

use crate::{ObjectId, Tree, Value};

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct BlockRef(pub Uuid);

impl Deref for BlockRef {
    type Target = Uuid;

    fn deref(&self) -> &Uuid {
        &self.0
    }
}

impl From<Uuid> for BlockRef {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

impl From<BlockRef> for Uuid {
    fn from(block: BlockRef) -> Self {
        block.0
    }
}

/// As a `Reference`, which `be_wasm_schema::references` finds in any value.
impl Encode for BlockRef {
    const WIRE: Wire = Wire::Reference;
    const FROZEN: bool = true;

    fn encode(&self, w: &mut Writer) -> Result<(), be_wasm_schema::Error> {
        Reference::from(self.0).encode(w)
    }

    fn describe(d: &mut Describer) -> be_wasm_schema::Shape {
        Reference::describe(d)
    }

    fn examples(depth: u32) -> Vec<Self> {
        Reference::examples(depth)
            .into_iter()
            .map(|reference| Self(reference.into()))
            .collect()
    }
}

impl<'de> Decode<'de> for BlockRef {
    fn decode(value: be_wasm_schema::Value<'de>) -> Result<Self, be_wasm_schema::Error> {
        Reference::decode(value).map(|reference| Self(reference.into()))
    }
}

/// `#[schema(with = BlockRef)]` on a field that holds a referenced block's id plain.
impl Via<Uuid> for BlockRef {
    fn to(id: &Uuid) -> Result<Self, be_wasm_schema::Error> {
        Ok(Self(*id))
    }

    fn into_value(self) -> Result<Uuid, be_wasm_schema::Error> {
        Ok(self.0)
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Index {
    held: HashMap<ObjectId, BTreeMap<u16, Vec<Uuid>>>,
    counts: HashMap<Uuid, usize>,
    order: Vec<Uuid>,
}

const KEPT: u16 = u16::MAX;

impl Index {
    pub(crate) fn build(tree: &Tree) -> Self {
        let mut index = Self::default();
        let mut found = Vec::new();
        index.visit(tree, ObjectId::ROOT, &mut found);
        let mut seen = HashSet::new();
        index.order = found.into_iter().filter(|id| seen.insert(*id)).collect();
        index
    }

    fn visit(&mut self, tree: &Tree, id: ObjectId, found: &mut Vec<Uuid>) {
        let Some(object) = tree.object(id) else {
            return;
        };
        let mut slots = BTreeMap::new();
        {
            for (slot, value) in object.fields.iter().enumerate() {
                match value {
                    Value::List(items) => {
                        for child in items.iter() {
                            self.visit(tree, *child, found);
                        }
                    }
                    value => {
                        let mut own = Vec::new();
                        walk_value(value, &mut own);
                        found.extend_from_slice(&own);
                        if let Ok(slot) = u16::try_from(slot) {
                            slots.insert(slot, own);
                        }
                    }
                }
            }
        }
        let mut kept = Vec::new();
        for held in object.kept.fields.values() {
            walk_bytes(&held.bytes, &mut kept);
        }
        found.extend_from_slice(&kept);
        slots.insert(KEPT, kept);
        for (slot, own) in slots {
            let own = distinct(own);
            for held in &own {
                *self.counts.entry(*held).or_default() += 1;
            }
            if !own.is_empty() {
                self.held.entry(id).or_default().insert(slot, own);
            }
        }
    }

    pub(crate) fn ids(&self) -> Vec<Uuid> {
        self.order.clone()
    }

    /// The objects that hold a reference to `block` themselves, in no order.
    pub(crate) fn holders(&self, block: Uuid) -> impl Iterator<Item = ObjectId> {
        (self.held.iter())
            .filter(move |(_, slots)| slots.values().any(|held| held.contains(&block)))
            .map(|(id, _)| *id)
    }

    pub(crate) fn refresh(&mut self, tree: &Tree, id: ObjectId) {
        let slots: Vec<u16> = self
            .held
            .get(&id)
            .map(|slots| slots.keys().copied().collect())
            .unwrap_or_default();
        for slot in slots {
            self.set(id, slot, Vec::new());
        }
        let Some(object) = tree.object(id) else {
            return;
        };
        let count = u16::try_from(object.fields.len()).unwrap_or(KEPT);
        for slot in 0..count {
            self.refresh_field(tree, id, slot);
        }
        let mut kept = Vec::new();
        for held in object.kept.fields.values() {
            walk_bytes(&held.bytes, &mut kept);
        }
        self.set(id, KEPT, kept);
    }

    pub(crate) fn refresh_field(&mut self, tree: &Tree, id: ObjectId, field: u16) {
        let mut found = Vec::new();
        if let Some(object) = tree.object(id)
            && let Some(value) = object.fields.get(usize::from(field))
        {
            walk_value(value, &mut found);
        }
        self.set(id, field, found);
    }

    pub(crate) fn add(&mut self, tree: &Tree, id: ObjectId, field: u16, items: &[crate::Encoded]) {
        if !tree.contains(id) {
            return;
        }
        let mut found = Vec::new();
        for item in items {
            walk_bytes(item, &mut found);
        }
        if found.is_empty() {
            return;
        }
        let mut held = self
            .held
            .get(&id)
            .and_then(|slots| slots.get(&field))
            .cloned()
            .unwrap_or_default();
        held.extend(found);
        self.set(id, field, held);
    }

    fn set(&mut self, id: ObjectId, slot: u16, found: Vec<Uuid>) {
        let gone = self
            .held
            .get_mut(&id)
            .and_then(|slots| slots.remove(&slot))
            .unwrap_or_default();
        if self.held.get(&id).is_some_and(BTreeMap::is_empty) {
            self.held.remove(&id);
        }
        if found.is_empty() && gone.is_empty() {
            return;
        }
        for gone in gone {
            let Some(count) = self.counts.get_mut(&gone) else {
                continue;
            };
            *count -= 1;
            if *count == 0 {
                self.counts.remove(&gone);
                self.order.retain(|held| *held != gone);
            }
        }
        let found = distinct(found);
        for added in &found {
            let count = self.counts.entry(*added).or_default();
            if *count == 0 {
                self.order.push(*added);
            }
            *count += 1;
        }
        if !found.is_empty() {
            self.held.entry(id).or_default().insert(slot, found);
        }
    }
}

pub(crate) fn distinct(found: Vec<Uuid>) -> Vec<Uuid> {
    let mut seen = HashSet::new();
    found.into_iter().filter(|id| seen.insert(*id)).collect()
}

fn walk_value(value: &Value, found: &mut Vec<Uuid>) {
    any_bytes(value, |bytes| {
        walk_bytes(bytes, found);
        false
    });
}

/// Whether `is` any of the encoded values `value` holds itself.
fn any_bytes(value: &Value, mut is: impl FnMut(&[u8]) -> bool) -> bool {
    match value {
        Value::Register(held) => is(held),
        Value::Map(entries) => entries.iter().any(|(key, value)| is(key) || is(value)),
        Value::Latest(entries) => entries
            .iter()
            .any(|(key, stamped)| is(key) || stamped.value.as_ref().is_some_and(|value| is(value))),
        Value::Series(items) => items.iter().any(|item| is(item)),
        Value::List(_) | Value::Count(_) | Value::Grid(_) | Value::Text(_) | Value::Rich(_) => {
            false
        }
    }
}

pub(crate) fn mentions(value: &Value, id: Uuid) -> bool {
    any_bytes(value, |bytes| {
        (bytes.windows(16)).any(|window| window.first_chunk() == Some(id.as_bytes()))
    })
}

/// Whether an encoded value references `block`.
pub(crate) fn names(bytes: &[u8], block: Uuid) -> bool {
    let mut found = Vec::new();
    walk_bytes(bytes, &mut found);
    found.contains(&block)
}

/// Whether an encoded value references nothing but `block`.
pub(crate) fn names_only(bytes: &[u8], block: Uuid) -> bool {
    let mut found = Vec::new();
    walk_bytes(bytes, &mut found);
    found.iter().all(|found| *found == block)
}

fn walk_bytes(bytes: &[u8], found: &mut Vec<Uuid>) {
    let references = be_wasm_schema::references(bytes).unwrap_or_default();
    found.extend(references.into_iter().map(Uuid::from));
}

/// The blocks a value references, each once: `bytes` as be-wasm-schema encodes it.
pub(crate) fn within(bytes: &[u8]) -> Vec<Uuid> {
    let references = be_wasm_schema::references(bytes).unwrap_or_default();
    distinct(references.into_iter().map(Uuid::from).collect())
}
