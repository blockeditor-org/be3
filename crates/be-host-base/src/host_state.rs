use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

mod accounts;
mod kept;
mod store;

pub use accounts::{
    ACCOUNTS_FILE, AccountKeeper, AccountStore, AccountWrite, AccountsHeld, HandOver,
    hand_over_accounts,
};
pub use kept::{Keeper, Write};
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

impl From<rusqlite::Error> for HostStateError {
    fn from(error: rusqlite::Error) -> Self {
        Self(error.to_string())
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum ServerLocation {
    Local,
    Remote(String),
}

impl ServerLocation {
    /// The server's address: none for a local account, which has no server
    /// (guides/hosting.md, Local accounts and the default server).
    pub fn url(&self) -> String {
        match self {
            Self::Local => String::new(),
            Self::Remote(url) => url.clone(),
        }
    }

    pub fn key(&self) -> &str {
        match self {
            Self::Local => "local",
            Self::Remote(url) => url,
        }
    }
}

#[derive(Clone, Deserialize, PartialEq, Eq, Serialize)]
pub struct SavedAccount {
    pub server: ServerLocation,
    pub id: Uuid,
    pub email: String,
    pub name: String,

    pub token: String,
    pub last_organization_id: Option<Uuid>,
    #[serde(default)]
    pub authorization: Option<String>,
}

/// Leaves out the token and authorization, so no log ever holds them.
impl std::fmt::Debug for SavedAccount {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SavedAccount")
            .field("server", &self.server)
            .field("id", &self.id)
            .field("email", &self.email)
            .field("name", &self.name)
            .field("token", &"..")
            .field("last_organization_id", &self.last_organization_id)
            .field("authorization", &self.authorization.as_ref().map(|_| ".."))
            .finish()
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
