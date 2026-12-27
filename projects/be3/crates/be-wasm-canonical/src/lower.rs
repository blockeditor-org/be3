use crate::{Guest, LONGEST, Memory, Realloc, check};

/// A result as it is laid out in the guest's memory, before any of it is there. One that turns out
/// to hold no list is written without allocating: a call that answers for what may fail, made for
/// every draw (`set-bind-group`), costs no more than its case.
pub struct Lowering<'a> {
    /// The result itself, part 0.
    head: &'a mut [u8],
    /// How much of it, from its start, was put: a case leaves the room of larger ones alone.
    written: usize,
    align: u32,
    /// Each list and string in it, from part 1, in the order the canonical ABI asks the guest for
    /// their room: a list before those in its elements.
    lists: Vec<List>,
}

/// A list or string of a result, apart from the result itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List {
    pub align: u32,
    pub bytes: Vec<u8>,
    /// Where the pointer to it goes: the part (`Lowering::list`) and the offset in it.
    pub pointer: (usize, usize),
}

/// Copied into the guest, a list lives on only there: it may hold a secret.
impl Drop for List {
    fn drop(&mut self) {
        be_wasm_schema::scrub(&mut self.bytes);
    }
}

impl<'a> Lowering<'a> {
    /// Lays out a result in `head`, zeroed bytes of its size.
    pub fn new(head: &'a mut [u8], align: u32) -> Self {
        Self {
            head,
            written: 0,
            align,
            lists: Vec::new(),
        }
    }

    pub fn put<const SIZE: usize>(&mut self, part: usize, offset: usize, bytes: [u8; SIZE]) {
        let end = offset + SIZE;
        let into = match part.checked_sub(1) {
            None => {
                self.written = self.written.max(end);
                &mut *self.head
            }
            Some(list) => &mut self.lists[list].bytes,
        };
        into[offset..end].copy_from_slice(&bytes);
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
        self.lists.push(List {
            align,
            bytes,
            pointer: (part, offset),
        });
        Ok(self.lists.len())
    }

    /// Writes the result at `at`, or leaves it owed when it holds lists.
    pub fn give(self, guest: &mut impl Guest, at: u32) -> Result<(), String> {
        check(guest, at, self.head.len() as u64, self.align)?;
        let head = &self.head[..self.written];
        match self.lists.is_empty() {
            true => guest.write(at, head),
            false => guest.owe(Owed {
                at,
                head: head.to_vec(),
                lists: self.lists,
            }),
        }
        Ok(())
    }
}

/// A result that holds lists, whose room the guest has yet to be asked for.
pub struct Owed {
    /// Where the guest wants the result.
    pub at: u32,
    /// The result itself, its lists' pointers left 0.
    pub head: Vec<u8>,
    pub lists: Vec<List>,
}

impl Owed {
    /// Asks the guest for room for each list and writes the result. The guest may call no import
    /// this answers meanwhile: its host refuses it.
    pub fn pay(self, guest: &mut impl Realloc) -> Result<(), String> {
        let Self {
            at,
            mut head,
            mut lists,
        } = self;
        let mut places = Vec::with_capacity(lists.len());
        for index in 0..lists.len() {
            let List {
                align,
                ref bytes,
                pointer: (part, offset),
            } = lists[index];
            let size = bytes.len() as u32;
            let place = guest.realloc(align, size)?;
            check(guest, place, u64::from(size), align)?;
            let holder = match part.checked_sub(1) {
                None => &mut head,
                Some(list) => &mut lists[list].bytes,
            };
            holder[offset..offset + 4].copy_from_slice(&place.to_le_bytes());
            places.push(place);
        }
        Memory::write(guest, at, &head);
        for (list, place) in lists.iter().zip(places) {
            Memory::write(guest, place, &list.bytes);
        }
        Ok(())
    }
}
