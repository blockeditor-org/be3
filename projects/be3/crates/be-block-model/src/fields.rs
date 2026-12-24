use std::borrow::Cow;
use std::ops::Index;
use std::sync::Arc;

use be_wasm_schema::{Decode, Describer, Encode, Error, Wire, Writer};

use crate::{Field, Value};

/// An object's fields, in its kind's order. Its copies share them, and each of them, until one
/// changes: a document of many objects is held several times over, and most fields of most
/// objects are as blank as their kind's.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Fields(Arc<[Arc<Value>]>);

impl Fields {
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Value> + ExactSizeIterator {
        self.0.iter().map(|value| &**value)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&Value> {
        self.0.get(index).map(|value| &**value)
    }

    pub(crate) fn get_mut(&mut self, index: usize) -> Option<&mut Value> {
        self.get(index)?;
        Arc::make_mut(&mut self.0).get_mut(index).map(Arc::make_mut)
    }

    /// Makes the field at `index` `value`: false when there is none.
    pub(crate) fn set(&mut self, index: usize, value: Value) -> bool {
        self.put(index, Arc::new(value))
    }

    /// Shares the field at `index` with `from`.
    pub(crate) fn share(&mut self, index: usize, from: &Self) -> bool {
        match (self.0.get(index), from.0.get(index)) {
            (Some(held), Some(value)) if Arc::ptr_eq(held, value) => true,
            (_, Some(value)) => self.put(index, value.clone()),
            (_, None) => false,
        }
    }

    fn put(&mut self, index: usize, value: Arc<Value>) -> bool {
        if index >= self.len() {
            return false;
        }
        Arc::make_mut(&mut self.0)[index] = value;
        true
    }

    /// What an `F` at `index` is read from: a blank one where nothing of its shape is held.
    pub fn read_as<F: Field>(fields: Option<&Self>, index: usize) -> Cow<'_, Value> {
        fields
            .and_then(|fields| fields.get(index))
            .filter(|value| F::shape().holds(value))
            .map_or_else(|| Cow::Owned(F::blank()), Cow::Borrowed)
    }

    /// Whether both hold the same at `index`, known without a comparison of what they share.
    pub(crate) fn same_at(&self, index: usize, other: &Self) -> bool {
        self.0.get(index) == other.0.get(index)
    }

    /// Whether both share the field at `index`, so that neither changed it.
    pub(crate) fn shares(&self, index: usize, other: &Self) -> bool {
        self.0
            .get(index)
            .zip(other.0.get(index))
            .is_some_and(|(held, other)| Arc::ptr_eq(held, other))
    }

    /// Each field as `change` has it, one it has nothing for left as it is.
    pub(crate) fn mapped(&self, mut change: impl FnMut(usize, &Value) -> Option<Value>) -> Self {
        Self(
            self.0
                .iter()
                .enumerate()
                .map(|(index, value)| change(index, value).map_or_else(|| value.clone(), Arc::new))
                .collect(),
        )
    }
}

impl Encode for Fields {
    const WIRE: Wire = <Arc<[Arc<Value>]> as Encode>::WIRE;
    const FROZEN: bool = <Arc<[Arc<Value>]> as Encode>::FROZEN;

    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        self.0.encode(w)
    }

    fn describe(d: &mut Describer) -> be_wasm_schema::Shape {
        <Arc<[Arc<Value>]>>::describe(d)
    }

    fn examples(depth: u32) -> Vec<Self> {
        <Arc<[Arc<Value>]>>::examples(depth)
            .into_iter()
            .map(Self)
            .collect()
    }

    fn is_absent(&self) -> bool {
        self.is_empty()
    }
}

impl<'de> Decode<'de> for Fields {
    const OPTIONAL: bool = true;

    fn decode(value: be_wasm_schema::Value<'de>) -> Result<Self, Error> {
        <Arc<[Arc<Value>]>>::decode(value).map(Self)
    }

    fn absent() -> Option<Self> {
        Some(Vec::new().into())
    }
}

impl From<Vec<Value>> for Fields {
    fn from(values: Vec<Value>) -> Self {
        Self(values.into_iter().map(Arc::new).collect())
    }
}

impl Index<usize> for Fields {
    type Output = Value;

    fn index(&self, index: usize) -> &Value {
        &self.0[index]
    }
}
