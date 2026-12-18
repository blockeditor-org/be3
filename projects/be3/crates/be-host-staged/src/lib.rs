//! The apps a host stages (`discovery`), the block types the host provides beside theirs
//! (`host_block_types`), and what the block stack's instance is handed of them as it starts
//! (`staged_for_instance`, `device_class`).

pub mod device_class;
pub mod discovery;
mod host_types;
// A guest is handed what this reads for it (`discovery::adopt`).
#[cfg(not(be_guest))]
mod instance;

pub use host_types::host_block_types;
#[cfg(not(be_guest))]
pub use instance::*;
