//! The block stack's instance (plans/host_as_platform_adapter.md, step 5d3): a standalone
//! module, linked with wasi-libc whole as SQLite needs, that serves `be3:stack`
//! (crates/be-wasm-stack-api) from be-host-stack's `instance::Entry`. The root spawns it with a
//! directory, timers and the sandbox granted, and a network for an account with a server.

/// The id its manifest gives it.
pub const APP_ID: &str = "be3.stack";

/// Its entry point's name among the staged files.
pub const ENTRY: &str = "stack.wasm";

#[cfg(target_arch = "wasm32")]
be_wasm_guest_abi::guest!(be_host_stack::instance::Entry);
