//! The host's crates running in a guest, for their
//! tests. It serves `be3:stack` as the stack's instance does (be-host-stack's
//! `instance::Stack`), its core from a fake one where its granted directory holds `fake-core`,
//! which hands over each secret asked for on its next step, asks to open
//! `https://example.com/sign-in` and shows the notice "The fake core was asked." (reporting
//! "what failed") for each command, and never changes its view. Beside
//! it its spawner sends it commands as frames, a command's words, and hears one report frame
//! for each, `failed` and why if it failed:
//!
//! - `keep APP`: opens `host.sqlite3` in its granted directory (`/data`) through be-host-base's
//!   `HostStateStore`, keeps APP as the one warm app, and reports `kept CLIENT`, this device's
//!   client id, from `accounts.sqlite3` beside it (`AccountStore`);
//! - `read`: opens it again and reports `read CLIENT APPS`, the warm apps joined by commas;
//! - `apps MANIFEST`: adopts the app MANIFEST (its JSON) as the one app it knows, as its host
//!   hands a stack the apps, and reports `adopted`;
//! - `start ORGANIZATION`: starts be-host-stack's block stack for a local account of that
//!   organization (no server), its data in `/data`, starting the type modules of the apps it
//!   adopted through the sandbox its spawner granted it, and reports `started`;
//! - `sign-in ORGANIZATION URL TOKEN ACCOUNT IDENTITY`: `start`, for ACCOUNT on the server at URL
//!   instead, IDENTITY its identity's secret, each byte a number, with commas between;
//! - `restart ORGANIZATION BLOCK`: holds the counter block BLOCK, which the stack's worker sets
//!   about, and starts the stack again before it is done, reporting `restarted`;
//! - `count BLOCK BY TO`: opens the counter block BLOCK, adds BY to it, and reports `counted TO`
//!   once the stack's copy counts TO and nothing waits to be saved; with BY 0 it only reads the
//!   block, reporting `counted N` for whatever it counts once loaded;
//! - `stepped`: reports `stepped N`, how often its instance of the stack counted all it is watched
//!   for.

/// The id its manifest gives it.
pub const APP_ID: &str = "be3.host-stack-guest-testing";

/// Its entry point's name among the staged files.
pub const ENTRY: &str = "host-stack.wasm";

#[cfg(target_arch = "wasm32")]
mod guest;
