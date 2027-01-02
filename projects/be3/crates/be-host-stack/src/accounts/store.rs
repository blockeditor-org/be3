//! The device's accounts, kept apart from the host's own state: `accounts.sqlite3`, which the
//! block stack keeps. It holds the saved accounts and
//! which one is open, each account's last organization and identity secret, this device's id
//! among its account's devices, and the push receiver's state. The stack reads it from a copy
//! it holds (`AccountsHeld`), and each change (`AccountWrite`) goes to the copy at once and to
//! its keeper (`AccountKeeper`), here or, on the web, in the host's worker.

use std::{cell::RefCell, collections::BTreeMap, path::Path};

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

    /// The one `key` is of, none where it is neither `local` nor the address of a server.
    fn of_key(key: String) -> Option<Self> {
        if key == "local" {
            return Some(Self::Local);
        }
        let (scheme, host) = key.split_once("://")?;
        let known = ["http", "https", "ws", "wss"]
            .iter()
            .any(|known| scheme.eq_ignore_ascii_case(known));
        (known && !host.is_empty()).then_some(Self::Remote(key))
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
}

/// Leaves out the token, so no log ever holds it.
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
/// The browser sign-in in flight (`PendingSignIn`).
const SIGN_IN: &str = "sign_in";
/// The link that waits for its account (`PendingSignIn::link`).
const SIGN_IN_LINK: &str = "sign_in_link";
/// What is kept of the sign-in in flight.
const SIGNING_IN: [&str; 2] = [SIGN_IN, SIGN_IN_LINK];

/// The local account being attached to one on a server, by its id.
const ATTACHING: &str = "attaching";
/// The account being detached from its server (`Detached`).
const DETACHING: &str = "detaching";
/// The local accounts whose files were added to one on a server (`Attached`).
const ATTACHED: &str = "attached";
/// What accounts take over from others of this device (`Taking`).
const TAKING: &str = "taking";

/// A local account whose files were added to one on a server, until all of them are there.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Attached {
    pub local: Uuid,
    /// The other account, by its server's key and its id.
    pub to: (String, Uuid),
    /// Some of its files were not taken: it stays an account of this device.
    pub stays: bool,
}

/// Files that one account of a server offered another of this device, until that one has them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Taking {
    /// The account that takes them, by its server's key and its id.
    pub to: (String, Uuid),
    pub from: Uuid,
    pub blocks: Vec<Uuid>,
}

impl Taking {
    pub fn is_to(&self, account: &SavedAccount) -> bool {
        self.to.0 == account.server.key() && self.to.1 == account.id
    }
}

/// An account on a server whose files are being had here for a local one to take its place, which
/// the accounts list once it has them.
#[derive(Clone)]
pub struct Detached {
    /// By its server's key and its id.
    pub from: (String, Uuid),
    pub local: Uuid,
    pub identity: [u8; 32],
}

impl Detached {
    pub fn is_of(&self, account: &SavedAccount) -> bool {
        self.from.0 == account.server.key() && self.from.1 == account.id
    }
}

/// A browser sign-in begun and not answered yet, kept for the next run to go on with: a browser
/// may drop a page left for the one the person signs in on.
#[derive(Clone)]
pub struct PendingSignIn {
    pub url: String,
    pub authorization: Option<String>,
    pub code: String,
    pub secret: String,
    pub interval: u32,
    /// When its server has surely let go of it, in milliseconds since 1970.
    pub until: i64,
    /// The link that waits for the account, which opens it.
    pub link: Option<String>,
}

/// What `ACTIVE` holds while `saved` is the active account.
fn active(saved: &SavedAccount) -> Result<Vec<u8>, HostStateError> {
    encoded(&(saved.server.key().to_owned(), saved.id))
}

/// A setting's `value` as it is kept, whose type every later build reads.
fn encoded<T: Encode>(value: &T) -> Result<Vec<u8>, HostStateError> {
    const { assert!(T::FROZEN, "a setting of the accounts is of a frozen type") };
    Ok(be_wasm_schema::encode(value)?)
}

/// What `accounts.sqlite3` holds that the stack reads: its saved accounts (in the order they
/// are listed: by name, ignoring ASCII case, then id), the token of the gateway in front of each
/// of their servers that has one, by the server's key, its settings (the open account, how
/// often in a row its run ended mid-work, and this device's id) and the identity secrets.
#[derive(Clone, Default)]
pub(crate) struct AccountsHeld {
    accounts: Vec<SavedAccount>,
    gateways: BTreeMap<String, String>,
    /// The tokens of servers whose last account went, until it is signed out there
    /// (`AccountStore::signed_out`), which no file keeps.
    leaving: BTreeMap<String, String>,
    settings: BTreeMap<String, Vec<u8>>,
    identities: BTreeMap<(String, Uuid), [u8; 32]>,
}

/// Leaves out the gateways' tokens, the settings and the identity secrets, so no log ever holds
/// them.
impl std::fmt::Debug for AccountsHeld {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AccountsHeld")
            .field("accounts", &self.accounts)
            .finish_non_exhaustive()
    }
}

impl AccountsHeld {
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
            AccountWrite::SignIn(saved, gateway) => {
                self.apply(&AccountWrite::SaveAccount(saved.clone()));
                if let Some(token) = gateway {
                    self.gateways
                        .insert(saved.server.key().to_owned(), token.clone());
                }
                for key in SIGNING_IN {
                    self.settings.remove(key);
                }
            }
            AccountWrite::RemoveAccount(saved) => {
                self.accounts.retain(|held| !same(held, saved));
                if !(self.accounts.iter()).any(|held| held.server == saved.server)
                    && let Some((server, token)) = self.gateways.remove_entry(saved.server.key())
                {
                    self.leaving.insert(server, token);
                }
                self.identities
                    .remove(&(saved.server.key().to_owned(), saved.id));
                if self.settings.get(ACTIVE) == active(saved).ok().as_ref() {
                    self.settings.remove(ACTIVE);
                }
            }
            AccountWrite::SetGateway(server, token) => {
                self.gateways.insert(server.key().to_owned(), token.clone());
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
pub(crate) enum AccountWrite {
    SaveAccount(SavedAccount),
    /// An account signed in to: also the token of its server's gateway, where the person gave one,
    /// and that no sign-in is in flight any more.
    SignIn(SavedAccount, Option<String>),
    /// Also forgets its identity, and stops it being the active one; and with the last account at
    /// a server, the token of its gateway.
    RemoveAccount(SavedAccount),
    /// The token of the gateway in front of a server an account is kept at.
    SetGateway(ServerLocation, String),
    SetSetting(String, Vec<u8>),
    RemoveSettings(Vec<String>),
    SetLastOrganization(SavedAccount, Option<Uuid>),
    SetIdentity(SavedAccount, [u8; 32]),
}

/// Leaves out the identity secret, a gateway's token and what a setting holds (a sign-in's
/// secret), so no log ever holds them.
impl std::fmt::Debug for AccountWrite {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SaveAccount(saved) => formatter.debug_tuple("SaveAccount").field(saved).finish(),
            Self::SignIn(saved, _) => formatter.debug_tuple("SignIn").field(saved).finish(),
            Self::RemoveAccount(saved) => {
                formatter.debug_tuple("RemoveAccount").field(saved).finish()
            }
            Self::SetGateway(server, _) => formatter
                .debug_tuple("SetGateway")
                .field(server)
                .field(&"..")
                .finish(),
            Self::SetSetting(key, _) => formatter
                .debug_tuple("SetSetting")
                .field(key)
                .field(&"..")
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

/// The device's accounts as the block stack reads them.
pub struct AccountStore {
    held: RefCell<AccountsHeld>,
    keeper: AccountKeeper,
}

impl AccountStore {
    /// Opens `accounts.sqlite3` here, and reads it into the copy the stack reads.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, HostStateError> {
        let keeper = AccountKeeper::open(path)?;
        Ok(Self {
            held: RefCell::new(keeper.read()?),
            keeper,
        })
    }

    pub fn placeholder() -> Self {
        Self {
            held: RefCell::new(AccountsHeld::default()),
            keeper: AccountKeeper::in_memory(),
        }
    }

    fn write(&self, write: AccountWrite) -> Result<(), HostStateError> {
        let kept = self.keeper.keep(&write);
        // What could not be kept holds for this run all the same, but for an account: its session
        // is let go of.
        if kept.is_ok()
            || !matches!(
                write,
                AccountWrite::SaveAccount(_) | AccountWrite::SignIn(..)
            )
        {
            self.held.borrow_mut().apply(&write);
        }
        kept
    }

    fn setting<T: for<'de> Decode<'de>>(&self, key: &str) -> Result<Option<T>, HostStateError> {
        let held = self.held.borrow();
        let value = held
            .settings
            .get(key)
            .map(|value| be_wasm_schema::decode(value));
        value.transpose().map_err(|error| {
            HostStateError::unreadable(format!("The accounts' {key} does not read: {error}"))
        })
    }

    fn set_setting<T: Encode>(&self, key: &str, value: &T) -> Result<(), HostStateError> {
        self.write(AccountWrite::SetSetting(key.to_owned(), encoded(value)?))
    }

    pub fn accounts(&self) -> Result<Vec<SavedAccount>, HostStateError> {
        Ok(self.held.borrow().accounts.clone())
    }

    pub fn save_account(&self, saved: &SavedAccount) -> Result<(), HostStateError> {
        self.write(AccountWrite::SaveAccount(saved.clone()))
    }

    /// Keeps `saved`, which the sign-in in flight signed in to, with the token `gateway` for the
    /// gateway in front of its server, and that the sign-in ended.
    pub fn save_signed_in(
        &self,
        saved: &SavedAccount,
        gateway: Option<&str>,
    ) -> Result<(), HostStateError> {
        let gateway = gateway.map(str::to_owned);
        self.write(AccountWrite::SignIn(saved.clone(), gateway))
    }

    pub fn remove_account(&self, saved: &SavedAccount) -> Result<(), HostStateError> {
        self.write(AccountWrite::RemoveAccount(saved.clone()))
    }

    /// Has the requests to come of this device carry the tokens it keeps for its servers' gateways,
    /// those of servers it is still signing out of too, and no other.
    pub fn authorize_gateways(&self) {
        let held = self.held.borrow();
        be_block_client::authorize(
            (held.gateways.iter().chain(&held.leaving))
                .map(|(server, token)| (server.as_str(), token.as_str())),
        );
    }

    /// The last account at `server` was signed out there, or could not be: with none left, no
    /// request carries its gateway's token any more.
    pub fn signed_out(&self, server: &ServerLocation) {
        self.held.borrow_mut().leaving.remove(server.key());
        self.authorize_gateways();
    }

    /// The token this device keeps for the gateway in front of `server`.
    pub fn gateway(&self, server: &ServerLocation) -> Option<String> {
        self.held.borrow().gateways.get(server.key()).cloned()
    }

    /// Keeps `token` for the gateway in front of `server`, which an account is kept at.
    pub fn set_gateway(&self, server: &ServerLocation, token: &str) -> Result<(), HostStateError> {
        self.write(AccountWrite::SetGateway(server.clone(), token.to_owned()))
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

    /// The local account being attached to one on a server, if one is.
    pub fn attaching(&self) -> Result<Option<Uuid>, HostStateError> {
        self.setting(ATTACHING)
    }

    pub fn set_attaching(&self, local: Option<Uuid>) -> Result<(), HostStateError> {
        match local {
            Some(local) => self.set_setting(ATTACHING, &local),
            None => self.write(AccountWrite::RemoveSettings(vec![ATTACHING.to_owned()])),
        }
    }

    /// The account being detached. What does not read is none: nothing of it was done.
    pub fn detaching(&self) -> Option<Detached> {
        let kept = self.setting::<((String, Uuid), Uuid, [u8; 32])>(DETACHING);
        let (from, local, identity) = kept.ok().flatten()?;
        Some(Detached {
            from,
            local,
            identity,
        })
    }

    pub fn set_detaching(&self, detaching: Option<&Detached>) -> Result<(), HostStateError> {
        match detaching {
            Some(kept) => {
                let kept = (kept.from.clone(), kept.local, kept.identity);
                self.set_setting(DETACHING, &kept)
            }
            None => self.write(AccountWrite::RemoveSettings(vec![DETACHING.to_owned()])),
        }
    }

    /// The local accounts whose files were added to one on a server. What does not read is none:
    /// each shows as the account it still is.
    pub fn attached(&self) -> Vec<Attached> {
        let kept = self.setting::<Vec<(Uuid, (String, Uuid), bool)>>(ATTACHED);
        let kept = kept.ok().flatten().unwrap_or_default().into_iter();
        kept.map(|(local, to, stays)| Attached { local, to, stays })
            .collect()
    }

    pub fn set_attached(&self, attached: &[Attached]) -> Result<(), HostStateError> {
        if attached == self.attached() {
            return Ok(());
        }
        let kept: Vec<_> = (attached.iter().cloned())
            .map(|Attached { local, to, stays }| (local, to, stays))
            .collect();
        self.set_setting(ATTACHED, &kept)
    }

    /// What is being taken over. What does not read is none: each file is still an account's own.
    pub fn taking(&self) -> Vec<Taking> {
        let kept = self.setting::<Vec<((String, Uuid), Uuid, Vec<Uuid>)>>(TAKING);
        let kept = kept.ok().flatten().unwrap_or_default().into_iter();
        kept.map(|(to, from, blocks)| Taking { to, from, blocks })
            .collect()
    }

    pub fn set_taking(&self, taking: &[Taking]) -> Result<(), HostStateError> {
        if taking == self.taking() {
            return Ok(());
        }
        let kept: Vec<_> = (taking.iter().cloned())
            .map(|Taking { to, from, blocks }| (to, from, blocks))
            .collect();
        self.set_setting(TAKING, &kept)
    }

    /// Keeps `pending` as the sign-in in flight, or that there is none.
    pub fn set_sign_in(&self, pending: Option<PendingSignIn>) -> Result<(), HostStateError> {
        let Some(PendingSignIn {
            url,
            authorization,
            code,
            secret,
            interval,
            until,
            link,
        }) = pending
        else {
            let keys = SIGNING_IN.map(str::to_owned).to_vec();
            return self.write(AccountWrite::RemoveSettings(keys));
        };
        match link {
            Some(link) => self.set_setting(SIGN_IN_LINK, &link)?,
            None => self.write(AccountWrite::RemoveSettings(vec![SIGN_IN_LINK.to_owned()]))?,
        }
        self.set_setting(
            SIGN_IN,
            &((url, authorization), (code, secret), interval, until),
        )
    }

    pub fn sign_in(&self) -> Result<Option<PendingSignIn>, HostStateError> {
        let kept = self.setting(SIGN_IN)?;
        let link = self.setting(SIGN_IN_LINK)?;
        Ok(kept.map(
            |((url, authorization), (code, secret), interval, until)| PendingSignIn {
                url,
                authorization,
                code,
                secret,
                interval,
                until,
                link,
            },
        ))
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
        if let Some(existing) = self.setting("client_id")? {
            return Ok(existing);
        }
        let id = Uuid::new_v4();
        self.set_setting("client_id", &id)?;
        Ok(id)
    }

    /// Keeps `keys` as this device's keys for pushes it decrypts itself (Android's UnifiedPush
    /// receiver) unless some are kept already: of two callers at once, the first one's stay.
    pub fn keep_push_keys(&self, keys: &[u8]) -> Result<(), HostStateError> {
        self.keeper.keep_push_keys(keys)
    }

    pub fn push_keys(&self) -> Result<Option<Vec<u8>>, HostStateError> {
        self.keeper.push_keys()
    }

    /// The endpoint the push distributor gave this device, until it takes it back.
    pub fn push_endpoint(&self) -> Result<Option<String>, HostStateError> {
        self.keeper.push_endpoint()
    }

    /// Keeps the endpoint with the keys it was made for: nothing is kept without keys.
    pub fn set_push_endpoint(&self, endpoint: Option<&str>) -> Result<(), HostStateError> {
        self.keeper.set_push_endpoint(endpoint)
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
        self.keeper.first_showing(digest, at, forget_before)
    }
}

/// Reads and writes `accounts.sqlite3`.
pub(crate) struct AccountKeeper {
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
        Ok(AccountsHeld {
            accounts: self.accounts()?,
            gateways: self.gateways()?,
            leaving: BTreeMap::new(),
            settings: settings(&self.connection, "account_settings")?,
            identities: self.identities()?,
        })
    }

    fn accounts(&self) -> Result<Vec<SavedAccount>, HostStateError> {
        let mut statement = self.connection.prepare(
            "SELECT server_key, account_id, email, display_name, token, last_organization_id
             FROM saved_accounts ORDER BY display_name COLLATE NOCASE, account_id",
        )?;
        let accounts = statement
            .query_map([], |row| {
                let server = parse_server(row.get(0)?)?;
                let account_id = parse_uuid(row.get::<_, String>(1)?)?;
                let last_organization_id = row
                    .get::<_, Option<String>>(5)?
                    .map(parse_uuid)
                    .transpose()?;
                Ok(SavedAccount {
                    server,
                    id: account_id,
                    email: row.get(2)?,
                    name: row.get(3)?,
                    token: row.get(4)?,
                    last_organization_id,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(accounts)
    }

    /// Each of a server's accounts holds its gateway's token (`authorization`). Builds that kept one
    /// an account may have left several: any of them, as the person is asked for one refused.
    fn gateways(&self) -> Result<BTreeMap<String, String>, HostStateError> {
        let mut statement = self.connection.prepare(
            "SELECT server_key, authorization FROM saved_accounts
             WHERE trim(authorization) <> ''",
        )?;
        let gateways = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(gateways)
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

    fn set_gateway(&self, server: &ServerLocation, token: &str) -> Result<(), HostStateError> {
        self.connection.execute(
            "UPDATE saved_accounts SET authorization = ?2 WHERE server_key = ?1",
            params![server.key(), token],
        )?;
        Ok(())
    }

    fn remove_setting(&self, key: &str) -> Result<(), HostStateError> {
        self.connection
            .execute("DELETE FROM account_settings WHERE key = ?1", [key])?;
        Ok(())
    }

    /// Keeps all of `write` or nothing of it.
    pub fn keep(&self, write: &AccountWrite) -> Result<(), HostStateError> {
        let whole = self.connection.unchecked_transaction()?;
        self.put(write)?;
        Ok(whole.commit()?)
    }

    fn put(&self, write: &AccountWrite) -> Result<(), HostStateError> {
        match write {
            AccountWrite::SaveAccount(saved) => {
                let gateway = self.gateways()?.remove(saved.server.key());
                self.connection.execute(
                    "INSERT INTO saved_accounts
                     (server_key, account_id, email, display_name, token, last_organization_id,
                      authorization)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                     ON CONFLICT(server_key, account_id) DO UPDATE SET
                        email = excluded.email,
                        display_name = excluded.display_name,
                        token = excluded.token,
                        last_organization_id = excluded.last_organization_id",
                    params![
                        saved.server.key(),
                        saved.id.to_string(),
                        &saved.email,
                        &saved.name,
                        &saved.token,
                        saved.last_organization_id.map(|id| id.to_string()),
                        gateway
                    ],
                )?;
            }
            AccountWrite::SignIn(saved, gateway) => {
                self.put(&AccountWrite::SaveAccount(saved.clone()))?;
                if let Some(token) = gateway {
                    self.set_gateway(&saved.server, token)?;
                }
                for key in SIGNING_IN {
                    self.remove_setting(key)?;
                }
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
                if self.setting(ACTIVE)? == Some(active(saved)?) {
                    self.remove_setting(ACTIVE)?;
                }
            }
            AccountWrite::SetGateway(server, token) => self.set_gateway(server, token)?,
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

fn parse_server(key: String) -> Result<ServerLocation, rusqlite::Error> {
    let length = key.len();
    ServerLocation::of_key(key).ok_or_else(|| {
        // Not what it is: this goes to the log.
        let why = "an account's server is neither this device nor an address";
        rusqlite::Error::FromSqlConversionFailure(length, rusqlite::types::Type::Text, why.into())
    })
}

fn parse_uuid(value: String) -> Result<Uuid, rusqlite::Error> {
    Uuid::parse_str(&value).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            value.len(),
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}
