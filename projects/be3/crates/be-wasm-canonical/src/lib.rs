//! The host's side of the component model's canonical ABI
//! (https://github.com/WebAssembly/component-model, design/mvp/CanonicalABI.md), for a guest
//! that is a core module: what be-wasm-canonical-bindgen's generated imports run over. It knows no
//! wasm engine: a host gives it the guest's memory (`Memory`) and the guest's own state
//! (`Guest`), natively over V8 and in a browser over the page's.
//!
//! An import lifts its parameters out of the guest, calls the host, and lowers what it answers.
//! Lowering never calls the guest: it lays the result out (`Lowering`) with each list and string
//! in it apart, and one that has none is written at once. One that has some is left with the
//! guest (`Guest::owe`) and written by `Owed::pay` once the import holds nothing of the host's,
//! because writing a list calls the guest's `cabi_realloc`.
//!
//! An `Err` anywhere here is a trap, with why: the host stops the guest.

mod handles;
mod lift;
mod lower;
pub mod unruly;

#[cfg(test)]
mod tests;

pub use handles::Handles;
pub use lift::*;
pub use lower::{Lowering, Owed};

/// The longest list or string, in bytes, that crosses either way.
const LONGEST: u64 = (1 << 28) - 1;

/// How many bytes of lists and strings one call may still hand the host, `LONGEST` in all: records
/// that point many times at one range would otherwise have the host copy it many times over.
pub struct Budget(u64);

impl Default for Budget {
    fn default() -> Self {
        Self(LONGEST)
    }
}

impl Budget {
    fn spend(&mut self, bytes: u64) -> Result<(), String> {
        self.0 = self.0.checked_sub(bytes).ok_or_else(|| {
            format!("the lists and strings of one call are longer than {LONGEST} bytes")
        })?;
        Ok(())
    }
}

/// A guest's linear memory. Each call names bytes `check` found inside it.
pub trait Memory {
    /// How many bytes it has now.
    fn size(&mut self) -> u64;
    fn read(&mut self, at: u32, into: &mut [u8]);
    fn write(&mut self, at: u32, bytes: &[u8]);
}

/// A memory whose guest can be asked for room in it.
pub trait Realloc: Memory {
    /// The guest's `cabi_realloc(0, 0, align, size)`.
    fn realloc(&mut self, align: u32, size: u32) -> Result<u32, String>;
}

/// The guest an import answers.
pub trait Guest: Memory {
    type Host;
    fn handles(&mut self) -> &mut Handles;
    /// What is left for the call being answered.
    fn budget(&mut self) -> &mut Budget;
    /// Calls the host for `function`, or says why there is none to answer.
    fn host<R>(
        &mut self,
        function: &'static str,
        call: impl FnOnce(&mut Self::Host) -> R,
    ) -> Result<R, String>;
    /// Keeps a result that holds lists, for whoever called the import to `pay`.
    fn owe(&mut self, owed: Owed);
}

/// Refuses `size` bytes at `at` that are not aligned to `align` or not all in the memory.
pub fn check(memory: &mut impl Memory, at: u32, size: u64, align: u32) -> Result<(), String> {
    if !at.is_multiple_of(align) {
        return Err(format!("the pointer {at} is not aligned to {align} bytes"));
    }
    let held = memory.size();
    if u64::from(at) + size > held {
        return Err(format!(
            "{size} bytes at {at} run past the guest's memory of {held}"
        ));
    }
    Ok(())
}
