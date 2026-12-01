//! The host's crates running in a guest (plans/host_as_platform_adapter.md, step 5d), for their
//! tests. Its spawner sends it commands as frames, a command's words, and hears one report frame
//! for each, `failed` and why if it failed:
//!
//! - `keep APP`: opens `host.sqlite3` in its granted directory (`/data`) through be-host-base's
//!   `HostStateStore`, keeps APP as the one warm app, and reports `kept CLIENT`, this device's
//!   client id;
//! - `read`: opens it again and reports `read CLIENT APPS`, the warm apps joined by commas.

/// The id its manifest gives it.
pub const APP_ID: &str = "be3.host-stack-guest-testing";

/// Its entry point's name among the staged files.
pub const ENTRY: &str = "host-stack.wasm";

#[cfg(target_arch = "wasm32")]
mod guest;
