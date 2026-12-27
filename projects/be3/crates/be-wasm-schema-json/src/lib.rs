//! JSON of a `Schema` type, for the files people edit: what a value's bytes say, named by its
//! type's descriptor (`be_wasm_schema::Descriptor`), so a type both saved and edited needs no
//! second derive.
//!
//! - A struct is an object of its fields by name, a field at its default left out, as its bytes
//!   leave it out.
//! - An enum is its variant's name.
//! - An `Option` is what it holds, or `null`.
//! - A list is an array, a `bool` is one, and an unsigned number up to 64 bits is a number.
//!
//! Those are the shapes the edited types are made of. A type with any other is refused, by
//! writing it as by reading it: give it a form here when an edited type first needs one.
//!
//! What a type does not name is refused, but for a field beside the outermost ones, which
//! `Text` holds for its reader to refuse (`Text::exact`) or to write back (`Text::to_text`).
//!
//! The text is for people, never for hashing or signing: only the bytes are canonical.

mod json;
mod read;
mod write;

use std::fmt;

use be_wasm_schema::{Decode, Descriptor, Encode};

use json::Json;

/// Why a text is not a value of its type, and where in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// Outermost first.
    path: Vec<String>,
    why: String,
}

impl Error {
    fn new(why: impl Into<String>) -> Self {
        Self::at(&[], why)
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

/// A value as a text held it, with the fields beside its own that its type does not have.
#[derive(Clone, Debug, PartialEq)]
pub struct Text<T> {
    pub value: T,
    unknown: Vec<(String, Json)>,
}

impl<T> Text<T> {
    /// The value, refusing a text with a field its type does not have: a misspelled one, in a
    /// file people write.
    pub fn exact(self) -> Result<T, Error> {
        match self.unknown.into_iter().next() {
            Some((name, _)) => Err(Error::at(&[name], read::NO_SUCH_FIELD)),
            None => Ok(self.value),
        }
    }
}

impl<T: Encode> Text<T> {
    /// `value` as text, with the fields its type does not have after its own.
    pub fn to_text(&self) -> Result<String, Error> {
        let mut json = write::json(&self.value)?;
        if let Json::Object(members) = &mut json {
            members.extend(self.unknown.iter().cloned());
        }
        Ok(serde_json::to_string_pretty(&json).expect("JSON is text"))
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

pub fn from_text<T: for<'de> Decode<'de>>(text: &str) -> Result<Text<T>, Error> {
    from_json(serde_json::from_str(text).map_err(|error| Error::new(error.to_string()))?)
}

fn from_json<T: for<'de> Decode<'de>>(json: Json) -> Result<Text<T>, Error> {
    let (bytes, unknown) = read::bytes(&Descriptor::of::<T>(), json)?;
    Ok(Text {
        value: be_wasm_schema::decode_raw(T::WIRE, &bytes)?,
        unknown,
    })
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
        from_json(Json::deserialize(deserializer)?)
            .and_then(Text::exact)
            .map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests;
