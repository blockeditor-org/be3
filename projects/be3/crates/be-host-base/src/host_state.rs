use std::fmt;

mod kept;
mod store;

pub use kept::{Keeper, Kept, Write, open_or_clear, parse_uuid, settings};
pub use store::{Held, HostStateStore};

/// The file the host's own state is kept in, in the device's data directory.
pub const HOST_STATE_FILE: &str = "host.sqlite3";

#[derive(Clone, Debug)]
pub struct HostStateError(String);

impl fmt::Display for HostStateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for HostStateError {}

impl From<String> for HostStateError {
    fn from(message: String) -> Self {
        Self(message)
    }
}

impl From<be_wasm_schema::Error> for HostStateError {
    fn from(error: be_wasm_schema::Error) -> Self {
        Self(error.to_string())
    }
}

impl From<rusqlite::Error> for HostStateError {
    fn from(error: rusqlite::Error) -> Self {
        Self(error.to_string())
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
