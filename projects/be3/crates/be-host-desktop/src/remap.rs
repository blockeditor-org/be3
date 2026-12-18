#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

#[cfg(not(target_os = "linux"))]
pub fn load_cached(_cached: Option<Vec<u8>>) {}

/// Remaps run only on Linux.
#[cfg(not(target_os = "linux"))]
pub fn apply(_run: Option<(String, String, Vec<u8>)>) {}
