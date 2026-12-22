//! JSON of any `Schema` type, for the files people edit: what a value's bytes say, named by its
//! type's descriptor (`be_wasm_schema::Descriptor`), so a type both saved and edited needs no
//! second derive.
//!
//! - A struct is an object of its fields by name, a field at its default left out, as its bytes
//!   leave it out. A newtype is what it holds.
//! - An enum is its variant's name, or for one that holds something an object of that name.
//! - An `Option` is what it holds, or `null`; where what it holds may itself be `null`, `{"some":
//!   ...}`.
//! - Lists, sets, arrays, bytes and tuples are arrays. A map is an object when its keys are
//!   text, uuids, block references or characters, otherwise an array of pairs.
//! - Numbers are numbers, but for integers past 64 bits and floats that are not finite, which are
//!   text, as uuids and block references are.
//!
//! What a build does not know is kept, not dropped. A field or variant known only by its id (its
//! bytes came from a newer build) is written as `"#12"` with its bytes in hexadecimal, which
//! reads back as it was. A field a file names and the type does not have is handed back beside
//! the value (`Text::unknown`), for the reader to refuse (`Text::exact`) or to write back
//! (`Text::to_text`).
//!
//! The text is for people, never for hashing or signing: only the bytes are canonical.

mod read;
mod write;

use std::fmt;

use be_wasm_schema::{Decode, Descriptor, Encode};
use serde_json::Value;

use write::Json;

/// Why a text is not a value of its type, and where in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// Outermost first.
    path: Vec<String>,
    why: String,
}

impl Error {
    fn new(why: impl Into<String>) -> Self {
        Self {
            path: Vec::new(),
            why: why.into(),
        }
    }

    fn at(path: &[String], why: impl Into<String>) -> Self {
        Self {
            path: path.to_vec(),
            why: why.into(),
        }
    }
}

impl From<be_wasm_schema::Error> for Error {
    fn from(error: be_wasm_schema::Error) -> Self {
        Self::new(error.to_string())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.path.is_empty() {
            write!(f, "{}: ", self.path.join("."))?;
        }
        f.write_str(&self.why)
    }
}

impl std::error::Error for Error {}

/// A field a text names that its type does not have.
#[derive(Clone, Debug, PartialEq)]
struct UnknownField {
    /// The names and places in lists it is under, then its own name.
    path: Vec<String>,
    value: Value,
}

/// A value as a text held it, with what the text said that its type has no field for.
#[derive(Clone, Debug, PartialEq)]
pub struct Text<T> {
    pub value: T,
    unknown: Vec<UnknownField>,
}

impl<T> Text<T> {
    /// The names of the fields the type does not have, each with where it is.
    pub fn unknown(&self) -> impl Iterator<Item = String> + '_ {
        self.unknown.iter().map(|field| field.path.join("."))
    }

    /// The value, refusing a text with a field its type does not have: a misspelled one, in a
    /// file people write.
    pub fn exact(self) -> Result<T, Error> {
        match self.unknown.first() {
            Some(field) => Err(Error::at(&field.path, "there is no such field")),
            None => Ok(self.value),
        }
    }
}

impl<T: Encode> Text<T> {
    /// `value` as text, with the fields the text it was read from had beside it put back
    /// wherever what they were in is still there.
    pub fn to_text(&self) -> Result<String, Error> {
        let mut json = write::json(&self.value)?;
        for field in &self.unknown {
            json.put_back(&field.path, &field.value);
        }
        Ok(pretty(&json))
    }
}

impl<T: Default> Default for Text<T> {
    fn default() -> Self {
        Self {
            value: T::default(),
            unknown: Vec::new(),
        }
    }
}

pub fn to_text<T: Encode + ?Sized>(value: &T) -> Result<String, Error> {
    Ok(pretty(&write::json(value)?))
}

pub fn from_text<T: for<'de> Decode<'de>>(text: &str) -> Result<Text<T>, Error> {
    let json = serde_json::from_str(text).map_err(|error| Error::new(error.to_string()))?;
    from_json(&json)
}

fn from_json<T: for<'de> Decode<'de>>(json: &Value) -> Result<Text<T>, Error> {
    let descriptor = Descriptor::of::<T>();
    let mut unknown = Vec::new();
    let bytes = read::bytes(&descriptor, json, &mut unknown)?;
    Ok(Text {
        value: be_wasm_schema::decode(&bytes)?,
        unknown,
    })
}

fn pretty(json: &Json) -> String {
    serde_json::to_string_pretty(json).expect("JSON is text")
}

/// A `Schema` value in a file whose own types are serde's: `#[serde(with =
/// "be_wasm_schema_json::within")]` on the field. A field the value's type does not have is
/// refused.
pub mod within {
    use super::*;
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de, ser};

    pub fn serialize<T: Encode, S: Serializer>(
        value: &T,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        write::json(value)
            .map_err(ser::Error::custom)?
            .serialize(serializer)
    }

    pub fn deserialize<'de, T: for<'a> Decode<'a>, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<T, D::Error> {
        from_json(&Value::deserialize(deserializer)?)
            .and_then(Text::exact)
            .map_err(de::Error::custom)
    }
}

/// The fields a map entry, a tuple, a duration or a result has, by the ids its bytes give them.
const FIRST: u32 = 1;
const SECOND: u32 = 2;
/// A duration's fields.
const SECONDS: &str = "seconds";
const NANOSECONDS: &str = "nanoseconds";
/// A result's.
const OK: &str = "ok";
const ERR: &str = "err";
/// What an `Option` holds, where that may be `null`.
const SOME: &str = "some";

#[cfg(test)]
mod tests;
