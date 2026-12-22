use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Mutex, PoisonError};

use be_block_store::{ObjectStore, Part, StoreError, Vault};
use uuid::Uuid;

use crate::{Commit, CommitId, SealedThrough};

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

    pub fn put(&self, key: Uuid, commit: &Commit) -> Result<CommitId, StoreError> {
        // Kept decoded once first read, when its encoded size is known.
        Ok(CommitId::from_hash(self.vault.put_value(key, commit)?))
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

    /// The seal in `head`'s history made on `base` itself that holds the most of the order,
    /// among those `wanted` takes. What lies past `base` is not walked.
    pub fn seal_on(
        &self,
        head: CommitId,
        base: Option<CommitId>,
        wanted: impl Fn(&SealedThrough) -> bool,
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
            if let Some(sealed) = commit.sealed_through
                && commit.parents.as_slice() == base.as_slice()
                && wanted(&sealed)
                && found.is_none_or(|(_, held)| held.sequence < sealed.sequence)
            {
                found = Some((id, sealed));
            }
            queue.extend(commit.parents);
        }
        Ok(found)
    }

    /// The commit a merge of `ours` and `theirs`, which meet at `base`, starts from: `base`, or,
    /// when each side holds a seal of the server's order made on it in the same run, the one of
    /// the two seals that holds less. Both sides hold what it holds, though neither history has
    /// the other's seal, and a merge from `base` would count that twice.
    fn sealed_alike(
        &self,
        base: CommitId,
        ours: CommitId,
        theirs: CommitId,
    ) -> Result<CommitId, StoreError> {
        let Some((our_seal, ours)) =
            self.seal_on(ours, Some(base), |sealed| sealed.offline.is_none())?
        else {
            return Ok(base);
        };
        let theirs = self.seal_on(theirs, Some(base), |sealed| {
            sealed.offline.is_none() && sealed.restarts == ours.restarts
        })?;
        Ok(match theirs {
            Some((their_seal, theirs)) if theirs.sequence < ours.sequence => their_seal,
            Some(_) => our_seal,
            None => base,
        })
    }

    /// The common ancestor of `ours` and `theirs` nearest `ours`, walking both histories whole:
    /// `Behind` when `theirs` is in `ours`'s history, and `Unreached` rather than `Unrelated`
    /// when they did not meet and a side passed a commit the store lacks. When both sides sealed
    /// the server's order on that ancestor, it is the seal that holds less (`sealed_alike`).
    pub fn common_ancestor(
        &self,
        ours: CommitId,
        theirs: CommitId,
    ) -> Result<MergeBase, StoreError> {
        let mut cut = false;
        let mut depths = HashMap::new();
        let mut queue = VecDeque::from([(ours, 0usize)]);
        while let Some((id, depth)) = queue.pop_front() {
            if depths.insert(id, depth).is_some() {
                continue;
            }
            match self.try_get(id)? {
                Some(commit) => {
                    queue.extend(commit.parents.into_iter().map(|parent| (parent, depth + 1)))
                }
                None => cut = true,
            }
        }
        if depths.contains_key(&theirs) {
            return Ok(MergeBase::Behind);
        }
        let mut best: Option<(CommitId, usize)> = None;
        let mut seen = HashSet::new();
        let mut queue = VecDeque::from([theirs]);
        while let Some(id) = queue.pop_front() {
            if !seen.insert(id) {
                continue;
            }
            if let Some(&depth) = depths.get(&id) {
                if best.is_none_or(|(_, current)| depth < current) {
                    best = Some((id, depth));
                }
                continue;
            }
            match self.try_get(id)? {
                Some(commit) => queue.extend(commit.parents),
                None => cut = true,
            }
        }
        Ok(match (best, cut) {
            (Some((base, _)), _) => MergeBase::Base(self.sealed_alike(base, ours, theirs)?),
            (None, true) => MergeBase::Unreached,
            (None, false) => MergeBase::Unrelated,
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
