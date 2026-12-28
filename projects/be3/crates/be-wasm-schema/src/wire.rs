//! What the bytes are: wire types, keys, values as read, and the readers.

use crate::{Error, ErrorKind, MAX_DEPTH};

/// How a value is laid out, which a reader needs to skip it: the key's low four bits. Values 12
/// to 15 are spare, for wire types a later build adds (a reader refuses them as
/// `UnknownForm`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wire {
    /// No bytes: a unit variant, or a message whose fields are all left out.
    Empty = 0,
    Fixed8 = 1,
    Fixed16 = 2,
    Fixed32 = 3,
    Fixed64 = 4,
    Fixed128 = 5,
    /// A block reference: 16 bytes, which `references` finds without the schema.
    Reference = 6,
    /// A length, then that many bytes: a string, or bytes.
    Bytes = 7,
    /// A length, then fields.
    Message = 8,
    /// A length, then the items' wire type (1 byte), their count (written as a length is) and the
    /// items, each as a field's value would be.
    List = 9,
    /// A length, then the numbers' type (`Number`, 1 byte) and their little-endian bytes.
    Packed = 10,
    /// A value kept elsewhere: a length, then the wire type it stands for (1 byte) and
    /// the SHA-256 of each part whose contents, one after another, are its own. Whoever splits
    /// a value so puts it back before it is decoded (be-block-model's parts.rs).
    Parts = 11,
}

impl Wire {
    pub fn of(nibble: u8) -> Option<Wire> {
        Some(match nibble {
            0 => Wire::Empty,
            1 => Wire::Fixed8,
            2 => Wire::Fixed16,
            3 => Wire::Fixed32,
            4 => Wire::Fixed64,
            5 => Wire::Fixed128,
            6 => Wire::Reference,
            7 => Wire::Bytes,
            8 => Wire::Message,
            9 => Wire::List,
            10 => Wire::Packed,
            11 => Wire::Parts,
            _ => return None,
        })
    }

    /// Whether a later build may write as `found` what is written as this now: a wider number, or
    /// something where there was nothing (`()` become a struct or an option).
    pub(crate) fn may_become(self, found: Wire) -> bool {
        match (self, found) {
            (Wire::Empty, _) => true,
            (Wire::Reference, _) | (_, Wire::Reference | Wire::Empty) => false,
            _ => match (self.fixed_size(), found.fixed_size()) {
                (Some(size), Some(wider)) => size < wider,
                _ => false,
            },
        }
    }

    /// Whether a value of this wire type has a length first.
    pub const fn has_length(self) -> bool {
        matches!(
            self,
            Wire::Bytes | Wire::Message | Wire::List | Wire::Packed | Wire::Parts
        )
    }

    /// Whether a value of this wire type holds others, and so counts a level of nesting.
    pub const fn nests(self) -> bool {
        matches!(self, Wire::Message | Wire::List)
    }

    /// How many bytes a fixed-size value takes.
    pub const fn fixed_size(self) -> Option<usize> {
        match self {
            Wire::Empty => Some(0),
            Wire::Fixed8 => Some(1),
            Wire::Fixed16 => Some(2),
            Wire::Fixed32 => Some(4),
            Wire::Fixed64 => Some(8),
            Wire::Fixed128 | Wire::Reference => Some(16),
            _ => None,
        }
    }
}

/// The longest length written in one byte. Above it the byte says how many follow, holding the
/// length little-endian: `LENGTH_16` two, `LENGTH_32` four, `LENGTH_64` eight.
pub(crate) const SHORT: u8 = 0xfc;
pub(crate) const LENGTH_16: u8 = 0xfd;
pub(crate) const LENGTH_32: u8 = 0xfe;
pub(crate) const LENGTH_64: u8 = 0xff;

/// The type of packed numbers: the byte after a packed list's length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Number {
    I8 = 1,
    U16 = 2,
    I16 = 3,
    U32 = 4,
    I32 = 5,
    U64 = 6,
    I64 = 7,
    U128 = 8,
    I128 = 9,
    F32 = 10,
    F64 = 11,
    Bool = 12,
    Char = 13,
}

impl Number {
    pub fn of(byte: u8) -> Option<Number> {
        Some(match byte {
            1 => Number::I8,
            2 => Number::U16,
            3 => Number::I16,
            4 => Number::U32,
            5 => Number::I32,
            6 => Number::U64,
            7 => Number::I64,
            8 => Number::U128,
            9 => Number::I128,
            10 => Number::F32,
            11 => Number::F64,
            12 => Number::Bool,
            13 => Number::Char,
            _ => return None,
        })
    }

    /// Whether a list of these reads a list of `narrower` numbers, each widened (`widened`).
    pub fn widens(self, narrower: Number) -> bool {
        use Number::{F32, F64, I8, I16, I32, I64, I128, U16, U32, U64, U128};
        let within = |kind: &[Number]| kind.contains(&self) && kind.contains(&narrower);
        self.size() > narrower.size()
            && (within(&[U16, U32, U64, U128])
                || within(&[I8, I16, I32, I64, I128])
                || within(&[F32, F64]))
    }

    /// `item`, a `narrower` number's bytes, as this one's, which `widens` it.
    pub fn widened(self, narrower: Number, item: &[u8]) -> Vec<u8> {
        if let (Number::F64, Ok(bytes)) = (self, item.try_into()) {
            return f64::from(f32::from_le_bytes(bytes)).to_le_bytes().to_vec();
        }
        let signed = matches!(
            narrower,
            Number::I8 | Number::I16 | Number::I32 | Number::I64
        );
        let negative = signed && item.last().is_some_and(|byte| byte & 0x80 != 0);
        let mut wide = item.to_vec();
        wide.resize(self.size(), if negative { 0xff } else { 0 });
        wide
    }

    pub const fn size(self) -> usize {
        match self {
            Number::I8 | Number::Bool => 1,
            Number::U16 | Number::I16 => 2,
            Number::U32 | Number::I32 | Number::F32 | Number::Char => 4,
            Number::U64 | Number::I64 | Number::F64 => 8,
            Number::U128 | Number::I128 => 16,
        }
    }
}

/// A field's id and its two flags: `critical`, a reader that does not know the field must
/// refuse the value rather than skip it; `no_copy`, a reader that does not know it may skip it
/// but must not write it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub id: u32,
    pub critical: bool,
    pub no_copy: bool,
}

impl Key {
    pub const fn new(id: u32) -> Self {
        Key {
            id,
            critical: false,
            no_copy: false,
        }
    }

    pub const fn flagged(id: u32, critical: bool, no_copy: bool) -> Self {
        Key {
            id,
            critical,
            no_copy,
        }
    }

    /// Whether it takes the one byte a key takes when its id is below 16 and it has no flag.
    pub(crate) const fn is_short(self) -> bool {
        self.id < 16 && !self.critical && !self.no_copy
    }
}

/// A block reference: the id of a block, which `references` finds wherever it is in a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Reference(pub [u8; 16]);

impl From<uuid::Uuid> for Reference {
    fn from(id: uuid::Uuid) -> Self {
        Reference(id.into_bytes())
    }
}

impl From<Reference> for uuid::Uuid {
    fn from(reference: Reference) -> Self {
        uuid::Uuid::from_bytes(reference.0)
    }
}

/// A message's fields, and how many levels may still nest below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nested<'de> {
    pub bytes: &'de [u8],
    pub(crate) depth: u32,
}

/// A list's items: their wire type, how many, and their bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Items<'de> {
    pub wire: Wire,
    pub count: usize,
    /// The items one after another, each as a field's value is.
    pub bytes: &'de [u8],
    pub(crate) depth: u32,
}

impl<'de> Items<'de> {
    /// The items of a list's `contents` (`Reader::raw_value`), for what moves them about without
    /// knowing their types.
    pub fn of(contents: &'de [u8]) -> Result<Self, Error> {
        Self::within(contents, MAX_DEPTH)
    }

    fn within(contents: &'de [u8], depth: u32) -> Result<Self, Error> {
        let mut reader = Reader::new(contents);
        let wire =
            Wire::of(reader.array::<1>()?[0]).ok_or_else(|| Error::new(ErrorKind::UnknownForm))?;
        let count = reader.length()?;
        Ok(Items {
            wire,
            count,
            bytes: &contents[reader.at..],
            depth,
        })
    }
}

/// Packed numbers: their type and little-endian bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packed<'de> {
    pub number: Number,
    pub bytes: &'de [u8],
}

/// A value as read, before its type decodes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value<'de> {
    Empty,
    Fixed8(u8),
    Fixed16(u16),
    Fixed32(u32),
    Fixed64(u64),
    Fixed128(u128),
    Reference(Reference),
    Bytes(&'de [u8]),
    Message(Nested<'de>),
    List(Items<'de>),
    Packed(Packed<'de>),
    /// What `Wire::Parts` says.
    Parts(&'de [u8]),
}

impl<'de> Value<'de> {
    pub fn wire(&self) -> Wire {
        match self {
            Value::Empty => Wire::Empty,
            Value::Fixed8(_) => Wire::Fixed8,
            Value::Fixed16(_) => Wire::Fixed16,
            Value::Fixed32(_) => Wire::Fixed32,
            Value::Fixed64(_) => Wire::Fixed64,
            Value::Fixed128(_) => Wire::Fixed128,
            Value::Reference(_) => Wire::Reference,
            Value::Bytes(_) => Wire::Bytes,
            Value::Message(_) => Wire::Message,
            Value::List(_) => Wire::List,
            Value::Packed(_) => Wire::Packed,
            Value::Parts(_) => Wire::Parts,
        }
    }

    pub(crate) fn mismatch(&self, expected: Wire) -> Error {
        Error::new(ErrorKind::Wire {
            expected,
            found: self.wire(),
        })
    }

    /// The value `encode` wrote as `bytes`: field 1 of a message holding nothing else, so that what
    /// is outermost can change as a field does. A field a newer build put beside it is skipped,
    /// unless it is marked must-understand.
    pub fn outermost(bytes: &'de [u8]) -> Result<Self, Error> {
        Value::held_as_any(bytes)?.ok_or_else(|| Error::new(ErrorKind::Missing))
    }

    /// `outermost`, or nothing where `bytes` hold no such field. One of wire type `likely`, a
    /// constant to who asks, is read in a few instructions where it is asked for; any other (an
    /// integer in fewer bytes than its type's) by a call that looks at what it is.
    #[inline(always)]
    pub(crate) fn held(bytes: &'de [u8], likely: Wire) -> Result<Option<Self>, Error> {
        if bytes.first() == Some(&(1 << 4 | likely as u8)) {
            let mut reader = Reader::new(&bytes[1..]);
            let value = reader.value(likely)?;
            if reader.is_empty() {
                return Ok(Some(value));
            }
        }
        Self::held_as_any(bytes)
    }

    fn held_as_any(bytes: &'de [u8]) -> Result<Option<Self>, Error> {
        let mut found = None;
        let mut reader = Reader::new(bytes);
        while !reader.is_empty() {
            let (key, value) = reader.field()?;
            match key.id {
                1 if found.is_some() => return Err(Error::new(ErrorKind::Repeated(1))),
                1 => found = Some(value),
                _ => {
                    crate::understood(key)?;
                }
            }
        }
        Ok(found)
    }

    /// A value from its wire type and bytes alone (`Reader::raw_value`).
    pub(crate) fn of_raw(wire: Wire, bytes: &'de [u8]) -> Result<Self, Error> {
        if wire.has_length() {
            return Value::of_contents(wire, bytes, MAX_DEPTH);
        }
        let mut reader = Reader::new(bytes);
        let value = reader.value(wire)?;
        if !reader.is_empty() {
            return Err(Error::new(ErrorKind::Trailing(reader.remaining())));
        }
        Ok(value)
    }

    /// A length-prefixed value from its contents.
    pub(crate) fn of_contents(wire: Wire, bytes: &'de [u8], depth: u32) -> Result<Self, Error> {
        Ok(match wire {
            Wire::Bytes => Value::Bytes(bytes),
            Wire::Parts => Value::Parts(bytes),
            Wire::Message => Value::Message(Nested { bytes, depth }),
            Wire::List => Value::List(Items::within(bytes, depth)?),
            Wire::Packed => {
                let (&number, bytes) = bytes
                    .split_first()
                    .ok_or_else(|| Error::new(ErrorKind::Truncated))?;
                let number =
                    Number::of(number).ok_or_else(|| Error::new(ErrorKind::UnknownForm))?;
                if bytes.len() % number.size() != 0 {
                    return Err(Error::new(ErrorKind::Truncated));
                }
                Value::Packed(Packed { number, bytes })
            }
            _ => unreachable!("only length-prefixed wire types have contents"),
        })
    }

    pub fn bytes(self) -> Result<&'de [u8], Error> {
        match self {
            Value::Bytes(bytes) => Ok(bytes),
            other => Err(other.mismatch(Wire::Bytes)),
        }
    }

    pub fn packed(self) -> Result<Packed<'de>, Error> {
        match self {
            Value::Packed(packed) => Ok(packed),
            other => Err(other.mismatch(Wire::Packed)),
        }
    }

    /// The value as an unsigned number of at most 128 bits, from any fixed width.
    pub fn unsigned(self) -> Result<u128, Error> {
        Ok(match self {
            Value::Fixed8(value) => value.into(),
            Value::Fixed16(value) => value.into(),
            Value::Fixed32(value) => value.into(),
            Value::Fixed64(value) => value.into(),
            Value::Fixed128(value) => value,
            other => return Err(other.mismatch(Wire::Fixed64)),
        })
    }

    /// The value as a signed number, its fixed width sign-extended.
    pub fn signed(self) -> Result<i128, Error> {
        Ok(match self {
            Value::Fixed8(value) => (value as i8).into(),
            Value::Fixed16(value) => (value as i16).into(),
            Value::Fixed32(value) => (value as i32).into(),
            Value::Fixed64(value) => (value as i64).into(),
            Value::Fixed128(value) => value as i128,
            other => return Err(other.mismatch(Wire::Fixed64)),
        })
    }
}

/// Reads the fields of a message, borrowing from it.
pub struct Reader<'de> {
    bytes: &'de [u8],
    at: usize,
    /// How many levels the values it reads may still nest.
    depth: u32,
}

impl<'de> Reader<'de> {
    /// Reads `bytes` as the outermost message.
    pub fn new(bytes: &'de [u8]) -> Self {
        Reader {
            bytes,
            at: 0,
            depth: MAX_DEPTH,
        }
    }

    /// Reads inside `value`, a message (or nothing, a message with no fields): a level deeper.
    pub fn of(value: Value<'de>) -> Result<Self, Error> {
        match value {
            Value::Message(nested) => Ok(Reader {
                bytes: nested.bytes,
                at: 0,
                depth: nested
                    .depth
                    .checked_sub(1)
                    .ok_or_else(|| Error::new(ErrorKind::TooDeep))?,
            }),
            Value::Empty => Ok(Reader {
                bytes: &[],
                at: 0,
                depth: 0,
            }),
            other => Err(other.mismatch(Wire::Message)),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.at == self.bytes.len()
    }

    pub fn remaining(&self) -> usize {
        self.bytes.len() - self.at
    }

    /// The address of the next byte it reads.
    pub(crate) fn address(&self) -> usize {
        self.bytes.as_ptr() as usize + self.at
    }

    #[inline(always)]
    fn take(&mut self, length: usize) -> Result<&'de [u8], Error> {
        let end = self
            .at
            .checked_add(length)
            .ok_or_else(|| Error::new(ErrorKind::Truncated))?;
        let bytes = self
            .bytes
            .get(self.at..end)
            .ok_or_else(|| Error::new(ErrorKind::Truncated))?;
        self.at = end;
        Ok(bytes)
    }

    #[inline(always)]
    fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        Ok(self.take(N)?.try_into().expect("N bytes"))
    }

    /// A length as the writer writes one (`Writer::length`), which only its shortest form is read
    /// from. No longer than this machine can hold.
    fn length(&mut self) -> Result<usize, Error> {
        usize::try_from(self.long_length()?).map_err(|_| Error::new(ErrorKind::TooLarge))
    }

    /// As `length`, of any length: that of bytes read by range.
    #[inline(always)]
    pub(crate) fn long_length(&mut self) -> Result<u64, Error> {
        let first = self.array::<1>()?[0];
        let (length, least) = match first {
            0..=SHORT => return Ok(first.into()),
            LENGTH_16 => (
                u16::from_le_bytes(self.array()?).into(),
                u64::from(SHORT) + 1,
            ),
            LENGTH_32 => (u32::from_le_bytes(self.array()?).into(), 1 << 16),
            LENGTH_64 => (u64::from_le_bytes(self.array()?), 1 << 32),
        };
        if length < least {
            return Err(Error::new(ErrorKind::BadLength));
        }
        Ok(length)
    }

    /// A value of wire type `wire`, as a field's value or a list's item is written.
    #[inline(always)]
    pub fn value(&mut self, wire: Wire) -> Result<Value<'de>, Error> {
        Ok(match wire {
            Wire::Empty => Value::Empty,
            Wire::Fixed8 => Value::Fixed8(self.array::<1>()?[0]),
            Wire::Fixed16 => Value::Fixed16(u16::from_le_bytes(self.array()?)),
            Wire::Fixed32 => Value::Fixed32(u32::from_le_bytes(self.array()?)),
            Wire::Fixed64 => Value::Fixed64(u64::from_le_bytes(self.array()?)),
            Wire::Fixed128 => Value::Fixed128(u128::from_le_bytes(self.array()?)),
            Wire::Reference => Value::Reference(Reference(self.array()?)),
            _ => Value::of_contents(wire, self.raw_value(wire)?, self.depth)?,
        })
    }

    /// A value of wire type `wire` as its bytes alone: its fixed bytes, or what its length
    /// covers.
    pub fn raw_value(&mut self, wire: Wire) -> Result<&'de [u8], Error> {
        let length = match wire.fixed_size() {
            Some(size) => size,
            None => self.length()?,
        };
        self.take(length)
    }

    /// The next field of a message: its key and value.
    pub fn field(&mut self) -> Result<(Key, Value<'de>), Error> {
        let (key, wire) = self.tag()?;
        Ok((key, self.value(wire)?))
    }

    /// The next field of a message as its key, wire type and bytes alone (`raw_value`), for
    /// what moves values about without knowing their types.
    pub fn raw_field(&mut self) -> Result<(Key, Wire, &'de [u8]), Error> {
        let (key, wire) = self.tag()?;
        Ok((key, wire, self.raw_value(wire)?))
    }

    pub(crate) fn tag(&mut self) -> Result<(Key, Wire), Error> {
        let bad = || Error::new(ErrorKind::BadKey);
        let first = self.array::<1>()?[0];
        let wire = Wire::of(first & 0xf).ok_or_else(|| Error::new(ErrorKind::UnknownForm))?;
        if first >> 4 != 0 {
            return Ok((Key::new((first >> 4).into()), wire));
        }
        let mut bits = 0u64;
        // An id is at most 32 bits, so with its flags 34: five bytes of seven.
        for shift in (0..35).step_by(7) {
            let byte = self.array::<1>()?[0];
            bits |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 != 0 {
                continue;
            }
            let key = Key {
                id: u32::try_from(bits >> 2).map_err(|_| bad())?,
                critical: bits & 1 != 0,
                no_copy: bits & 2 != 0,
            };
            let shortest = byte != 0 || shift == 0;
            return match key.id != 0 && !key.is_short() && shortest {
                true => Ok((key, wire)),
                false => Err(bad()),
            };
        }
        Err(bad())
    }
}

/// Reads the items of a list in turn.
pub struct ItemsReader<'de> {
    reader: Reader<'de>,
    wire: Wire,
    left: usize,
    count: usize,
}

impl<'de> ItemsReader<'de> {
    /// The items of `value`, a list of `wire` items: a level deeper.
    pub fn of(value: Value<'de>, wire: Wire) -> Result<Self, Error> {
        let Value::List(items) = value else {
            return Err(value.mismatch(Wire::List));
        };
        if items.wire != wire {
            return Err(Error::new(ErrorKind::BadList));
        }
        Self::any(items)
    }

    /// The items of a list, whatever their wire type.
    pub fn any(items: Items<'de>) -> Result<Self, Error> {
        let depth = items
            .depth
            .checked_sub(1)
            .ok_or_else(|| Error::new(ErrorKind::TooDeep))?;
        // Each item but an empty one takes at least a byte, so a count past what the bytes
        // could hold is refused before anything is allocated for it.
        if items.wire != Wire::Empty && items.count > items.bytes.len() {
            return Err(Error::new(ErrorKind::BadList));
        }
        Ok(ItemsReader {
            reader: Reader {
                bytes: items.bytes,
                at: 0,
                depth,
            },
            wire: items.wire,
            left: items.count,
            count: items.count,
        })
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn wire(&self) -> Wire {
        self.wire
    }

    /// The address of the next item's first byte.
    pub(crate) fn address(&self) -> usize {
        self.reader.address()
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<Result<Value<'de>, Error>> {
        if self.left == 0 {
            return None;
        }
        self.left -= 1;
        Some(self.reader.value(self.wire))
    }

    /// Refuses bytes after the last item.
    pub fn finish(self) -> Result<(), Error> {
        if self.reader.is_empty() {
            Ok(())
        } else {
            Err(Error::new(ErrorKind::BadList))
        }
    }
}
