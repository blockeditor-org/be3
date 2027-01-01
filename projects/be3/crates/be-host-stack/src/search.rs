//! Full-text search (projects/be3/guides/blocks/host.md, "Search"): each root block's search index, which the
//! devices that edit its tree write, and the searches the host and its apps ask for.
//!
//! **Indexing.** A head this device's session moved (`Host::status` while it owns the session)
//! queues its block (`Searching::dirty`), as do its import (`Searching::sealed`) and its going
//! under another root (`block_moved`), or under one at last (`release_held_back`). Each round of the worker's loop (`step`) takes the
//! queued blocks whose root it may edit, reads their documents' text with `search-text` and
//! the block's name from the mirror, and hands each
//! index one batch in a task (`write`), which applies it to the index's local head and seals
//! the commit into the outbox, so it is saved offline-first and published by the next drain;
//! two devices' batches meet as a diverged block and merge by parts. A root with no index gets
//! one, made under it and named by its `SEARCH_INDEX` metadata. A batch or settle whose write
//! fails is queued again; after `MAX_WRITE_FAILURES` in a row to one index, what it writes waits
//! for the next connection or a growing delay, searches say they are not complete, and the host
//! shows the error (`Searching::write_failed`).
//!
//! **Compacting while idle.** A batch's write compacts a few segments with it, none whose merge
//! reads more than `MERGE_BYTES`; the merges that cap leaves, however large, are made
//! while the host is idle (`compact_idle_indexes`) by the device that wrote the index's last
//! batch, one index at a time.
//!
//! **Searching.** `want` names the searches an owner shows. A search runs in a task over the
//! index of every root the account views in the open organization (`run`), reading only the
//! parts it needs; the loop then cuts each shown hit's snippet from its document's text
//! (`search-text` with its key), kept per document and head, and answers. A search runs again when an index it read moves.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    hash::{Hash as _, Hasher as _},
    ops::{Bound, Range},
    sync::{Arc, PoisonError},
    time::Duration,
};

use be_block_client::{ListedBlock, Peer, Write};
use be_block_commit::CommitId;
use be_block_content::{
    BlockContent, BlockMetadata, Misread, SEARCH_INDEX, be_block_model::BlockRef,
};
use be_block_graph::{Access, BlockParent, SEARCH_INDEX_TYPE};
use be_block_search_index::{AsyncRead, MERGE_BYTES, SavedParts, SearchIndexContent};
use be_block_store::{ObjectStore, PartWriter, Vault, Written};
use be_lib_parts::PartRef;
use be_lib_search::{Batch, DocId, Put, Query, Text};
use be_sdk_api::{Search, SearchHit, SearchResults};
use std::sync::Mutex;
use uuid::Uuid;

use crate::{
    Graph, Owner,
    graph::Query as GraphQuery,
    pace::Pace,
    replicas::Replicas,
    worker::{Shared, Store, Tasks},
};

/// How often in a row a commit that cannot be read holds a catch-up's watermark back before it
/// is let go (a history collected under the head it was listed at never reads): kept on this
/// device (`Peer::let_go`) and read again when each later catch-up starts, until it is read.
const MAX_READ_FAILURES: u8 = 3;
/// Writes to an index that may fail in a row (`Unwritten::Failed`) before its batches and
/// settles are set aside (`Searching::failing`).
const MAX_WRITE_FAILURES: u32 = 3;
/// How long the first batches set aside for an index wait before they are tried again, if no
/// connection comes first; each time in a row doubles it, up to `FAILING_MOST`.
const FAILING_FIRST: Duration = Duration::from_secs(30);
const FAILING_MOST: Duration = Duration::from_secs(300);

/// Hits a search reads from each index, the best first: at first, and where too few of them are of
/// what it asks for. Fewer in tests, which then write few blocks to have more hits than it reads.
const HITS: usize = 50;
const HITS_MOST: usize = if cfg!(test) { 100 } else { 400 };

/// Hits a search answers with a snippet.
const SHOWN: usize = 20;

/// The most of a document's text the index takes, in bytes: a larger one is indexed by its
/// start.
pub(crate) const MAX_TEXT: usize = 1 << 20;

/// Texts kept for snippets, by document and head, before they are all let go.
const TEXTS: usize = 256;
/// How many queued blocks a round of indexing looks at, and how many at once the mirror is asked
/// to place: it lets go of those once they are indexed, so all of a long queue would be asked for
/// again a block at a time.
pub(crate) const LOOKED_AT: usize = 64;

/// How many blocks, and how many bytes of their text, are gathered at most before they are
/// written to their index: each write is a commit of it, whatever it holds.
const GATHERED: usize = 64;
const GATHERED_TEXT: usize = 1 << 20;

/// Whether `asked` is of what content says, not only of blocks by name.
fn of_content(asked: &Search) -> bool {
    !asked.text.trim().is_empty()
}

#[derive(Clone, Debug)]
struct Found {
    block: Uuid,
    key: String,
    score: f64,
    commit: be_lib_search::Commit,
}

/// Puts the best of `found` first, and among equals the newest change, then by name
/// (`Names::by_name`).
fn rank(found: &mut [Found], names: &crate::names::Names) {
    found.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then(b.commit.time.cmp(&a.commit.time))
            .then_with(|| names.by_name(a.block, b.block))
            .then_with(|| a.key.cmp(&b.key))
    });
}

struct Answer {
    /// The heads of the indexes it read (`heads`).
    read: u64,
    found: Vec<Found>,
    /// `SearchResults::unread`.
    unread: bool,
    /// What readers see: the snippets cut for `found`, or, until they are (`cut`), for the
    /// answer before it, so a search running again never shows no hits meanwhile.
    shown: Option<SearchResults>,
    /// Whether `shown` is cut from `found`.
    cut: bool,
    /// A hit it found is one the mirror has not listed yet, so `shown` leaves it out until it
    /// does: shown again then (`missing`), and not complete meanwhile.
    unlisted: bool,
    /// Which run of its search found it (`Searching::runs`), so snippets cut for one run are
    /// never shown for a later one.
    run: u64,
    /// An index it read changed (`forget_answers`): it runs again, `shown` kept until then.
    stale: bool,
    /// The graph's revision and the names' when it was shown: it is shown again once either moves.
    missing: Option<(u64, u64)>,
    /// The graph's revision when it was found without reading every index at the head it is
    /// kept for (an index that did not load, or a newer head that could not be told apart
    /// offline): it runs again once the graph moves, as a reconnect does, not every pass.
    retry: Option<u64>,
}

/// What `wants_index` was worked out at: the graph revision, the sizes of the sets that decide
/// it, and whether the device is connected.
#[derive(Clone, Copy, PartialEq)]
struct WantKey {
    graph: u64,
    creating: usize,
    named: usize,
    failed: usize,
    given_up: usize,
    caught_up: usize,
    catching: usize,
    confirming: usize,
    settle: usize,
    connected: bool,
}

/// A define that was sent: where it is on its way to the files pane's size.
#[derive(Clone, Copy)]
struct Confirm {
    /// The root was read again once the define was sent.
    read: bool,
    /// `Shared::drains` when it was defined: a drain finished after it has sent what it could.
    drains: u64,
}

impl Settle {
    /// The sequence the index has seen every change up to.
    #[cfg(test)]
    pub(crate) fn sequence(&self) -> u64 {
        self.sequence
    }

    /// The blocks that left its tree.
    #[cfg(test)]
    pub(crate) fn left(&self) -> &[Uuid] {
        &self.left
    }
}

/// What an index is to be given once the blocks a catch-up queued are indexed: the sequence it
/// has now seen every change up to, and the blocks that left its tree.
#[derive(Default)]
pub(crate) struct Settle {
    sequence: u64,
    left: Vec<Uuid>,
    /// The blocks the catch-up queued: the watermark moves only once each is indexed, or the
    /// next catch-up, from the old one, lists them again.
    blocks: BTreeSet<Uuid>,
}

/// Blocks read for an index, a round each, and not yet written to it.
#[derive(Default)]
struct Gathered {
    batch: Batch,
    blocks: Vec<Uuid>,
    /// Those of `blocks` read whole, to be read whole again if they are not written.
    whole: Vec<Uuid>,
}

impl Gathered {
    fn full(&self) -> bool {
        let texts = self.batch.put.iter().filter_map(|put| put.text.as_ref());
        self.blocks.len() >= GATHERED
            || texts.map(|text| text.body.len()).sum::<usize>() >= GATHERED_TEXT
    }
}

/// An index as the rounds that look blocks up in it read it.
struct Reading {
    index: Uuid,
    head: CommitId,
    content: SearchIndexContent,
    table: be_lib_search::Table,
}

/// What the worker keeps for search, in `Shared::search`.
#[derive(Default)]
pub struct Searching {
    /// Blocks whose text their root's index has yet to take.
    dirty: BTreeSet<Uuid>,
    /// The last of `dirty` a round looked at (`look`).
    looked_to: Uuid,
    /// The places of entries of each block's log the server redacted since the block was last
    /// indexed: their documents go (`log_puts`).
    redacted: HashMap<Uuid, BTreeSet<u64>>,
    /// The index the last round read, for the next while its head stands and blocks are queued.
    reading: Option<Reading>,
    /// By index: what a round adds to while more waits for that index, and the round after the
    /// last writes.
    gathered: BTreeMap<Uuid, Gathered>,
    /// Indexes a batch is being written to.
    writing: HashSet<Uuid>,
    /// Roots whose index this device made, until their metadata names it.
    creating: HashMap<Uuid, Uuid>,
    /// Indexes made and not yet named in their root's metadata (`name_indexes`).
    made: Vec<(Uuid, Uuid)>,
    /// How many of `made` wait for the server to take them.
    pub(crate) untaken: usize,
    /// Blocks that `Query::Tree` named, for the indexer to read where the mirror does not.
    caught: HashMap<Uuid, ListedBlock>,
    /// Roots whose catch-up runs, and those that ran since this device last connected.
    catching: HashSet<Uuid>,
    pub(crate) caught_up: HashSet<Uuid>,
    /// Those of `catching` whose index was let go of or emptied since they began
    /// (`catch_up_again`): they run once more.
    catch_again: HashSet<Uuid>,
    /// Roots caught up again since the device connected, as the server refused what was written
    /// to their index (`write_refused`).
    refused: HashSet<Uuid>,
    /// By index: what it is given when the blocks a catch-up queued for it are done.
    settle: HashMap<Uuid, Vec<Settle>>,
    /// Blocks a batch that was written put, for a settle to check against.
    done: HashSet<Uuid>,
    /// How often a block's commit could not be read: held back a few times, then counted as
    /// put, since a catch-up that lists it again would otherwise never end.
    failures: HashMap<Uuid, u8>,
    /// How many parts the types read to answer `search-text` for indexing, since the start: a
    /// part whose text an index holds is not read again.
    pub(crate) parts_read: u64,
    /// Blocks to read whole next time, passing the type no part as indexed (`reread`).
    whole: HashSet<Uuid>,
    /// Roots just defined, until their define is sent and the mirror has read the root again,
    /// so the size it shows is the server's with the define in it.
    confirming: HashMap<Uuid, Confirm>,
    /// Roots whose index could not be made for want of a connection or a graph: not tried
    /// again until the graph moves past the revision they failed at, or the device connects
    /// again.
    failed: HashMap<Uuid, u64>,
    /// Roots whose index naming was refused or failed eight times, with the access this
    /// account had then: tried again when the access changes.
    given_up: HashMap<Uuid, Access>,
    /// `wants_index` for the graph and queues it was last worked out at.
    wants: std::cell::Cell<Option<(WantKey, bool)>>,
    /// Failed attempts to name each root's index.
    tries: HashMap<Uuid, u32>,
    /// Blocks whose root's index is being made or named (`creating`).
    waiting: BTreeSet<Uuid>,
    /// Blocks whose index has no head on this device yet (made by another device, not
    /// arrived): queued again once it has one, not every round.
    parked: Vec<(Uuid, Vec<Uuid>)>,
    /// Batches given back after `WRITE_ATTEMPTS` heads in a row were let go while they were
    /// written (`Unwritten::Moved`): another device keeps publishing the index. Queued again
    /// once the index's head moves on from the one it was given back at, which a watch on it
    /// reports, or once its delay is up.
    moving: Vec<Moving>,
    /// Batches given back in a row, by index, for the delay before the next try.
    moved: HashMap<Uuid, u32>,
    /// Writes that failed in a row (`Unwritten::Failed`), by index: each failed batch or settle
    /// is queued again, until `MAX_WRITE_FAILURES`.
    write_failures: HashMap<Uuid, u32>,
    /// What was set aside after `MAX_WRITE_FAILURES` failed writes to an index in a row, by
    /// index: queued again on the next connection or once its delay is up. A write that could
    /// not reach the server (`Unwritten::Unreachable`) is set aside here at once, with no delay:
    /// queued again on the next connection alone.
    failing: HashMap<Uuid, Failing>,
    /// Times in a row an index's writes were set aside, for the delay before the next try.
    set_aside: HashMap<Uuid, u32>,
    /// Writes a test makes fail before they start (`Unwritten::Failed`).
    #[cfg(test)]
    pub(crate) fail_writes: u32,
    /// By index: the head this device's last write to it left, while it may be the index's
    /// newest, for the idle pass (`compact_idle_indexes`), and whether that pass has looked at
    /// it already. Only the device that wrote an index's last batch compacts it while idle.
    last_written: HashMap<Uuid, LastWritten>,
    /// The cap a test gives a batch's compaction in place of `MERGE_BYTES`.
    #[cfg(test)]
    pub(crate) merge_bytes: Option<u64>,
    /// Set by a test: no idle pass starts until it is cleared.
    #[cfg(test)]
    pub(crate) hold_idle: bool,
    /// How many blocks were written to an index.
    #[cfg(test)]
    pub(crate) blocks_written: usize,
    /// How many batches they were written in.
    #[cfg(test)]
    pub(crate) batches_written: usize,
    /// How many idle passes wrote a commit.
    #[cfg(test)]
    pub(crate) idle_compactions: u64,
    /// How many objects idle collections removed (`collect_unnamed`).
    #[cfg(test)]
    pub(crate) collected: usize,
    /// The watermark each index was last settled at here, for a test to see it move.
    #[cfg(test)]
    pub(crate) settled_at: HashMap<Uuid, u64>,
    /// Indexes this device named, by root.
    named: HashMap<Uuid, Uuid>,
    /// The graph revision `unindexed_roots` last looked at.
    scanned: Option<u64>,
    wanted: HashMap<Owner, Vec<Search>>,
    /// Counts the changes of `wanted`.
    wanted_revision: u64,
    answers: HashMap<Search, Answer>,
    /// Counts the changes to what `shown` answers, for the worker to make it again only then.
    shown_revision: u64,
    running: HashSet<Search>,
    /// Counts the searches run, to number each answer (`Answer::run`).
    runs: u64,
    /// Counts `forget_answers`: a search that started before an index it read changed answers
    /// stale, to run again.
    forgotten: u64,
    /// Documents' text for snippets, by block, key and head.
    texts: HashMap<(Uuid, String, Option<CommitId>), Option<String>>,
    /// Blocks put by their name alone (`Put::partial`), by their type: queued again once its
    /// module runs, so the full put replaces the partial one at the same commit.
    partial: HashMap<Uuid, BTreeSet<Uuid>>,
    /// Blocks queued that the mirror cannot place, with the first block on their way up it
    /// does not hold, which `Owner::Search` asks it for: queued again once it is listed.
    unplaced: BTreeMap<Uuid, Uuid>,
    /// Blocks whose root is not settled, by the one they are or are under that settles it: one
    /// detached, or one this device moved whose move the server has not taken, as what is
    /// written meanwhile is read by everyone in the workspace it may never come to. Queued again
    /// once that is placed or its move taken (`block_moved`) or refused, or as the mirror hears
    /// (`release_held_back`).
    held_back: HashMap<Uuid, BTreeSet<Uuid>>,
    /// The graph's revision `held_back` was last looked over at.
    looked_over: Option<u64>,
    /// The moves made here that no drain sent yet, those the drain under way sends among them,
    /// each with where the block came from: refused, one leaves the outbox before the mirror
    /// shows the block back.
    pub(crate) sending: HashMap<Uuid, Option<BlockParent>>,
    /// Blocks of `dirty` the mirror was asked for so they can be placed (`unplaced`) and lists
    /// now: it is asked for them until they are indexed.
    placed: BTreeSet<Uuid>,
    /// How many times the mirror was asked to place a queued block.
    #[cfg(test)]
    pub(crate) asked_to_place: usize,
    /// The connection is not attached, for an account with a server: `unplaced` waits for the
    /// mirror, which cannot list anything until it is, so the blocks in it leave a search
    /// complete meanwhile.
    offline: bool,
    /// Blocks dropped from indexing because the mirror could not place them even once it had
    /// listed what they wait on (no access, gone): counted, and logged.
    pub(crate) unplaceable: u64,
    /// Types whose module a test has fail to start (`held_off`).
    #[cfg(test)]
    pub(crate) not_running: HashSet<Uuid>,
    /// Types a test has no module for on this device (`has_module`).
    #[cfg(test)]
    pub(crate) no_module: HashSet<Uuid>,
    /// Set by a test that writes as a device without an indexer.
    pub off: bool,
}

impl Answer {
    /// Whether what it shows answers what the indexes hold now.
    fn current(&self) -> bool {
        self.cut && !self.stale && !self.unlisted
    }
}

impl Searching {
    /// The new connection lists nothing yet. Roots whose index could not be made are tried
    /// again: one that failed for want of a connection waits for no graph change.
    pub(crate) fn reconnected(&mut self) {
        self.release_failing(None);
        self.failed.clear();
        self.refused.clear();
    }

    /// A drain ended: the moves that were `sending` are taken, refused or still in the outbox.
    pub(crate) fn sent(&mut self) {
        self.sending.clear();
        self.look_over_held_back();
    }

    /// A move waits no more, whatever the mirror shows.
    pub(crate) fn look_over_held_back(&mut self) {
        self.looked_over = None;
    }

    /// What this device wrote to `root`'s index was refused and let go of: the root is caught up
    /// again, as soon as this account may edit it. While it may already, once a connection, as
    /// the server may refuse the next as well. Answers whether it is.
    pub(crate) fn write_refused(&mut self, root: Uuid, may_edit: bool) -> bool {
        let again = !may_edit || self.refused.insert(root);
        if again {
            self.catch_up_again(root);
        }
        again
    }

    /// `root` is caught up again, after the catch-up of it that runs, which may have read its
    /// index before it changed.
    fn catch_up_again(&mut self, root: Uuid) {
        self.caught_up.remove(&root);
        if self.catching.contains(&root) {
            self.catch_again.insert(root);
        }
    }

    /// The catch-up of `root` ended, having listed all there was, or failed for good.
    fn was_caught_up(&mut self, root: Uuid) {
        if !self.catch_again.contains(&root) {
            self.caught_up.insert(root);
        }
    }

    /// Records that a block was read for a batch: its failures start again from none.
    pub(crate) fn read(&mut self, block: Uuid) {
        self.failures.remove(&block);
    }

    /// Counts a read of `block` that failed, and whether it is let go now: after
    /// `MAX_READ_FAILURES` in a row it is counted as put, so a catch-up that lists it ends, and
    /// the caller keeps it to be read again (`Peer::let_go`, `retry`).
    pub(crate) fn read_failed(&mut self, block: Uuid) -> bool {
        let failures = self.failures.entry(block).or_default();
        *failures += 1;
        if *failures < MAX_READ_FAILURES {
            return false;
        }
        self.failures.remove(&block);
        true
    }

    /// Queues a block that was let go again, as a catch-up starts, with what a catch-up listed
    /// of it when the mirror does not hold it (else the mirror's head is newer).
    pub(crate) fn retry(&mut self, block: Uuid, listed: Option<ListedBlock>) {
        if let Some(listed) = listed {
            self.caught.entry(block).or_insert(listed);
        }
        self.dirty.insert(block);
    }

    /// Forgets what is kept of a block that is not indexed: one detached, or under a root this
    /// device cannot edit.
    pub(crate) fn forget(&mut self, block: Uuid) {
        self.caught.remove(&block);
        self.failures.remove(&block);
    }

    /// Queues a block whose head this device's session moved.
    pub(crate) fn sealed(&mut self, block: Uuid) {
        self.dirty.insert(block);
    }

    /// Keeps `block` until `top`, it or one above it, is placed (`held_back`).
    fn hold_back(&mut self, top: Uuid, block: Uuid) {
        self.forget(block);
        self.held_back.entry(top).or_default().insert(block);
    }

    /// Queues again what waited for a block (`held_back`) that is `placed` now, at the graph's
    /// `revision`.
    fn release_held_back(&mut self, revision: u64, placed: impl Fn(&Self, Uuid) -> bool) {
        if self.held_back.is_empty() || self.looked_over == Some(revision) {
            return;
        }
        self.looked_over = Some(revision);
        let mut held_back = std::mem::take(&mut self.held_back);
        let released: Vec<_> = held_back.extract_if(|top, _| placed(self, *top)).collect();
        self.dirty
            .extend(released.into_iter().flat_map(|(_, blocks)| blocks));
        self.held_back = held_back;
    }

    /// Where the server has `block` while a move this device made of it is not taken.
    fn moved_from(&self, peer: &Peer<Store>, block: Uuid) -> Option<Option<BlockParent>> {
        let sending = self.sending.get(&block).copied();
        sending.or_else(|| peer.moved(block).map(|(from, _)| from))
    }

    /// Queues a block an entry of whose log, at `seq`, the server redacted: its document goes.
    pub(crate) fn redacted(&mut self, block: Uuid, seq: u64) {
        self.redacted.entry(block).or_default().insert(seq);
        self.dirty.insert(block);
    }

    /// `index` was found damaged and emptied (`remake`): every root is caught up again, those whose
    /// index holds everything up to its watermark finding nothing to do, and what waited to settle
    /// the damaged one, whose watermark the empty one has not reached, is let go.
    fn remade(&mut self, index: Uuid) {
        self.settle.remove(&index);
        self.caught_up.clear();
        self.catch_again.extend(&self.catching);
    }

    /// Queues `blocks` to be read whole, every part of them, since the index lacks text it was
    /// told it held (`write`).
    pub(crate) fn reread(&mut self, blocks: impl IntoIterator<Item = Uuid>) {
        for block in blocks {
            self.dirty.insert(block);
            self.whole.insert(block);
        }
    }

    /// Whether blocks wait to be indexed, an index is being made or named, a batch is being
    /// written or a wanted search is not answered yet. The index counts in the size of the
    /// tree it is under, so a painting taken before it is named would change. A batch held back
    /// for an index whose head kept moving (`moving`) waits on another device, so it is not
    /// busy; until it is written, searches answer that they are not complete (`indexed`).
    /// What keeps search busy (`busy`), named for the block store's busy reason.
    pub(crate) fn busy_with(&self, unindexed: bool) -> Option<&'static str> {
        let indexing = !self.off;
        [
            (
                indexing && !(self.dirty.is_empty() && self.gathered.is_empty()),
                "edits wait to be indexed",
            ),
            (
                // One that waits for a server out of reach is as an edit in the outbox.
                indexing
                    && self.creating.len()
                        > match self.offline {
                            true => self.untaken,
                            false => 0,
                        },
                "an index is being made",
            ),
            (
                indexing && !self.confirming.is_empty(),
                "an index waits for its root",
            ),
            (indexing && !self.catching.is_empty(), "an index catches up"),
            (
                indexing && !self.settle.is_empty(),
                "an index waits to settle",
            ),
            (indexing && unindexed, "a workspace waits for its index"),
            (!self.writing.is_empty(), "a batch is written to an index"),
            (!self.running.is_empty(), "a search runs"),
            (
                self.wanted()
                    .filter(|asked| of_content(asked))
                    .any(|asked| {
                        self.answers
                            .get(asked)
                            .is_none_or(|answer| answer.shown.is_none())
                    }),
                "a search waits to be shown",
            ),
        ]
        .into_iter()
        .find_map(|(busy, reason)| busy.then_some(reason))
    }

    #[cfg(test)]
    pub(crate) fn busy(&self, unindexed: bool) -> bool {
        self.busy_with(unindexed).is_some()
    }

    /// The most bytes one merge of a batch's compaction reads.
    fn merge_bytes(&self) -> u64 {
        #[cfg(test)]
        if let Some(bytes) = self.merge_bytes {
            return bytes;
        }
        MERGE_BYTES
    }

    /// Notes that this device's write left `index` at `head`, for the idle pass.
    fn last_wrote(&mut self, index: Uuid, head: Option<CommitId>) {
        match head {
            Some(head) => {
                self.last_written.insert(
                    index,
                    LastWritten {
                        head,
                        looked: false,
                    },
                );
            }
            None => {
                self.last_written.remove(&index);
            }
        }
    }

    /// Whether the idle pass has nothing left to do: every index this device wrote last has
    /// been looked at, or was moved on by another device.
    #[cfg(test)]
    pub(crate) fn idle_done<S: ObjectStore>(&self, peer: &Peer<S>) -> bool {
        self.last_written
            .iter()
            .all(|(index, last)| last.looked || !is_newest(peer, *index, last.head))
    }

    pub(crate) fn wanted(&self) -> impl Iterator<Item = &Search> {
        self.wanted.values().flatten()
    }

    pub(crate) fn want(&mut self, owner: Owner, asked: Vec<Search>) -> bool {
        // Nothing asked, and nothing was: not a change, and callers say so every frame.
        if self.wanted.get(&owner) == Some(&asked)
            || (asked.is_empty() && !self.wanted.contains_key(&owner))
        {
            return false;
        }
        match asked.is_empty() {
            true => self.wanted.remove(&owner),
            false => self.wanted.insert(owner, asked),
        };
        self.wanted_revision += 1;
        let wanted: HashSet<Search> = self.wanted().cloned().collect();
        self.answers.retain(|asked, _| wanted.contains(asked));
        self.shown_revision += 1;
        true
    }

    /// Each search's answer as shown so far, `complete` while it is the answer for what the
    /// indexes hold now, left for the reader to clear unless `indexed` (`Seen::searched`).
    pub(crate) fn shown(&self) -> HashMap<Search, SearchResults> {
        self.answers
            .iter()
            .filter_map(|(asked, answer)| {
                let mut shown = answer.shown.clone()?;
                shown.complete = answer.current();
                Some((asked.clone(), shown))
            })
            .collect()
    }

    /// Whether something waits for `top` to be placed (`held_back`).
    #[cfg(test)]
    pub(crate) fn waits_to_be_placed(&self, top: Uuid) -> bool {
        self.held_back.contains_key(&top)
    }

    /// A search's answer as the page reads it (`crate::searched`).
    #[cfg(test)]
    pub(crate) fn answer(&self, asked: &Search) -> Option<SearchResults> {
        let answer = self.answers.get(asked)?;
        let mut shown = answer.shown.clone()?;
        shown.complete = answer.current() && self.indexed();
        Some(shown)
    }

    pub(crate) fn wanted_revision(&self) -> u64 {
        self.wanted_revision
    }

    pub(crate) fn shown_revision(&self) -> u64 {
        self.shown_revision
    }

    /// Marks every answer to run again: an index they read changed. Each is still shown, not
    /// complete, until the new one has its snippets.
    fn forget_answers(&mut self) {
        for answer in self.answers.values_mut() {
            answer.stale = true;
        }
        self.forgotten += 1;
        self.shown_revision += 1;
    }

    /// Nothing this device could index is queued, parked, being made or being written. Offline,
    /// blocks waiting for the mirror to place them (`unplaced`) do not count: they are queued
    /// again once it lists what they wait on.
    pub(crate) fn indexed(&self) -> bool {
        self.dirty.is_empty()
            && self.gathered.is_empty()
            && self.writing.is_empty()
            && self.waiting.is_empty()
            && self.parked.is_empty()
            && self.moving.is_empty()
            && self.failing.is_empty()
            && (self.offline || self.unplaced.is_empty())
            && self.creating.is_empty()
    }

    /// What keeps searches from being complete (`indexed`), for a test's wait that gave up to
    /// name.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn state(&self) -> String {
        format!(
            "indexed: {}, queued: {:?}, writing: {:?}, waiting for an index: {:?}, parked: {:?}, set aside: {:?}, not placed: {:?}, making: {:?}, catching up: {:?}, caught up: {:?}, not caught up until the graph moves past: {:?}",
            self.indexed(),
            self.dirty,
            self.writing,
            self.waiting,
            self.parked,
            self.failing.keys(),
            self.unplaced,
            self.creating,
            self.catching,
            self.caught_up,
            self.failed,
        )
    }

    /// An index that could not be made now (a connection, a graph in flux): the root is tried
    /// again when the graph moves past `revision`.
    pub(crate) fn make_failed(&mut self, root: Uuid, revision: u64) {
        self.drop_made(root);
        self.failed.insert(root, revision);
    }

    /// An index that is refused, or could not be named in eight tries: the root is tried again
    /// when this account's `access` to it changes.
    pub(crate) fn give_up(&mut self, root: Uuid, access: Access) {
        self.drop_made(root);
        self.given_up.insert(root, access);
    }

    /// A root with no index to make or name any more: the blocks that waited for it are looked
    /// at again, and find no index to wait for.
    pub(crate) fn drop_made(&mut self, root: Uuid) {
        self.creating.remove(&root);
        self.tries.remove(&root);
        self.made.retain(|(made, _)| *made != root);
        self.confirming.remove(&root);
        let waiting = std::mem::take(&mut self.waiting);
        self.dirty.extend(waiting);
    }

    /// Forgets the roots given up on whose access has changed since (`access_of` is the
    /// graph's), so a root demoted and promoted again is tried again.
    pub(crate) fn prune_given_up(&mut self, access_of: impl Fn(Uuid) -> Option<Access>) {
        self.given_up
            .retain(|root, access| access_of(*root) == Some(*access));
    }

    /// Whether the root is left alone for now, at this graph revision and access.
    pub(crate) fn excluded(&self, root: Uuid, revision: u64, access: Access) -> bool {
        self.failed.get(&root) == Some(&revision) || self.given_up.get(&root) == Some(&access)
    }

    /// The defines to read the root again for: those sent (the outbox is empty). A define
    /// still in the outbox after a drain ended since it was made is stuck, and is not waited
    /// for: the size shown is then the old one.
    pub(crate) fn confirm_due(&mut self, waiting: usize, draining: bool, drains: u64) -> Vec<Uuid> {
        let sent = waiting == 0 && !draining;
        let mut due = Vec::new();
        self.confirming
            .retain(|root, confirm| match (confirm.read, sent) {
                (true, _) => true,
                (false, true) => {
                    confirm.read = true;
                    due.push(*root);
                    true
                }
                (false, false) => draining || drains <= confirm.drains,
            });
        due
    }

    /// The root was read again: its size is the server's.
    pub(crate) fn confirmed(&mut self, root: Uuid) {
        self.confirming.remove(&root);
    }

    /// Blocks parked for an index queue again once it has a head (`arrived`) or no root
    /// names it any more (`named`): the second finds them no index, so they drop out.
    pub(crate) fn release_parked(
        &mut self,
        arrived: impl Fn(Uuid) -> bool,
        named: impl Fn(Uuid) -> bool,
    ) {
        for (index, blocks) in std::mem::take(&mut self.parked) {
            match arrived(index) || !named(index) {
                true => self.dirty.extend(blocks),
                false => self.parked.push((index, blocks)),
            }
        }
    }

    /// Queues a block to wait for its root's index, which is being made (a test's way into
    /// `index`'s bookkeeping).
    #[cfg(test)]
    pub(crate) fn wait_for_index(&mut self, root: Uuid, index: Uuid, block: Uuid) {
        self.creating.insert(root, index);
        self.waiting.insert(block);
    }

    /// Records a define just sent, when `drains` outbox drains had finished.
    #[cfg(test)]
    pub(crate) fn defined(&mut self, root: Uuid, drains: u64) {
        self.confirming.insert(
            root,
            Confirm {
                read: false,
                drains,
            },
        );
    }

    /// Whether `block` is to be read whole next time (`reread`).
    #[cfg(test)]
    pub(crate) fn reads_whole(&self, block: Uuid) -> bool {
        self.whole.contains(&block)
    }

    /// Queues again the blocks put partially for a type whose module `runs` now.
    pub(crate) fn release_partial(&mut self, runs: impl Fn(Uuid) -> bool) {
        #[cfg(test)]
        let runs = {
            let held_off: HashSet<Uuid> =
                self.not_running.union(&self.no_module).copied().collect();
            move |content_type: Uuid| runs(content_type) && !held_off.contains(&content_type)
        };
        self.partial.retain(|content_type, blocks| {
            if !runs(*content_type) {
                return true;
            }
            self.dirty.extend(std::mem::take(blocks));
            false
        });
    }

    /// Holds `block` until the mirror lists `missing`, the first block on its way up it lacks.
    pub(crate) fn wait_to_place(&mut self, block: Uuid, missing: Uuid) {
        self.unplaced.insert(block, missing);
        #[cfg(test)]
        {
            self.asked_to_place += 1;
        }
    }

    /// Whether the connection is attached (`offline`).
    pub(crate) fn set_attached(&mut self, attached: bool) {
        self.offline = !attached;
    }

    /// Queues again the blocks waiting on a block the mirror has now listed (`held`), and drops
    /// those whose wait is over without it (`listed`): counted in `unplaceable`, and logged,
    /// unless the account's view starts below the block not listed (`view_starts_below`), as
    /// for a block shared alone, which no root this account may read holds.
    fn release_unplaced(
        &mut self,
        held: impl Fn(Uuid) -> bool,
        listed: impl Fn(Uuid) -> bool,
        view_starts_below: impl Fn(Uuid, Uuid) -> bool,
    ) {
        let mut dropped = Vec::new();
        self.unplaced.retain(|block, missing| {
            if held(*missing) {
                self.dirty.insert(*block);
                self.placed.insert(*block);
                return false;
            }
            if listed(*missing) {
                if !view_starts_below(*block, *missing) {
                    dropped.push((*block, *missing));
                }
                return false;
            }
            true
        });
        for (block, missing) in dropped {
            self.unplaceable += 1;
            eprintln!(
                "be-host: {block} is not indexed: the mirror cannot place it, as {missing} on its way \
                 up is not listed"
            );
        }
    }

    /// What the mirror is asked for so queued blocks can be placed (`unplaced`): each one's
    /// whole way up, as the mirror lets go of what nothing asks for, and asked for one block of
    /// it at a time would let go of the one below.
    fn unplaced_wanted(&self) -> impl Iterator<Item = GraphQuery> + '_ {
        let placed = self.placed.intersection(&self.dirty);
        self.unplaced
            .keys()
            .chain(placed)
            .copied()
            .map(GraphQuery::Parents)
    }

    /// Takes the queued blocks a round looks at, those the mirror was asked for first.
    pub(crate) fn look(&mut self) -> Vec<Uuid> {
        self.placed.retain(|block| self.dirty.contains(block));
        // From where the last round got to, so blocks that stay queued hold up none behind them.
        let (before, after) = (
            ..=self.looked_to,
            (Bound::Excluded(self.looked_to), Bound::Unbounded),
        );
        let others = self.dirty.range(after).chain(self.dirty.range(before));
        let looked: Vec<Uuid> = self
            .placed
            .iter()
            .chain(others.filter(|block| !self.placed.contains(block)))
            .copied()
            .take(LOOKED_AT)
            .collect();
        if let Some(last) = looked.get(self.placed.len()..).and_then(<[Uuid]>::last) {
            self.looked_to = *last;
        }
        for block in &looked {
            self.dirty.remove(block);
        }
        looked
    }

    /// Whether the mirror can be asked for one more block now. Offline it answers nothing, so
    /// what it cannot place leaves the queue to those it can.
    fn may_wait_to_place(&self) -> bool {
        self.offline || self.unplaced.len() + self.placed.len() < LOOKED_AT
    }

    /// Takes the queued blocks (a test's way to see what `index` would look at).
    #[cfg(test)]
    pub(crate) fn take_queued(&mut self) -> Vec<Uuid> {
        std::mem::take(&mut self.dirty).into_iter().collect()
    }

    /// The settles that may be written, one per index: the pages of a catch-up that are done, in
    /// order, merged. A page with a block that was not put (a commit that could not be fetched, a
    /// type that could not be asked) ends them, and it and the pages after it are dropped: the
    /// next catch-up lists their blocks again from the watermark the last done page left.
    pub(crate) fn settled(&mut self) -> HashMap<Uuid, Settle> {
        let mut ready = HashMap::new();
        for (index, pages) in std::mem::take(&mut self.settle) {
            let mut merged: Option<Settle> = None;
            let mut stopped = false;
            for page in pages {
                let put = !stopped && page.blocks.iter().all(|block| self.done.contains(block));
                for block in &page.blocks {
                    self.done.remove(block);
                }
                stopped |= !put;
                if put {
                    let merged = merged.get_or_insert_with(Settle::default);
                    merged.sequence = page.sequence;
                    merged.left.extend(page.left);
                }
            }
            if let Some(merged) = merged {
                ready.insert(index, merged);
            }
        }
        ready
    }

    /// Records a page of a catch-up (a test's way into `settle`).
    #[cfg(test)]
    pub(crate) fn catch_page(
        &mut self,
        index: Uuid,
        sequence: u64,
        left: Vec<Uuid>,
        blocks: &[Uuid],
    ) {
        self.settle.entry(index).or_default().push(Settle {
            sequence,
            left,
            blocks: blocks.iter().copied().collect(),
        });
    }

    /// Records a block the index holds as it is now, for a page of a catch-up to count: only one
    /// a pending page names, so what live edits put is not kept. One queued again since it was read
    /// is recorded once it was read again.
    pub(crate) fn put(&mut self, block: Uuid) {
        if self.dirty.contains(&block) {
            return;
        }
        self.caught.remove(&block);
        let mut pages = self.settle.values().flatten();
        if pages.any(|page| page.blocks.contains(&block)) {
            self.done.insert(block);
        }
    }

    /// Parks blocks for an index that has no head on this device yet.
    pub(crate) fn park(&mut self, index: Uuid, blocks: Vec<Uuid>) {
        self.parked.push((index, blocks));
    }

    /// Holds back a batch given back at `now` for an index whose head kept moving (`moving`),
    /// at the heads it was given back at, for a delay that doubles with each batch given back
    /// in a row.
    pub(crate) fn hold_moving(
        &mut self,
        index: Uuid,
        blocks: Vec<Uuid>,
        heads: IndexHeads,
        now: Duration,
    ) {
        let runs = self.moved.entry(index).or_default();
        *runs = runs.saturating_add(1);
        self.moving.push(Moving {
            index,
            blocks,
            heads,
            due: now + moving_delay(*runs),
        });
    }

    /// Queues again the batches held back for an index whose head moved on, that no root names
    /// any more or whose delay is up at `now`.
    pub(crate) fn release_moving(
        &mut self,
        now: Duration,
        heads: impl Fn(Uuid) -> IndexHeads,
        named: impl Fn(Uuid) -> bool,
    ) {
        for moving in std::mem::take(&mut self.moving) {
            match moving.due <= now || heads(moving.index) != moving.heads || !named(moving.index) {
                true => self.dirty.extend(moving.blocks),
                false => self.moving.push(moving),
            }
        }
    }

    /// When the first batch held back or set aside is due, for the worker to wake at.
    pub(crate) fn moving_due(&self) -> Option<Duration> {
        self.moving
            .iter()
            .map(|moving| moving.due)
            .chain(self.failing.values().filter_map(|failing| failing.due))
            .min()
    }

    /// The indexes batches are held back for, which are watched for their next head.
    fn moving_indexes(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.moving.iter().map(|moving| moving.index)
    }

    /// A batch or settle was written to `index`, leaving it at `head` here: the next one given
    /// back waits the shortest delay, failures count from none, and the idle pass may look at
    /// the index (`last_written`).
    pub(crate) fn wrote(&mut self, index: Uuid, head: Option<CommitId>) {
        self.moved.remove(&index);
        self.write_failures.remove(&index);
        self.set_aside.remove(&index);
        self.last_wrote(index, head);
    }

    /// A batch of `blocks` could not be written to `index` at `now` (`Unwritten::Failed`):
    /// queued again, those read whole (`whole`) to be read whole again. The
    /// `MAX_WRITE_FAILURES`th failure in a row sets it aside instead (`failing`), and this says
    /// so, for the host to show the error.
    pub(crate) fn write_failed(
        &mut self,
        index: Uuid,
        blocks: Vec<Uuid>,
        whole: Vec<Uuid>,
        now: Duration,
    ) -> bool {
        self.whole.extend(whole);
        match self.failed_again(index, now) {
            Some(failing) => {
                failing.blocks.extend(blocks);
                true
            }
            None => {
                self.dirty.extend(blocks);
                false
            }
        }
    }

    /// A settle could not be written to `index` at `now` (`Unwritten::Failed`): put back first,
    /// as `write_failed` puts back a batch, and counted with the index's batches.
    pub(crate) fn settle_failed(&mut self, index: Uuid, settle: Settle, now: Duration) -> bool {
        match self.failed_again(index, now) {
            Some(failing) => {
                failing.settles.push(settle);
                true
            }
            None => {
                self.settle.entry(index).or_default().insert(0, settle);
                false
            }
        }
    }

    /// A batch of `blocks` could not be written to `index` for want of the server
    /// (`Unwritten::Unreachable`): set aside until the next connection (`reconnected`), counted
    /// as no failure and shown as no error.
    pub(crate) fn write_unreachable(&mut self, index: Uuid, blocks: Vec<Uuid>, whole: Vec<Uuid>) {
        self.whole.extend(whole);
        let failing = self.failing.entry(index).or_default();
        failing.due = None;
        failing.blocks.extend(blocks);
    }

    /// A settle could not be written to `index` for want of the server, set aside as
    /// `write_unreachable` sets a batch aside.
    pub(crate) fn settle_unreachable(&mut self, index: Uuid, settle: Settle) {
        let failing = self.failing.entry(index).or_default();
        failing.due = None;
        failing.settles.push(settle);
    }

    /// Counts a failed write to `index`, and once that makes `MAX_WRITE_FAILURES` in a row,
    /// gives what is set aside for it.
    fn failed_again(&mut self, index: Uuid, now: Duration) -> Option<&mut Failing> {
        let failures = self.write_failures.entry(index).or_default();
        *failures += 1;
        if *failures < MAX_WRITE_FAILURES {
            return None;
        }
        self.write_failures.remove(&index);
        let runs = self.set_aside.entry(index).or_default();
        *runs = runs.saturating_add(1);
        let due = now
            + FAILING_FIRST
                .saturating_mul(1 << (*runs - 1).min(16))
                .min(FAILING_MOST);
        let failing = self.failing.entry(index).or_default();
        failing.due = Some(due);
        Some(failing)
    }

    /// Queues again what was set aside for failing writes: all of it, or what is due at `now`.
    pub(crate) fn release_failing(&mut self, now: Option<Duration>) {
        let due: Vec<Uuid> = self
            .failing
            .iter()
            .filter(|(_, failing)| now.is_none_or(|now| failing.due.is_some_and(|due| due <= now)))
            .map(|(index, _)| *index)
            .collect();
        for index in due {
            let Some(failing) = self.failing.remove(&index) else {
                continue;
            };
            self.dirty.extend(failing.blocks);
            if !failing.settles.is_empty() {
                let pages = self.settle.entry(index).or_default();
                pages.splice(0..0, failing.settles);
            }
        }
    }
}

/// Whether `head` is the index's newest here: its local head, and the server's as far as this
/// device knows, so no other device wrote it since.
fn is_newest<S: ObjectStore>(peer: &Peer<S>, index: Uuid, head: CommitId) -> bool {
    peer.local_head(index) == Some(head)
        && peer
            .known_remote_head(index)
            .is_none_or(|remote| remote == head)
}

/// The head this device's last write to an index left (`Searching::last_written`).
struct LastWritten {
    head: CommitId,
    /// The idle pass found nothing over the cap there, or failed: it waits for the next write.
    looked: bool,
}

/// What is set aside for an index whose writes kept failing (`Searching::failing`).
#[derive(Default)]
struct Failing {
    blocks: Vec<Uuid>,
    /// Its settles, oldest first, put back before any queued since.
    settles: Vec<Settle>,
    /// When it is queued again; none waits for the next connection alone.
    due: Option<Duration>,
}

/// The heads of an index a batch held back was given back at: the mirror's and the one the
/// server last told this device of.
pub(crate) type IndexHeads = (Option<CommitId>, Option<CommitId>);

/// A batch held back for an index whose head kept moving (`Searching::moving`).
struct Moving {
    index: Uuid,
    blocks: Vec<Uuid>,
    heads: IndexHeads,
    /// When it is tried again whatever the heads.
    due: Duration,
}

/// The first delay before a batch given back is tried again whatever the index's heads.
const MOVING_FIRST: Duration = Duration::from_secs(1);
/// The longest.
const MOVING_MOST: Duration = Duration::from_secs(60);

/// The delay before a batch given back `runs` times in a row is tried again.
fn moving_delay(runs: u32) -> Duration {
    MOVING_FIRST
        .saturating_mul(1 << runs.saturating_sub(1).min(16))
        .min(MOVING_MOST)
}

fn index_heads(peer: &Peer<Store>, graph: &Graph, index: Uuid) -> IndexHeads {
    (
        graph.get(index).and_then(|node| node.head),
        peer.known_remote_head(index),
    )
}

enum Place {
    /// The mirror does not reach its root yet.
    Unknown,
    /// Not indexed: a root itself, or a block its owner holds by metadata.
    Skip,
    /// Not indexed while the block named, it or one above it, is detached or put by
    /// (`Graph::is_put_by`).
    Detached(Uuid),
    Root(Uuid),
}

/// Forgets `block` as one a catch-up let go (`Peer::forget_let_go`), logging a write that fails.
fn forget_let_go(peer: &Peer<Store>, block: Uuid) {
    if let Err(error) = peer.forget_let_go(block) {
        eprintln!("be-host: could not forget {block} as let go by search: {error}");
    }
}

/// The root whose index holds `block`'s text, within `PLACE_DEPTH` steps.
fn place(graph: &Graph, block: Uuid) -> Place {
    place_by(graph, block, |node| node.parent)
}

/// `place`, each block being under what `parent` says.
fn place_by(
    graph: &Graph,
    block: Uuid,
    parent: impl Fn(&crate::graph::Node) -> Option<BlockParent>,
) -> Place {
    let mut current = block;
    for _ in 0..PLACE_DEPTH {
        let Some(node) = graph.get(current) else {
            return Place::Unknown;
        };
        let held_by_metadata = be_block_graph::held_by_metadata(node.content_type);
        match parent(node) {
            Some(BlockParent::Block(_)) if graph.is_put_by(node) => {
                return Place::Detached(current);
            }
            Some(BlockParent::Block(_)) if held_by_metadata => return Place::Skip,
            Some(BlockParent::Block(parent)) => current = parent,
            Some(BlockParent::Root) if current == block => return Place::Skip,
            Some(BlockParent::Root) => return Place::Root(current),
            Some(BlockParent::Detached) => return Place::Detached(current),
            None => return Place::Unknown,
        }
    }
    Place::Skip
}

/// Whether `block`'s text may go to the index of `root`, which the mirror has it under.
enum Goes {
    Now,
    /// The peer has yet to take a change made here to it or to one above it.
    Soon,
    /// The server has it elsewhere while the move of the block named, it or one above it, is
    /// not taken.
    Behind(Uuid),
}

fn goes(held: &Shared, peer: &Peer<Store>, block: Uuid, root: Uuid) -> Goes {
    let (graph, search) = (&held.seen.graph, &held.search);
    let mut moving = None;
    let mut current = Some(block);
    for _ in 0..PLACE_DEPTH {
        let Some(id) = current else { break };
        if graph.changing(id) {
            return Goes::Soon;
        }
        if moving.is_none() && search.moved_from(peer, id).is_some() {
            moving = Some(id);
        }
        current = match graph.get(id).and_then(|node| node.parent) {
            Some(BlockParent::Block(parent)) => Some(parent),
            _ => None,
        };
    }
    let Some(moving) = moving else {
        return Goes::Now;
    };
    let had = place_by(graph, block, |node| {
        search.moved_from(peer, node.id).unwrap_or(node.parent)
    });
    match had {
        Place::Root(had) if had == root => Goes::Now,
        _ => Goes::Behind(moving),
    }
}

/// The root of what is directly under `parent`.
fn root_under(graph: &Graph, parent: Option<BlockParent>) -> Option<Uuid> {
    let Some(BlockParent::Block(parent)) = parent else {
        return None;
    };
    match place(graph, parent) {
        Place::Root(root) => Some(root),
        Place::Skip if graph.get(parent)?.parent == Some(BlockParent::Root) => Some(parent),
        _ => None,
    }
}

/// Queues `block`, which this device moved, and what the mirror holds below it, once the move
/// is taken: their index is that of the root they are under now, so nothing is queued while that
/// is the same. The rest below it, which this device may never have listed, is the server's to name:
/// both roots are caught up again, which takes all of it out of the index it left. What waited for
/// `block` to be placed is queued too, as the mirror lets go of a detached tree.
pub(crate) fn block_moved(
    held: &mut Shared,
    block: Uuid,
    from: Option<BlockParent>,
    to: Option<BlockParent>,
) {
    let (graph, search) = (&held.seen.graph, &mut held.search);
    if let Some(waited) = search.held_back.remove(&block) {
        search.dirty.extend(waited);
    }
    let (root, left) = (root_under(graph, to), root_under(graph, from));
    if root.is_some() && root == left {
        return;
    }
    if let Some(root) = root {
        search.catch_up_again(root);
        if let Some(left) = left {
            search.catch_up_again(left);
        }
    }
    let mut seen = HashSet::from([block]);
    let mut pending = vec![block];
    while let Some(above) = pending.pop() {
        let children = graph.below(BlockParent::Block(above)).map(|node| node.id);
        pending.extend(children.filter(|child| seen.insert(*child)));
    }
    search.dirty.extend(seen);
}

/// How far up `place` and `missing_above` look: deeper than any tree a person makes, and a bound on a
/// cycle the mirror holds for a moment.
const PLACE_DEPTH: usize = 256;

/// Whether the account's view of `block`'s tree starts just below `missing`, the block on its
/// way up the mirror does not hold: the one placed in it names itself where the view starts
/// (`entry`), as the server answers for a parent the reader may not view.
fn view_starts_below(graph: &Graph, block: Uuid, missing: Uuid) -> bool {
    let mut current = block;
    for _ in 0..PLACE_DEPTH {
        let Some(node) = graph.get(current) else {
            return false;
        };
        match node.parent {
            Some(BlockParent::Block(parent)) if parent == missing => {
                return node.entry == Some(current);
            }
            Some(BlockParent::Block(parent)) => current = parent,
            _ => return false,
        }
    }
    false
}

/// The first block on `block`'s way up that the mirror does not hold, itself included, within
/// `PLACE_DEPTH` steps.
fn missing_above(graph: &Graph, block: Uuid) -> Option<Uuid> {
    let mut current = block;
    for _ in 0..PLACE_DEPTH {
        match graph.get(current) {
            None => return Some(current),
            Some(node) => match node.parent? {
                BlockParent::Block(parent) => current = parent,
                BlockParent::Root | BlockParent::Detached => return None,
            },
        }
    }
    None
}

/// A root's index: as its metadata names it, else the one this device named, which a listing
/// from before the define may hide for a while.
fn index_of(graph: &Graph, named: &HashMap<Uuid, Uuid>, root: Uuid) -> Option<Uuid> {
    graph
        .get(root)?
        .metadata
        .get(&SEARCH_INDEX)
        .map(|BlockRef(index)| index)
        .or_else(|| named.get(&root).copied())
}

/// One round of the worker's loop: batches for the indexes, searches to run, snippets to cut.
/// Answers whether anything changed.
pub(crate) async fn step(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    replicas: &mut Replicas,
    tasks: &Tasks,
    clock: &be_block_client::Clock,
) -> bool {
    name_indexes(peer, shared, replicas, tasks).await;
    confirm_names(peer, shared, tasks);
    start_catch_ups(peer, shared, tasks);
    let mut moved = index(peer, shared, replicas, tasks, clock).await;
    moved |= search(peer, shared, tasks);
    moved |= show(peer, shared, replicas).await;
    compact_idle_indexes(peer, shared, tasks);
    moved
}

/// While the host is idle (nothing queued, written, made or caught up for search, no search
/// running, no command waiting, nothing in the outbox, no module working) and the device at
/// rest (the person away and on mains power, as far as the host can tell: `Rest`), compacts an
/// index
/// whose compaction leaves a merge over `MERGE_BYTES`, with merges of any size, in
/// a task. Only an index whose newest head here is the one this device's last write left
/// (`Searching::last_written`) is looked at: the device that wrote the last batch compacts, so
/// two devices never make the same merge, and nothing is loaded for an index no write here
/// moved. Each such head is looked at once. The pass counts as a batch being written, so a
/// batch for that index waits for it and the host is busy until it is sealed and sent; its
/// commit is a write too, so the next idle round makes the next merge.
fn compact_idle_indexes(peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>, tasks: &Tasks) {
    let quiet = |held: &Shared| {
        held.waiting == 0
            && held.pending() == 0
            && held.progress.typing.is_empty()
            && !held.arriving
            && !held.draining
            && held.search.busy_with(wants_index(held)).is_none()
    };
    let sealing = {
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        if !quiet(&held) {
            return;
        }
        // An import may have put or found what it has not yet recorded; an unsealed block's
        // seal may be under way, so only its parts are passed over.
        (held.importing == 0).then(|| {
            held.seen
                .progress
                .unsealed_blocks
                .iter()
                .map(|owing| owing.block)
                .collect::<HashSet<Uuid>>()
        })
    };
    // Collected without `shared` held, which only the count a test reads needs.
    let _collected = sealing.map_or(0, |sealing| collect_unnamed(peer, &sealing));
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    #[cfg(test)]
    {
        held.search.collected += _collected;
    }
    if !quiet(&held) {
        return;
    }
    #[cfg(test)]
    if held.search.hold_idle {
        return;
    }
    let rest = crate::rest();
    if held.search.off || !rest.away || !rest.on_power {
        return;
    }
    // An index another device wrote since, or that a merge moved, is no longer this device's
    // to compact.
    held.search
        .last_written
        .retain(|index, last| is_newest(peer, *index, last.head));
    let state = &*held;
    let due = state
        .search
        .last_written
        .iter()
        .filter(|(index, last)| {
            !last.looked
                && state
                    .graph
                    .get(**index)
                    .is_some_and(|node| node.access.can_edit() && !node.locked)
        })
        .map(|(index, last)| (*index, last.head))
        .min_by_key(|(index, _)| *index);
    let Some((index, head)) = due else {
        return;
    };
    held.search.writing.insert(index);
    let cap = held.search.merge_bytes();
    let (peer, shared, tasks_held) = (Arc::clone(peer), Arc::clone(shared), tasks.clone());
    tasks.spawn(async move {
        let compacted = compact_past(&peer, index, head, cap).await;
        // Sent before it stops counting as busy, as a batch is.
        tasks_held.sync(&peer, &shared);
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.search.writing.remove(&index);
        match compacted {
            Ok(true) => {
                #[cfg(test)]
                {
                    held.search.idle_compactions += 1;
                }
                held.search.last_wrote(index, peer.local_head(index));
            }
            // Looked at again after this device's next write: an idle pass is never urgent.
            Ok(false) | Err(_) => {
                if let Err(error) = compacted {
                    eprintln!(
                        "be-host: compacting the search index {index} while idle failed: {error}"
                    );
                }
                if let Some(last) = held.search.last_written.get_mut(&index)
                    && last.head == head
                {
                    last.looked = true;
                }
            }
        }
        held.progressed += 1;
        drop(held);
        crate::changes::wake();
    });
}

/// While the host is quiet as `compact_idle_indexes` needs it (nothing written, sent, read for
/// search or waiting, no module working) and nothing is being imported, removes what part
/// writers sealed that nothing names (`Peer::collect_unnamed`): a compaction let go of, a
/// module's writer dropped. The parts of `sealing`, the open blocks owing a seal, are left for
/// a later round. It runs in the loop, holding no await, and only while something is noted.
/// Answers how many objects it removed.
fn collect_unnamed(peer: &Peer<Store>, sealing: &HashSet<Uuid>) -> usize {
    if peer.commits().vault().unnamed_count() == 0 {
        return 0;
    }
    match peer.collect_unnamed(sealing) {
        Ok(removed) => removed,
        Err(error) => {
            eprintln!("be-host: collecting unnamed parts failed: {error}");
            0
        }
    }
}

async fn index(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    replicas: &mut Replicas,
    tasks: &Tasks,
    clock: &be_block_client::Clock,
) -> bool {
    let (batches, roots, more) = {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        if held.search.off {
            held.search.reading = None;
            return false;
        }
        let roots = unindexed_roots(&mut held);
        let state = &mut *held;
        let (graph, named) = (&state.seen.graph, &state.search.named);
        // Asked only of what waits for an index: nothing does on most passes.
        let waits = !(state.search.parked.is_empty() && state.search.moving.is_empty());
        let roots_naming: HashSet<Uuid> = waits
            .then(|| graph.below(BlockParent::Root))
            .into_iter()
            .flatten()
            .filter_map(|node| index_of(graph, named, node.id))
            .collect();
        state.search.release_parked(
            |index| {
                peer.local_head(index).is_some()
                    || graph.get(index).is_some_and(|node| node.head.is_some())
            },
            |index| roots_naming.contains(&index),
        );
        state.search.release_failing(Some(clock.now()));
        state.search.release_moving(
            clock.now(),
            |index| index_heads(peer, graph, index),
            |index| roots_naming.contains(&index),
        );
        held.search
            .release_partial(|content_type| be_block_type_host::kind_of(content_type).is_some());
        held.search
            .set_attached(peer.is_attached() || peer.is_local());
        {
            let state = &mut *held;
            let graph = &state.seen.graph;
            state.search.release_unplaced(
                |missing| graph.get(missing).is_some(),
                |missing| {
                    let query = GraphQuery::Block(missing);
                    graph.ready(query) || graph.failure(query).is_some()
                },
                |block, missing| view_starts_below(graph, block, missing),
            );
            // Not while a move made here may yet be refused, which the mirror shows already.
            state
                .search
                .release_held_back(graph.revision, |search, top| {
                    !matches!(place(graph, top), Place::Detached(_) | Place::Unknown)
                        && !graph.changing(top)
                        && search.moved_from(peer, top).is_none()
                });
        }
        if held.search.dirty.is_empty() {
            held.search.reading = None;
        }
        if held.search.dirty.is_empty() && held.search.gathered.is_empty() {
            let settles = match held.search.writing.is_empty() {
                true => held.search.settled(),
                false => HashMap::new(),
            };
            held.search.writing.extend(settles.keys().copied());
            drop(held);
            make_indexes(peer, shared, tasks, roots);
            settle_indexes(peer, shared, tasks, settles, clock);
            return false;
        }
        let looked = held.search.look();
        let taken = looked.len();
        let mut batches: BTreeMap<Uuid, Vec<Uuid>> = BTreeMap::new();
        let mut kept = BTreeSet::new();
        for block in looked {
            let placed = match (held.graph.get(block), held.search.caught.get(&block)) {
                (None, Some(caught)) => Place::Root(caught.root),
                _ => place(&held.graph, block),
            };
            let root = match placed {
                // The mirror is asked for what it lacks on the block's way up (`Owner::Search`),
                // and the block waits for it rather than leaving the index for good.
                Place::Unknown => {
                    match missing_above(&held.graph, block) {
                        Some(missing) if held.search.may_wait_to_place() => {
                            held.search.wait_to_place(block, missing);
                        }
                        Some(_) => {
                            kept.insert(block);
                        }
                        None if held.graph.fetching() => {
                            kept.insert(block);
                        }
                        None => {}
                    }
                    continue;
                }
                Place::Detached(top) => {
                    held.search.hold_back(top, block);
                    forget_let_go(peer, block);
                    continue;
                }
                Place::Root(root) if held.graph.get(block).is_some() => {
                    match goes(&held, peer, block, root) {
                        Goes::Now => root,
                        Goes::Soon => {
                            kept.insert(block);
                            continue;
                        }
                        Goes::Behind(top) => {
                            held.search.hold_back(top, block);
                            continue;
                        }
                    }
                }
                Place::Skip => {
                    held.search.forget(block);
                    forget_let_go(peer, block);
                    continue;
                }
                Place::Root(root) => root,
            };
            if !held
                .graph
                .get(root)
                .is_some_and(|root| root.access.can_edit())
            {
                held.search.forget(block);
                forget_let_go(peer, block);
                continue;
            }
            match index_of(&held.graph, &held.search.named, root) {
                Some(index) if held.search.writing.contains(&index) => {
                    kept.insert(block);
                }
                Some(index) => {
                    held.search.creating.remove(&root);
                    batches.entry(index).or_default().push(block);
                }
                // Its index is being made or named, or soon will be (a workspace made here is
                // given one once its creation settles, `unindexed`): queued again once it is,
                // and until then nothing this device made there is indexed.
                None if held.search.creating.contains_key(&root)
                    || will_want_index(&held, root) =>
                {
                    held.search.waiting.insert(block);
                }
                None => {}
            }
        }
        // What was gathered for an index is written once nothing more for it turns up.
        let mut gathered = held.search.gathered.keys();
        let first = match gathered.find(|index| !batches.contains_key(*index)) {
            Some(index) => Some((*index, Vec::new())),
            None => batches.pop_first(),
        };
        kept.extend(batches.into_values().flatten());
        // Blocks that left the queue make room to look at more of it.
        let more = kept.len() < taken && !held.search.dirty.is_empty();
        held.search.dirty.extend(kept);
        held.search
            .writing
            .extend(first.iter().map(|(index, _)| *index));
        (first, roots, more)
    };
    make_indexes(peer, shared, tasks, roots);
    // The batch's task wakes the loop for the next block when it finishes.
    let moved = batches.is_some() || more;
    if batches.is_none() && more {
        tasks.next_pass();
    }
    if let Some((index, blocks)) = batches {
        // What the index holds now: each block's entries say which documents it answered before
        // and which parts' text is held. An index that cannot be loaded gives no entries, so
        // each block is read whole and removes nothing.
        let head = head_of(peer, index).await;
        let kept = {
            let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
            held.search.reading.take()
        };
        let mut reading = match (kept, head) {
            (Some(kept), Some(head)) if (kept.index, kept.head) == (index, head) => Some(kept),
            (_, Some(head)) => load(peer, index, head).await.ok().map(|content| Reading {
                index,
                head,
                table: content.index().table(),
                content,
            }),
            (_, None) => None,
        };
        let (parts, pace) = (PeerParts::new(peer), Pace::new());
        let mut blocks = VecDeque::from(blocks);
        // The blocks the index has nothing to take of.
        let mut done = Vec::new();
        let mut gathered = {
            let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
            held.search.gathered.remove(&index).unwrap_or_default()
        };
        // One block read a round: asking its type for text or the server for its log holds up the
        // loop, so edits and opens queued meanwhile go first and the rest wait for the next round.
        let mut again = false;
        while let Some(block) = blocks.pop_front() {
            // It changed since it was gathered: written as it was before it is read again.
            if gathered.blocks.contains(&block) {
                blocks.push_front(block);
                again = true;
                break;
            }
            let whole = shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .search
                .whole
                .remove(&block);
            let held = match &mut reading {
                Some(Reading { content, table, .. }) => content
                    .entries_of(table, &parts, block.as_bytes())
                    .await
                    .unwrap_or_default(),
                None => Vec::new(),
            };
            // None: held back (a commit or part that could not be read), so not put.
            let Some(read) = puts_of(peer, shared, replicas, block, &held, whole).await else {
                let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                if whole {
                    held.search.whole.insert(block);
                }
                if held.search.read_failed(block) {
                    let listed = held.search.caught.get(&block).copied();
                    if let Err(error) = peer.let_go(block, listed) {
                        eprintln!("be-host: could not keep {block} to index again: {error}");
                    }
                    done.push(block);
                }
                break;
            };
            // Failures count the reads in a row that failed.
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .search
                .read(block);
            forget_let_go(peer, block);
            let Read::Changes(put, removed) = read else {
                done.push(block);
                if pace.over() {
                    break;
                }
                continue;
            };
            if put.is_empty() && removed.is_empty() {
                done.push(block);
                break;
            }
            gathered.batch.put.extend(put);
            gathered.batch.removed.extend(removed);
            gathered.blocks.push(block);
            gathered.whole.extend(whole.then_some(block));
            break;
        }
        let bytes = {
            let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
            for block in done {
                held.search.put(block);
            }
            let last = blocks.is_empty();
            held.search.dirty.extend(blocks);
            held.search.reading = reading;
            if gathered.blocks.is_empty() {
                held.search.writing.remove(&index);
                tasks.next_pass();
                return true;
            }
            if !(last || again || gathered.full()) {
                held.search.gathered.insert(index, gathered);
                held.search.writing.remove(&index);
                tasks.next_pass();
                return true;
            }
            held.search.merge_bytes()
        };
        let Gathered {
            batch,
            blocks,
            whole,
        } = gathered;
        let (peer, shared, tasks_held) = (Arc::clone(peer), Arc::clone(shared), tasks.clone());
        let clock = clock.clone();
        tasks.spawn(async move {
            let written = match injected_failure(&shared) {
                Some(failed) => Err(failed),
                None => write(&peer, index, batch, bytes).await,
            };
            // Sent before the batch stops counting as busy, so the host is never idle with the
            // sealed commit unsent.
            tasks_held.sync(&peer, &shared);
            {
                let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                held.search.writing.remove(&index);
                match written {
                    // Every answer is read again, whichever index it read.
                    Ok(Some(needs_text)) => {
                        held.search.wrote(index, peer.local_head(index));
                        #[cfg(test)]
                        {
                            held.search.blocks_written += blocks.len();
                            held.search.batches_written += 1;
                        }
                        for block in blocks {
                            held.search.put(block);
                        }
                        held.search.forget_answers();
                        held.search.reread(
                            needs_text
                                .iter()
                                .filter_map(|doc| Uuid::from_slice(&doc.block).ok()),
                        );
                    }
                    // Not on this device yet: made by a command still queued.
                    Ok(None) => held.search.park(index, blocks),
                    // Written again once the index's head moves on, or after a while: another
                    // device keeps publishing it, and trying at once would only read the parts
                    // of heads already let go again.
                    Err(Unwritten::Moved(_)) => {
                        let heads = index_heads(&peer, &held.graph, index);
                        held.search.hold_moving(index, blocks, heads, clock.now());
                    }
                    // Out of reach: written on the next connection, with no error shown.
                    Err(Unwritten::Unreachable(_)) => {
                        held.search.write_unreachable(index, blocks, whole);
                    }
                    // Written into the empty index, with every other block once the root is
                    // caught up again.
                    Err(Unwritten::Damaged(_)) => {
                        held.search.remade(index);
                        held.search.reread(blocks);
                    }
                    // Queued again: what failed may not fail twice. An index that fails every
                    // write waits, and says why. Only the blocks read are: one whose commit
                    // could not be read was left out above, and its read failures count apart.
                    Err(Unwritten::Failed(error)) => {
                        if held.search.write_failed(index, blocks, whole, clock.now()) {
                            held.error = Some(format!("Indexing for search failed: {error}"));
                        }
                    }
                }
            }
            crate::changes::wake();
        });
    }
    moved
}

/// A write a test makes fail (`Searching::fail_writes`).
#[cfg(test)]
fn injected_failure(shared: &Mutex<Shared>) -> Option<Unwritten> {
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    let left = &mut held.search.fail_writes;
    (*left > 0).then(|| {
        *left -= 1;
        Unwritten::Failed("a write the test failed".to_owned())
    })
}

#[cfg(not(test))]
fn injected_failure(_: &Mutex<Shared>) -> Option<Unwritten> {
    None
}

/// The workspaces in the mirror this device may edit that name no index yet, each marked as
/// being made: every workspace gets its index as soon as a device that edits it sees it, so
/// naming it never lands in the middle of someone's work. Looked for again only when the
/// graph moved.
fn unindexed_roots(held: &mut Shared) -> Vec<(Uuid, Uuid)> {
    let revision = held.graph.revision;
    if held.search.scanned == Some(revision) {
        return Vec::new();
    }
    held.search.scanned = Some(revision);
    let state = &mut *held;
    let graph = &state.seen.graph;
    state
        .search
        .prune_given_up(|root| graph.get(root).map(|node| node.access));
    let roots = unindexed(held);
    roots
        .into_iter()
        .map(|root| {
            let index = Uuid::now_v7();
            held.search.creating.insert(root, index);
            (root, index)
        })
        .collect()
}

/// Whether `root` is a workspace this device may edit that names no index and is not left
/// alone: one `unindexed` gives an index, now or once its creation settles.
fn will_want_index(held: &Shared, root: Uuid) -> bool {
    held.graph.get(root).is_some_and(|node| {
        node.parent == Some(BlockParent::Root)
            && node.content_type == be_block::WORKSPACE_TYPE
            && node.access.can_edit()
            && !node.metadata.contains(&SEARCH_INDEX)
            && !held.search.named.contains_key(&root)
            && !held.search.excluded(root, held.graph.revision, node.access)
    })
}

/// The workspaces in the mirror this device may edit that name no index and have none being
/// made.
pub(crate) fn unindexed(held: &Shared) -> Vec<Uuid> {
    held.graph
        .below(BlockParent::Root)
        .filter(|node| {
            node.content_type == be_block::WORKSPACE_TYPE
                && node.access.can_edit()
                && !node.locked
                && !node.metadata.contains(&SEARCH_INDEX)
                // A workspace made here (My files, on signing in) is in the mirror before the
                // peer kept its creation, which pins the root of its log that the index's own
                // parent record names: until then an index under it is refused as locked. Its
                // creation settling moves the graph on, which looks again.
                && !held.graph.changing(node.id)
        })
        .filter(|node| {
            !held.search.creating.contains_key(&node.id)
                && !held.search.named.contains_key(&node.id)
                && !held
                    .search
                    .excluded(node.id, held.graph.revision, node.access)
        })
        .map(|node| node.id)
        .collect()
}

/// Whether some workspace wants an index it has none of, as the worker's `busy` asks: worked
/// out again only when the graph or the sets that decide it changed.
pub(crate) fn wants_index(held: &Shared) -> bool {
    let key = WantKey {
        graph: held.graph.revision,
        creating: held.search.creating.len(),
        named: held.search.named.len(),
        failed: held.search.failed.len(),
        given_up: held.search.given_up.len(),
        caught_up: held.search.caught_up.len(),
        catching: held.search.catching.len(),
        confirming: held.search.confirming.len(),
        settle: held.search.settle.len(),
        connected: held.connected,
    };
    if let Some((cached, wants)) = held.search.wants.get()
        && cached == key
    {
        return wants;
    }
    let wants = !unindexed(held).is_empty() || !catch_ups_due(held, held.connected).is_empty();
    held.search.wants.set(Some((key, wants)));
    wants
}

fn make_indexes(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    tasks: &Tasks,
    roots: Vec<(Uuid, Uuid)>,
) {
    for (root, index) in roots {
        let (peer, shared, tasks_held) = (Arc::clone(peer), Arc::clone(shared), tasks.clone());
        tasks.spawn(async move {
            let made = make_index(&peer, root, index).await;
            tasks_held.sync(&peer, &shared);
            {
                let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                match made {
                    Ok(()) => held.search.made.push((root, index)),
                    Err(error) => {
                        let revision = held.graph.revision;
                        held.search.make_failed(root, revision);
                        if !not_there_yet(&error) {
                            held.error = Some(format!("Making a search index failed: {error}"));
                        }
                    }
                }
            }
            crate::changes::wake();
        });
    }
}

/// What reading a block for its index found (`puts_of`).
enum Read {
    /// The index has nothing to take of it, told without reading it.
    Held,
    /// It was read: what to put, and what to remove.
    Changes(Vec<Put>, Vec<(DocId, be_lib_search::Commit)>),
}

/// What a block's documents hold at its head: its name, and each document its type answers
/// `search-text` with. A type that answers nothing is found by its name alone. The name is the
/// one the indexed commit carries: a rename is a commit of its own, which reaches the indexer
/// before the mirror reads the block's new name, and the index keeps only one entry for a
/// commit, so a name read anywhere else could be the old one for good.
/// A block's documents to put at its head, and those the index holds for it that its type no
/// longer answers, to remove. `held` is what the index holds for the block: the parts whose text
/// it has are handed to the type as indexed, so it does not read them again.
async fn puts_of(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    replicas: &mut Replicas,
    block: Uuid,
    held: &[be_lib_search::Entry],
    whole: bool,
) -> Option<Read> {
    let Some((content_type, head)) = ({
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        match held.graph.get(block) {
            Some(node) => Some((node.content_type, node.head)),
            None => held
                .search
                .caught
                .get(&block)
                .map(|caught| (caught.content_type, caught.head)),
        }
    }) else {
        // Gone from the mirror and from what a catch-up named: nothing to index.
        return Some(Read::Held);
    };
    let caught_head = shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .search
        .caught
        .get(&block)
        .and_then(|caught| caught.head);
    // A block a catch-up named is read at the head it was listed at, unless this device holds
    // a newer one (an edit not sent yet); a local head that lags the server's is not used, and
    // a local head that is not a descendant (a concurrent edit not sent) is indexed once it is
    // sent. The walk between the two is what it costs.
    let mut walked = false;
    let head = match (peer.local_head(block), caught_head) {
        (Some(local), Some(listed)) if local != listed => {
            walked = true;
            match peer.descends(local, listed).await {
                Ok(true) => Some(local),
                _ => Some(listed),
            }
        }
        (Some(local), _) => Some(local),
        (None, listed) => listed.or(head),
    };
    let Some(head) = head else {
        // A block no one has written to has nothing to index.
        return Some(Read::Held);
    };
    // A commit that cannot be fetched now (a connection, a key) is held back: the block is not
    // put, and a catch-up that listed it does not move its watermark past it.
    #[cfg(test)]
    if failed_read(block) {
        return None;
    }
    // A head the index already holds the block at, put in full, is not read again, only its
    // log: a commit is queued once as its replica seals it and again as it settles here (a
    // local account's), and an append or a redaction queues a block whose head stays.
    let at_head = held.iter().find(|entry| {
        entry.doc.key.is_empty()
            && !entry.is_removed()
            && entry.commit.id == *head.hash().as_bytes()
    });
    if at_head.is_some_and(|entry| !entry.partial) && !whole {
        let logged = be_block_type_host::kind_of(content_type).is_some_and(|kind| kind.log);
        if !logged && !walked {
            return Some(Read::Held);
        }
        let (put, removed) = log_puts(peer, shared, replicas, block, content_type, held).await?;
        return Some(Read::Changes(put, removed));
    }
    let Ok(commit) = peer.load_head(block, head).await else {
        return None;
    };
    // The commit's own time, which the server cannot read: stored as it is, and compared as
    // believed (`Commit::believed`).
    let at = be_lib_search::Commit {
        time: commit.time,
        id: *head.hash().as_bytes(),
    };
    let name = BlockMetadata::decode(&commit.metadata)
        .ok()
        .and_then(|metadata| metadata.name())
        .unwrap_or_default();
    // Its module is started if it is not running, as for a block opened, to read the text. A
    // type no module on this device has (an app not installed here), or whose module does not
    // start, is put by its name alone, marked partial: a device whose module reads it puts the
    // same commit in full, which replaces it (`Put::partial`), and searches here stay complete.
    let readable = has_module(shared, replicas, content_type)
        && !held_off(shared, content_type)
        && replicas.modules.kind(content_type).await.is_some();
    if !readable {
        let put = Put {
            doc: DocId {
                block: block.as_bytes().to_vec(),
                key: String::new(),
            },
            commit: at,
            source: None,
            text: Some(Text {
                name,
                body: String::new(),
            }),
            partial: true,
        };
        shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .search
            .partial
            .entry(content_type)
            .or_default()
            .insert(block);
        // The index may hold it so at this head already.
        let put = at_head.is_none().then_some(put);
        return Some(Read::Changes(put.into_iter().collect(), Vec::new()));
    }
    let indexed: Vec<[u8; 32]> = held
        .iter()
        .filter(|entry| !whole && !entry.is_removed())
        .filter_map(|entry| entry.source)
        .collect();
    // A type that cannot be asked, or breaks the rules, is held back as a part that could not
    // be read is: its text is never put in part.
    let Some(Some(mut documents)) = documents_of(
        peer,
        shared,
        replicas,
        content_type,
        &commit,
        None,
        &indexed,
    )
    .await
    else {
        return None;
    };
    if !documents.iter().any(|document| document.key.is_empty()) {
        documents.push(be_block_content::SearchDocument {
            key: String::new(),
            source: None,
            name: None,
            body: Some(String::new()),
        });
    }
    // The type answered every document of its content, so one it no longer answers is removed;
    // its log's documents are the log's (`log_puts`).
    let answers: HashSet<&str> = documents
        .iter()
        .map(|document| document.key.as_str())
        .collect();
    let mut removed: Vec<(DocId, be_lib_search::Commit)> = held
        .iter()
        .filter(|entry| {
            !entry.is_removed()
                && !entry.doc.key.starts_with(LOG_KEY)
                && !answers.contains(entry.doc.key.as_str())
        })
        .map(|entry| (entry.doc.clone(), at))
        .collect();
    let puts = documents
        .into_iter()
        .map(|document| {
            let text = match (document.key.is_empty(), document.body) {
                (true, body) => Some(Text {
                    name: name.clone(),
                    body: capped(body.unwrap_or_default()),
                }),
                (false, Some(body)) => Some(Text {
                    name: document.name.unwrap_or_default(),
                    body: capped(body),
                }),
                // Its source is a part whose text the index holds.
                (false, None) => None,
            };
            Put {
                doc: DocId {
                    block: block.as_bytes().to_vec(),
                    key: document.key,
                },
                commit: at,
                source: document.source.map(|source| *source.hash().as_bytes()),
                text,
                partial: false,
            }
        })
        .collect();
    let mut puts: Vec<Put> = puts;
    let (logged, gone) = log_puts(peer, shared, replicas, block, content_type, held).await?;
    puts.extend(logged);
    removed.extend(gone);
    Some(Read::Changes(puts, removed))
}

/// The commit a redacted log document's removal is as of: the server's clock now, after every
/// entry that changed it, or just after the commit the index holds it at (`kept`) when that is
/// later, as when the clock's estimate lags the arrival of the edit that put it. A removal at
/// or before what the index holds would lose to it, and the text would stay found.
pub(crate) fn redaction_commit(
    kept: Option<be_lib_search::Commit>,
    key: &str,
    now: i64,
) -> be_lib_search::Commit {
    be_lib_search::Commit {
        time: kept.map_or(now, |kept| now.max(kept.time.saturating_add(1))),
        id: *be_lib_parts::Hash::of(key.as_bytes()).as_bytes(),
    }
}

/// The prefix of a log document's key, which the place of the entry it is follows.
const LOG_KEY: &str = "log.";

/// How many entries of a block's log one indexing round reads at most; past them the block
/// is queued again.
const LOG_PER_ROUND: u64 = 4 * be_block_type_host::LOG_SEARCHED as u64;

/// The documents a block's signed log changes (`Replicas::search_log`), for a type with one: a
/// document per entry its type says is searchable, keyed by its place (`LOG_KEY`), put or
/// removed as of the entry that last changed it (when the server took it, which a later entry
/// never precedes). It reads on from the entry after the furthest the index holds a document of, a
/// round at a time, and what the index holds as it reads it is left out. None when
/// the log could not be read now (offline with nothing kept), held back as a commit is.
async fn log_puts(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    replicas: &mut Replicas,
    block: Uuid,
    content_type: Uuid,
    held: &[be_lib_search::Entry],
) -> Option<(Vec<Put>, Vec<(DocId, be_lib_search::Commit)>)> {
    if !be_block_type_host::kind_of(content_type).is_some_and(|kind| kind.log) {
        return Some((Vec::new(), Vec::new()));
    }
    let mut from = held
        .iter()
        .filter_map(|entry| entry.doc.key.strip_prefix(LOG_KEY)?.parse::<u64>().ok())
        .max()
        .map_or(0, |furthest| furthest + 1);
    let start = from;
    let (mut puts, mut removed) = (Vec::new(), Vec::new());
    // What was redacted since says nothing any more, whoever redacted it, and nothing after
    // brings it back (`search_log`): its removal outlasts what the index holds of it.
    let now = peer
        .server_now()
        .unwrap_or_else(be_block_commit::now_milliseconds);
    let redacted = shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .search
        .redacted
        .remove(&block)
        .unwrap_or_default();
    for seq in redacted {
        let doc = DocId {
            block: block.as_bytes().to_vec(),
            key: format!("{LOG_KEY}{seq}"),
        };
        let kept = held
            .iter()
            .find(|entry| entry.doc == doc)
            .map(|entry| entry.commit);
        let commit = redaction_commit(kept, &doc.key, now);
        removed.push((doc, commit));
    }
    loop {
        let searched = match replicas
            .search_log((peer, shared), block, content_type, from)
            .await
        {
            Ok(searched) => searched,
            Err(be_block_type_host::NotSearched::Read(_)) => return None,
            Err(_) => return Some((puts, removed)),
        };
        for change in searched.changes {
            let doc = DocId {
                block: block.as_bytes().to_vec(),
                key: format!("{LOG_KEY}{}", change.place),
            };
            let commit = be_lib_search::Commit {
                time: change.arrival,
                id: *be_lib_parts::Hash::of(change.id.as_bytes()).as_bytes(),
            };
            let mut same = held.iter().filter(|entry| entry.doc == doc);
            if same.any(|entry| entry.commit == commit) {
                continue;
            }
            match change.text {
                Some(text) => puts.push(Put {
                    doc,
                    commit,
                    source: None,
                    text: Some(Text {
                        name: String::new(),
                        body: capped(text),
                    }),
                    partial: false,
                }),
                None => removed.push((doc, commit)),
            }
        }
        if searched.next <= from || searched.next >= searched.size {
            return Some((puts, removed));
        }
        from = searched.next;
        // The rest waits for the next round.
        if from - start >= LOG_PER_ROUND {
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .search
                .sealed(block);
            return Some((puts, removed));
        }
    }
}

/// Whether this device has a module for `content_type`, running or not; a test can say it has
/// none (`Searching::no_module`).
fn has_module(shared: &Mutex<Shared>, replicas: &Replicas, content_type: Uuid) -> bool {
    #[cfg(test)]
    if shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .search
        .no_module
        .contains(&content_type)
    {
        return false;
    }
    #[cfg(not(test))]
    let _ = shared;
    replicas.has_module(content_type)
}

/// Whether a test has the indexer take `content_type`'s module as not running
/// (`Searching::not_running`).
#[cfg(test)]
fn held_off(shared: &Mutex<Shared>, content_type: Uuid) -> bool {
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .search
        .not_running
        .contains(&content_type)
}

#[cfg(not(test))]
fn held_off(_: &Mutex<Shared>, _: Uuid) -> bool {
    false
}

/// `text` cut at `MAX_TEXT` bytes, on a character.
pub(crate) fn capped(mut text: String) -> String {
    if text.len() > MAX_TEXT {
        let mut end = MAX_TEXT;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    text
}

/// A commit's searchable documents, as its type answers `search-text` (only `keys`, when
/// some are named; no body for one whose source is in `indexed`, part hashes): `Some(None)`
/// when the type breaks the rules or cannot be asked, and None when a part could not be read.
async fn documents_of(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    replicas: &mut Replicas,
    content_type: Uuid,
    commit: &be_block_commit::Commit,
    keys: Option<Vec<String>>,
    indexed: &[[u8; 32]],
) -> Option<Option<Vec<be_block_content::SearchDocument>>> {
    match replicas
        .search_text(
            (peer, shared),
            content_type,
            &commit.manifest,
            keys,
            indexed,
        )
        .await
    {
        Ok(searched) => {
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .search
                .parts_read += searched.read.len() as u64;
            Some(Some(searched.documents))
        }
        // A part that could not be read (offline, a key): held back, as a commit is.
        Err(be_block_type_host::NotSearched::Read(_)) => None,
        Err(_) => Some(None),
    }
}

/// A document's text at `head`, the block's head the mirror holds, for a snippet: `Ok(None)` when
/// the block has no head or no such text, and `Err` when it could not be read now (the commit, a
/// part, or its type module: `NotSearched::Type` is as often a module busy or starting under load
/// as one that cannot answer, so it is not taken for an answer), which a later show tries again.
async fn text_of(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    replicas: &mut Replicas,
    (block, head): (Uuid, Option<CommitId>),
    content_type: Uuid,
    key: &str,
) -> Result<Option<String>, ()> {
    // A log document's text is its entry's as the entries after it left it.
    if let Some(place) = key
        .strip_prefix(LOG_KEY)
        .and_then(|place| place.parse::<u64>().ok())
    {
        let mut text = None;
        let mut from = place;
        while from - place < LOG_PER_ROUND {
            let searched = replicas
                .search_log((peer, shared), block, content_type, from)
                .await
                .map_err(drop)?;
            for change in searched.changes {
                if change.place == place {
                    text = change.text;
                }
            }
            if searched.next <= from || searched.next >= searched.size {
                break;
            }
            from = searched.next;
        }
        return Ok(text);
    }
    let Some(head) = head else {
        return Ok(None);
    };
    let commit = peer.load_head(block, head).await.map_err(drop)?;
    let keys = Some(vec![key.to_owned()]);
    let documents = documents_of(peer, shared, replicas, content_type, &commit, keys, &[])
        .await
        .flatten()
        .ok_or(())?;
    Ok(documents
        .into_iter()
        .find(|document| document.key == key)
        .and_then(|document| document.body))
}

/// Makes `root`'s index, empty: in a task, beside the worker's loop, offline-first like any
/// create; `name_indexes` then names it in the root's metadata.
pub(crate) async fn make_index<S: ObjectStore>(
    peer: &Peer<S>,
    root: Uuid,
    index: Uuid,
) -> Result<(), be_block_client::ClientError> {
    peer.create_block(
        index,
        SEARCH_INDEX_TYPE,
        BlockParent::Block(root),
        &BlockMetadata::default(),
        false,
    )
    .await?;
    let empty = SearchIndexContent::default();
    let write = Write::encoded(SEARCH_INDEX_TYPE, empty.parts(), None)
        .described(Vec::new(), be_block_content::derived_metadata(&empty));
    peer.seal(index, write).await?;
    Ok(())
}

/// A failure that passes by itself, so no error is shown: the server does not hold the root
/// yet (its own create still on its way), and the index is made again when the mirror next
/// changes; or the server could not be reached (offline, or the keys of the root could not be
/// asked for), and it is made again on the next connection (`Searching::reconnected`).
pub(crate) fn not_there_yet(error: &be_block_client::ClientError) -> bool {
    error.is_unreachable()
        || matches!(
            error,
            be_block_client::ClientError::Refused(be_block_protocol::ErrorCode::BlockNotFound, _)
        )
}

/// Names a made index in its root's metadata, as a define command does: in the loop, so the
/// root's open replica is told its head moved here rather than meeting a stranger's commit.
async fn name_indexes(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    replicas: &mut Replicas,
    tasks: &Tasks,
) {
    // A root whose open replica holds edits not sealed yet waits until they are: a define
    // under a moving session loses, and trying again each round would starve the loop.
    let made: Vec<(Uuid, Uuid)> = {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        // A root left, or one this account may no longer edit, has no index to name.
        let (named, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut held.search.made)
            .into_iter()
            .partition(|(root, _)| {
                held.graph
                    .get(*root)
                    .is_some_and(|node| node.access.can_edit() && !node.locked)
            });
        for (root, _) in gone {
            held.search.drop_made(root);
        }
        // A workspace the server has names an index only once the server took that: refused, it
        // would be named for everyone in it, or among this person's unsent edits.
        let untaken = |root: Uuid, index: Uuid| peer.uncreated(index) && !peer.uncreated(root);
        let (ready, waiting): (Vec<_>, Vec<_>) = named
            .into_iter()
            .partition(|(root, index)| replicas.settled(*root) && !untaken(*root, *index));
        held.search.untaken = waiting
            .iter()
            .filter(|(root, index)| untaken(*root, *index))
            .count();
        held.search.made = waiting;
        ready
    };
    for (root, index) in made {
        let defined = peer
            .define(root, |metadata| {
                metadata.insert(&SEARCH_INDEX, &BlockRef(index));
            })
            .await;
        if let Ok(summary) = &defined
            && let Some(head) = peer.head_of(summary)
        {
            replicas.moved_here(root, head);
        }
        // The define is a commit in the outbox: sent now, not at some later drain, so the
        // host never sits idle with it unsaved.
        if defined.is_ok() {
            tasks.sync(peer, shared);
        }
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        match defined {
            // The mirror takes the name at once, and settles: it is defined already.
            Ok(_) => {
                held.search.creating.remove(&root);
                held.search.named.insert(root, index);
                let waiting = std::mem::take(&mut held.search.waiting);
                held.search.dirty.extend(waiting);
                if peer.is_attached() {
                    let drains = held.progress.drains;
                    held.search.confirming.insert(
                        root,
                        Confirm {
                            read: false,
                            drains,
                        },
                    );
                }
                held.graph.update(root, |node| {
                    node.metadata.insert(&SEARCH_INDEX, &BlockRef(index));
                });
                held.graph.settle(root);
            }
            // Most often a session that kept moving the root: named again next round, a few
            // times; a refusal, or too many, leaves the root without an index.
            Err(error) => {
                let tries = held.search.tries.entry(root).or_default();
                *tries += 1;
                match matches!(error, be_block_client::ClientError::Refused(..)) || *tries >= 8 {
                    true => {
                        let access = held
                            .graph
                            .get(root)
                            .map_or(Access::default(), |node| node.access);
                        held.search.give_up(root, access);
                        held.error = Some(format!("Naming a search index failed: {error}"));
                    }
                    false => held.search.made.push((root, index)),
                }
            }
        }
    }
}

/// Starts the catch-up of each root this device may edit whose index is named and has not
/// been caught up since this device connected (projects/be3/guides/blocks/host.md, "Catching up"): commits
/// from devices that never index, and blocks that left the tree, are found by what
/// `Query::Tree` lists after the index's watermark.
fn start_catch_ups(peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>, tasks: &Tasks) {
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    if held.search.off {
        return;
    }
    if !peer.is_attached() || !held.connected {
        held.search.caught_up.clear();
        return;
    }
    let due = catch_ups_due(&held, true);
    // What earlier catch-ups let go is read again, here or after a restart.
    if !due.is_empty() {
        for (block, listed) in peer.let_go_blocks() {
            let mirrored = held.graph.get(block).is_some();
            held.search.retry(block, listed.filter(|_| !mirrored));
        }
    }
    for (root, index) in due {
        held.search.catching.insert(root);
        let (peer, shared, tasks_held) = (Arc::clone(peer), Arc::clone(shared), tasks.clone());
        tasks.spawn(async move {
            let caught = catch_up(&peer, &shared, root, index).await;
            {
                let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                held.search.catching.remove(&root);
                match caught {
                    Ok(true) => held.search.was_caught_up(root),
                    // No head yet: tried again when the graph next moves.
                    Ok(false) => {
                        let revision = held.graph.revision;
                        held.search.failed.insert(root, revision);
                    }
                    Err(error) if error.is_unreachable() => {}
                    Err(error) => {
                        held.search.was_caught_up(root);
                        held.error = Some(format!("Catching up a search index failed: {error}"));
                    }
                }
                held.search.catch_again.remove(&root);
            }
            tasks_held.sync(&peer, &shared);
            crate::changes::wake();
        });
    }
}

/// The roots a catch-up is due for: this device may edit them, their index is named and has not
/// been caught up since it connected. None while it is not connected.
pub(crate) fn catch_ups_due(held: &Shared, attached: bool) -> Vec<(Uuid, Uuid)> {
    if held.search.off || !attached {
        return Vec::new();
    }
    held.graph
        .below(BlockParent::Root)
        .filter(|node| {
            node.content_type == be_block::WORKSPACE_TYPE
                && node.access.can_edit()
                && !node.locked
                && !held
                    .search
                    .excluded(node.id, held.graph.revision, node.access)
        })
        .filter_map(|node| {
            let index = index_of(&held.graph, &held.search.named, node.id)?;
            let idle = !held.search.catching.contains(&node.id)
                && !held.search.caught_up.contains(&node.id)
                && !held.search.creating.contains_key(&node.id)
                && !held.search.confirming.contains_key(&node.id);
            idle.then_some((node.id, index))
        })
        .collect()
}

/// Catches `root`'s index up, a page of `Query::Tree` at a time from its watermark: each
/// page queues the blocks it lists and leaves a settle with the watermark it reaches (all
/// before the page's last sequence, which the next page may share), so a catch-up that is
/// interrupted resumes from the last page that was indexed. False while the index has no head
/// here.
async fn catch_up(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    root: Uuid,
    index: Uuid,
) -> Result<bool, be_block_client::ClientError> {
    const PAGE: u32 = 200;
    // The server's, not the one last heard of: what others wrote while this device was away says
    // how far they came, and may be damaged.
    let head = match server_head(peer, index).await {
        Some(head) => Some(head),
        None => head_of(peer, index).await,
    };
    let Some(head) = head else {
        return Ok(false);
    };
    let since = match load(peer, index, head).await {
        Ok(content) => content.index().watermark(),
        Err(Unwritten::Damaged(_)) => {
            if let Err(error) = remake(peer, index, head).await {
                eprintln!(
                    "be-host: the damaged search index {index} was not written over: {error}"
                );
                return Ok(false);
            }
            // What an earlier catch-up listed goes by the watermark that is gone.
            let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
            held.search.settle.remove(&index);
            0
        }
        Err(_) => return Ok(false),
    };
    let mut after = be_block_protocol::ChangeCursor {
        changed: since,
        block: Uuid::max(),
    };
    loop {
        let asked = peer.sent_since();
        let page = peer.changed_page(root, after, PAGE).await?;
        peer.learn(&page.summaries).await?;
        let nodes: Vec<_> = page
            .summaries
            .iter()
            .map(|summary| super::worker::answered(peer, summary, asked))
            .collect();
        let blocks: Vec<(Uuid, ListedBlock)> = page
            .summaries
            .iter()
            .filter(|summary| {
                summary.id != root
                    && summary.access.can_view()
                    && !be_block_graph::held_by_metadata(summary.content_type)
            })
            .map(|summary| {
                (
                    summary.id,
                    ListedBlock {
                        root,
                        content_type: summary.content_type,
                        head: summary.head,
                    },
                )
            })
            .collect();
        // Everything before the cursor's sequence is in this page or an earlier one; the
        // sequence itself may go on in the next.
        let reached = match &page.next {
            Some(next) => next.changed.saturating_sub(1).max(since),
            None => page.sequence,
        };
        {
            let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
            // The page may tell of a move before the mirror has heard of it, and a block is
            // indexed where the mirror holds it.
            for node in nodes {
                if held.graph.get(node.id).is_some() {
                    let changed = node.changed;
                    held.graph.put(node, changed);
                }
            }
            // What a live edit put before is not what this page lists.
            for (block, _) in &blocks {
                held.search.done.remove(block);
            }
            held.search.settle.entry(index).or_default().push(Settle {
                sequence: reached,
                left: page.removed,
                blocks: blocks.iter().map(|(block, _)| *block).collect(),
            });
            for (block, caught) in blocks {
                held.search.caught.insert(block, caught);
                held.search.dirty.insert(block);
            }
        }
        crate::changes::wake();
        match page.next {
            Some(next) => after = next,
            None => return Ok(true),
        }
    }
}

/// Gives each index the watermark of its catch-up and the blocks that left its tree, in one
/// batch, once everything the catch-up queued is indexed.
fn settle_indexes(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    tasks: &Tasks,
    settles: HashMap<Uuid, Settle>,
    clock: &be_block_client::Clock,
) {
    let bytes = shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .search
        .merge_bytes();
    for (index, settle) in settles {
        let (peer, shared, tasks_held) = (Arc::clone(peer), Arc::clone(shared), tasks.clone());
        let clock = clock.clone();
        tasks.spawn(async move {
            let at = be_lib_search::Commit {
                time: be_block_commit::now_milliseconds(),
                id: [0; 32],
            };
            // Only what the index holds is masked: the call names every block that left the
            // tree, and an index that never had one has nothing of it to hide.
            let held = held_blocks(&peer, index, &settle.left).await;
            let batch = Batch {
                removed_blocks: held
                    .iter()
                    .map(|block| (block.as_bytes().to_vec(), at))
                    .collect(),
                watermark: Some(settle.sequence),
                ..Batch::default()
            };
            let written = match injected_failure(&shared) {
                Some(failed) => Err(failed),
                None => write(&peer, index, batch, bytes).await,
            };
            tasks_held.sync(&peer, &shared);
            let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
            held.search.writing.remove(&index);
            match written {
                Ok(Some(needs_text)) => {
                    #[cfg(test)]
                    held.search.settled_at.insert(index, settle.sequence);
                    held.search.wrote(index, peer.local_head(index));
                    held.search.forget_answers();
                    held.search.reread(
                        needs_text
                            .iter()
                            .filter_map(|doc| Uuid::from_slice(&doc.block).ok()),
                    );
                }
                Ok(None) => {}
                // Settled again on the next pass.
                Err(Unwritten::Moved(_)) => {
                    held.search
                        .settle
                        .entry(index)
                        .or_default()
                        .insert(0, settle);
                }
                Err(Unwritten::Unreachable(_)) => {
                    held.search.settle_unreachable(index, settle);
                }
                // The catch-up of the empty index settles it.
                Err(Unwritten::Damaged(_)) => held.search.remade(index),
                // Settled again, first, as a batch is written again.
                Err(Unwritten::Failed(error)) => {
                    if held.search.settle_failed(index, settle, clock.now()) {
                        held.error = Some(format!("Indexing for search failed: {error}"));
                    }
                }
            }
            drop(held);
            crate::changes::wake();
        });
    }
}

/// Which of `blocks` the index holds a document of.
pub(crate) async fn held_blocks(peer: &Peer<Store>, index: Uuid, blocks: &[Uuid]) -> Vec<Uuid> {
    let Some(head) = head_of(peer, index).await else {
        return Vec::new();
    };
    let Ok(content) = load(peer, index, head).await else {
        return Vec::new();
    };
    let (parts, mut table) = (PeerParts::new(peer), content.index().table());
    let mut held = Vec::new();
    for block in blocks {
        let entries = content
            .entries_of(&mut table, &parts, block.as_bytes())
            .await;
        if entries.is_ok_and(|entries| entries.iter().any(|entry| !entry.is_removed())) {
            held.push(*block);
        }
    }
    held
}

/// Once a define is sent the root is read again, whatever order the server's own news of it
/// came in, and the host is busy until it has been; a define that stays in the outbox after a
/// drain, or a lost connection, is not waited for.
fn confirm_names(peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>, tasks: &Tasks) {
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    if held.search.confirming.is_empty() {
        return;
    }
    if !peer.is_attached() {
        held.search.confirming.clear();
        return;
    }
    let (waiting, draining, drains) = (held.waiting, held.draining, held.progress.drains);
    for root in held.search.confirm_due(waiting, draining, drains) {
        let (peer, shared) = (Arc::clone(peer), Arc::clone(shared));
        tasks.spawn(async move {
            crate::worker::refresh(&peer, &shared, root).await;
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .search
                .confirmed(root);
            crate::changes::wake();
        });
    }
}

/// Reads ranges of saved parts through a peer, and does what a change does between them, a few
/// milliseconds a step, noting when a part is nowhere to be found.
struct PeerParts<'a, S: ObjectStore> {
    peer: &'a Peer<S>,
    gone: std::cell::Cell<bool>,
    pace: Pace,
}

impl<'a, S: ObjectStore> PeerParts<'a, S> {
    fn new(peer: &'a Peer<S>) -> Self {
        Self {
            peer,
            gone: std::cell::Cell::new(false),
            pace: Pace::new(),
        }
    }

    /// Why a batch or compaction reading these was not written.
    fn unwritten(&self, error: be_lib_search::Error) -> Unwritten {
        match error {
            _ if self.gone.get() => Unwritten::Moved(error.to_string()),
            be_lib_search::Error::Corrupt(_) => Unwritten::Damaged(error.to_string()),
            _ => Unwritten::Failed(error.to_string()),
        }
    }
}

impl<S: ObjectStore> AsyncRead for PeerParts<'_, S> {
    fn read(
        &self,
        part: PartRef,
        range: Range<u64>,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<Vec<u8>, String>> + '_>> {
        Box::pin(async move {
            self.pace.pause().await;
            self.peer
                .read_part(part, range.start, range.end - range.start)
                .await
                .map_err(|error| {
                    if matches!(error, be_block_client::ClientError::MissingObject(_)) {
                        self.gone.set(true);
                    }
                    error.to_string()
                })
        })
    }

    fn rest(&self) -> std::pin::Pin<Box<dyn Future<Output = ()> + '_>> {
        Box::pin(self.pace.pause())
    }
}

/// An index's newest head this device knows: its own unsent one, else this device's newer one,
/// which descends from the server's, else the server's, else the one it last saw.
///
/// The head a batch applies to: the newest this device knows, so indexing never waits on the
/// server; a batch on a head older than the server's meets the newer one as a diverged block and
/// merges by parts. The server is asked only when the device knows no head.
async fn head_of<S: ObjectStore>(peer: &Peer<S>, index: Uuid) -> Option<CommitId> {
    // What this device sealed and sent is its local head before the server's word of it moves
    // the remote head: a batch written then reads the newer, rather than the one it replaced. A
    // head set aside among the unsent edits (access lost, say) is never the base.
    let local = peer.local_head(index);
    let known = match (
        peer.pending_commits(index).is_empty(),
        local,
        peer.known_remote_head(index),
    ) {
        (false, _, _) => local,
        (true, Some(local), Some(remote)) if local != remote && !peer.is_unsent(index) => {
            match peer.descends(local, remote).await {
                Ok(true) => Some(local),
                _ => Some(remote),
            }
        }
        (true, local, remote) => remote.or(local),
    };
    match known {
        // Without the server, the newest this device can read: what it writes on that meets what
        // others wrote as a diverged block, and what it holds is found meanwhile.
        Some(known) if !peer.is_attached() && !peer.holds(known) => {
            peer.held_head(index).or(Some(known))
        }
        Some(known) => Some(known),
        None => peer.newest_head(index).await.ok().flatten(),
    }
}

async fn load<S: ObjectStore>(
    peer: &Peer<S>,
    index: Uuid,
    head: CommitId,
) -> Result<SearchIndexContent, Unwritten> {
    let commit = peer.load_head(index, head).await?;
    let stored = peer.load_first_part(&commit.manifest).await?;
    SearchIndexContent::from_stored(&stored).map_err(|error| match error.misread() {
        Misread::Damaged => Unwritten::Damaged(error.to_string()),
        Misread::Newer => Unwritten::Failed(error.to_string()),
    })
}

/// Blocks a test makes every read of fail, as a commit that cannot be fetched does, with the
/// reads tried: kept apart from `Shared`, so they hold across a restart.
#[cfg(test)]
pub(crate) static FAILING_READS: std::sync::Mutex<BTreeMap<Uuid, (bool, u32)>> =
    std::sync::Mutex::new(BTreeMap::new());

/// Counts a read of `block`, and whether a test makes it fail (`FAILING_READS`).
#[cfg(test)]
fn failed_read(block: Uuid) -> bool {
    let mut failing = FAILING_READS.lock().unwrap_or_else(PoisonError::into_inner);
    match failing.get_mut(&block) {
        Some((fails, tries)) => {
            *tries += 1;
            *fails
        }
        None => false,
    }
}

/// What `index` holds for `block` at its newest head.
#[cfg(test)]
pub(crate) async fn entries<S: ObjectStore>(
    peer: &Peer<S>,
    index: Uuid,
    block: Uuid,
) -> Vec<be_lib_search::Entry> {
    let Some(head) = head_of(peer, index).await else {
        return Vec::new();
    };
    let Ok(content) = load(peer, index, head).await else {
        return Vec::new();
    };
    let mut table = content.index().table();
    content
        .entries_of(&mut table, &PeerParts::new(peer), block.as_bytes())
        .await
        .unwrap_or_default()
}

/// The blocks a search for `text` finds in `index` at the server's head, and its segments, as
/// a device that reads every part from the server finds them.
#[cfg(test)]
pub(crate) async fn found_on_server<S: ObjectStore>(
    peer: &Peer<S>,
    index: Uuid,
    text: &str,
) -> (Vec<Uuid>, usize) {
    let head = peer.remote_head(index).await.expect("the server answers");
    let content = load(peer, index, head.expect("the index has a head"))
        .await
        .expect("the index loads");
    let hits = content
        .search(&PeerParts::new(peer), &Query::parse(text), 100, i64::MAX)
        .await
        .expect("the search reads its parts");
    let found = hits
        .iter()
        .map(|hit| Uuid::from_slice(&hit.doc.block).expect("a document is a block"))
        .collect();
    (found, content.index().segment_count())
}

/// Compacts `index` at its newest head with merges of any size, sealing the merged parts as
/// `compact_past` does, then lets the compaction go before any commit names them, as one whose
/// head moved is. Answers the objects the merge sealed.
#[cfg(test)]
pub(crate) async fn compact_and_let_go<S: ObjectStore>(
    peer: &Peer<S>,
    index: Uuid,
) -> Vec<be_lib_parts::Hash> {
    let head = head_of(peer, index).await.expect("the index has a head");
    let mut content = load(peer, index, head).await.expect("the index loads");
    let before = content.index().parts();
    let key = peer.sealing_key(index).await.expect("the index has a key");
    let out = Saving::new(peer.commits().vault(), key);
    content
        .compact(
            &PeerParts::new(peer),
            &out,
            Uuid::new_v4().into_bytes(),
            be_block_commit::now_milliseconds(),
            u64::MAX,
        )
        .await
        .expect("the merge reads and writes its parts");
    assert_ne!(
        content.index().parts(),
        before,
        "the compaction merged segments"
    );
    let saved: Vec<PartRef> = out
        .saved
        .borrow()
        .values()
        .filter_map(Written::part)
        .collect();
    let mut objects = peer
        .part_objects(&saved)
        .expect("the merged parts are held");
    // Two parts can share a chunk.
    objects.sort();
    objects.dedup();
    // Pinned until `out` goes, so no collection has run on them yet.
    let store = peer.commits().vault().store();
    for object in &objects {
        assert!(store.has(*object).unwrap(), "the merge sealed {object}");
    }
    objects
}

/// How many segments `index` has at its newest head.
#[cfg(test)]
pub(crate) async fn segment_count<S: ObjectStore>(peer: &Peer<S>, index: Uuid) -> usize {
    let head = head_of(peer, index).await.expect("the index has a head");
    let content = load(peer, index, head).await.expect("the index loads");
    content.index().segment_count()
}

/// How often a batch is applied to a head the server has let go of before it is given back
/// (`Unwritten::Moved`).
pub(crate) const WRITE_ATTEMPTS: usize = 4;

/// Why a batch was not written.
#[derive(Debug, PartialEq)]
pub enum Unwritten {
    /// Each head it was applied to was gone from the server before its objects were read: the
    /// server keeps one state of an index per slot of time (`be_server::retention`), so a
    /// batch another device published meanwhile let go of the head it replaced, with every
    /// object only that head held. The indexer writes it again on its next pass.
    Moved(String),
    /// The server could not be reached (`ClientError::is_unreachable`): written again on the
    /// next connection.
    Unreachable(String),
    /// What the head holds is not what an index is, nor what a newer build saved: an empty index is
    /// written over it (`remake`), and every block is indexed into it anew.
    Damaged(String),
    Failed(String),
}

impl std::fmt::Display for Unwritten {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Moved(error)
            | Self::Unreachable(error)
            | Self::Damaged(error)
            | Self::Failed(error) => formatter.write_str(error),
        }
    }
}

impl From<be_block_client::ClientError> for Unwritten {
    fn from(error: be_block_client::ClientError) -> Self {
        match error {
            be_block_client::ClientError::MissingObject(_) => Self::Moved(error.to_string()),
            error if error.is_unreachable() => Self::Unreachable(error.to_string()),
            error => Self::Failed(error.to_string()),
        }
    }
}

/// Sets aside what waits of each index whose head on the server is damaged, which no merge reads,
/// so it is let go and the root caught up again (`Searching::write_refused`). What waits on one a
/// newer build saved, or that could not be read for now, goes on waiting.
pub(crate) async fn let_go_over_damaged(peer: &Peer<Store>, shared: &Mutex<Shared>) {
    let indexes: Vec<Uuid> = {
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.graph
            .below(BlockParent::Root)
            .filter_map(|node| index_of(&held.graph, &held.search.named, node.id))
            .filter(|index| !peer.pending_commits(*index).is_empty())
            .collect()
    };
    for index in indexes {
        if let Some(head) = peer.known_remote_head(index)
            && let Err(Unwritten::Damaged(_)) = load(peer, index, head).await
            && let Err(error) = peer.set_uncombined_aside(index).await
        {
            eprintln!(
                "be-host: could not let go of what a search index was not merged with: {error}"
            );
        }
    }
}

/// Writes an empty index over the damaged one at `head`: it is only worked out from the blocks, and
/// its watermark is where the next catch-up starts (`Searching::remade`).
async fn remake<S: ObjectStore>(
    peer: &Peer<S>,
    index: Uuid,
    head: CommitId,
) -> Result<(), Unwritten> {
    seal_index(peer, index, head, &SearchIndexContent::default()).await
}

/// Applies a batch to the index's newest head and seals the commit into the outbox, answering
/// the documents the index lacks text for (a put without text whose entry is gone or holds
/// another part's: `held` was read from an older head), for the indexer to read whole again.
/// None when the index has no head on this device yet.
///
/// A head the server named can be gone by the time its objects are read (`Unwritten::Moved`):
/// unless this device built on it, the batch is applied again to the server's head, a few
/// times while that keeps moving. The compaction that goes with it makes no merge reading more
/// than `bytes` (`MERGE_BYTES`). A damaged index is emptied, and the batch given back.
pub async fn write<S: ObjectStore>(
    peer: &Peer<S>,
    index: Uuid,
    mut batch: Batch,
    bytes: u64,
) -> Result<Option<Vec<DocId>>, Unwritten> {
    let Some(head) = head_of(peer, index).await else {
        return Ok(None);
    };
    let now = be_block_commit::now_milliseconds();
    batch.at = now;
    // Only the first attempt compacts: one on a newer head, after the one tried was let go
    // of, writes just the batch.
    let first = std::cell::Cell::new(true);
    let write = |head| {
        let compact_at = first.replace(false).then_some((now, bytes));
        let written = write_at(peer, index, head, batch.clone(), compact_at);
        async move {
            let written = written.await;
            if let Err(Unwritten::Damaged(_)) = written {
                remake(peer, index, head).await?;
            }
            written
        }
    };
    let written = on_newer_heads(head, write, || server_head(peer, index)).await;
    if let Err(Unwritten::Unreachable(_)) = written
        // The connection went meanwhile: written on what this device holds, as offline.
        && let Some(held) = head_of(peer, index).await
        && held != head
    {
        return write(held).await.map(Some);
    }
    written.map(Some)
}

/// Compacts the index at `head`, this device's last write to it, when a batch's compaction,
/// capped at `cap` (`MERGE_BYTES`), would leave a merge over it: with merges of any size, their
/// parts written through `Peer`'s part writers (`Saving`) as they are merged, sealing the commit
/// into the outbox. Answers whether it did.
pub async fn compact_past<S: ObjectStore>(
    peer: &Peer<S>,
    index: Uuid,
    head: CommitId,
    cap: u64,
) -> Result<bool, Unwritten> {
    let mut content = load(peer, index, head).await?;
    if !content.merges_over(cap) {
        return Ok(false);
    }
    let parts = PeerParts::new(peer);
    let before = content.index().parts();
    let key = peer.sealing_key(index).await?;
    let out = Saving::new(peer.commits().vault(), key);
    content
        .compact(
            &parts,
            &out,
            Uuid::new_v4().into_bytes(),
            be_block_commit::now_milliseconds(),
            u64::MAX,
        )
        .await
        .map_err(|error| parts.unwritten(error))?;
    if content.index().parts() == before {
        return Ok(false);
    }
    seal_index(peer, index, head, &content).await?;
    Ok(true)
}

/// The server's head of the index to write on next, unless this device built on the one tried.
async fn server_head<S: ObjectStore>(peer: &Peer<S>, index: Uuid) -> Option<CommitId> {
    match peer.pending_commits(index).is_empty() {
        true => peer.remote_head(index).await.ok().flatten(),
        false => None,
    }
}

/// Seals `content` into the outbox as the index's commit on `head`.
async fn seal_index<S: ObjectStore>(
    peer: &Peer<S>,
    index: Uuid,
    head: CommitId,
    content: &SearchIndexContent,
) -> Result<(), Unwritten> {
    let write = Write::encoded(SEARCH_INDEX_TYPE, content.parts(), Some(head))
        .described(Vec::new(), be_block_content::derived_metadata(content));
    peer.seal(index, write).await?;
    Ok(())
}

/// `attempt`s at `head`, and again at the `newer` head while the one tried was let go of
/// (`Unwritten::Moved`), up to `WRITE_ATTEMPTS` in all. `newer` answers None when there is no
/// head to move to: one this device built on, or the server's unknown.
pub(crate) async fn on_newer_heads<T, Tried, Newer>(
    mut head: CommitId,
    mut attempt: impl FnMut(CommitId) -> Tried,
    mut newer: impl FnMut() -> Newer,
) -> Result<T, Unwritten>
where
    Tried: Future<Output = Result<T, Unwritten>>,
    Newer: Future<Output = Option<CommitId>>,
{
    for _ in 1..WRITE_ATTEMPTS {
        match attempt(head).await {
            Err(Unwritten::Moved(error)) => match newer().await {
                Some(next) if next != head => head = next,
                _ => return Err(Unwritten::Moved(error)),
            },
            done => return done,
        }
    }
    attempt(head).await
}

async fn write_at<S: ObjectStore>(
    peer: &Peer<S>,
    index: Uuid,
    head: CommitId,
    mut batch: Batch,
    compact_at: Option<(i64, u64)>,
) -> Result<Vec<DocId>, Unwritten> {
    let mut content = load(peer, index, head).await?;
    let parts = PeerParts::new(peer);
    let unwritten = |error| parts.unwritten(error);
    outdate_ancestors(&parts, &content, &mut batch).await?;
    let needs_text = content
        .apply(
            &parts,
            Uuid::new_v4().into_bytes(),
            batch,
            parts.peer.latest_believed(),
        )
        .await
        .map_err(unwritten)?;
    // The device that writes a batch compacts a few segments with it, so queries read few.
    // What it saved stays pinned (`out`) until the seal names it.
    let mut out = None;
    if let Some((now, bytes)) = compact_at {
        let key = peer.sealing_key(index).await?;
        let saving = out.insert(Saving::new(peer.commits().vault(), key));
        content
            .compact(&parts, &*saving, Uuid::new_v4().into_bytes(), now, bytes)
            .await
            .map_err(unwritten)?;
    }
    seal_index(peer, index, head, &content).await?;
    drop(out);
    Ok(needs_text)
}

/// Where a compaction writes its merged segments' parts (`SavedParts`): each sealed a chunk at a
/// time as it is written (`Vault::part_writer`) under the index block's key.
///
/// What it seals stays pinned while it lives (`Written`), so keep it until the commit that names
/// the parts is sealed into the outbox. When that commit is never made (a compaction let go of,
/// a seal that failed, the host stopping), the vault's collection removes them
/// (`Peer::collect_unnamed`).
struct Saving<'a, S> {
    vault: &'a Vault<S>,
    key: Uuid,
    // Neither is borrowed across an await: `PartsOut` is synchronous.
    writing: std::cell::RefCell<HashMap<be_lib_search::PartName, PartWriter<'a, S>>>,
    saved: std::cell::RefCell<HashMap<be_lib_search::PartName, Written>>,
}

impl<'a, S: ObjectStore> Saving<'a, S> {
    /// A sink sealing under `key`, which `vault` holds.
    fn new(vault: &'a Vault<S>, key: Uuid) -> Self {
        Self {
            vault,
            key,
            writing: Default::default(),
            saved: Default::default(),
        }
    }
}

impl<S: ObjectStore> be_lib_search::PartsOut for Saving<'_, S> {
    fn write(
        &self,
        part: &be_lib_search::PartName,
        bytes: &[u8],
    ) -> Result<(), be_lib_search::Error> {
        let mut writing = self.writing.borrow_mut();
        let writer = match writing.entry(*part) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(self.vault.part_writer(self.key).map_err(unsaved)?)
            }
        };
        writer.write(bytes).map_err(unsaved)
    }

    fn finish(&self, part: &be_lib_search::PartName) -> Result<(), be_lib_search::Error> {
        let writer = match self.writing.borrow_mut().remove(part) {
            Some(writer) => writer,
            None => self.vault.part_writer(self.key).map_err(unsaved)?,
        };
        let saved = writer.finish().map_err(unsaved)?;
        self.saved.borrow_mut().insert(*part, saved);
        Ok(())
    }
}

fn unsaved(error: impl std::fmt::Display) -> be_lib_search::Error {
    be_lib_search::Error::Write(error.to_string())
}

impl<S: ObjectStore> SavedParts for Saving<'_, S> {
    fn saved(
        &self,
        part: &be_lib_search::PartName,
    ) -> Result<Option<PartRef>, be_lib_search::Error> {
        self.saved
            .borrow()
            .get(part)
            .map(Written::part)
            .ok_or_else(|| be_lib_search::Error::Write(format!("no part {part:?} was saved")))
    }
}

/// A put or removal wins over the entry the index holds for its document only when its commit
/// is the later: by time, then by id. Commits made in the same millisecond tie on time and the
/// id is arbitrary, so a change that descends from the held commit takes the time after it: a
/// descendant is always the newer.
async fn outdate_ancestors<S: ObjectStore>(
    parts: &PeerParts<'_, S>,
    content: &SearchIndexContent,
    batch: &mut Batch,
) -> Result<(), Unwritten> {
    // Each block's entries by key, read once however many of its documents the batch changes.
    let mut entries: HashMap<Vec<u8>, HashMap<String, be_lib_search::Entry>> = HashMap::new();
    let changes = batch
        .put
        .iter_mut()
        .map(|put| (&put.doc, &mut put.commit))
        .chain(
            batch
                .removed
                .iter_mut()
                .map(|(doc, commit)| (&*doc, commit)),
        );
    // A block of many documents asks the same of each: its new commit against the one before.
    let mut descends: HashMap<(CommitId, CommitId), bool> = HashMap::new();
    let latest = parts.peer.latest_believed();
    let mut table = content.index().table();
    for (doc, commit) in changes {
        if !entries.contains_key(&doc.block) {
            let read = content
                .entries_of(&mut table, parts, &doc.block)
                .await
                .map_err(|error| parts.unwritten(error))?;
            entries.insert(
                doc.block.clone(),
                read.into_iter()
                    .map(|entry| (entry.doc.key.clone(), entry))
                    .collect(),
            );
        }
        // A block that left and came back is put at a commit the index masked: it is stamped
        // after the removal, which is only an order.
        if let Some(removal) = content.index().removed_at(&doc.block, latest)
            && removal.believed(latest) >= commit.believed(latest)
        {
            commit.time = removal.time.saturating_add(1);
        }
        let Some(old) = entries[&doc.block].get(&doc.key) else {
            continue;
        };
        if old.commit.believed(latest) < commit.believed(latest) || old.commit.id == commit.id {
            continue;
        }
        let (old_id, new_id) = (
            CommitId::from_hash(be_lib_parts::Hash::from_bytes(old.commit.id)),
            CommitId::from_hash(be_lib_parts::Hash::from_bytes(commit.id)),
        );
        let newer = match descends.entry((new_id, old_id)) {
            std::collections::hash_map::Entry::Occupied(told) => *told.get(),
            std::collections::hash_map::Entry::Vacant(untold) => {
                *untold.insert(parts.peer.descends(new_id, old_id).await?)
            }
        };
        if newer {
            commit.time = old.commit.time.saturating_add(1);
        }
    }
    Ok(())
}

/// The head of `index` a search reads, and whether it is surely the newest this device could
/// read: `head_of`'s, unless `listed`, the head the graph mirror last heard of, is newer. A
/// watch moves the mirror's head when another device publishes, before this device fetches
/// anything, while the head `head_of` reads moves only when this device publishes or
/// catches up itself. Whichever descends from the other is the newer. Two heads where neither
/// descends from the other have diverged: this device's merge of them is on its way, and until
/// it lands `head_of`'s, the one this device holds, is read. Telling them apart reads
/// what lies between them (`Peer::descends` fetches what it lacks), once per new head.
async fn search_head<S: ObjectStore>(
    peer: &Peer<S>,
    index: Uuid,
    listed: Option<CommitId>,
) -> (Option<CommitId>, bool) {
    let known = head_of(peer, index).await;
    match (listed, known) {
        (Some(listed), Some(known))
            if listed != known && peer.pending_commits(index).is_empty() =>
        {
            match peer.descends(listed, known).await {
                Ok(true) => (Some(listed), true),
                Ok(false) => (Some(known), true),
                // Offline, or the listed head not fetched: read what is held, and again later.
                Err(_) => (Some(known), false),
            }
        }
        (listed, known) => (known.or(listed), true),
    }
}

/// The best hits of `query` in one index, at its newest head.
pub async fn search_index<S: ObjectStore>(
    peer: &Peer<S>,
    index: Uuid,
    listed: Option<CommitId>,
    query: &Query,
    limit: usize,
) -> Result<Vec<be_lib_search::Hit>, String> {
    let (Some(head), _) = search_head(peer, index, listed).await else {
        return Ok(Vec::new());
    };
    load(peer, index, head)
        .await
        .map_err(|error| error.to_string())?
        .search(&PeerParts::new(peer), query, limit, peer.latest_believed())
        .await
        .map_err(|error| error.to_string())
}

/// The indexes a search reads: those of the roots the account views, or of the root
/// `within` lies in.
fn indexes(graph: &Graph, named: &HashMap<Uuid, Uuid>, within: Option<Uuid>) -> Vec<Uuid> {
    let roots: Vec<Uuid> = match within {
        Some(block) => match place(graph, block) {
            Place::Root(root) => vec![root],
            Place::Unknown | Place::Skip | Place::Detached(_) => {
                match graph.get(block).and_then(|node| node.parent) {
                    Some(BlockParent::Root) => vec![block],
                    _ => Vec::new(),
                }
            }
        },
        None => graph
            .below(BlockParent::Root)
            .filter(|node| node.access.can_view())
            .map(|node| node.id)
            .collect(),
    };
    let mut indexes: Vec<Uuid> = roots
        .into_iter()
        .filter_map(|root| index_of(graph, named, root))
        .collect();
    indexes.sort_unstable();
    indexes
}

/// What the indexes' heads are, as far as this device knows: an answer read at other heads is
/// stale.
fn heads(peer: &Peer<Store>, graph: &Graph, indexes: &[Uuid]) -> u64 {
    let mut hasher = std::hash::DefaultHasher::new();
    for index in indexes {
        index.hash(&mut hasher);
        // What `head_of` reads.
        peer.local_head(*index).hash(&mut hasher);
        peer.known_remote_head(*index).hash(&mut hasher);
        peer.pending_commits(*index).is_empty().hash(&mut hasher);
        peer.is_unsent(*index).hash(&mut hasher);
        graph
            .get(*index)
            .and_then(|node| node.head)
            .hash(&mut hasher);
    }
    hasher.finish()
}

/// Starts the wanted searches whose answer is missing or read older heads.
fn search(peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>, tasks: &Tasks) -> bool {
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    let graph = held.graph.revision;
    let shown_at = (graph, held.names.revision);
    let mut unshown = false;
    for answer in held.search.answers.values_mut() {
        if answer.missing.is_some_and(|at| at != shown_at) {
            answer.cut = false;
            answer.missing = None;
            unshown = true;
        }
    }
    held.search.shown_revision += u64::from(unshown);
    let wanted = held.search.wanted().filter(|asked| of_content(asked));
    let wanted: Vec<Search> = wanted.cloned().collect();
    let mut followed = Vec::new();
    let mut started = false;
    for asked in wanted {
        let indexes = indexes(&held.graph, &held.search.named, asked.within);
        followed.extend(indexes.iter().map(|index| GraphQuery::Block(*index)));
        let read = heads(peer, &held.graph, &indexes);
        if held.search.running.contains(&asked)
            || held.search.answers.get(&asked).is_some_and(|answer| {
                answer.read == read && !answer.stale && answer.retry.is_none_or(|at| at == graph)
            })
        {
            continue;
        }
        held.search.running.insert(asked.clone());
        started = true;
        let indexes: Vec<(Uuid, Option<CommitId>)> = indexes
            .iter()
            .map(|index| (*index, held.graph.get(*index).and_then(|node| node.head)))
            .collect();
        let forgotten = held.search.forgotten;
        let (peer, shared) = (Arc::clone(peer), Arc::clone(shared));
        tasks.spawn(async move {
            let (mut found, unread, exact) = run(&peer, &shared, &asked, &indexes).await;
            let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
            rank(&mut found, &held.names);
            held.search.running.remove(&asked);
            if held.search.wanted().any(|wanted| *wanted == asked) {
                held.search.shown_revision += 1;
                held.search.runs += 1;
                let run = held.search.runs;
                let stale = held.search.forgotten != forgotten;
                // The answer before stays shown until this one's snippets are cut.
                let shown = held
                    .search
                    .answers
                    .remove(&asked)
                    .and_then(|before| before.shown);
                held.search.answers.insert(
                    asked,
                    Answer {
                        read,
                        found,
                        unread,
                        shown,
                        cut: false,
                        unlisted: false,
                        run,
                        // An index it read changed while it ran: shown, and run again.
                        stale,
                        missing: None,
                        retry: (!exact).then_some(graph),
                    },
                );
            }
        });
    }
    let hits: BTreeSet<Uuid> = held
        .search
        .answers
        .values()
        .flat_map(|answer| answer.found.iter().take(SHOWN).map(|found| found.block))
        .collect();
    followed.extend(hits.into_iter().map(GraphQuery::Block));
    let held = &mut *held;
    // An index the idle pass may compact is followed too: it reads the index's access there
    // (`compact_idle_indexes`), and no search need be open for it.
    let compacting: Vec<Uuid> = held
        .search
        .last_written
        .iter()
        .filter(|(_, last)| !last.looked)
        .map(|(index, _)| *index)
        .collect();
    followed.extend(compacting.into_iter().map(GraphQuery::Block));
    // An index a batch is held back for is followed too, for its next head (`moving`).
    let moving: Vec<Uuid> = held.search.moving_indexes().collect();
    followed.extend(moving.into_iter().map(GraphQuery::Block));
    // What the mirror lacks to place a queued block (`unplaced`).
    followed.extend(held.search.unplaced_wanted());
    let mut seen = HashSet::new();
    followed.retain(|query| seen.insert(*query));
    if held.graph.wanted(Owner::Search) != followed.as_slice() {
        held.graph.want(Owner::Search, followed);
    }
    started
}

/// Whether `asked` finds the hits in `block`. One not listed here yet may be found.
fn finds(held: &Shared, asked: &Search, block: Uuid) -> bool {
    let Some(node) = held.graph.get(block) else {
        return held.names.may_find(asked, block);
    };
    let detached = matches!(place(&held.graph, block), Place::Detached(_));
    let within = (asked.within).is_none_or(|within| held.graph.is_within(block, within));
    let asks = held
        .names
        .asks(asked, block, node.content_type, node.parent);
    node.access.can_view() && !detached && within && asks
}

/// Every index's best hits, in no order yet (`rank`), one per document: where two indexes hold a
/// document, the later commit. Each index is searched at the head the graph listed when the search started
/// (`listed`), which is what its answer is kept for (`heads`). Then whether some were left unread
/// (`SearchResults::unread`), and whether every index was read at that head.
async fn run(
    peer: &Peer<Store>,
    shared: &Mutex<Shared>,
    asked: &Search,
    indexes: &[(Uuid, Option<CommitId>)],
) -> (Vec<Found>, bool, bool) {
    let query = Query::parse(&asked.text);
    let mut best: HashMap<DocId, (f64, be_lib_search::Commit)> = HashMap::new();
    let (mut unread, mut exact) = (false, true);
    for (index, listed) in indexes {
        let (head, newest) = search_head(peer, *index, *listed).await;
        exact &= newest;
        let Some(head) = head else {
            continue;
        };
        let Ok(content) = load(peer, *index, head).await else {
            exact = false;
            continue;
        };
        let (parts, mut most) = (PeerParts::new(peer), HITS);
        let hits = loop {
            let hits = content.search(&parts, &query, most, peer.latest_believed());
            let Ok(mut hits) = hits.await else {
                break None;
            };
            let all = hits.len() < most;
            let equal = |hit: &be_lib_search::Hit| (hit.score.to_bits(), hit.commit.time);
            let last = hits.last().map(equal);
            {
                let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                hits.retain(|hit| {
                    let block = Uuid::from_slice(&hit.doc.block);
                    block.is_ok_and(|block| finds(&held, asked, block))
                });
            }
            // Of those as good as the last shown, which come first is known with all of them read.
            let shown = hits.get(SHOWN - 1).map(equal);
            if all || most == HITS_MOST || (shown.is_some() && shown != last) {
                unread |= !all && shown.is_none();
                break Some(hits);
            }
            most = HITS_MOST;
        };
        let Some(hits) = hits else {
            exact = false;
            continue;
        };
        for hit in hits {
            let kept = best.entry(hit.doc).or_insert((hit.score, hit.commit));
            if hit.commit > kept.1 {
                *kept = (hit.score, hit.commit);
            }
        }
    }
    let found = best.into_iter().filter_map(|(doc, (score, commit))| {
        Some(Found {
            block: Uuid::from_slice(&doc.block).ok()?,
            key: doc.key,
            score,
            commit,
        })
    });
    (found.collect(), unread, exact)
}

/// Ranks the hits of every answer not shown yet by the names there are now, cuts their snippets
/// from their text, and drops hits it no longer finds (`finds`).
async fn show(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    replicas: &mut Replicas,
) -> bool {
    let (names, unshown): (u64, Vec<(Search, u64, Vec<Found>, bool)>) = {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        let held = &mut *held;
        let unshown = held
            .search
            .answers
            .iter_mut()
            .filter(|(_, answer)| !answer.cut)
            .map(|(asked, answer)| {
                rank(&mut answer.found, &held.names);
                (
                    asked.clone(),
                    answer.run,
                    answer.found.clone(),
                    answer.unread,
                )
            })
            .collect();
        (held.names.revision, unshown)
    };
    if unshown.is_empty() {
        return false;
    }
    for (asked, run, found, unread) in unshown {
        let query = Query::parse(&asked.text);
        let mut hits = Vec::new();
        let mut unlisted = false;
        for found in found {
            // The mirror lists no hit past these.
            if hits.len() >= SHOWN {
                break;
            }
            let (content_type, head) = {
                let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                let Some(node) = held.graph.get(found.block) else {
                    unlisted = true;
                    continue;
                };
                if !finds(&held, &asked, found.block) {
                    continue;
                }
                (node.content_type, node.head)
            };
            let text = cached_text(
                peer,
                shared,
                replicas,
                (found.block, &found.key),
                content_type,
                head,
            )
            .await;
            let snippet = query.snippet(text.as_deref().unwrap_or_default());
            hits.push(SearchHit {
                block_id: found.block,
                key: found.key,
                snippet: snippet.text,
                matches: (snippet.matches.into_iter())
                    .map(|range| (range.start as u32, range.end as u32))
                    .collect(),
            });
        }
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        let held = &mut *held;
        let shown_at = (held.graph.revision, names);
        // Unless it ran again meanwhile: then the newer answer's hits are cut next.
        if let Some(answer) = held
            .search
            .answers
            .get_mut(&asked)
            .filter(|answer| !answer.cut && answer.run == run)
        {
            answer.shown = Some(SearchResults {
                searched: true,
                hits,
                unread,
                ..SearchResults::default()
            });
            answer.cut = true;
            answer.unlisted = unlisted;
            held.search.shown_revision += 1;
            // Shown again whenever the mirror moves: a hit may have left the tree, or been moved
            // out of what the search is within, or the mirror may now hold one it lacked.
            answer.missing = Some(shown_at);
            crate::changes::post(crate::Changes {
                search: true,
                ..crate::Changes::default()
            });
            held.progressed += 1;
        }
    }
    crate::changes::wake();
    true
}

async fn cached_text(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    replicas: &mut Replicas,
    (block, key): (Uuid, &str),
    content_type: Uuid,
    head: Option<CommitId>,
) -> Option<String> {
    if let Some(text) = shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .search
        .texts
        .get(&(block, key.to_owned(), head))
    {
        return text.clone();
    }
    // One that could not be read is not kept: kept, it would leave the hit's snippet empty until
    // the block's head moves.
    let Ok(text) = text_of(peer, shared, replicas, (block, head), content_type, key).await else {
        return None;
    };
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    if held.search.texts.len() >= TEXTS {
        held.search.texts.clear();
    }
    held.search
        .texts
        .insert((block, key.to_owned(), head), text.clone());
    text
}
