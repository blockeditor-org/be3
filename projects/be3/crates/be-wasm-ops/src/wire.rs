use std::{fmt, marker::PhantomData};

use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{DeserializeOwned, Visitor},
};

pub trait Encode<T> {
    fn serialize<S: Serializer>(value: &T, serializer: S) -> Result<S::Ok, S::Error>;
}

pub trait Decode<T> {
    fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<T, D::Error>;
}

pub enum Plain {}

/// A value in be-wasm-schema's format (projects/be3/plans/unified_serialization.md), carried as its bytes
/// inside the frame, which is postcard until that plan's step 7 moves the frames too.
pub enum Schema {}

impl<T: be_wasm_schema::Encode> Encode<T> for Schema {
    fn serialize<S: Serializer>(value: &T, serializer: S) -> Result<S::Ok, S::Error> {
        let mut bytes = be_wasm_schema::encode(value).map_err(serde::ser::Error::custom)?;
        let serialized = serializer.serialize_bytes(&bytes);
        // The value lives on only where it was serialized to: it may hold a secret.
        crate::scrub(&mut bytes);
        serialized
    }
}

/// Decoded from the frame's bytes where they lie (a call's arguments, which may hold a secret
/// its host zeroes in the frame once decoded, `crate::scrub`), or, from a deserializer that
/// copies them, from that copy, zeroed once decoded, whether or not it decoded. A sequence of
/// bytes is refused, as postcard never hands one and growing it would leave copies behind.
/// The transport frame the arguments came in (the `&[u8]` `Connection::receive` reads) is the
/// transport's, and is not zeroed here.
impl<T: for<'any> be_wasm_schema::Decode<'any>> Decode<T> for Schema {
    fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<T, D::Error> {
        struct Payload<T>(PhantomData<T>);

        impl<'de, T: for<'any> be_wasm_schema::Decode<'any>> Visitor<'de> for Payload<T> {
            type Value = T;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a value's be-wasm-schema bytes")
            }

            fn visit_borrowed_bytes<E: serde::de::Error>(self, bytes: &'de [u8]) -> Result<T, E> {
                be_wasm_schema::decode(bytes).map_err(E::custom)
            }

            fn visit_bytes<E: serde::de::Error>(self, bytes: &[u8]) -> Result<T, E> {
                be_wasm_schema::decode(bytes).map_err(E::custom)
            }

            fn visit_byte_buf<E: serde::de::Error>(self, bytes: Vec<u8>) -> Result<T, E> {
                decode_copy(bytes).0.map_err(E::custom)
            }
        }

        deserializer.deserialize_bytes(Payload(PhantomData))
    }
}

/// `bytes`, a copy of a value's be-wasm-schema bytes, decoded, and the copy, zeroed.
pub(crate) fn decode_copy<T: for<'any> be_wasm_schema::Decode<'any>>(
    mut bytes: Vec<u8>,
) -> (Result<T, be_wasm_schema::Error>, Vec<u8>) {
    let decoded = be_wasm_schema::decode(&bytes);
    crate::scrub(&mut bytes);
    (decoded, bytes)
}

impl<T: Serialize> Encode<T> for Plain {
    fn serialize<S: Serializer>(value: &T, serializer: S) -> Result<S::Ok, S::Error> {
        value.serialize(serializer)
    }
}

impl<T: DeserializeOwned> Decode<T> for Plain {
    fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<T, D::Error> {
        T::deserialize(deserializer)
    }
}

pub struct Encoded<'a, S, T>(&'a T, PhantomData<fn() -> S>);

impl<'a, S: Encode<T>, T> Encoded<'a, S, T> {
    pub fn new(value: &'a T) -> Self {
        Self(value, PhantomData)
    }
}

impl<S: Encode<T>, T> Serialize for Encoded<'_, S, T> {
    fn serialize<Z: Serializer>(&self, serializer: Z) -> Result<Z::Ok, Z::Error> {
        S::serialize(self.0, serializer)
    }
}

pub struct Decoded<S, T>(pub T, PhantomData<fn() -> S>);

impl<'de, S: Decode<T>, T> Deserialize<'de> for Decoded<S, T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        S::deserialize(deserializer).map(|value| Self(value, PhantomData))
    }
}

pub fn encode<S: Encode<T>, T>(value: &T) -> Vec<u8> {
    crate::encode(&Encoded::<S, T>::new(value))
}

pub fn decode<S: Decode<T>, T>(bytes: &[u8]) -> Option<T> {
    crate::decode::<Decoded<S, T>>(bytes).map(|value| value.0)
}
