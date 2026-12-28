//! The device's accounts, kept apart from the host's own state: `accounts.sqlite3`, which the
//! block stack keeps. It holds the saved accounts and
//! which one is open, each account's last organization and identity secret, this device's id
//! among its account's devices, and the push receiver's state. The stack reads it from a copy
//! it holds (`AccountsHeld`), and each change (`AccountWrite`) goes to the copy at once and to
//! its keeper (`AccountKeeper`), here or, on the web, in the host's worker.

use std::{cell::RefCell, collections::BTreeMap, path::Path};

use be_block_protocol::Organization;
use be_lib_sqlite_schema::Database;
use be_wasm_schema::{Decode, Encode};
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use be_host_base::host_state::{HostStateError, settings};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerLocation {
    Local,
    Remote(String),
}

impl ServerLocation {
    /// The server's address: none for a local account, which has no server
    /// (projects/be3/guides/hosting.md, Local accounts and the default server).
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

#[derive(Clone, PartialEq, Eq)]
pub struct SavedAccount {
    pub server: ServerLocation,
    pub id: Uuid,
    pub email: String,
    pub name: String,

    pub token: String,
    pub last_organization_id: Option<Uuid>,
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

/// The file the accounts are kept in, in the device's data directory.
pub const ACCOUNTS_FILE: &str = "accounts.sqlite3";

const DATABASE: Database = Database {
    schema: SCHEMA,
    steps: &[],
};

const SCHEMA: &str = "
    CREATE TABLE saved_accounts (
        server_key        TEXT NOT NULL,
        server_url        TEXT,
        account_id        TEXT NOT NULL,
        email             TEXT NOT NULL,
        display_name      TEXT NOT NULL,
        token             TEXT NOT NULL,
        last_organization_id TEXT,
        authorization     TEXT,
        PRIMARY KEY (server_key, account_id)
    );
    CREATE TABLE account_settings (
        key   TEXT PRIMARY KEY,
        value BLOB NOT NULL
    );
    CREATE TABLE identity_secrets (
        server_key TEXT NOT NULL,
        account_id TEXT NOT NULL,
        secret     BLOB NOT NULL,
        PRIMARY KEY (server_key, account_id)
    );
    CREATE TABLE push_receiver (
        id       INTEGER PRIMARY KEY CHECK (id = 0),
        keys     BLOB NOT NULL,
        endpoint TEXT
    );
    CREATE TABLE shown_pushes (
        digest BLOB PRIMARY KEY,
        at     INTEGER NOT NULL
    );
";

/// The active account: its server's key and its id.
const ACTIVE: &str = "active_account";
/// Kept while the active account is open and its run is mid-work (`mark_running`, `mark_clean`,
/// be-host-core's `StackState::keep_clean_mark`): how many runs in a row that makes, with none
/// settled between them. Found at start, so many ended mid-work (a panic, a kill, power lost).
const UNCLEAN: &str = "active_unclean_runs";
/// This device's id among its account's devices.
const CLIENT: &str = "client_id";
/// What the keys start with that hold an account's last organization.
const ORGANIZATION: &str = "organization ";

fn organization_key(saved: &SavedAccount) -> String {
    format!("{ORGANIZATION}{} {}", saved.server.key(), saved.id)
}

/// Why the accounts do not read, for the `error` found first: a newer build's among `settings`
/// before damage, so that nobody is asked to start over from both.
fn newer_first(settings: &BTreeMap<String, Vec<u8>>, error: HostStateError) -> HostStateError {
    fn newer<T: for<'de> Decode<'de>>(value: &[u8]) -> Option<HostStateError> {
        let error = be_wasm_schema::decode::<T>(value).err()?;
        (error.is_newer()).then(|| error.into())
    }
    if !error.is_unreadable() {
        return error;
    }
    let newer = settings.iter().find_map(|(key, value)| {
        let error = match key.as_str() {
            ACTIVE => newer::<(String, Uuid)>(value),
            UNCLEAN => newer::<u32>(value),
            CLIENT => newer::<Uuid>(value),
            key if key.starts_with(ORGANIZATION) => newer::<Organization>(value),
            _ => None,
        }?;
        Some(does_not_read(key, error))
    });
    newer.unwrap_or(error)
}

fn does_not_read(key: &str, error: HostStateError) -> HostStateError {
    error.of(&format!("The accounts' {key} does not read"))
}

/// What `ACTIVE` holds while `saved` is the active account.
fn active(saved: &SavedAccount) -> Result<Vec<u8>, HostStateError> {
    Ok(be_wasm_schema::encode(&(
        saved.server.key().to_owned(),
        saved.id,
    ))?)
}

/// What `accounts.sqlite3` holds that the stack reads: its saved accounts (in the order they
/// are listed: by name, ignoring ASCII case, then id), its settings (the open account, each
/// account's last organization and this device's id) and the identity secrets.
#[derive(Clone, Debug, Default)]
pub struct AccountsHeld {
    accounts: Vec<SavedAccount>,
    settings: BTreeMap<String, Vec<u8>>,
    identities: BTreeMap<(String, Uuid), [u8; 32]>,
}

impl AccountsHeld {
    pub fn accounts(&self) -> &[SavedAccount] {
        &self.accounts
    }

    fn apply(&mut self, write: &AccountWrite) {
        match write {
            AccountWrite::SaveAccount(saved) => {
                match self.accounts.iter_mut().find(|held| same(held, saved)) {
                    Some(held) => *held = saved.clone(),
                    None => self.accounts.push(saved.clone()),
                }
                self.accounts.sort_by_key(|account| {
                    (account.name.to_ascii_lowercase(), account.id.to_string())
                });
            }
            AccountWrite::RemoveAccount(saved) => {
                self.accounts.retain(|held| !same(held, saved));
                self.identities
                    .remove(&(saved.server.key().to_owned(), saved.id));
                self.settings.remove(&organization_key(saved));
                if self.settings.get(ACTIVE) == active(saved).ok().as_ref() {
                    self.settings.remove(ACTIVE);
                }
            }
            AccountWrite::SetSetting(key, value) => {
                self.settings.insert(key.clone(), value.clone());
            }
            AccountWrite::RemoveSettings(keys) => {
                for key in keys {
                    self.settings.remove(key);
                }
            }
            AccountWrite::SetLastOrganization(saved, organization) => {
                if let Some(held) = self.accounts.iter_mut().find(|held| same(held, saved)) {
                    held.last_organization_id = *organization;
                }
            }
            AccountWrite::SetIdentity(saved, secret) => {
                self.identities
                    .insert((saved.server.key().to_owned(), saved.id), *secret);
            }
        }
    }
}

fn same(held: &SavedAccount, saved: &SavedAccount) -> bool {
    held.server.key() == saved.server.key() && held.id == saved.id
}

/// A change to the accounts, made to the store's copy at once and kept by its `AccountKeeper`.
#[derive(Clone)]
pub enum AccountWrite {
    SaveAccount(SavedAccount),
    /// Also forgets its identity and last organization, and stops it being the active one.
    RemoveAccount(SavedAccount),
    SetSetting(String, Vec<u8>),
    RemoveSettings(Vec<String>),
    SetLastOrganization(SavedAccount, Option<Uuid>),
    SetIdentity(SavedAccount, [u8; 32]),
}

/// Leaves out the identity secret, so no log ever holds it.
impl std::fmt::Debug for AccountWrite {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SaveAccount(saved) => formatter.debug_tuple("SaveAccount").field(saved).finish(),
            Self::RemoveAccount(saved) => {
                formatter.debug_tuple("RemoveAccount").field(saved).finish()
            }
            Self::SetSetting(key, value) => formatter
                .debug_tuple("SetSetting")
                .field(key)
                .field(value)
                .finish(),
            Self::RemoveSettings(keys) => {
                formatter.debug_tuple("RemoveSettings").field(keys).finish()
            }
            Self::SetLastOrganization(saved, organization) => formatter
                .debug_tuple("SetLastOrganization")
                .field(saved)
                .field(organization)
                .finish(),
            Self::SetIdentity(saved, _) => formatter
                .debug_tuple("SetIdentity")
                .field(saved)
                .field(&"..")
                .finish(),
        }
    }
}

impl AccountWrite {
    /// What the change keeps, in words for the person, for a change that could not be kept.
    pub fn what(&self) -> String {
        let server = |saved: &SavedAccount| match &saved.server {
            ServerLocation::Local => "this device's own server".to_owned(),
            ServerLocation::Remote(url) => url.clone(),
        };
        match self {
            Self::SaveAccount(saved) => format!("signing in to {}", server(saved)),
            Self::RemoveAccount(saved) => format!("signing out of {}", server(saved)),
            Self::SetSetting(key, _) if key == ACTIVE => "switching accounts".to_owned(),
            Self::RemoveSettings(keys) if keys.iter().any(|key| key == ACTIVE) => {
                "switching accounts".to_owned()
            }
            Self::SetSetting(key, _) if key.starts_with(ORGANIZATION) => {
                "the organization you last opened".to_owned()
            }
            Self::SetLastOrganization(..) => "the organization you last opened".to_owned(),
            Self::SetIdentity(..) => "your unlocked keys".to_owned(),
            Self::SetSetting(..) | Self::RemoveSettings(_) => "a setting".to_owned(),
        }
    }
}

/// Who keeps the accounts: a keeper here, or whatever keeps them elsewhere (the web's host
/// worker).
enum Keep {
    Here(AccountKeeper),
    Elsewhere(Box<dyn Fn(AccountWrite)>),
}

/// The device's accounts as the block stack reads them.
pub struct AccountStore {
    held: RefCell<AccountsHeld>,
    keep: Keep,
}

impl AccountStore {
    /// Opens `accounts.sqlite3` here, and reads it into the copy the stack reads.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, HostStateError> {
        let keeper = AccountKeeper::open(path)?;
        Ok(Self {
            held: RefCell::new(keeper.read()?),
            keep: Keep::Here(keeper),
        })
    }

    /// The accounts a keeper elsewhere read (`AccountKeeper::read`), each change to which goes
    /// to `keep`.
    pub fn kept_elsewhere(held: AccountsHeld, keep: impl Fn(AccountWrite) + 'static) -> Self {
        Self {
            held: RefCell::new(held),
            keep: Keep::Elsewhere(Box::new(keep)),
        }
    }

    pub fn placeholder() -> Self {
        Self {
            held: RefCell::new(AccountsHeld::default()),
            keep: Keep::Here(AccountKeeper::in_memory()),
        }
    }

    fn write(&self, write: AccountWrite) -> Result<(), HostStateError> {
        self.held.borrow_mut().apply(&write);
        match &self.keep {
            Keep::Here(keeper) => keeper.keep(&write),
            Keep::Elsewhere(keep) => {
                keep(write);
                Ok(())
            }
        }
    }

    fn setting<T: for<'de> Decode<'de>>(&self, key: &str) -> Result<Option<T>, HostStateError> {
        let held = self.held.borrow();
        let value = held
            .settings
            .get(key)
            .map(|value| be_wasm_schema::decode(value));
        value
            .transpose()
            .map_err(|error| newer_first(&held.settings, does_not_read(key, error.into())))
    }

    fn set_setting<T: Encode>(&self, key: &str, value: &T) -> Result<(), HostStateError> {
        let value = be_wasm_schema::encode(value)?;
        self.write(AccountWrite::SetSetting(key.to_owned(), value))
    }

    pub fn accounts(&self) -> Result<Vec<SavedAccount>, HostStateError> {
        Ok(self.held.borrow().accounts.clone())
    }

    pub fn save_account(&self, saved: &SavedAccount) -> Result<(), HostStateError> {
        self.write(AccountWrite::SaveAccount(saved.clone()))
    }

    pub fn remove_account(&self, saved: &SavedAccount) -> Result<(), HostStateError> {
        self.write(AccountWrite::RemoveAccount(saved.clone()))
    }

    /// Makes `saved` the active account.
    pub fn set_active_account(&self, saved: &SavedAccount) -> Result<(), HostStateError> {
        self.write(AccountWrite::SetSetting(ACTIVE.to_owned(), active(saved)?))
    }

    pub fn clear_active_account(&self) -> Result<(), HostStateError> {
        self.write(AccountWrite::RemoveSettings(vec![
            ACTIVE.to_owned(),
            UNCLEAN.to_owned(),
        ]))
    }

    /// Records that the active account is open in a run that is mid-work, the `runs`th in a row
    /// since one settled.
    pub fn mark_running(&self, runs: u32) -> Result<(), HostStateError> {
        self.set_setting(UNCLEAN, &runs)
    }

    /// Records that the run is settled with nothing unsaved, or ended so.
    pub fn mark_clean(&self) -> Result<(), HostStateError> {
        self.write(AccountWrite::RemoveSettings(vec![UNCLEAN.to_owned()]))
    }

    /// How many of the last runs in a row ended marked running with the active account open.
    pub fn unclean_ends(&self) -> Result<u32, HostStateError> {
        Ok(self.setting(UNCLEAN)?.unwrap_or(0))
    }

    pub fn active_account(&self) -> Result<Option<(String, Uuid)>, HostStateError> {
        self.setting(ACTIVE)
    }

    pub fn set_last_organization(
        &self,
        saved: &SavedAccount,
        organization_id: Option<Uuid>,
    ) -> Result<(), HostStateError> {
        self.write(AccountWrite::SetLastOrganization(
            saved.clone(),
            organization_id,
        ))
    }

    pub fn last_organization(
        &self,
        saved: &SavedAccount,
    ) -> Result<Option<Organization>, HostStateError> {
        self.setting(&organization_key(saved))
    }

    pub fn set_last_organization_details(
        &self,
        saved: &SavedAccount,
        organization: &Organization,
    ) -> Result<(), HostStateError> {
        self.set_setting(&organization_key(saved), organization)
    }

    pub fn identity(&self, saved: &SavedAccount) -> Result<Option<[u8; 32]>, HostStateError> {
        Ok(self
            .held
            .borrow()
            .identities
            .get(&(saved.server.key().to_owned(), saved.id))
            .copied())
    }

    pub fn set_identity(
        &self,
        saved: &SavedAccount,
        secret: [u8; 32],
    ) -> Result<(), HostStateError> {
        self.write(AccountWrite::SetIdentity(saved.clone(), secret))
    }

    /// This device's id among its account's devices, made the first time it is asked for.
    pub fn client_id(&self) -> Result<Uuid, HostStateError> {
        if let Some(existing) = self.setting(CLIENT)? {
            return Ok(existing);
        }
        let id = Uuid::new_v4();
        self.set_setting(CLIENT, &id)?;
        Ok(id)
    }

    /// The keeper for what is read and written in the file itself, not copied: the push
    /// receiver's state, which another process writes too. Only where the device decrypts
    /// pushes itself (Android), which keeps its state here.
    fn here(&self) -> Result<&AccountKeeper, HostStateError> {
        match &self.keep {
            Keep::Here(keeper) => Ok(keeper),
            Keep::Elsewhere(_) => Err(HostStateError::from(
                "this device's push receiver is kept only where it decrypts pushes itself"
                    .to_owned(),
            )),
        }
    }

    /// Keeps `keys` as this device's keys for pushes it decrypts itself (Android's UnifiedPush
    /// receiver) unless some are kept already: of two callers at once, the first one's stay.
    pub fn keep_push_keys(&self, keys: &[u8]) -> Result<(), HostStateError> {
        self.here()?.keep_push_keys(keys)
    }

    pub fn push_keys(&self) -> Result<Option<Vec<u8>>, HostStateError> {
        self.here()?.push_keys()
    }

    /// The endpoint the push distributor gave this device, until it takes it back.
    pub fn push_endpoint(&self) -> Result<Option<String>, HostStateError> {
        self.here()?.push_endpoint()
    }

    /// Keeps the endpoint with the keys it was made for: nothing is kept without keys.
    pub fn set_push_endpoint(&self, endpoint: Option<&str>) -> Result<(), HostStateError> {
        self.here()?.set_push_endpoint(endpoint)
    }

    /// Notes that the push whose sealed bytes hash to `digest` was shown at `at`, and forgets
    /// those shown before `forget_before`: false when it was shown already, so a push the server
    /// resent is dropped.
    pub fn first_showing(
        &self,
        digest: &[u8],
        at: i64,
        forget_before: i64,
    ) -> Result<bool, HostStateError> {
        self.here()?.first_showing(digest, at, forget_before)
    }
}

/// Reads and writes `accounts.sqlite3`.
pub struct AccountKeeper {
    connection: Connection,
}

impl AccountKeeper {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, HostStateError> {
        let connection = be_host_base::host_state::open(path.as_ref(), &DATABASE)?;
        Ok(Self { connection })
    }

    fn in_memory() -> Self {
        let connection = Connection::open_in_memory().expect("in-memory sqlite always opens");
        (DATABASE.prepare(&connection)).expect("in-memory sqlite always initializes");
        Self { connection }
    }

    /// Everything the store holds a copy of (`AccountStore`).
    pub fn read(&self) -> Result<AccountsHeld, HostStateError> {
        let settings = settings(&self.connection, "account_settings")?;
        let judged = |error| newer_first(&settings, error);
        Ok(AccountsHeld {
            accounts: self.accounts().map_err(judged)?,
            identities: self.identities().map_err(judged)?,
            settings,
        })
    }

    fn accounts(&self) -> Result<Vec<SavedAccount>, HostStateError> {
        let mut statement = self.connection.prepare(
            "SELECT server_key, server_url, account_id, email, display_name, token, last_organization_id,
                    authorization
             FROM saved_accounts ORDER BY display_name COLLATE NOCASE, account_id",
        )?;
        let accounts = statement
            .query_map([], |row| {
                let server_key = row.get::<_, String>(0)?;
                let server_url = row.get::<_, Option<String>>(1)?;
                let account_id = parse_uuid(row.get::<_, String>(2)?)?;
                let last_organization_id = row
                    .get::<_, Option<String>>(6)?
                    .map(parse_uuid)
                    .transpose()?;
                Ok(SavedAccount {
                    server: if server_key == "local" {
                        ServerLocation::Local
                    } else {
                        ServerLocation::Remote(server_url.unwrap_or(server_key))
                    },
                    id: account_id,
                    email: row.get(3)?,
                    name: row.get(4)?,
                    token: row.get(5)?,
                    last_organization_id,
                    authorization: row.get(7)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(accounts)
    }

    fn identities(&self) -> Result<BTreeMap<(String, Uuid), [u8; 32]>, HostStateError> {
        let mut statement = self
            .connection
            .prepare("SELECT server_key, account_id, secret FROM identity_secrets")?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    parse_uuid(row.get::<_, String>(1)?)?,
                    row.get::<_, Vec<u8>>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|(server, account, secret)| {
                let secret: [u8; 32] = secret.try_into().map_err(|_| {
                    HostStateError::unreadable("a stored identity secret is corrupt".to_owned())
                })?;
                Ok(((server, account), secret))
            })
            .collect()
    }

    fn setting(&self, key: &str) -> Result<Option<Vec<u8>>, HostStateError> {
        Ok(self
            .connection
            .query_row(
                "SELECT value FROM account_settings WHERE key = ?1",
                [key],
                |row| row.get(0),
            )
            .optional()?)
    }

    fn set_setting(&self, key: &str, value: &[u8]) -> Result<(), HostStateError> {
        self.connection.execute(
            "INSERT INTO account_settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    fn remove_setting(&self, key: &str) -> Result<(), HostStateError> {
        self.connection
            .execute("DELETE FROM account_settings WHERE key = ?1", [key])?;
        Ok(())
    }

    pub fn keep(&self, write: &AccountWrite) -> Result<(), HostStateError> {
        match write {
            AccountWrite::SaveAccount(saved) => {
                let server_url = match &saved.server {
                    ServerLocation::Local => None,
                    ServerLocation::Remote(url) => Some(url.as_str()),
                };
                self.connection.execute(
                    "INSERT INTO saved_accounts
                     (server_key, server_url, account_id, email, display_name, token, last_organization_id,
                      authorization)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                     ON CONFLICT(server_key, account_id) DO UPDATE SET
                        server_url = excluded.server_url,
                        email = excluded.email,
                        display_name = excluded.display_name,
                        token = excluded.token,
                        last_organization_id = excluded.last_organization_id,
                        authorization = excluded.authorization",
                    params![
                        saved.server.key(),
                        server_url,
                        saved.id.to_string(),
                        &saved.email,
                        &saved.name,
                        &saved.token,
                        saved.last_organization_id.map(|id| id.to_string()),
                        &saved.authorization
                    ],
                )?;
            }
            AccountWrite::RemoveAccount(saved) => {
                self.connection.execute(
                    "DELETE FROM saved_accounts WHERE server_key = ?1 AND account_id = ?2",
                    params![saved.server.key(), saved.id.to_string()],
                )?;
                self.connection.execute(
                    "DELETE FROM identity_secrets WHERE server_key = ?1 AND account_id = ?2",
                    params![saved.server.key(), saved.id.to_string()],
                )?;
                self.remove_setting(&organization_key(saved))?;
                if self.setting(ACTIVE)? == Some(active(saved)?) {
                    self.remove_setting(ACTIVE)?;
                }
            }
            AccountWrite::SetSetting(key, value) => self.set_setting(key, value)?,
            AccountWrite::RemoveSettings(keys) => {
                for key in keys {
                    self.remove_setting(key)?;
                }
            }
            AccountWrite::SetLastOrganization(saved, organization) => {
                self.connection.execute(
                    "UPDATE saved_accounts SET last_organization_id = ?3
                     WHERE server_key = ?1 AND account_id = ?2",
                    params![
                        saved.server.key(),
                        saved.id.to_string(),
                        organization.map(|id| id.to_string())
                    ],
                )?;
            }
            AccountWrite::SetIdentity(saved, secret) => {
                self.connection.execute(
                    "INSERT OR REPLACE INTO identity_secrets (server_key, account_id, secret)
                     VALUES (?1, ?2, ?3)",
                    params![saved.server.key(), saved.id.to_string(), secret.to_vec()],
                )?;
            }
        }
        Ok(())
    }

    /// Keeps `keys` as this device's keys for pushes it decrypts itself (Android's UnifiedPush
    /// receiver) unless some are kept already: of two callers at once, the first one's stay.
    /// The push receiver's state is read and written here, not copied: another process's
    /// keeper writes it too.
    pub fn keep_push_keys(&self, keys: &[u8]) -> Result<(), HostStateError> {
        self.connection.execute(
            "INSERT OR IGNORE INTO push_receiver (id, keys) VALUES (0, ?1)",
            params![keys],
        )?;
        Ok(())
    }

    pub fn push_keys(&self) -> Result<Option<Vec<u8>>, HostStateError> {
        Ok(self
            .connection
            .query_row("SELECT keys FROM push_receiver", [], |row| row.get(0))
            .optional()?)
    }

    pub fn push_endpoint(&self) -> Result<Option<String>, HostStateError> {
        Ok(self
            .connection
            .query_row("SELECT endpoint FROM push_receiver", [], |row| row.get(0))
            .optional()?
            .flatten())
    }

    pub fn set_push_endpoint(&self, endpoint: Option<&str>) -> Result<(), HostStateError> {
        self.connection
            .execute("UPDATE push_receiver SET endpoint = ?1", params![endpoint])?;
        Ok(())
    }

    pub fn first_showing(
        &self,
        digest: &[u8],
        at: i64,
        forget_before: i64,
    ) -> Result<bool, HostStateError> {
        self.connection.execute(
            "DELETE FROM shown_pushes WHERE at < ?1",
            params![forget_before],
        )?;
        let added = self.connection.execute(
            "INSERT OR IGNORE INTO shown_pushes (digest, at) VALUES (?1, ?2)",
            params![digest, at],
        )?;
        Ok(added == 1)
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

fn parse_uuid(value: String) -> Result<Uuid, rusqlite::Error> {
    Uuid::parse_str(&value).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            value.len(),
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}
