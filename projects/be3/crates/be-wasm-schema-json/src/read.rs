//! JSON as a value's bytes.

use std::collections::BTreeMap;

use be_wasm_schema::{Definition, Descriptor, Key, Member, Number, Reader, Shape, Wire, Writer};
use serde_json::Value;

use crate::write::{may_be_null, names};
use crate::{ERR, Error, FIRST, NANOSECONDS, OK, SECOND, SECONDS, SOME, UnknownField};

/// The bytes of the value `json` says, not canonical: a field may be there that is at its
/// default. Fields the type does not have go in `unknown`.
pub(crate) fn bytes(
    descriptor: &Descriptor,
    json: &Value,
    unknown: &mut Vec<UnknownField>,
) -> Result<Vec<u8>, Error> {
    Parsing {
        descriptor,
        unknown,
        path: Vec::new(),
    }
    .value(json, &descriptor.root)
}

struct Parsing<'a> {
    descriptor: &'a Descriptor,
    unknown: &'a mut Vec<UnknownField>,
    path: Vec<String>,
}

/// A message's fields by id.
type Fields = BTreeMap<u32, (Key, Wire, Vec<u8>)>;

fn message(fields: Fields) -> Result<Vec<u8>, Error> {
    let mut writer = Writer::new();
    for (key, wire, bytes) in fields.into_values() {
        writer.raw_field(key, wire, &bytes)?;
    }
    Ok(writer.into_bytes())
}

/// The id and bytes `"#12"` and its digits say.
fn unnamed(name: &str, value: &Value) -> Option<(Key, Wire, Vec<u8>)> {
    let id: u32 = name.strip_prefix('#')?.parse().ok()?;
    let digits = value.as_str()?;
    let bytes: Vec<u8> = digits
        .as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect::<Option<_>>()?;
    let mut reader = Reader::new(&bytes);
    let (key, wire, held) = reader.raw_field().ok()?;
    (key.id == id && reader.is_empty()).then(|| (key, wire, held.to_vec()))
}

fn key(member: &Member) -> Key {
    Key {
        id: member.id,
        critical: member.critical,
        no_copy: member.no_copy,
    }
}

impl Parsing<'_> {
    fn fail<T>(&self, why: impl Into<String>) -> Result<T, Error> {
        Err(Error::at(&self.path, why))
    }

    fn under<T>(
        &mut self,
        name: impl ToString,
        read: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.path.push(name.to_string());
        let read = read(self)?;
        self.path.pop();
        Ok(read)
    }

    fn expected<T>(&self, what: &str, found: &Value) -> Result<T, Error> {
        let mut found = found.to_string();
        if found.chars().count() > 40 {
            found = found.chars().take(40).chain(['…']).collect();
        }
        self.fail(format!("expected {what}, found {found}"))
    }

    /// The bytes alone of the value `json` says, written as `Descriptor::wire` says.
    fn value(&mut self, json: &Value, shape: &Shape) -> Result<Vec<u8>, Error> {
        let shape = self.descriptor.resolve(shape);
        match shape {
            Shape::Unit => match json {
                Value::Null => Ok(Vec::new()),
                found => self.expected("null", found),
            },
            Shape::Bool => match json {
                Value::Bool(value) => Ok(vec![u8::from(*value)]),
                found => self.expected("true or false", found),
            },
            Shape::Char => {
                let mut letters = json.as_str().unwrap_or_default().chars();
                match (letters.next(), letters.next()) {
                    (Some(letter), None) => Ok(u32::from(letter).to_le_bytes().to_vec()),
                    _ => self.expected("one character", json),
                }
            }
            Shape::U8 | Shape::U16 | Shape::U32 | Shape::U64 | Shape::U128 => {
                let number = match json {
                    Value::Number(number) => number.as_u64().map(u128::from),
                    Value::String(text) => text.parse().ok(),
                    _ => None,
                };
                let size = self.size(shape);
                match number.map(u128::to_le_bytes) {
                    Some(bytes) if bytes[size..].iter().all(|byte| *byte == 0) => {
                        Ok(bytes[..size].to_vec())
                    }
                    _ => self.expected(&format!("a {shape}"), json),
                }
            }
            Shape::I8 | Shape::I16 | Shape::I32 | Shape::I64 | Shape::I128 => {
                let number: Option<i128> = match json {
                    Value::Number(number) => number
                        .as_i64()
                        .map(i128::from)
                        .or(number.as_u64().map(i128::from)),
                    Value::String(text) => text.parse().ok(),
                    _ => None,
                };
                let size = self.size(shape);
                let spare = 128 - 8 * size as u32;
                match number {
                    Some(number) if (number << spare) >> spare == number => {
                        Ok(number.to_le_bytes()[..size].to_vec())
                    }
                    _ => self.expected(&format!("an {shape}"), json),
                }
            }
            Shape::F32 | Shape::F64 => {
                let number: Option<f64> = match json {
                    Value::Number(number) => number.as_f64(),
                    Value::String(text) => text.parse().ok(),
                    _ => None,
                };
                match (number, shape) {
                    (Some(number), Shape::F32) => Ok((number as f32).to_le_bytes().to_vec()),
                    (Some(number), _) => Ok(number.to_le_bytes().to_vec()),
                    (None, _) => self.expected("a number", json),
                }
            }
            Shape::NonZero(inner) => self.value(json, inner),
            Shape::Text => match json {
                Value::String(text) => Ok(text.as_bytes().to_vec()),
                found => self.expected("text", found),
            },
            Shape::Uuid | Shape::Reference => {
                match json
                    .as_str()
                    .and_then(|text| text.parse::<uuid::Uuid>().ok())
                {
                    Some(id) => Ok(id.as_bytes().to_vec()),
                    None => self.expected("a uuid", json),
                }
            }
            Shape::Duration => {
                let members = [
                    Member::new(FIRST, SECONDS, Shape::U64),
                    Member::new(SECOND, NANOSECONDS, Shape::U32),
                ];
                self.object(json, &members)
            }
            Shape::List(item) | Shape::Array(item, _) | Shape::Set(item) => match json {
                Value::Array(items) => self.items(items, item, self.descriptor.wire(shape)),
                found => self.expected("a list", found),
            },
            Shape::Map(key, item) => self.map(json, key, item),
            Shape::Option(inner) => {
                let mut fields = Fields::new();
                if !json.is_null() {
                    let bytes = self.some(json, inner)?;
                    fields.insert(FIRST, (Key::new(FIRST), self.descriptor.wire(inner), bytes));
                }
                message(fields)
            }
            Shape::Tuple(items) => match json {
                Value::Array(values) if values.len() == items.len() => {
                    let mut fields = Fields::new();
                    for (at, (value, item)) in values.iter().zip(items).enumerate() {
                        let key = Key::new(at as u32 + FIRST);
                        if let Some((wire, bytes)) =
                            self.under(at, |parsing| parsing.held(value, item))?
                        {
                            fields.insert(key.id, (key, wire, bytes));
                        }
                    }
                    message(fields)
                }
                found => self.expected(&format!("a list of {}", items.len()), found),
            },
            Shape::Result(ok, err) => {
                let members = [
                    Member::new(FIRST, OK, (**ok).clone()),
                    Member::new(SECOND, ERR, (**err).clone()),
                ];
                self.variant(json, &members)
            }
            Shape::Named(path) => match self.descriptor.definitions.get(path) {
                Some(Definition::Struct { fields, .. }) => self.object(json, fields),
                Some(Definition::Enum { variants, .. }) => self.variant(json, variants),
                _ => self.fail(format!("{path} is not described")),
            },
        }
    }

    fn size(&self, shape: &Shape) -> usize {
        self.descriptor
            .wire(shape)
            .fixed_size()
            .expect("a number has a size")
    }

    /// What an `Option` of `inner` holds.
    fn some(&mut self, json: &Value, inner: &Shape) -> Result<Vec<u8>, Error> {
        if !may_be_null(self.descriptor, inner) {
            return self.value(json, inner);
        }
        match json.as_object() {
            Some(object) if object.len() == 1 && object.contains_key(SOME) => {
                self.under(SOME, |parsing| parsing.value(&object[SOME], inner))
            }
            _ => self.expected(&format!("null or {{\"{SOME}\": ...}}"), json),
        }
    }

    /// A field's value, or none for an `Option`'s `null`, which is the field left out.
    fn held(&mut self, json: &Value, shape: &Shape) -> Result<Option<(Wire, Vec<u8>)>, Error> {
        match self.descriptor.resolve(shape) {
            Shape::Option(_) if json.is_null() => Ok(None),
            Shape::Option(inner) => {
                Ok(Some((self.descriptor.wire(inner), self.some(json, inner)?)))
            }
            shape => Ok(Some((
                self.descriptor.wire(shape),
                self.value(json, shape)?,
            ))),
        }
    }

    fn object(&mut self, json: &Value, members: &[Member]) -> Result<Vec<u8>, Error> {
        let Value::Object(object) = json else {
            return self.expected("an object", json);
        };
        let mut fields = Fields::new();
        for (name, value) in object {
            let known = members.iter().find_map(|member| {
                (member.name == *name)
                    .then_some(member.shape.as_ref())
                    .flatten()
                    .map(|shape| (member, shape))
            });
            if let Some((member, shape)) = known {
                let held = self.under(name, |parsing| match member.default {
                    Some(_) => {
                        let wire = parsing.descriptor.wire(shape);
                        Ok(Some((wire, parsing.value(value, shape)?)))
                    }
                    None => parsing.held(value, shape),
                })?;
                if let Some((wire, bytes)) = held {
                    fields.insert(member.id, (key(member), wire, bytes));
                }
            } else if let Some(field) = unnamed(name, value) {
                fields.entry(field.0.id).or_insert(field);
            } else {
                let path = self.path.iter().chain([name]).cloned().collect();
                self.unknown.push(UnknownField {
                    path,
                    value: value.clone(),
                });
            }
        }
        message(fields)
    }

    fn variant(&mut self, json: &Value, members: &[Member]) -> Result<Vec<u8>, Error> {
        let named = match json {
            Value::String(name) => Some((name, &Value::Null)),
            Value::Object(object) if object.len() == 1 => object.iter().next(),
            _ => None,
        };
        let Some((name, value)) = named else {
            return self.expected("the name of a variant, or an object of one", json);
        };
        let known = members
            .iter()
            .filter_map(|member| Some((member, member.shape.as_ref()?)));
        let field = match known.clone().find(|(member, _)| member.name == *name) {
            Some((member, shape)) => {
                let bytes = self.under(name, |parsing| parsing.value(value, shape))?;
                (key(member), self.descriptor.wire(shape), bytes)
            }
            None => match unnamed(name, value) {
                Some(field) => field,
                None => {
                    let names: Vec<_> = known.map(|(member, _)| member.name.as_str()).collect();
                    return self.fail(format!("{name} is not one of {}", names.join(", ")));
                }
            },
        };
        message(Fields::from([(field.0.id, field)]))
    }

    fn items(&mut self, items: &[Value], item: &Shape, wire: Wire) -> Result<Vec<u8>, Error> {
        let item_wire = self.descriptor.wire(item);
        let mut writer = Writer::new();
        match wire {
            Wire::Packed => writer.bytes(&[self.number(item) as u8]),
            Wire::Bytes => {}
            _ => writer.list_header(item_wire, items.len())?,
        }
        for (at, value) in items.iter().enumerate() {
            let bytes = self.under(at, |parsing| parsing.value(value, item))?;
            writer.raw_value(item_wire, &bytes)?;
        }
        Ok(writer.into_bytes())
    }

    fn number(&self, item: &Shape) -> Number {
        match self.descriptor.resolve(item) {
            Shape::I8 => Number::I8,
            Shape::U16 => Number::U16,
            Shape::I16 => Number::I16,
            Shape::U32 => Number::U32,
            Shape::I32 => Number::I32,
            Shape::U64 => Number::U64,
            Shape::I64 => Number::I64,
            Shape::U128 => Number::U128,
            Shape::I128 => Number::I128,
            Shape::F32 => Number::F32,
            Shape::F64 => Number::F64,
            Shape::Bool => Number::Bool,
            Shape::Char => Number::Char,
            other => unreachable!("a list of {other} is not packed"),
        }
    }

    fn map(&mut self, json: &Value, key: &Shape, item: &Shape) -> Result<Vec<u8>, Error> {
        let entry = Shape::Tuple(vec![key.clone(), item.clone()]);
        match json {
            Value::Object(object) if names(self.descriptor, key) => {
                let wire = self.descriptor.wire(&entry);
                let mut writer = Writer::new();
                writer.list_header(wire, object.len())?;
                for (name, value) in object {
                    let mut fields = Fields::new();
                    let name_json = Value::String(name.clone());
                    for (id, json, shape) in [(FIRST, &name_json, key), (SECOND, value, item)] {
                        if let Some((wire, bytes)) =
                            self.under(name, |parsing| parsing.held(json, shape))?
                        {
                            fields.insert(id, (Key::new(id), wire, bytes));
                        }
                    }
                    writer.raw_value(wire, &message(fields)?)?;
                }
                Ok(writer.into_bytes())
            }
            Value::Array(entries) if !names(self.descriptor, key) => {
                self.items(entries, &entry, Wire::List)
            }
            found => match names(self.descriptor, key) {
                true => self.expected("an object", found),
                false => self.expected("a list of pairs", found),
            },
        }
    }
}
