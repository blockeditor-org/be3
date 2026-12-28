use std::fmt;

mod kept;
mod store;

pub use kept::{Keeper, Kept, Write, open, settings};
pub use store::{Held, HostStateStore};

/// The file the host's own state is kept in, in the device's data directory.
pub const HOST_STATE_FILE: &str = "host.sqlite3";

#[derive(Clone, Debug)]
pub struct HostStateError {
    message: String,
    /// Whether what is stored was read and is not what this build stores: another build's, or
    /// damaged, so that reading it again fails the same.
    unreadable: bool,
}

impl HostStateError {
    pub fn unreadable(message: String) -> Self {
        Self {
            message,
            unreadable: true,
        }
    }

    pub fn is_unreadable(&self) -> bool {
        self.unreadable
    }
}

impl fmt::Display for HostStateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for HostStateError {}

impl From<String> for HostStateError {
    fn from(message: String) -> Self {
        Self {
            message,
            unreadable: false,
        }
    }
}

impl From<be_wasm_schema::Error> for HostStateError {
    fn from(error: be_wasm_schema::Error) -> Self {
        Self::unreadable(error.to_string())
    }
}

impl From<rusqlite::Error> for HostStateError {
    fn from(error: rusqlite::Error) -> Self {
        use rusqlite::{Error, ErrorCode};
        let unreadable = match &error {
            Error::FromSqlConversionFailure(..)
            | Error::InvalidColumnType(..)
            | Error::IntegralValueOutOfRange(..) => true,
            Error::SqliteFailure(failure, _) => {
                matches!(
                    failure.code,
                    ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt
                )
            }
            _ => false,
        };
        Self {
            message: error.to_string(),
            unreadable,
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
