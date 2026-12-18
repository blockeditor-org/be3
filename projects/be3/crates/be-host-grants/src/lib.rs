//! What a host grants the instances its root spawns.
//!
//! - `published`: the interfaces the host publishes its editors, and which a platform offers.
//! - `platform_grant`: the platform's interfaces an instance is granted, as its app's manifest
//!   asks, and which instance is the shell's.

pub mod platform_grant;
pub mod published;
