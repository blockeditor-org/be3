use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::{Arc, Mutex},
};

use be_block_commit::CommitId;
use be_block_content::Misread;
use be_block_graph::BlockParent;
use be_block_protocol::{
    BlockSummary, ErrorCode, EscrowKey, Journal, JournalBase, JournalEntry, KeyRow, KeySet,
    Listing, Organization, OrganizationKind, OrganizationRole, WrappedBy, WrappedKey,
};
use be_block_store::StoreError;
use be_lib_parts::Hash;
use be_wasm_schema::{Decode, Encode, ErrorKind, Unknown, Via, Wire, Writer};
use uuid::Uuid;

use crate::peer::former::FormerAccount;

mod announcements;
pub(crate) mod batch;
mod kept_logs;
mod kept_ops;
mod kept_rows;
mod sqlite;

use announcements::Waiting;
pub(crate) use announcements::{Announcing, Made};

type Backend = sqlite::SqliteRefs;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Scope {
    pub server: String,
    pub account: Uuid,
    pub organization: Uuid,
}

impl Scope {
    /// Who this scope's vault is among the owners of the device's unnamed objects
    /// (`be_block_store::Noted::owner`).
    pub(crate) fn owner(&self) -> Hash {
        Hash::of_parts(&[
            self.account.as_bytes(),
            self.organization.as_bytes(),
            self.server.as_bytes(),
        ])
    }
}

/// How far this device knows every change to a tree (`Peer::listed_through`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct ListedThrough {
    /// The organization's change sequence.
    pub sequence: u64,
    /// When that was so, in milliseconds by this device's clock: the server remembers what left
    /// a tree only so long.
    pub at: i64,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) enum Table {
    Session,
    Head,
    Remote,
    Listing,
    Key,
    Wrap,
    Contacts,
    Outbox,
    Unsent,
    Workspaces,
    JournalBase,
    JournalEntry,
    Signers,
    Announcement,
    Summary,
    Held,
    LetGo,
    ContactNames,
    /// The objects a local account's block holds, one row each (`Refs::grow`).
    Objects,
    OpenEdits,
    SetAside,
    Dropped,
    /// How far this device last checked each scope's access log (`KeptLog`).
    Logs,
    /// The keys minted with a block this device made that no server took (`Refs::unmade`).
    Unmade,
    /// The head of each block's signed log this device last verified (`KeptLogHead`).
    LogHead,
    /// The entries of signed logs this device read and verified, by block and place.
    LogEntry,
    /// The entries this device appended that the server refused, by block and id, until let go
    /// (`Refs::not_appended`).
    NotAppended,
    /// The newest name card each contact signed that this device showed (`Refs::name_card`).
    NameCards,
    /// How many of each block's log redactions this device caught up with
    /// (`Refs::log_redactions`).
    LogRedactions,
    /// The first fork of each block's signed log this device found (`Refs::log_fork`).
    LogForks,
    /// Each commit sealed again (`Refs::replace_publishes`), by its block and its old id, with the
    /// id of the one in its place.
    Replaced,
    /// The blocks each listing holds, one row each keyed by the listing and the block, so a
    /// change to a listing writes what it changed (`Refs::put_listing`). `Listing` keeps each
    /// listing's own row, which says it is known and as of what sequence.
    ListingEntry,
    /// What each kept access log holds at each of its places (`KeptLog`, `kept_logs`), by block
    /// and place: an append writes only the places it adds.
    LogPlace,
    /// The objects this device's part writers sealed that nothing named yet, by hash, each
    /// with the block whose key sealed it and the scope whose writer did
    /// (`be_block_store::Ledger`, `Vault::collect`): one ledger for every scope, kept under
    /// `RefsDb::DEVICE`.
    Unnamed,
    /// The lowering this device last appended to each log that no log it checked held yet
    /// (`KeyBook::appended`), by the log, so a restart still withholds a log served short of it.
    Awaited,
    /// The logs this device is sending a lowering to, written before the write leaves, or sent
    /// one to whose answer never came (`KeyBook::sending`), by the log, until the answer or a
    /// read of it settles it, so a restart, after a crash too, still reads it before sealing
    /// under its scope. Each holds the ops that carried a lowering to it with no answer yet,
    /// to send again once a read shows one missing (`Peer::answered`).
    Unsure,
    /// What this device keeps of each picture of a block this account may not edit that it
    /// drew for itself (`Refs::keep_local_thumbnail`), by block: the content it shows, its size
    /// and when it was last shown. Never synced.
    LocalThumbnail,
    /// Those pictures, sealed, by block: never loaded with the rest of a scope's rows, but read
    /// one at a time as each is shown (`SqliteRefs::get`).
    LocalThumbnailPicture,
    /// Each block's kept local edits (`OpenEdits::edits`), one row each keyed by the block and
    /// the edit's sequence, so keeping an edit writes it alone; `OpenEdits` keeps the rest.
    OpenEdit,
    /// The sequence through which this device keeps every summary of a tree, by its entry point
    /// (`Refs::listed_through`).
    ListedThrough,
    /// Those of the objects a local account's block holds that it holds for good
    /// (`Refs::hold_for_good`), whatever it is written with: none of its commits says which.
    ForGood,
    /// The commits of a local account's block that its history lists though no commit it has names
    /// them: the server it came from let go of those between (`Refs::keep_older`).
    Older,
}

impl Table {
    pub const ALL: [Self; 42] = [
        Self::Session,
        Self::Head,
        Self::Remote,
        Self::Listing,
        Self::Key,
        Self::Wrap,
        Self::Contacts,
        Self::Outbox,
        Self::Unsent,
        Self::Workspaces,
        Self::JournalBase,
        Self::JournalEntry,
        Self::Signers,
        Self::Announcement,
        Self::Summary,
        Self::Held,
        Self::LetGo,
        Self::ContactNames,
        Self::Objects,
        Self::OpenEdits,
        Self::SetAside,
        Self::Dropped,
        Self::Logs,
        Self::Unmade,
        Self::LogHead,
        Self::LogEntry,
        Self::NotAppended,
        Self::NameCards,
        Self::LogRedactions,
        Self::LogForks,
        Self::Replaced,
        Self::ListingEntry,
        Self::LogPlace,
        Self::Unnamed,
        Self::Awaited,
        Self::Unsure,
        Self::LocalThumbnail,
        Self::LocalThumbnailPicture,
        Self::OpenEdit,
        Self::ListedThrough,
        Self::ForGood,
        Self::Older,
    ];

    pub fn code(self) -> u8 {
        match self {
            Self::Session => 1,
            Self::Head => 2,
            Self::Remote => 3,
            Self::Listing => 4,
            Self::Key => 5,
            Self::Wrap => 6,
            Self::Contacts => 7,
            Self::Outbox => 8,
            Self::Unsent => 9,
            Self::Workspaces => 10,
            Self::JournalBase => 11,
            Self::JournalEntry => 12,
            Self::Signers => 13,
            Self::Announcement => 14,
            Self::Summary => 15,
            Self::Held => 16,
            Self::LetGo => 17,
            Self::ContactNames => 18,
            Self::Objects => 19,
            Self::OpenEdits => 20,
            Self::SetAside => 21,
            Self::Dropped => 22,
            Self::Logs => 23,
            Self::Unmade => 24,
            Self::LogHead => 25,
            Self::LogEntry => 26,
            Self::NotAppended => 27,
            Self::NameCards => 28,
            Self::LogRedactions => 29,
            Self::LogForks => 30,
            Self::Replaced => 31,
            Self::ListingEntry => 32,
            Self::LogPlace => 33,
            Self::Unnamed => 34,
            Self::Awaited => 35,
            Self::Unsure => 36,
            Self::LocalThumbnail => 37,
            Self::LocalThumbnailPicture => 38,
            Self::OpenEdit => 39,
            Self::ListedThrough => 40,
            Self::ForGood => 41,
            Self::Older => 42,
        }
    }

    /// Whether its rows may wait for the next commit (`SqliteRefs`): losing the last of them as the
    /// device stops loses nothing the server has, and no number, name or nonce made since is
    /// used again for something else. Every other table's are written at once, and those that
    /// wait with them.
    pub fn waits(self) -> bool {
        matches!(
            self,
            Self::OpenEdits
                | Self::OpenEdit
                | Self::JournalBase
                | Self::JournalEntry
                | Self::Summary
                | Self::ListedThrough
                | Self::Listing
                | Self::ListingEntry
                | Self::ContactNames
                | Self::Announcement
                | Self::LocalThumbnail
                | Self::LocalThumbnailPicture
        )
    }

    /// What a row of it that does not read costs, in a scope with a server (`served`) or without.
    fn unread(self, served: bool) -> Unreads {
        match self {
            // Checked, drawn or listed again.
            Self::Logs
            | Self::LogPlace
            | Self::LocalThumbnail
            | Self::LocalThumbnailPicture
            | Self::LetGo
            | Self::ContactNames
            | Self::NameCards
            // Of no scope, or read before there is one (`RefsDb::unnamed`, `RefsDb::workspaces`).
            | Self::Unnamed
            | Self::Workspaces => Unreads::HadAgain,
            Self::LogRedactions => Unreads::FromNone,
            Self::Announcement => Unreads::Notice,
            Self::Summary | Self::Listing | Self::ListingEntry | Self::ListedThrough if served => {
                Unreads::ListedAgain
            }
            // Worked out from the summaries.
            Self::Listing | Self::ListingEntry | Self::ListedThrough => Unreads::HadAgain,
            Self::Key | Self::Wrap | Self::LogEntry if served => Unreads::HadAgain,
            Self::Key | Self::Wrap => Unreads::Key,
            Self::Head | Self::Remote | Self::Held if served => Unreads::HadUnlessOwn,
            Self::Head
            | Self::Remote
            | Self::Held
            | Self::LogEntry
            | Self::Summary
            | Self::Unsent
            | Self::Unmade
            | Self::NotAppended
            | Self::LogHead
            | Self::LogForks
            | Self::Awaited
            | Self::Unsure
            | Self::Replaced => Unreads::Block,
            Self::Session
            | Self::Contacts
            | Self::Signers
            | Self::Outbox
            | Self::Dropped
            | Self::Objects
            | Self::ForGood
            | Self::Older => Unreads::Scope,
            Self::JournalBase | Self::JournalEntry | Self::OpenEdits | Self::OpenEdit => {
                Unreads::Edits
            }
            Self::SetAside => Unreads::SetAside,
        }
    }

    /// Whether every later build is to read it: all but the edits no commit holds yet, and what is
    /// had again (projects/be3/guides/frozen_formats.md).
    const fn is_frozen(self) -> bool {
        !self.holds_edits()
            && !matches!(
                self,
                Self::Listing
                    | Self::ListingEntry
                    | Self::ListedThrough
                    | Self::Logs
                    | Self::LogPlace
                    | Self::LocalThumbnail
                    | Self::LocalThumbnailPicture
                    | Self::ContactNames
                    | Self::NameCards
                    | Self::Announcement
            )
    }

    /// Whether its values start with the number of the form they are in (`EDITS_FORM`).
    const fn holds_edits(self) -> bool {
        matches!(
            self,
            Self::JournalBase
                | Self::JournalEntry
                | Self::OpenEdits
                | Self::OpenEdit
                | Self::SetAside
        )
    }

    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|table| table.code() == code)
    }
}

/// What a row that does not read costs (`Table::unread`, `State::load`): never more than what it
/// holds and nothing else does. Whatever it costs, one a newer build kept stays, for that build:
/// what is had again in its place is held in memory alone.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Unreads {
    /// Nothing: it goes, and is had again.
    HadAgain,
    /// Nothing: it counts from none again, so that every redaction is asked for. Gone, it would say
    /// that the log was never read, and what was redacted of it would stay.
    FromNone,
    /// As `HadAgain`, but it takes all of these tables along, as a server says only what changed
    /// since the others.
    ListedAgain,
    /// Nothing, unless its block has something of this device's own: then as `Block`.
    HadUnlessOwn,
    /// What it was to tell others: it stays until the person is told that it was not sent
    /// (`Refs::let_unsent_notices_go`).
    Notice,
    /// The edits of its block that no commit holds yet. The block does not open until the person
    /// discards them (`Refs::goes`), or a build that reads them runs
    /// (`EDITS_FORM`).
    Edits,
    /// Nothing: it stays, for a build that reads it. The person was told as it was set aside.
    SetAside,
    /// Its block does not open (`Unread::blocks`), and it stays.
    Block,
    /// What a key of an account with no server opens does not open, and it stays.
    Key,
    /// Nothing in the scope can be judged without it, so the scope does not open.
    Scope,
}

/// The rows of a scope that do not read and stay as they are.
#[derive(Default)]
struct Unread {
    /// Each with whether nothing else has what it holds.
    rows: HashMap<Table, HashMap<Vec<u8>, bool>>,
    /// The blocks that do not open for what is unread of them, with why.
    blocks: HashMap<Uuid, Misread>,
    /// The damaged rows of the edits that no commit holds yet, by block, which does not open either.
    edits: HashMap<Uuid, Vec<Row>>,
    /// Why a key does not read, if one does not.
    keys: Option<Misread>,
    /// The blocks with edits set aside that do not read.
    set_aside: HashSet<Uuid>,
    /// How many announcements are damaged.
    notices: usize,
    /// A newer build kept a listing, or a summary of a block a server has. What it listed stays
    /// whole, as of the sequence it was listed at, or that build would never be told of what changed
    /// since: this one keeps no listing, and drops no summary.
    listed_by_newer: bool,
    /// Where the blocks whose summary does not read lie, as far as it was worked out
    /// (`Refs::unsummarized`).
    places: HashMap<Uuid, BlockParent>,
}

impl Unread {
    fn keep(&mut self, row: &Row, alone: bool) {
        let kept = self.rows.entry(row.table).or_default();
        kept.insert(row.key.clone(), alone);
    }

    fn close(&mut self, block: Uuid, row: &Row, why: Misread) {
        self.keep(row, true);
        let held = self.blocks.entry(block).or_insert(why);
        *held = why.max(*held);
    }

    /// Whether the row `row` is of stays as it is, and if so whether nothing else has what it
    /// holds.
    fn stays(&self, row: &Row) -> Option<bool> {
        if self.listed_by_newer {
            match row.table {
                Table::Listing | Table::ListingEntry | Table::ListedThrough => return Some(false),
                Table::Summary if row.value.is_none() => return Some(false),
                _ => {}
            }
        }
        self.rows.get(&row.table)?.get(&row.key).copied()
    }

    /// Takes those of `rows` out that go over one that stays. Fails, as that row does not read, where
    /// one was to take what nothing else has: what that held may have moved there.
    fn spare(&self, rows: &mut Vec<Row>) -> Result<(), StoreError> {
        let mut untaken = None;
        rows.retain(|row| {
            let stays = self.stays(row);
            if stays == Some(true) && row.value.is_some() {
                let why = row.block().ok().and_then(|block| self.why(block));
                untaken = Some(why.unwrap_or(Misread::Damaged));
            }
            stays.is_none()
        });
        untaken.map_or(Ok(()), |why| Err(misread(why)))
    }

    /// The damaged edits of `block` are gone.
    fn edits_gone(&mut self, block: Uuid) {
        for row in self.edits.remove(&block).unwrap_or_default() {
            if let Some(kept) = self.rows.get_mut(&row.table) {
                kept.remove(&row.key);
            }
        }
    }

    fn why(&self, block: Uuid) -> Option<Misread> {
        let edits = self.edits.contains_key(&block);
        (self.blocks.get(&block).copied()).max(edits.then_some(Misread::Damaged))
    }

    /// The blocks that do not open.
    fn closed(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.blocks.keys().chain(self.edits.keys()).copied()
    }
}

/// The error of what does not read for `why`: `why_unread` the other way.
fn misread(why: Misread) -> StoreError {
    match why {
        Misread::Newer => StoreError::Newer,
        Misread::Damaged => StoreError::Corrupt,
    }
}

fn why_unread(error: &StoreError) -> Misread {
    match error.is_newer() {
        true => Misread::Newer,
        false => Misread::Damaged,
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Row {
    pub table: Table,
    pub key: Vec<u8>,
    pub value: Option<Vec<u8>>,
}

impl Row {
    /// What it is keyed by (`row_key`). Refuses a key this build would not write, such as one with
    /// a field added since: rows that key tells apart would read as one, and what this build
    /// writes or drops by its own key would miss them.
    fn key<K: Encode + for<'any> Decode<'any>>(&self) -> Result<K, StoreError> {
        let key = match K::WIRE {
            Wire::Message => be_wasm_schema::decode_raw(Wire::Message, &self.key)?,
            _ => be_wasm_schema::decode(&self.key)?,
        };
        match row_key(&key) == self.key {
            true => Ok(key),
            false => Err(be_wasm_schema::Error::new(ErrorKind::NotCanonical).into()),
        }
    }

    /// The block it is of, for a table keyed by one, or by one and a place.
    fn block(&self) -> Result<Uuid, StoreError> {
        match self.table {
            Table::NotAppended
            | Table::LogEntry
            | Table::OpenEdit
            | Table::JournalEntry
            | Table::SetAside => Ok(self.key::<PlaceKey>()?.block),
            Table::Replaced => Ok(self.key::<ReplacedKey>()?.block),
            _ => self.key(),
        }
    }

    /// That it is there no more.
    fn goes(&self) -> Self {
        Self {
            table: self.table,
            key: self.key.clone(),
            value: None,
        }
    }
}

#[derive(Clone)]
pub struct RefsDb {
    backend: Arc<Backend>,
    /// What this device's part writers sealed unnamed, for every scope's vault over each store
    /// (`unnamed`) by its identity, while any vault or pin holds it: read from the ledger again
    /// after, which then notes all it did.
    unnamed: Arc<Mutex<HashMap<Vec<u8>, be_block_store::WeakUnnamed>>>,
}

impl Default for RefsDb {
    fn default() -> Self {
        Self::memory()
    }
}

impl RefsDb {
    pub fn memory() -> Self {
        Self {
            backend: Arc::new(Backend::in_memory().expect("an in-memory database always opens")),
            unnamed: Arc::default(),
        }
    }

    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self, StoreError> {
        Ok(Self {
            backend: Arc::new(Backend::open(path)?),
            unnamed: Arc::default(),
        })
    }

    /// Where the rows of no one scope are kept: `Table::Unnamed`.
    const DEVICE: Scope = Scope {
        server: String::new(),
        account: Uuid::nil(),
        organization: Uuid::nil(),
    };

    /// What the part writers of every scope's vault over `store` (its
    /// `ObjectStore::identity`) sealed that nothing named yet: the vaults share the store, so
    /// they share this too, each as its scope (`Scope::owner`), and a collection of one scope's
    /// never removes an object another's reached (projects/be3/guides/blocks/client.md, "Unnamed parts").
    /// A store with no identity shares nothing, keeps nothing across restarts and is never
    /// collected (`Vault::collect`).
    pub(crate) fn unnamed(
        &self,
        store: Option<Vec<u8>>,
    ) -> Result<be_block_store::Unnamed, StoreError> {
        let Some(store) = store else {
            return Ok(be_block_store::Unnamed::default());
        };
        let mut unnamed = self.unnamed.lock().unwrap();
        if let Some(held) = unnamed
            .get(&store)
            .and_then(be_block_store::WeakUnnamed::upgrade)
        {
            return Ok(held);
        }
        unnamed.retain(|_, held| held.upgrade().is_some());
        let ledger = Arc::new(DeviceLedger {
            backend: Arc::clone(&self.backend),
            store: store.clone(),
        });
        let made = be_block_store::Unnamed::with_ledger(ledger)?;
        unnamed.insert(store, made.downgrade());
        Ok(made)
    }

    /// How many bytes of rows this database has written since it opened, for tests that
    /// bound what a change costs on disk.
    #[cfg(test)]
    pub(crate) fn written(&self) -> u64 {
        self.backend.written()
    }

    /// Makes every write of `table`'s rows fail while `refused`, for tests of a refs write
    /// that fails.
    #[cfg(test)]
    pub(crate) fn refuse(&self, table: Table, refused: bool) {
        self.backend.refuse(table, refused);
    }

    fn account_scope(server: &str, account: Uuid) -> Scope {
        Scope {
            server: server.to_owned(),
            account,
            organization: Uuid::nil(),
        }
    }

    pub fn workspaces(&self, server: &str, account: Uuid) -> Result<Vec<Organization>, StoreError> {
        let rows = self.backend.load(&Self::account_scope(server, account))?;
        rows.into_iter()
            .find(|row| row.table == Table::Workspaces)
            .and_then(|row| row.value)
            .map_or(Ok(Vec::new()), |value| {
                decode::<kept_rows::KeptWorkspaces>(&value).map(|kept| kept.organizations)
            })
    }

    /// Forgets all this device keeps of `organization` for `account` on `server`, what it never
    /// sent among it: for rows that no longer read (`State::load`).
    pub fn forget(
        &self,
        server: &str,
        account: Uuid,
        organization: Uuid,
    ) -> Result<(), StoreError> {
        self.backend.forget(&Scope {
            server: server.to_owned(),
            account,
            organization,
        })
    }

    /// Whether `scope` keeps a thumbnail of `block` for this device alone, as the database
    /// holds it (`Refs::keep_local_thumbnail`): for tests that a forgotten one left no row.
    pub fn holds_local_thumbnail(&self, scope: &Scope, block: Uuid) -> Result<bool, StoreError> {
        Ok(self
            .backend
            .get(scope, Table::LocalThumbnailPicture, &row_key(&block))?
            .is_some())
    }

    /// Keeps `workspaces` as the organizations of `account`, but not over what a newer build kept.
    pub fn set_workspaces(
        &self,
        server: &str,
        account: Uuid,
        workspaces: &[Organization],
    ) -> Result<(), StoreError> {
        if (self.workspaces(server, account)).is_err_and(|error| error.is_newer()) {
            return Ok(());
        }
        self.backend.write(
            &Self::account_scope(server, account),
            vec![row!(
                Table::Workspaces,
                &(),
                &kept_rows::KeptWorkspaces {
                    organizations: workspaces.to_vec(),
                },
            )],
        )
    }

    pub fn knows(
        &self,
        server: &str,
        account: Uuid,
        organization: Uuid,
    ) -> Result<bool, StoreError> {
        let scope = Scope {
            server: server.to_owned(),
            account,
            organization,
        };
        let rows = self.backend.load(&scope)?;
        let known = rows.iter().any(|row| row.table == Table::Session);
        if !known {
            // What it keeps of one is read as it connects, which would fail each time.
            State::load(rows, &scope)?;
        }
        Ok(known)
    }

    pub(crate) fn scope(&self, scope: Scope) -> Result<Refs, StoreError> {
        let rows = self.backend.load(&scope)?;
        let (state, gone, unread) = State::load(rows, &scope)?;
        if !gone.is_empty() {
            self.backend.write(&scope, gone)?;
        }
        Ok(Refs {
            backend: Arc::clone(&self.backend),
            scope,
            unread: Mutex::new(unread),
            state: Mutex::new(state),
            writing_journal: Mutex::new(()),
        })
    }
}

/// The device's ledger of one store's unnamed objects (`RefsDb::unnamed`).
struct DeviceLedger {
    backend: Arc<Backend>,
    store: Vec<u8>,
}

impl DeviceLedger {
    fn key(&self, object: &Hash) -> UnnamedKey {
        UnnamedKey {
            object: *object,
            store: self.store.clone(),
        }
    }
}

impl be_block_store::Ledger for DeviceLedger {
    /// A damaged row goes, with a line in the log, and one a newer build wrote stays for it: the
    /// object either notes is not collected here, which costs its room alone, where failing would
    /// keep every scope from opening.
    fn noted(&self) -> Result<Vec<(Hash, be_block_store::Noted)>, StoreError> {
        let mut found = Vec::new();
        let mut gone = Vec::new();
        for row in self.backend.load(&RefsDb::DEVICE)? {
            if row.table != Table::Unnamed {
                continue;
            }
            let key: Result<UnnamedKey, StoreError> = row.key();
            if matches!(&key, Ok(key) if key.store != self.store) {
                continue;
            }
            let noted = decode(row.value.as_deref().unwrap_or_default());
            match key.and_then(|key| Ok((key.object, noted?))) {
                Ok(noted) => found.push(noted),
                Err(error) if error.is_newer() => {}
                Err(error) => {
                    eprintln!("be-block-client: a kept Unnamed row is damaged, and goes: {error}");
                    gone.push(row.goes());
                }
            }
        }
        if !gone.is_empty() {
            self.backend.write(&RefsDb::DEVICE, gone)?;
        }
        Ok(found)
    }

    fn note(
        &self,
        object: Hash,
        noted: be_block_store::Noted,
    ) -> Result<Option<be_block_store::Noted>, StoreError> {
        let row = row!(Table::Unnamed, &self.key(&object), &noted);
        let held = self.backend.insert_new(&RefsDb::DEVICE, &row)?;
        match held.map(|held| decode(&held)).transpose() {
            // A newer build's note, which stays: this vault counts the object as its own.
            Err(error) if error.is_newer() => Ok(Some(noted)),
            held => held,
        }
    }

    fn forget(&self, objects: &[Hash]) -> Result<(), StoreError> {
        let rows: Vec<Row> = objects
            .iter()
            .map(|object| gone_row(Table::Unnamed, &self.key(object)))
            .collect();
        self.backend.write(&RefsDb::DEVICE, rows)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, grows)]
pub(crate) struct Session {
    #[schema(with = kept_rows::KeptRole)]
    pub role: OrganizationRole,
    #[schema(with = kept_rows::KeptOrganizationKind)]
    pub kind: OrganizationKind,
    pub escrows: Vec<EscrowKey>,
    pub pinned: crate::contacts::Pinned,
    #[schema(with = Option<kept_rows::KeptServer>)]
    pub server: Option<be_block_protocol::ServerAccount>,
    /// The server's clock less this device's, as last measured (`Peer::server_now`), for
    /// stamping commits offline after a restart.
    pub server_offset: Option<i64>,
    /// The server's database (`ServerInfo::database`).
    pub database: Option<Uuid>,
    #[schema(unknown)]
    pub rest: Unknown,
}

#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub struct Pending {
    pub block: Uuid,
    pub commit: CommitId,
    pub expected: Option<CommitId>,
    pub parents: Vec<CommitId>,
    /// Every object the commit holds besides itself, and below every block it references:
    /// sending it, `Peer::send_pending` turns both into changes from the expected head's.
    pub chunks: Vec<Hash>,
    pub time: i64,
    pub pinned: bool,
    /// Whether it is told whole to the server (`Write::whole`).
    pub whole: bool,
    pub references: Vec<Uuid>,
    pub metadata: Vec<u8>,
    #[schema(with = kept_ops::OfBuild)]
    pub journals: InJournals,
}

/// What a waiting publish says of its block's journal: all of it goes as one, as `journaled` is
/// true only of the journal the rest is of.
#[derive(Clone, Debug, Default, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct InJournals {
    /// For a seal of the block's live session, the journal base it trims the server's journal
    /// to if it wins the head, its state sealed, and the build that sealed it
    /// (`Write::seals_journal`).
    pub seal: Option<be_block_protocol::JournalSeal>,
    /// Whether every edit in it is in the server's journal too, or in a commit it goes on or
    /// brings in (`Write::journaled`): refused, it is taken back rather than set aside.
    pub journaled: bool,
    /// What this device's journal held of the server's order as it moved on while this waited
    /// (`Refs::keep_numbered`), sealed: what a merge with another head replays of the entries both
    /// count (`Peer::shared_journal`).
    pub numbered: Vec<Journal>,
}

/// An operation that lowers someone's access, sent with no answer yet (`Refs::set_unsure`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub struct SentLowering {
    /// The signed records it appends to the logs they name (`Op::log_records`), by which any build
    /// tells whether it landed.
    pub records: Vec<Vec<u8>>,
    /// The operation, to send again if it did not. None once another build kept it, which wrote
    /// the server's operations another way.
    #[schema(with = kept_ops::OfBuild)]
    pub op: Option<be_block_protocol::Op>,
}

impl SentLowering {
    pub fn of(op: &be_block_protocol::Op) -> Self {
        Self {
            records: op.log_records().into_iter().cloned().collect(),
            op: Some(op.clone()),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, grows, gains_critical)]
pub struct Creation {
    pub block: Uuid,
    pub content_type: Uuid,
    pub parent: BlockParent,
    pub metadata: Vec<u8>,
    pub references: Vec<Uuid>,
    pub key: Uuid,
    #[schema(with = kept_ops::KeptKeys)]
    pub keys: KeySet,
    pub owner_only: bool,
    /// The root of the block's access log, made with it (`be_block_keys::Entry::root`).
    pub root: Vec<u8>,
    /// The log's next entry: the parent record placing the block at `parent`.
    pub placement: Vec<u8>,
    /// Whether its keys are wrapped under the scope a kept summary named, made offline where
    /// the signed parent records could not be read: checked before it is sent
    /// (`Peer::send_creation`).
    pub unchecked: bool,
}

impl Creation {
    /// The write that makes the block: `Op::CreateBlock`, and its keys stored beside it.
    pub fn ops(&self) -> Vec<be_block_protocol::Op> {
        vec![
            be_block_protocol::Op::CreateBlock {
                block: self.block,
                content_type: self.content_type,
                parent: self.parent,
                metadata: self.metadata.clone(),
                references: self.references.clone(),
                key: self.key,
                owner_only: self.owner_only,
                root: self.root.clone(),
                placement: self.placement.clone(),
            },
            be_block_protocol::Op::PutKeys(be_block_protocol::PutKeys::Rows(self.keys.clone())),
        ]
    }
}

#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, grows, gains_critical)]
pub struct Moving {
    pub block: Uuid,
    pub parent: BlockParent,
    /// Where it was, so sending it can carry its databases' prefixes along (`follow_prefixes`).
    pub from: Option<BlockParent>,
    pub unplaced: Option<be_block_graph::Unplaced>,
}

#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub struct Defining {
    pub block: Uuid,
    pub metadata: Vec<u8>,
    pub references: Vec<Uuid>,
    /// The local account it was carried from, which has it as new until the server takes it.
    #[schema(critical)]
    pub from: Option<DefinedIn>,
}

/// What a local account says was defined of a block, as of a version of it (`Peer::brings`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub struct DefinedIn {
    pub account: Uuid,
    pub organization: Uuid,
    pub version: u64,
}

/// Objects held for a block (`Peer::hold`) made offline, uploaded and held once the drain sends
/// it.
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub struct Holding {
    pub block: Uuid,
    pub objects: Vec<Hash>,
    /// Held for good (`Hold::Lasting`), or until a commit that uses them publishes.
    pub lasting: bool,
}

/// An entry for a block's signed log made here that is never sent, as the server refused it or
/// the key to seal it with stayed out of reach (`peer::WITHHELD_DRAINS`), kept until let go
/// (`Peer::refused_entries`), so what the app shows of it outlives the editor and the device
/// starting again.
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub struct RefusedEntry {
    pub id: Uuid,
    /// Sealed under the block's key, or as it would be sealed when that key never came
    /// (`Unsealed`).
    pub payload: Vec<u8>,
    /// Why it was not sent.
    pub why: String,
    /// When it was refused.
    pub since: i64,
}

/// The entries of a block's log that were refused and are kept until let go (`RefusedEntry`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NotAppended {
    pub count: usize,
    /// Why the first was refused.
    pub why: String,
    /// When the last was refused.
    pub since: i64,
}

/// An entry for a block's signed log made here, kept until the server takes it
/// (`Peer::append`): sent in order with the block's other entries, behind its creation.
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub struct Appending {
    pub block: Uuid,
    pub id: Uuid,
    /// Sealed under the block's key.
    pub payload: Vec<u8>,
    pub signature: Vec<u8>,
    /// What the server pushes to the block's members once it takes the entry
    /// (`be_block_content::Along::announcement`), its text sealed.
    pub(crate) announces: Option<announcements::Made>,
    /// The entry of the block's log it takes back, redacted once the server takes it
    /// (`be_block_content::Along::redacts`).
    pub(crate) redacts: Option<u64>,
}

/// An entry for a block's signed log made here while this device held no key to seal it with
/// and could not reach the server for one (`Peer::append` offline, before the block's keys came):
/// kept as the app wrote it, signed, and sealed into an `Appending` in its place right before
/// the drain sends it (`Peer::send_appends`), which never sends it unsealed. Kept edits are
/// plain on this device already (`KeptEdit::Frame`).
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub struct Unsealed {
    pub block: Uuid,
    pub id: Uuid,
    pub said: crate::Said,
    pub signature: Vec<u8>,
    /// What the server pushes once it takes the entry, its text sealed with the entry.
    #[schema(with = Option<kept_ops::KeptAnnouncement>)]
    pub(crate) announcement: Option<be_block_content::Announcement>,
    pub(crate) redacts: Option<u64>,
}

/// What waits to be sent, kept as a `Waits`.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Create(Creation),
    Publish(Pending),
    Move(Moving),
    Define(Defining),
    Hold(Holding),
    Append(Appending),
    Unsealed(Unsealed),
    /// One this build can not read, as a newer one wrote it or it is damaged: it stays as it is,
    /// and all that was made of its block since waits behind it.
    Unread(kept_ops::Waits),
}

impl Creation {
    /// The data keys that came with the block from another account of this device
    /// (`KeyBook::keep_data`), beside the one made with it.
    pub fn kept(&self) -> Vec<Uuid> {
        self.data_keys().filter(|key| *key != self.key).collect()
    }

    fn data_keys(&self) -> impl Iterator<Item = Uuid> + '_ {
        let data = |row: &&KeyRow| row.kind == be_block_protocol::KeyKind::Data;
        self.keys.keys.iter().filter(data).map(|row| row.id)
    }
}

impl Op {
    pub fn block(&self) -> Uuid {
        match self {
            Self::Create(creation) => creation.block,
            Self::Publish(pending) => pending.block,
            Self::Move(moving) => moving.block,
            Self::Define(defining) => defining.block,
            Self::Hold(holding) => holding.block,
            Self::Append(appending) => appending.block,
            Self::Unsealed(unsealed) => unsealed.block,
            Self::Unread(waits) => waits.block,
        }
    }

    /// Whether it makes its block, which the server then does not have.
    pub fn creates(&self) -> bool {
        match self {
            Self::Create(_) => true,
            Self::Unread(waits) => waits.creates,
            _ => false,
        }
    }

    /// Why this build can not read it, where it can not.
    pub fn misread(&self) -> Option<Misread> {
        match self {
            Self::Unread(waits) => waits.misread(),
            _ => None,
        }
    }
}

/// Why what this device made of a block was set aside among the unsent, short of this account
/// losing access to it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, grows)]
pub enum Aside {
    /// The server refused it, with the code it gave (a block it would not make, over a quota
    /// or too large).
    Refused(#[schema(with = kept_ops::KeptCode)] ErrorCode),
    /// It was sealed offline under a key epoch its block's access log shows outdated, which
    /// someone who lost access may hold, and could not be sealed again under a new epoch
    /// (`Peer::reseal`: this account may no longer write the block, or no epoch could be made),
    /// so this device never sent it (projects/be3/guides/blocks/keys.md, "Epochs name their heads").
    KeyOutdated,
    /// It was sealed offline under a key epoch that may be outdated, and a log it is judged by
    /// stayed withheld or unreadable through `peer::WITHHELD_DRAINS` drains (short of a
    /// lowering this device sent, or unsure of one), so it could be neither sent nor sealed
    /// again: restored once the server serves the log, it is sealed again then.
    Withheld,
    /// It was made offline under a scope the server's tree named, which the signed parent
    /// records do not place its parent under, so its keys were never sent wrapped there
    /// (projects/be3/guides/blocks/keys.md, "Parent records").
    Misplaced,
    /// The server's head counts entries it counts too, which this device cannot tell apart to
    /// merge them: it no longer has them, or another build wrote them in formats this one does
    /// not read. Merged all the same, they would count twice. Or it goes on a blank written over a
    /// head that does not open (`Peer::reset`), which another device wrote over first.
    Uncombined,
}

/// Why what this device made of a block is listed as unsent (`Peer::unsent`), short of this account
/// losing access to it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unsendable {
    SetAside(Aside),
    /// Only entries of its log were not sent (`Peer::refused_entries`), which its app shows and
    /// sends again.
    Entries,
    /// Some of it is damaged on this device, so neither that nor what was made of the block since can
    /// be sent, until the person discards it. The block is shown as it is here until then
    /// (`Refs::stuck`), or does not open where edits no commit holds yet are damaged
    /// (`Refs::edits_damaged`). What else is unsent of it, set aside before, is listed after.
    Damaged,
}

/// What goes of a block as what is listed as not sent of it is discarded (`Refs::goes`).
#[derive(Clone, Debug, Default)]
pub(crate) struct Goes {
    pub block: Uuid,
    /// The server never had it, and all of it goes.
    pub whole: bool,
    /// What waits of it, by its places in the outbox.
    waits: Vec<u64>,
    /// What was set aside of it.
    pub aside: bool,
    /// The entries of its log that were refused.
    pub entries: bool,
    /// Its edits no commit holds yet, damaged or not, and until when none are kept after.
    edits: Option<Until>,
}

#[derive(Clone, Copy, Debug)]
enum Until {
    /// A join says that this account may edit the block (`State::dropped`).
    MayEdit,
    /// No open replica holds what was discarded (`State::letting_go`).
    LetGo,
}

/// A block no server took.
pub(crate) struct Unmade {
    pub block: Uuid,
    /// The root its log was made to start at.
    pub root: Option<[u8; 32]>,
    /// The keys made with it.
    pub minted: Vec<Uuid>,
    /// Those another account's block was carried with (`Creation::kept`): let go of whole, as the
    /// block they are of may come from the server with them.
    pub kept: Vec<Uuid>,
}

#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub(crate) struct Unsent {
    pub head: Option<CommitId>,
    pub since: i64,
    #[schema(with = Vec<kept_ops::Waits>)]
    pub ops: Vec<Op>,
    /// Why it was set aside (`Aside`), or none when this account lost access to it.
    #[schema(with = Option<kept_ops::KeptAside>)]
    pub refused: Option<Aside>,
}

impl Pending {
    /// The objects its publish names.
    pub fn objects(&self) -> Vec<Hash> {
        let mut objects = vec![self.commit.hash()];
        objects.extend(&self.chunks);
        objects.extend(self.journals.seal.iter().flat_map(|seal| &seal.base.parts));
        objects
    }

    /// Whether it goes on or brings in one of `commits`.
    fn goes_on(&self, commits: &HashSet<CommitId>) -> bool {
        self.expected
            .iter()
            .chain(&self.parents)
            .any(|commit| commits.contains(commit))
    }

    /// The commits it brings in, besides the one it goes on.
    fn brings_in(&self) -> impl Iterator<Item = CommitId> + '_ {
        let expected = self.expected;
        self.parents
            .iter()
            .copied()
            .filter(move |parent| Some(*parent) != expected)
    }
}

impl Unsent {
    /// Its commits.
    fn commits(&self) -> HashSet<CommitId> {
        self.ops
            .iter()
            .filter_map(|op| match op {
                Op::Publish(pending) => Some(pending.commit),
                _ => None,
            })
            .collect()
    }

    /// Whether the creation of `block` is in it, so the server does not have the block.
    fn holds_creation_of(&self, block: Uuid) -> bool {
        self.ops
            .iter()
            .any(|op| op.creates() && op.block() == block)
    }
}

/// What this device made of a block that could not be sent, set aside or refused entries of its
/// log. Only `Peer::discard_unsent` and `Peer::expire_unsent` delete anything here.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnsentBlock {
    pub block: Uuid,
    pub head: Option<CommitId>,
    pub commits: Vec<CommitId>,
    /// When the last of it was set aside or refused.
    pub since: i64,
    /// What this account may do with the block, as last heard: only what it may edit is offered
    /// to be sent again, and what it may not read is let go of where losing access deletes it
    /// (`Peer::expire_unsent`). None while no summary this device keeps says it, which is no
    /// access lost.
    pub access: Option<be_block_graph::Access>,
    /// Why it was not sent, when it was refused, outdated or damaged rather than this account
    /// losing access (`Unsent::refused`): what lost access does to it does not apply.
    pub refused: Option<Unsendable>,
    /// How many local edits a replica of it made that this device keeps and that never became
    /// a commit (`OpenEdits`): discarding drops them too.
    pub kept_edits: usize,
    /// How many entries of its log were refused and are kept until let go
    /// (`Peer::refused_entries`): discarding lets them go too.
    pub entries: usize,
    /// Its name as this device has it.
    pub name: Option<String>,
    /// The topmost block it was made in that was set aside before the server had it: the server
    /// takes neither without the other, so both are restored or discarded together.
    pub made_in: Option<Uuid>,
    /// The block it belongs to, when it is one its parent holds by its metadata (its settings,
    /// search index, thumbnail or an edit kind: `be_block_graph::held_by_metadata`), which a
    /// person knows only as that block.
    pub belongs_to: Option<Uuid>,
}

impl UnsentBlock {
    /// Whether it may be sent again, as this account may edit the block.
    pub fn may_be_sent(&self) -> bool {
        self.access.is_some_and(be_block_graph::Access::can_edit)
    }

    /// Whether this account lost the access it needs: to edit the block, or once the server
    /// refused what was made of it, which losing the right to edit does nothing to, to read it.
    /// Access that came back is not lost, nor is access not known; and what is damaged goes only as
    /// the person says, whatever the access.
    pub fn lost(&self) -> bool {
        self.access.is_some_and(|access| match self.refused {
            None => !access.can_edit(),
            // Set aside as lost with the rest of the block once the drain hears of it.
            Some(Unsendable::Damaged) => false,
            Some(_) => !access.can_view(),
        })
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PendingCounts {
    /// What waits in the outbox to be sent, leaving out what a held log keeps (`held`).
    pub operations: usize,
    /// Entries of held logs (`Peer::log_held`): kept in the outbox, never sent, so nothing
    /// waits on them to be in step.
    pub held: usize,
    pub unsent: usize,
    /// Moves on whenever what `Peer::unsent` lists may have changed, not only how many blocks it
    /// lists: more of a block set aside, or its kept edits changing, keep the count.
    pub unsent_revision: u64,
}

/// What a catch-up of a root's search index listed of a block (`Peer::changed_page`): its root,
/// its type and the head it was listed at.
#[derive(Clone, Copy, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub struct ListedBlock {
    pub root: Uuid,
    pub content_type: Uuid,
    pub head: Option<CommitId>,
}

/// A signing key this device knows an account by (projects/be3/guides/blocks/keys.md, "Signing what a person writes"): verified when a
/// contact's card or key change named it, otherwise pinned the first time the server did.
#[derive(Clone, Copy, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub struct KnownSigner {
    pub key: [u8; 32],
    pub verified: bool,
    /// For a verified key a newer verified one replaced: when this device learned of that
    /// newer key, by the server's clock as it estimated it (`Peer::server_now`); none when it
    /// could not tell. A record this key signed that the server took later than this is not
    /// the account's (`Peer::verify_authored`).
    pub replaced: Option<i64>,
    /// Replaced by a key this device could not follow to: the contact's chain of key changes
    /// broke (`contacts::contacts`), so even the newest verified key is no longer current
    /// (`supersede_signers`), until a link verifies one again.
    pub superseded: bool,
}

/// The operations waiting to be sent, in the order they were made, and which of them are each
/// block's: what a block has waiting is read in proportion to its own operations, not the
/// whole outbox, so laying the outbox over a listing of thousands of blocks while thousands of
/// operations wait costs in proportion to the listing.
#[derive(Default)]
struct Outbox {
    ops: BTreeMap<u64, Op>,
    by_block: HashMap<Uuid, BTreeSet<u64>>,
    /// Those of a block that publish a merge (`Pending::brings_in`).
    merges: HashMap<Uuid, BTreeSet<u64>>,
    /// Those of a block that are damaged, so that no build reads them (`Op::Unread`), or whose
    /// commit was found to be as it was to be sent (`Refs::found_damaged`).
    damaged: HashMap<Uuid, BTreeSet<u64>>,
    /// The operations read so far, for tests that bound the work a read costs: those read by
    /// block (`of`) and every one a whole-outbox read (`values`, `iter`) passes.
    #[cfg(test)]
    visited: std::cell::Cell<u64>,
}

impl Outbox {
    fn insert(&mut self, sequence: u64, op: Op) {
        let block = op.block();
        let merges = matches!(&op, Op::Publish(pending) if pending.brings_in().next().is_some());
        let damaged = op.misread() == Some(Misread::Damaged);
        if let Some(old) = self.ops.insert(sequence, op) {
            self.unindex(sequence, old.block());
        }
        self.by_block.entry(block).or_default().insert(sequence);
        if merges {
            self.merges.entry(block).or_default().insert(sequence);
        }
        if damaged {
            self.damaged.entry(block).or_default().insert(sequence);
        }
    }

    fn remove(&mut self, sequence: &u64) -> Option<Op> {
        let op = self.ops.remove(sequence)?;
        self.unindex(*sequence, op.block());
        Some(op)
    }

    fn unindex(&mut self, sequence: u64, block: Uuid) {
        for index in [&mut self.by_block, &mut self.merges, &mut self.damaged] {
            if let Some(held) = index.get_mut(&block) {
                held.remove(&sequence);
                if held.is_empty() {
                    index.remove(&block);
                }
            }
        }
    }

    fn get(&self, sequence: &u64) -> Option<&Op> {
        self.ops.get(sequence)
    }

    fn contains_key(&self, sequence: &u64) -> bool {
        self.ops.contains_key(sequence)
    }

    fn len(&self) -> usize {
        self.ops.len()
    }

    fn values(&self) -> impl Iterator<Item = &Op> {
        self.iter().map(|(_, op)| op)
    }

    fn iter(&self) -> impl Iterator<Item = (&u64, &Op)> {
        self.ops.iter().inspect(|_| self.visit())
    }

    fn visit(&self) {
        #[cfg(test)]
        self.visited.set(self.visited.get() + 1);
    }

    /// `block`'s waiting operations, in order.
    fn of(&self, block: Uuid) -> impl Iterator<Item = (&u64, &Op)> {
        self.by_block
            .get(&block)
            .into_iter()
            .flatten()
            .filter_map(|sequence| self.ops.get_key_value(sequence))
            .inspect(|_| self.visit())
    }

    /// `block`'s waiting merges, in order.
    fn merges_of(&self, block: Uuid) -> impl Iterator<Item = &Pending> {
        self.merges
            .get(&block)
            .into_iter()
            .flatten()
            .filter_map(|sequence| match self.ops.get(sequence) {
                Some(Op::Publish(pending)) => Some(pending),
                _ => None,
            })
            .inspect(|_| self.visit())
    }

    fn holds(&self, block: Uuid) -> bool {
        self.by_block.contains_key(&block)
    }
}

#[derive(Default)]
struct State {
    session: Option<Session>,
    /// Each commit sealed again, by its old id, with its block and the one in its place
    /// (`Table::Replaced`).
    replaced: HashMap<CommitId, (Uuid, CommitId)>,
    heads: HashMap<Uuid, CommitId>,
    remotes: HashMap<Uuid, CommitId>,
    /// The newest head of each block whose content this device has read whole.
    held: HashMap<Uuid, CommitId>,
    /// Each block's newest summary: what every listing that holds the block shows of it.
    summaries: HashMap<Uuid, BlockSummary>,
    /// The blocks of each listing this device read, in the order of their ids as the server
    /// answers them.
    listings: HashMap<Listing, BTreeSet<Uuid>>,
    /// The organization's sequence when the server answered each `Children` and `Deleted`
    /// listing: a summary that changed after it is of a block made or moved since (`placed_in`).
    listed_at: HashMap<Listing, u64>,
    /// The blocks each parent holds, as their summaries place them.
    placed: HashMap<BlockParent, HashSet<Uuid>>,
    /// The blocks whose summary was kept or dropped since `take_touched` last took them.
    touched: HashSet<Uuid>,
    /// By entry point, the sequence through which every summary of its tree is kept
    /// (`Table::ListedThrough`).
    listed_through: HashMap<Uuid, ListedThrough>,
    keys: HashMap<Uuid, KeyRow>,
    wraps: HashMap<(Uuid, WrappedBy), (u64, WrappedKey)>,
    contacts: kept_rows::KeptContacts,
    /// Every contact's name as the server last listed it, so a push opened with no connection
    /// names its sender (`Peer::contact_name`).
    contact_names: Vec<(Uuid, String)>,
    /// Each contact's kept name card, with the signing key that opened it.
    name_cards: HashMap<Uuid, ([u8; 32], be_block_keys::NameCard)>,
    signers: HashMap<Uuid, Vec<KnownSigner>>,
    outbox: Outbox,
    unsent: BTreeMap<Uuid, Unsent>,
    /// Bumped whenever what `Peer::unsent` lists may have changed: a block set aside, more of
    /// one set aside, restored or discarded, or the kept edits of one set aside changing
    /// (`PendingCounts::unsent_revision`).
    unsent_revision: u64,
    journals: HashMap<Uuid, Journaled>,
    /// What edits made here announce, by block and key, until sent and for a while after.
    announcements: HashMap<Uuid, BTreeMap<String, Waiting>>,
    /// Blocks the search indexer let go after their commit could not be read, with what a
    /// catch-up listed of them: read again when the next catch-up starts, across restarts.
    let_go: HashMap<Uuid, Option<ListedBlock>>,
    /// The thumbnails this device keeps for itself (`keep_local_thumbnail`), with the count of
    /// shows the newest was shown at, which says which went longest unshown.
    local_thumbnails: HashMap<Uuid, LocalThumbnail>,
    local_thumbnails_shown: u64,
    /// What they may hold in place of `LOCAL_THUMBNAIL_BYTES`, for tests.
    local_thumbnails_limit: Option<u64>,
    /// The distinct objects each of a local account's blocks holds, which its `size` counts
    /// (`grow`).
    objects: HashMap<Uuid, HashSet<Hash>>,
    /// Those it holds for good (`hold_for_good`).
    for_good: HashMap<Uuid, HashSet<Hash>>,
    /// The commits its history lists beside what its head reaches (`keep_older`).
    older: HashMap<Uuid, HashSet<CommitId>>,
    open_edits: HashMap<Uuid, OpenEdits>,
    set_aside: HashMap<Uuid, BTreeMap<u64, SetAside>>,
    /// Blocks whose local edits were discarded with their unsent edits (`discard`):
    /// none are kept or sealed for them until a join says this account may edit them again
    /// (`may_edit_again`). Forgetting a block keeps its mark: its replica may still be open,
    /// and a block forgotten comes back marked.
    dropped: HashSet<Uuid>,
    /// Blocks whose open replica may still hold what was discarded of them: none of
    /// their edits are kept or sealed until it is gone (`replica_gone`).
    letting_go: HashSet<Uuid>,
    /// How often what waited of a block was discarded since this device started, so that what was
    /// begun before the last is dropped with it (`Peer::seal`).
    discards: HashMap<Uuid, u64>,
    /// The blocks this device made that wait with something damaged, and that the server was
    /// asked for since this device started and does not have (`Peer::drain_unread`).
    absent: HashSet<Uuid>,
    /// The seals taken out of the outbox as the server refused them for good
    /// (`withdraw_numbered`), and why: what goes on one is refused too.
    withdrawn: HashMap<CommitId, Aside>,
    /// The commits taken out of the outbox as the server's head was another (`withdraw`). Unlike
    /// those refused for good (`withdrawn`), what goes on one or brings it in may still be taken,
    /// and the server has it then (`settle`).
    rejected: HashSet<CommitId>,
    logs: HashMap<Uuid, KeptLog>,
    log_heads: HashMap<Uuid, KeptLogHead>,
    /// The entries of each block's signed log this device read, by place, payloads sealed.
    log_entries: HashMap<Uuid, BTreeMap<u64, be_block_protocol::LogEntry>>,
    /// The keys minted with each block this device made that no server took (`Refs::unmade`).
    unmade: HashMap<Uuid, Vec<Uuid>>,
    /// The entries this device appended that the server refused, by block, in the order they
    /// were refused (`Refs::not_appended`).
    not_appended: HashMap<Uuid, BTreeMap<u64, RefusedEntry>>,
    /// How many of each block's log redactions this device caught up with.
    log_redactions: HashMap<Uuid, u64>,
    /// The first fork of each block's signed log this device found.
    log_forks: HashMap<Uuid, LogFork>,
    /// The lowerings this device appended to each log that no log it checked holds yet.
    awaited: HashMap<Uuid, BTreeSet<[u8; 32]>>,
    /// The logs this device appended a lowering to whose answer never came, until a read of
    /// each answers.
    unsure: HashMap<Uuid, Vec<SentLowering>>,
    /// The places of kept logs as loaded, until `load` joins them to their logs.
    log_places: HashMap<Uuid, BTreeMap<u64, kept_logs::KeptPlace>>,
    next: u64,
}

/// How far this device last checked a scope's access log, kept across restarts: a log the
/// server serves later must reach `head` or counts as withheld, and when no log can be read an
/// epoch is current only if it names one of `current`, every entry from the last that lowered
/// anyone's access (at `lowering_place`) through the head (/// `KeyBook::outdated`).
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, grows)]
pub struct KeptLog {
    pub head: [u8; 32],
    pub place: u64,
    pub lowering_place: u64,
    pub current: Vec<[u8; 32]>,
    /// Each account's level at `head`, as the log named it: what a contact's seal is judged by
    /// while no log can be read (`KeyBook::sender_may`).
    pub levels: Vec<([u8; 16], be_block_keys::Level)>,
    /// Wraps of the block's keys sealed by an account the log never names, taken because that
    /// account held Edit or above on a block the signed parent records place the block under
    /// when the wrap arrived (`KeyBook::vouch`): the key, its sender and the digest of what was
    /// sealed. Each wrap alone: any other, from that sender or another, is judged afresh.
    pub vouched: Vec<([u8; 16], [u8; 16], [u8; 32])>,
    /// The whole log as checked to `head`, so a later read checks only the entries after it
    /// (`be_block_keys::Checked::resume`). None for a proof path, which is checked whole, and
    /// for a block made here and not yet read back.
    pub checked: Option<be_block_keys::Checked>,
    /// The whole log's entries as served to `head`, with `checked`, so a read after a restart
    /// names its last and is sent only those after it (`Peer::served_access`). Empty for a
    /// proof path.
    pub steps: Vec<be_block_keys::Step>,
}

/// The head of a block's signed log this device last verified: a log the server serves later
/// must extend it (`be_block_keys::merkle::consistent`), or the server cut or forked it. A local
/// account, whose log has no server, keeps its tree's right edge to append to (`frontier`).
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub struct KeptLogHead {
    pub size: u64,
    pub root: [u8; 32],
    pub frontier: Option<be_block_keys::merkle::Frontier>,
}

/// A fork of a block's signed log this device found (projects/be3/guides/blocks/keys.md, "Forks"): the head
/// it kept, a head the other side kept that the server could not show lies on the same log,
/// where that head came from, and when, by the server's clock as this device estimates it.
/// Kept across restarts, the first one found: one place answers whether a block's log forked,
/// whether another device's head showed it (`Peer::compare_log_head`) or the server served
/// this device a head that does not extend its own (`ClientError::LogForked`). A verdict only
/// the server could cause holds the block's log (`LogFork::holds`, `Peer::log_held`).
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub struct LogFork {
    pub block: Uuid,
    pub ours: KeptLogHead,
    pub theirs: KeptLogHead,
    /// The root the server proved its log held at the size of `theirs`, when it could: the
    /// evidence, since it differs from `theirs.root`.
    pub prefix: Option<[u8; 32]>,
    /// The server's consistency proof that `ours` extends `prefix`, kept with it so the
    /// evidence (both heads, the prefix and the proof) can be checked by anyone later.
    pub proof: Vec<[u8; 32]>,
    pub from: HeadFrom,
    pub kind: ForkKind,
    pub found: Option<i64>,
    /// Whether only the server could have caused it, so it holds the block's log
    /// (`Peer::log_held`): a proof that does not check, or a head the server served this device
    /// or this account signed. A fork against a head another account signed holds nothing,
    /// since that account could sign a head that never was: kept all the same, and one that
    /// holds takes its place (`Refs::found_fork`).
    pub holds: bool,
}

/// What a kept verdict on a block's signed log says (`LogFork`).
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen)]
pub enum ForkKind {
    /// The server showed two devices, or this one at two times, logs that are not one log.
    Forked,
    /// The server answered a proof that does not check (`ClientError::Tampered`): it proved it
    /// misbehaves, though not what it hides.
    Misbehaved,
    /// A kind a later build kept, which this one does not know.
    #[schema(unknown)]
    Later(be_wasm_schema::UnknownVariant),
}

/// Where the head a fork's other side kept came from.
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen)]
pub enum HeadFrom {
    /// A device of `account` told it in the block's live session, signed with the account's
    /// key (`SignedLogHead`).
    Session { account: Uuid, signature: Vec<u8> },
    /// A commit of the block made by `author` named it, signed with the author's key
    /// (`Commit::log_through`).
    Commit { author: Uuid, signature: Vec<u8> },
    /// Another device of this account shared it in the account's block, signed
    /// (`Peer::trade_account_heads`).
    Account { signature: Vec<u8> },
    /// The server served it to this device, though it does not extend the head this device
    /// kept (`ClientError::LogForked`): the server's own word against itself.
    Server,
    /// A kind a later build kept, which this one does not know.
    #[schema(unknown)]
    Later(be_wasm_schema::UnknownVariant),
}

/// A block's journal on this device, sealed as on the server: what this device's replica
/// sequenced as its owner since the base, kept until a commit holds it.
#[derive(Clone, Debug, be_wasm_schema::Schema)]
#[schema(unfrozen)]
struct JournalHead {
    tag: Hash,
    /// The run of the order the base is in, as the server last said (`Journal::run`): the
    /// device's own entries go on from it.
    run: be_block_commit::Run,
    base: JournalBase,
    /// This device numbered the entry the base stands at, offline: the server's of that number
    /// is another one.
    base_here: bool,
    /// The name of the order this device numbers entries in while offline, which a seal of them
    /// says (`SealedThrough::run`): another once the journal is the server's again, as what it
    /// numbers after that is another order.
    own: u64,
    /// Where the order stands: what this device heard the server number, or numbered itself
    /// offline.
    order: be_block_session::Sequencer,
}

/// A block's replica origin on this device and its local edits no journal holds yet, as the
/// host gave them its replica: kept so every replica of the block on this device submits as one
/// origin, whose count goes on, and one opened after the host stopped is given them again, as
/// one opened again in the same run is (projects/be3/guides/blocks/host.md, "Opening again").
#[derive(Clone, Debug, Default, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct OpenEdits {
    /// The replica's origin, which its submissions name.
    pub origin: u64,
    /// What `edits` are numbered (`opening.numbering`): opened after the host stopped, the
    /// replica goes on in its next run.
    pub numbering: be_block_session::Numbering,
    /// The last edit the server may hold: while connected the last of `edits`, as each is
    /// submitted before or after it is kept.
    pub submitted_through: u64,
    /// The positions they were made on (`status.positions`).
    pub positions: be_block_session::Positions,
    /// Each edit, a `KeptEdit` sealed with the block's key, by its sequence (the host's
    /// `Replayed` numbers them), in the order given. Kept one row each (`Table::OpenEdit`), not
    /// in the block's `OpenEdits` row, which holds none.
    pub edits: std::collections::BTreeMap<u64, Vec<u8>>,
    /// What those of `edits` carried onto `positions` became, a `KeptCarried` each, sealed with the
    /// block's key, oldest first: a replica opened again submits these, not the edits as typed.
    pub carried: Vec<Vec<u8>>,
}

/// What `Refs::keep_open_edits` did.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OpenEditsKept {
    Kept,
    /// The block's local edits were discarded and it may not edit it: none are kept.
    Discarded,
    /// Only what changed was given, and the block keeps no edits here to change: they were
    /// discarded, expired or forgotten since. Nothing is kept; keep them all (`replace`).
    NothingKept,
}

/// What the local edits through `through`, from the last one carried before them, became as
/// their replica carried them onto the positions its content has (`OpenEdits::carried`): an
/// operation of the block's type, or nothing.
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct KeptCarried {
    pub through: u64,
    pub operation: Option<Vec<u8>>,
}

/// Kept edits of a block that could not be read when it opened (`Refs::set_aside`): never
/// sent, and kept until they read and are told so, then only as a tombstone.
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct SetAside {
    /// How many edits were set aside.
    #[schema(with = u64)]
    pub count: usize,
    /// The edits, until they read and were told so.
    pub kept: Option<OpenEdits>,
}

impl SetAside {
    /// How many tombstones a block keeps, the newest. Those that say more, whose edits have not
    /// read, are never dropped, however many: this build may read them once a key comes.
    pub const KEPT: usize = 3;

    /// Drops `block`'s oldest tombstones past `KEPT`, never an entry whose edits are kept.
    fn trim(block: Uuid, aside: &mut BTreeMap<u64, SetAside>, rows: &mut Vec<Row>) {
        let tombstones = aside.iter().filter(|(_, entry)| entry.kept.is_none());
        let tombstones: Vec<u64> = tombstones.map(|(place, _)| *place).collect();
        let over = tombstones.len().saturating_sub(SetAside::KEPT);
        for place in &tombstones[..over] {
            aside.remove(place);
            rows.push(gone_row(Table::SetAside, &place_key(block, *place)));
        }
    }
}

/// A local edit the host gave a replica: an editor's frame, or a change the host made.
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, grows)]
pub enum KeptEdit {
    Frame { editor: u64, bytes: Vec<u8> },
    Change(KeptChange),
}

/// A change the host asked of a replica (`be_sdk_type_api::Change`), as kept.
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, grows)]
pub enum KeptChange {
    Child(be_block_content::ChildChange),
    Move {
        of: be_block_content::BlockMove,
        step: be_block_content::MoveStep,
        into: bool,
        made: Option<Vec<Vec<u8>>>,
    },
    FromFile {
        name: String,
        bytes: Vec<u8>,
    },
    Replace {
        bytes: Vec<u8>,
        restores: bool,
    },
    Undo,
    Redo,
}

#[derive(Clone, Debug)]
struct Journaled {
    head: JournalHead,
    entries: BTreeMap<u64, JournalEntry>,
}

impl Journaled {
    /// One of a block with no journal, in the order's run `run`.
    fn empty(tag: Hash, run: be_block_commit::Run) -> Self {
        Self {
            head: JournalHead {
                tag,
                run,
                base: JournalBase {
                    commit: None,
                    sequence: 0,
                    state: Vec::new(),
                    parts: Vec::new(),
                },
                base_here: false,
                own: order_name(),
                order: be_block_session::Sequencer::starting(0),
            },
            entries: BTreeMap::new(),
        }
    }
}

fn base_row(block: Uuid, head: &JournalHead) -> Row {
    row!(Table::JournalBase, &block, head)
}

/// A name for an order this device numbers, no other order's (`JournalHead::own`).
fn order_name() -> u64 {
    Uuid::new_v4().as_u64_pair().0
}

impl State {
    fn replaced(&self, commit: CommitId) -> CommitId {
        let mut commit = commit;
        for _ in 0..=self.replaced.len() {
            match self.replaced.get(&commit) {
                Some((_, after)) => commit = *after,
                None => break,
            }
        }
        commit
    }

    /// The rows that drop `block`'s kept edits and its journal (`unsealed_go`).
    fn unsealed_gone(&self, block: Uuid) -> Vec<Row> {
        let mut rows = Vec::new();
        if let Some(kept) = self.open_edits.get(&block) {
            rows.extend(open_edit_rows_gone(block, kept));
            rows.push(gone_row(Table::OpenEdits, &block));
        }
        if let Some(journal) = self.journals.get(&block) {
            rows.extend(journal_entries_gone(block, journal.entries.keys()));
            rows.push(gone_row(Table::JournalBase, &block));
        }
        rows
    }

    fn unsealed_go(&mut self, block: Uuid) {
        if self.open_edits.remove(&block).is_some() {
            self.unsent_changed(block);
        }
        self.journals.remove(&block);
    }

    fn is_unsealed_here(&self, block: Uuid) -> bool {
        let kept = self.open_edits.get(&block);
        let origin = kept.map(|kept| kept.origin);
        kept.is_some_and(|kept| !kept.edits.is_empty())
            || self.journals.get(&block).is_some_and(|journal| {
                let mut entries = journal.entries.values();
                entries.any(|entry| entry.received.is_none() || Some(entry.origin) == origin)
            })
    }

    fn discarded(&self, block: Uuid) -> bool {
        self.dropped.contains(&block) || self.letting_go.contains(&block)
    }

    /// `block`'s local head once what waits of it at `gone` is gone: the newest commit of it that
    /// still waits in the outbox, or the server's with none.
    fn head_without(&self, block: Uuid, gone: &[u64]) -> Option<CommitId> {
        let stay = (self.outbox.of(block)).filter(|(sequence, _)| !gone.contains(sequence));
        let commits = stay.filter_map(|(_, op)| match op {
            Op::Publish(pending) => Some(pending.commit),
            _ => None,
        });
        commits.last().or(self.remotes.get(&block).copied())
    }

    /// The rows that forget what replaced what of `block`'s commits (`forget_replaced`).
    fn replaced_gone(&self, block: Uuid) -> impl Iterator<Item = Row> + '_ {
        let replaced = self
            .replaced
            .iter()
            .filter(move |(_, (of, _))| *of == block);
        replaced.map(move |(before, _)| {
            let before = *before;
            gone_row(Table::Replaced, &ReplacedKey { block, before })
        })
    }

    /// The commits of `block` that wait in the outbox, in order.
    fn waiting(&self, block: Uuid) -> Vec<CommitId> {
        self.outbox
            .of(block)
            .filter_map(|(_, op)| match op {
                Op::Publish(pending) => Some(pending.commit),
                _ => None,
            })
            .collect()
    }

    /// Those of `commits` that wait in `block`'s outbox, with the waiting commits they go on or
    /// bring in.
    fn waiting_below(&self, block: Uuid, commits: HashSet<CommitId>) -> HashSet<CommitId> {
        let mut below = commits;
        let mut waiting = HashSet::new();
        let ops: Vec<&Op> = self.outbox.of(block).map(|(_, op)| op).collect();
        // A commit waits behind those it goes on.
        for op in ops.into_iter().rev() {
            if let Op::Publish(pending) = op
                && below.contains(&pending.commit)
            {
                waiting.insert(pending.commit);
                below.extend(pending.expected.iter().chain(&pending.parents));
            }
        }
        waiting
    }

    /// The waiting commits the merge `commit`, waiting itself, brings in, with those they go on.
    fn brought_in(&self, block: Uuid, commit: CommitId) -> HashSet<CommitId> {
        let brings = self.outbox.of(block).find_map(|(_, op)| match op {
            Op::Publish(pending) if pending.commit == commit => Some(pending.brings_in().collect()),
            _ => None,
        });
        self.waiting_below(block, brings.unwrap_or_default())
    }

    /// `Refs::taken_back`.
    fn taken_back(&self, commit: CommitId) -> bool {
        self.withdrawn.contains_key(&commit) || self.rejected.contains(&commit)
    }

    /// Whether the server's journal holds every edit in the waiting `commits`
    /// (`InJournals::journaled`).
    fn all_journaled(&self, block: Uuid, commits: &HashSet<CommitId>) -> bool {
        self.outbox.of(block).all(|(_, op)| match op {
            Op::Publish(pending) => {
                pending.journals.journaled || !commits.contains(&pending.commit)
            }
            _ => true,
        })
    }

    /// The run a block's order starts in on the server this device last saw.
    fn first_run(&self) -> be_block_commit::Run {
        let session = self.session.as_ref();
        let database = session.and_then(|session| session.database);
        be_block_commit::Run::first(database.unwrap_or_default())
    }

    /// What `scope`'s `rows` hold, which of them are to go, and which do not read and stay, or why
    /// the scope does not open (`Unreads`).
    fn load(rows: Vec<Row>, scope: &Scope) -> Result<(Self, Vec<Row>, Unread), StoreError> {
        let served = !scope.server.is_empty();
        let mut state = Self::default();
        let mut unread = Unread::default();
        let mut gone = Vec::new();
        let (mut unlisted, mut unless_own) = (Vec::new(), Vec::new());
        for row in &rows {
            let Some(value) = &row.value else { continue };
            let Err(error) = state.add(row, value) else {
                continue;
            };
            let costs = row.table.unread(served);
            let newer = error.is_newer();
            eprintln!(
                "be-block-client: a kept {:?} row does not read ({costs:?}): {error}",
                row.table
            );
            match costs {
                Unreads::HadAgain | Unreads::Notice if newer => {
                    unread.keep(row, false);
                    if row.table == Table::LocalThumbnail {
                        // It is of its picture.
                        let picture = Row {
                            table: Table::LocalThumbnailPicture,
                            ..row.goes()
                        };
                        unread.keep(&picture, false);
                    }
                }
                Unreads::HadAgain => gone.push(row.goes()),
                Unreads::FromNone => {
                    let block = row.block()?;
                    state.log_redactions.insert(block, 0);
                    match newer {
                        true => unread.keep(row, false),
                        false => gone.push(redactions_row(block, 0)),
                    }
                }
                Unreads::Notice => {
                    unread.keep(row, true);
                    unread.notices += 1;
                }
                Unreads::ListedAgain => unlisted.push((row, error)),
                Unreads::HadUnlessOwn => unless_own.push((row, row.block()?, error)),
                Unreads::Edits if matches!(error, StoreError::Newer) => {
                    unread.close(row.block()?, row, Misread::Newer);
                }
                Unreads::Edits => {
                    let edits = unread.edits.entry(row.block()?).or_default();
                    edits.push(row.goes());
                    unread.keep(row, true);
                    state.unsent_revision += 1;
                }
                Unreads::SetAside => {
                    let PlaceKey { block, place } = row.key()?;
                    unread.keep(row, true);
                    unread.set_aside.insert(block);
                    // None set aside since takes its place.
                    state.next = state.next.max(place + 1);
                }
                Unreads::Block => unread.close(row.block()?, row, why_unread(&error)),
                Unreads::Key => {
                    unread.keep(row, true);
                    unread.keys = unread.keys.max(Some(why_unread(&error)));
                }
                Unreads::Scope => return Err(error),
            }
        }
        for table in [Table::Unsure, Table::Awaited] {
            for (key, _) in unread.rows.get(&table).into_iter().flatten() {
                let row = Row {
                    table,
                    key: key.clone(),
                    value: None,
                };
                // The log is read before anything is sealed by it.
                state.unsure.entry(row.block()?).or_default();
            }
        }
        for (row, block, error) in unless_own {
            match state.holding_own().contains(&block) || unread.why(block).is_some() {
                true => {
                    unread.close(block, row, why_unread(&error));
                    // A server says it again, with those of others.
                    unread.keep(row, row.table != Table::Remote);
                }
                false if error.is_newer() => unread.keep(row, false),
                false => gone.push(row.goes()),
            }
        }
        let alone = |state: &Self, unread: &Unread, block: Uuid| {
            state.summarized_here_alone(block) || unread.why(block).is_some()
        };
        let mut unkeyed = None;
        // One the server cannot list takes no listing along.
        unlisted.retain(|(row, error)| {
            match row.key() {
                _ if row.table != Table::Summary => {}
                Ok(block) if alone(&state, &unread, block) => {
                    unread.close(block, row, why_unread(error));
                    // What a server says of others comes with what it says of this one.
                    unread.keep(row, false);
                    return !state.awaits_making(block);
                }
                Ok(_) if error.is_newer() => unread.keep(row, false),
                Ok(_) => {}
                Err(error) => unkeyed = Some(error),
            }
            true
        });
        if !unlisted.is_empty() {
            let mut own = state.holding_own();
            // A summary whose key does not read may be of any block that should have one.
            if let Some(error) = unkeyed
                && own.iter().any(|block| {
                    state.summarized_here_alone(*block)
                        && !state.summaries.contains_key(block)
                        && unread.why(*block).is_none()
                })
            {
                return Err(error);
            }
            own.extend(unread.closed());
            // What is made here of a block goes by its summary until it is listed again.
            let places = state.places_to_make_in();
            (state.summaries).retain(|block, _| own.contains(block) || places.contains(block));
            unread.listed_by_newer = unlisted.iter().any(|(_, error)| error.is_newer());
            let stays = |row: &&Row| {
                unread.stays(&row.goes()).is_some()
                    || row.table == Table::Summary
                        && (row.key()).is_ok_and(|block| state.summaries.contains_key(&block))
            };
            let listed = rows
                .iter()
                .filter(|row| row.table.unread(served) == Unreads::ListedAgain && !stays(row));
            gone.extend(listed.map(Row::goes));
            state.listings.clear();
            state.listed_at.clear();
            state.listed_through.clear();
        }
        if let Some(why) = unread.blocks.get(&scope.organization) {
            // Its own log judges every other.
            return Err(misread(*why));
        }
        let mut places = std::mem::take(&mut state.log_places);
        // A log whose places do not all read back is dropped, as never kept: its next read
        // checks it afresh.
        state
            .logs
            .retain(|block, kept| kept_logs::join(kept, places.remove(block).unwrap_or_default()));
        for summary in state.summaries.values() {
            if let Some(parent) = summary.parent {
                state.placed.entry(parent).or_default().insert(summary.id);
            }
        }
        state.touched = state.summaries.keys().copied().collect();
        Ok((state, gone, unread))
    }

    /// The blocks of which this device holds something of its own: what waits to be sent, what was
    /// set aside or refused, and edits no commit holds.
    fn holding_own(&self) -> HashSet<Uuid> {
        let edited = self
            .open_edits
            .iter()
            .filter(|(_, kept)| !kept.edits.is_empty());
        let journaled = self
            .journals
            .iter()
            .filter(|(_, journal)| !journal.entries.is_empty());
        (self.outbox.values().map(Op::block))
            .chain(self.unsent.keys().copied())
            .chain(self.not_appended.keys().copied())
            .chain(edited.map(|(block, _)| *block))
            .chain(journaled.map(|(block, _)| *block))
            .collect()
    }

    /// The blocks that what the server does not have yet, waiting or set aside, is to be made in.
    /// Their summaries say whether it may be made there (`Peer::access_again`), so they are kept as
    /// long, one saying that access was lost too.
    fn places_to_make_in(&self) -> HashSet<Uuid> {
        let waiting = self.outbox.values().filter_map(|op| match op {
            op if op.creates() => Some(op.block()),
            _ => None,
        });
        let set_aside = (self.unsent.iter())
            .filter(|(block, unsent)| unsent.holds_creation_of(**block))
            .map(|(block, _)| *block);
        waiting
            .chain(set_aside)
            .filter_map(|block| self.summaries.get(&block)?.parent?.block())
            .collect()
    }

    /// Whether no server says what this device's summary of `block` does: it was not told of the
    /// block, or no longer says it to this account.
    fn summarized_here_alone(&self, block: Uuid) -> bool {
        self.unsent.contains_key(&block)
            || self.not_appended.contains_key(&block)
            || self.outbox.of(block).any(|(_, op)| op.creates())
    }

    /// Whether the server does not have `block` yet, its creation waiting or set aside.
    fn awaits_making(&self, block: Uuid) -> bool {
        self.outbox.of(block).any(|(_, op)| op.creates())
            || (self.unsent.get(&block)).is_some_and(|unsent| unsent.holds_creation_of(block))
    }

    /// Bumps `unsent_revision` when `block` is set aside or has refused entries: what
    /// `Peer::unsent` lists of it (its kept edits, whether it may be edited, its name) may have
    /// changed. So may what it lists of a block made in `block` that the server does not have,
    /// which may be edited again once `block` may be.
    fn unsent_changed(&mut self, block: Uuid) {
        if self.unsent.contains_key(&block)
            || self.not_appended.contains_key(&block)
            || self.set_aside_in(block).next().is_some()
        {
            self.unsent_revision += 1;
        }
    }

    /// Starts the time of what waits unsent of `block`, and of what was made in it, again, as this
    /// account lost access to `block` now: what waited while it had access was not lost.
    fn lost_again(&mut self, block: Uuid, view: bool, rows: &mut Vec<Row>) {
        let now = be_block_commit::now_milliseconds();
        let mut lost = vec![block];
        while let Some(block) = lost.pop() {
            lost.extend(self.set_aside_in(block));
            // What was refused is let go of only once this account may not read the block
            // (`Peer::expire_unsent`).
            if let Some(unsent) = self.unsent.get_mut(&block)
                && (view || unsent.refused.is_none())
            {
                unsent.since = now;
                rows.push(row!(Table::Unsent, &block, &*unsent));
            }
            for (order, entry) in self
                .not_appended
                .get_mut(&block)
                .filter(|_| view)
                .into_iter()
                .flatten()
            {
                entry.since = now;
                rows.push(row!(Table::NotAppended, &place_key(block, *order), &*entry));
            }
        }
    }

    /// The blocks made in `block` whose creations are set aside among the unsent.
    fn set_aside_in(&self, block: Uuid) -> impl Iterator<Item = Uuid> + '_ {
        self.placed
            .get(&BlockParent::Block(block))
            .into_iter()
            .flatten()
            .copied()
            .filter(|made| {
                self.unsent
                    .get(made)
                    .is_some_and(|unsent| unsent.holds_creation_of(*made))
            })
    }

    /// Keeps `summary` as its block's, moving it in `placed` from its old parent to its new one.
    fn keep(&mut self, summary: BlockSummary, rows: &mut Vec<Row>) {
        let id = summary.id;
        self.touched.insert(id);
        rows.push(row!(
            Table::Summary,
            &id,
            &kept_as::<kept_rows::KeptSummary, _>(&summary)
        ));
        let parent = summary.parent;
        let (access, metadata) = (summary.access, summary.metadata.clone());
        let old = self.summaries.insert(id, summary);
        // What the unsent list says of it, whether it may be edited again and its name, is read
        // from its summary. Not caught: metadata kept sealed under a key that arrives later
        // opens to a name with the same bytes here, so the list shows it only at its next
        // change.
        if old
            .as_ref()
            .is_none_or(|old| old.access != access || old.metadata != metadata)
        {
            self.unsent_changed(id);
        }
        if let Some(old) = &old {
            let view = old.access.can_view() && !access.can_view();
            if view || old.access.can_edit() && !access.can_edit() {
                self.lost_again(id, view, rows);
            }
        }
        if let Some(old) = old.and_then(|old| old.parent)
            && Some(old) != parent
        {
            self.unplace(old, id);
        }
        if let Some(parent) = parent {
            self.placed.entry(parent).or_default().insert(id);
        }
    }

    fn drop_summary(&mut self, block: Uuid) -> bool {
        let Some(old) = self.summaries.remove(&block) else {
            return false;
        };
        self.touched.insert(block);
        self.unsent_changed(block);
        if let Some(parent) = old.parent {
            self.unplace(parent, block);
        }
        true
    }

    /// Takes `block` out of what `parent` holds, and `parent` out of the index once it holds
    /// nothing.
    fn unplace(&mut self, parent: BlockParent, block: Uuid) {
        if let Some(held) = self.placed.get_mut(&parent) {
            held.remove(&block);
            if held.is_empty() {
                self.placed.remove(&parent);
            }
        }
    }

    fn add(&mut self, row: &Row, value: &[u8]) -> Result<(), StoreError> {
        let in_form;
        let value = match row.table.holds_edits() {
            true => {
                in_form = decode::<InForm>(value)?;
                if in_form.form > EDITS_FORM {
                    return Err(StoreError::Newer);
                }
                &in_form.value
            }
            false => value,
        };
        match row.table {
            Table::Session => self.session = Some(decode(value)?),
            Table::Head => {
                self.heads.insert(row.key()?, decode(value)?);
            }
            Table::Remote => {
                self.remotes.insert(row.key()?, decode(value)?);
            }
            Table::Held => {
                self.held.insert(row.key()?, decode(value)?);
            }
            Table::Objects => {
                let ObjectKey { block, object } = row.key()?;
                self.objects.entry(block).or_default().insert(object);
            }
            Table::ForGood => {
                let ObjectKey { block, object } = row.key()?;
                self.for_good.entry(block).or_default().insert(object);
            }
            Table::Older => {
                let ObjectKey { block, object } = row.key()?;
                let commit = CommitId::from_hash(object);
                self.older.entry(block).or_default().insert(commit);
            }
            Table::Listing => {
                let listing = row.key()?;
                self.listed_at.insert(listing, decode(value)?);
                self.listings.entry(listing).or_default();
            }
            Table::ListingEntry => {
                let ListingEntryKey { listing, block } = row.key()?;
                // A listing's own row comes first (`SqliteRefs::load` reads in table order):
                // a block's row without it is of no listing this device knows.
                self.listings
                    .get_mut(&listing)
                    .ok_or(StoreError::Corrupt)?
                    .insert(block);
            }
            Table::Summary => {
                self.summaries
                    .insert(row.key()?, decode_as::<kept_rows::KeptSummary, _>(value)?);
            }
            Table::Key => {
                self.keys
                    .insert(row.key()?, decode_as::<kept_ops::KeptKey, _>(value)?);
            }
            Table::Wrap => {
                let WrapKey { key, wrapped_by } = row.key()?;
                let kept_rows::KeptWrapped { sequence, wrap } = decode(value)?;
                self.next = self.next.max(sequence + 1);
                self.wraps.insert((key, wrapped_by), (sequence, wrap));
            }
            Table::Contacts => {
                self.contacts = decode(value)?;
            }
            Table::ContactNames => self.contact_names = decode(value)?,
            Table::NameCards => {
                self.name_cards.insert(row.key()?, decode(value)?);
            }
            Table::Signers => {
                let kept: kept_rows::KeptSigners = decode(value)?;
                self.signers.insert(row.key()?, kept.known);
            }
            Table::Outbox => {
                let sequence = row.key()?;
                self.next = self.next.max(sequence + 1);
                self.outbox
                    .insert(sequence, decode_as::<kept_ops::Waits, _>(value)?);
            }
            Table::Unsent => {
                self.unsent_revision += 1;
                self.unsent.insert(row.key()?, decode(value)?);
            }
            Table::Workspaces => {}
            Table::OpenEdits => {
                let mut kept: OpenEdits = decode(value)?;
                let held = self.open_edits.entry(row.key()?).or_default();
                kept.edits = std::mem::take(&mut held.edits);
                *held = kept;
            }
            Table::OpenEdit => {
                let PlaceKey {
                    block,
                    place: sequence,
                } = row.key()?;
                self.open_edits
                    .entry(block)
                    .or_default()
                    .edits
                    .insert(sequence, decode(value)?);
            }
            Table::SetAside => {
                let PlaceKey { block, place } = row.key()?;
                let aside = decode(value)?;
                self.next = self.next.max(place + 1);
                self.set_aside
                    .entry(block)
                    .or_default()
                    .insert(place, aside);
            }
            Table::Dropped => {
                self.dropped.insert(row.key()?);
            }
            Table::Logs => {
                self.logs.insert(row.key()?, decode(value)?);
            }
            Table::Unmade => {
                let kept: kept_rows::KeptUnmade = decode(value)?;
                self.unmade.insert(row.key()?, kept.keys);
            }
            Table::LogHead => {
                self.log_heads.insert(row.key()?, decode(value)?);
            }
            Table::LogEntry => {
                let PlaceKey { block, place: seq } = row.key()?;
                self.log_entries
                    .entry(block)
                    .or_default()
                    .insert(seq, decode_as::<kept_rows::KeptEntry, _>(value)?);
            }
            Table::LetGo => {
                let kept: kept_rows::KeptLetGo = decode(value)?;
                self.let_go.insert(row.key()?, kept.listed);
            }
            Table::ListedThrough => {
                self.listed_through.insert(row.key()?, decode(value)?);
            }
            Table::LocalThumbnail => {
                let kept: LocalThumbnail = decode(value)?;
                self.local_thumbnails_shown = self.local_thumbnails_shown.max(kept.shown);
                self.local_thumbnails.insert(row.key()?, kept);
            }
            // Read one at a time as each is shown (`Refs::local_thumbnail`).
            Table::LocalThumbnailPicture => {}
            // Device-wide, read by `RefsDb::unnamed`.
            Table::Unnamed => {}
            Table::LogRedactions => {
                let kept: kept_rows::KeptRedactions = decode(value)?;
                self.log_redactions.insert(row.key()?, kept.seen);
            }
            Table::LogForks => {
                self.log_forks.insert(row.key()?, decode(value)?);
            }
            Table::Awaited => {
                let kept: kept_rows::KeptAwaited = decode(value)?;
                self.awaited.insert(row.key()?, kept.entries);
            }
            Table::Unsure => {
                let kept: kept_rows::KeptUnsure = decode(value)?;
                self.unsure.insert(row.key()?, kept.sent);
            }
            Table::Replaced => {
                let ReplacedKey { block, before } = row.key()?;
                let kept: kept_rows::KeptReplacement = decode(value)?;
                self.replaced.insert(before, (block, kept.by));
            }
            Table::LogPlace => {
                let PlaceKey { block, place } = row.key()?;
                self.log_places
                    .entry(block)
                    .or_default()
                    .insert(place, decode(value)?);
            }
            Table::NotAppended => {
                let PlaceKey {
                    block,
                    place: order,
                } = row.key()?;
                self.next = self.next.max(order + 1);
                self.unsent_revision += 1;
                self.not_appended
                    .entry(block)
                    .or_default()
                    .insert(order, decode(value)?);
            }
            Table::Announcement => {
                let AnnouncementKey { block, key } = row.key()?;
                let waiting: Waiting = decode(value)?;
                self.next = self.next.max(waiting.order + 1);
                self.announcements
                    .entry(block)
                    .or_default()
                    .insert(key, waiting);
            }
            Table::JournalBase => {
                let head: JournalHead = decode(value)?;
                let block = row.key()?;
                let entries = self
                    .journals
                    .remove(&block)
                    .map(|journal| journal.entries)
                    .unwrap_or_default();
                self.journals.insert(block, Journaled { head, entries });
            }
            Table::JournalEntry => {
                let PlaceKey {
                    block,
                    place: sequence,
                } = row.key()?;
                let entry: JournalEntry = decode(value)?;
                self.journals
                    .entry(block)
                    .or_insert_with(|| {
                        let run = be_block_commit::Run::first(Uuid::nil());
                        Journaled::empty(Hash::from_bytes([0; 32]), run)
                    })
                    .entries
                    .insert(sequence, entry);
            }
        }
        Ok(())
    }

    fn take(&mut self) -> u64 {
        let sequence = self.next;
        self.next += 1;
        sequence
    }
}

pub(crate) struct Refs {
    backend: Arc<Backend>,
    scope: Scope,
    /// Never held as `state` is taken.
    unread: Mutex<Unread>,
    state: Mutex<State>,
    /// Held as a journal changes until its rows are written, so they are written in the order the
    /// journal changed (`write_journal`).
    writing_journal: Mutex<()>,
}

impl Refs {
    /// The bytes of the rows written to the database these refs are in, so far.
    #[cfg(test)]
    pub fn written(&self) -> u64 {
        self.backend.written()
    }

    /// The operations waiting in the outbox read so far, to bound what a read costs.
    #[cfg(test)]
    pub fn outbox_visited(&self) -> u64 {
        self.state.lock().unwrap().outbox.visited.get()
    }

    /// Writes `rows`, but none over one that does not read, and none at all where that would lose
    /// something (`Unread::spare`).
    fn write(&self, mut rows: Vec<Row>) -> Result<(), StoreError> {
        self.unread.lock().unwrap().spare(&mut rows)?;
        if rows.is_empty() {
            return Ok(());
        }
        self.backend.write(&self.scope, rows)
    }

    /// Writes the rows that wait to be written in one commit (`Table::waits`).
    pub fn write_waiting(&self) -> Result<(), StoreError> {
        self.backend.write_waiting()
    }

    /// Whether any row waits to be written (`write_waiting`), another scope's too.
    pub fn any_waits(&self) -> bool {
        self.backend.any_waits()
    }

    /// Returns once any row waits to be written.
    pub async fn until_any_waits(&self) {
        self.backend.until_any_waits().await;
    }

    /// Whether what this device keeps of `block`'s local edits, or of the order it numbers them
    /// in, waits to be written (`write_waiting`).
    pub fn edits_wait(&self, block: Uuid) -> bool {
        let tables = [
            Table::OpenEdits,
            Table::OpenEdit,
            Table::JournalBase,
            Table::JournalEntry,
        ];
        self.backend.waits(&self.scope, &tables, &row_key(&block))
    }

    pub fn session(&self) -> Option<Session> {
        self.state.lock().unwrap().session.clone()
    }

    /// What a newer build put beside the session (`Session::rest`) stays.
    pub fn set_session(&self, mut session: Session) -> Result<(), StoreError> {
        let row = {
            let mut state = self.state.lock().unwrap();
            if let Some(kept) = &state.session {
                session.rest = kept.rest.clone();
            }
            if state.session.as_ref() == Some(&session) {
                return Ok(());
            }
            let row = row!(Table::Session, &(), &session);
            state.session = Some(session);
            row
        };
        self.write(vec![row])
    }

    pub fn head(&self, block: Uuid) -> Option<CommitId> {
        self.state.lock().unwrap().heads.get(&block).copied()
    }

    pub fn set_head(&self, block: Uuid, head: CommitId) -> Result<(), StoreError> {
        let mut batch = self.batch();
        batch.set_head(block, head);
        batch.write()
    }

    /// Moves the remote head to `head`, unless it is `behind` the one known
    /// (`behind(head, known)`): the server's head only moves on, so an older one was heard of
    /// late.
    pub fn set_remote(
        &self,
        block: Uuid,
        head: CommitId,
        behind: impl Fn(CommitId, CommitId) -> bool,
    ) -> Result<(), StoreError> {
        let (mut state, news) = self.judged(&[(block, head)], behind);
        if !news.contains(&block) {
            return Ok(());
        }
        state.remotes.insert(block, head);
        drop(state);
        self.write(vec![row!(Table::Remote, &block, &head)])
    }

    /// The state, locked once each of `heads` is judged against the remote head it would
    /// replace, with the blocks whose head is news: neither the one known nor `behind` it.
    /// `behind` walks history, so it is asked with the lock let go, and asked again if the
    /// remote head it was asked about moved meanwhile.
    fn judged(
        &self,
        heads: &[(Uuid, CommitId)],
        behind: impl Fn(CommitId, CommitId) -> bool,
    ) -> (std::sync::MutexGuard<'_, State>, HashSet<Uuid>) {
        let mut judged: HashMap<(Uuid, CommitId), (CommitId, bool)> = HashMap::new();
        loop {
            let state = self.state.lock().unwrap();
            let mut news = HashSet::new();
            let mut unjudged = Vec::new();
            for &(block, head) in heads {
                match state.remotes.get(&block).copied() {
                    None => {
                        news.insert(block);
                    }
                    Some(known) if known == head => {}
                    Some(known) => match judged.get(&(block, head)) {
                        Some(&(asked, behind)) if asked == known => {
                            if !behind {
                                news.insert(block);
                            }
                        }
                        _ => unjudged.push((block, head, known)),
                    },
                }
            }
            if unjudged.is_empty() {
                return (state, news);
            }
            drop(state);
            for (block, head, known) in unjudged {
                judged.insert((block, head), (known, behind(head, known)));
            }
        }
    }

    /// Whether `commit` was rejected (`withdraw`), and nothing that holds it was taken since.
    pub fn rejected(&self, commit: CommitId) -> bool {
        self.state.lock().unwrap().rejected.contains(&commit)
    }

    /// The server holds `head` of `block`: drops `settled` from the outbox, none of the commits
    /// `taken` with them counting as `rejected` any more, and moves the remote
    /// head to it unless it is `behind` (`set_remote`), and the local head too when it
    /// `follows` the local head, all in one step. A reader never sees the outbox emptied while
    /// the heads still name what was there before.
    pub fn settle(
        &self,
        block: Uuid,
        settled: &[u64],
        taken: &HashSet<CommitId>,
        head: CommitId,
        behind: impl Fn(CommitId, CommitId) -> bool,
        follows: impl FnOnce(Option<CommitId>) -> bool,
    ) -> Result<(), StoreError> {
        let mut rows = Vec::new();
        {
            let (mut state, news) = self.judged(&[(block, head)], behind);
            for sequence in settled {
                if state.outbox.remove(sequence).is_some() {
                    rows.push(gone_row(Table::Outbox, &sequence));
                }
            }
            state.rejected.retain(|commit| !taken.contains(commit));
            if news.contains(&block) {
                state.remotes.insert(block, head);
                rows.push(row!(Table::Remote, &block, &head));
            }
            let local = state.heads.get(&block).copied();
            if follows(local) && state.heads.insert(block, head) != Some(head) {
                rows.push(row!(Table::Head, &block, &head));
            }
        }
        self.write(rows)
    }

    /// Keeps the heads `summaries` name as the server's, but not one `behind` the remote head
    /// already known (`set_remote`). Where `summaries` name a block more than once, only the
    /// newest head is judged, from the latest summary and, between two of one sequence, the one
    /// the other is `behind`: an older one judged against the same known head could otherwise
    /// land after it.
    /// Answers the heads that moved on from one this device knew, other than its own local
    /// head: another connection's publishes, as news to whatever holds the block open.
    pub fn observe(
        &self,
        summaries: &[BlockSummary],
        behind: impl Fn(CommitId, CommitId) -> bool,
    ) -> Result<Vec<(Uuid, CommitId)>, StoreError> {
        let mut latest: HashMap<Uuid, (u64, CommitId)> = HashMap::new();
        for summary in summaries {
            let Some(head) = summary.head else { continue };
            let newest = latest.get(&summary.id).is_none_or(|(changed, kept)| {
                *changed < summary.changed || (*changed == summary.changed && behind(*kept, head))
            });
            if newest {
                latest.insert(summary.id, (summary.changed, head));
            }
        }
        let heads: Vec<(Uuid, CommitId)> = latest
            .into_iter()
            .map(|(block, (_, head))| (block, head))
            .collect();
        let (mut rows, mut moved) = (Vec::new(), Vec::new());
        {
            let (mut state, news) = self.judged(&heads, &behind);
            for (block, head) in heads {
                if !news.contains(&block) {
                    continue;
                }
                let known = state.remotes.insert(block, head);
                if known != Some(head) {
                    rows.push(row!(Table::Remote, &block, &head));
                    if known.is_some() {
                        moved.push((block, head, state.heads.get(&block).copied()));
                    }
                }
            }
        }
        self.write(rows)?;
        // This device's own head, or one it has sealed on top of since, read before its publish
        // was answered, is no news. Judged with the state let go, as `behind` reads commits. Any
        // path that sets the local head from a read must observe that read first (`Peer::open`
        // notes the summary before it remembers the head), or the read's head would pass here as
        // this device's own.
        Ok(moved
            .into_iter()
            .filter(|(_, head, local)| {
                local.is_none_or(|local| local != *head && !behind(*head, local))
            })
            .map(|(block, head, _)| (block, head))
            .collect())
    }

    pub fn remote(&self, block: Uuid) -> Option<CommitId> {
        self.state.lock().unwrap().remotes.get(&block).copied()
    }

    pub fn held(&self, block: Uuid) -> Option<CommitId> {
        self.state.lock().unwrap().held.get(&block).copied()
    }

    pub fn hold(&self, block: Uuid, head: CommitId) -> Result<(), StoreError> {
        if self.state.lock().unwrap().held.insert(block, head) == Some(head) {
            return Ok(());
        }
        self.write(vec![row!(Table::Held, &block, &head)])
    }

    /// `summary` with what the outbox has yet to tell the server of its block: where a waiting
    /// move puts it, and the metadata a waiting definition gives it, or a waiting commit that goes
    /// on the head `summary` names (on another, the two are to be merged, and the server's
    /// stands until then). Kept as the server said it, an answer the server gave before those
    /// reached it would undo them here.
    ///
    /// One read before the server took the commit a waiting one goes on, and heard after, names
    /// a head `behind` the one known (`set_remote`), or none: it is answered as of that head.
    pub fn with_outbox(
        &self,
        mut summary: BlockSummary,
        behind: impl Fn(CommitId, CommitId) -> bool,
    ) -> BlockSummary {
        let state = self.state.lock().unwrap();
        let waits_on = state.remotes.get(&summary.id).copied().filter(|known| {
            summary.head != Some(*known)
                && state.outbox.of(summary.id).any(
                    |(_, op)| matches!(op, Op::Publish(pending) if pending.expected == Some(*known)),
                )
        });
        let Some(known) = waits_on else {
            return Self::with_outbox_locked(&state, summary);
        };
        // `behind` reads commits, so it is asked with the state let go; a head the known one
        // is past stays so, whatever the server took since.
        drop(state);
        if summary.head.is_none_or(|head| behind(head, known)) {
            summary.head = Some(known);
        }
        Self::with_outbox_locked(&self.state.lock().unwrap(), summary)
    }

    fn with_outbox_locked(state: &State, mut summary: BlockSummary) -> BlockSummary {
        let mut head = summary.head;
        for (_, op) in state.outbox.of(summary.id) {
            match op {
                Op::Move(moving) => {
                    summary.parent = Some(moving.parent);
                    summary.unplaced = moving.unplaced;
                }
                Op::Define(defining) => summary.metadata = defining.metadata.clone(),
                Op::Publish(pending) if pending.expected == head => {
                    head = Some(pending.commit);
                    summary.metadata = pending.metadata.clone();
                }
                Op::Create(_)
                | Op::Publish(_)
                | Op::Hold(_)
                | Op::Append(_)
                | Op::Unsealed(_)
                | Op::Unread(_) => {}
            }
        }
        summary
    }

    /// Keeps a summary unless this device already has a newer one of the block. Server answers
    /// go through `set_listing_locked`, which lays the outbox over them; `put` keeps this
    /// device's own writes as given.
    fn put(state: &mut State, summary: &BlockSummary, rows: &mut Vec<Row>) {
        let newer = state
            .summaries
            .get(&summary.id)
            .is_some_and(|known| known.changed > summary.changed);
        if newer || state.summaries.get(&summary.id) == Some(summary) {
            return;
        }
        state.keep(summary.clone(), rows);
    }

    /// Keeps `listing` as holding `ids`, writing only the blocks that joined or left it, so a
    /// listing read again after one block joined writes that block's row and no other.
    fn put_listing(state: &mut State, listing: Listing, ids: BTreeSet<Uuid>, rows: &mut Vec<Row>) {
        let held = Self::known_listing(state, listing, rows);
        for left in held.difference(&ids) {
            rows.push(gone_row(
                Table::ListingEntry,
                &listing_entry(&listing, *left),
            ));
        }
        for joined in ids.difference(held) {
            rows.push(listing_entry_row(&listing, *joined));
        }
        *held = ids;
    }

    /// The blocks `listing` holds, kept as known (with its own row) if it was not yet.
    fn known_listing<'a>(
        state: &'a mut State,
        listing: Listing,
        rows: &mut Vec<Row>,
    ) -> &'a mut BTreeSet<Uuid> {
        let at = state.listed_at.get(&listing).copied().unwrap_or_default();
        state.listings.entry(listing).or_insert_with(|| {
            rows.push(row!(Table::Listing, &listing, &at));
            BTreeSet::new()
        })
    }

    /// Puts `block` in `listing`, writing its row unless it was there.
    fn join_listing(state: &mut State, listing: Listing, block: Uuid, rows: &mut Vec<Row>) {
        if Self::known_listing(state, listing, rows).insert(block) {
            rows.push(listing_entry_row(&listing, block));
        }
    }

    /// Takes `block` out of `listing`, deleting its row if it was there.
    fn leave_listing(state: &mut State, listing: Listing, block: Uuid, rows: &mut Vec<Row>) {
        if state
            .listings
            .get_mut(&listing)
            .is_some_and(|held| held.remove(&block))
        {
            rows.push(gone_row(
                Table::ListingEntry,
                &listing_entry(&listing, block),
            ));
        }
    }

    /// Keeps summaries the server answered, with what the outbox has yet to send laid over them,
    /// but one of a block this device has a newer one of.
    pub fn note(&self, summaries: &[BlockSummary]) -> Result<(), StoreError> {
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            for summary in summaries {
                let summary = Self::with_outbox_locked(&state, summary.clone());
                Self::put(&mut state, &summary, &mut rows);
            }
        }
        self.write(rows)
    }

    /// Keeps a listing the server answered, each summary in it with what the outbox has yet to
    /// send laid over it (`with_outbox`): every summary the server gives is kept through here.
    fn set_listing_locked(
        state: &mut State,
        listing: Listing,
        blocks: &[BlockSummary],
        rows: &mut Vec<Row>,
    ) {
        for summary in blocks {
            let summary = Self::with_outbox_locked(state, summary.clone());
            Self::put(state, &summary, rows);
        }
        let ids = blocks.iter().map(|summary| summary.id).collect();
        Self::put_listing(state, listing, ids, rows);
    }

    /// Keeps a listing as the server answered it at `sequence`, which a `Children` or `Deleted`
    /// listing keeps too (`placed_in`).
    pub fn listed(
        &self,
        listing: Listing,
        blocks: &[BlockSummary],
        sequence: u64,
    ) -> Result<(), StoreError> {
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            if matches!(listing, Listing::Children(_) | Listing::Deleted)
                && state.listed_at.insert(listing, sequence) != Some(sequence)
                && state.listings.contains_key(&listing)
            {
                // The listing's own row holds the sequence; its blocks' rows stay as they are.
                rows.push(row!(Table::Listing, &listing, &sequence));
            }
            Self::set_listing_locked(&mut state, listing, blocks, &mut rows);
        }
        self.write(rows)
    }

    /// Changes a block's summary on this device, as of just past the newest sequence it knows (so
    /// past every listing it read, and before the server's own change, which comes after
    /// whatever it answered), and moves it between the listings of its old and new parent.
    pub fn revise(&self, mut summary: BlockSummary) -> Result<(), StoreError> {
        let block = summary.id;
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            summary.changed = (newest(&state) + 1).max(summary.changed);
            Self::put(&mut state, &summary, &mut rows);
            let listings: Vec<Listing> = state.listings.keys().copied().collect();
            for listing in listings {
                match lies_in(listing, &summary) {
                    Some(true) => Self::join_listing(&mut state, listing, block, &mut rows),
                    Some(false) => Self::leave_listing(&mut state, listing, block, &mut rows),
                    None => {}
                }
            }
        }
        self.write(rows)
    }

    /// What `summary` says was defined of its block here is in the block another account makes of
    /// it: only what is defined after it counts as new.
    pub fn defined_elsewhere(&self, summary: &BlockSummary) -> Result<(), StoreError> {
        let Some(version) = summary.version else {
            return Ok(());
        };
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            let now = state.summaries.get(&summary.id);
            if let Some(now) = now.and_then(|now| all_sent(now, version)) {
                Self::put(&mut state, &now, &mut rows);
            }
        }
        self.write(rows)
    }

    /// The server took what was defined of `block` in `from`, a local account of this device, which
    /// counts only what is defined after it as new.
    pub fn defined_from(&self, from: DefinedIn, block: Uuid) -> Result<(), StoreError> {
        let scope = Scope {
            server: String::new(),
            account: from.account,
            organization: from.organization,
        };
        let kept = (self.backend).get(&scope, Table::Summary, &row_key(&block))?;
        // One that does not read, or is gone, says nothing of what is new.
        let now = kept.and_then(|kept| decode_as::<kept_rows::KeptSummary, _>(&kept).ok());
        let Some(now) = now.and_then(|now| all_sent(&now, from.version)) else {
            return Ok(());
        };
        let row = row!(
            Table::Summary,
            &block,
            &kept_as::<kept_rows::KeptSummary, _>(&now)
        );
        self.backend.write(&scope, vec![row])
    }

    /// The ids of the entries that wait to go into `block`'s log.
    pub fn waiting_entries(&self, block: Uuid) -> HashSet<Uuid> {
        self.pending_for(block, |ops| {
            ops.filter_map(|(_, op)| match op {
                Op::Append(appending) => Some(appending.id),
                _ => None,
            })
            .collect()
        })
    }

    pub fn lose_access(&self, block: Uuid) -> Result<(), StoreError> {
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            announcements::forget(&mut state, block, &mut rows);
            if state.local_thumbnails.remove(&block).is_some() {
                rows.extend(local_thumbnail_gone(block));
            }
            let Some(mut summary) = state.summaries.get(&block).cloned() else {
                drop(state);
                return self.write(rows);
            };
            summary.access = be_block_graph::Access::None;
            state.keep(summary, &mut rows);
        }
        self.write(rows)
    }

    pub fn listing(&self, listing: &Listing) -> Option<Vec<BlockSummary>> {
        let state = self.state.lock().unwrap();
        let ids = state.listings.get(listing)?;
        Some(
            ids.iter()
                .filter_map(|id| state.summaries.get(id).cloned())
                .collect(),
        )
    }

    /// A listing as this device last knew it, for answering offline, as its summaries say now:
    /// children and deleted blocks are placed by their summaries (`placed_in`), and the rest are
    /// as fetched (what a block references the peer reads from the content it kept first,
    /// `Peer::listing`, as no summary names it).
    pub fn cached_listing(&self, listing: Listing) -> Option<Vec<BlockSummary>> {
        match listing {
            Listing::Children(_) | Listing::Deleted => self.placed_in(listing),
            _ => self.listing(&listing),
        }
    }

    /// A `Children` or `Deleted` listing this device fetched before, as summaries now place its
    /// blocks (`lies_in`): those it listed that are still there, then those whose summary is newer
    /// than the listing and puts them there (made or moved since, by this device online or
    /// pushed from the server, so in no listing it fetched). A block this device may no longer
    /// know of is left out.
    fn placed_in(&self, listing: Listing) -> Option<Vec<BlockSummary>> {
        let state = self.state.lock().unwrap();
        let listed = state.listings.get(&listing)?;
        let at = state.listed_at.get(&listing).copied().unwrap_or_default();
        // A block the server refused to make is kept only for its unsent row, not listed.
        let shown = |summary: &&BlockSummary| {
            lies_in(listing, summary) == Some(true)
                && summary.access.can_know_exists()
                && !state.unsent.get(&summary.id).is_some_and(|unsent| {
                    unsent.refused.is_some() && unsent.holds_creation_of(summary.id)
                })
        };
        let mut placed: Vec<BlockSummary> = listed
            .iter()
            .filter_map(|id| state.summaries.get(id))
            .filter(shown)
            .cloned()
            .collect();
        let there: Box<dyn Iterator<Item = &BlockSummary>> = match listing {
            Listing::Children(parent) => Box::new(
                (state.placed.get(&parent).into_iter().flatten())
                    .filter_map(|id| state.summaries.get(id)),
            ),
            _ => Box::new(state.summaries.values()),
        };
        let mut since: Vec<BlockSummary> = there
            .filter(|summary| summary.changed > at && !listed.contains(&summary.id))
            .filter(shown)
            .cloned()
            .collect();
        since.sort_by_key(|summary| summary.id);
        placed.extend(since);
        Some(placed)
    }

    /// A local account's answer to `listing` (`Peer::local`), from every summary it holds, in
    /// the order of block ids as a server's is: with no other member, it may see every block,
    /// and no settings are hidden from it to open. What blocks reference, and which the content
    /// of their parents left out, is in that content, which the peer reads (`Peer::listing`).
    pub fn local_listing(&self, listing: Listing) -> Vec<BlockSummary> {
        let state = self.state.lock().unwrap();
        let mut found: Vec<BlockSummary> = (state.summaries.values())
            .filter(|summary| lies_in(listing, summary) == Some(true))
            .cloned()
            .collect();
        found.sort_by_key(|summary| summary.id);
        found.dedup_by_key(|summary| summary.id);
        found
    }

    /// Of `objects`, those a local account's `block` does not hold yet (`grow`).
    pub fn unheld_objects(&self, block: Uuid, objects: &[Hash]) -> Vec<Hash> {
        let state = self.state.lock().unwrap();
        let held = state.objects.get(&block);
        let mut unheld: Vec<Hash> = objects
            .iter()
            .filter(|object| held.is_none_or(|held| !held.contains(object)))
            .copied()
            .collect();
        unheld.sort_unstable();
        unheld.dedup();
        unheld
    }

    /// A local account's `block` holds `objects` too, `bytes` of them in all: its `size` and
    /// the `tree_size` of it and of each block above it grow by that, as a server counts them
    /// (`size` the distinct objects the block holds, `tree_size` its own and its children's).
    pub fn grow(&self, block: Uuid, objects: &[Hash], bytes: u64) -> Result<(), StoreError> {
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            let held = state.objects.entry(block).or_default();
            for object in objects {
                if held.insert(*object) {
                    let key = ObjectKey {
                        block,
                        object: *object,
                    };
                    rows.push(row!(Table::Objects, &key, &()));
                }
            }
            if bytes > 0 {
                if let Some(mut summary) = state.summaries.get(&block).cloned() {
                    summary.size = summary.size.saturating_add(bytes);
                    state.keep(summary, &mut rows);
                }
                Self::add_to_tree(
                    &mut state,
                    Some(BlockParent::Block(block)),
                    bytes as i128,
                    &mut rows,
                );
            }
        }
        self.write(rows)
    }

    /// A local account's `block` holds `objects` for good (`be_block_protocol::Hold::Lasting`),
    /// which it is told no more once the hold is settled.
    pub fn hold_for_good(&self, block: Uuid, objects: &[Hash]) -> Result<(), StoreError> {
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            let held = state.for_good.entry(block).or_default();
            for object in objects.iter().filter(|object| held.insert(**object)) {
                let key = ObjectKey {
                    block,
                    object: *object,
                };
                rows.push(row!(Table::ForGood, &key, &()));
            }
        }
        self.write(rows)
    }

    /// What a local account's `block` holds for good, in the order of the hashes.
    pub fn held_for_good(&self, block: Uuid) -> Vec<Hash> {
        let state = self.state.lock().unwrap();
        let mut held: Vec<Hash> =
            (state.for_good.get(&block).into_iter().flatten().copied()).collect();
        held.sort_unstable();
        held
    }

    /// The history of a local account's `block` lists `commits` too, which its head reaches by no
    /// commit it has.
    pub fn keep_older(&self, block: Uuid, commits: &[CommitId]) -> Result<(), StoreError> {
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            let held = state.older.entry(block).or_default();
            for commit in commits.iter().filter(|commit| held.insert(**commit)) {
                let object = commit.hash();
                rows.push(row!(Table::Older, &ObjectKey { block, object }, &()));
            }
        }
        self.write(rows)
    }

    pub fn older(&self, block: Uuid) -> Vec<CommitId> {
        let state = self.state.lock().unwrap();
        (state.older.get(&block).into_iter().flatten().copied()).collect()
    }

    /// A local account's `block` moved from `from` to `to`: its `tree_size` leaves the blocks
    /// above where it was and joins those above where it is.
    pub fn carry_tree(
        &self,
        block: Uuid,
        from: Option<BlockParent>,
        to: BlockParent,
    ) -> Result<(), StoreError> {
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            let size = state
                .summaries
                .get(&block)
                .map_or(0, |summary| summary.tree_size) as i128;
            if size > 0 && from != Some(to) {
                Self::add_to_tree(&mut state, from, -size, &mut rows);
                Self::add_to_tree(&mut state, Some(to), size, &mut rows);
            }
        }
        self.write(rows)
    }

    /// Adds `bytes` to the `tree_size` of `at`'s block and of every block above it.
    fn add_to_tree(state: &mut State, at: Option<BlockParent>, bytes: i128, rows: &mut Vec<Row>) {
        let mut at = at.and_then(BlockParent::block);
        let mut seen = HashSet::new();
        while let Some(block) = at.filter(|block| seen.insert(*block)) {
            let Some(mut summary) = state.summaries.get(&block).cloned() else {
                break;
            };
            summary.tree_size =
                (summary.tree_size as i128 + bytes).clamp(0, u64::MAX as i128) as u64;
            at = summary.parent.and_then(BlockParent::block);
            state.keep(summary, rows);
        }
    }

    /// The newest sequence this device knows of: of a summary, or of a listing it read.
    pub fn newest_sequence(&self) -> u64 {
        newest(&self.state.lock().unwrap())
    }

    pub fn summary(&self, block: Uuid) -> Option<BlockSummary> {
        self.state.lock().unwrap().summaries.get(&block).cloned()
    }

    /// At most `most` of the blocks whose summary was kept or dropped since they were last
    /// taken: every block with a summary, as these refs open.
    pub fn take_touched(&self, most: usize) -> Vec<Uuid> {
        let mut state = self.state.lock().unwrap();
        let taken: Vec<Uuid> = state.touched.iter().take(most).copied().collect();
        for block in &taken {
            state.touched.remove(block);
        }
        taken
    }

    pub fn has_touched(&self) -> bool {
        !self.state.lock().unwrap().touched.is_empty()
    }

    /// How far this device keeps the summary of every block in the tree of `entry` it may view,
    /// None while it never listed the tree.
    pub fn listed_through(&self, entry: Uuid) -> Option<ListedThrough> {
        self.state
            .lock()
            .unwrap()
            .listed_through
            .get(&entry)
            .copied()
    }

    /// The entry points `set_listed_through` keeps a sequence of.
    pub fn listed_entries(&self) -> Vec<Uuid> {
        let state = self.state.lock().unwrap();
        state.listed_through.keys().copied().collect()
    }

    /// How many trees `listed_entries` names.
    pub fn listed_count(&self) -> usize {
        self.state.lock().unwrap().listed_through.len()
    }

    /// Keeps `through` as `listed_through` of `entry`, or with None forgets the tree. Written
    /// with the summaries kept before it, or after them, never first.
    pub fn set_listed_through(
        &self,
        entry: Uuid,
        through: Option<ListedThrough>,
    ) -> Result<(), StoreError> {
        {
            let mut state = self.state.lock().unwrap();
            let before = match through {
                Some(through) => state.listed_through.insert(entry, through),
                None => state.listed_through.remove(&entry),
            };
            if before == through {
                return Ok(());
            }
        }
        self.write(vec![match through {
            Some(through) => row!(Table::ListedThrough, &entry, &through),
            None => gone_row(Table::ListedThrough, &entry),
        }])
    }

    /// The server was restored from a backup and numbers its changes from there again: what it
    /// says of a block is news whatever number this device knew the block at, and no tree is
    /// known whole (`listed_through`).
    pub fn server_restored(&self) -> Result<(), StoreError> {
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            for (entry, _) in std::mem::take(&mut state.listed_through) {
                rows.push(gone_row(Table::ListedThrough, &entry));
            }
            for (listing, at) in &mut state.listed_at {
                *at = 0;
                rows.push(row!(Table::Listing, listing, at));
            }
            // Past every listing, so each still lists what lies in it now (`placed_in`).
            for (block, summary) in &mut state.summaries {
                summary.changed = 1;
                rows.push(row!(
                    Table::Summary,
                    &block,
                    &kept_as::<kept_rows::KeptSummary, _>(summary)
                ));
            }
        }
        self.write(rows)
    }

    /// Whether `block` was given a child since `head` that `references`, what it references now,
    /// lacks: added and dropped again before a seal, say. Only a head after `head` says that the
    /// child is deleted (`be_block_graph::Unplaced`), though it holds the same as `head`.
    pub fn leaves_out_a_new_child(
        &self,
        block: Uuid,
        head: Option<CommitId>,
        references: &[Uuid],
    ) -> bool {
        let state = self.state.lock().unwrap();
        let mut children = state
            .placed
            .get(&BlockParent::Block(block))
            .into_iter()
            .flatten();
        children.any(|child| {
            let unplaced = state.summaries.get(child).and_then(|child| child.unplaced);
            unplaced.is_some_and(|unplaced| unplaced.over.map(|over| state.replaced(over)) == head)
                && !references.contains(child)
        })
    }

    pub fn summaries(&self) -> Vec<BlockSummary> {
        self.state
            .lock()
            .unwrap()
            .summaries
            .values()
            .cloned()
            .collect()
    }

    /// Why `block` does not open: a row of it does not read, and nothing else has what it holds.
    pub fn unread(&self, block: Uuid) -> Option<Misread> {
        self.unread.lock().unwrap().why(block)
    }

    /// Fails as what is unread of `block` does (`unread`).
    pub fn check_reads(&self, block: Uuid) -> Result<(), StoreError> {
        self.unread(block).map_or(Ok(()), |why| Err(misread(why)))
    }

    /// Whether `block` does not open only for damage to its edits that no commit holds yet, which
    /// the person may discard (`goes`).
    pub fn edits_damaged(&self, block: Uuid) -> bool {
        let unread = self.unread.lock().unwrap();
        unread.edits.contains_key(&block) && !unread.blocks.contains_key(&block)
    }

    /// Where `block` lies, whose summary does not read (`unsummarized`): worked out once.
    pub fn place_unsummarized(&self, block: Uuid, place: BlockParent) {
        self.unread.lock().unwrap().places.insert(block, place);
    }

    /// The blocks whose summary does not read and no server can say again, with where each lies
    /// if what waits of it says so, or it was worked out before (`place_unsummarized`).
    pub fn unsummarized(&self) -> Vec<(Uuid, Option<BlockParent>)> {
        let (closed, places) = {
            let unread = self.unread.lock().unwrap();
            (unread.closed().collect::<Vec<_>>(), unread.places.clone())
        };
        let state = self.state.lock().unwrap();
        let served = !self.scope.server.is_empty();
        closed
            .into_iter()
            .filter(|block| !state.summaries.contains_key(block))
            .filter(|block| !served || state.summarized_here_alone(*block))
            .map(|block| {
                let set_aside = state.unsent.get(&block).into_iter();
                let ops = (set_aside.flat_map(|unsent| &unsent.ops))
                    .chain(state.outbox.of(block).map(|(_, op)| op));
                let place = ops.fold(places.get(&block).copied(), |place, op| match op {
                    Op::Create(creation) if creation.block == block => Some(creation.parent),
                    Op::Move(moving) => Some(moving.parent),
                    _ => place,
                });
                (block, place)
            })
            .collect()
    }

    /// Why a key an account with no server kept does not read, if one does not.
    pub fn unread_keys(&self) -> Option<Misread> {
        self.unread.lock().unwrap().keys
    }

    pub fn keys(&self) -> KeySet {
        let state = self.state.lock().unwrap();
        let mut wraps: Vec<_> = state.wraps.values().cloned().collect();
        wraps.sort_by_key(|(sequence, _)| *sequence);
        KeySet {
            keys: state.keys.values().copied().collect(),
            wrapped: wraps.into_iter().map(|(_, wrap)| wrap).collect(),
        }
    }

    pub fn add_keys(&self, set: &KeySet) -> Result<(), StoreError> {
        let mut batch = self.batch();
        batch.add_keys(set);
        batch.write()
    }

    /// The entries this device keeps of the access log of `block` (`KeptLog::steps`).
    pub fn kept_steps(&self, block: Uuid) -> Vec<be_block_keys::Step> {
        let state = self.state.lock().unwrap();
        let kept = state.logs.get(&block);
        kept.map(|kept| kept.steps.clone()).unwrap_or_default()
    }

    /// How far this device last checked each scope's access log (`KeptLog`).
    pub fn kept_logs(&self) -> Vec<(Uuid, KeptLog)> {
        self.state
            .lock()
            .unwrap()
            .logs
            .iter()
            .map(|(block, kept)| (*block, kept.clone()))
            .collect()
    }

    /// Notes the keys made with a block here (`Peer::new_log`) as made for none, as no server took
    /// the creation, and drops the log kept at its root, while it is still that root's. The
    /// keys stay, so what was set aside of it still reads, but the root they carry is pinned
    /// through them no more (`KeyBook::set_unmade`), across restarts. Never collected: a row
    /// for a block never made again names keys nothing else carries.
    pub fn unmade_root(&self, unmade: &Unmade) -> Result<(), StoreError> {
        let mut rows = Vec::new();
        // Under the lock, as `keep_log` writes a kept log, and dropped from memory only once
        // written, so a keep after it writes on from what the database holds.
        let mut state = self.state.lock().unwrap();
        let written = Self::unmaking(&state, unmade, &mut rows);
        self.write(rows)?;
        written(&mut state);
        Ok(())
    }

    /// The rows of `unmade_root`, and what it does to memory once they are written.
    fn unmaking(
        state: &State,
        unmade: &Unmade,
        rows: &mut Vec<Row>,
    ) -> impl FnOnce(&mut State) + use<> {
        let Unmade {
            block,
            root,
            minted,
            kept: carried,
        } = unmade;
        let block = *block;
        let log = state.logs.get(&block);
        let log = log.filter(|kept| Some(kept.head) == *root && kept.place == 0);
        let dropped = log.is_some();
        if let Some(kept) = log {
            rows.extend(kept_logs::removed(block, kept));
        }
        let keys = Self::unmade_with(state, block, minted, rows);
        let carried: HashSet<Uuid> = carried.iter().copied().collect();
        rows.extend(carried.iter().map(|key| gone_row(Table::Key, key)));
        let wraps = state.wraps.keys().filter(|(key, _)| carried.contains(key));
        rows.extend(wraps.map(|(key, wrapped_by)| {
            let at = WrapKey {
                key: *key,
                wrapped_by: *wrapped_by,
            };
            gone_row(Table::Wrap, &at)
        }));
        // Nothing is sealed under them any more: the block's key is the server's.
        let summary = state.summaries.get(&block);
        let summary = summary.filter(|held| held.key.is_some_and(|key| minted.contains(&key)));
        let summary = summary.map(|held| BlockSummary {
            key: None,
            ..held.clone()
        });
        if let Some(summary) = &summary {
            rows.push(row!(
                Table::Summary,
                &block,
                &kept_as::<kept_rows::KeptSummary, _>(summary)
            ));
        }
        move |state| {
            if dropped {
                state.logs.remove(&block);
            }
            state.unmade.insert(block, keys);
            state.keys.retain(|key, _| !carried.contains(key));
            state.wraps.retain(|(key, _), _| !carried.contains(key));
            if let Some(summary) = summary {
                state.keep(summary, &mut Vec::new());
            }
        }
    }

    /// The creation of `block` that waits or was set aside.
    pub fn creation(&self, block: Uuid) -> Option<Creation> {
        let state = self.state.lock().unwrap();
        let aside = state.unsent.get(&block).into_iter();
        let ops = aside.flat_map(|unsent| &unsent.ops);
        ops.chain(state.outbox.of(block).map(|(_, op)| op))
            .find_map(|op| match op {
                Op::Create(creation) if creation.block == block => Some(creation.clone()),
                _ => None,
            })
    }

    /// Notes `minted`, keys made here for `block`, as ones the server never took
    /// (`KeyBook::set_unmade`), across restarts.
    pub fn unmade_keys(&self, block: Uuid, minted: &[Uuid]) -> Result<(), StoreError> {
        let mut rows = Vec::new();
        let mut state = self.state.lock().unwrap();
        let keys = Self::unmade_with(&state, block, minted, &mut rows);
        self.write(rows)?;
        state.unmade.insert(block, keys);
        Ok(())
    }

    /// What is noted of `block`'s unmade keys with `minted`, its row in `rows` when that is more.
    fn unmade_with(state: &State, block: Uuid, minted: &[Uuid], rows: &mut Vec<Row>) -> Vec<Uuid> {
        let mut keys = state.unmade.get(&block).cloned().unwrap_or_default();
        let before = keys.len();
        for key in minted {
            if !keys.contains(key) {
                keys.push(*key);
            }
        }
        if keys.len() != before {
            rows.push(row!(
                Table::Unmade,
                &block,
                &kept_rows::KeptUnmade { keys: keys.clone() },
            ));
        }
        keys
    }

    /// The keys `unmade_root` noted, of every block.
    pub fn unmade(&self) -> Vec<Uuid> {
        self.state
            .lock()
            .unwrap()
            .unmade
            .values()
            .flatten()
            .copied()
            .collect()
    }

    /// Keeps `kept` as how far this device checked `block`'s log. A log that grew from the one
    /// kept writes its own row and the places it added alone (`kept_logs`), so keeping a log
    /// as it grows writes each entry once.
    ///
    /// The rows are written under the state's lock, and the log taken in memory only once they
    /// are: what a write adds rests on what the one before wrote, so two keeps never write out
    /// of order, and a write that fails leaves the log kept as it was, which the next keep
    /// writes on from.
    pub fn keep_log(&self, block: Uuid, kept: KeptLog) -> Result<(), StoreError> {
        let mut state = self.state.lock().unwrap();
        let old = state.logs.get(&block);
        if old == Some(&kept) {
            return Ok(());
        }
        self.write(kept_logs::rows(block, old, &kept))?;
        state.logs.insert(block, kept);
        Ok(())
    }

    /// The newest record of each verified contact this device has seen, which a record the
    /// server serves must not be older than (`contacts::contacts`).
    /// The head of `block`'s signed log this device last verified.
    pub fn log_head(&self, block: Uuid) -> Option<KeptLogHead> {
        self.state.lock().unwrap().log_heads.get(&block).cloned()
    }

    /// Keeps `head` as the newest verified head of `block`'s signed log, with `entries` of it,
    /// in one write, only while the head kept is still `checked`, the one `head` was proved to
    /// extend: answers false, keeping nothing, when another read or push moved it meanwhile, so
    /// a head checked against a stale one never replaces a newer one, nor a sibling of it.
    pub fn keep_entries(
        &self,
        block: Uuid,
        checked: Option<&KeptLogHead>,
        head: KeptLogHead,
        entries: Vec<be_block_protocol::LogEntry>,
    ) -> Result<bool, StoreError> {
        let mut state = self.state.lock().unwrap();
        let same = |kept: Option<&KeptLogHead>| kept.map(|kept| (kept.size, kept.root));
        if same(state.log_heads.get(&block)) != same(checked) {
            return Ok(false);
        }
        let mut rows = vec![row!(Table::LogHead, &block, &head)];
        let kept = state.log_entries.entry(block).or_default();
        for entry in entries {
            rows.push(log_entry_row(block, &entry));
            kept.insert(entry.seq, entry);
        }
        state.log_heads.insert(block, head);
        self.write(rows)?;
        Ok(true)
    }

    /// Takes the outbox's `sequences` out, keeping each of `refused` (entries of `block` the
    /// server refused) until let go, in one write.
    pub fn refuse_appends(
        &self,
        block: Uuid,
        sequences: &[u64],
        refused: Vec<RefusedEntry>,
    ) -> Result<(), StoreError> {
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            for sequence in sequences {
                if state.outbox.remove(sequence).is_some() {
                    rows.push(gone_row(Table::Outbox, &sequence));
                }
            }
            state.unsent_revision += 1;
            for entry in refused {
                let order = state.take();
                rows.push(row!(Table::NotAppended, &place_key(block, order), &entry));
                state
                    .not_appended
                    .entry(block)
                    .or_default()
                    .insert(order, entry);
            }
        }
        self.write(rows)
    }

    /// The entries of `block` this device appended that the server refused and the app has not
    /// let go, in the order they were refused.
    pub fn not_appended(&self, block: Uuid) -> Vec<RefusedEntry> {
        let state = self.state.lock().unwrap();
        state
            .not_appended
            .get(&block)
            .map(|held| held.values().cloned().collect())
            .unwrap_or_default()
    }

    /// The blocks with entries `not_appended` keeps.
    pub fn blocks_not_appended(&self) -> Vec<(Uuid, NotAppended)> {
        let state = self.state.lock().unwrap();
        let first = state.not_appended.iter().filter_map(|(block, held)| {
            let (_, refused) = held.first_key_value()?;
            let kept = NotAppended {
                count: held.len(),
                why: refused.why.clone(),
                since: held.values().map(|entry| entry.since).max()?,
            };
            Some((*block, kept))
        });
        first.collect()
    }

    /// Lets go of the refused entry `id` of `block`.
    pub fn let_go_refused(&self, block: Uuid, id: Uuid) -> Result<(), StoreError> {
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            if let Some(held) = state.not_appended.get_mut(&block) {
                held.retain(|order, entry| {
                    let keep = entry.id != id;
                    if !keep {
                        rows.push(gone_row(Table::NotAppended, &place_key(block, *order)));
                    }
                    keep
                });
                if held.is_empty() {
                    state.not_appended.remove(&block);
                }
                state.unsent_revision += 1;
            }
        }
        self.write(rows)
    }

    /// How many of `block`'s log redactions this device caught up with, none for a log it never
    /// read (`LogPage::redactions`).
    pub fn log_redactions(&self, block: Uuid) -> Option<u64> {
        self.state
            .lock()
            .unwrap()
            .log_redactions
            .get(&block)
            .copied()
    }

    pub fn set_log_redactions(&self, block: Uuid, redactions: u64) -> Result<(), StoreError> {
        let mut state = self.state.lock().unwrap();
        if state.log_redactions.insert(block, redactions) == Some(redactions) {
            return Ok(());
        }
        drop(state);
        self.write(vec![redactions_row(block, redactions)])
    }

    /// The lowerings this device appended to each log that no log it checked held yet, as
    /// `set_awaited` kept them (`KeyBook::appended`).
    pub fn awaited(&self) -> Vec<(Uuid, BTreeSet<[u8; 32]>)> {
        let state = self.state.lock().unwrap();
        state
            .awaited
            .iter()
            .map(|(log, entries)| (*log, entries.clone()))
            .collect()
    }

    /// Keeps `awaited` as the lowerings this device appended to `log` that no log it checked
    /// holds yet: none when empty.
    pub fn set_awaited(&self, log: Uuid, awaited: BTreeSet<[u8; 32]>) -> Result<(), StoreError> {
        let mut state = self.state.lock().unwrap();
        if state
            .awaited
            .get(&log)
            .map_or(awaited.is_empty(), |kept| *kept == awaited)
        {
            return Ok(());
        }
        self.write(vec![match awaited.is_empty() {
            false => {
                let entries = awaited.clone();
                row!(Table::Awaited, &log, &kept_rows::KeptAwaited { entries })
            }
            true => gone_row(Table::Awaited, &log),
        }])?;
        match awaited.is_empty() {
            false => state.awaited.insert(log, awaited),
            true => state.awaited.remove(&log),
        };
        Ok(())
    }

    /// The logs this device sent a lowering to whose answer never came, as `set_unsure` kept
    /// them (`KeyBook::sending`).
    pub fn unsure(&self) -> Vec<Uuid> {
        self.state.lock().unwrap().unsure.keys().copied().collect()
    }

    /// The ops that carried a lowering to `log` whose answer never came, in the order they were
    /// sent, as `set_unsure` kept them.
    pub fn unsent_lowerings(&self, log: Uuid) -> Vec<SentLowering> {
        self.state
            .lock()
            .unwrap()
            .unsure
            .get(&log)
            .cloned()
            .unwrap_or_default()
    }

    /// Keeps `log` as unsure, with the ops that carried a lowering to it whose answer never
    /// came (`unsent_lowerings`), or not unsure with none.
    pub fn set_unsure(
        &self,
        log: Uuid,
        unsent: Option<Vec<SentLowering>>,
    ) -> Result<(), StoreError> {
        let mut state = self.state.lock().unwrap();
        if state.unsure.get(&log) == unsent.as_ref() {
            return Ok(());
        }
        self.write(vec![match &unsent {
            Some(unsent) => {
                let sent = unsent.clone();
                row!(Table::Unsure, &log, &kept_rows::KeptUnsure { sent })
            }
            None => gone_row(Table::Unsure, &log),
        }])?;
        match unsent {
            Some(unsent) => state.unsure.insert(log, unsent),
            None => state.unsure.remove(&log),
        };
        Ok(())
    }

    /// The first fork of `block`'s signed log this device found, if any.
    pub fn log_fork(&self, block: Uuid) -> Option<LogFork> {
        self.state.lock().unwrap().log_forks.get(&block).cloned()
    }

    /// Keeps `fork` unless a fork of its block is kept already, or one is that holds no log
    /// and `fork` holds none either (`LogFork::holds`): whether it was kept. Written before it
    /// is held, so one the database refused is not answered as kept.
    pub fn found_fork(&self, fork: LogFork) -> Result<bool, StoreError> {
        // Held across the write, so two found at once write and keep the same one.
        let mut state = self.state.lock().unwrap();
        if let Some(kept) = state.log_forks.get(&fork.block)
            && (kept.holds || !fork.holds)
        {
            return Ok(false);
        }
        self.write(vec![row!(Table::LogForks, &fork.block, &fork)])?;
        state.log_forks.insert(fork.block, fork);
        Ok(true)
    }

    /// The blocks whose signed log this device verified a head of.
    pub fn logs_kept(&self) -> Vec<Uuid> {
        self.state
            .lock()
            .unwrap()
            .log_heads
            .keys()
            .copied()
            .collect()
    }

    /// The entry of `block`'s log this device kept at `seq`.
    /// Drops the payload of the entry of `block`'s log this device kept at `seq`, as the server
    /// redacted it: the entry as it is now (one a read since kept redacted already too), or none
    /// when this device kept nothing of it.
    pub fn log_entry_redacted(
        &self,
        block: Uuid,
        seq: u64,
    ) -> Result<Option<be_block_protocol::LogEntry>, StoreError> {
        let entry = {
            let mut state = self.state.lock().unwrap();
            let Some(entry) = state
                .log_entries
                .get_mut(&block)
                .and_then(|kept| kept.get_mut(&seq))
            else {
                return Ok(None);
            };
            if entry.payload.take().is_none() {
                return Ok(Some(entry.clone()));
            }
            entry.clone()
        };
        self.write(vec![log_entry_row(block, &entry)])?;
        Ok(Some(entry))
    }

    pub fn log_entry(&self, block: Uuid, seq: u64) -> Option<be_block_protocol::LogEntry> {
        let state = self.state.lock().unwrap();
        state.log_entries.get(&block)?.get(&seq).cloned()
    }

    /// The entries of `block`'s log this device kept, from `from`, at most `limit`, in order,
    /// stopping at the first it does not hold.
    pub fn log_entries(
        &self,
        block: Uuid,
        from: u64,
        limit: usize,
    ) -> Vec<be_block_protocol::LogEntry> {
        let state = self.state.lock().unwrap();
        let Some(kept) = state.log_entries.get(&block) else {
            return Vec::new();
        };
        kept.range(from..)
            .take(limit)
            .enumerate()
            .take_while(|(index, (seq, _))| **seq == from + *index as u64)
            .map(|(_, (_, entry))| entry.clone())
            .collect()
    }

    /// The last entries of `block`'s log this device kept, at most `limit`, in order, from after
    /// the last before them it does not hold.
    pub fn log_tail(&self, block: Uuid, limit: usize) -> Vec<be_block_protocol::LogEntry> {
        let state = self.state.lock().unwrap();
        let Some(kept) = state.log_entries.get(&block) else {
            return Vec::new();
        };
        let last = kept.last_key_value().map_or(0, |(seq, _)| *seq);
        let mut entries: Vec<_> = kept
            .iter()
            .rev()
            .take(limit)
            .enumerate()
            .take_while(|(index, (seq, _))| **seq + *index as u64 == last)
            .map(|(_, (_, entry))| entry.clone())
            .collect();
        entries.reverse();
        entries
    }

    pub fn contacts(&self) -> Vec<(Uuid, crate::contacts::OwnContact)> {
        self.state.lock().unwrap().contacts.contacts.clone()
    }

    pub fn set_contacts(
        &self,
        mut contacts: Vec<(Uuid, crate::contacts::OwnContact)>,
    ) -> Result<(), StoreError> {
        contacts.sort_by_key(|(account, _)| *account);
        let kept = {
            let mut state = self.state.lock().unwrap();
            if state.contacts.contacts == contacts {
                return Ok(());
            }
            state.contacts.contacts = contacts;
            state.contacts.clone()
        };
        self.write(vec![row!(Table::Contacts, &(), &kept)])
    }

    /// The accounts whose files came to this one (`Peer::former_accounts`).
    pub fn former(&self) -> Vec<(Uuid, FormerAccount)> {
        self.state.lock().unwrap().contacts.former.clone()
    }

    /// Whether `account` is one of `former`.
    pub fn is_former(&self, account: Uuid) -> bool {
        let state = self.state.lock().unwrap();
        (state.contacts.former.iter()).any(|(former, _)| *former == account)
    }

    pub fn set_former(&self, former: Vec<(Uuid, FormerAccount)>) -> Result<(), StoreError> {
        let kept = {
            let mut state = self.state.lock().unwrap();
            if state.contacts.former == former {
                return Ok(());
            }
            state.contacts.former = former;
            state.contacts.clone()
        };
        self.write(vec![row!(Table::Contacts, &(), &kept)])
    }

    /// The signing keys this device knows `account` by, oldest first.
    pub fn signers(&self, account: Uuid) -> Vec<KnownSigner> {
        self.state
            .lock()
            .unwrap()
            .signers
            .get(&account)
            .cloned()
            .unwrap_or_default()
    }

    pub fn contact_name(&self, account: Uuid) -> Option<String> {
        self.state
            .lock()
            .unwrap()
            .contact_names
            .iter()
            .find(|(named, _)| *named == account)
            .map(|(_, name)| name.clone())
    }

    pub fn set_contact_names(&self, mut names: Vec<(Uuid, String)>) -> Result<(), StoreError> {
        names.sort();
        {
            let mut state = self.state.lock().unwrap();
            if state.contact_names == names {
                return Ok(());
            }
            state.contact_names = names.clone();
        }
        self.write(vec![row!(Table::ContactNames, &(), &names)])
    }

    /// The newest name card `account` signed with `signing` that this device showed
    /// (`Peer::refresh_contacts`), which it shows over any older one a server serves. None when
    /// the card kept was opened with another key: a contact that took a new phrase is named by
    /// what its new key signs, whatever an old key dated its card.
    pub fn name_card(
        &self,
        account: Uuid,
        signing: &be_block_keys::SigningPublic,
    ) -> Option<be_block_keys::NameCard> {
        self.state
            .lock()
            .unwrap()
            .name_cards
            .get(&account)
            .filter(|(kept, _)| *kept == signing.0)
            .map(|(_, card)| card.clone())
    }

    /// Keeps `card`, which `signing` opened, as `account`'s newest shown name card, unless one
    /// `signing` opened dated as late or later is kept already.
    pub fn keep_name_card(
        &self,
        account: Uuid,
        signing: &be_block_keys::SigningPublic,
        card: be_block_keys::NameCard,
    ) -> Result<(), StoreError> {
        let kept = (signing.0, card);
        {
            let mut state = self.state.lock().unwrap();
            if let Some((key, held)) = state.name_cards.get(&account)
                && *key == signing.0
                && held.dated >= kept.1.dated
            {
                return Ok(());
            }
            state.name_cards.insert(account, kept.clone());
        }
        self.write(vec![row!(Table::NameCards, &account, &kept)])
    }

    /// Keeps `key` as one `account` signs with: verified once a contact's card or key change
    /// names it, which no later pin undoes. The newest verified key, last, is the account's
    /// current one; each older verified key is marked replaced as of `now`, the server's clock
    /// (`KnownSigner::replaced`). A key is never forgotten, so what an account signed before a
    /// new phrase still verifies, though not as its current key (`Peer::verify_authored`).
    pub fn add_signer(
        &self,
        account: Uuid,
        key: [u8; 32],
        verified: bool,
        now: Option<i64>,
    ) -> Result<(), StoreError> {
        let known = {
            let mut state = self.state.lock().unwrap();
            let known = state.signers.entry(account).or_default();
            // An existing key never moves: a stale card a server replays must not make an
            // old key the newest, which is the account's current one.
            match known.iter_mut().find(|known| known.key == key) {
                // A key a card or change names again is current again, past a broken chain: a
                // later break is timed afresh, not by this one.
                Some(found) if found.verified && verified && found.superseded => {
                    found.superseded = false;
                    found.replaced = None;
                }
                Some(found) if found.verified || !verified => return Ok(()),
                Some(found) => found.verified = true,
                None => known.push(KnownSigner {
                    key,
                    verified,
                    replaced: None,
                    superseded: false,
                }),
            }
            let current = known.iter().rposition(|known| known.verified);
            for (index, older) in known.iter_mut().enumerate() {
                if older.verified && Some(index) != current && older.replaced.is_none() {
                    older.replaced = now;
                }
            }
            known.clone()
        };
        self.write(vec![row!(
            Table::Signers,
            &account,
            &kept_rows::KeptSigners { known },
        )])
    }

    /// Takes every verified key of `account` as replaced, its newest too, as of `now`: its
    /// chain of key changes broke, so it signs with a key this device could not verify
    /// (`KnownSigner::superseded`).
    pub fn supersede_signers(&self, account: Uuid, now: Option<i64>) -> Result<(), StoreError> {
        let known = {
            let mut state = self.state.lock().unwrap();
            let Some(known) = state.signers.get_mut(&account) else {
                return Ok(());
            };
            let mut changed = false;
            for signer in known.iter_mut().filter(|signer| signer.verified) {
                if !signer.superseded {
                    signer.superseded = true;
                    signer.replaced = signer.replaced.or(now);
                    changed = true;
                }
            }
            if !changed {
                return Ok(());
            }
            known.clone()
        };
        self.write(vec![row!(
            Table::Signers,
            &account,
            &kept_rows::KeptSigners { known },
        )])
    }

    /// What the host keeps of an open block's local edits no journal holds yet, to give its
    /// replica again after the host stops (`OpenEdits`).
    pub fn open_edits(&self, block: Uuid) -> Option<OpenEdits> {
        self.state.lock().unwrap().open_edits.get(&block).cloned()
    }

    /// Whether `block` keeps open edits here (`open_edits`), without copying them.
    pub fn keeps_open_edits(&self, block: Uuid) -> bool {
        self.state.lock().unwrap().open_edits.contains_key(&block)
    }

    /// Whether `block`'s local edits were discarded, and the server has not said since that this
    /// account may edit it, or a replica may still hold them: none are kept for it
    /// (`keep_open_edits`).
    pub fn discarded(&self, block: Uuid) -> bool {
        self.state.lock().unwrap().discarded(block)
    }

    /// Every block whose local edits were discarded as access to it was lost, and that the server has
    /// not said since that this account may edit (`may_edit_again`).
    pub fn all_discarded(&self) -> Vec<Uuid> {
        self.state.lock().unwrap().dropped.iter().copied().collect()
    }

    /// The server answered that this account may edit `block` (a join's `may-edit`): its edits are
    /// kept again where they were discarded as access to it was lost (`discard`). A listing that
    /// says so is not enough, as it may be older than the access that lost it.
    pub fn may_edit_again(&self, block: Uuid) -> Result<(), StoreError> {
        if !self.state.lock().unwrap().dropped.remove(&block) {
            return Ok(());
        }
        self.write(vec![gone_row(Table::Dropped, &block)])
    }

    /// No replica holds what was discarded of `block` any more (`discard`).
    pub fn replica_gone(&self, block: Uuid) {
        self.state.lock().unwrap().letting_go.remove(&block);
    }

    /// Keeps what `kept` says of `block`'s open edits (all but its `edits`), with the sealed
    /// edits `added` by sequence and those of `gone` dropped, or, `replace`, with `added` alone;
    /// answering whether it did. It does not for a block whose local edits were discarded
    /// (`discard`) until the server says this account may edit it again
    /// (`may_edit_again`), as kept they would keep it from being forgotten; nor, unless
    /// `replace`, for a block that keeps no edits here (they were discarded, expired or
    /// forgotten since its replica last kept them), as only what changed would be kept and not
    /// what it builds on. Each edit is a row of its own, so keeping one more writes that one, and
    /// the edits kept already are neither copied nor compared.
    pub fn keep_open_edits(
        &self,
        block: Uuid,
        kept: OpenEdits,
        added: Vec<(u64, Vec<u8>)>,
        gone: Vec<u64>,
        replace: bool,
    ) -> Result<OpenEditsKept, StoreError> {
        let mut state = self.state.lock().unwrap();
        if state.discarded(block) {
            return Ok(OpenEditsKept::Discarded);
        }
        if !replace && !state.open_edits.contains_key(&block) {
            return Ok(OpenEditsKept::NothingKept);
        }
        let rest = OpenEdits {
            edits: Default::default(),
            ..kept
        };
        let mut rows = Vec::new();
        let mut created = false;
        let mut changed = false;
        let now = state.open_edits.entry(block).or_insert_with(|| {
            created = true;
            OpenEdits::default()
        });
        let dropped: Vec<u64> = match replace {
            true => now.edits.keys().copied().collect(),
            false => gone,
        };
        for sequence in dropped {
            if now.edits.remove(&sequence).is_some() {
                changed = true;
                rows.push(gone_row(Table::OpenEdit, &place_key(block, sequence)));
            }
        }
        for (sequence, sealed) in added {
            let edit = row!(Table::OpenEdit, &place_key(block, sequence), &sealed);
            rows.retain(|row: &Row| row.key != edit.key);
            rows.push(edit);
            if now.edits.get(&sequence) != Some(&sealed) {
                changed = true;
                now.edits.insert(sequence, sealed);
            }
        }
        let edits = std::mem::take(&mut now.edits);
        if created || *now != rest {
            changed = true;
            rows.push(row!(Table::OpenEdits, &block, &rest));
            *now = rest;
        }
        now.edits = edits;
        if changed {
            state.unsent_changed(block);
        }
        drop(state);
        self.write(rows)?;
        Ok(OpenEditsKept::Kept)
    }

    /// Moves `block`'s kept edits aside (`SetAside`), for a replica to open under a fresh origin.
    pub fn set_aside(&self, block: Uuid) -> Result<(), StoreError> {
        let mut state = self.state.lock().unwrap();
        let Some(kept) = state.open_edits.remove(&block) else {
            return Ok(());
        };
        state.unsent_changed(block);
        let mut rows = open_edit_rows_gone(block, &kept);
        rows.push(gone_row(Table::OpenEdits, &block));
        let place = state.take();
        let entry = SetAside {
            count: kept.edits.len(),
            kept: Some(kept),
        };
        rows.push(row!(Table::SetAside, &place_key(block, place), &entry));
        let aside = state.set_aside.entry(block).or_default();
        aside.insert(place, entry);
        drop(state);
        self.write(rows)
    }

    /// Whether `block` keeps edits here that may name a part no commit names yet: its kept
    /// edits (`OpenEdits`), edits set aside and not yet read, its journal's entries past the
    /// base, or what this build can not read (`holds_unread`). A collection leaves the block's
    /// unnamed parts alone while it does (`Peer::collect_unnamed`).
    pub fn keeps_edits(&self, block: Uuid) -> bool {
        let set_aside = |unread: &Unread| unread.set_aside.contains(&block);
        if self.unread(block).is_some() || set_aside(&self.unread.lock().unwrap()) {
            return true;
        }
        let state = self.state.lock().unwrap();
        state
            .open_edits
            .get(&block)
            .is_some_and(|kept| !kept.edits.is_empty() || !kept.carried.is_empty())
            || state
                .set_aside
                .get(&block)
                .is_some_and(|aside| aside.values().any(|aside| aside.kept.is_some()))
            || state
                .journals
                .get(&block)
                .is_some_and(|journal| !journal.entries.is_empty())
            || (state.outbox.of(block).map(|(_, op)| op))
                .chain(
                    state
                        .unsent
                        .get(&block)
                        .into_iter()
                        .flat_map(|unsent| &unsent.ops),
                )
                .any(|op| matches!(op, Op::Unread(_)))
    }

    /// The blocks holding edits this device made that no commit holds (`is_unsealed_here`), but
    /// for those that do not open (`unread`).
    pub(crate) fn unsealed_here(&self) -> Vec<Uuid> {
        let closed: HashSet<Uuid> = self.unread.lock().unwrap().closed().collect();
        let state = self.state.lock().unwrap();
        let blocks = (state.open_edits.keys()).chain(state.journals.keys());
        let mut blocks: Vec<Uuid> = blocks
            .filter(|block| !closed.contains(block) && state.is_unsealed_here(**block))
            .copied()
            .collect();
        blocks.sort_unstable();
        blocks.dedup();
        blocks
    }

    /// Whether `block` holds edits this device made that no commit holds: kept and not in the
    /// order yet, numbered here offline, or submitted under its origin and not sealed since.
    pub(crate) fn is_unsealed_here(&self, block: Uuid) -> bool {
        self.state.lock().unwrap().is_unsealed_here(block)
    }

    /// Every block's kept edits set aside, each by its place among them, the oldest first.
    pub fn set_aside_edits(&self) -> Vec<(Uuid, BTreeMap<u64, SetAside>)> {
        let state = self.state.lock().unwrap();
        state
            .set_aside
            .iter()
            .map(|(block, aside)| (*block, aside.clone()))
            .collect()
    }

    /// Leaves `block`'s edits set aside at `place` a tombstone, once they read and were told.
    pub fn tombstone_set_aside(&self, block: Uuid, place: u64) -> Result<(), StoreError> {
        let mut state = self.state.lock().unwrap();
        let Some(aside) = state.set_aside.get_mut(&block) else {
            return Ok(());
        };
        let Some(entry) = aside.get_mut(&place) else {
            return Ok(());
        };
        entry.kept = None;
        let mut rows = vec![row!(Table::SetAside, &place_key(block, place), &*entry)];
        SetAside::trim(block, aside, &mut rows);
        drop(state);
        self.write(rows)
    }

    /// The blocks the search indexer let go (`let_go`).
    pub fn let_go_blocks(&self) -> Vec<(Uuid, Option<ListedBlock>)> {
        let state = self.state.lock().unwrap();
        state
            .let_go
            .iter()
            .map(|(block, listed)| (*block, *listed))
            .collect()
    }

    /// Keeps `block` as one the search indexer let go, with what a catch-up listed of it: a
    /// listing kept before stays when this one has none.
    pub fn let_go(&self, block: Uuid, listed: Option<ListedBlock>) -> Result<(), StoreError> {
        let listed = {
            let mut state = self.state.lock().unwrap();
            let kept = state.let_go.get(&block).copied();
            let listed = listed.or(kept.flatten());
            if kept == Some(listed) {
                return Ok(());
            }
            state.let_go.insert(block, listed);
            listed
        };
        self.write(vec![row!(
            Table::LetGo,
            &block,
            &kept_rows::KeptLetGo { listed },
        )])
    }

    /// The thumbnail this device keeps for itself of `block`: the content it shows (its
    /// `source`) and the picture, sealed under one of the block's keys, read from the
    /// database. Showing it makes it the last to go when room is needed, across restarts too.
    pub fn local_thumbnail(&self, block: Uuid) -> Option<(Vec<u8>, Vec<u8>)> {
        // Under the lock throughout, so a forget, an eviction or a newer keep meanwhile is
        // neither undone nor overwritten by this show's row.
        let mut state = self.state.lock().unwrap();
        state.local_thumbnails_shown += 1;
        let shown = state.local_thumbnails_shown;
        let kept = state.local_thumbnails.get_mut(&block)?;
        kept.shown = shown;
        let kept = kept.clone();
        let sealed = self
            .backend
            .get(&self.scope, Table::LocalThumbnailPicture, &row_key(&block))
            .ok()
            .flatten();
        let Some(sealed) = sealed else {
            state.local_thumbnails.remove(&block);
            let _ = self.write(local_thumbnail_gone(block).to_vec());
            return None;
        };
        let _ = self.write(vec![row!(Table::LocalThumbnail, &block, &kept)]);
        Some((kept.source, sealed))
    }

    /// Keeps `sealed`, a picture of `block`'s content `source` sealed under one of its keys, as
    /// the thumbnail this device keeps for itself of it, in place of any before: those shown
    /// longest ago go first so all of this scope's stay within `LOCAL_THUMBNAIL_BYTES`.
    pub fn keep_local_thumbnail(
        &self,
        block: Uuid,
        source: Vec<u8>,
        sealed: Vec<u8>,
    ) -> Result<(), StoreError> {
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            // A newer build keeps one of it, with its picture: this one draws its own each time.
            let [kept, _] = local_thumbnail_gone(block);
            if self.unread.lock().unwrap().stays(&kept).is_some() {
                return Ok(());
            }
            state.local_thumbnails_shown += 1;
            let kept = LocalThumbnail {
                bytes: (source.len() + sealed.len()) as u64,
                source,
                shown: state.local_thumbnails_shown,
            };
            rows.push(row!(Table::LocalThumbnail, &block, &kept));
            rows.push(Row {
                table: Table::LocalThumbnailPicture,
                key: row_key(&block),
                value: Some(sealed),
            });
            state.local_thumbnails.insert(block, kept);
            let mut held: u64 = state.local_thumbnails.values().map(|kept| kept.bytes).sum();
            let limit = state
                .local_thumbnails_limit
                .unwrap_or(LOCAL_THUMBNAIL_BYTES);
            if held > limit {
                let mut oldest: Vec<(u64, Uuid, u64)> = state
                    .local_thumbnails
                    .iter()
                    .filter(|(kept, _)| **kept != block)
                    .map(|(kept, thumbnail)| (thumbnail.shown, *kept, thumbnail.bytes))
                    .collect();
                oldest.sort_unstable();
                for (_, gone, bytes) in oldest {
                    if held <= limit {
                        break;
                    }
                    held -= bytes;
                    state.local_thumbnails.remove(&gone);
                    rows.extend(local_thumbnail_gone(gone));
                }
            }
        }
        self.write(rows)
    }

    /// Holds the thumbnails this device keeps for itself to `bytes`, for tests.
    #[cfg(test)]
    pub(crate) fn limit_local_thumbnails(&self, bytes: u64) {
        self.state.lock().unwrap().local_thumbnails_limit = Some(bytes);
    }

    /// Forgets the thumbnail this device keeps for itself of `block`: its keys changed, or
    /// this account may no longer read it.
    pub fn forget_local_thumbnail(&self, block: Uuid) -> Result<(), StoreError> {
        if self
            .state
            .lock()
            .unwrap()
            .local_thumbnails
            .remove(&block)
            .is_none()
        {
            return Ok(());
        }
        self.write(local_thumbnail_gone(block).to_vec())
    }

    /// Forgets `block` as one the search indexer let go: it was read, or is no longer indexed.
    pub fn forget_let_go(&self, block: Uuid) -> Result<(), StoreError> {
        if self.state.lock().unwrap().let_go.remove(&block).is_none() {
            return Ok(());
        }
        self.write(vec![gone_row(Table::LetGo, &block)])
    }

    /// Puts `op` in the place of the operation waiting at `sequence`, of the same block (an
    /// `Unsealed` entry sealed), if one still waits there. Whether one did.
    pub fn replace_op(&self, sequence: u64, op: Op) -> Result<bool, StoreError> {
        let row = {
            let mut state = self.state.lock().unwrap();
            if state
                .outbox
                .get(&sequence)
                .is_none_or(|waiting| waiting.block() != op.block())
            {
                return Ok(false);
            }
            let row = outbox_row(sequence, &op);
            state.outbox.insert(sequence, op);
            row
        };
        self.write(vec![row])?;
        Ok(true)
    }

    pub fn push(&self, op: Op) -> Result<u64, StoreError> {
        let mut batch = self.batch();
        let sequence = batch.push(vec![op])[0];
        batch.write()?;
        Ok(sequence)
    }

    /// Queues a move. A block the server does not have is made where it was moved to last
    /// (`Peer::creation_now`), so a move of it that waits is replaced.
    pub fn push_move(&self, mut moving: Moving) -> Result<(), StoreError> {
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            let block = moving.block;
            let creating = state.outbox.of(block).any(|(_, op)| op.creates());
            let waiting = state.outbox.of(block).find_map(|(sequence, op)| match op {
                Op::Move(waiting) if creating => Some((*sequence, waiting.from)),
                _ => None,
            });
            if let Some((sequence, from)) = waiting {
                state.outbox.remove(&sequence);
                rows.push(gone_row(Table::Outbox, &sequence));
                moving.from = from;
            }
            let sequence = state.take();
            let op = Op::Move(moving);
            rows.push(outbox_row(sequence, &op));
            state.outbox.insert(sequence, op);
        }
        self.write(rows)
    }

    /// Keeps a sealed commit in the outbox. With `sealing`, the last sequence of the block's
    /// journal the commit holds, the journal notes the seal in the same write.
    /// Keeps a sealed commit in the outbox as the block's local head, answering its sequence:
    /// none for a block whose local edits were discarded (`discard`), checked as the
    /// discard checks, so a seal under way as the discard runs never reaches the outbox.
    /// Queues a commit this device sealed as the block's local head. Not when its local edits
    /// were discarded (`Pushed::Dropped`), nor when it goes on a commit sealed again since
    /// (`Pushed::OnReplaced`): it would never reach the server, and the caller seals it on the
    /// replacement (`replaced`).
    pub fn push_publish(&self, pending: Pending) -> Result<Pushed, StoreError> {
        let (block, head) = (pending.block, pending.commit);
        let (sequence, rows) = {
            let mut state = self.state.lock().unwrap();
            if state.discarded(block) {
                return Ok(Pushed::Dropped);
            }
            if pending
                .expected
                .iter()
                .chain(&pending.parents)
                .any(|commit| state.replaced.contains_key(commit))
            {
                return Ok(Pushed::OnReplaced);
            }
            let op = Op::Publish(pending);
            let sequence = state.take();
            state.rejected.remove(&head);
            let rows = vec![outbox_row(sequence, &op), row!(Table::Head, &block, &head)];
            state.outbox.insert(sequence, op);
            state.heads.insert(block, head);
            (sequence, rows)
        };
        self.write(rows)?;
        Ok(Pushed::Queued(sequence))
    }

    /// Forgets what replaced what of `block`'s commits (`replace_publishes`): its edits were
    /// discarded or it was forgotten, so no seal goes on them any more.
    fn forget_replaced(state: &mut State, block: Uuid, rows: &mut Vec<Row>) {
        rows.extend(state.replaced_gone(block));
        state.replaced.retain(|_, (of, _)| *of != block);
    }

    /// The commit sealed again in `commit`'s place, as often as it was, or `commit` itself
    /// (`replace_publishes`).
    pub fn replaced(&self, commit: CommitId) -> CommitId {
        self.state.lock().unwrap().replaced(commit)
    }

    /// The commits sealed again into `commit`, and into those, for a host whose replica kept
    /// them: they reach the server as it does.
    pub fn replaced_by(&self, commit: CommitId) -> Vec<CommitId> {
        let state = self.state.lock().unwrap();
        let mut found = vec![commit];
        let mut next = 0;
        while let Some(after) = found.get(next).copied() {
            next += 1;
            found.extend(
                state
                    .replaced
                    .iter()
                    .filter(|(_, (_, into))| *into == after)
                    .map(|(before, _)| *before),
            );
        }
        found.remove(0);
        found
    }

    /// The block's journal on this device, sealed.
    pub fn journal(&self, block: Uuid) -> Option<Journal> {
        let state = self.state.lock().unwrap();
        let journal = state.journals.get(&block)?;
        Some(Journal {
            tag: journal.head.tag,
            run: journal.head.run,
            base: journal.head.base.clone(),
            entries: journal.entries.values().cloned().collect(),
            lost: false,
        })
    }

    /// What this device has of the entries of `block`'s order the server numbered, sealed, newest
    /// first: its journal, and what its waiting commits keep (`InJournals::numbered`).
    pub fn numbered(&self, block: Uuid) -> Vec<Journal> {
        let mut journals: Vec<Journal> = self.journal(block).into_iter().collect();
        let state = self.state.lock().unwrap();
        let mut kept: Vec<Journal> = state
            .outbox
            .of(block)
            .filter_map(|(_, op)| match op {
                Op::Publish(pending) => Some(pending.journals.numbered.clone()),
                _ => None,
            })
            .flatten()
            .collect();
        kept.reverse();
        journals.extend(kept);
        journals
    }

    /// Whether this device numbered the entry `block`'s journal starts at (`JournalHead`).
    pub fn base_numbered_here(&self, block: Uuid) -> bool {
        let state = self.state.lock().unwrap();
        state
            .journals
            .get(&block)
            .is_some_and(|journal| journal.head.base_here)
    }

    /// The run the order of a block with no journal starts in.
    pub fn first_run(&self) -> be_block_commit::Run {
        self.state.lock().unwrap().first_run()
    }

    /// The name of the order this device numbers `block`'s entries in while offline
    /// (`JournalHead::own`). A block with no journal has no order a seal could be found in later:
    /// each answer is another name.
    pub fn own_order(&self, block: Uuid) -> u64 {
        let state = self.state.lock().unwrap();
        let journal = state.journals.get(&block);
        journal.map_or_else(order_name, |journal| journal.head.own)
    }

    fn journaled(state: &mut State, block: Uuid, tag: Hash) -> &mut Journaled {
        let run = state.first_run();
        state
            .journals
            .entry(block)
            .or_insert_with(|| Journaled::empty(tag, run))
    }

    /// Has the first entry kept of `block`'s order, which this device has none of, go on `head`.
    /// Written with that entry.
    pub fn begin_journal(&self, block: Uuid, head: Option<CommitId>) {
        let mut state = self.state.lock().unwrap();
        let held = Self::journaled(&mut state, block, Hash::from_bytes([0; 32]));
        held.head.base.commit = head;
    }

    /// Makes `change` to `block`'s journal and writes the rows it answers.
    fn write_journal(
        &self,
        block: Uuid,
        tag: Hash,
        change: impl FnOnce(&mut Journaled) -> Vec<Row>,
    ) -> Result<(), StoreError> {
        let _writing = self.writing_journal.lock().unwrap();
        self.write_journal_held(block, tag, change)
    }

    /// `write_journal` with another base: what it held of the server's order goes to the block's
    /// waiting commits (`keep_numbered`), in the same write.
    fn move_journal(
        &self,
        block: Uuid,
        tag: Hash,
        change: impl FnOnce(&mut Journaled) -> Vec<Row>,
    ) -> Result<(), StoreError> {
        let _writing = self.writing_journal.lock().unwrap();
        let kept = Self::keep_numbered(&mut self.state.lock().unwrap(), block);
        self.write_journal_held(block, tag, |journal| {
            let mut rows = change(journal);
            rows.extend(kept);
            rows
        })
    }

    /// Keeps the entries of `block`'s journal the server numbered, with the base they go on, with
    /// the newest commit that waits in its outbox, if any does: once the journal moves on, only a
    /// merge of that commit needs them. Kept once however often the journal comes back to them.
    fn keep_numbered(state: &mut State, block: Uuid) -> Option<Row> {
        let journal = state.journals.get(&block)?;
        if journal.head.base_here {
            return None;
        }
        let entries: Vec<JournalEntry> = journal
            .entries
            .values()
            .take_while(|entry| entry.received.is_some())
            .cloned()
            .collect();
        let last = entries.last()?.sequence;
        let numbered = Journal {
            tag: journal.head.tag,
            run: journal.head.run,
            base: journal.head.base.clone(),
            entries,
            lost: false,
        };
        let from = |journal: &Journal| (journal.tag, journal.run, journal.base.sequence);
        let mut newest = None;
        for (sequence, op) in state.outbox.of(block) {
            let Op::Publish(pending) = op else {
                continue;
            };
            if pending.journals.numbered.iter().any(|held| {
                from(held) == from(&numbered)
                    && held
                        .entries
                        .last()
                        .is_some_and(|held| held.sequence >= last)
            }) {
                return None;
            }
            newest = Some((*sequence, pending.clone()));
        }
        let (sequence, mut pending) = newest?;
        pending
            .journals
            .numbered
            .retain(|held| from(held) != from(&numbered));
        pending.journals.numbered.push(numbered);
        let op = Op::Publish(pending);
        let row = outbox_row(sequence, &op);
        state.outbox.insert(sequence, op);
        Some(row)
    }

    /// `write_journal`, while `writing_journal` is held.
    fn write_journal_held(
        &self,
        block: Uuid,
        tag: Hash,
        change: impl FnOnce(&mut Journaled) -> Vec<Row>,
    ) -> Result<(), StoreError> {
        let rows = change(Self::journaled(&mut self.state.lock().unwrap(), block, tag));
        self.write(rows)
    }

    /// Keeps entries the order numbered (sealed) past the journal's last, starting the journal
    /// over for another `tag`: neither its entries nor its session state read as that tag's.
    pub fn append_journal(
        &self,
        block: Uuid,
        tag: Hash,
        entries: Vec<JournalEntry>,
    ) -> Result<(), StoreError> {
        self.write_journal(block, tag, |journal| {
            Self::appended(journal, block, tag, entries)
        })
    }

    fn appended(
        journal: &mut Journaled,
        block: Uuid,
        tag: Hash,
        entries: Vec<JournalEntry>,
    ) -> Vec<Row> {
        let mut rows = Vec::new();
        if journal.head.tag != tag {
            for sequence in std::mem::take(&mut journal.entries).into_keys() {
                rows.push(gone_row(Table::JournalEntry, &place_key(block, sequence)));
            }
            journal.head.tag = tag;
            journal.head.base.state = Vec::new();
            journal.head.base.parts = Vec::new();
            journal.head.own = order_name();
        }
        for entry in entries {
            if entry.sequence <= journal.head.order.sequence {
                continue;
            }
            journal.head.order.sequence = entry.sequence;
            journal.head.order.barrier = journal.head.order.barrier.max(entry.floor);
            rows.push(row!(
                Table::JournalEntry,
                &place_key(block, entry.sequence),
                &entry,
            ));
            journal.entries.insert(entry.sequence, entry);
        }
        rows.push(base_row(block, &journal.head));
        rows
    }

    /// Numbers `submission` (its payload sealed) in this device's own order, as the server
    /// would, for a session kept offline, and keeps it: the entry every replica of the block on
    /// this device is to hear. One it fails to write is not numbered.
    pub fn number_offline(
        &self,
        block: Uuid,
        tag: Hash,
        submission: be_block_session::Submission,
    ) -> Result<JournalEntry, StoreError> {
        // A journal this device starts offline starts on the head it holds.
        if self.journal(block).is_none() {
            let base = JournalBase {
                commit: self.head(block),
                sequence: 0,
                state: Vec::new(),
                parts: Vec::new(),
            };
            self.rebase_journal(block, tag, self.first_run(), base)?;
        }
        let _writing = self.writing_journal.lock().unwrap();
        let entry = {
            let mut state = self.state.lock().unwrap();
            let journal = Self::journaled(&mut state, block, tag);
            let be_block_session::OpId { origin, counter } = submission.id;
            // Numbered before, as the server does: the entry it holds, not a second one.
            if let Some(held) = journal
                .entries
                .values()
                .find(|entry| entry.origin == origin && entry.counter == counter)
            {
                return Ok(held.clone());
            }
            // Numbered on a copy: `appended` keeps the entry and moves the order past it.
            let mut order = journal.head.order;
            let op = order.number(submission, None);
            JournalEntry {
                sequence: op.sequence,
                origin,
                counter,
                base: op.base,
                floor: op.floor,
                received: None,
                payload: op.payload,
            }
        };
        let numbered = vec![entry.clone()];
        self.write_journal_held(block, tag, |journal| {
            Self::appended(journal, block, tag, numbered)
        })?;
        Ok(entry)
    }

    /// Starts the journal from `base` (sealed) in `run`, as the server does: keeps the entries
    /// after it, and for another `tag` or order drops every entry. A base that goes back while
    /// nothing after the journal's own base was numbered starts the order afresh from it.
    pub fn rebase_journal(
        &self,
        block: Uuid,
        tag: Hash,
        run: be_block_commit::Run,
        base: JournalBase,
    ) -> Result<(), StoreError> {
        self.move_journal(block, tag, |journal| {
            let mut rows = Vec::new();
            let other = journal.head.tag != tag || journal.head.run.order != run.order;
            let order = journal.head.order;
            let goes_on = !other
                && (order.sequence > base.sequence.max(journal.head.base.sequence)
                    || base.sequence >= journal.head.base.sequence);
            if !goes_on {
                journal.head.order = be_block_session::Sequencer::starting(base.sequence);
                journal.head.own = order_name();
            }
            // On a base past what it heard, it numbers on from the base, or the replica that
            // sealed it would pass over the next entry as applied.
            journal.head.order.sequence = journal.head.order.sequence.max(base.sequence);
            let cut = match other {
                true => u64::MAX,
                false => base.sequence,
            };
            let dropped: Vec<u64> = journal.entries.range(..=cut).map(|(at, _)| *at).collect();
            // Its numbers are this device's from the first it gave, until it takes the server's
            // journal (`replace_journal`).
            let here = journal.head.base_here
                || dropped
                    .iter()
                    .any(|at| journal.entries[at].received.is_none());
            for sequence in dropped {
                journal.entries.remove(&sequence);
                rows.push(gone_row(Table::JournalEntry, &place_key(block, sequence)));
            }
            journal.head.tag = tag;
            journal.head.run = run;
            journal.head.base = base;
            journal.head.base_here = here;
            rows.push(base_row(block, &journal.head));
            rows
        })
    }

    /// Makes this device's journal `journal` (sealed), as the server holds it: its base, its
    /// entries and its order, whatever this device held before.
    pub fn replace_journal(&self, block: Uuid, journal: Journal) -> Result<(), StoreError> {
        self.move_journal(block, journal.tag, |held| {
            let mut rows = Vec::new();
            for sequence in std::mem::take(&mut held.entries).into_keys() {
                rows.push(gone_row(Table::JournalEntry, &place_key(block, sequence)));
            }
            let mut order = be_block_session::Sequencer::starting(journal.base.sequence);
            for entry in &journal.entries {
                order.sequence = order.sequence.max(entry.sequence);
                order.barrier = order.barrier.max(entry.floor);
            }
            held.head = JournalHead {
                tag: journal.tag,
                run: journal.run,
                base: journal.base,
                base_here: false,
                own: order_name(),
                order,
            };
            for entry in journal.entries {
                rows.push(row!(
                    Table::JournalEntry,
                    &place_key(block, entry.sequence),
                    &entry,
                ));
                held.entries.insert(entry.sequence, entry);
            }
            rows.push(base_row(block, &held.head));
            rows
        })
    }

    pub fn creating(&self, block: Uuid) -> bool {
        let state = self.state.lock().unwrap();
        state.outbox.of(block).any(|(_, op)| op.creates())
    }

    /// The parent record of the block's creation that waits or was set aside, signed here: what is
    /// made in it is judged by it, as no server has its log.
    pub fn creation_placement(&self, block: Uuid) -> Option<Vec<u8>> {
        let state = self.state.lock().unwrap();
        let aside = state.unsent.get(&block).into_iter();
        let ops = aside.flat_map(|unsent| &unsent.ops);
        ops.chain(state.outbox.of(block).map(|(_, op)| op))
            .find_map(|op| match op {
                Op::Create(creation) if creation.block == block => Some(creation.placement.clone()),
                _ => None,
            })
    }

    /// The blocks made in `block` whose creations are set aside, in the order of their ids.
    pub fn set_aside_in(&self, block: Uuid) -> Vec<Uuid> {
        let mut made: Vec<Uuid> = self.state.lock().unwrap().set_aside_in(block).collect();
        made.sort();
        made
    }

    /// The last move of `block` that waits in the outbox.
    pub fn waiting_move(&self, block: Uuid) -> Option<Moving> {
        let state = self.state.lock().unwrap();
        state.outbox.of(block).fold(None, |last, (_, op)| match op {
            Op::Move(moving) => Some(moving.clone()),
            _ => last,
        })
    }

    /// Whether the block's creation was set aside among the unsent edits, so the server does not
    /// have the block.
    pub fn creation_set_aside(&self, block: Uuid) -> bool {
        let state = self.state.lock().unwrap();
        state
            .unsent
            .get(&block)
            .is_some_and(|unsent| unsent.holds_creation_of(block))
    }

    /// Why the server does not have `block`, when its creation was refused and set aside: not
    /// when only an edit to a block the server has was.
    pub fn refused_creation(&self, block: Uuid) -> Option<Aside> {
        let state = self.state.lock().unwrap();
        state
            .unsent
            .get(&block)
            .filter(|unsent| unsent.holds_creation_of(block))
            .and_then(|unsent| unsent.refused)
    }

    pub fn outbox(&self) -> Vec<(u64, Op)> {
        let state = self.state.lock().unwrap();
        state
            .outbox
            .iter()
            .map(|(sequence, op)| (*sequence, op.clone()))
            .collect()
    }

    /// The first `most` operations waiting in the outbox, as `read` makes them out.
    pub fn outbox_front<T>(&self, most: usize, read: impl FnMut(&Op) -> T) -> Vec<T> {
        let state = self.state.lock().unwrap();
        state.outbox.values().take(most).map(read).collect()
    }

    /// The block of each creation and move waiting in the outbox, in order.
    pub fn placements(&self) -> Vec<Uuid> {
        let state = self.state.lock().unwrap();
        state
            .outbox
            .values()
            .filter_map(|op| match op {
                Op::Create(creation) => Some(creation.block),
                Op::Move(moving) => Some(moving.block),
                Op::Publish(_)
                | Op::Define(_)
                | Op::Hold(_)
                | Op::Append(_)
                | Op::Unsealed(_)
                | Op::Unread(_) => None,
            })
            .collect()
    }

    /// Where the server has `block` while a move of it is not taken, waiting in the outbox or set
    /// aside among the unsent: where its first came from. And where the last was to go.
    pub fn moved(&self, block: Uuid) -> Option<(Option<BlockParent>, BlockParent)> {
        let state = self.state.lock().unwrap();
        let aside = state.unsent.get(&block).into_iter();
        // What was set aside was made before what waits since.
        let moves = (aside.flat_map(|unsent| &unsent.ops))
            .chain(state.outbox.of(block).map(|(_, op)| op))
            .filter_map(|op| match op {
                Op::Move(moving) if moving.block == block => Some(moving),
                _ => None,
            });
        let mut moved = None;
        for moving in moves {
            let (from, _) = moved.unwrap_or((moving.from, moving.parent));
            moved = Some((from, moving.parent));
        }
        moved
    }

    /// The blocks whose moves wait in the outbox, each with where it came from (`moved`).
    pub fn moves(&self) -> HashMap<Uuid, Option<BlockParent>> {
        let state = self.state.lock().unwrap();
        let mut moves = HashMap::new();
        for op in state.outbox.values() {
            if let Op::Move(moving) = op {
                moves.entry(moving.block).or_insert(moving.from);
            }
        }
        moves
    }

    /// What `read` makes of the operations of `block` that wait, lent to it in order: it copies
    /// what it needs and stops where it may, as a block may have thousands. The refs are locked
    /// meanwhile.
    pub fn pending_for<T>(
        &self,
        block: Uuid,
        read: impl FnOnce(&mut dyn Iterator<Item = (u64, &Op)>) -> T,
    ) -> T {
        let state = self.state.lock().unwrap();
        let mut ops = state.outbox.of(block).map(|(sequence, op)| (*sequence, op));
        read(&mut ops)
    }

    /// Where each waiting operation is in the outbox, in order (`op`).
    pub fn outbox_sequences(&self) -> Vec<u64> {
        self.state
            .lock()
            .unwrap()
            .outbox
            .ops
            .keys()
            .copied()
            .collect()
    }

    /// The operation waiting at `sequence`, as it stands now: a commit sealed again
    /// (`replace_publishes`) keeps its place.
    pub fn op(&self, sequence: u64) -> Option<Op> {
        self.state.lock().unwrap().outbox.get(&sequence).cloned()
    }

    /// Puts commits of `block` sealed again (`Peer::reseal`, `Peer::restamp`) in the places of
    /// those they replace, `(sequence, was, now)` each, moves the local head to its replacement
    /// and keeps what replaced what (`moved`, `replaced`), in one write. Only while the outbox
    /// holds exactly the commits of the block that were read: a seal that landed meanwhile, on
    /// the head being replaced, would be left on a commit that never reaches the server. False
    /// then, and nothing is written, for the caller to read the outbox again. A seal on a
    /// replaced commit that comes after is refused (`push_publish`), to go on its replacement.
    pub fn replace_publishes(
        &self,
        block: Uuid,
        rewritten: Vec<(u64, CommitId, Pending)>,
        moved: &HashMap<CommitId, CommitId>,
    ) -> Result<bool, StoreError> {
        let mut rows = Vec::with_capacity(rewritten.len() + 1);
        {
            let mut state = self.state.lock().unwrap();
            let held: Vec<(u64, CommitId)> = state
                .outbox
                .of(block)
                .filter_map(|(sequence, op)| match op {
                    Op::Publish(pending) => Some((*sequence, pending.commit)),
                    _ => None,
                })
                .collect();
            let read: Vec<(u64, CommitId)> = rewritten
                .iter()
                .map(|(sequence, was, _)| (*sequence, *was))
                .collect();
            if held != read {
                return Ok(false);
            }
            for (sequence, _, pending) in rewritten {
                let op = Op::Publish(pending);
                rows.push(outbox_row(sequence, &op));
                state.outbox.insert(sequence, op);
            }
            if let Some(head) = state.heads.get(&block).and_then(|head| moved.get(head)) {
                let head = *head;
                rows.push(row!(Table::Head, &block, &head));
                state.heads.insert(block, head);
            }
            for (before, after) in moved {
                let before = *before;
                rows.push(row!(
                    Table::Replaced,
                    &ReplacedKey { block, before },
                    &kept_rows::KeptReplacement { by: *after },
                ));
                state.replaced.insert(before, (block, *after));
            }
        }
        self.write(rows)?;
        Ok(true)
    }

    pub fn holds(&self, sequence: u64) -> bool {
        self.state.lock().unwrap().outbox.contains_key(&sequence)
    }

    pub fn has_structural(&self, block: Uuid) -> bool {
        let state = self.state.lock().unwrap();
        state.outbox.of(block).any(|(_, op)| {
            !matches!(
                op,
                Op::Publish(_) | Op::Hold(_) | Op::Append(_) | Op::Unsealed(_)
            )
        })
    }

    pub fn below(&self, root: Uuid) -> HashSet<Uuid> {
        let state = self.state.lock().unwrap();
        let mut found = HashSet::new();
        let mut waiting = vec![root];
        while let Some(block) = waiting.pop() {
            let held = state.placed.get(&BlockParent::Block(block));
            waiting.extend(
                held.into_iter()
                    .flatten()
                    .filter(|held| found.insert(**held)),
            );
        }
        found
    }

    /// Notes that this device no longer knows every block of the trees `blocks` lie in
    /// (`listed_through`), as it is about to `forget` them.
    pub fn unlist(&self, blocks: &HashSet<Uuid>) -> Result<(), StoreError> {
        let entries: Vec<Uuid> = {
            let state = self.state.lock().unwrap();
            let mut above = HashSet::new();
            for block in blocks {
                let mut at = Some(*block);
                while let Some(block) = at.filter(|block| above.insert(*block)) {
                    let summary = state.summaries.get(&block);
                    at = summary.and_then(|summary| summary.parent?.block());
                }
            }
            let listed = state.listed_through.keys();
            listed
                .filter(|entry| above.contains(entry))
                .copied()
                .collect()
        };
        for entry in entries {
            self.set_listed_through(entry, None)?;
        }
        Ok(())
    }

    pub fn forget(&self, blocks: &HashSet<Uuid>) -> Result<usize, StoreError> {
        let mut rows = Vec::new();
        let forgotten = {
            let mut guard = self.state.lock().unwrap();
            let state = &mut *guard;
            let mut kept = state.holding_own();
            kept.extend(self.unread.lock().unwrap().closed());
            let gone: HashSet<Uuid> = blocks.difference(&kept).copied().collect();
            let about = |listing: &Listing| match listing {
                Listing::Children(BlockParent::Block(block))
                | Listing::Backrefs(block)
                | Listing::References(block)
                | Listing::OpenSettings(block) => gone.contains(block),
                _ => false,
            };
            for (listing, held) in state.listings.iter_mut() {
                let leaving: Vec<Uuid> = match about(listing) {
                    true => {
                        rows.push(gone_row(Table::Listing, listing));
                        std::mem::take(held).into_iter().collect()
                    }
                    false => gone.iter().copied().filter(|id| held.remove(id)).collect(),
                };
                for left in leaving {
                    rows.push(gone_row(Table::ListingEntry, &listing_entry(listing, left)));
                }
            }
            let places = state.places_to_make_in();
            for block in gone.difference(&places) {
                if state.drop_summary(*block) {
                    rows.push(gone_row(Table::Summary, &block));
                }
            }
            state.listings.retain(|listing, _| !about(listing));
            state.listed_at.retain(|listing, _| !about(listing));
            for block in &gone {
                announcements::forget(state, *block, &mut rows);
                Self::forget_replaced(state, *block, &mut rows);
                if state.journals.remove(block).is_some() {
                    rows.push(gone_row(Table::JournalBase, &block));
                }
                // A log's entries go, its head stays: a log served later still has to extend
                // what this device saw.
                for seq in state
                    .log_entries
                    .remove(block)
                    .unwrap_or_default()
                    .into_keys()
                {
                    rows.push(gone_row(Table::LogEntry, &place_key(*block, seq)));
                }
                if let Some(kept) = state.open_edits.get(block) {
                    rows.extend(open_edit_rows_gone(*block, kept));
                }
                state.unsent_changed(*block);
                if state.open_edits.remove(block).is_some() {
                    rows.push(gone_row(Table::OpenEdits, block));
                }
                let aside = state.set_aside.remove(block).unwrap_or_default();
                let aside = aside.into_keys().map(|place| place_key(*block, place));
                rows.extend(aside.map(|key| gone_row(Table::SetAside, &key)));
                for (table, held) in [
                    (Table::Head, &mut state.heads),
                    (Table::Remote, &mut state.remotes),
                    (Table::Held, &mut state.held),
                ] {
                    if held.remove(block).is_some() {
                        rows.push(gone_row(table, block));
                    }
                }
            }
            gone.len()
        };
        self.write(rows)?;
        Ok(forgotten)
    }

    pub fn has_pending(&self, block: Uuid) -> bool {
        let state = self.state.lock().unwrap();
        state.outbox.holds(block)
    }

    pub fn remove(&self, sequences: &[u64]) -> Result<(), StoreError> {
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            for sequence in sequences {
                if state.outbox.remove(sequence).is_some() {
                    rows.push(gone_row(Table::Outbox, &sequence));
                }
            }
        }
        self.write(rows)
    }

    pub fn counts(&self) -> PendingCounts {
        let state = self.state.lock().unwrap();
        let held = state
            .log_forks
            .iter()
            .filter(|(_, fork)| fork.holds)
            .flat_map(|(block, _)| state.outbox.of(*block))
            .filter(|(_, op)| matches!(op, Op::Append(_)))
            .count();
        PendingCounts {
            operations: state.outbox.len() - held,
            held,
            unsent: state.unsent.len(),
            unsent_revision: state.unsent_revision,
        }
    }

    pub fn move_to_unsent(
        &self,
        block: Uuid,
        since: i64,
        refused: Option<Aside>,
    ) -> Result<bool, StoreError> {
        self.put_aside(block, None, since, refused)
    }

    /// Sets the edit at `sequence` in the outbox, to a block the server has, aside among the
    /// unsent with every commit that goes on it, and nothing else of the block. A merge takes the
    /// waiting commits it brings in along: left, they would be merged the same way again. Its local head,
    /// if that is among them, falls back to the server's, so what is made next is not.
    pub fn set_edit_aside(
        &self,
        block: Uuid,
        sequence: u64,
        since: i64,
        why: Aside,
    ) -> Result<bool, StoreError> {
        self.put_aside(block, Some(sequence), since, Some(why))
    }

    /// Whether nothing of `block` is moved or let go of: it does not open, and for more than its
    /// damaged edits.
    fn held_as_is(&self, block: Uuid) -> bool {
        self.unread.lock().unwrap().blocks.contains_key(&block)
    }

    /// Sets what the outbox holds of `block` aside: all of it, or from the edit at `edit` on
    /// what goes on that (`set_edit_aside`). Whatever for, a commit set aside is not the block's
    /// local head: what opens it, or goes on rejoining, stands on what the server has or what
    /// still waits (`left_aside`). Nothing of a block that does not open for more than its damaged
    /// edits: what was set aside of it may be what does not read.
    fn put_aside(
        &self,
        block: Uuid,
        edit: Option<u64>,
        since: i64,
        refused: Option<Aside>,
    ) -> Result<bool, StoreError> {
        if self.held_as_is(block) {
            return Ok(false);
        }
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            let mut commits = match edit.and_then(|edit| state.outbox.get(&edit)) {
                Some(Op::Publish(pending)) => state.brought_in(block, pending.commit),
                _ => HashSet::new(),
            };
            let mut moved = Vec::new();
            // What was said in the log of a block the server has is refused on its own, where
            // the app shows it, as the drain comes to it (`refuse_appends`).
            let made_here = |op: &Op| op.creates() && op.block() == block;
            let logs_stay = refused.is_none()
                && !state.outbox.of(block).any(|(_, op)| made_here(op))
                && !state
                    .unsent
                    .get(&block)
                    .is_some_and(|unsent| unsent.holds_creation_of(block));
            for (sequence, op) in state.outbox.of(block) {
                // What a refused hold was to keep, a later commit may use: the commits after it
                // wait with it.
                let goes = match (edit, op) {
                    (None, Op::Append(_) | Op::Unsealed(_)) => !logs_stay,
                    (None, _) => true,
                    (Some(edit), _) if *sequence == edit => true,
                    (Some(edit), Op::Publish(pending)) => {
                        commits.contains(&pending.commit)
                            || pending.goes_on(&commits)
                            || (*sequence > edit
                                && matches!(state.outbox.get(&edit), Some(Op::Hold(_))))
                    }
                    _ => false,
                };
                if goes {
                    moved.push(*sequence);
                    if let Op::Publish(pending) = op {
                        commits.insert(pending.commit);
                    }
                }
            }
            if moved.is_empty() {
                return Ok(false);
            }
            // Its local edits were discarded: what it sealed before that and the server refused
            // since goes with them, rather than being set aside to be discarded again.
            if state.dropped.contains(&block) {
                for sequence in moved {
                    state.outbox.remove(&sequence);
                    rows.push(gone_row(Table::Outbox, &sequence));
                }
                drop(state);
                self.write(rows)?;
                return Ok(false);
            }
            let mut head = state.heads.get(&block).copied();
            let mut ops = Vec::new();
            for sequence in moved {
                ops.extend(state.outbox.remove(&sequence));
                rows.push(gone_row(Table::Outbox, &sequence));
            }
            // One the server has as someone else's is not made again by what was made here.
            if refused == Some(Aside::Refused(ErrorCode::BlockAlreadyExists)) {
                ops.retain(|op| !made_here(op));
            }
            // A block the server does not have is all here, so its head stays.
            let uncreated = ops.iter().any(made_here)
                || state
                    .unsent
                    .get(&block)
                    .is_some_and(|unsent| unsent.holds_creation_of(block));
            // A commit that does not read may be the head: it is not told which it was.
            let unread = ops.iter().any(|op| matches!(op, Op::Unread(_)));
            let falls_back =
                !uncreated && (unread || head.is_some_and(|head| commits.contains(&head)));
            if edit.is_some() && !falls_back {
                head = ops.iter().rev().find_map(|op| match op {
                    Op::Publish(pending) => Some(pending.commit),
                    _ => None,
                });
            }
            if falls_back {
                Self::head_falls_back(&mut state, block, &mut rows);
            }
            if ops.is_empty() {
                drop(state);
                self.write(rows)?;
                return Ok(false);
            }
            state.unsent_revision += 1;
            let unsent = state.unsent.entry(block).or_insert(Unsent {
                head,
                since,
                ops: Vec::new(),
                refused: None,
            });
            unsent.head = head.or(unsent.head);
            unsent.since = since;
            unsent.ops.extend(ops);
            // A later setting aside (what was made of it since) keeps why it was first refused.
            unsent.refused = refused.or(unsent.refused.take());
            rows.push(row!(Table::Unsent, &block, &*unsent));
        }
        self.write(rows)?;
        Ok(true)
    }

    pub fn is_unsent(&self, block: Uuid) -> bool {
        self.state.lock().unwrap().unsent.contains_key(&block)
    }

    /// Why the edit `pending` goes on was set aside, when it was refused or outdated, or
    /// withdrawn (`withdraw_numbered`): it goes aside with it (`set_edit_aside`).
    pub fn goes_on_refused(&self, pending: &Pending) -> Option<Aside> {
        let state = self.state.lock().unwrap();
        let withdrawn = pending
            .expected
            .iter()
            .chain(&pending.parents)
            .find_map(|commit| state.withdrawn.get(commit));
        if let Some(why) = withdrawn {
            return Some(*why);
        }
        let unsent = state.unsent.get(&pending.block)?;
        unsent
            .refused
            .filter(|_| pending.goes_on(&unsent.commits()))
    }

    /// The commits waiting in `block`'s outbox that a merge waiting there too brings in: the
    /// server takes each with its merge, and is not sent it by itself.
    pub fn merged_by_waiting(&self, block: Uuid) -> HashSet<CommitId> {
        let state = self.state.lock().unwrap();
        let brought: HashSet<CommitId> = state
            .outbox
            .merges_of(block)
            .flat_map(Pending::brings_in)
            .collect();
        match brought.is_empty() {
            true => brought,
            false => state.waiting_below(block, brought),
        }
    }

    /// Why an operation of `block` that waits (`Op::Unread`), or something else kept of it
    /// (`unread`), does not read, if one does not.
    pub fn holds_unread(&self, block: Uuid) -> Option<Misread> {
        let state = self.state.lock().unwrap();
        let waiting = state.outbox.of(block).filter_map(|(_, op)| op.misread());
        waiting.chain(self.unread(block)).max()
    }

    /// Whether the server said that it does not have `block`, whose creation waits.
    pub fn absent(&self, block: Uuid) -> bool {
        self.state.lock().unwrap().absent.contains(&block)
    }

    /// The server does not have `block`, whose creation waits with something damaged: what waits
    /// of it may be discarded (`goes`).
    pub fn found_absent(&self, block: Uuid) {
        let mut state = self.state.lock().unwrap();
        if state.absent.insert(block) {
            state.unsent_revision += 1;
        }
    }

    /// What the commit that waits at `sequence` holds is damaged, so it is never sent: it may be
    /// discarded with what was made since (`goes`).
    pub fn found_damaged(&self, sequence: u64) {
        let mut state = self.state.lock().unwrap();
        let Some(block) = state.outbox.get(&sequence).map(Op::block) else {
            return;
        };
        if (state.outbox.damaged.entry(block).or_default()).insert(sequence) {
            state.unsent_revision += 1;
        }
    }

    /// How often what waited of `block` was discarded since this device started.
    pub fn discards(&self, block: Uuid) -> u64 {
        let state = self.state.lock().unwrap();
        state.discards.get(&block).copied().unwrap_or_default()
    }

    /// What goes as the person discards what is damaged of each block something not sent is damaged
    /// of (`goes`), none for one that goes with another.
    pub fn stuck(&self) -> Vec<Vec<Goes>> {
        let state = self.state.lock().unwrap();
        let mut damaged: BTreeSet<Uuid> = state.outbox.damaged.keys().copied().collect();
        damaged.extend(self.unread.lock().unwrap().edits.keys());
        let mut stuck: Vec<Vec<Goes>> = damaged
            .into_iter()
            .map(|block| self.goes_with(&state, block, Some(Unsendable::Damaged)))
            .filter(|goes| !goes.is_empty())
            .collect();
        let under = stuck.iter().flat_map(|goes| &goes[1..]);
        let under: HashSet<Uuid> = under.map(|goes| goes.block).collect();
        stuck.retain(|goes| !under.contains(&goes[0].block));
        stuck
    }

    /// What goes as the person discards `block`, listed as not sent for `shown`
    /// (`UnsentBlock::refused`), each after the block it was made in: nothing where it is no longer
    /// unsent for that. Of a block whose creation was set aside, all of it, and what was made in it.
    ///
    /// For something damaged, that goes with what was changed since, as that goes on it, and every
    /// edit no commit holds: all but the entries of a log, which go on nothing, and a move made
    /// since a commit that is damaged. What waited before is
    /// still sent, and what was set aside stays: a block whose creation waits before it is made with
    /// that, where the person first made it if the damaged one is a move. Damage to the creation
    /// itself takes the whole block, but not before the server said that it does not have it
    /// (`absent`). What waits does not go while a newer build's change waits too, which that build
    /// sends. Nothing goes of a block that does not open for something
    /// else (`held_as_is`).
    pub fn goes(&self, block: Uuid, shown: Option<Unsendable>) -> Vec<Goes> {
        self.goes_with(&self.state.lock().unwrap(), block, shown)
    }

    fn goes_with(&self, state: &State, block: Uuid, shown: Option<Unsendable>) -> Vec<Goes> {
        let damaged = shown == Some(Unsendable::Damaged);
        let first = match shown {
            Some(Unsendable::Damaged) => self.damaged_goes(state, block),
            Some(Unsendable::Entries) => state.not_appended.contains_key(&block).then(|| Goes {
                block,
                entries: true,
                ..Goes::default()
            }),
            shown => {
                let why = state.unsent.get(&block).map(|unsent| unsent.refused);
                let still = why.map(|why| why.map(Unsendable::SetAside)) == Some(shown);
                still.then(|| self.aside_goes(state, block)).flatten()
            }
        };
        // What waits is known not to be on the server only where it was made in what is not, or the
        // server was asked.
        let nowhere = |made: Uuid, above: BlockParent| {
            state.outbox.of(made).any(|(_, op)| {
                let there = matches!(op, Op::Create(creation) if creation.parent == above);
                op.creates() && (there || state.absent.contains(&made))
            })
        };
        let mut goes = Vec::from_iter(first);
        let mut next = 0;
        while let Some(above) = goes.get(next) {
            next += 1;
            if !above.whole {
                continue;
            }
            let above = BlockParent::Block(above.block);
            let made = state.placed.get(&above).into_iter().flatten().copied();
            let mut made: Vec<Uuid> = made.collect();
            made.sort_unstable();
            goes.extend(made.into_iter().filter_map(|made| {
                match damaged && nowhere(made, above) {
                    true => self.whole_goes(state, made),
                    false => self.aside_goes(state, made).filter(|goes| goes.whole),
                }
            }));
        }
        goes
    }

    fn damaged_goes(&self, state: &State, block: Uuid) -> Option<Goes> {
        let edits = self.unread.lock().unwrap().edits.contains_key(&block);
        let first = (state.outbox.damaged.get(&block)).and_then(|damaged| damaged.first());
        let whole = self.whole_goes(state, block);
        let mut waiting = state.outbox.of(block);
        let making = waiting.any(|(at, op)| op.creates() && first.is_some_and(|first| at >= first));
        let first = first.filter(|_| whole.is_some() && (!making || state.absent.contains(&block)));
        if making && first.is_some() {
            return whole;
        }
        // Where the block is goes on no commit.
        let commit =
            first.is_some_and(|first| matches!(state.outbox.get(first), Some(Op::Publish(_))));
        let since = state.outbox.of(block).filter(|(sequence, op)| {
            first.is_some_and(|first| *sequence >= first)
                && !matches!(op, Op::Append(_) | Op::Unsealed(_))
                && !(commit && matches!(op, Op::Move(_)))
        });
        let goes = first.is_some() || edits && !self.held_as_is(block);
        goes.then(|| Goes {
            block,
            waits: since.map(|(sequence, _)| *sequence).collect(),
            edits: Some(Until::LetGo),
            ..Goes::default()
        })
    }

    /// All of `block`, which the server never had.
    fn whole_goes(&self, state: &State, block: Uuid) -> Option<Goes> {
        let mut waits = state.outbox.of(block);
        let newer = waits.any(|(_, op)| op.misread() == Some(Misread::Newer));
        (!newer && !self.held_as_is(block)).then(|| Goes {
            block,
            whole: true,
            waits: state.outbox.of(block).map(|(at, _)| *at).collect(),
            aside: true,
            entries: true,
            edits: Some(Until::LetGo),
        })
    }

    /// What was set aside of `block`. Set aside because this account lost access, its local edits
    /// go too: they can never reach the block, and kept they would keep it from being forgotten.
    fn aside_goes(&self, state: &State, block: Uuid) -> Option<Goes> {
        let unsent = state.unsent.get(&block);
        let unsent = unsent.filter(|_| !self.held_as_is(block))?;
        if unsent.holds_creation_of(block) {
            return self.whole_goes(state, block);
        }
        let lost = unsent.refused.is_none();
        let sealed = state.outbox.of(block);
        let sealed = sealed.filter(|(_, op)| lost && matches!(op, Op::Publish(_)));
        Some(Goes {
            block,
            whole: false,
            waits: sealed.map(|(sequence, _)| *sequence).collect(),
            aside: true,
            entries: true,
            edits: lost.then_some(Until::MayEdit),
        })
    }

    /// Discards `goes`, and lets go of what was made with those the server never had, `unmade`
    /// (`unmade_root`), in one write: memory changes only once that is done.
    pub fn discard(&self, goes: &[Goes], unmade: &[Unmade]) -> Result<(), StoreError> {
        let mut state = self.state.lock().unwrap();
        let mut unread = self.unread.lock().unwrap();
        let (mut rows, mut heads) = (Vec::new(), Vec::new());
        for gone in goes {
            let block = gone.block;
            rows.extend(gone.waits.iter().map(|at| gone_row(Table::Outbox, at)));
            if gone.aside {
                rows.push(gone_row(Table::Unsent, &block));
            }
            if let Some(held) = state.not_appended.get(&block).filter(|_| gone.entries) {
                let places = held.keys().map(|order| place_key(block, *order));
                rows.extend(places.map(|key| gone_row(Table::NotAppended, &key)));
            }
            if gone.aside || gone.edits.is_some() {
                rows.extend(state.replaced_gone(block));
            }
            if let Some(until) = gone.edits {
                rows.extend(state.unsealed_gone(block));
                // Edits alone go off the head, which stays.
                if gone.aside || !gone.waits.is_empty() {
                    // One whose making stays set aside is as that has it.
                    let aside = state.unsent.get(&block).filter(|_| !gone.aside);
                    let aside = aside.filter(|unsent| unsent.holds_creation_of(block));
                    let head = state.head_without(block, &gone.waits);
                    let head = head.or(aside.and_then(|unsent| unsent.head));
                    rows.push(match head {
                        Some(head) => row!(Table::Head, &block, &head),
                        None => gone_row(Table::Head, &block),
                    });
                    heads.push((block, head));
                }
                if let Until::MayEdit = until {
                    rows.push(row!(Table::Dropped, &block, &()));
                }
            }
        }
        let unmade: Vec<_> = (unmade.iter())
            .map(|unmade| Self::unmaking(&state, unmade, &mut rows))
            .collect();
        unread.spare(&mut rows)?;
        for gone in goes.iter().filter(|gone| gone.edits.is_some()) {
            let damaged = unread.edits.get(&gone.block);
            rows.extend(damaged.into_iter().flatten().cloned());
        }
        self.backend.write(&self.scope, rows)?;

        for gone in goes {
            let block = gone.block;
            for sequence in &gone.waits {
                state.outbox.remove(sequence);
            }
            if gone.aside {
                state.unsent.remove(&block);
            }
            if gone.entries {
                state.not_appended.remove(&block);
            }
            if gone.aside || gone.edits.is_some() {
                state.replaced.retain(|_, (of, _)| *of != block);
            }
            if let Some(until) = gone.edits {
                state.unsealed_go(block);
                match until {
                    Until::MayEdit => state.dropped.insert(block),
                    Until::LetGo => state.letting_go.insert(block),
                };
                *state.discards.entry(block).or_default() += 1;
                unread.edits_gone(block);
            }
            state.absent.remove(&block);
        }
        for (block, head) in heads {
            match head {
                Some(head) => state.heads.insert(block, head),
                None => state.heads.remove(&block),
            };
        }
        for written in unmade {
            written(&mut state);
        }
        state.unsent_revision += 1;
        Ok(())
    }

    /// Whether `commit` waits in `block`'s outbox and the server's journal holds every edit in it
    /// and in what it goes on there (`InJournals::journaled`).
    pub fn waits_journaled(&self, block: Uuid, commit: CommitId) -> bool {
        let state = self.state.lock().unwrap();
        let waiting = state.waiting_below(block, HashSet::from([commit]));
        waiting.contains(&commit) && state.all_journaled(block, &waiting)
    }

    /// Whether a commit set aside from `block` goes on another set aside with it.
    pub fn more_went_aside(&self, block: Uuid) -> bool {
        let state = self.state.lock().unwrap();
        state.unsent.get(&block).is_some_and(|unsent| {
            let commits = unsent.commits();
            unsent.ops.iter().any(|op| match op {
                Op::Publish(pending) => pending.goes_on(&commits),
                _ => false,
            })
        })
    }

    /// Takes `commit`, a seal or merge of `block` whose edits the server's journal holds
    /// (`InJournals::journaled`), or a blank, which holds none (`Pending::whole`), out of the outbox
    /// again with those that go on it, as the server
    /// refused it for good (`why`), answering whether it did. A merge takes along the waiting
    /// commits it brings in if the journal holds all of theirs. With anything else on it,
    /// whose edits may be on this device alone, all stay, to be set aside together.
    pub fn withdraw_numbered(
        &self,
        block: Uuid,
        commit: CommitId,
        why: Aside,
    ) -> Result<bool, StoreError> {
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            let mut commits = HashSet::from([commit]);
            let mut taken = Vec::new();
            let brought = state.brought_in(block, commit);
            if state.all_journaled(block, &brought) {
                commits.extend(brought);
            }
            for (sequence, op) in state.outbox.of(block) {
                let Op::Publish(pending) = op else {
                    continue;
                };
                if !commits.contains(&pending.commit) && !pending.goes_on(&commits) {
                    continue;
                }
                if !pending.journals.journaled && !pending.whole {
                    return Ok(false);
                }
                commits.insert(pending.commit);
                taken.push(*sequence);
            }
            // Taken back already, by whichever of its own publish and the drain heard first.
            if taken.is_empty() {
                return Ok(state.withdrawn.contains_key(&commit));
            }
            for sequence in taken {
                state.outbox.remove(&sequence);
                rows.push(gone_row(Table::Outbox, &sequence));
            }
            state
                .withdrawn
                .extend(commits.iter().map(|commit| (*commit, why)));
            let head = state.heads.get(&block);
            if head.is_some_and(|head| commits.contains(head)) {
                Self::head_falls_back(&mut state, block, &mut rows);
            }
        }
        self.write(rows)?;
        Ok(true)
    }

    /// Takes `commit` of `block`, which the server rejected for the head it has, out of the
    /// outbox, and the block's head back on `before`, or on what is left where that was taken back
    /// meanwhile. One that waits there no more, settled or set aside, stays as it is.
    pub fn withdraw(
        &self,
        block: Uuid,
        commit: CommitId,
        before: Option<CommitId>,
    ) -> Result<(), StoreError> {
        let mut rows = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            let waits = state.outbox.of(block).find_map(|(sequence, op)| match op {
                Op::Publish(pending) if pending.commit == commit => Some(*sequence),
                _ => None,
            });
            let Some(sequence) = waits else {
                return Ok(());
            };
            state.outbox.remove(&sequence);
            rows.push(gone_row(Table::Outbox, &sequence));
            state.rejected.insert(commit);
            if state.heads.get(&block) == Some(&commit) {
                match before.filter(|before| !state.taken_back(*before)) {
                    Some(before) => {
                        state.heads.insert(block, before);
                        rows.push(row!(Table::Head, &block, &before));
                    }
                    None => Self::head_falls_back(&mut state, block, &mut rows),
                }
            }
        }
        self.write(rows)
    }

    /// Whether `commit` was taken back from the outbox (`withdraw`, `withdraw_numbered`): the
    /// server does not have it, nor a commit that holds it.
    pub fn taken_back(&self, commit: CommitId) -> bool {
        self.state.lock().unwrap().taken_back(commit)
    }

    /// Whether `commit` was set aside from `block` (`put_aside`) or taken back (`taken_back`), and
    /// is not the block's head on this device any more.
    pub fn left_aside(&self, block: Uuid, commit: CommitId) -> bool {
        let state = self.state.lock().unwrap();
        state.heads.get(&block) != Some(&commit)
            && (state.taken_back(commit)
                || state
                    .unsent
                    .get(&block)
                    .is_some_and(|unsent| unsent.commits().contains(&commit)))
    }

    /// Whether the entries of `block`'s log wait: the server does not have it, or this account
    /// lost access to it.
    pub fn holds_log_back(&self, block: Uuid) -> bool {
        let state = self.state.lock().unwrap();
        state
            .unsent
            .get(&block)
            .is_some_and(|unsent| unsent.refused.is_none() || unsent.holds_creation_of(block))
    }

    /// Each block's making that no server took: what waits, and what is set aside.
    pub fn creations(&self) -> Vec<Creation> {
        let state = self.state.lock().unwrap();
        let unsent = state.unsent.values().flat_map(|unsent| &unsent.ops);
        (state.outbox.values().chain(unsent))
            .filter_map(|op| match op {
                Op::Create(creation) => Some(creation.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn unsent(&self) -> Vec<(Uuid, Unsent)> {
        let state = self.state.lock().unwrap();
        state
            .unsent
            .iter()
            .map(|(block, unsent)| (*block, unsent.clone()))
            .collect()
    }

    /// Puts what was set aside of `block` back in the outbox: whether anything was. Nothing of a
    /// block that does not open for more than its damaged edits (`put_aside`).
    pub fn restore_unsent(&self, block: Uuid) -> Result<bool, StoreError> {
        if self.held_as_is(block) {
            return Ok(false);
        }
        let rows = {
            let mut state = self.state.lock().unwrap();
            let Some(mut unsent) = state.unsent.remove(&block) else {
                return Ok(false);
            };
            state.unsent_revision += 1;
            let waiting = state.waiting(block);
            let mut rows = vec![gone_row(Table::Unsent, &block)];
            // What was made since of a block the server does not have goes behind its creation.
            if unsent.holds_creation_of(block) {
                let since: Vec<u64> = state.outbox.of(block).map(|(at, _)| *at).collect();
                for sequence in since {
                    unsent.ops.extend(state.outbox.remove(&sequence));
                    rows.push(gone_row(Table::Outbox, &sequence));
                }
            }
            for op in unsent.ops {
                let sequence = state.take();
                rows.push(outbox_row(sequence, &op));
                state.outbox.insert(sequence, op);
            }
            // What this device made since stays its head: what is restored waits beside it, to be
            // merged as the outbox drains.
            let since = state
                .heads
                .get(&block)
                .is_some_and(|head| waiting.contains(head));
            if let Some(head) = unsent.head.filter(|_| !since) {
                rows.push(row!(Table::Head, &block, &head));
                state.heads.insert(block, head);
            }
            rows
        };
        self.write(rows)?;
        Ok(true)
    }

    /// `block`'s local head is what is left of it (`State::head_without`).
    fn head_falls_back(state: &mut State, block: Uuid, rows: &mut Vec<Row>) {
        match state.head_without(block, &[]) {
            Some(remote) => {
                if state.heads.insert(block, remote) != Some(remote) {
                    rows.push(row!(Table::Head, &block, &remote));
                }
            }
            None => {
                if state.heads.remove(&block).is_some() {
                    rows.push(gone_row(Table::Head, &block));
                }
            }
        }
    }

    /// Whether announcements that were still to be sent are damaged.
    pub fn holds_unsent_notices(&self) -> bool {
        self.unread.lock().unwrap().notices > 0
    }

    /// Lets go of the damaged announcements, which the person was told of.
    pub fn let_unsent_notices_go(&self) -> Result<(), StoreError> {
        let mut unread = self.unread.lock().unwrap();
        let kept = unread.rows.entry(Table::Announcement).or_default();
        let damaged: Vec<Vec<u8>> = (kept.iter())
            .filter(|(_, alone)| **alone)
            .map(|(key, _)| key.clone())
            .collect();
        let gone = damaged.iter().map(|key| Row {
            table: Table::Announcement,
            key: key.clone(),
            value: None,
        });
        self.backend.write(&self.scope, gone.collect())?;
        for key in &damaged {
            kept.remove(key);
        }
        unread.notices = 0;
        Ok(())
    }
}

/// The most bytes of pictures the thumbnails a device keeps for itself hold
/// (`Refs::keep_local_thumbnail`).
pub const LOCAL_THUMBNAIL_BYTES: u64 = 64 * 1024 * 1024;

/// What this device keeps of a thumbnail it keeps for itself (`Table::LocalThumbnail`), its
/// picture apart (`Table::LocalThumbnailPicture`).
#[derive(Clone, Debug, be_wasm_schema::Schema)]
#[schema(unfrozen)]
struct LocalThumbnail {
    source: Vec<u8>,
    /// The bytes it holds, its picture's and its source's.
    bytes: u64,
    /// The count of shows it was last shown at (`State::local_thumbnails_shown`).
    shown: u64,
}

/// The rows that drop the thumbnail this device keeps for itself of `block`.
fn local_thumbnail_gone(block: Uuid) -> [Row; 2] {
    [Table::LocalThumbnail, Table::LocalThumbnailPicture].map(|table| gone_row(table, &block))
}

/// The key of a row keyed by a block and a place in what the block keeps there: its log's and
/// access log's (`Table::LogEntry`, `Table::LogPlace`), or the sequence of an edit, a journal entry,
/// an entry refused or edits set aside (`Table::OpenEdit`, `Table::JournalEntry`,
/// `Table::NotAppended`, `Table::SetAside`).
#[derive(be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
struct PlaceKey {
    block: Uuid,
    place: u64,
}

fn place_key(block: Uuid, place: u64) -> PlaceKey {
    PlaceKey { block, place }
}

/// The key of `Table::Objects`, `Table::ForGood` and `Table::Older`.
#[derive(be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
struct ObjectKey {
    block: Uuid,
    object: Hash,
}

/// The key of `Table::ListingEntry`.
#[derive(be_wasm_schema::Schema)]
#[schema(unfrozen)]
struct ListingEntryKey {
    listing: Listing,
    block: Uuid,
}

/// The key of `Table::Replaced`.
#[derive(be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
struct ReplacedKey {
    block: Uuid,
    before: CommitId,
}

/// The key of `Table::Wrap`.
#[derive(be_wasm_schema::Schema)]
#[schema(frozen, grows, gains_critical)]
struct WrapKey {
    key: Uuid,
    #[schema(with = kept_ops::KeptUnder)]
    wrapped_by: WrappedBy,
}

/// The key of `Table::Announcement`: `key` is the announcement's (`Made::key`).
#[derive(be_wasm_schema::Schema)]
#[schema(unfrozen)]
struct AnnouncementKey {
    block: Uuid,
    key: String,
}

/// The key of `Table::Unnamed`: `store` is the identity of the store the object is in.
#[derive(be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
struct UnnamedKey {
    object: Hash,
    store: Vec<u8>,
}

/// `key` as a row holds it: the fields of a message, one after another, `key` itself where it is
/// one and else its only field. So a `PlaceKey` begins with the key of a row keyed by its block
/// alone, by which `Refs::edits_wait` finds a block's rows; not a nil block's, as a message leaves
/// out a field that is zero.
fn row_key<K: Encode>(key: &K) -> Vec<u8> {
    let mut w = Writer::new();
    match K::WIRE {
        Wire::Message => key.encode(&mut w),
        _ => w.field(be_wasm_schema::Key::new(1), key),
    }
    .expect("a row's key always encodes");
    w.into_bytes()
}

/// The form this build keeps edits in, one more at each change of a type they are kept as
/// (`tests::a_change_of_how_edits_are_kept_raises_their_form`). Those types are not frozen, so
/// what does not read of them says by nothing else whether a newer build kept it, which reads it
/// again, or an older one, which no build does. So a field or case number that one of those types
/// had is never used again for another: an older build's edits would read as what they were not.
const EDITS_FORM: u64 = 3;

/// What a table of edits keeps in a row (`Table::holds_edits`), in whatever form (`EDITS_FORM`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, never_critical)]
struct InForm {
    form: u64,
    value: Vec<u8>,
}

/// A row of a table: its value in be-wasm-schema's format, in the form it says (`InForm`) where the
/// table holds edits. What a frozen table (`Table::is_frozen`) holds is frozen, as every later build is
/// to read it, or it does not compile.
macro_rules! row {
    ($table:expr, $key:expr, $value:expr $(,)?) => {
        $crate::refs::row_of::<{ $table.is_frozen() }, _, _>($table, $key, $value)
    };
}
use row;

fn row_of<const FROZEN: bool, K: Encode, T: Encode>(table: Table, key: &K, value: &T) -> Row {
    const {
        assert!(
            !FROZEN || (K::FROZEN && T::FROZEN),
            "every later build is to read what this table holds, so its types are frozen"
        );
    }
    let value = encode(value);
    Row {
        table,
        key: row_key(key),
        value: Some(match table.holds_edits() {
            true => encode(&InForm {
                form: EDITS_FORM,
                value,
            }),
            false => value,
        }),
    }
}

/// The row that says how many of `block`'s log redactions this device caught up with.
fn redactions_row(block: Uuid, seen: u64) -> Row {
    row!(
        Table::LogRedactions,
        &block,
        &kept_rows::KeptRedactions { seen },
    )
}

/// `value` as a table that keeps it as a `V` holds it.
fn kept_as<V: Via<T>, T>(value: &T) -> V {
    V::to(value).expect("a refs record always has its kept form")
}

/// The row of `op`, which waits at `sequence`.
fn outbox_row(sequence: u64, op: &Op) -> Row {
    row!(Table::Outbox, &sequence, &kept_as::<kept_ops::Waits, _>(op))
}

fn log_entry_row(block: Uuid, entry: &be_block_protocol::LogEntry) -> Row {
    let kept = kept_as::<kept_rows::KeptEntry, _>(entry);
    row!(Table::LogEntry, &place_key(block, entry.seq), &kept)
}

/// That `table` has no row keyed `key` any more.
fn gone_row<K: Encode>(table: Table, key: &K) -> Row {
    Row {
        table,
        key: row_key(key),
        value: None,
    }
}

/// The rows that drop the entries of `block`'s journal at `places`.
fn journal_entries_gone<'a>(block: Uuid, places: impl Iterator<Item = &'a u64>) -> Vec<Row> {
    places
        .map(|at| gone_row(Table::JournalEntry, &place_key(block, *at)))
        .collect()
}

/// The rows that drop each of `kept`'s edits, `block`'s.
fn open_edit_rows_gone(block: Uuid, kept: &OpenEdits) -> Vec<Row> {
    kept.edits
        .keys()
        .map(|sequence| gone_row(Table::OpenEdit, &place_key(block, *sequence)))
        .collect()
}

fn listing_entry(listing: &Listing, block: Uuid) -> ListingEntryKey {
    ListingEntryKey {
        listing: *listing,
        block,
    }
}

fn listing_entry_row(listing: &Listing, block: Uuid) -> Row {
    row!(Table::ListingEntry, &listing_entry(listing, block), &())
}

fn encode<T: Encode>(value: &T) -> Vec<u8> {
    be_wasm_schema::encode(value).expect("a refs record always encodes")
}

fn decode<T: for<'any> Decode<'any>>(bytes: &[u8]) -> Result<T, StoreError> {
    match bytes.is_empty() {
        true => Err(StoreError::Corrupt),
        false => Ok(be_wasm_schema::decode(bytes)?),
    }
}

/// What was kept as a `V` (`kept_as`).
fn decode_as<V: for<'any> Decode<'any> + Via<T>, T>(bytes: &[u8]) -> Result<T, StoreError> {
    Ok(decode::<V>(bytes)?.into_value()?)
}

/// `summary` with nothing defined that is new, where it is still as of `version`.
fn all_sent(summary: &BlockSummary, version: u64) -> Option<BlockSummary> {
    (summary.version == Some(version)).then(|| BlockSummary {
        version: None,
        ..summary.clone()
    })
}

/// Whether `summary`'s block lies in `listing`, where a summary says it: none names what
/// references a block. A deleted block keeps its parent, whose content names it no more, so the
/// server holds it there no longer (`BlockSummary::held`), unless this device put it there since.
pub(crate) fn lies_in(listing: Listing, summary: &BlockSummary) -> Option<bool> {
    match (listing, summary.parent) {
        (Listing::Children(under), parent) => Some(parent == Some(under)),
        (Listing::Deleted, Some(BlockParent::Block(_))) => {
            Some(!summary.held && summary.unplaced.is_none())
        }
        (Listing::Deleted, parent) => Some(parent == Some(BlockParent::Detached)),
        _ => None,
    }
}

fn newest(state: &State) -> u64 {
    let summaries = state.summaries.values().map(|summary| summary.changed);
    summaries
        .chain(state.listed_at.values().copied())
        .max()
        .unwrap_or_default()
}

/// What `Refs::push_publish` did with a sealed commit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Pushed {
    /// In the outbox at this sequence, and the block's local head.
    Queued(u64),
    /// The block's local edits were discarded: dropped, as if the discard had come first.
    Dropped,
    /// It goes on a commit sealed again since: not queued, to be sealed on its replacement.
    OnReplaced,
}

#[cfg(test)]
mod tests;
