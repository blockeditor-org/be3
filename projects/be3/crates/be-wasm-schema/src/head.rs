//! A message of exactly two fields, a header and then bytes, which may be long and are kept apart
//! from it and read by range (a file's payload): all of it but those bytes, written and read alone.
//! The bytes' field is there even when they are none, so a header with nothing after it is one cut
//! short. Whatever is added later goes in the header, as a field beside the two would be written after the
//! bytes.

use std::ops::Range;

use crate::wire::{Key, Reader, Wire};
use crate::{Decode, Encode, Error, ErrorKind, Writer, understood};

const HEADER: u32 = 1;
const PAYLOAD: u32 = 2;

/// The message of `header` and `length` bytes, without the bytes, which come after.
pub fn encode_head<H: Encode>(header: &H, length: u64) -> Result<Vec<u8>, Error> {
    let mut w = Writer::new();
    header.encode_field(Key::new(HEADER), &mut w)?;
    w.key(Key::new(PAYLOAD), Wire::Bytes);
    w.prefix(length);
    Ok(w.into_bytes())
}

/// Where the bytes are of a message that starts with `prefix`, of any header: none for a message of
/// no such two fields.
pub fn payload_range(prefix: &[u8]) -> Option<Range<u64>> {
    let mut reader = Reader::new(prefix);
    loop {
        match reader.tag().ok()? {
            (Key { id: PAYLOAD, .. }, Wire::Bytes) => {
                let length = reader.long_length().ok()?;
                let start = (prefix.len() - reader.remaining()) as u64;
                return Some(start..start.checked_add(length)?);
            }
            (_, wire) => {
                reader.value(wire).ok()?;
            }
        }
    }
}

/// The header, and where in the message the bytes are, from what `encode_head` wrote or anything
/// that starts with it.
pub fn decode_head<'de, H: Decode<'de>>(prefix: &'de [u8]) -> Result<(H, Range<u64>), Error> {
    let mut reader = Reader::new(prefix);
    let mut header = None;
    let payload = loop {
        let (key, wire) = reader.tag()?;
        match key.id {
            HEADER => crate::once(&mut header, HEADER, reader.value(wire)?)?,
            PAYLOAD if wire == Wire::Bytes => {
                let length = reader.long_length()?;
                let start = (prefix.len() - reader.remaining()) as u64;
                let end = start.checked_add(length);
                break start..end.ok_or_else(|| Error::new(ErrorKind::TooLarge))?;
            }
            PAYLOAD => {
                return Err(Error::new(ErrorKind::Wire {
                    expected: Wire::Bytes,
                    found: wire,
                }));
            }
            _ => {
                understood(key)?;
                reader.value(wire)?;
            }
        }
    };
    let _budget = crate::Budget::start(crate::budget_for(prefix));
    Ok((H::decode_field(header)?, payload))
}
