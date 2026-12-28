//! Writing values: into bytes, or only counting them (`encoded_len`).

use crate::wire::{Key, LENGTH_16, LENGTH_32, LENGTH_64, SHORT, Wire};
use crate::{Encode, Error, ErrorKind, Integer, MAX_DEPTH};

/// Whether what is written is for those alone it is written to, the more so the later in this
/// order. A newtype says so of its values, `#[schema(secrecy = ...)]`.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub enum Secrecy {
    #[default]
    Open,
    /// It tells that what comes after it may hold a secret.
    Ahead,
    /// It holds a secret.
    Held,
}

/// Where encoding writes: bytes, or, counting, only how many there would be. A length is a byte
/// set once its contents are written; the contents of one that takes more move only at the end
/// (`into_bytes`), all of them at once, so they move once however deep they nest.
pub struct Writer {
    bytes: Option<Vec<u8>>,
    len: usize,
    /// The lengths past `SHORT`, each with where its byte is.
    long: Vec<(usize, u64)>,
    /// Counting, the last few bytes written, which say how wide an integer is.
    last: [u8; 16],
    /// How many messages and lists the value being written is inside.
    depth: u32,
    secrecy: Secrecy,
}

impl Writer {
    pub fn new() -> Self {
        Writer {
            bytes: Some(Vec::new()),
            len: 0,
            long: Vec::new(),
            last: [0; 16],
            depth: 0,
            secrecy: Secrecy::Open,
        }
    }

    /// A writer that only counts.
    pub fn counting() -> Self {
        Writer {
            bytes: None,
            ..Self::new()
        }
    }

    /// Another writer into bytes, as deep as this one: for parts written apart to be sorted
    /// (map entries, set elements).
    pub fn apart(&self) -> Self {
        Writer {
            depth: self.depth,
            ..Self::new()
        }
    }

    /// Says that what is written is at least as secret as `secrecy`.
    pub fn mark(&mut self, secrecy: Secrecy) {
        self.secrecy = self.secrecy.max(secrecy);
    }

    /// How secret what is written is.
    pub fn secrecy(&self) -> Secrecy {
        self.secrecy
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn into_bytes(self) -> Vec<u8> {
        let Writer {
            bytes,
            len,
            mut long,
            ..
        } = self;
        let mut out = bytes.unwrap_or_default();
        if long.is_empty() {
            return out;
        }
        long.sort_unstable();
        // Back to front, each stretch between two long lengths goes to its place.
        let mut from = out.len();
        crate::reserve_zeroing(&mut out, len - from);
        out.resize(len, 0);
        let mut to = len;
        for (at, length) in long.into_iter().rev() {
            let stretch = at + 1..from;
            to -= stretch.len();
            out.copy_within(stretch, to);
            let (prefix, size) = prefix(length);
            to -= size;
            out[to..to + size].copy_from_slice(&prefix[..size]);
            from = at;
        }
        out
    }

    pub fn bytes(&mut self, bytes: &[u8]) {
        match &mut self.bytes {
            Some(out) => {
                crate::reserve_zeroing(out, bytes.len());
                out.extend_from_slice(bytes);
            }
            None if bytes.len() <= self.last.len() => {
                self.last[..bytes.len()].copy_from_slice(bytes);
            }
            None => {}
        }
        self.len += bytes.len();
    }

    /// Takes back the last `count` bytes.
    fn take_back(&mut self, count: usize) {
        self.len -= count;
        if let Some(out) = &mut self.bytes {
            out.truncate(out.len() - count);
        }
    }

    /// Where the next byte goes.
    fn at(&self) -> usize {
        self.bytes.as_ref().map_or(0, Vec::len)
    }

    /// Makes `wire` the wire type of the key at `at`: its first byte's low four bits.
    fn set_wire(&mut self, at: usize, wire: Wire) {
        if let Some(out) = &mut self.bytes {
            out[at] = (out[at] & 0xf0) | wire as u8;
        }
    }

    pub fn key(&mut self, key: Key, wire: Wire) {
        if key.is_short() {
            return self.bytes(&[(key.id as u8) << 4 | wire as u8]);
        }
        self.bytes(&[wire as u8]);
        let mut bits =
            (u64::from(key.id) << 2) | (u64::from(key.no_copy) << 1) | u64::from(key.critical);
        while bits >= 0x80 {
            self.bytes(&[bits as u8 | 0x80]);
            bits >>= 7;
        }
        self.bytes(&[bits as u8]);
    }

    /// Writes how long what follows is.
    pub(crate) fn prefix(&mut self, length: u64) {
        let (prefix, size) = prefix(length);
        self.bytes(&prefix[..size]);
    }

    /// Writes a length, `body`, then sets the length to what `body` wrote; a level deeper when
    /// `wire` nests. Answers the contents' length.
    pub fn length(
        &mut self,
        wire: Wire,
        body: impl FnOnce(&mut Self) -> Result<(), Error>,
    ) -> Result<usize, Error> {
        if wire.nests() {
            if self.depth >= MAX_DEPTH {
                return Err(Error::new(ErrorKind::TooDeep));
            }
            self.depth += 1;
        }
        let (at, start) = (self.at(), self.len + 1);
        self.bytes(&[0]);
        body(self)?;
        if wire.nests() {
            self.depth -= 1;
        }
        let length = self.len - start;
        match &mut self.bytes {
            Some(out) if length <= SHORT.into() => out[at] = length as u8,
            Some(_) => self.long.push((at, length as u64)),
            None => {}
        }
        self.len += prefix(length as u64).1 - 1;
        Ok(length)
    }

    /// `value` as a list item or a field's value: with its length first if it has one.
    pub fn value<T: Encode + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        if T::WIRE.has_length() {
            self.length(T::WIRE, |w| value.encode(w)).map(drop)
        } else {
            value.encode(self)
        }
    }

    /// `value` as the field `key` names, even when it is absent (an enum's variant, or what
    /// `Some` holds). A message with no fields is written as nothing (`Wire::Empty`), and an
    /// integer in the fewest bytes that hold it.
    pub fn field<T: Encode + ?Sized>(&mut self, key: Key, value: &T) -> Result<(), Error> {
        if T::WIRE == Wire::Message {
            return self.message(key, |w| value.encode(w));
        }
        if let Some(integer) = T::INTEGER {
            return self.integer(key, integer, value);
        }
        self.key(key, T::WIRE);
        self.value(value)
    }

    fn integer<T: Encode + ?Sized>(
        &mut self,
        key: Key,
        integer: Integer,
        value: &T,
    ) -> Result<(), Error> {
        let at = self.at();
        self.key(key, T::WIRE);
        value.encode(self)?;
        let size = T::WIRE.fixed_size().unwrap_or_default();
        let written = match &self.bytes {
            Some(out) => &out[out.len() - size..],
            None => &self.last[..size],
        };
        let wire = integer.narrowest(written);
        self.take_back(size - wire.fixed_size().unwrap_or(size));
        self.set_wire(at, wire);
        Ok(())
    }

    /// A value of wire type `wire` from its bytes alone (`Reader::raw_value`).
    pub fn raw_value(&mut self, wire: Wire, contents: &[u8]) {
        if wire.has_length() {
            self.prefix(contents.len() as u64);
        }
        self.bytes(contents);
    }

    /// The field `key` names from its value's bytes alone (`Reader::raw_field`). A message with
    /// no fields is written as nothing, as `field` writes it.
    pub fn raw_field(&mut self, key: Key, wire: Wire, contents: &[u8]) {
        let wire = match wire {
            Wire::Message if contents.is_empty() => Wire::Empty,
            wire => wire,
        };
        self.key(key, wire);
        self.raw_value(wire, contents);
    }

    /// The field `key` names, holding a message `body` writes, or nothing when it writes no
    /// fields.
    pub fn message(
        &mut self,
        key: Key,
        body: impl FnOnce(&mut Self) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let at = self.at();
        self.key(key, Wire::Message);
        if self.length(Wire::Message, body)? == 0 {
            self.take_back(1);
            self.set_wire(at, Wire::Empty);
        }
        Ok(())
    }

    /// The field `key` names, holding nothing: a unit variant.
    pub fn empty(&mut self, key: Key) {
        self.key(key, Wire::Empty);
    }

    /// A list's header: its items' wire type and how many there are.
    pub fn list_header(&mut self, wire: Wire, count: usize) {
        self.bytes(&[wire as u8]);
        self.prefix(count as u64);
    }
}

/// `length` as it is written, and in how many bytes: one up to `SHORT`, else a byte saying how
/// many follow and the fewest that hold it.
fn prefix(length: u64) -> ([u8; 9], usize) {
    let (first, size) = match length {
        _ if length <= SHORT.into() => (length as u8, 1),
        _ if length < 1 << 16 => (LENGTH_16, 3),
        _ if length < 1 << 32 => (LENGTH_32, 5),
        _ => (LENGTH_64, 9),
    };
    let mut prefix = [first; 9];
    prefix[1..].copy_from_slice(&length.to_le_bytes());
    (prefix, size)
}

impl Default for Writer {
    fn default() -> Self {
        Writer::new()
    }
}
