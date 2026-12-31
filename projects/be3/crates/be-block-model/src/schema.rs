//! What a `Model` is made of (`Kind`), and its bytes as the derive gives them to
//! be-wasm-schema: a model is a `Schema` type, whose `Encode` and `Decode` go through a tree.

use std::collections::BTreeMap;

use be_wasm_schema::{Decode, Describer, Encode, Error, ErrorKind, ListForm, Reader, Wire, Writer};

use crate::{Field, Misread, Model, ObjectId, Reading, Tree, Value, stored};

#[doc(hidden)]
pub use be_wasm_schema;

pub struct Kind {
    /// The type's path, which tells one kind of object from another.
    pub name: &'static str,
    pub blank: fn() -> Vec<Value>,
    pub properties: Vec<Property>,
    /// The ids of the fields it no longer has, skipped when read.
    pub retired: Vec<u32>,
}

impl Kind {
    /// The places of its `Placed` fields.
    pub(crate) fn placed(&self) -> Vec<u16> {
        self.fields_that(|shape| matches!(shape, Shape::Register { placed: true, .. }))
    }

    /// The places of its lists of objects of its own kind.
    pub(crate) fn nesting(&self) -> Vec<u16> {
        self.fields_that(|shape| matches!(shape, Shape::List(item) if item().name == self.name))
    }

    fn fields_that(&self, is: impl Fn(&Shape) -> bool) -> Vec<u16> {
        (self.properties.iter().zip(0..))
            .filter(|(property, _)| is(&property.shape))
            .map(|(_, field)| field)
            .collect()
    }

    /// The ids of the fields of this kind of object and of each kind it holds, in the order a
    /// `Place` or a `Change` counts them.
    pub(crate) fn places(self) -> String {
        let mut places = BTreeMap::new();
        let mut pending = vec![self];
        while let Some(kind) = pending.pop() {
            if places.contains_key(kind.name) {
                continue;
            }
            pending.extend(kind.properties.iter().filter_map(|held| match held.shape {
                Shape::List(item) => Some(item()),
                _ => None,
            }));
            let ids: Vec<u32> = kind.properties.iter().map(|held| held.id).collect();
            places.insert(kind.name, ids);
        }
        (places.iter())
            .map(|(name, ids)| format!("{name} {ids:?}\n"))
            .collect()
    }
}

pub struct Property {
    /// The field's id in the stored form, from the crate's `schema.lock`.
    pub id: u32,
    /// `#[schema(critical)]`: a build that does not know the field locks the object it is set
    /// in.
    pub critical: bool,
    /// On a `List` (`#[model(merge_appends)]`): an offline merge keeps theirs (the published
    /// head) as it is and puts the items only ours added after all of it, in our order, rather
    /// than after the sibling each was inserted after. For lists that grow at the end, such as
    /// a chat's messages: what others have already seen stays put, and neither side's run is
    /// interleaved with the other's.
    pub merge_appends: bool,
    pub shape: Shape,
}

/// Why a type does not read an encoded value, if it does not.
pub type Accepts = fn(&[u8]) -> Result<(), Misread>;

/// Why a map does not read an entry's encoded key and value, if it does not.
pub type AcceptsEntry = fn(&[u8], &[u8]) -> Result<(), Misread>;

pub enum Shape {
    Register {
        /// Why the field's type does not read a value, if it does not.
        accepts: Accepts,
        /// A `Placed`: its value means something only in the list the object is in.
        placed: bool,
    },
    Count,
    Text,
    Rich,
    List(fn() -> Kind),
    Map {
        /// Why its types do not read an entry's key and value, if they do not.
        accepts: AcceptsEntry,
    },
    Grid,
    Latest,
    /// How a list of its items is written, and the wire type of one.
    Series {
        form: ListForm,
        wire: Wire,
    },
}

impl Shape {
    /// Whether `value` is of the kind a field of this shape holds.
    pub(crate) fn holds(&self, value: &Value) -> bool {
        matches!(
            (self, value),
            (Self::Register { .. }, Value::Register(_))
                | (Self::Count, Value::Count(_))
                | (Self::Text, Value::Text(_))
                | (Self::Rich, Value::Rich(_))
                | (Self::List(_), Value::List(_))
                | (Self::Map { .. }, Value::Map(_))
                | (Self::Grid, Value::Grid(_))
                | (Self::Latest, Value::Latest(_))
                | (Self::Series { .. }, Value::Series(_))
        )
    }
}

pub(crate) fn accepts<T: for<'a> Decode<'a>>(bytes: &[u8]) -> Result<(), Misread> {
    stored::decode::<T>(bytes).map(drop)
}

pub(crate) fn accepts_entry<K, V>(key: &[u8], value: &[u8]) -> Result<(), Misread>
where
    K: for<'a> Decode<'a>,
    V: for<'a> Decode<'a>,
{
    accepts::<K>(key)?;
    accepts::<V>(value)
}

/// The fields of `model`, as its document's root holds them.
pub fn encode<M: Model>(model: &M, w: &mut Writer) -> Result<(), Error> {
    let mut objects = Vec::new();
    model.write(ObjectId::ROOT, None, &mut objects);
    stored::root(&Tree::from_objects(objects), M::kind(), w)
}

pub fn decode<M: Model>(value: be_wasm_schema::Value<'_>) -> Result<M, Error> {
    let fields = match value {
        be_wasm_schema::Value::Message(fields) => fields.bytes,
        other => {
            Reader::of(other)?;
            &[]
        }
    };
    let tree = stored::load_root(fields, None, M::kind()).map_err(|misread| {
        Error::new(match misread {
            Misread::Damaged => ErrorKind::Truncated,
            Misread::Newer => ErrorKind::NotUnderstood(0),
        })
    })?;
    Ok(M::read(Reading::whole(&tree), ObjectId::ROOT))
}

/// What field `F`'s bytes are.
pub fn describe<F: Field>(d: &mut Describer) -> be_wasm_schema::Shape {
    F::Stored::describe(d)
}

/// `T`'s `Default`, encoded, unless it is what a missing `T` decodes as, which `T`'s own descriptor
/// tells.
pub(crate) fn untold_default<T: Encode + for<'a> Decode<'a> + Default>() -> Option<Vec<u8>> {
    let encoded = |value: &T| be_wasm_schema::encode(value).expect("a field's default encodes");
    let default = encoded(&T::default());
    let told = T::absent().is_some_and(|absent| encoded(&absent) == default);
    (!told).then_some(default)
}

/// `example` as a document holds it: each list's example has the same id, and a document gives an
/// object whose id is taken another.
pub fn as_read<M: Encode + for<'a> Decode<'a>>(example: M) -> M {
    let bytes = be_wasm_schema::encode(&example).expect("an example encodes");
    be_wasm_schema::decode(&bytes).expect("an example reads back")
}

/// An example of field `F` for a frozen record.
pub fn example<F: Field>(depth: u32) -> F {
    match be_wasm_schema::example::<F::Stored>(depth) {
        Some(stored) => F::from_stored(stored),
        None => F::read(Reading::whole(&Tree::default()), &F::blank()),
    }
}
