//! One encoding for everything be3 saves or sends, defined once, by the Rust type.
//!
//! What it leaves out, and why, is in
//! projects/be3/decisions/everything_saved_or_signed_uses_one_format.md. No type is
//! frozen yet; projects/be3/plans/freezing_block_types.md says what comes before the first is.
//!
//! `#[derive(Schema)]` on a struct or enum implements `Encode` and `Decode`. Every type says
//! whether it is `#[schema(frozen)]` (no breaking changes: older builds must keep reading what
//! newer ones write) or `#[schema(unfrozen)]` (change it however it needs), and a frozen type
//! may hold only frozen types, which the compiler checks through `Encode::FROZEN`. Each field and
//! variant is written with an id from the crate's `schema.lock` (be-wasm-schema-lock), which
//! ./scripts/verify keeps: the source may reorder members freely, and a removed member's id is
//! never given again.
//!
//! Every type describes its bytes (`Encode::describe`, a `Descriptor`), built from its members'
//! types' descriptors, so what is checked is the bytes, not how the source spells a type: a type
//! alias, another crate's type and a hand-written impl are seen through. A frozen type's
//! descriptor and golden bytes (its `examples`, encoded) are recorded in its crate's
//! `schema.frozen`, and the test the derive adds for it refuses a build that could not read what
//! older builds wrote or would write what they could not read (crate::frozen). `dump_as` dumps
//! bytes named by a type's descriptor.
//!
//! Enums are open by default, since hosts, apps and servers ship separately: each has a
//! `#[schema(unknown)] Other(UnknownVariant)` case, unless `#[schema(closed)]` marks it one that
//! must never grow, or `#[schema(grows)]` one that may, and is refused with a variant this build
//! does not know. Whatever holds a type that grows is refused with it, up to something that keeps
//! what it cannot read, so a frozen type holding one is marked `#[schema(grows)]` too. A field of a type the format does not know is written as another that it
//! does, `#[schema(with = Via)]` (`Via`). One made to be written in the place of another whose
//! members it has, such as a stored form of a type that changes with the server, says
//! `#[schema(mirrors = Other)]`, and has its `Via` made.
//!
//! A newtype says how secret each of its values is, `#[schema(secrecy = ...)]` with a
//! `fn(&Self) -> Secrecy`, and `encode_telling` says how secret what it wrote is, however deep the
//! newtype: be-wasm-ops says so in the frame that carries it.
//!
//! The encoding is tagged, as protobuf's is, and made to decode fast rather than to be small
//! (compression, a layer of its own, wins size back:
//! projects/be3/decisions/chunks_are_packed_with_zstd_before_they_are_sealed.md). A
//! message is fields, each a key and a value, and a value alone (`encode`) is field 1 of one, so
//! what is outermost can change as a field does. What follows was measured
//! (projects/be3/decisions/numbers_are_written_in_the_fewest_fixed_bytes.md):
//!
//! - **A key** is a byte, `id << 4 | wire`. A field whose id is above 15 or which has a flag has an
//!   id of 0 there, then a varint of `id << 2 | no_copy << 1 | critical`.
//! - **The wire type** (`Wire`) says how to read or skip the value: nothing, 1, 2, 4, 8 or 16
//!   bytes little-endian, a block reference, or a length and that many bytes of bytes, a message, a
//!   list, packed numbers or the hashes of the parts a value was stored in. Four of the sixteen
//!   are spare.
//! - **A length**, or a list's count, is a byte up to 252. Else the byte is 253, 254 or 255 and the
//!   length is in the 2, 4 or 8 bytes after it, little-endian. Only its shortest form is read. It
//!   is held against the bytes there are before anything is allocated for it. The encoder leaves a
//!   byte for each and moves what is after the longer ones once, at the end, however deep they nest.
//! - **A field's integer** is in the fewest of 1, 2, 4, 8 or 16 bytes from which widening gives it
//!   back: with zeros, or with the sign bit when it is signed (so -1 is one byte, and 200 two in an
//!   `i64`). It decodes from any width up to its type's, so widening a field reads old data; a
//!   signed one never reads as unsigned, or the reverse, in a frozen type (`compatible`). A float
//!   keeps its type's width.
//! - **A list of numbers is packed**: a byte naming the element type, then their memory,
//!   little-endian, so on a little-endian machine (every one be3 runs on) it encodes and decodes
//!   as one copy. `Vec<u8>` and the like are bytes. An integer that is any other list's or set's
//!   item keeps its type's width.
//!
//! So:
//!
//! - **Unknown data can be walked without the schema**: a message, a list and bytes have wire
//!   types of their own, so `references` finds every block reference (`Reference`) in a value a
//!   newer build wrote, and `dump` prints any value.
//! - **A reader skips what it does not know.** An unknown field is skipped, or kept and
//!   written back by a `#[schema(unknown)] rest: Unknown` field, which a frozen struct has unless
//!   it says why it needs none: `#[schema(drops_unknown = "it is made once")]`, or
//!   `#[schema(gains_critical)]`, when each field it gains is critical. A
//!   `#[schema(never_critical)]` one has no such field, ever, as every build reads it. An enum with a
//!   `#[schema(unknown)] Other(UnknownVariant)` case keeps variants it does not know.
//! - **Changes older builds must not misread are marked so**, in the key. A `#[schema(critical)]`
//!   member is one a reader that does not know it refuses (`ErrorKind::NotUnderstood`) rather
//!   than skipping. A `#[schema(no_copy)]` field is one such a reader may read past but never
//!   writes back (it is dropped, not kept), for a field whose meaning depends on others.
//! - **A missing field decodes as its default** where the type has one (`Decode::absent`), or as
//!   the field's own `#[schema(default = ...)]`. A field added to a frozen type must have one.
//! - **`Kept<T>`** holds a value's bytes and decodes them on demand, keeping them when they do
//!   not decode, so one value an older build cannot read does not fail the whole.
//! - **Encoding is canonical**: fields by id, a field equal to its default left out (but a value
//!   alone, a variant's and what `Some` holds are always written), integers and lengths in their
//!   fewest bytes, an empty message written as nothing, map entries and set elements sorted by their
//!   encoded bytes, NaN as one bit pattern, and -0.0 as itself, which is not the default 0.0; the
//!   same value is always the same bytes, so encoded values can be hashed and signed, and
//!   `decode_canonical` refuses any other bytes.
//! - **Decoding borrows where it can**: `&'de str` and `&'de [u8]` point into the input.
//! - **Untrusted input is safe to decode**: values nest at most `MAX_DEPTH` deep, in encoding as
//!   in decoding; no length is trusted before the bytes it claims are there; and what decoding
//!   allocates is held to a budget proportional to the input (`decode_with_budget`).
//! - **Errors say where**: an error carries the path of fields it was found under.
//!
//! `usize` and `isize` are not encoded (the derive refuses them): their width differs between
//! wasm32 and 64-bit hosts.

extern crate self as be_wasm_schema;

mod describe;
pub mod frozen;
mod head;
mod impls;
pub mod interface;
mod kept;
mod walk;
mod wire;
mod writer;

use std::cell::Cell;
use std::fmt;

pub use be_wasm_schema_derive::Schema;
pub use describe::{Definition, Describer, Descriptor, Growth, Member, Shape, compatible};
pub use head::{decode_head, encode_head};
pub use kept::{Kept, Raw, Unknown, UnknownVariant};
pub use walk::{dump, dump_as, levels, map_references, references};
pub use wire::{Items, ItemsReader, Key, Nested, Number, Packed, Reader, Reference, Value, Wire};
pub use writer::{Secrecy, Writer};

/// Zeroes `bytes` in place, in a way the compiler keeps: what a buffer held (a password) is then
/// gone from it.
pub fn scrub(bytes: &mut [u8]) {
    // unsafe(memory)
    unsafe { std::ptr::write_bytes(bytes.as_mut_ptr(), 0, bytes.len()) };
    // Neither reordered past nor optimised away as a dead store: the fence keeps it in place,
    // and `black_box`, which the compiler must assume reads `bytes`, is what keeps the memset
    // from being removed before the buffer is freed.
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    std::hint::black_box(bytes);
}

/// Encoded bytes zeroed when they are dropped, wherever that is: what an answer carries, or the
/// key of a map, written apart to be sorted. Read them through `Deref`; they are neither cloned nor shown.
#[derive(Default, Eq, PartialEq)]
pub struct ZeroedBytes(Vec<u8>);

impl From<Vec<u8>> for ZeroedBytes {
    fn from(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }
}

impl std::ops::Deref for ZeroedBytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.0
    }
}

impl Drop for ZeroedBytes {
    fn drop(&mut self) {
        scrub(&mut self.0);
        // And the spare capacity, which a buffer handed in may hold stale bytes in.
        let spare = self.0.spare_capacity_mut();
        // unsafe(memory)
        unsafe { std::ptr::write_bytes(spare.as_mut_ptr(), 0, spare.len()) };
        std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
        std::hint::black_box(&mut self.0);
    }
}

impl std::fmt::Debug for ZeroedBytes {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{} bytes", self.0.len())
    }
}

/// Makes room in `buffer` for `more` bytes as `Vec::reserve` does, but by moving them into a
/// buffer twice as big and zeroing the one left, so growing leaves no copy of what it held
/// behind (an encoded secret).
pub fn reserve_zeroing(buffer: &mut Vec<u8>, more: usize) {
    if buffer.capacity() - buffer.len() >= more {
        return;
    }
    let wanted = (buffer.len() + more).max(buffer.capacity() * 2).max(64);
    let mut grown = Vec::with_capacity(wanted);
    grown.extend_from_slice(buffer);
    scrub(buffer);
    *buffer = grown;
}

#[cfg(any(test, feature = "fuzzing"))]
pub mod fuzz;

/// How deep values may nest: a message or a list holding another counts a level, in encoding as
/// in decoding. Deeper is refused, as `ErrorKind::TooDeep`. Fixed, since data nested deeper
/// than one build allows would be unreadable by it: it may rise, never fall. A wasm guest's stack
/// holds some eight times as many.
pub const MAX_DEPTH: u32 = 128;

/// What a decode may allocate when no budget is given: this much, plus `BUDGET_PER_BYTE` for
/// each byte of input.
pub const BUDGET_BASE: u64 = 1 << 20;
pub const BUDGET_PER_BYTE: u64 = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// The input ended inside a value, or packed numbers ended inside one.
    Truncated,
    /// A key with id zero, or not in its shortest form.
    BadKey,
    /// A wire type or a type of packed numbers this build does not know, which a later one may
    /// have added.
    UnknownForm,
    /// A length or a list's count not in its shortest form.
    BadLength,
    Wire {
        expected: Wire,
        found: Wire,
    },
    /// Packed numbers of another type than the list holds, and not a narrower one of its kind.
    Number {
        expected: Number,
        found: Number,
    },
    /// A list whose items are not the type it holds, or whose count is not what it holds.
    BadList,
    /// A field with no value to default to was missing.
    Missing,
    /// A field given twice, by id.
    Repeated(u32),
    /// A map with a key given twice, or a set with an element given twice.
    RepeatedKey,
    /// An enum with no variant, or more than one.
    NotOneVariant,
    /// A variant this enum does not know and has no `#[schema(unknown)]` case for.
    UnknownVariant(u32),
    /// A field or variant marked must-understand that this type does not know, by id: data
    /// from a newer build that changed in a way this one cannot read.
    NotUnderstood(u32),
    /// A bool, char or nonzero number that is not one, a duration's nanoseconds past a second,
    /// or an array of the wrong length.
    OutOfRange,
    Utf8,
    /// Values nested deeper than `MAX_DEPTH`.
    TooDeep,
    /// A length past what this machine can address.
    TooLarge,
    /// Decoding would allocate more than its budget.
    OverBudget,
    /// Bytes `decode_canonical` refused: not what encoding the value gives.
    NotCanonical,
    /// Bytes after the value.
    Trailing(usize),
}

/// What went wrong, and under which fields (`Type.field`, outermost first).
#[derive(Clone, PartialEq, Eq)]
pub struct Error {
    pub kind: ErrorKind,
    /// Innermost first, as they are added while the error leaves each field.
    path: Vec<&'static str>,
}

impl Error {
    pub fn new(kind: ErrorKind) -> Self {
        Error {
            kind,
            path: Vec::new(),
        }
    }

    /// Whether what was read may be a newer build's, by any change `compatible` allows or a limit
    /// raised since, rather than what no build that shares the type writes. In doubt it is: what
    /// is taken for damage is written over.
    pub fn is_newer(&self) -> bool {
        match self.kind {
            ErrorKind::UnknownForm
            | ErrorKind::UnknownVariant(_)
            | ErrorKind::NotUnderstood(_)
            // A nonzero number that may be zero since, which a field leaves out, or a list where an
            // array was.
            | ErrorKind::OutOfRange
            | ErrorKind::Missing
            // Bytes where text was.
            | ErrorKind::Utf8
            // Keys told apart by a field added since.
            | ErrorKind::RepeatedKey
            | ErrorKind::NotCanonical
            | ErrorKind::TooDeep
            | ErrorKind::OverBudget => true,
            ErrorKind::Wire { expected, found } => expected.may_become(found),
            ErrorKind::Number { expected, found } => found.widens(expected),
            ErrorKind::Truncated
            | ErrorKind::BadKey
            | ErrorKind::BadLength
            | ErrorKind::BadList
            | ErrorKind::Repeated(_)
            | ErrorKind::NotOneVariant
            | ErrorKind::TooLarge
            | ErrorKind::Trailing(_) => false,
        }
    }

    /// The error, found under field `name`.
    pub fn within(mut self, name: &'static str) -> Self {
        self.path.push(name);
        self
    }

    /// The fields it was found under, outermost first.
    pub fn path(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.path.iter().rev().copied()
    }
}

impl From<ErrorKind> for Error {
    fn from(kind: ErrorKind) -> Self {
        Error::new(kind)
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, name) in self.path().enumerate() {
            if index > 0 {
                f.write_str(" > ")?;
            }
            f.write_str(name)?;
        }
        if !self.path.is_empty() {
            f.write_str(": ")?;
        }
        write!(f, "{:?}", self.kind)
    }
}

impl std::error::Error for Error {}

/// How a type's values sit in a list of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListForm {
    /// A list (`Wire::List`) of items of the type's wire type.
    Items,
    /// Bytes (`Wire::Bytes`): `u8`.
    Bytes,
    /// Packed numbers (`Wire::Packed`) of this type.
    Packed(Number),
}

/// How an integer's bytes are widened: a field's integer is written in the fewest of 1, 2, 4, 8 or
/// 16 bytes that hold it, from which widening gives it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Integer {
    /// With zeros.
    Unsigned,
    /// With its sign bit.
    Signed,
}

impl Integer {
    /// The wire type of the fewest bytes that hold the integer `bytes` are, little-endian.
    #[inline]
    pub(crate) fn narrowest(self, bytes: &[u8]) -> Wire {
        let mut wide = [0; 16];
        wide[..bytes.len()].copy_from_slice(bytes);
        let wide = u128::from_le_bytes(wide);
        let unused = u128::BITS - 8 * bytes.len() as u32;
        let bits = match self {
            Integer::Unsigned => u128::BITS - wide.leading_zeros(),
            // The bits after its sign bit's last repeat, and one to hold the sign.
            Integer::Signed => {
                let value = (wide << unused).cast_signed() >> unused;
                u128::BITS + 1 - (value ^ (value >> 127)).leading_zeros()
            }
        };
        match bits {
            0..=8 => Wire::Fixed8,
            9..=16 => Wire::Fixed16,
            17..=32 => Wire::Fixed32,
            33..=64 => Wire::Fixed64,
            _ => Wire::Fixed128,
        }
    }
}

impl ListForm {
    pub const fn wire(self) -> Wire {
        match self {
            ListForm::Items => Wire::List,
            ListForm::Bytes => Wire::Bytes,
            ListForm::Packed(_) => Wire::Packed,
        }
    }
}

/// A type the format can write.
pub trait Encode {
    const WIRE: Wire;

    /// Whether the type is frozen: whether every later build must read what this one writes.
    /// A frozen type may hold only frozen types (the derive checks it at compile time), and a
    /// generic one marked so is frozen exactly when what it is given is.
    const FROZEN: bool;

    /// Whether a later build may write a value of it that this one refuses, as it holds an enum
    /// that is `#[schema(grows)]`. So only what keeps a value it cannot read holds it (a model's
    /// register or map entry, signed bytes), or what makes it again (a cache), or another type
    /// marked so. The derive checks it of a frozen type at compile time, and what drops a value it
    /// cannot read (`Field::DROPS` of be-block-model, a `Blob`'s header) of any.
    const GROWS: bool = false;

    /// How its values sit in a list.
    const LIST: ListForm = ListForm::Items;

    /// Which integer it is, if it is one: a field's is written narrow (`Integer`). In a list it
    /// keeps its type's width.
    const INTEGER: Option<Integer> = None;

    /// What the derive checks at compile time, forced by `encode`: that a frozen type holds only
    /// frozen types, and one that grows only if it is marked `#[schema(grows)]` too.
    #[doc(hidden)]
    const SCHEMA_CHECKS: () = ();

    /// The value alone: its fixed bytes, or a length-prefixed value's contents, whose length
    /// whoever holds it writes.
    fn encode(&self, w: &mut Writer) -> Result<(), Error>;

    /// What its bytes are: a shape, with a named type's definition given to `d` (crate::describe).
    /// A hand-written impl describes what it writes, as the derive does from the members.
    fn describe(d: &mut Describer) -> Shape;

    /// Values of the type whose encodings a frozen type's record keeps as golden bytes
    /// (crate::frozen): one of each kind it can be (each variant of an enum), with lists,
    /// options and maps holding examples `depth` levels down and empty below. A hand-written
    /// impl a frozen type holds gives at least one.
    fn examples(depth: u32) -> Vec<Self>
    where
        Self: Sized,
    {
        let _ = depth;
        Vec::new()
    }

    /// Whether this is what a missing field decodes as, so a field holding it is left out.
    fn is_absent(&self) -> bool {
        false
    }

    /// The value as the field `key` names: left out when absent.
    fn encode_field(&self, key: Key, w: &mut Writer) -> Result<(), Error> {
        if self.is_absent() {
            Ok(())
        } else {
            w.field(key, self)
        }
    }

    /// A list's contents, as `Self::LIST` says: by default a list of items, each length first
    /// where it has one.
    fn encode_list(items: &[Self], w: &mut Writer) -> Result<(), Error>
    where
        Self: Sized,
    {
        w.list_header(Self::WIRE, items.len());
        for item in items {
            w.value(item)?;
        }
        Ok(())
    }
}

/// A list's contents as `T::LIST` says, from references to its items: what a type encoded as
/// another (a newtype, a `Box`) writes for a list of itself, so its list is the other's. Packed
/// numbers and bytes are the items' fixed encodings one after another, as their memory is.
pub fn encode_items<'a, T: Encode + 'a>(
    items: impl ExactSizeIterator<Item = &'a T>,
    w: &mut Writer,
) -> Result<(), Error> {
    match T::LIST {
        ListForm::Items => {
            w.list_header(T::WIRE, items.len());
            for item in items {
                w.value(item)?;
            }
        }
        ListForm::Bytes => {
            for item in items {
                item.encode(w)?;
            }
        }
        ListForm::Packed(number) => {
            w.bytes(&[number as u8]);
            for item in items {
                item.encode(w)?;
            }
        }
    }
    Ok(())
}

/// A type the format can read from bytes that live for `'de`.
pub trait Decode<'de>: Encode + Sized {
    /// Whether a missing field of this type decodes (as `absent`). The derive checks that
    /// every field added to a frozen type does.
    const OPTIONAL: bool = false;

    /// What the derive checks at compile time, forced by `decode`: that a field added to a frozen
    /// type decodes when missing.
    #[doc(hidden)]
    const SCHEMA_CHECKS: () = ();

    fn decode(value: Value<'de>) -> Result<Self, Error>;

    /// What a missing field decodes as, if anything.
    fn absent() -> Option<Self> {
        None
    }

    /// A field, from its value if it was there.
    fn decode_field(value: Option<Value<'de>>) -> Result<Self, Error> {
        match value {
            Some(value) => Self::decode(value),
            None => Self::absent().ok_or(Error::new(ErrorKind::Missing)),
        }
    }

    /// A list, as `Encode::encode_list` wrote it.
    fn decode_list(value: Value<'de>) -> Result<Vec<Self>, Error> {
        let mut items = ItemsReader::of(value, Self::WIRE)?;
        charge_items::<Self>(items.len())?;
        let mut decoded = Vec::with_capacity(items.len());
        while let Some(item) = items.next() {
            decoded.push(Self::decode(item?)?);
        }
        items.finish()?;
        Ok(decoded)
    }
}

// unsafe(memory)
/// A type whose value zeroes what it holds when it is dropped, as a `#[secret]` argument of an
/// interface must (`be_wasm_interface`): a secret decoded before a later argument failed to
/// decode is then zeroed as it drops. A plain `Vec<u8>` or `String` does not, nor does a type
/// holding one, so only a type that zeroes itself implements this, by hand. A type made to
/// travel as one (`Via`, a bindgen `with` type) that wraps one implements it too, once it zeroes
/// what it holds: the check sees the type a parameter names, not what it wraps.
///
/// # Safety
///
/// It is a promise the compiler cannot check: each implementation is one, that every secret the
/// value holds is zeroed when it drops.
pub unsafe trait ZeroesOnDrop {}

/// How a type the format does not know travels: as `Self`, a type it does, made from the value
/// and back. A field of that type marked `#[schema(with = Self)]` is written as `Self`.
/// `#[schema(mirrors = T)]` makes it for a type of the same members.
pub trait Via<T>: Sized {
    fn to(value: &T) -> Result<Self, Error>;
    fn into_value(self) -> Result<T, Error>;

    /// Examples of what a value travels as, as `Encode::examples` gives them. One that reads only
    /// some of what `Self` can be gives those that it reads.
    fn via_examples(depth: u32) -> Vec<Self>
    where
        Self: Encode,
    {
        Self::examples(depth)
    }
}

/// A pointer-sized number, which is not encoded since its width differs between wasm32 and
/// 64-bit hosts, as a fixed-width one: `#[schema(with = u32)] index: usize`. A value that does
/// not fit is refused, either way, as `ErrorKind::OutOfRange`.
macro_rules! via_number {
    ($($wide:ty => $($fixed:ty),*;)*) => {$($(
        impl Via<$wide> for $fixed {
            fn to(value: &$wide) -> Result<Self, Error> {
                <$fixed>::try_from(*value).map_err(|_| Error::new(ErrorKind::OutOfRange))
            }
            fn into_value(self) -> Result<$wide, Error> {
                <$wide>::try_from(self).map_err(|_| Error::new(ErrorKind::OutOfRange))
            }
        }
    )*)*};
}

via_number! {
    usize => u32, u64;
    isize => i32, i64;
}

/// What holds a type written as another (`Option`, `Vec`, a range) is written as the same holder
/// of that other type: `#[schema(with = Option<u64>)] at: Option<usize>`.
impl<T, V: Via<T>> Via<Option<T>> for Option<V> {
    fn to(value: &Option<T>) -> Result<Self, Error> {
        value.as_ref().map(V::to).transpose()
    }
    fn into_value(self) -> Result<Option<T>, Error> {
        self.map(V::into_value).transpose()
    }
}

impl<T, V: Via<T>> Via<Vec<T>> for Vec<V> {
    fn to(value: &Vec<T>) -> Result<Self, Error> {
        value.iter().map(V::to).collect()
    }
    fn into_value(self) -> Result<Vec<T>, Error> {
        self.into_iter().map(V::into_value).collect()
    }
}

/// A range as its start and end: `#[schema(with = (u64, u64))] span: Range<usize>`.
impl<T, V: Via<T>> Via<std::ops::Range<T>> for (V, V) {
    fn to(value: &std::ops::Range<T>) -> Result<Self, Error> {
        Ok((V::to(&value.start)?, V::to(&value.end)?))
    }
    fn into_value(self) -> Result<std::ops::Range<T>, Error> {
        Ok(V::into_value(self.0)?..V::into_value(self.1)?)
    }
}

/// The first of `T`'s examples, if it has one.
pub fn example<T: Encode>(depth: u32) -> Option<T> {
    T::examples(depth).into_iter().next()
}

/// How many derived types' `examples` may be inside each other on a thread before they give
/// none, so a type that holds itself other than through a list or an option (an enum's boxed
/// variant) still gives its examples.
const EXAMPLES_NEST: u32 = 24;

thread_local! {
    static EXAMPLES_DEPTH: Cell<u32> = const { Cell::new(0) };
}

/// `examples` run inside the derived `examples` of another type, or none past `EXAMPLES_NEST`.
#[doc(hidden)]
pub fn examples_within<T>(examples: impl FnOnce() -> Vec<T>) -> Vec<T> {
    let depth = EXAMPLES_DEPTH.with(|cell| cell.replace(cell.get() + 1));
    let found = if depth < EXAMPLES_NEST {
        examples()
    } else {
        Vec::new()
    };
    EXAMPLES_DEPTH.with(|cell| cell.set(depth));
    found
}

/// `value` encoded alone, as `decode` reads it: field 1 of a message (`Value::outermost`). For what
/// keeps it: bytes that go on in a frame say there how secret they are, which `encode_telling`
/// tells.
pub fn encode<T: Encode + ?Sized>(value: &T) -> Result<Vec<u8>, Error> {
    encode_telling(value).map(|(bytes, _)| bytes)
}

/// As `encode`, and how secret `value` is (`#[schema(secrecy = ..)]`).
pub fn encode_telling<T: Encode + ?Sized>(value: &T) -> Result<(Vec<u8>, Secrecy), Error> {
    let mut w = Writer::new();
    w.field(Key::new(1), value)?;
    let secrecy = w.secrecy();
    Ok((w.into_bytes(), secrecy))
}

/// How many bytes `encode` gives, found without writing them.
pub fn encoded_len<T: Encode + ?Sized>(value: &T) -> Result<usize, Error> {
    let mut w = Writer::counting();
    w.field(Key::new(1), value)?;
    Ok(w.len())
}

/// A `T` from exactly `bytes`, as `encode` wrote it, allocating at most `BUDGET_BASE` plus
/// `BUDGET_PER_BYTE` for each byte.
pub fn decode<'de, T: Decode<'de>>(bytes: &'de [u8]) -> Result<T, Error> {
    decode_with_budget(bytes, budget_for(bytes))
}

fn budget_for(bytes: &[u8]) -> u64 {
    BUDGET_BASE.saturating_add(BUDGET_PER_BYTE.saturating_mul(bytes.len() as u64))
}

/// A `T` from a value's wire type and bytes alone (`Reader::raw_field`), allocating as `decode`
/// does.
pub fn decode_raw<'de, T: Decode<'de>>(wire: Wire, bytes: &'de [u8]) -> Result<T, Error> {
    let _budget = Budget::start(budget_for(bytes));
    T::decode(Value::of_raw(wire, bytes)?)
}

/// A `T` from the bytes of the one field it was written as (`Encode::encode_field` with id 1),
/// which are none where it is what a missing field reads as.
pub fn decode_held<'de, T: Decode<'de>>(bytes: &'de [u8]) -> Result<T, Error> {
    let _budget = Budget::start(budget_for(bytes));
    T::decode_field(Value::held(bytes, T::WIRE)?)
}

/// As `decode`, allocating at most `budget` bytes.
pub fn decode_with_budget<'de, T: Decode<'de>>(bytes: &'de [u8], budget: u64) -> Result<T, Error> {
    let _budget = Budget::start(budget);
    let value = Value::held(bytes, T::WIRE)?.ok_or(Error::new(ErrorKind::Missing))?;
    T::decode(value)
}

/// As `decode`, refusing any bytes but the ones encoding the value gives: for bytes that are
/// hashed or compared.
pub fn decode_canonical<'de, T: Decode<'de>>(bytes: &'de [u8]) -> Result<T, Error> {
    let value = decode::<T>(bytes)?;
    if encode(&value)? == bytes {
        Ok(value)
    } else {
        Err(Error::new(ErrorKind::NotCanonical))
    }
}

thread_local! {
    static BUDGET: Cell<Option<u64>> = const { Cell::new(None) };
}

/// The allocation budget of the decode in progress on this thread, put back as it was when
/// dropped (a `Kept` decoded inside another decode has its own).
struct Budget(Option<u64>);

impl Budget {
    fn start(budget: u64) -> Self {
        Budget(BUDGET.with(|cell| cell.replace(Some(budget))))
    }
}

impl Drop for Budget {
    fn drop(&mut self) {
        BUDGET.with(|cell| cell.set(self.0));
    }
}

/// Takes `bytes` from the budget of the decode in progress, failing once it is spent. Outside
/// a decode (a type's `decode` called directly) there is no budget.
pub fn charge(bytes: u64) -> Result<(), Error> {
    BUDGET.with(|cell| match cell.get() {
        None => Ok(()),
        Some(left) if left >= bytes => {
            cell.set(Some(left - bytes));
            Ok(())
        }
        Some(_) => Err(Error::new(ErrorKind::OverBudget)),
    })
}

/// Charges for a vector of `count` `T`s.
pub fn charge_items<T>(count: usize) -> Result<(), Error> {
    charge((count as u64).saturating_mul(size_of::<T>().max(1) as u64))
}

/// A field or variant a type does not know: its id, unless it is marked must-understand.
pub fn understood(key: Key) -> Result<u32, Error> {
    if key.critical {
        Err(Error::new(ErrorKind::NotUnderstood(key.id)))
    } else {
        Ok(key.id)
    }
}

/// The one field of an enum's message: the variant's key and value.
pub fn variant(value: Value<'_>) -> Result<(Key, Value<'_>), Error> {
    let mut reader = Reader::of(value)?;
    if reader.is_empty() {
        return Err(Error::new(ErrorKind::NotOneVariant));
    }
    let field = reader.field()?;
    if !reader.is_empty() {
        return Err(Error::new(ErrorKind::NotOneVariant));
    }
    Ok(field)
}

/// Stores `value` as the field `id` read in a message, refusing it a second time.
pub fn once<'de>(slot: &mut Option<Value<'de>>, id: u32, value: Value<'de>) -> Result<(), Error> {
    match slot.replace(value) {
        Some(_) => Err(Error::new(ErrorKind::Repeated(id))),
        None => Ok(()),
    }
}

#[cfg(test)]
mod frozen_example;
#[cfg(test)]
mod tests;
