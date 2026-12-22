use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Mutex, PoisonError};

use be_block_store::{ObjectStore, StoreError, Vault};
use be_lib_parts::Part;
use uuid::Uuid;

use crate::{Commit, CommitId, CommitKind, Ordered, Run, SealedThrough};

/// Walks the commit DAG tolerating pruned history: a missing commit truncates a chain instead
/// of breaking it, so `first_parent_chain`, `ancestry` and `common_ancestor` keep working after
/// retention runs.
pub struct CommitStore<S> {
    vault: Vault<S>,
    /// The commits read last, decoded: a commit never changes under its id, and
    /// every walk of a block's history (its version history, each listed again as the block
    /// changes) read and decrypted each commit from the vault, so a block's history cost every
    /// keystroke more as it grew.
    decoded: Mutex<Decoded>,
}

/// Decoded commits of at most `DECODED_BYTES` in all, each counted by its encoded size, the
/// oldest let go first.
#[derive(Default)]
struct Decoded {
    commits: HashMap<CommitId, (Commit, usize)>,
    order: VecDeque<CommitId>,
    bytes: usize,
}

/// How many bytes of decoded commits a store keeps. Most commits take a few hundred, but one
/// may carry up to 64 KiB of metadata and a quarter of a million references.
const DECODED_BYTES: usize = 32 << 20;

/// The largest commit kept decoded: one larger is read from the vault each time.
const DECODED_COMMIT_BYTES: usize = 256 << 10;

impl Decoded {
    /// Keeps `commit`, `size` bytes encoded, which (with the struct itself) stands for what it
    /// takes decoded.
    fn keep(&mut self, id: CommitId, commit: &Commit, size: usize) {
        if size > DECODED_COMMIT_BYTES || self.commits.contains_key(&id) {
            return;
        }
        let size = size + std::mem::size_of::<Commit>();
        self.commits.insert(id, (commit.clone(), size));
        self.order.push_back(id);
        self.bytes += size;
        while self.bytes > DECODED_BYTES {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some((_, size)) = self.commits.remove(&oldest) {
                self.bytes -= size;
            }
        }
    }

    fn forget(&mut self, id: CommitId) {
        if let Some((_, size)) = self.commits.remove(&id) {
            self.bytes -= size;
            self.order.retain(|kept| *kept != id);
        }
    }
}

impl<S: ObjectStore> CommitStore<S> {
    pub fn new(vault: Vault<S>) -> Self {
        Self {
            vault,
            decoded: Mutex::default(),
        }
    }

    fn decoded(&self) -> std::sync::MutexGuard<'_, Decoded> {
        self.decoded.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn vault(&self) -> &Vault<S> {
        &self.vault
    }

    /// Stores `commit`, noting what it holds of its session's order (`Commit::ordered`).
    pub fn put(&self, key: Uuid, commit: &Commit) -> Result<CommitId, StoreError> {
        let commit = Commit {
            ordered: self.ordered_by(commit)?,
            ..commit.clone()
        };
        // Kept decoded once first read, when its encoded size is known.
        Ok(CommitId::from_hash(self.vault.put_value(key, &commit)?))
    }

    fn ordered_by(&self, commit: &Commit) -> Result<Option<Ordered>, StoreError> {
        if let Some(sealed) = commit.sealed_through
            && sealed.offline.is_none()
            && sealed.run.order.is_some()
        {
            let on = commit.parents.first().copied();
            let from = match (commit.ordered, on.map(|on| self.known(on)).transpose()?) {
                // Stored again, and its parent gone since.
                (Some(before), Some(None)) => before.from,
                _ => self.order_goes_on_from(on, sealed.run)?,
            };
            return Ok(Some(Ordered {
                run: sealed.run,
                sequence: sealed.sequence,
                from,
            }));
        }
        let mut held = commit.ordered;
        for parent in &commit.parents {
            if let Some(ordered) = self.known(*parent)?.and_then(|parent| parent.ordered)
                && held.is_none_or(|held| held.count() < ordered.count())
            {
                held = Some(ordered);
            }
        }
        Ok(held)
    }

    /// Commit `id`, unless the store lacks it or the key it is sealed under.
    fn known(&self, id: CommitId) -> Result<Option<Commit>, StoreError> {
        match self.try_get(id) {
            Err(StoreError::MissingKey(_)) => Ok(None),
            commit => commit,
        }
    }

    /// Where the server's order goes on from (`Ordered::from`) for a seal made on `on` in the run
    /// `run`.
    fn order_goes_on_from(
        &self,
        on: Option<CommitId>,
        run: Run,
    ) -> Result<Option<CommitId>, StoreError> {
        let Some(commit) = on else {
            return Ok(None);
        };
        let sealed = self.known(commit)?.and_then(|commit| commit.sealed());
        Ok(match sealed.filter(|sealed| sealed.run == run) {
            Some(sealed) => sealed.from,
            None => on,
        })
    }

    /// Commit `id`, which the vault must hold: decoded once, then kept (`decoded`) while the
    /// vault holds it.
    pub fn get(&self, id: CommitId) -> Result<Commit, StoreError> {
        match self.try_get(id)? {
            Some(commit) => Ok(commit),
            // The vault's own error for what it does not hold.
            None => Ok(self.vault.get_value(id.hash())?.0),
        }
    }

    /// Commit `id`, or none where the vault does not hold it: one the vault let go of is never
    /// answered from what was decoded of it.
    pub fn try_get(&self, id: CommitId) -> Result<Option<Commit>, StoreError> {
        if !self.has(id)? {
            self.decoded().forget(id);
            return Ok(None);
        }
        let kept = self
            .decoded()
            .commits
            .get(&id)
            .map(|(commit, _)| commit.clone());
        if let Some(commit) = kept {
            return Ok(Some(commit));
        }
        let (commit, size): (Commit, _) = self.vault.get_value(id.hash())?;
        self.decoded().keep(id, &commit, size);
        Ok(Some(commit))
    }

    pub fn parents_of(&self, id: CommitId) -> Result<Vec<CommitId>, StoreError> {
        Ok(self
            .try_get(id)?
            .map(|commit| commit.parents)
            .unwrap_or_default())
    }

    pub fn has(&self, id: CommitId) -> Result<bool, StoreError> {
        self.vault.has_value(id.hash())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn write<'a>(
        &self,
        key: Uuid,
        content_type: Uuid,
        data: impl Into<Part<'a>>,
        author: Uuid,
        time: i64,
        parent: Option<CommitId>,
        references: Vec<Uuid>,
    ) -> Result<CommitId, StoreError> {
        let manifest = self.vault.write(key, content_type, data)?;
        let commit = Commit::new(manifest, author, time)
            .with_parent(parent)
            .with_references(references);
        self.put(key, &commit)
    }

    pub fn read(&self, id: CommitId) -> Result<Vec<u8>, StoreError> {
        self.vault.read(&self.get(id)?.manifest)
    }

    pub fn read_range(
        &self,
        id: CommitId,
        offset: u64,
        length: u64,
    ) -> Result<Vec<u8>, StoreError> {
        self.vault
            .read_range(&self.get(id)?.manifest, offset, length)
    }

    pub fn first_parent_chain(&self, head: CommitId) -> Result<Vec<CommitId>, StoreError> {
        let mut chain = vec![head];
        let mut current = head;
        while let Some(parent) = self.parents_of(current)?.first().copied() {
            chain.push(parent);
            current = parent;
        }
        Ok(chain)
    }

    pub fn ancestry(&self, head: CommitId) -> Result<HashSet<CommitId>, StoreError> {
        let mut seen = HashSet::new();
        let mut queue = VecDeque::from([head]);
        while let Some(id) = queue.pop_front() {
            if !seen.insert(id) {
                continue;
            }
            queue.extend(self.parents_of(id)?);
        }
        Ok(seen)
    }

    /// Walks `descendant`'s history only until it reaches `ancestor`. A commit the store lacks
    /// (retention thinned it away) ends its chain, but not as a root does: a walk that does not
    /// reach `ancestor` and passed such a gap answers `Unreached`, not `No`.
    pub fn is_ancestor(
        &self,
        ancestor: CommitId,
        descendant: CommitId,
    ) -> Result<Descent, StoreError> {
        let mut seen = HashSet::new();
        let mut queue = VecDeque::from([descendant]);
        let mut cut = false;
        while let Some(id) = queue.pop_front() {
            if id == ancestor {
                return Ok(Descent::Yes);
            }
            if !seen.insert(id) {
                continue;
            }
            match self.try_get(id)? {
                Some(commit) => queue.extend(commit.parents),
                None => cut = true,
            }
        }
        Ok(match cut {
            true => Descent::Unreached,
            false => Descent::No,
        })
    }

    /// The seal in `head`'s history that holds the most of the server's order, in its run
    /// `run`, of those that go on from `on` or from what it goes on from: each is
    /// what a replica on `on` holds once it applied the order through the seal's number. One that
    /// goes on from another commit holds what no entry says. `wanted` takes its number.
    pub fn sealed_on(
        &self,
        head: CommitId,
        on: Option<CommitId>,
        run: Run,
        wanted: impl Fn(u64) -> bool,
    ) -> Result<Option<(CommitId, u64)>, StoreError> {
        let from = self.order_goes_on_from(on, run)?;
        let mut found: Option<(CommitId, u64)> = None;
        for id in self.ancestry(head)? {
            if let Some(sealed) = self.try_get(id)?.and_then(|commit| commit.sealed())
                && sealed.run == run
                && sealed.from == from
                && wanted(sealed.sequence)
                // Of two that hold as much, either: the same one each time.
                && found.is_none_or(|(at, held)| (held, at) < (sealed.sequence, id))
            {
                found = Some((id, sealed.sequence));
            }
        }
        Ok(found)
    }

    /// The seal of the order a device numbered offline that `head`'s history holds the most of,
    /// among those made on `base` itself that `wanted` takes. A device numbers afresh each time
    /// it leaves the server's order, so its numbers count only on the commit they started from:
    /// what lies past `base` is not walked.
    pub fn sealed_offline_on(
        &self,
        head: CommitId,
        base: Option<CommitId>,
        wanted: impl Fn(u64, &SealedThrough) -> bool,
    ) -> Result<Option<(CommitId, SealedThrough)>, StoreError> {
        let mut found: Option<(CommitId, SealedThrough)> = None;
        let mut seen = HashSet::new();
        let mut queue = VecDeque::from([head]);
        while let Some(id) = queue.pop_front() {
            if Some(id) == base || !seen.insert(id) {
                continue;
            }
            let Some(commit) = self.try_get(id)? else {
                continue;
            };
            // Its other parent, if any, is a stash it keeps.
            if let Some(sealed) = commit.sealed_through
                && let Some(by) = sealed.offline
                && commit.parents.first().copied() == base
                && wanted(by, &sealed)
                && found.is_none_or(|(_, held)| held.sequence < sealed.sequence)
            {
                found = Some((id, sealed));
            }
            queue.extend(commit.parents);
        }
        Ok(found)
    }

    /// The commit a merge of `ours` and `theirs` starts from, which holds what both do: `Behind`
    /// when `theirs` is in `ours`'s history, and `Unreached` rather than `Unrelated` when there is
    /// none and a side passed a commit the store lacks.
    ///
    /// One side holds all that a commit of the other holds when it has that commit in its own
    /// history; or, for a seal of an order the server numbered, when it holds as much of that order and what
    /// the seal goes on from (`Commit::ordered`); or, for a merge, when it holds all it merged. So
    /// two devices that sealed one order, or merged one head into it, meet though neither has the
    /// other's commits, and so do histories the server thinned. Only a merge a session made
    /// (`CommitKind::Merge`) adds nothing to what it merged: a seal that keeps a stash holds the
    /// entries it sealed, and a repository's merge how someone resolved it. The base is the one
    /// of them, of either side, whose history holds the most of the order, or of two that hold as
    /// much, `ours`'s.
    ///
    /// `left` is the newest commit of `ours`'s history that `theirs`, a later head of the same
    /// block, is known to go on from, though the server may have thinned away what says so.
    pub fn common_ancestor(
        &self,
        ours: CommitId,
        theirs: CommitId,
        left: Option<CommitId>,
    ) -> Result<MergeBase, StoreError> {
        let ours = self.history(ours)?;
        if ours.commits.contains_key(&theirs) {
            return Ok(MergeBase::Behind);
        }
        let mut theirs = self.history(theirs)?;
        if let Some(left) = left.filter(|left| theirs.cut && ours.commits.contains_key(left)) {
            let below = self.history(left)?;
            for (order, count) in below.orders {
                theirs.holds_through(order, count);
            }
            theirs.below.extend(below.below);
            theirs.below.extend(below.commits.into_keys());
        }
        let of_ours = ours.nearest_in(&theirs);
        let of_theirs = theirs.nearest_in(&ours);
        let base = match (of_ours, of_theirs) {
            (Some(of_ours), Some(of_theirs))
                if theirs.commits[&of_theirs].order > ours.commits[&of_ours].order =>
            {
                Some(of_theirs)
            }
            (of_ours, of_theirs) => of_ours.or(of_theirs),
        };
        Ok(match base {
            Some(base) => MergeBase::Base(base),
            None if ours.cut || theirs.cut => MergeBase::Unreached,
            None => MergeBase::Unrelated,
        })
    }

    fn history(&self, head: CommitId) -> Result<History, StoreError> {
        let mut history = History::default();
        let mut queue = VecDeque::from([(head, 0usize)]);
        while let Some((id, depth)) = queue.pop_front() {
            if history.commits.contains_key(&id) {
                continue;
            }
            let commit = self.try_get(id)?;
            history.cut |= commit.is_none();
            let ordered = commit.as_ref().and_then(|commit| commit.ordered);
            let sealed = commit.as_ref().and_then(|commit| commit.sealed());
            let merge = commit.as_ref().is_some_and(|commit| {
                commit.kind == CommitKind::Merge && commit.sealed_through.is_none()
            });
            let parents = commit.map(|commit| commit.parents).unwrap_or_default();
            let order = ordered.map(|ordered| ordered.count());
            if let Some(ordered) = ordered
                && let Some(name) = ordered.run.order
            {
                history.holds_through(name, ordered.count());
            }
            history
                .below
                .extend(ordered.and_then(|ordered| ordered.from));
            queue.extend(parents.iter().map(|parent| (*parent, depth + 1)));
            history.commits.insert(
                id,
                Reached {
                    depth,
                    order,
                    sealed,
                    merge,
                    parents,
                },
            );
        }
        Ok(history)
    }
}

/// A head's history, as far as the store holds it.
#[derive(Default)]
struct History {
    commits: HashMap<CommitId, Reached>,
    /// The most it holds of each order the server numbered (`Ordered::count`), by its name.
    orders: HashMap<u64, (u64, u64)>,
    /// More that it goes on from, thinned away or not: what its commits' orders do
    /// (`Ordered::from`).
    below: HashSet<CommitId>,
    /// Whether it passed a commit the store lacks.
    cut: bool,
}

struct Reached {
    /// How far from the head it is.
    depth: usize,
    /// The most it and what is below it hold of the server's order.
    order: Option<(u64, u64)>,
    /// What it holds of that order itself, for a seal of it.
    sealed: Option<Ordered>,
    /// Whether it holds what its parents do and nothing else.
    merge: bool,
    /// None too for a commit the store lacks.
    parents: Vec<CommitId>,
}

impl History {
    fn holds_through(&mut self, order: u64, count: (u64, u64)) {
        let held = self.orders.entry(order).or_insert(count);
        *held = count.max(*held);
    }

    /// Whether it holds as much of the order `sealed` counts as `sealed` does.
    fn reaches(&self, sealed: &Ordered) -> bool {
        let held = sealed.run.order.and_then(|order| self.orders.get(&order));
        held.is_some_and(|held| sealed.count() <= *held)
    }

    fn holds(&self, commit: CommitId) -> bool {
        self.commits.contains_key(&commit) || self.below.contains(&commit)
    }

    /// Of the commits `other` holds all of that no other such commit goes on from, the one that
    /// holds the most of the order, then the nearest this history's head (`common_ancestor`).
    fn nearest_in(&self, other: &History) -> Option<CommitId> {
        let mut held: HashSet<CommitId> = self
            .commits
            .iter()
            .filter(|(id, reached)| {
                other.holds(**id)
                    || reached.sealed.is_some_and(|sealed| {
                        other.reaches(&sealed)
                            && sealed.from.is_none_or(|from| other.holds(from))
                    })
            })
            .map(|(id, _)| *id)
            .collect();
        // A merge comes after what it merges, which may be merges too: again until none is found.
        loop {
            let merges: Vec<CommitId> = self
                .commits
                .iter()
                .filter(|(id, reached)| {
                    reached.merge
                        && !held.contains(id)
                        && reached.parents.iter().all(|parent| held.contains(parent))
                })
                .map(|(id, _)| *id)
                .collect();
            if merges.is_empty() {
                break;
            }
            held.extend(merges);
        }
        let mut below = HashSet::new();
        let mut queue: Vec<CommitId> = held.iter().copied().collect();
        while let Some(id) = queue.pop() {
            for parent in &self.commits[&id].parents {
                if below.insert(*parent) {
                    queue.push(*parent);
                }
            }
        }
        held.into_iter()
            .filter(|id| !below.contains(id))
            .min_by_key(|id| {
                let reached = &self.commits[id];
                (std::cmp::Reverse(reached.order), reached.depth, *id)
            })
    }
}

/// Whether a commit is in another's history, as far as the store holds it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Descent {
    Yes,
    /// The history was walked to its roots without meeting it.
    No,
    /// The walk did not meet it, and passed a commit the store lacks, which says nothing of what
    /// lies past it.
    Unreached,
}

/// Where two heads' histories meet, as far as a `MergeBaseWalk` looked.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MergeBase {
    /// `theirs` is in `ours`'s history: everything it holds, `ours` holds too.
    Behind,
    /// The common ancestor nearest the two heads.
    Base(CommitId),
    /// The two histories share no commit: each was walked to its root.
    Unrelated,
    /// They did not meet within the walk's depth, or before a side reached a commit the store
    /// lacks (retention thinned it away), which says nothing of what lies past it. A caller falls
    /// back to the head its own side was made from: what reached past the gap was made on it.
    Unreached,
}

/// A walk from two heads back to their common ancestor, a level of parents on each side at a
/// time, that gives up past a depth: a merge wants the nearest base, and history deeper than
/// that is not worth reading for it. The caller fetches `frontier` before each `step`, so a
/// peer reads from the server only the commits the walk reaches. A commit the store lacks ends
/// its chain, but not as a root does: a walk that ends there is `Unreached`, not `Unrelated`.
pub struct MergeBaseWalk {
    theirs: CommitId,
    sides: [Side; 2],
    level: usize,
    depth: usize,
}

struct Side {
    /// Each commit reached, by its distance from the head.
    seen: HashMap<CommitId, usize>,
    /// The commits reached at the last level, whose parents the next step reads.
    frontier: Vec<CommitId>,
    /// Whether it reached a commit the store lacks.
    cut: bool,
}

impl MergeBaseWalk {
    /// A walk that reads at most `depth` levels of parents on each side.
    pub fn new(ours: CommitId, theirs: CommitId, depth: usize) -> Self {
        let side = |head| Side {
            seen: HashMap::from([(head, 0)]),
            frontier: vec![head],
            cut: false,
        };
        Self {
            theirs,
            sides: [side(ours), side(theirs)],
            level: 0,
            depth,
        }
    }

    /// The commits whose parents the next `step` reads, to fetch first.
    pub fn frontier(&self) -> impl Iterator<Item = CommitId> + '_ {
        self.sides
            .iter()
            .flat_map(|side| side.frontier.iter().copied())
    }

    /// How many commits the walk reached on the two sides: those whose parents it read, and
    /// those it would read next.
    pub fn reached(&self) -> usize {
        self.sides.iter().map(|side| side.seen.len()).sum()
    }

    /// Takes one level of parents on each side; answers once the walk is over, before it
    /// reaches commits it would have to fetch.
    pub fn step<S: ObjectStore>(
        &mut self,
        store: &CommitStore<S>,
    ) -> Result<Option<MergeBase>, StoreError> {
        if let Some(over) = self.over() {
            return Ok(Some(over));
        }
        self.level += 1;
        for side in &mut self.sides {
            let mut next = Vec::new();
            for id in std::mem::take(&mut side.frontier) {
                let Some(commit) = store.try_get(id)? else {
                    side.cut = true;
                    continue;
                };
                for parent in commit.parents {
                    if let std::collections::hash_map::Entry::Vacant(e) = side.seen.entry(parent) {
                        e.insert(self.level);
                        next.push(parent);
                    }
                }
            }
            side.frontier = next;
        }
        Ok(self.over())
    }

    fn over(&self) -> Option<MergeBase> {
        let [ours, theirs] = &self.sides;
        if ours.seen.contains_key(&self.theirs) {
            return Some(MergeBase::Behind);
        }
        // Only the commits the last level reached can be new meetings.
        let nearest = ours
            .frontier
            .iter()
            .chain(&theirs.frontier)
            .filter_map(|id| Some((ours.seen.get(id)? + theirs.seen.get(id)?, *id)))
            .min_by_key(|(distance, _)| *distance);
        if let Some((_, base)) = nearest {
            return Some(MergeBase::Base(base));
        }
        if ours.frontier.is_empty() && theirs.frontier.is_empty() {
            return Some(match ours.cut || theirs.cut {
                true => MergeBase::Unreached,
                false => MergeBase::Unrelated,
            });
        }
        (self.level == self.depth).then_some(MergeBase::Unreached)
    }
}
