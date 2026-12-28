use std::borrow::Borrow;
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;

use be_wasm_schema::{Decode, Describer, Encode, Error, Key, Shape, Value, Wire, Writer};

/// What an `Encoded` holds without a buffer of its own: a number, a color, a point and an id are
/// all shorter, and a large document is hundreds of thousands of them.
const INLINE: usize = 22;

/// The bytes of one value as a document holds it (`stored`), in place when they are few. Written
/// as bytes are.
#[derive(Clone)]
pub struct Encoded(Repr);

#[derive(Clone)]
enum Repr {
    Inline { length: u8, bytes: [u8; INLINE] },
    Buffer(Box<[u8]>),
}

impl Encoded {
    /// The field `key` names, as `Writer::raw_field` writes it.
    pub(crate) fn field(key: Key, wire: Wire, contents: &[u8]) -> Self {
        // Its key, a byte while it has no flag, then its length, a byte while it is this short.
        let prefix = 1 + usize::from(wire.has_length());
        let length = prefix + contents.len();
        if key != Key::new(1) || length > INLINE || (wire == Wire::Message && contents.is_empty()) {
            let mut w = Writer::new();
            w.raw_field(key, wire, contents);
            return w.into_bytes().into();
        }
        let mut bytes = [0; INLINE];
        bytes[0] = 1 << 4 | wire as u8;
        bytes[1] = contents.len() as u8;
        // Most are numbers and ids, copied at a length known as this compiles.
        match contents.len() {
            4 => bytes[prefix..prefix + 4].copy_from_slice(contents),
            16 => bytes[prefix..prefix + 16].copy_from_slice(contents),
            _ => bytes[prefix..length].copy_from_slice(contents),
        }
        Self(Repr::Inline {
            length: length as u8,
            bytes,
        })
    }
}

impl Deref for Encoded {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match &self.0 {
            Repr::Inline { length, bytes } => &bytes[..usize::from(*length)],
            Repr::Buffer(bytes) => bytes,
        }
    }
}

impl From<&[u8]> for Encoded {
    fn from(from: &[u8]) -> Self {
        if from.len() > INLINE {
            return Self(Repr::Buffer(from.into()));
        }
        let mut bytes = [0; INLINE];
        bytes[..from.len()].copy_from_slice(from);
        Self(Repr::Inline {
            length: from.len() as u8,
            bytes,
        })
    }
}

impl From<Vec<u8>> for Encoded {
    fn from(from: Vec<u8>) -> Self {
        match from.len() > INLINE {
            true => Self(Repr::Buffer(from.into())),
            false => from.as_slice().into(),
        }
    }
}

impl Default for Encoded {
    fn default() -> Self {
        [].as_slice().into()
    }
}

impl fmt::Debug for Encoded {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(formatter)
    }
}

impl PartialEq for Encoded {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}

impl Eq for Encoded {}

impl PartialOrd for Encoded {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Encoded {
    fn cmp(&self, other: &Self) -> Ordering {
        (**self).cmp(&**other)
    }
}

impl Hash for Encoded {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (**self).hash(state);
    }
}

impl Borrow<[u8]> for Encoded {
    fn borrow(&self) -> &[u8] {
        self
    }
}

impl AsRef<[u8]> for Encoded {
    fn as_ref(&self) -> &[u8] {
        self
    }
}

impl Encode for Encoded {
    const WIRE: Wire = <Vec<u8> as Encode>::WIRE;
    const FROZEN: bool = <Vec<u8> as Encode>::FROZEN;

    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        (&**self).encode(w)
    }

    fn describe(d: &mut Describer) -> Shape {
        Vec::<u8>::describe(d)
    }

    fn examples(depth: u32) -> Vec<Self> {
        let examples = Vec::<u8>::examples(depth);
        examples.into_iter().map(Self::from).collect()
    }

    fn is_absent(&self) -> bool {
        self.is_empty()
    }
}

impl<'de> Decode<'de> for Encoded {
    const OPTIONAL: bool = true;

    fn decode(value: Value<'de>) -> Result<Self, Error> {
        <&[u8]>::decode(value).map(Self::from)
    }

    fn absent() -> Option<Self> {
        Some(Self::default())
    }
}
