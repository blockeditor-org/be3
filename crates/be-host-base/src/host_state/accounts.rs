//! The device's accounts, kept apart from the host's own state: `accounts.sqlite3`, which the
//! block stack keeps (plans/host_as_platform_adapter.md, 5f). It holds the saved accounts and
//! which one is open, each account's last organization and identity secret, this device's id
//! among its account's devices, and the push receiver's state. The stack reads it from a copy
//! it holds (`AccountsHeld`), and each change (`AccountWrite`) goes to the copy at once and to
//! its keeper (`AccountKeeper`), here or, on the web, in the host's worker.

use std::{cell::RefCell, collections::BTreeMap, path::Path};

use be_block_protocol::Organization;
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use super::{HostStateError, SavedAccount, ServerLocation, kept::parse_uuid};

/// The file the accounts are kept in, in the device's data directory.
pub const ACCOUNTS_FILE: &str = "accounts.sqlite3";

/// What handing the accounts to the stack's directory did (`hand_over_accounts`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HandOver {
    /// The database at the old name moved into the stack's directory, holding every account.
    Moved,
    /// The stack's directory holds accounts already, which it keeps: a database at the old
    /// name was left where it is, unopened.
    Kept,
    /// There was nothing at the old name to move.
    Nothing,
}

/// Hands the device's accounts, kept in `data` (`ACCOUNTS_FILE`), to the stack's directory
/// `stack`, which keeps them from then on (plans/host_as_platform_adapter.md, 5g): the
/// database's log is checkpointed into it and it leaves WAL mode, so the file alone holds every
/// account, and then that one file is renamed into `stack`, on the same file system, and any
/// log or shared memory left at the old name deleted. Run while the host holds the data
/// directory's lock, before the stack's instance starts. A move a crash cut short is finished
/// the same way (checkpointing again changes nothing), and stray logs at the old name with no
/// database there are deleted. A `stack` that holds accounts already keeps them, and a database
/// at the old name is not opened.
pub fn hand_over_accounts(data: &Path, stack: &Path) -> Result<HandOver, HostStateError> {
    let old = data.join(ACCOUNTS_FILE);
    let new = stack.join(ACCOUNTS_FILE);
    if new.exists() {
        if !old.exists() {
            remove_logs(&old)?;
        }
        return Ok(HandOver::Kept);
    }
    if !old.exists() {
        remove_logs(&old)?;
        return Ok(HandOver::Nothing);
    }
    {
        let connection = Connection::open(&old)?;
        connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        let mode: String =
            connection.query_row("PRAGMA journal_mode=DELETE", [], |row| row.get(0))?;
        if !mode.eq_ignore_ascii_case("delete") {
            return Err(
                format!("the accounts stayed in {mode} mode, so they were not moved").into(),
            );
        }
    }
    std::fs::create_dir_all(stack)
        .and_then(|()| std::fs::rename(&old, &new))
        .map_err(|error| {
            format!("the accounts were not moved to the stack's directory: {error}")
        })?;
    remove_logs(&old)?;
    Ok(HandOver::Moved)
}

/// Deletes the log and shared memory beside the database `path`, those there are.
fn remove_logs(path: &Path) -> Result<(), HostStateError> {
    for suffix in ["-wal", "-shm"] {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        match std::fs::remove_file(&name) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(
                    format!("{} was not deleted: {error}", Path::new(&name).display()).into(),
                );
            }
            Ok(()) | Err(_) => {}
        }
    }
    Ok(())
}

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
        value TEXT NOT NULL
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

const ACTIVE: [&str; 2] = ["active_server", "active_account"];

fn organization_key(saved: &SavedAccount) -> String {
    format!("organization {} {}", saved.server.key(), saved.id)
}

/// What `accounts.sqlite3` holds that the stack reads: its saved accounts (in the order they
/// are listed: by name, ignoring ASCII case, then id), its settings (the open account, each
/// account's last organization and this device's id) and the identity secrets.
#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
pub struct AccountsHeld {
    accounts: Vec<SavedAccount>,
    settings: BTreeMap<String, String>,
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
                let active = (
                    self.settings.get(ACTIVE[0]).map(String::as_str),
                    self.settings.get(ACTIVE[1]).map(String::as_str),
                );
                if active
                    == (
                        Some(saved.server.key()),
                        Some(saved.id.to_string().as_str()),
                    )
                {
                    for key in ACTIVE {
                        self.settings.remove(key);
                    }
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
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub enum AccountWrite {
    SaveAccount(SavedAccount),
    /// Also forgets its identity and last organization, and stops it being the active one.
    RemoveAccount(SavedAccount),
    SetSetting(String, String),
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
            Self::SetSetting(key, _) if ACTIVE.contains(&key.as_str()) => {
                "switching accounts".to_owned()
            }
            Self::RemoveSettings(keys) if keys.iter().any(|key| ACTIVE.contains(&key.as_str())) => {
                "switching accounts".to_owned()
            }
            Self::SetSetting(key, _) if key.starts_with("organization ") => {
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

    fn setting(&self, key: &str) -> Option<String> {
        self.held.borrow().settings.get(key).cloned()
    }

    fn set_setting(&self, key: &str, value: &str) -> Result<(), HostStateError> {
        self.write(AccountWrite::SetSetting(key.to_owned(), value.to_owned()))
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

    pub fn set_active_account(&self, saved: &SavedAccount) -> Result<(), HostStateError> {
        self.set_setting(ACTIVE[0], saved.server.key())?;
        self.set_setting(ACTIVE[1], &saved.id.to_string())
    }

    pub fn clear_active_account(&self) -> Result<(), HostStateError> {
        self.write(AccountWrite::RemoveSettings(
            ACTIVE.iter().map(|key| (*key).to_owned()).collect(),
        ))
    }

    pub fn active_account(&self) -> Result<Option<(String, Uuid)>, HostStateError> {
        match (self.setting(ACTIVE[0]), self.setting(ACTIVE[1])) {
            (Some(server), Some(account)) => Ok(Some((server, parse_text_uuid(&account)?))),
            _ => Ok(None),
        }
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
        let Some(stored) = self.setting(&organization_key(saved)) else {
            return Ok(None);
        };
        serde_json::from_str(&stored).map(Some).map_err(|error| {
            HostStateError::from(format!("the saved organization is unreadable: {error}"))
        })
    }

    pub fn set_last_organization_details(
        &self,
        saved: &SavedAccount,
        organization: &Organization,
    ) -> Result<(), HostStateError> {
        let stored = serde_json::to_string(organization)
            .map_err(|error| HostStateError::from(error.to_string()))?;
        self.set_setting(&organization_key(saved), &stored)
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
        if let Some(existing) = self.setting("client_id") {
            return parse_text_uuid(&existing);
        }
        let id = Uuid::new_v4();
        self.set_setting("client_id", &id.to_string())?;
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

fn parse_text_uuid(value: &str) -> Result<Uuid, HostStateError> {
    Uuid::parse_str(value).map_err(|error| HostStateError::from(error.to_string()))
}

/// Reads and writes `accounts.sqlite3`.
pub struct AccountKeeper {
    connection: Connection,
}

impl AccountKeeper {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, HostStateError> {
        let connection = super::kept::open_or_clear(
            path.as_ref(),
            SCHEMA,
            "This device's saved sign-ins came from an incompatible build of be-host, so they were cleared",
        )?;
        Ok(Self { connection })
    }

    fn in_memory() -> Self {
        let connection = Connection::open_in_memory().expect("in-memory sqlite always opens");
        be_block_sqlite_schema::ensure(&connection, SCHEMA)
            .ok()
            .expect("in-memory sqlite always initializes");
        Self { connection }
    }

    /// Everything the store holds a copy of (`AccountStore`).
    pub fn read(&self) -> Result<AccountsHeld, HostStateError> {
        Ok(AccountsHeld {
            accounts: self.accounts()?,
            settings: super::kept::settings(&self.connection, "account_settings")?,
            identities: self.identities()?,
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
                    HostStateError::from("a stored identity secret is corrupt".to_owned())
                })?;
                Ok(((server, account), secret))
            })
            .collect()
    }

    fn setting(&self, key: &str) -> Result<Option<String>, HostStateError> {
        Ok(self
            .connection
            .query_row(
                "SELECT value FROM account_settings WHERE key = ?1",
                [key],
                |row| row.get(0),
            )
            .optional()?)
    }

    fn set_setting(&self, key: &str, value: &str) -> Result<(), HostStateError> {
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
                let active = (
                    self.setting(ACTIVE[0])?,
                    self.setting(ACTIVE[1])?.map(parse_uuid).transpose()?,
                );
                if active == (Some(saved.server.key().to_owned()), Some(saved.id)) {
                    for key in ACTIVE {
                        self.remove_setting(key)?;
                    }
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
