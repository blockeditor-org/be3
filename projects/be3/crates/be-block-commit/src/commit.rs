use std::fmt;

use be_block_store::Manifest;
use be_lib_parts::Hash;
use be_wasm_schema::Schema;
use uuid::Uuid;

#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct CommitId(Hash);

impl CommitId {
    pub const fn from_hash(hash: Hash) -> Self {
        Self(hash)
    }

    pub const fn hash(self) -> Hash {
        self.0
    }

    pub fn short(self) -> String {
        self.0.to_hex().chars().take(8).collect()
    }
}

impl fmt::Debug for CommitId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "CommitId({})", self.short())
    }
}

impl fmt::Display for CommitId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0.to_hex())
    }
}

#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct ChangeId(Uuid);

impl ChangeId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub const fn from_uuid(id: Uuid) -> Self {
        Self(id)
    }

    pub fn of_commit(id: CommitId) -> Self {
        let mut bytes = [0; 16];
        bytes.copy_from_slice(&id.hash().as_bytes()[..16]);
        Self(Uuid::from_bytes(bytes))
    }

    pub const fn uuid(self) -> Uuid {
        self.0
    }

    pub fn short(self) -> String {
        self.0.simple().to_string().chars().take(8).collect()
    }
}

impl Default for ChangeId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for ChangeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "ChangeId({})", self.short())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum CommitKind {
    Autosave,
    Bookmark(String),
    Merge,
    Import,
    Snapshot(String),
}

impl CommitKind {
    pub fn is_pinned(&self) -> bool {
        matches!(self, Self::Bookmark(_))
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Commit {
    pub parents: Vec<CommitId>,
    pub manifest: Manifest,
    pub author: Uuid,
    pub time: i64,
    pub kind: CommitKind,
    pub references: Vec<Uuid>,
    pub metadata: Vec<u8>,
    pub change: Option<ChangeId>,
    /// For a seal of a live session's lease holder: the last sequence number of the session's
    /// order it holds. What the order numbered past it while the commit was on its way replays
    /// on top of it (projects/be3/guides/blocks/client.md, The journal).
    pub sealed_through: Option<SealedThrough>,
    /// The most of the block's order, as the server numbered it, that this commit and its
    /// history hold: its own, for a seal of that order, and otherwise its parents'. It says so
    /// though the server thinned the seals below it. The store fills it in (`CommitStore::put`).
    pub ordered: Option<Ordered>,
    /// The head of the block's signed log its maker's device had verified as it made the
    /// commit, signed with the author's key, which a device reading the commit compares with
    /// its own (projects/be3/guides/blocks/keys.md, "Forks"). Sealed with the commit, so the server can
    /// neither change nor drop it, and signed, so no other member can make one up.
    pub log_through: Option<LogThrough>,
}

/// A head of a block's signed log (`Commit::log_through`): its size and Merkle root, and the
/// author's signature over them (`RecoverySecret::sign_log_head`).
#[derive(Clone, Debug, PartialEq, Eq, Schema)]
#[schema(unfrozen)]
pub struct LogThrough {
    pub size: u64,
    pub root: [u8; 32],
    pub signature: Vec<u8>,
}

/// Where in its session a seal stands (`Commit::sealed_through`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Schema)]
#[schema(unfrozen)]
pub struct SealedThrough {
    pub sequence: u64,
    /// The origin of the replica whose device numbered the order it counts, offline; none when
    /// the server did. Its sequence counts in that device's order alone: another device numbers
    /// other entries there.
    pub offline: Option<u64>,
    /// The run of the order that `sequence` counts in.
    pub run: Run,
}

/// A run of a block's order. The order's name says which entries its numbers count: an order
/// started over without what an earlier one numbered (entries of other formats, or ones that no
/// longer read) has a name of its own, and holds none of them. A later run of the same order
/// holds everything numbered in the earlier ones, and what no number says: a head merged in.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Run {
    /// The order's name, as the server's journal of the block says it, of the database it is
    /// numbered in; none where that is not known, and then nothing is held by number.
    pub order: Option<u64>,
    pub number: u64,
}

impl Run {
    /// The run a block's journal starts in as the server first numbers an entry of it.
    pub const FIRST: Run = Run {
        order: Some(0),
        number: 0,
    };
}

/// What a history holds of the order the server numbers (`Commit::ordered`). A seal of it
/// holds the commit it goes on from and the order through its number, and nothing else: two
/// devices may start one order from different commits, as a head written beside the session
/// moves the block's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Schema)]
#[schema(unfrozen)]
pub struct Ordered {
    pub run: Run,
    pub sequence: u64,
    /// The commit below the seals: the nearest that is no seal of the server's order.
    pub from: Option<CommitId>,
}

impl Ordered {
    /// How far through its order it is, which grows as the order does: its run's number, and
    /// its own in that run. A later run is taken to hold everything numbered in the earlier
    /// ones, which the server sees to (`journal::behind`). Counts of two orders say nothing of
    /// each other (`Run::order`).
    pub fn count(&self) -> (u64, u64) {
        (self.run.number, self.sequence)
    }
}

impl Commit {
    pub fn new(manifest: Manifest, author: Uuid, time: i64) -> Self {
        Self {
            parents: Vec::new(),
            manifest,
            author,
            time,
            kind: CommitKind::Autosave,
            references: Vec::new(),
            metadata: Vec::new(),
            change: None,
            sealed_through: None,
            ordered: None,
            log_through: None,
        }
    }

    pub fn with_log_through(mut self, log_through: Option<LogThrough>) -> Self {
        self.log_through = log_through;
        self
    }

    pub fn with_sealed_through(mut self, sealed: Option<SealedThrough>) -> Self {
        self.sealed_through = sealed;
        self
    }

    /// What this commit itself holds of the server's order, for a seal of it.
    pub fn sealed(&self) -> Option<Ordered> {
        self.sealed_through
            .filter(|sealed| sealed.offline.is_none() && sealed.run.order.is_some())
            .and(self.ordered)
    }

    pub fn change_id(&self, id: CommitId) -> ChangeId {
        self.change.unwrap_or_else(|| ChangeId::of_commit(id))
    }

    pub fn with_change(mut self, change: ChangeId) -> Self {
        self.change = Some(change);
        self
    }

    pub fn with_parent(mut self, parent: Option<CommitId>) -> Self {
        self.parents = parent.into_iter().collect();
        self
    }

    pub fn with_parents(mut self, parents: Vec<CommitId>) -> Self {
        self.parents = parents;
        self
    }

    pub fn with_kind(mut self, kind: CommitKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn with_metadata(mut self, metadata: Vec<u8>) -> Self {
        self.metadata = metadata;
        self
    }

    pub fn with_references(mut self, references: Vec<Uuid>) -> Self {
        self.references = references;
        self
    }
}
