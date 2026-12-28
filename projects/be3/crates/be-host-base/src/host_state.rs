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
    stands: Stands,
}

/// Whether reading what is stored again fails the same.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Stands {
    /// It may read another time: the disk was full, or another process held it.
    Passing,
    /// It was read and is not what this build stores: another build's, or damaged.
    Unreadable,
    /// A newer build stored it, which an update of the app reads.
    Newer,
}

impl HostStateError {
    pub fn unreadable(message: String) -> Self {
        Self {
            message,
            stands: Stands::Unreadable,
        }
    }

    /// Whether what is stored is damaged or another build's, no newer one's (`is_newer`).
    pub fn is_unreadable(&self) -> bool {
        self.stands == Stands::Unreadable
    }

    pub fn is_newer(&self) -> bool {
        self.stands == Stands::Newer
    }

    /// The same error, saying `what` it happened to.
    pub fn of(self, what: &str) -> Self {
        Self {
            message: format!("{what}: {}", self.message),
            ..self
        }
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
            stands: Stands::Passing,
        }
    }
}

impl From<be_wasm_schema::Error> for HostStateError {
    fn from(error: be_wasm_schema::Error) -> Self {
        Self {
            message: error.to_string(),
            stands: match error.is_newer() {
                true => Stands::Newer,
                false => Stands::Unreadable,
            },
        }
    }
}

impl From<be_lib_sqlite_schema::SchemaError> for HostStateError {
    fn from(error: be_lib_sqlite_schema::SchemaError) -> Self {
        use be_lib_sqlite_schema::SchemaError::{Database, Mismatch, Newer, Step};
        let message = error.to_string();
        let stands = match error {
            Database(error) => return error.into(),
            // An update of the app may mend the step.
            Step { .. } => Stands::Passing,
            Mismatch(_) => Stands::Unreadable,
            Newer(_) => Stands::Newer,
        };
        Self { message, stands }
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
            stands: match unreadable {
                true => Stands::Unreadable,
                false => Stands::Passing,
            },
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
