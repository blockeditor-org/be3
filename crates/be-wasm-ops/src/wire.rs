use std::{collections::BTreeMap, convert::Infallible, fmt, marker::PhantomData};

use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{DeserializeOwned, MapAccess, Visitor},
};

pub trait Encode<T> {
    fn serialize<S: Serializer>(value: &T, serializer: S) -> Result<S::Ok, S::Error>;
}

pub trait Decode<T> {
    fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<T, D::Error>;
}

pub enum Plain {}

/// A value in be-wasm-schema's format (plans/unified_serialization.md, step 4), carried as its
/// bytes inside the frame, which is postcard until step 5 moves the frames too.
pub enum Schema {}

impl<T: be_wasm_schema::Encode> Encode<T> for Schema {
    fn serialize<S: Serializer>(value: &T, serializer: S) -> Result<S::Ok, S::Error> {
        let bytes = be_wasm_schema::encode(value).map_err(serde::ser::Error::custom)?;
        serializer.serialize_bytes(&bytes)
    }
}

/// Decoded from the frame's bytes where they lie (a call's arguments, which may hold a secret
/// its host zeroes in the frame once decoded, `crate::scrub`), or, from a deserializer that
/// copies them, from that copy, zeroed once decoded, whether or not it decoded.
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

            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut items: A) -> Result<T, A::Error> {
                let mut bytes = Vec::with_capacity(items.size_hint().unwrap_or(0));
                while let Some(byte) = items.next_element::<u8>().inspect_err(|_| {
                    crate::scrub(&mut bytes);
                })? {
                    bytes.push(byte);
                }
                decode_copy(bytes).0.map_err(serde::de::Error::custom)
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

pub enum Bytes {}

pub struct List<S>(Infallible, PhantomData<S>);

pub struct Optional<S>(Infallible, PhantomData<S>);

pub struct Fallible<S, E>(Infallible, PhantomData<(S, E)>);

pub struct Map<K, V>(Infallible, PhantomData<(K, V)>);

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

impl Encode<Vec<u8>> for Bytes {
    fn serialize<S: Serializer>(value: &Vec<u8>, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(value)
    }
}

impl Decode<Vec<u8>> for Bytes {
    fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        serde_bytes::ByteBuf::deserialize(deserializer).map(serde_bytes::ByteBuf::into_vec)
    }
}

/// A fixed-length id (a uuid, a hash) a world keeps as an array, on the wire as the WIT's
/// `list<u8>` is: its bytes, length first.
impl<const N: usize> Encode<[u8; N]> for Bytes {
    fn serialize<S: Serializer>(value: &[u8; N], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(value)
    }
}

impl<const N: usize> Decode<[u8; N]> for Bytes {
    fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<[u8; N], D::Error> {
        let bytes = serde_bytes::ByteBuf::deserialize(deserializer)?;
        <[u8; N]>::try_from(bytes.as_slice()).map_err(|_| {
            serde::de::Error::invalid_length(bytes.len(), &format!("{N} bytes").as_str())
        })
    }
}

/// A result whose value is a fixed-length id held as an array (`Bytes`) and whose error is
/// plain: what a call answering an id (a new block's) answers.
pub type FallibleBytes = Fallible<Bytes, Plain>;

impl<T, S: Encode<T>> Encode<Vec<T>> for List<S> {
    fn serialize<Z: Serializer>(value: &Vec<T>, serializer: Z) -> Result<Z::Ok, Z::Error> {
        serializer.collect_seq(value.iter().map(Encoded::<S, T>::new))
    }
}

impl<T, S: Decode<T>> Decode<Vec<T>> for List<S> {
    fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<T>, D::Error> {
        let items = Vec::<Decoded<S, T>>::deserialize(deserializer)?;
        Ok(items.into_iter().map(|item| item.0).collect())
    }
}

impl<T, S: Encode<T>> Encode<Option<T>> for Optional<S> {
    fn serialize<Z: Serializer>(value: &Option<T>, serializer: Z) -> Result<Z::Ok, Z::Error> {
        match value {
            Some(value) => serializer.serialize_some(&Encoded::<S, T>::new(value)),
            None => serializer.serialize_none(),
        }
    }
}

impl<T, S: Decode<T>> Decode<Option<T>> for Optional<S> {
    fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<T>, D::Error> {
        let value = Option::<Decoded<S, T>>::deserialize(deserializer)?;
        Ok(value.map(|value| value.0))
    }
}

#[derive(Deserialize)]
#[serde(rename = "Result")]
enum Outcome<T, E> {
    Ok(T),
    Err(E),
}

impl<T, E, S: Encode<T>, F: Encode<E>> Encode<Result<T, E>> for Fallible<S, F> {
    fn serialize<Z: Serializer>(value: &Result<T, E>, serializer: Z) -> Result<Z::Ok, Z::Error> {
        match value {
            Ok(value) => serializer.serialize_newtype_variant(
                "Result",
                0,
                "Ok",
                &Encoded::<S, T>::new(value),
            ),
            Err(error) => serializer.serialize_newtype_variant(
                "Result",
                1,
                "Err",
                &Encoded::<F, E>::new(error),
            ),
        }
    }
}

impl<T, E, S: Decode<T>, F: Decode<E>> Decode<Result<T, E>> for Fallible<S, F> {
    fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Result<T, E>, D::Error> {
        Ok(
            match Outcome::<Decoded<S, T>, Decoded<F, E>>::deserialize(deserializer)? {
                Outcome::Ok(value) => Ok(value.0),
                Outcome::Err(error) => Err(error.0),
            },
        )
    }
}

impl<K, V, KS: Encode<K>, VS: Encode<V>> Encode<BTreeMap<K, V>> for Map<KS, VS> {
    fn serialize<Z: Serializer>(value: &BTreeMap<K, V>, serializer: Z) -> Result<Z::Ok, Z::Error> {
        serializer.collect_map(
            value
                .iter()
                .map(|(key, value)| (Encoded::<KS, K>::new(key), Encoded::<VS, V>::new(value))),
        )
    }
}

impl<K: Ord, V, KS: Decode<K>, VS: Decode<V>> Decode<BTreeMap<K, V>> for Map<KS, VS> {
    fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<BTreeMap<K, V>, D::Error> {
        // A serde visitor local to this decode, whose phantom only carries its four type parameters.
        #[allow(clippy::type_complexity)]
        struct Entries<K, V, KS, VS>(PhantomData<fn() -> (K, V, KS, VS)>);

        impl<'de, K: Ord, V, KS: Decode<K>, VS: Decode<V>> Visitor<'de> for Entries<K, V, KS, VS> {
            type Value = BTreeMap<K, V>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a map")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                let mut map = BTreeMap::new();
                while let Some((key, value)) =
                    access.next_entry::<Decoded<KS, K>, Decoded<VS, V>>()?
                {
                    map.insert(key.0, value.0);
                }
                Ok(map)
            }
        }

        deserializer.deserialize_map(Entries::<K, V, KS, VS>(PhantomData))
    }
}

macro_rules! tuples {
    ($(($($index:tt $value:ident $shape:ident),+))*) => {$(
        impl<$($value, $shape: Encode<$value>),+> Encode<($($value,)+)> for ($($shape,)+) {
            fn serialize<Z: Serializer>(
                value: &($($value,)+),
                serializer: Z,
            ) -> Result<Z::Ok, Z::Error> {
                ($(Encoded::<$shape, $value>::new(&value.$index),)+).serialize(serializer)
            }
        }

        impl<$($value, $shape: Decode<$value>),+> Decode<($($value,)+)> for ($($shape,)+) {
            fn deserialize<'de, D: Deserializer<'de>>(
                deserializer: D,
            ) -> Result<($($value,)+), D::Error> {
                let value = <($(Decoded<$shape, $value>,)+)>::deserialize(deserializer)?;
                Ok(($(value.$index.0,)+))
            }
        }
    )*};
}

tuples! {
    (0 T0 S0)
    (0 T0 S0, 1 T1 S1)
    (0 T0 S0, 1 T1 S1, 2 T2 S2)
    (0 T0 S0, 1 T1 S1, 2 T2 S2, 3 T3 S3)
    (0 T0 S0, 1 T1 S1, 2 T2 S2, 3 T3 S3, 4 T4 S4)
    (0 T0 S0, 1 T1 S1, 2 T2 S2, 3 T3 S3, 4 T4 S4, 5 T5 S5)
    (0 T0 S0, 1 T1 S1, 2 T2 S2, 3 T3 S3, 4 T4 S4, 5 T5 S5, 6 T6 S6)
    (0 T0 S0, 1 T1 S1, 2 T2 S2, 3 T3 S3, 4 T4 S4, 5 T5 S5, 6 T6 S6, 7 T7 S7)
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

pub fn serialize<S: Encode<T>, T, Z: Serializer>(
    value: &T,
    serializer: Z,
) -> Result<Z::Ok, Z::Error> {
    S::serialize(value, serializer)
}

pub fn deserialize<'de, S: Decode<T>, T, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    S::deserialize(deserializer)
}

pub fn encode<S: Encode<T>, T>(value: &T) -> Vec<u8> {
    crate::encode(&Encoded::<S, T>::new(value))
}

pub fn decode<S: Decode<T>, T>(bytes: &[u8]) -> Option<T> {
    crate::decode::<Decoded<S, T>>(bytes).map(|value| value.0)
}
