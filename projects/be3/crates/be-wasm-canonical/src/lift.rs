//! What the generated code lifts with: a value in memory is read whole and taken apart from its
//! bytes, and a flat one is taken from the bits of the core values it came in.

use crate::{Guest, Memory, check};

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
    guest: &mut impl Guest,
    at: u32,
    length: u32,
    size: u32,
    align: u32,
) -> Result<Vec<u8>, String> {
    let bytes = u64::from(length) * u64::from(size);
    check(guest, at, bytes, align)?;
    guest.budget().spend(bytes)?;
    let mut read = vec![0; bytes as usize];
    guest.read(at, &mut read);
    Ok(read)
}

pub fn string(guest: &mut impl Guest, at: u32, length: u32) -> Result<String, String> {
    String::from_utf8(list(guest, at, length, 1, 1)?).map_err(|error| {
        // What it says all the same, which may be why the guest stops (`panic`).
        let start = &error.as_bytes()[..error.as_bytes().len().min(1 << 10)];
        let text = String::from_utf8_lossy(start);
        format!("a string is not UTF-8: {error}: {text}")
    })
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
