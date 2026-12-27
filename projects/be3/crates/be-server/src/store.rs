pub mod codes;
pub(crate) mod identity_changes;
pub mod invite_codes;
pub mod login_links;
pub(crate) mod mailbox;
pub(crate) mod passkeys;
pub(crate) mod portal;
pub mod providers;
pub(crate) mod remembered;

/// A test's way to keep a store job running for as long as it likes.
#[cfg(test)]
pub(crate) mod held {
    use std::{
        collections::HashMap,
        sync::{Mutex, mpsc},
    };

    use uuid::Uuid;

    type Held = (tokio::sync::oneshot::Sender<()>, mpsc::Receiver<()>);

    static HELD: Mutex<Option<HashMap<Uuid, Held>>> = Mutex::new(None);

    /// Makes the next graph job for `organization` tell `reached` when it starts, then wait on
    /// its blocking thread until the returned sender sends or is dropped.
    pub(crate) fn hold(
        organization: Uuid,
    ) -> (tokio::sync::oneshot::Receiver<()>, mpsc::Sender<()>) {
        let (reached, started) = tokio::sync::oneshot::channel();
        let (release, held) = mpsc::channel();
        HELD.lock()
            .unwrap()
            .get_or_insert_with(HashMap::new)
            .insert(organization, (reached, held));
        (started, release)
    }

    pub(super) fn wait(organization: Uuid) {
        let held = HELD
            .lock()
            .unwrap()
            .as_mut()
            .and_then(|held| held.remove(&organization));
        if let Some((reached, held)) = held {
            let _ = reached.send(());
            let _ = held.recv();
        }
    }
}
pub(crate) mod usage;
pub use mailbox::MAX_LETTERS_FROM_ONE;
pub use portal::{AccountSession, MailLink};
use std::{
    collections::{BTreeMap, HashMap, hash_map::Entry},
    path::{Path, PathBuf},
    sync::Arc,
};
pub use usage::{DEFAULT_ACCOUNT_QUOTA, DEFAULT_UPLOAD_GRACE, StorageLimits};

use be_block_graph::{Access, BlockGraph, BlockNode, BlockParent, GraphError, ObjectRefs};
use be_block_protocol::{Agent, ErrorCode, Organization, OrganizationKind, OrganizationRole};
use be_lib_parts::Hash;
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::{ServerError, outside::Outside, schema};

pub use be_block_protocol::MAX_OBJECT_BYTES;

#[derive(Clone, Copy, Debug)]
pub struct Identity {
    pub account: Uuid,
    pub organization: Uuid,
    pub role: OrganizationRole,
    /// For a block's agent, the block it is bound to: it reaches that block and the blocks
    /// under it and nothing else (`blocks::Visibility`).
    pub bound: Option<Uuid>,
}

impl Identity {
    pub fn is_administrator(&self) -> bool {
        self.role == OrganizationRole::Administrator
    }
}

#[derive(Clone, Debug)]
pub struct Profile {
    pub account: Uuid,
    pub email: String,
    pub display_name: String,
}

/// The server's metadata and objects. Cloning it is cheap and shares everything. Its SQL runs
/// as owned jobs on tokio's blocking pool (`with_database`, `with_graph`), one at a time under
/// the database lock, so a slow call never stalls the runtime's threads and with them every
/// other connection.
#[derive(Clone)]
pub struct ServerStore(Arc<Shared>);

impl std::ops::Deref for ServerStore {
    type Target = Shared;

    fn deref(&self) -> &Shared {
        &self.0
    }
}

pub struct Shared {
    database: Arc<Mutex<Connection>>,
    pub(crate) session_changes: tokio::sync::watch::Sender<u64>,
    objects: crate::objects::Objects,
    graphs: std::sync::Mutex<HashMap<Uuid, Arc<std::sync::RwLock<Cached>>>>,
    /// A read-only connection beside the writer (the database is in WAL mode), for reads that
    /// must not wait behind writes: whether a reader may download an object.
    reader: std::sync::Mutex<Connection>,
    graph_loads: std::sync::atomic::AtomicU64,
    /// Batches running (`batch`), while which `read_graph` reads nothing.
    batching: std::sync::atomic::AtomicUsize,
    object_refs: std::sync::Mutex<ObjectRefs>,
    pub(crate) remembered: remembered::Remembered,
    server: crate::organization::ServerKey,
    policies: std::sync::Mutex<HashMap<Uuid, crate::organization::HeldPolicies>>,
    limits: StorageLimits,
    /// Each payer whose `account_usage` row changes, for the connections following it.
    pub(crate) usage_changes: tokio::sync::broadcast::Sender<Uuid>,
    /// Objects a job freed inside a transaction it does not end (`forget_blocks`, from inside
    /// a grant), deleted from the object store once a job ends outside any transaction and the
    /// database agrees nothing holds them (`remove_freed_later`).
    freed_later: std::sync::Mutex<Vec<be_lib_parts::Hash>>,
    /// Counts this store on the thread it was opened on while it is seeded
    /// (`outside::current`'s check).
    _seeded: crate::outside::SeededHere,
    /// Its randomness and time of day, its jobs' current one (`outside::current`).
    outside: Outside,
}

/// Agents one account may have created and not yet removed, not counting blocks' agents.
pub const MAX_AGENTS_PER_CREATOR: i64 = 16;

/// Agents bound to one block (`create_agent`'s `bound_to`).
pub const MAX_AGENTS_PER_BLOCK: i64 = 4;

/// Blocks' agents one account may have made and not yet removed, over all blocks.
pub const MAX_BLOCK_AGENTS_PER_CREATOR: i64 = 64;

/// Payers whose usage changed that a connection following its storage may fall behind by;
/// one further behind reads its usage again rather than missing a change.
pub const USAGE_CHANGES_QUEUED: usize = 256;

impl ServerStore {
    /// Its randomness and time of day (`outside`).
    pub(crate) fn outside(&self) -> &Outside {
        &self.0.outside
    }

    /// Opens the server in `root` with the default limits and its objects in `root/objects`.
    pub fn open(root: impl AsRef<Path>) -> Result<Self, ServerError> {
        Self::open_with(root, StorageLimits::DEFAULT, None, Outside::SYSTEM)
    }

    /// Opens the server in `root`, with its objects in `bucket` (behind a cache in
    /// `root/object-cache`) or, with none, in `root/objects`.
    pub fn open_with(
        root: impl AsRef<Path>,
        limits: StorageLimits,
        bucket: Option<&crate::objects::BucketConfig>,
        outside: Outside,
    ) -> Result<Self, ServerError> {
        let root: PathBuf = root.as_ref().to_path_buf();
        std::fs::create_dir_all(&root)?;
        let connection = be_lib_sqlite_schema::open(root.join("metadata.sqlite"))?;
        schema::initialize(&connection)?;
        let object_refs = load_object_refs(&connection)?;
        let server = crate::outside::scoped(&outside, || {
            crate::organization::ServerKey::load_or_create(&connection)
        })?;
        let objects = crate::objects::Objects::open(&root, bucket)?;
        let reader = Connection::open_with_flags(
            root.join("metadata.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        reader.busy_timeout(be_lib_sqlite_schema::BUSY_TIMEOUT)?;
        Ok(Self(Arc::new(Shared {
            database: Arc::new(Mutex::new(connection)),
            session_changes: tokio::sync::watch::channel(0).0,
            objects,
            graphs: std::sync::Mutex::new(HashMap::new()),
            reader: std::sync::Mutex::new(reader),
            graph_loads: std::sync::atomic::AtomicU64::new(0),
            batching: std::sync::atomic::AtomicUsize::new(0),
            object_refs: std::sync::Mutex::new(object_refs),
            remembered: remembered::Remembered::default(),
            server,
            policies: std::sync::Mutex::new(HashMap::new()),
            limits,
            usage_changes: tokio::sync::broadcast::channel(USAGE_CHANGES_QUEUED).0,
            freed_later: std::sync::Mutex::new(Vec::new()),
            _seeded: crate::outside::SeededHere::of(&outside),
            outside,
        })))
    }

    /// Makes an account for `email` directly, with its email identity and an app session,
    /// as the operator's tools and tests do; people register through the portal.
    pub async fn register(
        &self,
        email: &str,
        display_name: &str,
    ) -> Result<(Profile, String), ServerError> {
        let email = normalize_email(email)?;
        let display_name = crate::limits::name("a display name", display_name)?.to_owned();
        let account = self.outside().uuid();
        self.with_database(move |_, database| {
            let existing: Option<String> = database
                .query_row(
                    "SELECT id FROM accounts WHERE email = ?1",
                    [&email],
                    |row| row.get(0),
                )
                .optional()?;
            if existing.is_some() {
                return Err(ServerError::Refused(
                    ErrorCode::EmailAlreadyRegistered,
                    "that email is already registered".into(),
                ));
            }
            let transaction = be_lib_sqlite_schema::write_transaction(database)?;
            transaction.execute(
                "INSERT INTO accounts (id, email, display_name) VALUES (?1, ?2, ?3)",
                params![account.to_string(), email, display_name],
            )?;
            codes::add_email_identity(&transaction, &account.to_string(), &email)?;
            let personal = personal_organization(&transaction)?;
            transaction.execute(
                "INSERT OR IGNORE INTO memberships (organization_id, account_id, role)
                 VALUES (?1, ?2, 'editor')",
                params![personal.to_string(), account.to_string()],
            )?;
            let token = issue_token(&transaction, account)?;
            transaction.commit()?;
            Ok((
                Profile {
                    account,
                    email,
                    display_name,
                },
                token,
            ))
        })
        .await
    }

    pub async fn checkpoint(&self) -> Result<(), ServerError> {
        self.with_database(|_, database| {
            database.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
            Ok(())
        })
        .await
    }

    /// The account an app token is for. A token expires `APP_SESSION_IDLE` after it was last
    /// used, and each use renews it, writing at most once a day (projects/be3/guides/blocks/server.md, "Accounts").
    pub async fn resolve_token(&self, token: &str) -> Result<Profile, ServerError> {
        let token = token.to_owned();
        self.with_database(move |_, database| {
            let token_hash = hash_token(TokenKind::Session, &token);
            let now = portal::now();
            let row: Option<(String, String, String, i64)> = database
                .query_row(
                    "SELECT accounts.id, COALESCE(accounts.email, ''), accounts.display_name, sessions.expires FROM sessions
                     JOIN accounts ON accounts.id = sessions.account_id
                     WHERE sessions.token_hash = ?1 AND sessions.kind = 'app' AND sessions.expires > ?2",
                    params![token_hash, now],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .optional()?;
            let Some((id, email, display_name, expires)) = row else {
                return Err(ServerError::Refused(
                    ErrorCode::InvalidCredentials,
                    "that session token is not valid".into(),
                ));
            };
            if expires < now + APP_SESSION_IDLE - 86400 {
                database.execute(
                    "UPDATE sessions SET expires = ?2 WHERE token_hash = ?1",
                    params![token_hash, now + APP_SESSION_IDLE],
                )?;
            }
            Ok(Profile {
                account: parse_uuid(&id)?,
                email,
                display_name,
            })
        })
        .await
    }

    pub async fn profile(&self, account: Uuid) -> Result<Profile, ServerError> {
        self.with_database(move |_, database| {
            let (email, display_name): (String, String) = database.query_row(
                "SELECT COALESCE(email, ''), display_name FROM accounts WHERE id = ?1",
                [account.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?;
            Ok(Profile {
                account,
                email,
                display_name,
            })
        })
        .await
    }

    pub async fn logout(&self, token: &str) -> Result<(), ServerError> {
        let token = token.to_owned();
        self.with_database(move |store, database| {
            database.execute(
                "DELETE FROM sessions WHERE token_hash = ?1",
                [hash_token(TokenKind::Session, &token)],
            )?;
            store.sessions_changed();
            Ok(())
        })
        .await
    }

    pub async fn list_organizations(
        &self,
        account: Uuid,
    ) -> Result<Vec<Organization>, ServerError> {
        self.with_database(move |_, database| {
            let mut statement = database.prepare(
                "SELECT organizations.id, organizations.name, organizations.kind, memberships.role
                 FROM memberships
                 JOIN organizations ON organizations.id = memberships.organization_id
                 WHERE memberships.account_id = ?1
                 ORDER BY organizations.kind = 'company', organizations.name",
            )?;
            let rows = statement.query_map([account.to_string()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })?;
            let mut organizations = Vec::new();
            for row in rows {
                let (id, name, kind, role) = row?;
                let id = parse_uuid(&id)?;
                organizations.push(Organization {
                    id,
                    name,
                    kind: decode_kind(&kind)?,
                    role: decode_role(&role)?,
                    escrows: crate::keys::escrow_chain(database, id)?,
                });
            }
            Ok(organizations)
        })
        .await
    }

    pub async fn create_organization(
        &self,
        account: Uuid,
        id: Uuid,
        name: &str,
        root: Vec<u8>,
        pinned: Vec<u8>,
    ) -> Result<Organization, ServerError> {
        let name = crate::limits::name("an organization name", name)?.to_owned();
        self.with_database(move |_, database| {
            let created: i64 = database
                .prepare_cached("SELECT COUNT(*) FROM organizations WHERE owner_id = ?1")?
                .query_row([account.to_string()], |row| row.get(0))?;
            if created >= crate::limits::MAX_ORGANIZATIONS_PER_ACCOUNT {
                return Err(crate::limits::too_many(
                    "organizations one account creates",
                    crate::limits::MAX_ORGANIZATIONS_PER_ACCOUNT,
                ));
            }
            let transaction = be_lib_sqlite_schema::write_transaction(database)?;
            let exists: bool = transaction
                .prepare_cached("SELECT EXISTS (SELECT 1 FROM organizations WHERE id = ?1)")?
                .query_row([id.to_string()], |row| row.get(0))?;
            if exists {
                return Err(ServerError::Refused(
                    ErrorCode::InvalidRequest,
                    "that organization id is taken".into(),
                ));
            }
            transaction.execute(
                "INSERT INTO organizations (id, name, owner_id) VALUES (?1, ?2, ?3)",
                params![id.to_string(), name, account.to_string()],
            )?;
            transaction.execute(
                "INSERT INTO memberships (organization_id, account_id, role) VALUES (?1, ?2, 'administrator')",
                params![id.to_string(), account.to_string()],
            )?;
            crate::access::store_organization_root(&transaction, account, id, &root)?;
            crate::keys::pin_escrow(&transaction, account, account, id, &pinned)?;
            transaction.commit()?;
            Ok(Organization {
                id,
                name,
                kind: OrganizationKind::Company,
                role: OrganizationRole::Administrator,
                escrows: Vec::new(),
            })
        })
        .await
    }

    /// The organization's access log, root first (`Query::Log`): whole to an administrator, else
    /// a proof path of the caller's own records and its sealers' (`access::served_log`), so a
    /// member learns no other member from it; only after `held` when served whole and it holds
    /// that entry.
    pub async fn organization_log(
        &self,
        identity: Identity,
        held: Option<be_block_protocol::HeldEntry>,
    ) -> Result<be_block_protocol::AccessLogPage, ServerError> {
        self.with_graph(identity.organization, move |_, _, database| {
            if crate::access::organization_log(database, identity.organization)?.is_empty() {
                return Ok(be_block_protocol::AccessLogPage {
                    from: 0,
                    entries: Vec::new(),
                });
            }
            let seen = crate::blocks::visibility(identity);
            let reader = (!seen.served_whole_organization()).then_some(identity.account);
            crate::access::served_log(
                database,
                be_block_keys::LogKind::Organization,
                identity.organization,
                identity.organization,
                reader,
                Vec::new(),
                held,
            )
        })
        .await
    }

    pub async fn personal_organization(&self) -> Result<Uuid, ServerError> {
        self.with_database(move |_, database| personal_organization(database))
            .await
    }

    pub async fn join_personal_organization(&self, account: Uuid) -> Result<Uuid, ServerError> {
        self.with_database(move |_, database| {
            let organization = personal_organization(database)?;
            database.execute(
                "INSERT OR IGNORE INTO memberships (organization_id, account_id, role)
                 VALUES (?1, ?2, 'editor')",
                params![organization.to_string(), account.to_string()],
            )?;
            Ok(organization)
        })
        .await
    }

    /// Makes an agent of `caller`'s in `organization`. One `bound_to` a block, which the caller
    /// must manage, is granted Edit on it at once and is counted against the block's
    /// `MAX_AGENTS_PER_BLOCK` rather than the caller's `MAX_AGENTS_PER_CREATOR`; it also answers
    /// the block's audience before the grant, to announce the change to.
    pub async fn create_agent(
        &self,
        caller: Uuid,
        organization: Uuid,
        account: Uuid,
        name: &str,
        recovery: [u8; 32],
        signing: [u8; 32],
        contact: Vec<u8>,
        record: Vec<u8>,
        escrow: Vec<u8>,
        bound: Option<be_block_protocol::BoundAgent>,
        member: Option<Vec<u8>>,
    ) -> Result<(Agent, String, std::collections::BTreeSet<Uuid>), ServerError> {
        let bound_to = bound.as_ref().map(|bound| bound.block);
        let role = self.membership(caller, organization).await?;
        let name = crate::limits::name("an agent's name", name)?.to_owned();
        crate::limits::at_most(
            "a pinned escrow",
            escrow.len(),
            crate::limits::MAX_SEALED_BYTES,
        )?;
        // An agent's id is its maker's and its keys' (`be_block_keys::agent_account`), so no
        // record signing it in can claim a person's.
        let identity = be_block_keys::PublicIdentity {
            public: be_block_keys::RecoveryPublic(recovery),
            signing: be_block_keys::SigningPublic(signing),
        };
        if account.into_bytes() != be_block_keys::agent_account(caller.into_bytes(), &identity) {
            return Err(ServerError::Refused(
                ErrorCode::InvalidRequest,
                "an agent's account id is derived from its maker and its keys".into(),
            ));
        }
        let email = be_block_protocol::agent_email(account);
        self.with_graph(organization, move |store, graph, database| {
            let mut before = std::collections::BTreeSet::new();
            if let Some(block) = bound_to {
                let seen = crate::blocks::visibility(Identity {
                    account: caller,
                    organization,
                    role,
                    bound: None,
                });
                if !graph.is_live(block) || !seen.can_manage(graph, block) {
                    return Err(ServerError::Refused(
                        ErrorCode::PermissionDenied,
                        format!("block {block} is not managed by this account"),
                    ));
                }
                if graph.owner_only_root(block).is_some() {
                    return Err(ServerError::Refused(
                        ErrorCode::PermissionDenied,
                        format!("block {block} is readable by its author alone"),
                    ));
                }
                before = graph.audience(block);
            }
            let transaction = be_lib_sqlite_schema::write_transaction(database)?;
            let (created, most, what): (i64, i64, &str) = match bound_to {
                Some(block) => (
                    transaction.query_row(
                        "SELECT count(*) FROM agents WHERE organization_id = ?1 AND bound_to = ?2",
                        params![organization.to_string(), block.to_string()],
                        |row| row.get(0),
                    )?,
                    MAX_AGENTS_PER_BLOCK,
                    "a block",
                ),
                None => (
                    transaction.query_row(
                        "SELECT count(*) FROM agents WHERE created_by = ?1 AND bound_to IS NULL",
                        [caller.to_string()],
                        |row| row.get(0),
                    )?,
                    MAX_AGENTS_PER_CREATOR,
                    "an account",
                ),
            };
            if created >= most {
                return Err(ServerError::Refused(
                    ErrorCode::InvalidRequest,
                    format!("{what} may have at most {most} agents; remove one first"),
                ));
            }
            let made: i64 = transaction.query_row(
                "SELECT count(*) FROM agents WHERE created_by = ?1 AND bound_to IS NOT NULL",
                [caller.to_string()],
                |row| row.get(0),
            )?;
            if bound_to.is_some() && made >= MAX_BLOCK_AGENTS_PER_CREATOR {
                return Err(ServerError::Refused(
                    ErrorCode::InvalidRequest,
                    format!(
                        "an account may have at most {MAX_BLOCK_AGENTS_PER_CREATOR} blocks' agents; remove one first"
                    ),
                ));
            }
            let taken = transaction
                .query_row(
                    "SELECT 1 FROM accounts WHERE id = ?1",
                    [account.to_string()],
                    |_| Ok(()),
                )
                .optional()?
                .is_some();
            if taken {
                return Err(ServerError::Refused(
                    ErrorCode::InvalidRequest,
                    "an agent is made with an account id no account has".into(),
                ));
            }
            transaction.execute(
                "INSERT INTO accounts (id, email, display_name) VALUES (?1, ?2, ?3)",
                params![account.to_string(), email, name],
            )?;
            transaction.execute(
                "INSERT INTO agents (account_id, organization_id, created_by, bound_to)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    account.to_string(),
                    organization.to_string(),
                    caller.to_string(),
                    bound_to.map(|block| block.to_string())
                ],
            )?;
            transaction.execute(
                "INSERT INTO memberships (organization_id, account_id, role) VALUES (?1, ?2, ?3)",
                params![
                    organization.to_string(),
                    account.to_string(),
                    encode_role(OrganizationRole::Editor)
                ],
            )?;
            transaction.execute(
                "INSERT INTO recovery_keys (account_id, public, signing) VALUES (?1, ?2, ?3)",
                params![account.to_string(), recovery.to_vec(), signing.to_vec()],
            )?;
            crate::contacts::befriend(&transaction, caller, &record, account, &contact)?;
            crate::keys::pin_escrow(&transaction, account, caller, organization, &escrow)?;
            // Its access comes only from the grant its creator signed.
            if let Some(bound) = &bound {
                crate::access::append_grant(
                    &transaction,
                    organization,
                    bound.block,
                    caller,
                    account,
                    Access::Edit,
                    &bound.signed,
                )?;
                crate::blocks::revoke_or_grant(store,
                    graph,
                    &transaction,
                    organization,
                    bound.block,
                    account,
                    Access::Edit,
                )?;
            }
            // In an organization with a log, its maker signs it in there.
            let logged = !crate::access::organization_log(&transaction, organization)?.is_empty();
            match (logged, &member) {
                (true, Some(member)) => crate::access::append_member(
                    &transaction,
                    organization,
                    caller,
                    account,
                    true,
                    true,
                    member,
                )?,
                (true, None) => {
                    return Err(ServerError::Refused(
                        ErrorCode::InvalidRequest,
                        "an agent is signed in by the member record its maker signs".into(),
                    ));
                }
                (false, Some(_)) => {
                    return Err(ServerError::Refused(
                        ErrorCode::InvalidRequest,
                        "an organization with no log takes no member record".into(),
                    ));
                }
                (false, None) => {}
            }
            let token = issue_token(&transaction, account)?;
            transaction.commit()?;
            Ok((
                Agent {
                    account,
                    name,
                    email,
                },
                token,
                before,
            ))
        })
        .await
    }

    /// Issues `agent`, one of `caller`'s, a new token and revokes every older one, so a copy
    /// of an older one no longer signs in and its connections close.
    pub async fn rotate_agent_token(
        &self,
        caller: Uuid,
        organization: Uuid,
        agent: Uuid,
    ) -> Result<String, ServerError> {
        self.membership(caller, organization).await?;
        let token = self
            .with_graph(organization, move |_, graph, database| {
                require_agent_of(graph, database, caller, organization, agent)?;
                let transaction = be_lib_sqlite_schema::write_transaction(database)?;
                transaction.execute(
                    "DELETE FROM sessions WHERE account_id = ?1",
                    [agent.to_string()],
                )?;
                let token = issue_token(&transaction, agent)?;
                transaction.commit()?;
                Ok(token)
            })
            .await?;
        self.sessions_changed();
        Ok(token)
    }

    /// The organization and block `account` is a block's agent of, if it is one.
    pub async fn bound_to(&self, account: Uuid) -> Result<Option<(Uuid, Uuid)>, ServerError> {
        self.with_database(move |_, database| {
            let row: Option<(String, String)> = database
                .query_row(
                    "SELECT organization_id, bound_to FROM agents
                     WHERE account_id = ?1 AND bound_to IS NOT NULL",
                    [account.to_string()],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            row.map(|(organization, block)| Ok((parse_uuid(&organization)?, parse_uuid(&block)?)))
                .transpose()
        })
        .await
    }

    /// Refuses every call of a block's agent while its block is in the trash; Restore lets them
    /// through again.
    pub async fn require_bound_live(
        &self,
        organization: Uuid,
        block: Uuid,
    ) -> Result<(), ServerError> {
        let live = match self.read_graph(organization, |graph| graph.is_live(block)) {
            Some(live) => live,
            None => {
                self.with_graph(organization, move |_, graph, _| Ok(graph.is_live(block)))
                    .await?
            }
        };
        match live {
            true => Ok(()),
            false => Err(ServerError::Refused(
                ErrorCode::PermissionDenied,
                "the block this agent is bound to is in the trash".into(),
            )),
        }
    }

    /// The members of the organization open: every one, to an administrator; to anyone else,
    /// the agents it made.
    pub async fn list_members(
        &self,
        identity: Identity,
    ) -> Result<Vec<be_block_protocol::Member>, ServerError> {
        self.with_database(move |_, database| {
            let contacts = crate::contacts::contacts_of(database, identity.account)?;
            let mut statement = database.prepare(
                "SELECT accounts.id, COALESCE(accounts.email, ''), accounts.display_name, memberships.role,
                        agents.created_by, agents.bound_to
                 FROM memberships
                 JOIN accounts ON accounts.id = memberships.account_id
                 LEFT JOIN agents ON agents.account_id = memberships.account_id
                    AND agents.organization_id = memberships.organization_id
                 WHERE memberships.organization_id = ?1 AND (?2 OR agents.created_by = ?3)
                 ORDER BY accounts.display_name, accounts.email",
            )?;
            let rows = statement.query_map(
                params![
                    identity.organization.to_string(),
                    identity.is_administrator(),
                    identity.account.to_string()
                ],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, Option<String>>(4)?,
                        row.get::<_, Option<String>>(5)?,
                    ))
                },
            )?;
            let mut members = Vec::new();
            for row in rows {
                let (account, email, display_name, role, created_by, bound_to) = row?;
                let account = parse_uuid(&account)?;
                members.push(be_block_protocol::Member {
                    account,
                    email,
                    display_name,
                    role: decode_role(&role)?,
                    created_by: created_by.as_deref().map(parse_uuid).transpose()?,
                    bound_to: bound_to.as_deref().map(parse_uuid).transpose()?,
                    contact: contacts.contains(&account),
                });
            }
            Ok(members)
        })
        .await
    }

    /// Sets `account`'s role, answering the tops of the trees of the blocks' agents forgotten
    /// with it (`Removed::trees`).
    pub async fn set_role(
        &self,
        identity: Identity,
        account: Uuid,
        role: OrganizationRole,
        signed: Option<Vec<u8>>,
    ) -> Result<Vec<Uuid>, ServerError> {
        require_administrator(identity)?;
        let organization = identity.organization;
        self.with_graph(organization, move |store, graph, database| {
            let current = crate::contacts::role_in(database, account, organization)?
                .ok_or_else(not_a_member)?;
            if current == role {
                return Ok(Vec::new());
            }
            if is_agent(database, account)? {
                return Err(ServerError::Refused(
                    ErrorCode::PermissionDenied,
                    "an agent's role does not change".into(),
                ));
            }
            if current == OrganizationRole::Administrator {
                refuse_last_administrator(database, organization)?;
            }
            let administrator = role == OrganizationRole::Administrator;
            let changes_administrators =
                administrator != (current == OrganizationRole::Administrator);
            let logged = !crate::access::organization_log(database, organization)?.is_empty();
            let transaction = be_lib_sqlite_schema::write_transaction(database)?;
            match (changes_administrators && logged, signed) {
                (true, Some(signed)) => crate::access::append_administrator(
                    &transaction,
                    organization,
                    identity.account,
                    account,
                    administrator,
                    &signed,
                )?,
                (true, None) => {
                    return Err(ServerError::Refused(
                        ErrorCode::InvalidRequest,
                        "an administrator is made or unmade by the record an administrator signed"
                            .into(),
                    ));
                }
                (false, Some(_)) => {
                    return Err(ServerError::Refused(
                        ErrorCode::InvalidRequest,
                        "only making or unmaking an administrator takes a record".into(),
                    ));
                }
                (false, None) => {}
            }
            transaction.execute(
                "UPDATE memberships SET role = ?3 WHERE organization_id = ?1 AND account_id = ?2",
                params![
                    organization.to_string(),
                    account.to_string(),
                    encode_role(role)
                ],
            )?;
            if current == OrganizationRole::Administrator {
                crate::keys::rotate_escrow_later(&transaction, organization, account)?;
                crate::contacts::revoke_invitations_of(&transaction, account, organization)?;
            }
            let forgotten = forget_orphaned_block_agents(store, graph, &transaction, organization)?;
            transaction.commit()?;
            if !forgotten.agents.is_empty() {
                store.sessions_changed();
            }
            Ok(forgotten.trees)
        })
        .await
    }

    /// Appends `signed`, a member record of the organization (checked as devices check it): an
    /// agent signed in by the account that made it, or one the server removed on its own
    /// (collected with its block, or deleted on taking an account back) signed out by its maker;
    /// or a person removed by an administrator, with `revocations`, the signed revocations of
    /// each grant of theirs a block's log names. Answers what a removal revoked, none for an
    /// agent's record. A person is signed in only by accepting an invitation, and an agent still
    /// a member is removed by `delete_agent`.
    pub async fn append_member(
        &self,
        identity: Identity,
        signed: Vec<u8>,
        revocations: Vec<Vec<u8>>,
    ) -> Result<Option<Removed>, ServerError> {
        let organization = identity.organization;
        self.with_graph(organization, move |store, graph, database| {
            let entry = be_block_keys::Entry::decode(&signed).map_err(|_| {
                ServerError::Refused(ErrorCode::InvalidRequest, "the record does not read".into())
            })?;
            let be_block_keys::Record::Member(named) = &entry.record else {
                return Err(ServerError::Refused(
                    ErrorCode::InvalidRequest,
                    "a member is signed in or out by a member record".into(),
                ));
            };
            let account = Uuid::from_bytes(named.account);
            if !named.agent {
                if named.member {
                    return Err(ServerError::Refused(
                        ErrorCode::InvalidRequest,
                        "a person is signed in by accepting an invitation".into(),
                    ));
                }
                return remove_account(
                    store,
                    graph,
                    database,
                    identity,
                    account,
                    Some(signed),
                    revocations,
                    false,
                )
                .map(Some);
            }
            if !revocations.is_empty() {
                return Err(ServerError::Refused(
                    ErrorCode::InvalidRequest,
                    "only a person's removal carries revocations".into(),
                ));
            }
            let member = crate::contacts::role_in(database, account, organization)?.is_some();
            // An agent is signed in; one the server removed on its own is signed out, by its
            // maker, and one still a member is deleted (`Op::DeleteAgent`).
            if named.member != member {
                return Err(ServerError::Refused(
                    ErrorCode::InvalidRequest,
                    "an agent is signed in, and one no longer a member signed out: delete-agent removes one".into(),
                ));
            }
            if !named.member {
                let transaction = be_lib_sqlite_schema::write_transaction(database)?;
                crate::access::append_member(
                    &transaction,
                    organization,
                    identity.account,
                    account,
                    false,
                    true,
                    &signed,
                )?;
                transaction.commit()?;
                return Ok(None);
            }
            let made_by_caller = database
                .query_row(
                    "SELECT created_by FROM agents WHERE account_id = ?1",
                    [account.to_string()],
                    |row| row.get::<_, String>(0),
                )
                .optional()?
                .map(|maker| maker == identity.account.to_string());
            if made_by_caller != Some(true) {
                return Err(ServerError::Refused(
                    ErrorCode::PermissionDenied,
                    "an agent is signed in by its maker".into(),
                ));
            }
            let transaction = be_lib_sqlite_schema::write_transaction(database)?;
            crate::access::append_member(
                &transaction,
                organization,
                identity.account,
                account,
                true,
                true,
                &signed,
            )?;
            transaction.commit()?;
            Ok(None)
        })
        .await
    }

    /// The grants of `account` in `organization`, named in their blocks' logs, that removing it
    /// revokes (`Query::Revocations`).
    pub async fn member_revocations(
        &self,
        organization: Uuid,
        account: Uuid,
    ) -> Result<Vec<(Uuid, Uuid)>, ServerError> {
        self.with_graph(organization, move |_, graph, database| {
            let pairs = member_grants(graph, account);
            crate::access::named_pairs(database, organization, &pairs)
        })
        .await
    }

    /// Deletes an agent of the organization: by an administrator, or by the account that made it
    /// (a block's agent, while it manages the block). Its connections close.
    pub async fn delete_agent(
        &self,
        identity: Identity,
        account: Uuid,
        signed: Option<Vec<u8>>,
        revocations: Vec<Vec<u8>>,
    ) -> Result<Removed, ServerError> {
        self.with_graph(identity.organization, move |store, graph, database| {
            remove_account(
                store,
                graph,
                database,
                identity,
                account,
                signed,
                revocations,
                true,
            )
        })
        .await
    }

    /// Deletes every agent `creator` made, in every organization, as taking an account back
    /// does (projects/be3/guides/blocks/server.md, "Accounts"): any of them may be an intruder's. Answers their names,
    /// for the notice, and per organization the tops of the trees they could view, which changed
    /// (`Removed::trees`). Grants signed to them (projects/be3/guides/blocks/keys.md, "Access logs") are left for a
    /// device of someone who manages the block to revoke, as for any grantee whose account is gone.
    pub(crate) async fn delete_agents_created_by(
        &self,
        creator: Uuid,
    ) -> Result<(Vec<String>, Vec<(Uuid, Vec<Uuid>)>), ServerError> {
        let made: Vec<(Uuid, Uuid, String)> = self
            .with_database(move |_, database| {
                let mut statement = database.prepare(
                    "SELECT agents.account_id, agents.organization_id, accounts.display_name
                     FROM agents JOIN accounts ON accounts.id = agents.account_id
                     WHERE agents.created_by = ?1 ORDER BY accounts.display_name, agents.account_id",
                )?;
                let rows = statement.query_map([creator.to_string()], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?))
                })?;
                let mut made = Vec::new();
                for row in rows {
                    let (agent, organization, name) = row?;
                    made.push((parse_uuid(&agent)?, parse_uuid(&organization)?, name));
                }
                Ok(made)
            })
            .await?;
        let organizations: std::collections::BTreeSet<Uuid> = made
            .iter()
            .map(|(_, organization, _)| *organization)
            .collect();
        let mut changed = Vec::new();
        for organization in organizations {
            let agents: Vec<Uuid> = made
                .iter()
                .filter(|(_, of, _)| *of == organization)
                .map(|(agent, _, _)| *agent)
                .collect();
            let trees = self
                .with_graph(organization, move |store, graph, database| {
                    let transaction = be_lib_sqlite_schema::write_transaction(database)?;
                    let mut trees = Vec::new();
                    for agent in agents {
                        trees.extend(
                            delete_agent(store, graph, &transaction, organization, agent)?.trees,
                        );
                    }
                    trees.extend(
                        forget_orphaned_block_agents(store, graph, &transaction, organization)?
                            .trees,
                    );
                    transaction.commit()?;
                    store.sessions_changed();
                    Ok(trees)
                })
                .await?;
            changed.push((organization, trees));
        }
        Ok((made.into_iter().map(|(_, _, name)| name).collect(), changed))
    }

    pub async fn issue_session(&self, account: Uuid) -> Result<String, ServerError> {
        self.with_database(move |_, database| issue_token(database, account))
            .await
    }

    pub async fn membership(
        &self,
        account: Uuid,
        organization: Uuid,
    ) -> Result<OrganizationRole, ServerError> {
        self.with_database(move |_, database| {
            let role: Option<String> = database
                .query_row(
                    "SELECT role FROM memberships WHERE organization_id = ?1 AND account_id = ?2",
                    params![organization.to_string(), account.to_string()],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(role) = role else {
                return Err(ServerError::Refused(
                    ErrorCode::PermissionDenied,
                    "that account is not a member of this organization".into(),
                ));
            };
            decode_role(&role)
        })
        .await
    }

    pub async fn add_member(
        &self,
        organization: Uuid,
        account: Uuid,
        role: OrganizationRole,
    ) -> Result<(), ServerError> {
        self.with_database(move |_, database| {
            database.execute(
                "INSERT OR REPLACE INTO memberships (organization_id, account_id, role)
                 VALUES (?1, ?2, ?3)",
                params![
                    organization.to_string(),
                    account.to_string(),
                    encode_role(role)
                ],
            )?;
            Ok(())
        })
        .await
    }

    /// Reads objects in order until the next would take more than `room` bytes, skipping any
    /// that are missing. They are read a batch at a time (`Objects::get_many`), so a bucket
    /// costs a round trip per batch rather than per object; a batch may read past the last
    /// object that fits.
    pub async fn get_objects(
        &self,
        hashes: Vec<Hash>,
        mut room: usize,
    ) -> Result<Vec<Vec<u8>>, ServerError> {
        let store = self.objects.clone();
        blocking(self.outside(), move || {
            let mut objects = Vec::new();
            for batch in hashes.chunks(crate::objects::PARALLEL_READS) {
                for read in store.get_many(batch) {
                    let Some(bytes) = read? else {
                        continue;
                    };
                    let size = be_block_protocol::encoded_len(&bytes);
                    if size > room {
                        return Ok(objects);
                    }
                    room -= size;
                    objects.push(bytes);
                }
            }
            Ok(objects)
        })
        .await
    }
}

/// The database a `ServerStore::batch` holds, lent to each of its jobs in turn: a job waits
/// for it, and gives it back however it ends, even when the call that started it was dropped
/// or it panicked, so the batch can always end its transaction. A job whose call was dropped may
/// first ask for it once the batch has ended, and fails.
struct Lent {
    loan: std::sync::Mutex<Loan>,
    back: std::sync::Condvar,
}

struct Loan {
    /// The database, unless a job has it or the batch ended.
    database: Option<tokio::sync::OwnedMutexGuard<Connection>>,
    ended: bool,
}

type Batch = Arc<Lent>;

impl Lent {
    fn new(database: tokio::sync::OwnedMutexGuard<Connection>) -> Self {
        Self {
            loan: std::sync::Mutex::new(Loan {
                database: Some(database),
                ended: false,
            }),
            back: std::sync::Condvar::new(),
        }
    }

    /// The database for a job, which gives it back, or an error once the batch has ended.
    fn take(&self) -> Result<tokio::sync::OwnedMutexGuard<Connection>, ServerError> {
        Self::taken(&mut self.wait())
    }

    /// The database for the batch's end, which keeps it: every job still waiting for it, or that
    /// asks later, fails.
    fn take_back(&self) -> Result<tokio::sync::OwnedMutexGuard<Connection>, ServerError> {
        let mut loan = self.wait();
        loan.ended = true;
        self.back.notify_all();
        Self::taken(&mut loan)
    }

    /// Waits until no job has the database.
    fn wait(&self) -> std::sync::MutexGuard<'_, Loan> {
        self.back
            .wait_while(self.loan(), |loan| loan.database.is_none() && !loan.ended)
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn taken(loan: &mut Loan) -> Result<tokio::sync::OwnedMutexGuard<Connection>, ServerError> {
        loan.database
            .take()
            .ok_or_else(|| ServerError::Io(std::io::Error::other("the batch ended")))
    }

    fn give(&self, database: tokio::sync::OwnedMutexGuard<Connection>) {
        self.loan().database = Some(database);
        self.back.notify_one();
    }

    fn loan(&self) -> std::sync::MutexGuard<'_, Loan> {
        self.loan
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

tokio::task_local! {
    static BATCH: Batch;
}

/// Runs `job` with the database `held` by the batch this task is in, on the blocking pool. One
/// job runs at a time (a second waits for the first to give the database back); a job that
/// panics fails, with the database given back, and one that starts once the batch ended does not
/// run.
async fn in_batch<R: Send + 'static>(
    store: &ServerStore,
    held: &Batch,
    job: impl FnOnce(&Connection) -> Result<R, ServerError> + Send + 'static,
) -> Result<R, ServerError> {
    let held = Arc::clone(held);
    blocking(store.outside(), move || {
        let database = held.take()?;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&database)));
        held.give(database);
        result.unwrap_or_else(|_| {
            Err(ServerError::Io(std::io::Error::other(
                "a job of a batch panicked",
            )))
        })
    })
    .await
}

/// A batch's end, run when it is dropped: a batch the caller let go of before it ended rolls
/// back, on the blocking pool once its running job gives the database back.
struct Ending {
    store: ServerStore,
    held: Option<Batch>,
    /// Whether its transaction began: one that never did has nothing to roll back.
    begun: bool,
}

/// Lowers the count of batches running however their end goes.
struct Unbatching<'a>(&'a ServerStore);

impl Drop for Unbatching<'_> {
    fn drop(&mut self) {
        self.0
            .batching
            .fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

impl Ending {
    /// Commits or rolls back `held`'s transaction, and forgets what a rollback undid.
    fn end(store: &ServerStore, held: &Lent, kept: bool) -> Result<(), ServerError> {
        let _unbatching = Unbatching(store);
        let database = held.take_back()?;
        let ended = match (kept, database.is_autocommit()) {
            // Nothing began (a BEGIN that failed): nothing to undo.
            (false, true) => Ok(()),
            (true, _) => database.execute_batch("COMMIT"),
            (false, false) => database.execute_batch("ROLLBACK"),
        };
        if !kept || ended.is_err() {
            if ended.is_err() && !database.is_autocommit() {
                let _ = database.execute_batch("ROLLBACK");
            }
            store.forget_cached();
            store.reload_object_refs(&database);
        }
        drop(database);
        Ok(ended?)
    }
}

impl Drop for Ending {
    fn drop(&mut self) {
        let Some(held) = self.held.take() else {
            return;
        };
        if !self.begun {
            tracing::debug!("a batch whose transaction did not begin ends");
            drop(Unbatching(&self.store));
            return;
        }
        tracing::warn!("a batch was let go of before it ended: rolling it back");
        // With no runtime (the server shutting down), SQLite rolls back as the connection
        // closes.
        if tokio::runtime::Handle::try_current().is_err() {
            drop(Unbatching(&self.store));
            return;
        }
        let store = self.store.clone();
        let outside = store.outside().clone();
        drop(spawn_blocking(&outside.clone(), move || {
            if let Err(error) =
                crate::outside::scoped(&outside, || Ending::end(&store, &held, false))
            {
                tracing::error!(%error, "rolling back a batch let go of failed");
            }
        }));
    }
}

/// A transaction left open on the writer outside a batch is a bug that would make every later
/// write a savepoint of it, kept by nothing: it is rolled back, and said.
fn outside_any_transaction(store: &ServerStore, database: &Connection) {
    if database.is_autocommit() {
        return;
    }
    tracing::error!("a transaction was left open on the database: rolling it back");
    let _ = database.execute_batch("ROLLBACK");
    store.forget_cached();
}

/// Runs file work (SQLite, objects on disk), with `outside` its current one, on tokio's
/// blocking pool, or in place for a server a test runs in process (`Outside::in_place`), which
/// a test polls on one thread (projects/be3/guides/test_host.md, The server inside): work on
/// another would finish when that thread's timing says.
pub(crate) async fn blocking<R: Send + 'static>(
    outside: &Outside,
    work: impl FnOnce() -> Result<R, ServerError> + Send + 'static,
) -> Result<R, ServerError> {
    let scoped = outside.clone();
    spawn_blocking(outside, move || crate::outside::scoped(&scoped, work))
        .await
        .map_err(|error| ServerError::Io(std::io::Error::other(error)))?
}

/// `tokio::task::spawn_blocking`, or `work` run in place for a server in process
/// ([`blocking`]).
pub(crate) fn spawn_blocking<R: Send + 'static>(
    outside: &Outside,
    work: impl FnOnce() -> R + Send + 'static,
) -> impl Future<Output = Result<R, tokio::task::JoinError>> {
    use futures_util::FutureExt;
    match outside.in_place() {
        true => std::future::ready(Ok(work())).left_future(),
        false => tokio::task::spawn_blocking(work).right_future(),
    }
}

/// Whether the server holds `hash`: `object_sizes` names every object from when its upload is
/// reserved until it is forgotten, and `confirmed` once its bytes were seen in the object store
/// (`ServerStore::confirm_uploads`), so this asks no object store.
pub(crate) fn stored(connection: &Connection, hash: Hash) -> Result<bool, ServerError> {
    Ok(connection
        .prepare_cached("SELECT EXISTS(SELECT 1 FROM object_sizes WHERE hash = ?1 AND confirmed)")?
        .query_row([hash.to_hex()], |row| row.get(0))?)
}

/// Whether `identity` uploaded `hash` in its organization and proved it has the object's bytes
/// (`ServerStore::reserve_uploads`).
pub(crate) fn uploaded(
    connection: &Connection,
    identity: Identity,
    hash: Hash,
) -> Result<bool, ServerError> {
    Ok(connection
        .prepare_cached(
            "SELECT EXISTS(SELECT 1 FROM object_uploads
             WHERE organization_id = ?1 AND account_id = ?2 AND hash = ?3 AND proven)",
        )?
        .query_row(
            params![
                identity.organization.to_string(),
                identity.account.to_string(),
                hash.to_hex()
            ],
            |row| row.get(0),
        )?)
}

fn load_object_refs(connection: &Connection) -> Result<ObjectRefs, ServerError> {
    let mut statement = connection.prepare("SELECT hash, count FROM object_refs")?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, u32>(1)?))
    })?;
    rows.map(|row| {
        let (hash, count) = row?;
        let hash = Hash::from_hex(&hash).ok_or(ServerError::Corrupt)?;
        Ok((hash, count))
    })
    .collect()
}

pub fn normalize_email(email: &str) -> Result<String, ServerError> {
    let email = email.trim().to_ascii_lowercase();
    let valid = email.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty()
            && local.len() <= 64
            && !domain.is_empty()
            && !domain.contains('@')
            && !domain.split('.').any(str::is_empty)
    });
    if !valid || email.len() > 254 || email.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(ServerError::Refused(
            ErrorCode::InvalidRequest,
            "Email: enter a valid email address of at most 254 bytes.".into(),
        ));
    }
    Ok(email)
}

/// How long an app token lasts unused: a device or agent left alone this long signs in again.
pub const APP_SESSION_IDLE: i64 = 90 * 86400;

fn issue_token(database: &Connection, account: Uuid) -> Result<String, ServerError> {
    let token = crate::outside::current().secret();
    database.execute(
        "INSERT INTO sessions (token_hash, account_id, kind, public_id, created, expires) VALUES (?1, ?2, 'app', ?3, ?4, ?5)",
        params![hash_token(TokenKind::Session, &token), account.to_string(), crate::outside::current().uuid().to_string(), portal::now(), portal::now() + APP_SESSION_IDLE],
    )?;
    Ok(token)
}

/// What a secret the server keeps only the hash of is for. Each kind hashes under its own
/// domain, so a token of one kind never matches a row of another.
#[derive(Clone, Copy)]
pub(crate) enum TokenKind {
    /// A browser's or an app's session (`sessions`).
    Session,
    /// A browser's `be3-attempt` secret.
    Attempt,
    /// An attempt's name in a mailed code's link ([`codes::public_attempt`]).
    PublicAttempt,
    /// A mailed code, with the attempt it belongs to.
    Code,
    /// A provider sign-in's `state` (`oidc_states`).
    ProviderState,
    /// The settings page's check that a provider link or proof began there
    /// ([`providers::start_check`]).
    ProviderStart,
    /// An email change's link (`account_mail`).
    MailLink,
    /// An operator's login link (`login_links`).
    LoginLink,
    /// An invite code (`invite_codes`).
    Invite,
    /// A device sign-in's poll secret, held in memory (`browser_auth::Sessions::poll`).
    Poll,
}

impl TokenKind {
    fn domain(self) -> &'static str {
        match self {
            Self::Session => "be3 session",
            Self::Attempt => "be3 attempt",
            Self::PublicAttempt => "be3 public attempt",
            Self::Code => "be3 code",
            Self::ProviderState => "be3 provider state",
            Self::ProviderStart => "be3 provider start",
            Self::MailLink => "be3 mail link",
            Self::LoginLink => "be3 login link",
            Self::Invite => "be3 invite",
            Self::Poll => "be3 poll",
        }
    }
}

/// The hash of a `kind` of secret, which is all the server keeps of it.
pub(crate) fn hash_token(kind: TokenKind, token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(kind.domain().as_bytes());
    hasher.update([0]);
    hasher.update(token.as_bytes());
    Hash::from_bytes(hasher.finalize().into()).to_hex()
}

pub fn parse_uuid(value: &str) -> Result<Uuid, ServerError> {
    Uuid::parse_str(value).map_err(|_| ServerError::Corrupt)
}

fn personal_organization(database: &Connection) -> Result<Uuid, ServerError> {
    let found: Option<String> = database
        .query_row(
            "SELECT id FROM organizations WHERE kind = 'personal' ORDER BY id LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(id) = found {
        return parse_uuid(&id);
    }
    let id = crate::outside::current().uuid();
    database.execute(
        "INSERT INTO organizations (id, name, owner_id, kind) VALUES (?1, 'Personal', NULL, 'personal')",
        [id.to_string()],
    )?;
    Ok(id)
}

pub fn decode_kind(value: &str) -> Result<OrganizationKind, ServerError> {
    match value {
        "company" => Ok(OrganizationKind::Company),
        "personal" => Ok(OrganizationKind::Personal),
        _ => Err(ServerError::Corrupt),
    }
}

pub fn decode_role(value: &str) -> Result<OrganizationRole, ServerError> {
    match value {
        "administrator" => Ok(OrganizationRole::Administrator),
        "editor" => Ok(OrganizationRole::Editor),
        "guest" => Ok(OrganizationRole::Guest),
        _ => Err(ServerError::Corrupt),
    }
}

pub fn encode_role(role: OrganizationRole) -> &'static str {
    match role {
        OrganizationRole::Administrator => "administrator",
        OrganizationRole::Editor => "editor",
        OrganizationRole::Guest => "guest",
    }
}

pub fn encode_access(access: Access) -> Option<&'static str> {
    match access {
        Access::None => None,
        Access::KnowExists => Some("know_exists"),
        Access::Join => Some("join"),
        Access::View => Some("view"),
        Access::Edit => Some("edit"),
        Access::Manage => Some("manage"),
    }
}

pub fn decode_access(value: &str) -> Result<Access, ServerError> {
    match value {
        "know_exists" => Ok(Access::KnowExists),
        "join" => Ok(Access::Join),
        "view" => Ok(Access::View),
        "edit" => Ok(Access::Edit),
        "manage" => Ok(Access::Manage),
        _ => Err(ServerError::Corrupt),
    }
}

pub fn encode_parent(parent: BlockParent) -> (i64, Option<String>) {
    match parent {
        BlockParent::Detached => (0, None),
        BlockParent::Root => (1, None),
        BlockParent::Block(id) => (2, Some(id.to_string())),
    }
}

pub fn decode_parent(kind: i64, id: Option<String>) -> Result<BlockParent, ServerError> {
    match (kind, id) {
        (0, _) => Ok(BlockParent::Detached),
        (1, _) => Ok(BlockParent::Root),
        (2, Some(id)) => Ok(BlockParent::Block(parse_uuid(&id)?)),
        _ => Err(ServerError::Corrupt),
    }
}

impl From<GraphError> for ServerError {
    fn from(error: GraphError) -> Self {
        match error {
            GraphError::NotFound(id) => Self::Refused(
                ErrorCode::BlockNotFound,
                format!("block {id} does not exist"),
            ),
            GraphError::AlreadyExists(id) => Self::Refused(
                ErrorCode::BlockAlreadyExists,
                format!("block {id} already exists"),
            ),
            GraphError::ParentCycle => Self::Refused(
                ErrorCode::ParentCycle,
                "that parent would make the block its own ancestor".into(),
            ),
        }
    }
}

/// An organization's graph as the store caches it. A graph job that may have left it apart from
/// the database marks it invalid before letting go of it, so a reader that already holds it
/// does not trust it either.
struct Cached {
    graph: BlockGraph,
    valid: bool,
}

impl ServerStore {
    /// Runs `action` on the organization's cached graph, under the lock every graph read and
    /// change takes.
    pub(crate) async fn with_graph<R: Send + 'static>(
        &self,
        organization: Uuid,
        action: impl FnOnce(&ServerStore, &mut BlockGraph, &Connection) -> Result<R, ServerError>
        + Send
        + 'static,
    ) -> Result<R, ServerError> {
        self.with_database(move |store, database| {
            store.in_graph(organization, database, |graph| {
                action(store, graph, database)
            })
        })
        .await
    }

    /// Runs `job` with the database, alone, on tokio's blocking pool. A job runs to its end even
    /// when the call that started it is dropped, so a transaction is never cut short. Inside
    /// `batch`, it runs in the batch's transaction.
    pub(crate) async fn with_database<R: Send + 'static>(
        &self,
        job: impl FnOnce(&ServerStore, &Connection) -> Result<R, ServerError> + Send + 'static,
    ) -> Result<R, ServerError> {
        let store = self.clone();
        if let Ok(held) = BATCH.try_with(Arc::clone) {
            return in_batch(self, &held, move |database| store.run(database, job)).await;
        }
        let database = Arc::clone(&self.database).lock_owned().await;
        blocking(self.outside(), move || {
            outside_any_transaction(&store, &database);
            let done = store.run(&database, job);
            store.remove_freed_later(&database);
            done
        })
        .await
    }

    /// Runs `work`, every store job it makes, in one transaction: kept if it succeeds, and
    /// rolled back whole if it fails or is let go of before it ends (`Ending`), with every graph
    /// and policy cached since read again from the database. The database is held from start to
    /// end, so `work` makes nothing that waits on a job another task runs, and meanwhile nothing
    /// reads the cached graphs without it (`read_graph`), which may hold what is not kept.
    pub(crate) async fn batch<R, E: From<ServerError>>(
        &self,
        work: impl Future<Output = Result<R, E>>,
    ) -> Result<R, E> {
        let database = Arc::clone(&self.database).lock_owned().await;
        self.batching
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let held: Batch = Arc::new(Lent::new(database));
        let mut ending = Ending {
            store: self.clone(),
            held: Some(Arc::clone(&held)),
            begun: false,
        };
        // Begun from here as far as its end knows: a caller let go of while BEGIN runs still
        // rolls back what began (`Ending::end` takes a rollback with nothing open as nothing to
        // undo).
        ending.begun = true;
        let store = self.clone();
        let lent = Arc::clone(&held);
        blocking(self.outside(), move || {
            let database = lent.take()?;
            outside_any_transaction(&store, &database);
            let begun = database.execute_batch("BEGIN IMMEDIATE");
            lent.give(database);
            Ok(begun?)
        })
        .await
        .inspect_err(|_| ending.begun = false)
        .map_err(E::from)?;
        let result = BATCH.scope(Arc::clone(&held), work).await;
        let held = ending.held.take().expect("a batch ends once");
        let kept = result.is_ok();
        let store = self.clone();
        blocking(self.outside(), move || Ending::end(&store, &held, kept))
            .await
            .map_err(E::from)?;
        result
    }

    /// Lets go of every cached graph and policy, as after a rollback that undid what jobs
    /// changed in them.
    fn forget_cached(&self) {
        let graphs = std::mem::take(
            &mut *self
                .graphs
                .lock()
                .expect("the graph cache is never poisoned"),
        );
        for cached in graphs.into_values() {
            cached
                .write()
                .expect("a cached graph is never poisoned")
                .valid = false;
        }
        self.policies
            .lock()
            .expect("the policy cache is never poisoned")
            .clear();
    }

    fn in_graph<R>(
        &self,
        organization: Uuid,
        database: &Connection,
        action: impl FnOnce(&mut BlockGraph) -> Result<R, ServerError>,
    ) -> Result<R, ServerError> {
        #[cfg(test)]
        held::wait(organization);
        let cached = {
            let mut graphs = self
                .graphs
                .lock()
                .expect("the graph cache is never poisoned");
            match graphs.entry(organization) {
                Entry::Occupied(entry) => Arc::clone(entry.get()),
                Entry::Vacant(entry) => {
                    self.graph_loads
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let graph = load_graph(database, organization)?;
                    Arc::clone(entry.insert(Arc::new(std::sync::RwLock::new(Cached {
                        graph,
                        valid: true,
                    }))))
                }
            }
        };
        let mut held = cached.write().expect("a cached graph is never poisoned");
        let graph = &mut held.graph;
        let changes = (graph.changes(), total_changes(database)?);
        let outcome = action(graph);
        // A refusal that changed nothing leaves the cache as it was, so a stream of refused
        // calls costs no reloads; anything else may have left the graph and the database apart.
        let kept = match &outcome {
            Ok(_) => true,
            Err(ServerError::Refused(..)) => changes == (graph.changes(), total_changes(database)?),
            Err(_) => false,
        };
        if !kept {
            held.valid = false;
            let mut graphs = self
                .graphs
                .lock()
                .expect("the graph cache is never poisoned");
            if graphs
                .get(&organization)
                .is_some_and(|current| Arc::ptr_eq(current, &cached))
            {
                graphs.remove(&organization);
            }
        }
        outcome
    }

    /// Reads `organization`'s cached graph without the database lock, waiting only for a graph
    /// job of the same organization; `None` when it is not cached.
    pub(crate) fn read_graph<R>(
        &self,
        organization: Uuid,
        read: impl FnOnce(&BlockGraph) -> R,
    ) -> Option<R> {
        // A batch's graph changes are not kept until it commits: read through it instead, so
        // while any batch runs a download's check waits on the database lock.
        if self.batching.load(std::sync::atomic::Ordering::SeqCst) > 0 {
            return None;
        }
        let cached = self
            .graphs
            .lock()
            .expect("the graph cache is never poisoned")
            .get(&organization)
            .cloned()?;
        let held = cached.read().expect("a cached graph is never poisoned");
        held.valid.then(|| read(&held.graph))
    }

    /// Runs `read` with the read-only connection on tokio's blocking pool; inside `batch`, in
    /// the batch's transaction, so it reads what the batch wrote.
    pub(crate) async fn with_reader<R: Send + 'static>(
        &self,
        read: impl FnOnce(&ServerStore, &Connection) -> Result<R, ServerError> + Send + 'static,
    ) -> Result<R, ServerError> {
        let store = self.clone();
        if let Ok(held) = BATCH.try_with(Arc::clone) {
            return in_batch(self, &held, move |database| read(&store, database)).await;
        }
        blocking(self.outside(), move || {
            let reader = store.reader.lock().expect("the reader is never poisoned");
            read(&store, &reader)
        })
        .await
    }

    /// How many times an organization's graph was loaded from the database.
    #[cfg(test)]
    pub(crate) fn graph_loads(&self) -> u64 {
        self.graph_loads.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Runs `job`. When one that changed the counts in memory (`object_refs`) fails, what it did
    /// to the database is rolled back or half done, so the counts are read again.
    fn run<R>(
        &self,
        database: &Connection,
        job: impl FnOnce(&ServerStore, &Connection) -> Result<R, ServerError>,
    ) -> Result<R, ServerError> {
        let changes = self.object_refs().changes();
        let done = job(self, database);
        if done.is_err() && self.object_refs().changes() != changes {
            self.reload_object_refs(database);
        }
        done
    }

    fn reload_object_refs(&self, database: &Connection) {
        match load_object_refs(database) {
            Ok(refs) => *self.object_refs() = refs,
            Err(error) => tracing::error!(%error, "reading object counts again failed"),
        }
    }

    /// Frees `hashes` from the object store once what freed them is kept (`freed_later`).
    pub(crate) fn free_later(&self, hashes: Vec<be_lib_parts::Hash>) {
        self.freed_later
            .lock()
            .expect("the freed objects are never poisoned")
            .extend(hashes);
    }

    /// Deletes the objects `free_later` queued, outside any transaction, each only while the
    /// database still says nothing holds it: a job rolled back after queueing one keeps it.
    fn remove_freed_later(&self, database: &Connection) {
        if !database.is_autocommit() {
            return;
        }
        let queued = std::mem::take(
            &mut *self
                .freed_later
                .lock()
                .expect("the freed objects are never poisoned"),
        );
        if queued.is_empty() {
            return;
        }
        let unheld: Vec<be_lib_parts::Hash> = queued
            .into_iter()
            .filter(|hash| {
                database
                    .query_row(
                        // An upload of the same bytes since, not yet confirmed, keeps them.
                        "SELECT NOT EXISTS(SELECT 1 FROM object_refs WHERE hash = ?1)
                            AND NOT EXISTS(SELECT 1 FROM object_sizes WHERE hash = ?1)
                            AND NOT EXISTS(SELECT 1 FROM object_uploads WHERE hash = ?1)",
                        [hash.to_hex()],
                        |row| row.get::<_, bool>(0),
                    )
                    .unwrap_or(false)
            })
            .collect();
        self.objects().remove_freed(&unheld);
    }

    pub(crate) fn object_refs(&self) -> std::sync::MutexGuard<'_, ObjectRefs> {
        self.object_refs
            .lock()
            .expect("object refs are never poisoned")
    }

    pub fn objects(&self) -> &crate::objects::Objects {
        &self.objects
    }

    pub(crate) fn server_key(&self) -> &crate::organization::ServerKey {
        &self.server
    }

    pub fn server_account(&self) -> be_block_protocol::ServerAccount {
        self.server.described()
    }

    /// The database's name, made with it and anew by a restore (`backup::restore`).
    pub async fn database(&self) -> Result<Uuid, ServerError> {
        self.with_database(|_, database| {
            let instance: Vec<u8> =
                database.query_row("SELECT id FROM database_instance", [], |row| row.get(0))?;
            Uuid::from_slice(&instance).map_err(|_| ServerError::Corrupt)
        })
        .await
    }

    pub(crate) fn policy_cache(
        &self,
    ) -> &std::sync::Mutex<HashMap<Uuid, crate::organization::HeldPolicies>> {
        &self.policies
    }
}

fn is_member(
    connection: &Connection,
    account: Uuid,
    organization: Uuid,
) -> Result<bool, ServerError> {
    Ok(connection
        .query_row(
            "SELECT 1 FROM memberships WHERE organization_id = ?1 AND account_id = ?2",
            params![organization.to_string(), account.to_string()],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

fn require_administrator(identity: Identity) -> Result<(), ServerError> {
    match identity.is_administrator() {
        true => Ok(()),
        false => Err(ServerError::Refused(
            ErrorCode::PermissionDenied,
            "only an organization administrator can manage its members".into(),
        )),
    }
}

/// Removes `account` from `identity`'s organization: an agent (`agent`), by an administrator
/// or its maker, deleted with it; or a person, by an administrator. `signed` is the member record
/// signing them out, appended to the organization's log: needed for a person, and for an agent
/// the log names. `revocations` are the signed revocations of each of their grants a block's log
/// names, each needed. Answers what was revoked.
#[allow(clippy::too_many_arguments)]
fn remove_account(
    store: &ServerStore,
    graph: &mut BlockGraph,
    database: &Connection,
    identity: Identity,
    account: Uuid,
    signed: Option<Vec<u8>>,
    revocations: Vec<Vec<u8>>,
    agent: bool,
) -> Result<Removed, ServerError> {
    let organization = identity.organization;
    // Each grant a log names is revoked there by the remover's signed record.
    let pairs = member_grants(graph, account);
    let named = crate::access::named_pairs(database, organization, &pairs)?;
    let revoking = crate::access::revocations_for(&named, &revocations)?;
    if !identity.is_administrator() {
        if !agent {
            return Err(ServerError::Refused(
                ErrorCode::PermissionDenied,
                "only an administrator removes a person".into(),
            ));
        }
        require_agent_of(graph, database, identity.account, organization, account)?;
    }
    let role = crate::contacts::role_in(database, account, organization)?.ok_or_else(|| {
        ServerError::Refused(
            ErrorCode::MemberNotFound,
            "that account is not a member of this organization".into(),
        )
    })?;
    if is_agent(database, account)? != agent {
        return Err(ServerError::Refused(
            ErrorCode::InvalidRequest,
            match agent {
                true => "that member is a person: append-log signs them out",
                false => "that member is an agent: delete-agent removes it",
            }
            .into(),
        ));
    }
    if role == OrganizationRole::Administrator {
        refuse_last_administrator(database, organization)?;
    }
    let checked = crate::access::checked_organization_log(database, organization)?;
    // A person is always signed out, whether or not a record signed them in (one the server
    // added on its own); an agent, where the log names it.
    let named =
        checked.is_some_and(|checked| !agent || checked.member(account.into_bytes()).is_some());
    let transaction = be_lib_sqlite_schema::write_transaction(database)?;
    match (named, signed) {
        (true, Some(signed)) => crate::access::append_member(
            &transaction,
            organization,
            identity.account,
            account,
            false,
            agent,
            &signed,
        )?,
        (true, None) => {
            return Err(ServerError::Refused(
                ErrorCode::InvalidRequest,
                "a member the organization's log names is signed out by a member record".into(),
            ));
        }
        (false, Some(_)) => {
            return Err(ServerError::Refused(
                ErrorCode::InvalidRequest,
                "only a member the organization's log names is signed out".into(),
            ));
        }
        (false, None) => {}
    }
    let mut removed = match agent {
        true => delete_agent(store, graph, &transaction, organization, account)?,
        false => remove_from(store, graph, &transaction, organization, account)?,
    };
    for ((block, grantee), record) in &revoking {
        crate::access::append_grant(
            &transaction,
            organization,
            *block,
            identity.account,
            *grantee,
            Access::None,
            record,
        )?;
    }
    let forgotten = forget_orphaned_block_agents(store, graph, &transaction, organization)?;
    transaction.commit()?;
    if agent || !forgotten.agents.is_empty() {
        store.sessions_changed();
    }
    removed.trees.extend(forgotten.trees);
    Ok(removed)
}

fn refuse_last_administrator(
    connection: &Connection,
    organization: Uuid,
) -> Result<(), ServerError> {
    let administrators: i64 = connection.query_row(
        "SELECT COUNT(*) FROM memberships WHERE organization_id = ?1 AND role = 'administrator'",
        [organization.to_string()],
        |row| row.get(0),
    )?;
    match administrators > 1 {
        true => Ok(()),
        false => Err(ServerError::Refused(
            ErrorCode::LastAdministrator,
            "an organization keeps at least one administrator".into(),
        )),
    }
}

/// What removing an account from an organization changed: the blocks its grants, or others'
/// grants beside its own, were revoked from, and the tops of the trees it could view, each of
/// which changed (`changed`) with everything below it, which their followers are told advanced
/// (with those of the blocks' agents forgotten with it).
pub struct Removed {
    pub revoked: Vec<crate::contacts::Granted>,
    pub trees: Vec<Uuid>,
}

/// The blocks' agents `forget_orphaned_block_agents` deleted, and the tops of the trees they
/// could view, which changed (`Removed::trees`).
#[derive(Default)]
pub struct Forgotten {
    pub agents: Vec<Uuid>,
    pub trees: Vec<Uuid>,
}

fn remove_from(
    store: &ServerStore,
    graph: &mut BlockGraph,
    connection: &Connection,
    organization: Uuid,
    account: Uuid,
) -> Result<Removed, ServerError> {
    let role = crate::contacts::role_in(connection, account, organization)?;
    let mut revoked = Vec::new();
    let mut kinds = std::collections::BTreeSet::new();
    let entries = graph.entry_points(account);
    for block in entries.iter().copied() {
        kinds.extend(crate::keys::open_kinds_viewed(
            connection,
            graph,
            organization,
            account,
            block,
        )?);
    }
    // Everything it could view changes, so that whoever reads one of them hears that who may
    // view it changed: a block it authored, or viewed below one it held a grant on, or an open
    // kind, holds no grant of its own to revoke. Read before its grants go.
    let settings = crate::organization::settings_of(organization);
    let (viewed, trees) = graph.subtrees(
        entries
            .iter()
            .copied()
            .chain(kinds.iter().copied())
            .chain([settings]),
    );
    for block in entries {
        let Some(node) = graph.get(block) else {
            continue;
        };
        let held = node.grants.contains_key(&account);
        let shared = node.grants.keys().any(|other| *other != account);
        let before = graph.audience(block);
        if held {
            crate::blocks::write_grant(
                store,
                graph,
                connection,
                organization,
                block,
                account,
                Access::None,
            )?;
        }
        if held || shared {
            crate::keys::lost_view(connection, organization, block, account)?;
            revoked.push(crate::contacts::Granted {
                organization,
                block,
                before,
            });
        }
    }
    connection.execute(
        "DELETE FROM memberships WHERE organization_id = ?1 AND account_id = ?2",
        params![organization.to_string(), account.to_string()],
    )?;
    crate::contacts::revoke_invitations_of(connection, account, organization)?;
    crate::notifications::forget_member(connection, organization, account)?;
    connection.execute(
        "DELETE FROM wrapped_keys WHERE organization_id = ?1 AND wrapped_by = ?2",
        params![
            organization.to_string(),
            crate::keys::encode_wrapped_by(be_block_protocol::WrappedBy::Account(account))
        ],
    )?;
    if role == Some(OrganizationRole::Administrator) {
        crate::keys::rotate_escrow_later(connection, organization, account)?;
    }
    if graph.contains(settings) {
        crate::keys::lost_view(connection, organization, settings, account)?;
    }
    crate::keys::lost_open_kinds(connection, graph, organization, account, kinds)?;
    if !viewed.is_empty() {
        crate::changes::touch(connection, graph, organization, &viewed)?;
    }
    Ok(Removed { revoked, trees })
}

/// Refuses unless `agent` is one `caller` made in `organization` and, for a block's agent, the
/// caller still manages its block.
fn require_agent_of(
    graph: &BlockGraph,
    connection: &Connection,
    caller: Uuid,
    organization: Uuid,
    agent: Uuid,
) -> Result<(), ServerError> {
    let found: Option<Option<String>> = connection
        .query_row(
            "SELECT bound_to FROM agents WHERE account_id = ?1 AND organization_id = ?2 AND created_by = ?3",
            params![agent.to_string(), organization.to_string(), caller.to_string()],
            |row| row.get(0),
        )
        .optional()?;
    let Some(bound) = found else {
        return Err(ServerError::Refused(
            ErrorCode::MemberNotFound,
            "that account is not an agent of this organization".into(),
        ));
    };
    match bound.as_deref().map(parse_uuid).transpose()? {
        Some(block) if !manages(graph, connection, caller, organization, block)? => {
            Err(ServerError::Refused(
                ErrorCode::PermissionDenied,
                format!("block {block} is not managed by this account"),
            ))
        }
        _ => Ok(()),
    }
}

/// Whether `account`, as a member of `organization`, manages `block`.
fn manages(
    graph: &BlockGraph,
    connection: &Connection,
    account: Uuid,
    organization: Uuid,
    block: Uuid,
) -> Result<bool, ServerError> {
    Ok(
        crate::contacts::role_in(connection, account, organization)?.is_some_and(|role| {
            crate::blocks::visibility(Identity {
                account,
                organization,
                role,
                bound: None,
            })
            .can_manage(graph, block)
        }),
    )
}

/// The block `account` is bound to, when it is a block's agent, in whichever organization: an
/// agent bound to a block of another organization reaches no block of this one.
pub(crate) fn bound_block(
    connection: &Connection,
    account: Uuid,
) -> Result<Option<Uuid>, ServerError> {
    let bound: Option<String> = connection
        .prepare_cached(
            "SELECT bound_to FROM agents WHERE account_id = ?1 AND bound_to IS NOT NULL",
        )?
        .query_row([account.to_string()], |row| row.get(0))
        .optional()?;
    bound.as_deref().map(parse_uuid).transpose()
}

pub(crate) fn is_agent(connection: &Connection, account: Uuid) -> Result<bool, ServerError> {
    Ok(connection
        .query_row(
            "SELECT 1 FROM agents WHERE account_id = ?1",
            [account.to_string()],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Deletes an agent's account, with what it was granted and what was sealed to it.
fn delete_agent(
    store: &ServerStore,
    graph: &mut BlockGraph,
    connection: &Connection,
    organization: Uuid,
    agent: Uuid,
) -> Result<Removed, ServerError> {
    let removed = remove_from(store, graph, connection, organization, agent)?;
    connection.execute("DELETE FROM accounts WHERE id = ?1", [agent.to_string()])?;
    connection.execute(
        "DELETE FROM wrapped_keys WHERE wrapped_by = ?1",
        [crate::keys::encode_wrapped_by(
            be_block_protocol::WrappedBy::Account(agent),
        )],
    )?;
    Ok(removed)
}

/// Deletes the blocks' agents of `organization` whose block was collected, who lost their grant
/// on it, or whose creator no longer manages it, after a change that may have done any of
/// these (a grant, a move, a role, a member or contact removed, a collection); answers them. The
/// caller tells `ServerStore::sessions_changed` once its transaction commits, which closes their
/// connections.
/// Whether moving `moved` put some block's agent's block in the trash, whose connections
/// then close (`Connection::signed_in`).
pub(crate) fn trashes_block_agents(
    graph: &BlockGraph,
    connection: &Connection,
    organization: Uuid,
    moved: Uuid,
) -> Result<bool, ServerError> {
    let mut statement = connection.prepare_cached(
        "SELECT bound_to FROM agents WHERE organization_id = ?1 AND bound_to IS NOT NULL",
    )?;
    let rows = statement.query_map([organization.to_string()], |row| row.get::<_, String>(0))?;
    for row in rows {
        let block = parse_uuid(&row?)?;
        let under = block == moved || graph.ancestors(block).any(|above| above == moved);
        if under && !graph.is_live(block) {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn forget_orphaned_block_agents(
    store: &ServerStore,
    graph: &mut BlockGraph,
    connection: &Connection,
    organization: Uuid,
) -> Result<Forgotten, ServerError> {
    let bound: Vec<(Uuid, Uuid, Uuid)> = {
        let mut statement = connection.prepare(
            "SELECT account_id, bound_to, created_by FROM agents
             WHERE organization_id = ?1 AND bound_to IS NOT NULL",
        )?;
        let rows = statement.query_map([organization.to_string()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        let mut bound = Vec::new();
        for row in rows {
            let (agent, block, creator) = row?;
            bound.push((
                parse_uuid(&agent)?,
                parse_uuid(&block)?,
                parse_uuid(&creator)?,
            ));
        }
        bound
    };
    let mut forgotten = Forgotten::default();
    for (agent, block, creator) in bound {
        let granted = graph
            .get(block)
            .and_then(|node| node.grants.get(&agent))
            .is_some_and(|access| *access > Access::None);
        // An agent reaches no further than its creator: one whose creator no longer manages
        // its block would keep the creator an editor there. In the trash it waits for Restore.
        let orphaned =
            graph.is_live(block) && !manages(graph, connection, creator, organization, block)?;
        if !granted || orphaned {
            let removed = delete_agent(store, graph, connection, organization, agent)?;
            forgotten.agents.push(agent);
            forgotten.trees.extend(removed.trees);
        }
    }
    Ok(forgotten)
}

fn not_a_member() -> ServerError {
    ServerError::Refused(
        ErrorCode::PermissionDenied,
        "that account is not a member of this organization".into(),
    )
}

fn recovery_key(connection: &Connection, account: Uuid) -> Result<Option<[u8; 32]>, ServerError> {
    connection
        .query_row(
            "SELECT public FROM recovery_keys WHERE account_id = ?1",
            [account.to_string()],
            |row| row.get::<_, Vec<u8>>(0),
        )
        .optional()?
        .map(|public| public_key(&public))
        .transpose()
}

fn public_key(bytes: &[u8]) -> Result<[u8; 32], ServerError> {
    bytes.try_into().map_err(|_| ServerError::Corrupt)
}

pub(crate) fn recovery_key_of(
    connection: &Connection,
    account: Uuid,
) -> Result<Option<[u8; 32]>, ServerError> {
    recovery_key(connection, account)
}

/// Whether `account` is a member of `organization`: a guest, which holds only grants made
/// through share links, is not one (`holds_membership`).
pub(crate) fn is_member_of(
    connection: &Connection,
    account: Uuid,
    organization: Uuid,
) -> Result<bool, ServerError> {
    Ok(crate::contacts::role_in(connection, account, organization)?
        .is_some_and(|role| role != OrganizationRole::Guest))
}

/// Whether `account` has a row in `organization`, a guest's included.
pub(crate) fn holds_membership(
    connection: &Connection,
    account: Uuid,
    organization: Uuid,
) -> Result<bool, ServerError> {
    is_member(connection, account, organization)
}

/// Rows any statement on `connection` changed, counting those a rollback undid.
fn total_changes(connection: &Connection) -> Result<i64, ServerError> {
    Ok(connection
        .prepare_cached("SELECT total_changes()")?
        .query_row([], |row| row.get(0))?)
}

pub(crate) fn load_graph(
    connection: &Connection,
    organization: Uuid,
) -> Result<BlockGraph, ServerError> {
    let mut graph = BlockGraph::new();
    let mut nodes = Vec::new();
    {
        let mut statement = connection.prepare(
            "SELECT id, content_type, author, parent_kind, parent_id, head, metadata, version, key_id,
                owner_only, changed, unplaced
             FROM blocks WHERE organization_id = ?1",
        )?;
        let rows = statement.query_map([organization.to_string()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, Vec<u8>>(6)?,
                row.get::<_, i64>(7)?,
                row.get::<_, String>(8)?,
                row.get::<_, bool>(9)?,
                row.get::<_, i64>(10)?,
                row.get::<_, Option<String>>(11)?,
            ))
        })?;
        for row in rows {
            nodes.push(row?);
        }
    }
    for (
        id,
        content_type,
        author,
        parent_kind,
        parent_id,
        head,
        metadata,
        version,
        key,
        owner_only,
        changed,
        _,
    ) in &nodes
    {
        let mut node = BlockNode::new(
            parse_uuid(content_type)?,
            parse_uuid(author)?,
            BlockParent::Detached,
        );
        node.head = head
            .as_deref()
            .map(crate::blocks::parse_commit)
            .transpose()?;
        node.metadata.clone_from(metadata);
        node.version = u64::try_from(*version).map_err(|_| ServerError::Corrupt)?;
        node.changed = u64::try_from(*changed).map_err(|_| ServerError::Corrupt)?;
        node.key = match key.is_empty() {
            true => None,
            false => Some(parse_uuid(key)?),
        };
        node.owner_only = *owner_only;
        let _ = (parent_kind, parent_id);
        graph.insert(parse_uuid(id)?, node)?;
    }
    for (id, _, _, parent_kind, parent_id, _, _, _, _, _, _, unplaced) in &nodes {
        let parent = decode_parent(*parent_kind, parent_id.clone())?;
        let id = parse_uuid(id)?;
        graph.set_parent(id, parent)?;
        graph.set_unplaced(id, crate::blocks::decode_unplaced(unplaced.as_deref())?)?;
    }
    {
        let mut statement = connection.prepare(
            "SELECT block_id, reference_id FROM block_edges WHERE organization_id = ?1
                 ORDER BY block_id, position, rowid",
        )?;
        let rows = statement.query_map([organization.to_string()], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut edges: BTreeMap<Uuid, Vec<Uuid>> = BTreeMap::new();
        for row in rows {
            let (block, reference) = row?;
            edges
                .entry(parse_uuid(&block)?)
                .or_default()
                .push(parse_uuid(&reference)?);
        }
        for (block, references) in edges {
            graph.set_references(block, &references)?;
        }
    }
    {
        let mut statement = connection.prepare(
            "SELECT block_id, account_id, access FROM block_access WHERE organization_id = ?1",
        )?;
        let rows = statement.query_map([organization.to_string()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        for row in rows {
            let (block, account, access) = row?;
            graph.grant(
                parse_uuid(&block)?,
                parse_uuid(&account)?,
                decode_access(&access)?,
            )?;
        }
    }
    usage::load_sizes(connection, &mut graph, organization)?;
    Ok(graph)
}

/// The blocks `account` holds a grant on: what removing it revokes.
fn member_grants(graph: &BlockGraph, account: Uuid) -> Vec<(Uuid, Uuid)> {
    graph
        .entry_points(account)
        .into_iter()
        .filter(|block| {
            graph
                .get(*block)
                .is_some_and(|node| node.grants.contains_key(&account))
        })
        .map(|block| (block, account))
        .collect()
}

#[cfg(test)]
mod tests;
