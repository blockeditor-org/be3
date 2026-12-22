//! A value's bytes as JSON.

use be_wasm_schema::{
    Definition, Descriptor, Encode, ItemsReader, Key, Reader, Shape, Value, Wire,
};

use crate::json::Json;
use crate::{Error, read};

pub(crate) fn json<T: Encode + ?Sized>(value: &T) -> Result<Json, Error> {
    let descriptor = Descriptor::of::<T>();
    let bytes = be_wasm_schema::encode(value)?;
    written(
        &descriptor,
        Value::outermost(T::WIRE, &bytes)?,
        &descriptor.root,
    )
}

/// A message's fields, each with its wire type and bytes.
fn fields(message: Value<'_>) -> Result<Vec<(Key, Wire, &[u8])>, Error> {
    let mut reader = Reader::of(message)?;
    let mut fields = Vec::new();
    while !reader.is_empty() {
        fields.push(reader.raw_field()?);
    }
    Ok(fields)
}

fn written(descriptor: &Descriptor, value: Value<'_>, shape: &Shape) -> Result<Json, Error> {
    Ok(match descriptor.resolve(shape) {
        Shape::Bool => Json::Bool(value.unsigned()? != 0),
        Shape::U8 | Shape::U16 | Shape::U32 | Shape::U64 => {
            Json::Number((value.unsigned()? as u64).into())
        }
        Shape::List(item) => {
            let Value::List(items) = value else {
                return Err(read::no_form(shape));
            };
            let mut reader = ItemsReader::any(items)?;
            let mut items = Vec::new();
            while let Some(value) = reader.next() {
                items.push(written(descriptor, value?, item)?);
            }
            Json::List(items)
        }
        Shape::Option(inner) if !matches!(descriptor.resolve(inner), Shape::Option(_)) => {
            match fields(value)?[..] {
                [(_, wire, bytes)] => written(descriptor, Value::outermost(wire, bytes)?, inner)?,
                _ => Json::Null,
            }
        }
        Shape::Named(path) => match descriptor.definitions.get(path) {
            Some(Definition::Struct {
                fields: members, ..
            }) => {
                let held = fields(value)?;
                let mut object = Vec::new();
                for member in members {
                    let field = held.iter().find(|(key, ..)| key.id == member.id);
                    if let (Some(shape), Some((_, wire, bytes))) = (&member.shape, field) {
                        // An `Option`'s field holds what it is of, unless it has a default to
                        // tell its `None` from.
                        let shape = match descriptor.resolve(shape) {
                            Shape::Option(inner) if member.default.is_none() => inner,
                            shape => shape,
                        };
                        let value = Value::outermost(*wire, bytes)?;
                        object.push((member.name.clone(), written(descriptor, value, shape)?));
                    }
                }
                Json::Object(object)
            }
            Some(Definition::Enum { variants, .. }) => {
                let held = fields(value)?;
                let variant = variants.iter().find(|variant| match held[..] {
                    // The variant marked its default, which a list or an option holds as nothing.
                    [] => variant.default.is_some(),
                    [(key, ..), ..] => variant.id == key.id,
                });
                match variant {
                    Some(variant) if variant.shape == Some(Shape::Unit) => {
                        Json::Text(variant.name.clone())
                    }
                    _ => return Err(read::no_form(shape)),
                }
            }
            _ => return Err(read::no_form(shape)),
        },
        _ => return Err(read::no_form(shape)),
    })
}
