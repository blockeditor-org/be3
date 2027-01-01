use std::fmt;

use be_lib_parts::{Hash, Manifest};
use be_wasm_schema::{Schema, Unknown, UnknownVariant};
use uuid::Uuid;

#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(frozen)]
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
#[schema(frozen)]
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
#[schema(frozen)]
pub enum CommitKind {
    Autosave,
    Bookmark(String),
    Merge,
    Import,
    Snapshot(String),
    /// One only a newer build knows, whose commit is read all the same.
    #[schema(unknown)]
    Other(UnknownVariant),
}

impl CommitKind {
    /// Whether the history keeps the commit however it is thinned. One of a kind this build does
    /// not know may be.
    pub fn is_pinned(&self) -> bool {
        matches!(self, Self::Bookmark(_) | Self::Other(_))
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(frozen)]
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
    /// The edits this commit and its history hold that were sent to the server's order and never
    /// answered, so that the order may hold them too: a merge with what does counts them once
    /// (`MergeBase::Replayed`). The store adds its parents' (`CommitStore::put`). One that adds
    /// edits here holds nothing else past its parent.
    #[schema(critical)]
    pub unanswered: Vec<Unanswered>,
    /// The head of the block's signed log its maker's device had verified as it made the
    /// commit, signed with the author's key, which a device reading the commit compares with
    /// its own (projects/be3/guides/blocks/keys.md, "Forks"). Sealed with the commit, so the server can
    /// neither change nor drop it, and signed, so no other member can make one up.
    pub log_through: Option<LogThrough>,
    /// What a newer build put in it that this one does not know, kept as it is sealed again under
    /// another key.
    #[schema(unknown)]
    pub rest: Unknown,
}

/// A head of a block's signed log (`Commit::log_through`): its size and Merkle root, and the
/// author's signature over them (`Statement::LogHead`).
#[derive(Clone, Debug, PartialEq, Eq, Schema)]
#[schema(frozen, gains_critical)]
pub struct LogThrough {
    pub size: u64,
    pub root: [u8; 32],
    pub signature: Vec<u8>,
}

/// Where in its session a seal stands (`Commit::sealed_through`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Schema)]
#[schema(frozen, gains_critical)]
pub struct SealedThrough {
    /// The run of the order that `sequence` counts in.
    pub run: Run,
    pub sequence: u64,
    /// Whether a device numbered that order offline, rather than the server. Such an order has a
    /// name of its own: another device, and the same one the next time it is offline, numbers
    /// other entries.
    pub offline: bool,
}

/// A run of an order of a block. The order's name says which entries its numbers count: an order
/// started over without what an earlier one numbered (entries of other formats, or ones that no
/// longer read) has a name of its own, and holds none of them. A later run of the same order
/// holds everything numbered in the earlier ones, and what no number says: a head merged in.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(frozen, gains_critical)]
pub struct Run {
    pub order: u64,
    pub number: u64,
}

impl Run {
    /// The run the server's order of a block starts in as it first numbers an entry of it, on
    /// `database`: a server restored from a backup runs on another, and numbers again what a
    /// device away may hold.
    pub fn first(database: Uuid) -> Self {
        Self {
            order: database.as_u64_pair().0,
            number: 0,
        }
    }
}

/// How far a commit holds the edits of one replica's origin that the server never answered
/// (`Commit::unanswered`). What the order numbered of that origin past what the commit counts
/// (`Commit::ordered`), through `through`, is in the commit already.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Schema)]
#[schema(frozen, gains_critical)]
pub struct Unanswered {
    /// The run of the server's order that would number them, or a later one.
    pub run: Run,
    pub origin: u64,
    /// The last of its local edits, as the entry sent with it says (`Submitted::through`): never
    /// one amid an entry, which is then neither held nor missing.
    pub through: u64,
}

/// What a history holds of the order the server numbers (`Commit::ordered`). A seal of it
/// holds the commit it goes on from and the order through its number, and nothing else: two
/// devices may start one order from different commits, as a head written beside the session
/// moves the block's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Schema)]
#[schema(frozen, gains_critical)]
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
            unanswered: Vec::new(),
            log_through: None,
            rest: Unknown::default(),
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

    pub fn with_unanswered(mut self, unanswered: Option<Unanswered>) -> Self {
        self.unanswered.extend(unanswered);
        self
    }

    /// What this commit itself holds of the server's order, for a seal of it.
    pub fn sealed(&self) -> Option<Ordered> {
        self.sealed_through
            .filter(|sealed| !sealed.offline)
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
