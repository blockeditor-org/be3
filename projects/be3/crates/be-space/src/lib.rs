//! Space as a root guest (projects/be3/guides/beui/space.md): be-host runs it over another root,
//! the compositor, whose windows it shows as panels in the scene of beui-layer-space's `Space`.
//! Everything it knows of them comes through `be3:root/compositor` (be-wasm-root-api): their
//! latest pictures, and what they ask of whoever shows them. It says what they are to be (their
//! sizes, pixels a point, the focus) and hands them the input its panels are pointed at with,
//! and waits for neither.
//!
//! Only the guest (`guest`, wasm32 alone) needs more than the constants below.

/// Its module, by the path its host ships it at.
pub const ENTRY: &str = "be_space.wasm";

/// The one surface it draws, which fills its window.
pub const SURFACE: u32 = 0;

#[cfg(target_arch = "wasm32")]
mod guest;
