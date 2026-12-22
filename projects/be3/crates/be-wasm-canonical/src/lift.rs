//! What the generated code lifts with: a value in memory is read whole and taken apart from its
//! bytes, and a flat one is taken from the bits of the core values it came in.

use crate::{LONGEST, Memory, check};

/// A core wasm value's bits, as the canonical ABI carries a variant's payload: an i32 or f32 is
/// the low half.
pub trait Core {
    fn bits(self) -> u64;
}

impl Core for i32 {
    fn bits(self) -> u64 {
        u64::from(self as u32)
    }
}

impl Core for i64 {
    fn bits(self) -> u64 {
        self as u64
    }
}

impl Core for f32 {
    fn bits(self) -> u64 {
        u64::from(self.to_bits())
    }
}

impl Core for f64 {
    fn bits(self) -> u64 {
        self.to_bits()
    }
}

/// The `SIZE` bytes at `at`, of a value aligned to `align`.
pub fn value<const SIZE: usize>(
    memory: &mut impl Memory,
    at: u32,
    align: u32,
) -> Result<[u8; SIZE], String> {
    check(memory, at, SIZE as u64, align)?;
    let mut bytes = [0; SIZE];
    memory.read(at, &mut bytes);
    Ok(bytes)
}

/// The bytes of a list of `length` elements of `size` bytes at `at`.
pub fn list(
    memory: &mut impl Memory,
    at: u32,
    length: u32,
    size: u32,
    align: u32,
) -> Result<Vec<u8>, String> {
    let bytes = u64::from(length) * u64::from(size);
    if bytes > LONGEST {
        return Err(format!("a list or string of {bytes} bytes is too long"));
    }
    check(memory, at, bytes, align)?;
    let mut read = vec![0; bytes as usize];
    memory.read(at, &mut read);
    Ok(read)
}

pub fn string(memory: &mut impl Memory, at: u32, length: u32) -> Result<String, String> {
    String::from_utf8(list(memory, at, length, 1, 1)?)
        .map_err(|error| format!("a string is not UTF-8: {error}"))
}

pub fn char(bits: u32) -> Result<char, String> {
    char::from_u32(bits).ok_or_else(|| format!("{bits:#x} is no character"))
}

/// Why a variant's, enum's, option's or result's `case` traps.
pub fn no_case(name: &str, case: u32) -> String {
    format!("{name} has no case {case}")
}

/// The bytes of a number at `offset` of a value's.
#[inline]
pub fn at<const SIZE: usize>(bytes: &[u8], offset: usize) -> [u8; SIZE] {
    let mut read = [0; SIZE];
    read.copy_from_slice(&bytes[offset..offset + SIZE]);
    read
}
