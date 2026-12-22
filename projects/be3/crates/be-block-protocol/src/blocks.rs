//! The blocks of the organization this connection opened.

use be_block_commit::CommitId;
use be_block_graph::Access;
use be_block_store::Hash;
use be_wasm_schema::Schema;
use serde::{Deserialize, Serialize};

use crate::{AccountId, BlockId, BlockSummary, Journal, OrganizationRole};

#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema, Serialize, Deserialize,
)]
#[schema(unfrozen, closed)]
pub enum PublishOutcome {
    /// The head moved to this commit.
    Published(CommitId),
    /// `expected` was not the head; this is.
    Rejected(Option<CommitId>),
}

/// The objects a commit holds besides itself, as a change from those its expected head holds: those
/// in `removed` go, then `added` join.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct ObjectChange {
    pub added: Vec<Hash>,
    pub removed: Vec<Hash>,
}

/// A reference that joins a list at `index` of the new list.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema, Serialize, Deserialize,
)]
#[schema(unfrozen)]
pub struct PlacedReference {
    pub index: u32,
    pub block: BlockId,
}

/// A commit's references as a change from its expected head's: those in `removed` go, then each of
/// `added`, in order, goes in at its index. A reference that moves is removed and added.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct ReferenceChange {
    pub removed: Vec<BlockId>,
    pub added: Vec<PlacedReference>,
}

/// A place in the order of an organization's changes: the changes after it are those with a larger
/// `changed`, or the same `changed` and a larger `block` (ids compared as bytes).
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema, Serialize, Deserialize,
)]
#[schema(unfrozen)]
pub struct ChangeCursor {
    pub changed: u64,
    pub block: BlockId,
}

/// A page of what changed in a tree after a cursor, oldest change first.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct ChangedPage {
    /// Blocks in the tree now that the caller may view and that changed.
    pub summaries: Vec<BlockSummary>,
    /// Blocks that moved (or were deleted for good) since, and are not in the tree now: ids only,
    /// for a reader to keep out of what it indexes.
    pub removed: Vec<BlockId>,
    /// Where the next page starts, when this one was full.
    pub next: Option<ChangeCursor>,
    /// The organization's change sequence when this page was made: the cursor of everything up to
    /// now, once the pages end.
    pub sequence: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct HistoryEntry {
    pub commit: CommitId,
    pub parents: Vec<CommitId>,
    pub time: i64,
    pub pinned: bool,
    /// The block's head when the history was read: read in the same step, so a publish that prunes
    /// the head before can't leave none marked.
    pub head: bool,
}

/// The summaries of the first blocks asked for that fit in a sixteenth of a frame, and as many of
/// the objects of their heads as fit in half a frame, in order; a client asks again for the rest.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct Contents {
    pub blocks: Vec<BlockSummary>,
    pub objects: Vec<Vec<u8>>,
    /// Each block's journal, in the order of `blocks`; none when it has nothing past its base.
    pub journals: Vec<Option<Journal>>,
}

/// A listing's blocks, and the organization's change sequence when the server read them: a block
/// that changes after the answer does so at a larger sequence (`BlockSummary::changed`).
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct Listed {
    pub sequence: u64,
    /// The listing's first blocks in the order of their ids (after `after`), as many as fit in an
    /// eighth of a frame and at least one.
    pub blocks: Vec<BlockSummary>,
    /// The listing's next blocks after those, as many ids as fit in a sixteenth of a frame: the ids
    /// are as of `sequence`, and a client reads their summaries with `Query::Blocks`, which are as
    /// of when it reads them.
    pub rest: Vec<BlockId>,
    /// The last block of the page when the listing goes on past it: a client lists again after it.
    pub next: Option<BlockId>,
}

#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct AccessEntry {
    pub account: AccountId,
    pub email: String,
    pub display_name: String,
    pub role: OrganizationRole,
    pub author: bool,
    pub granted: Option<Access>,
    pub inherited: Access,
    pub effective: Access,
    pub source: Option<BlockId>,
    pub contact: bool,
    pub waiting: bool,
    /// Their grant on the block came through a share link they opened.
    pub through_link: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct AccessList {
    pub entries: Vec<AccessEntry>,
    pub company: bool,
    pub set_inside: u32,
    /// The account whose device holds the lease of the block's live session now: who hosts it, for
    /// a hosted block. None when no one is in a session of it with edit access.
    pub host: Option<AccountId>,
    /// The account the block's owner offered it to, until that account accepts or the owner
    /// withdraws the offer (projects/be3/guides/blocks/keys.md, "Owner records").
    pub offered: Option<AccountId>,
}

/// An account that may view a block, with the name it gave the server (`Query::Names`): no more of
/// it than that.
#[derive(Clone, Debug, Eq, PartialEq, Schema, Serialize, Deserialize)]
#[schema(unfrozen)]
pub struct AccountName {
    pub account: AccountId,
    pub display_name: String,
}

/// A block offered to the caller (`Query::OwnerOffers`), and who offered it. Its name is sealed in
/// its metadata, which the caller reads once it has the block's keys, so the server has none to
/// give.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema, Serialize, Deserialize,
)]
#[schema(unfrozen)]
pub struct OwnerOffer {
    pub block: BlockId,
    pub from: AccountId,
}
