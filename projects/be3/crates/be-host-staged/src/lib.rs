//! The apps a host stages (`discovery`), and what the block stack's instance is handed of them
//! as it starts (`staged_for_instance`, `device_class`).

pub mod device_class;
pub mod discovery;
// A guest is handed what this reads for it (`discovery::adopt`).
#[cfg(not(be_guest))]
mod instance;

#[cfg(not(be_guest))]
pub use instance::*;
