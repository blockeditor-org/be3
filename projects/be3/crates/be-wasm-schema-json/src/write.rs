//! A value's bytes as JSON.

use std::collections::BTreeMap;

use be_wasm_schema::{
    Definition, Descriptor, Encode, ItemsReader, Key, Member, Reader, Shape, Value, Wire, Writer,
};
use serde::ser::{Serialize, SerializeMap, Serializer};
use serde_json::Number;

use crate::{ERR, Error, FIRST, NANOSECONDS, OK, SECOND, SECONDS, SOME};

/// JSON whose objects keep the order their members were written in, which is the order a type
/// declares its fields.
pub(crate) enum Json {
    Null,
    Bool(bool),
    Number(Number),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    /// Puts `value` where `path` says, unless what it was in is gone or something is there.
    pub(crate) fn put_back(&mut self, path: &[String], value: &serde_json::Value) {
        let Some((step, rest)) = path.split_first() else {
            return;
        };
        match self {
            Json::Object(members) => match members.iter_mut().find(|(name, _)| name == step) {
                Some((_, member)) => member.put_back(rest, value),
                None if rest.is_empty() => members.push((step.clone(), value.into())),
                None => {}
            },
            Json::List(items) => {
                if let Some(item) = step.parse().ok().and_then(|at: usize| items.get_mut(at)) {
                    item.put_back(rest, value);
                }
            }
            _ => {}
        }
    }
}

impl From<&serde_json::Value> for Json {
    fn from(value: &serde_json::Value) -> Self {
        match value {
            serde_json::Value::Null => Json::Null,
            serde_json::Value::Bool(value) => Json::Bool(*value),
            serde_json::Value::Number(value) => Json::Number(value.clone()),
            serde_json::Value::String(value) => Json::Text(value.clone()),
            serde_json::Value::Array(items) => Json::List(items.iter().map(Json::from).collect()),
            serde_json::Value::Object(members) => Json::Object(
                members
                    .iter()
                    .map(|(name, value)| (name.clone(), value.into()))
                    .collect(),
            ),
        }
    }
}

impl Serialize for Json {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Json::Null => serializer.serialize_unit(),
            Json::Bool(value) => serializer.serialize_bool(*value),
            Json::Number(value) => value.serialize(serializer),
            Json::Text(value) => serializer.serialize_str(value),
            Json::List(items) => serializer.collect_seq(items),
            Json::Object(members) => {
                let mut map = serializer.serialize_map(Some(members.len()))?;
                for (name, value) in members {
                    map.serialize_entry(name, value)?;
                }
                map.end()
            }
        }
    }
}

pub(crate) fn json<T: Encode + ?Sized>(value: &T) -> Result<Json, Error> {
    let descriptor = Descriptor::of::<T>();
    let bytes = be_wasm_schema::encode(value)?;
    Written {
        descriptor: &descriptor,
    }
    .value(Value::outermost(T::WIRE, &bytes)?, &descriptor.root)
}

struct Written<'a> {
    descriptor: &'a Descriptor,
}

/// A message's fields by id, each with its wire type and bytes.
type Fields<'de> = BTreeMap<u32, (Key, Wire, &'de [u8])>;

fn fields(message: Value<'_>) -> Result<Fields<'_>, Error> {
    let mut reader = Reader::of(message)?;
    let mut fields = Fields::new();
    while !reader.is_empty() {
        let (key, wire, bytes) = reader.raw_field()?;
        fields.insert(key.id, (key, wire, bytes));
    }
    Ok(fields)
}

/// A field no name is known for, as its id and all its bytes.
fn unnamed((key, wire, bytes): (Key, Wire, &[u8])) -> Result<(String, Json), Error> {
    let mut writer = Writer::new();
    writer.raw_field(key, wire, bytes)?;
    let digits = writer
        .into_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok((format!("#{}", key.id), Json::Text(digits)))
}

impl Written<'_> {
    fn value(&self, value: Value<'_>, shape: &Shape) -> Result<Json, Error> {
        let shape = self.descriptor.resolve(shape);
        Ok(match shape {
            Shape::Unit => Json::Null,
            Shape::Bool => Json::Bool(value.unsigned()? != 0),
            Shape::Char => Json::Text(
                u32::try_from(value.unsigned()?)
                    .ok()
                    .and_then(char::from_u32)
                    .ok_or_else(|| Error::new("not a character"))?
                    .to_string(),
            ),
            Shape::U8 | Shape::U16 | Shape::U32 | Shape::U64 | Shape::U128 => {
                let number = value.unsigned()?;
                match u64::try_from(number) {
                    Ok(number) => Json::Number(number.into()),
                    Err(_) => Json::Text(number.to_string()),
                }
            }
            Shape::I8 | Shape::I16 | Shape::I32 | Shape::I64 | Shape::I128 => {
                let number = value.signed()?;
                match i64::try_from(number) {
                    Ok(number) => Json::Number(number.into()),
                    Err(_) => Json::Text(number.to_string()),
                }
            }
            Shape::F32 | Shape::F64 => float(value)?,
            Shape::NonZero(inner) => self.value(value, inner)?,
            Shape::Text => Json::Text(
                std::str::from_utf8(value.bytes()?)
                    .map_err(|error| Error::new(error.to_string()))?
                    .to_owned(),
            ),
            Shape::Uuid | Shape::Reference => {
                let bytes = match value {
                    Value::Reference(reference) => reference.0,
                    value => value.unsigned()?.to_le_bytes(),
                };
                Json::Text(uuid::Uuid::from_bytes(bytes).to_string())
            }
            Shape::Duration => {
                let fields = fields(value)?;
                let part = |id| self.field(&fields, id, &Shape::U64);
                Json::Object(vec![
                    (SECONDS.to_owned(), part(FIRST)?),
                    (NANOSECONDS.to_owned(), part(SECOND)?),
                ])
            }
            Shape::List(item) | Shape::Array(item, _) | Shape::Set(item) => {
                Json::List(self.items(value, item)?)
            }
            Shape::Map(key, item) => self.map(value, key, item)?,
            Shape::Option(inner) => match fields(value)?.get(&FIRST) {
                Some(&(_, wire, bytes)) => self.some(Value::outermost(wire, bytes)?, inner)?,
                None => Json::Null,
            },
            Shape::Tuple(items) => {
                let fields = fields(value)?;
                Json::List(
                    (FIRST..)
                        .zip(items)
                        .map(|(id, item)| self.field(&fields, id, item))
                        .collect::<Result<_, _>>()?,
                )
            }
            Shape::Result(ok, err) => {
                let members = [
                    Member::new(FIRST, OK, (**ok).clone()),
                    Member::new(SECOND, ERR, (**err).clone()),
                ];
                Json::Object(vec![self.variant(value, &members)?])
            }
            Shape::Named(path) => match self.descriptor.definitions.get(path) {
                Some(Definition::Struct { fields, .. }) => self.object(value, fields)?,
                Some(Definition::Enum { variants, .. }) => match value {
                    // The variant marked its default, which a list or an option holds as nothing.
                    value if fields(value)?.is_empty() => self.absent(shape)?,
                    value => match self.variant(value, variants)? {
                        (name, Json::Null) => Json::Text(name),
                        named => Json::Object(vec![named]),
                    },
                },
                _ => return Err(Error::new(format!("{path} is not described"))),
            },
        })
    }

    /// What an `Option` of `inner` holds.
    fn some(&self, value: Value<'_>, inner: &Shape) -> Result<Json, Error> {
        let held = self.value(value, inner)?;
        Ok(match may_be_null(self.descriptor, inner) {
            true => Json::Object(vec![(SOME.to_owned(), held)]),
            false => held,
        })
    }

    /// A field's value, whose `Some` is written as what it holds.
    fn held(&self, value: Value<'_>, shape: &Shape) -> Result<Json, Error> {
        match self.descriptor.resolve(shape) {
            Shape::Option(inner) => self.some(value, inner),
            shape => self.value(value, shape),
        }
    }

    /// The field `id` of a tuple, which has a place even when it was left out.
    fn field(&self, fields: &Fields<'_>, id: u32, shape: &Shape) -> Result<Json, Error> {
        match fields.get(&id) {
            Some(&(_, wire, bytes)) => self.held(Value::outermost(wire, bytes)?, shape),
            None => self.absent(shape),
        }
    }

    /// What a field of `shape` left out holds.
    fn absent(&self, shape: &Shape) -> Result<Json, Error> {
        Ok(match self.descriptor.resolve(shape) {
            Shape::Option(_) | Shape::Unit => Json::Null,
            Shape::Text => Json::Text(String::new()),
            Shape::List(_) | Shape::Set(_) => Json::List(Vec::new()),
            Shape::Map(key, _) => match names(self.descriptor, key) {
                true => Json::Object(Vec::new()),
                false => Json::List(Vec::new()),
            },
            Shape::Named(path) => match self.descriptor.definitions.get(path) {
                Some(Definition::Enum { variants, .. }) => variants
                    .iter()
                    .find(|variant| variant.default.is_some())
                    .map(|variant| Json::Text(variant.name.clone()))
                    .ok_or_else(|| Error::new(format!("a {path} with no variant")))?,
                _ => Json::Object(Vec::new()),
            },
            shape @ (Shape::Tuple(_) | Shape::Duration) => self.value(Value::Empty, shape)?,
            // A number, a bool, a character or a uuid: all zeroes.
            shape => {
                let wire = self.descriptor.wire(shape);
                let zeroes = [0; 16];
                match wire.fixed_size() {
                    Some(size) => self.value(Value::outermost(wire, &zeroes[..size])?, shape)?,
                    None => return Err(Error::new(format!("a missing {shape}"))),
                }
            }
        })
    }

    fn object(&self, value: Value<'_>, members: &[Member]) -> Result<Json, Error> {
        let mut fields = fields(value)?;
        let mut object = Vec::new();
        for member in members {
            if let Some(shape) = &member.shape
                && let Some((_, wire, bytes)) = fields.remove(&member.id)
            {
                let value = Value::outermost(wire, bytes)?;
                // A field with a default of its own says `None` rather than leaving it out.
                let json = match member.default {
                    Some(_) => self.value(value, shape)?,
                    None => self.held(value, shape)?,
                };
                object.push((member.name.clone(), json));
            }
        }
        for field in fields.into_values() {
            object.push(unnamed(field)?);
        }
        Ok(Json::Object(object))
    }

    /// The one variant a value is, by name, and what it holds (`Null` for nothing).
    fn variant(&self, value: Value<'_>, members: &[Member]) -> Result<(String, Json), Error> {
        let fields = fields(value)?;
        let [field] = fields.into_values().collect::<Vec<_>>()[..] else {
            return Err(Error::new("not one variant"));
        };
        let (key, wire, bytes) = field;
        match members.iter().find(|member| member.id == key.id) {
            Some(Member {
                name,
                shape: Some(shape),
                ..
            }) => Ok((
                name.clone(),
                self.value(Value::outermost(wire, bytes)?, shape)?,
            )),
            _ => unnamed(field),
        }
    }

    fn items(&self, value: Value<'_>, item: &Shape) -> Result<Vec<Json>, Error> {
        match value {
            Value::Bytes(bytes) => bytes
                .iter()
                .map(|&byte| self.value(Value::Fixed8(byte), item))
                .collect(),
            Value::Packed(packed) => {
                let wire = self.descriptor.wire(item);
                packed
                    .bytes
                    .chunks_exact(packed.number.size())
                    .map(|bytes| self.value(Value::outermost(wire, bytes)?, item))
                    .collect()
            }
            Value::List(items) => {
                let mut reader = ItemsReader::any(items)?;
                let mut items = Vec::new();
                while let Some(value) = reader.next() {
                    items.push(self.value(value?, item)?);
                }
                reader.finish()?;
                Ok(items)
            }
            other => Err(Error::new(format!("a list written as {:?}", other.wire()))),
        }
    }

    fn map(&self, value: Value<'_>, key: &Shape, item: &Shape) -> Result<Json, Error> {
        let entry = Shape::Tuple(vec![key.clone(), item.clone()]);
        let entries = self.items(value, &entry)?;
        if !names(self.descriptor, key) {
            return Ok(Json::List(entries));
        }
        let entries = entries.into_iter().filter_map(|entry| match entry {
            Json::List(pair) => match <[Json; 2]>::try_from(pair) {
                Ok([Json::Text(name), value]) => Some((name, value)),
                _ => None,
            },
            _ => None,
        });
        Ok(Json::Object(entries.collect()))
    }
}

fn float(value: Value<'_>) -> Result<Json, Error> {
    let number = match value {
        Value::Fixed32(bits) => {
            let single = f32::from_bits(bits);
            // The shortest decimal that is this `f32`, rather than all the digits of the `f64`
            // it widens to.
            let short = single.to_string().parse::<f64>().unwrap_or_default();
            match short as f32 == single {
                true => short,
                false => single.into(),
            }
        }
        Value::Fixed64(bits) => f64::from_bits(bits),
        other => {
            return Err(Error::new(format!("a float written as {:?}", other.wire())));
        }
    };
    Ok(match Number::from_f64(number) {
        Some(number) => Json::Number(number),
        None => Json::Text(number.to_string()),
    })
}

/// Whether a map with keys of `shape` is an object: its keys are text.
pub(crate) fn names(descriptor: &Descriptor, shape: &Shape) -> bool {
    matches!(
        descriptor.resolve(shape),
        Shape::Text | Shape::Uuid | Shape::Reference | Shape::Char
    )
}

/// Whether a value of `shape` may be written `null`.
pub(crate) fn may_be_null(descriptor: &Descriptor, shape: &Shape) -> bool {
    matches!(descriptor.resolve(shape), Shape::Option(_) | Shape::Unit)
}
