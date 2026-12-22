//! A root for the host's tests in be-space's place, which goes wrong: it draws in the
//! left half of its window the first picture of the compositor's window it was given, which it
//! then makes larger, so the host withdraws that picture, and in the right half the last it was
//! given. It draws each at every frame, from its image and from the texture it imported once,
//! whatever the host shows it after.

/// Its module, by the path its host ships it at.
pub const ENTRY: &str = "be_space_testing.wasm";

#[cfg(target_arch = "wasm32")]
mod guest;
