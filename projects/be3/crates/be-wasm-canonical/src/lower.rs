use crate::{Guest, LONGEST, Memory, Realloc, check};

/// A result as it is laid out in the guest's memory, before any of it is there.
pub struct Lowering {
    /// The result itself, then each list and string in it in the order the canonical ABI asks
    /// the guest for their room: a list before those in its elements.
    parts: Vec<Part>,
}

struct Part {
    align: u32,
    bytes: Vec<u8>,
    /// Where the pointer to it goes: the part and the offset in it. The result has none.
    pointer: (usize, usize),
}

impl Lowering {
    /// Room for a result of `size` bytes, its part 0.
    pub fn new(size: usize, align: u32) -> Self {
        Self {
            parts: vec![Part {
                align,
                bytes: vec![0; size],
                pointer: (0, 0),
            }],
        }
    }

    pub fn put<const SIZE: usize>(&mut self, part: usize, offset: usize, bytes: [u8; SIZE]) {
        self.parts[part].bytes[offset..offset + SIZE].copy_from_slice(&bytes);
    }

    /// Room for a list of `length` elements of `size` bytes whose pointer and length are at
    /// `offset` of `part`, as a part of its own.
    pub fn list(
        &mut self,
        part: usize,
        offset: usize,
        length: usize,
        size: usize,
        align: u32,
    ) -> Result<usize, String> {
        self.filled(part, offset, length, vec![0; length * size], align)
    }

    /// A list of bytes, or a string.
    pub fn bytes(&mut self, part: usize, offset: usize, bytes: Vec<u8>) -> Result<(), String> {
        self.filled(part, offset, bytes.len(), bytes, 1).map(|_| ())
    }

    fn filled(
        &mut self,
        part: usize,
        offset: usize,
        length: usize,
        bytes: Vec<u8>,
        align: u32,
    ) -> Result<usize, String> {
        if bytes.len() as u64 > LONGEST {
            return Err(format!(
                "a list or string of {} bytes is too long to answer",
                bytes.len()
            ));
        }
        self.put(part, offset + 4, (length as u32).to_le_bytes());
        self.parts.push(Part {
            align,
            bytes,
            pointer: (part, offset),
        });
        Ok(self.parts.len() - 1)
    }

    /// Writes the result at `at`, or leaves it owed when it holds lists.
    pub fn give(self, guest: &mut impl Guest, at: u32) -> Result<(), String> {
        let Self { parts } = self;
        check(guest, at, parts[0].bytes.len() as u64, parts[0].align)?;
        match parts.len() {
            1 => guest.write(at, &parts[0].bytes),
            _ => guest.owe(Owed { at, parts }),
        }
        Ok(())
    }
}

/// A result that holds lists, whose room the guest has yet to be asked for.
pub struct Owed {
    at: u32,
    parts: Vec<Part>,
}

impl Owed {
    /// Asks the guest for room for each list and writes the result. The guest may call no import
    /// meanwhile: its host refuses it.
    pub fn pay(self, guest: &mut impl Realloc) -> Result<(), String> {
        let Self { at, mut parts } = self;
        let mut places = vec![at];
        for index in 1..parts.len() {
            let Part {
                align,
                ref bytes,
                pointer: (part, offset),
            } = parts[index];
            let size = bytes.len() as u32;
            let place = guest.realloc(align, size)?;
            check(guest, place, u64::from(size), align)?;
            parts[part].bytes[offset..offset + 4].copy_from_slice(&place.to_le_bytes());
            places.push(place);
        }
        for (part, place) in parts.iter().zip(places) {
            Memory::write(guest, place, &part.bytes);
        }
        Ok(())
    }
}
