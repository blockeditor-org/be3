//! JSON as a value's bytes.

use be_wasm_schema::{Definition, Descriptor, Key, Member, Shape, Wire, Writer};

use crate::Error;
use crate::json::Json;

pub(crate) const NO_SUCH_FIELD: &str = "there is no such field";

/// The refusal of a type with a `shape` no edited type has.
pub(crate) fn no_form(shape: &Shape) -> Error {
    Error::new(format!("JSON has no form for a {shape}"))
}

/// The members of an object its type does not have.
type Unknown = Vec<(String, Json)>;

/// The bytes of the value `json` says, not canonical: a field may be there that is at its
/// default. Beside them, the outermost fields the type does not have.
pub(crate) fn bytes(descriptor: &Descriptor, json: Json) -> Result<(Vec<u8>, Unknown), Error> {
    let mut parsing = Parsing {
        descriptor,
        path: Vec::new(),
    };
    match (json, descriptor.resolve(&descriptor.root)) {
        (Json::Object(members), Shape::Named(path))
            if let Some(Definition::Struct { fields, .. }) = descriptor.definitions.get(path) =>
        {
            let (known, unknown) = members
                .into_iter()
                .partition(|(name, _)| named(fields, name).is_some());
            Ok((parsing.object(known, fields)?, unknown))
        }
        (json, shape) => Ok((parsing.value(json, shape)?, Vec::new())),
    }
}

/// The field or variant of `members` called `name`, and what it holds.
fn named<'a>(members: &'a [Member], name: &str) -> Option<(&'a Member, &'a Shape)> {
    let member = members.iter().find(|member| member.name == name)?;
    Some((member, member.shape.as_ref()?))
}

struct Parsing<'a> {
    descriptor: &'a Descriptor,
    path: Vec<String>,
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

    fn expected<T>(&self, what: &str, found: &Json) -> Result<T, Error> {
        let mut found = serde_json::to_string(found).expect("JSON is text");
        if found.chars().count() > 40 {
            found = found.chars().take(40).chain(['…']).collect();
        }
        self.fail(format!("expected {what}, found {found}"))
    }

    /// The bytes alone of the value `json` says, written as `Descriptor::wire` says.
    fn value(&mut self, json: Json, shape: &Shape) -> Result<Vec<u8>, Error> {
        let shape = self.descriptor.resolve(shape);
        match shape {
            Shape::Bool => match json {
                Json::Bool(value) => Ok(vec![u8::from(value)]),
                found => self.expected("true or false", &found),
            },
            Shape::U8 | Shape::U16 | Shape::U32 | Shape::U64 => {
                let number = match &json {
                    Json::Number(number) => number.as_u64(),
                    _ => None,
                };
                let size = self
                    .descriptor
                    .wire(shape)
                    .fixed_size()
                    .expect("a number has a size");
                match number.map(u64::to_le_bytes) {
                    Some(bytes) if bytes[size..].iter().all(|byte| *byte == 0) => {
                        Ok(bytes[..size].to_vec())
                    }
                    _ => self.expected(&format!("a {shape}"), &json),
                }
            }
            Shape::List(item) if self.descriptor.wire(shape) == Wire::List => match json {
                Json::List(items) => {
                    let wire = self.descriptor.wire(item);
                    let mut writer = Writer::new();
                    writer.list_header(wire, items.len());
                    for (at, json) in items.into_iter().enumerate() {
                        let bytes = self.under(at, |parsing| parsing.value(json, item))?;
                        writer.raw_value(wire, &bytes);
                    }
                    Ok(writer.into_bytes())
                }
                found => self.expected("a list", &found),
            },
            Shape::Option(inner) if !matches!(self.descriptor.resolve(inner), Shape::Option(_)) => {
                let mut writer = Writer::new();
                if json != Json::Null {
                    let bytes = self.value(json, inner)?;
                    writer.raw_field(Key::new(1), self.descriptor.wire(inner), &bytes);
                }
                Ok(writer.into_bytes())
            }
            Shape::Named(path) => match (self.descriptor.definitions.get(path), json) {
                (Some(Definition::Struct { fields, .. }), Json::Object(members)) => {
                    self.object(members, fields)
                }
                (Some(Definition::Struct { .. }), found) => self.expected("an object", &found),
                (Some(Definition::Enum { variants, .. }), Json::Text(name)) => {
                    let mut writer = Writer::new();
                    match named(variants, &name) {
                        Some((variant, Shape::Unit)) => {
                            writer.raw_field(key(variant), Wire::Empty, &[]);
                            Ok(writer.into_bytes())
                        }
                        Some(_) => Err(no_form(shape)),
                        None => {
                            let names: Vec<_> = variants
                                .iter()
                                .filter(|variant| variant.shape.is_some())
                                .map(|variant| variant.name.as_str())
                                .collect();
                            self.fail(format!("{name} is not one of {}", names.join(", ")))
                        }
                    }
                }
                (Some(Definition::Enum { .. }), found) => {
                    self.expected("the name of a variant", &found)
                }
                _ => Err(no_form(shape)),
            },
            _ => Err(no_form(shape)),
        }
    }

    fn object(&mut self, json: Vec<(String, Json)>, members: &[Member]) -> Result<Vec<u8>, Error> {
        for member in members {
            if let Some(shape) = &member.shape
                && member.default.is_none()
                && !self.descriptor.optional(shape)
                && !json.iter().any(|(name, _)| *name == member.name)
            {
                return self.under(&member.name, |parsing| parsing.fail("it is missing"));
            }
        }
        let mut writer = Writer::new();
        for (name, json) in json {
            self.under(&name, |parsing| {
                let Some((member, shape)) = named(members, &name) else {
                    return parsing.fail(NO_SUCH_FIELD);
                };
                // As `write` says: a plain `Option`'s field is what it holds, or left out.
                let shape = match parsing.descriptor.resolve(shape) {
                    Shape::Option(_) if member.default.is_none() && json == Json::Null => {
                        return Ok(());
                    }
                    Shape::Option(inner) if member.default.is_none() => inner,
                    shape => shape,
                };
                let bytes = parsing.value(json, shape)?;
                writer.raw_field(key(member), parsing.descriptor.wire(shape), &bytes);
                Ok(())
            })?;
        }
        Ok(writer.into_bytes())
    }
}

fn key(member: &Member) -> Key {
    Key {
        id: member.id,
        critical: member.critical,
        no_copy: member.no_copy,
    }
}
