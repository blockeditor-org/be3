use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::{Mutex, PoisonError};

use be_block_commit::{Commit, CommitId, CommitKind, Ordered, Run, SealedThrough, Unanswered};
use be_lib_parts::Part;
use uuid::Uuid;

use crate::{ObjectStore, StoreError, Vault};

#[cfg(test)]
mod tests;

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

/// Decoded commits that hold at most `DECODED_BYTES` in all, the oldest let go first.
#[derive(Default)]
struct Decoded {
    /// Boxed, as the table keeps up to twice the room its entries take, and three times while it
    /// grows.
    commits: HashMap<CommitId, Box<Commit>>,
    order: VecDeque<CommitId>,
    bytes: usize,
}

/// How many bytes of decoded commits a store keeps. Most commits take a few hundred, but one
/// may carry up to 64 KiB of metadata and a quarter of a million references.
const DECODED_BYTES: usize = 32 << 20;

/// The largest commit kept decoded: one larger is read from the vault each time.
const DECODED_COMMIT_BYTES: usize = 256 << 10;

/// What keeping `commit` holds: the commit, what it points to, and its places in the table and in
/// the order, each with as much room again as either has once it grew.
fn held(commit: &Commit) -> usize {
    let Commit {
        parents,
        manifest: _,
        author: _,
        time: _,
        kind,
        references,
        metadata,
        change: _,
        sealed_through: _,
        ordered: _,
        unanswered,
        log_through,
        rest,
    } = commit;
    let named = match kind {
        CommitKind::Bookmark(name) | CommitKind::Snapshot(name) => name.len(),
        CommitKind::Autosave | CommitKind::Merge | CommitKind::Import => 0,
        CommitKind::Other(kind) => kind.held(),
    };
    let signed = log_through.as_ref().map_or(0, |log| log.signature.len());
    let places = size_of::<(CommitId, Box<Commit>)>() + size_of::<CommitId>();
    2 * places
        + size_of::<Commit>()
        + size_of_val(parents.as_slice())
        + size_of_val(references.as_slice())
        + size_of_val(unanswered.as_slice())
        + metadata.len()
        + named
        + signed
        + rest.held()
}

impl Decoded {
    fn keep(&mut self, id: CommitId, commit: &Commit) {
        let size = held(commit);
        if size > DECODED_COMMIT_BYTES || self.commits.contains_key(&id) {
            return;
        }
        // The clone has no room to spare, as what was decoded may.
        self.commits.insert(id, Box::new(commit.clone()));
        self.order.push_back(id);
        self.bytes += size;
        while self.bytes > DECODED_BYTES {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            self.let_go(oldest);
        }
    }

    fn let_go(&mut self, id: CommitId) -> bool {
        let commit = self.commits.remove(&id);
        if let Some(commit) = &commit {
            self.bytes -= held(commit);
        }
        commit.is_some()
    }

    fn forget(&mut self, id: CommitId) {
        if self.let_go(id) {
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

    /// Stores `commit`, noting what it holds of its session's order (`Commit::ordered`), and of
    /// the edits that order may hold besides (`Commit::unanswered`).
    pub fn put(&self, key: Uuid, commit: &Commit) -> Result<CommitId, StoreError> {
        let ordered = self.ordered_by(commit)?;
        let commit = Commit {
            ordered,
            unanswered: self.unanswered_by(commit, ordered)?,
            ..commit.clone()
        };
        Ok(CommitId::from_hash(self.vault.put_value(key, &commit)?))
    }

    fn ordered_by(&self, commit: &Commit) -> Result<Option<Ordered>, StoreError> {
        if let Some(sealed) = commit.sealed_through
            && !sealed.offline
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
        // A stash a seal keeps adds nothing to what that holds.
        let holds = match commit.sealed_through {
            Some(_) => 1,
            None => usize::MAX,
        };
        let mut held = commit.ordered;
        for parent in commit.parents.iter().take(holds) {
            if let Some(ordered) = self.known(*parent)?.and_then(|parent| parent.ordered)
                && held.is_none_or(|held| held.count() < ordered.count())
            {
                held = Some(ordered);
            }
        }
        Ok(held)
    }

    /// The unanswered edits `commit`, which counts `ordered`, holds: its own and its parents'. A
    /// merge starts a run of the order, which passes over what it holds of them, so a seal of a
    /// later run than theirs says no more of them.
    fn unanswered_by(
        &self,
        commit: &Commit,
        ordered: Option<Ordered>,
    ) -> Result<Vec<Unanswered>, StoreError> {
        let mut held = commit.unanswered.clone();
        for parent in &commit.parents {
            held.extend(
                self.known(*parent)?
                    .into_iter()
                    .flat_map(|parent| parent.unanswered),
            );
        }
        let seals = commit.sealed_through.is_some_and(|sealed| !sealed.offline);
        let passed = |edits: &Unanswered| {
            seals
                && ordered.is_some_and(|ordered| {
                    ordered.run.order == edits.run.order && ordered.run.number > edits.run.number
                })
        };
        let mut last: BTreeMap<(u64, u64), Unanswered> = BTreeMap::new();
        for edits in held.into_iter().filter(|edits| !passed(edits)) {
            let kept = last.entry((edits.run.order, edits.origin)).or_insert(edits);
            kept.run.number = kept.run.number.max(edits.run.number);
            kept.through = kept.through.max(edits.through);
        }
        Ok(last.into_values().collect())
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
            None => self.vault.get_value(id.hash()),
        }
    }

    /// Commit `id`, or none where the vault does not hold it: one the vault let go of is never
    /// answered from what was decoded of it.
    pub fn try_get(&self, id: CommitId) -> Result<Option<Commit>, StoreError> {
        if !self.has(id)? {
            self.decoded().forget(id);
            return Ok(None);
        }
        let kept = self.decoded().commits.get(&id).map(|kept| (**kept).clone());
        if let Some(commit) = kept {
            return Ok(Some(commit));
        }
        let commit: Commit = self.vault.get_value(id.hash())?;
        self.decoded().keep(id, &commit);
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

    /// Whether `ancestor` is in `descendant`'s history, read only as far as tells
    /// (`DescentWalk`). A commit the store lacks (retention thinned it away) ends its chain, but
    /// not as a root does: a walk that does not reach `ancestor` and passed such a gap answers
    /// `Unreached`, not `No`.
    pub fn is_ancestor(
        &self,
        ancestor: CommitId,
        descendant: CommitId,
    ) -> Result<Descent, StoreError> {
        let mut walk = DescentWalk::new(descendant, ancestor);
        loop {
            if let Some(descent) = walk.step(self)? {
                return Ok(descent);
            }
        }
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

    /// The seal of the order `order` a device numbered offline that `head`'s history holds the
    /// most of, among those `wanted` takes that were made on `base` itself or on a later head the
    /// device had heard of, none on another of them. What lies past `base` is not walked.
    pub fn sealed_offline_on(
        &self,
        head: CommitId,
        base: Option<CommitId>,
        order: u64,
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
            // Its other parent, if any, is a stash it keeps.
            if let Some(sealed) = commit.sealed_through
                && sealed.offline
                && sealed.run.order == order
                && wanted(&sealed)
                && self.first_offline(commit.parents.first().copied(), base, order)?
                && found.is_none_or(|(_, held)| held.sequence < sealed.sequence)
            {
                found = Some((id, sealed));
            }
            queue.extend(commit.parents);
        }
        Ok(found)
    }

    /// Whether a seal of `order`, numbered offline, made on `on` is the first past `base`.
    fn first_offline(
        &self,
        on: Option<CommitId>,
        base: Option<CommitId>,
        order: u64,
    ) -> Result<bool, StoreError> {
        let (Some(head), Some(base)) = (on.filter(|_| on != base), base) else {
            return Ok(on == base);
        };
        // A head it heard of and never fetched says nothing of what it goes on from.
        let Some(commit) = self.known(head)? else {
            return Ok(true);
        };
        let another = (commit.sealed_through)
            .is_some_and(|sealed| sealed.offline && sealed.run.order == order);
        Ok(!another && self.is_ancestor(base, head)? == Descent::Yes)
    }

    /// Whether a merge in `head`'s history merged what was made on `commit`, a head of the block,
    /// into `on` or what that goes on from: a later head then, which holds all `commit` does
    /// though the store may lack what says so.
    pub fn merged_over(
        &self,
        head: CommitId,
        commit: CommitId,
        on: CommitId,
    ) -> Result<bool, StoreError> {
        for merge in (self.history(head)?.commits.values()).filter(|reached| reached.merge) {
            let Some((into, merged)) = merge.parents.split_first() else {
                continue;
            };
            if self.is_ancestor(*into, on)? != Descent::Yes {
                continue;
            }
            for side in merged {
                if self.is_ancestor(commit, *side)? == Descent::Yes {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// The unanswered edits (`Commit::unanswered`) `head` holds.
    pub fn unanswered(&self, head: CommitId) -> Result<Vec<Unanswered>, StoreError> {
        let commit = self.known(head)?;
        Ok(commit.map(|commit| commit.unanswered).unwrap_or_default())
    }

    /// Whether `head` holds all that `commit` does though its history may not have it: another
    /// device's seal of the entries `head` counts.
    pub fn counts(&self, head: CommitId, commit: CommitId) -> Result<bool, StoreError> {
        let sealed = self.try_get(commit)?.and_then(|commit| commit.sealed());
        Ok(self.history(head)?.counts(sealed))
    }

    /// How much `head` counts of the order named `order`: as far as which number, of which run.
    pub fn counted(&self, head: CommitId, order: u64) -> Result<Option<(u64, u64)>, StoreError> {
        Ok(self.history(head)?.orders.get(&order).copied())
    }

    /// The commits in `head`'s history past `on`, or all its history, that each add, to what their
    /// parent holds, an edit the server never answered and nothing else, of the edits `taken` names
    /// by their origins and how far: each after those it goes on from. None where one of those
    /// edits lies in no such commit, or the store lacks what says so. It may lack `on`, a head
    /// heard of and never fetched: what goes on from it says what it adds.
    pub fn unanswered_past(
        &self,
        head: CommitId,
        on: Option<CommitId>,
        taken: &[(u64, u64)],
    ) -> Result<Option<Vec<CommitId>>, StoreError> {
        let marks = |commit: &Commit| -> Vec<u64> {
            let through = |origin| {
                let mut held = commit.unanswered.iter();
                held.find(|held| held.origin == origin)
                    .map_or(0, |held| held.through)
            };
            taken.iter().map(|(origin, _)| through(*origin)).collect()
        };
        let below = match on {
            Some(on) => self.known(on)?.as_ref().map(marks),
            None => None,
        };
        let below = below.unwrap_or_else(|| vec![0; taken.len()]);
        let mut found = Vec::new();
        let mut seen: HashSet<CommitId> = on.into_iter().collect();
        // Each is met twice: before what it goes on from, and after.
        let mut stack = vec![(head, false)];
        while let Some((id, after)) = stack.pop() {
            if after {
                found.push(id);
                continue;
            }
            if !seen.insert(id) {
                continue;
            }
            let Some(commit) = self.known(id)? else {
                return Ok(None);
            };
            let held = marks(&commit);
            // Nothing it goes on from holds more of them than it does.
            let mut sides = taken.iter().zip(below.iter().zip(&held));
            if !sides.any(|((_, taken), (below, held))| below < taken && below < held) {
                continue;
            }
            // A stash a seal keeps adds nothing to what that holds.
            let kept = match commit.sealed_through {
                Some(_) => 1,
                None => usize::MAX,
            };
            let on_what: Vec<_> = commit.parents.iter().copied().take(kept).collect();
            let mut before = below.clone();
            for parent in on_what.iter().filter(|parent| Some(**parent) != on) {
                let Some(parent) = self.known(*parent)? else {
                    return Ok(None);
                };
                let further = before.iter_mut().zip(marks(&parent));
                further.for_each(|(before, held)| *before = held.max(*before));
            }
            for ((_, taken), (before, held)) in taken.iter().zip(before.iter().zip(&held)) {
                // The order took a part of what it adds, after the edits before those.
                if before < taken && taken < held && *before > 0 {
                    return Ok(None);
                }
                if before < held && held <= taken {
                    stack.push((id, true));
                }
            }
            stack.extend(on_what.into_iter().map(|parent| (parent, false)));
        }
        Ok(Some(found))
    }

    /// The commit a merge of `ours` and `theirs` starts from, which holds what both do: `Behind`
    /// when `theirs` is in `ours`'s history, and `Unreached` rather than `Unrelated` when there is
    /// none and a side passed a commit the store lacks.
    ///
    /// One side holds all that a commit of the other holds when it has that commit in its own
    /// history, other than as a stash a seal keeps, whose content the seal lacks; or, for a seal of
    /// an order the server numbered, when it holds as much of that order and what the seal goes on
    /// from (`Commit::ordered`); or, for a merge, when it holds all it merged. So two devices that
    /// sealed one order, or merged one head into it, meet though neither has the other's commits,
    /// and so do histories the server thinned. Only a merge a session made (`CommitKind::Merge`)
    /// adds nothing to what it merged: a seal that keeps a stash holds the entries it sealed, and a
    /// repository's merge how someone resolved it. The base is the one of them, of either side,
    /// whose history holds the most of the order, or of two that hold as much, `ours`'s.
    ///
    /// Two seals of one order may be made on different commits, so none of them need hold all that
    /// both sides do: the nearest commit in both by their parents, and the entries both counted.
    /// The base is then that commit with those entries replayed on it (`MergeBase::Replayed`).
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
            theirs.below.extend(below.content);
        }
        let most = ours.meets(&theirs, true);
        let on = ours.meets(&theirs, false);
        let cut = ours.cut || theirs.cut;
        if (on.is_some() || !cut)
            && let Some(shared) = self.shared_past(on, &ours, &theirs)?
        {
            let holds_all = |held: &History| {
                held.orders.get(&shared.order) >= Some(&shared.through)
                    && on.is_none_or(|on| held.holds(on))
            };
            return Ok(match most {
                Some(most) if holds_all(&self.history(most)?) => match shared.unanswered.is_empty()
                {
                    true => MergeBase::Base(most),
                    false => MergeBase::Replayed {
                        on: Some(most),
                        shared: SharedEntries {
                            after: Some(shared.through),
                            ..shared
                        },
                    },
                },
                _ => MergeBase::Replayed { on, shared },
            });
        }
        Ok(match on.or(most) {
            Some(base) => MergeBase::Base(base),
            None if cut => MergeBase::Unreached,
            None => MergeBase::Unrelated,
        })
    }

    /// `base`, the base of a merge whose content is gone, said without it: a seal by the commit it
    /// goes on from with the entries it sealed replayed on that. None where nothing tells what it
    /// held: the store lacks it, it sealed no entries, or it holds edits unanswered, which no entry
    /// says.
    pub fn without_content(&self, base: CommitId) -> Result<Option<MergeBase>, StoreError> {
        let commit = (self.try_get(base)?).filter(|commit| commit.unanswered.is_empty());
        let Some(sealed) = commit.and_then(|commit| commit.sealed()) else {
            return Ok(None);
        };
        let order = sealed.run.order;
        let after = match sealed.from {
            Some(from) => self.counted(from, order)?,
            None => None,
        };
        Ok(Some(MergeBase::Replayed {
            on: sealed.from,
            shared: SharedEntries {
                order,
                after,
                through: sealed.count(),
                unanswered: Vec::new(),
                to: sealed.count(),
            },
        }))
    }

    /// What `ours` and `theirs` both hold of the order `ours`'s head counts, past what `on` does,
    /// and what one that counts less of it may hold besides (`SharedEntries::unanswered`).
    fn shared_past(
        &self,
        on: Option<CommitId>,
        ours: &History,
        theirs: &History,
    ) -> Result<Option<SharedEntries>, StoreError> {
        let counted = |history: &History, order| history.orders.get(&order).copied();
        let Some(order) = ours.order.or(theirs.order) else {
            return Ok(None);
        };
        let on = on.map(|on| self.history(on)).transpose()?;
        let after = on.as_ref().and_then(|on| counted(on, order));
        let counts = [ours, theirs].map(|side| counted(side, order));
        let (less, to) = match counts[0] <= counts[1] {
            true => (ours, counts[1]),
            false => (theirs, counts[0]),
        };
        let through = counts[0].min(counts[1]);
        let Some(to) = to else {
            return Ok(None);
        };
        let unanswered: Vec<Unanswered> = less
            .unanswered
            .iter()
            .filter(|edits| edits.run.order == order && through < Some(to))
            .filter(|edits| {
                on.as_ref().is_none_or(|on| {
                    !on.unanswered.iter().any(|held| {
                        held.origin == edits.origin
                            && held.run.order == order
                            && held.through >= edits.through
                    })
                })
            })
            .copied()
            .collect();
        Ok(
            (through > after || !unanswered.is_empty()).then(|| SharedEntries {
                order,
                after,
                through: through.unwrap_or_default(),
                unanswered,
                to,
            }),
        )
    }

    fn history(&self, head: CommitId) -> Result<History, StoreError> {
        let commit = self.try_get(head)?;
        let mut history = History {
            order: commit
                .as_ref()
                .and_then(|commit| commit.ordered)
                .map(|ordered| ordered.run.order),
            unanswered: commit.map(|commit| commit.unanswered).unwrap_or_default(),
            ..History::default()
        };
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
            let marked = commit
                .as_ref()
                .is_some_and(|commit| commit.sealed_through.is_some());
            let parents = commit.map(|commit| commit.parents).unwrap_or_default();
            queue.extend(parents.iter().map(|parent| (*parent, depth + 1)));
            history.commits.insert(
                id,
                Reached {
                    depth,
                    ordered,
                    sealed,
                    merge,
                    marked,
                    parents,
                },
            );
        }
        let mut queue = vec![head];
        while let Some(id) = queue.pop() {
            if history.content.insert(id) {
                let reached = &history.commits[&id];
                queue.extend(reached.goes_on());
                if let Some(ordered) = reached.ordered {
                    history.holds_through(ordered.run.order, ordered.count());
                    history.below.extend(ordered.from);
                }
            }
        }
        Ok(history)
    }
}

/// A head's history, as far as the store holds it.
#[derive(Default)]
struct History {
    commits: HashMap<CommitId, Reached>,
    /// Those of them whose content it holds: not the stashes its seals keep.
    content: HashSet<CommitId>,
    /// The most it holds of each order the server numbered (`Ordered::count`), by its name.
    orders: HashMap<u64, (u64, u64)>,
    /// The order its head counts.
    order: Option<u64>,
    /// The unanswered edits its head holds (`Commit::unanswered`).
    unanswered: Vec<Unanswered>,
    /// More that it goes on from, thinned away or not: what its commits' orders do
    /// (`Ordered::from`).
    below: HashSet<CommitId>,
    /// Whether it passed a commit the store lacks.
    cut: bool,
}

struct Reached {
    /// How far from the head it is.
    depth: usize,
    /// The most it and what it goes on from hold of the server's order.
    ordered: Option<Ordered>,
    /// What it holds of that order itself, for a seal of it.
    sealed: Option<Ordered>,
    /// Whether it holds what its parents do and nothing else.
    merge: bool,
    /// Whether it is a seal, of whichever order: any parent past its first is a stash it keeps.
    marked: bool,
    /// None too for a commit the store lacks.
    parents: Vec<CommitId>,
}

impl Reached {
    /// How much of the server's order it counts.
    fn order(&self) -> Option<(u64, u64)> {
        self.ordered.map(|ordered| ordered.count())
    }

    /// The parents whose content it holds.
    fn goes_on(&self) -> &[CommitId] {
        match self.marked {
            true => &self.parents[..self.parents.len().min(1)],
            false => &self.parents,
        }
    }
}

impl History {
    fn holds_through(&mut self, order: u64, count: (u64, u64)) {
        let held = self.orders.entry(order).or_insert(count);
        *held = count.max(*held);
    }

    /// Whether a commit is a seal of the server's order, `sealed`, that holds nothing this does
    /// not: it holds as much of that order, and what the seal goes on from.
    fn counts(&self, sealed: Option<Ordered>) -> bool {
        sealed.is_some_and(|sealed| {
            let held = self.orders.get(&sealed.run.order);
            held.is_some_and(|held| sealed.count() <= *held)
                && sealed.from.is_none_or(|from| self.holds(from))
        })
    }

    fn holds(&self, commit: CommitId) -> bool {
        self.content.contains(&commit) || self.below.contains(&commit)
    }

    /// The commit both histories hold (`nearest_in`), of either, that holds the most of the order,
    /// or of two that hold as much, this one's unless the other goes on from it.
    fn meets(&self, other: &History, numbered: bool) -> Option<CommitId> {
        match (
            self.nearest_in(other, numbered),
            other.nearest_in(self, numbered),
        ) {
            (Some(ours), Some(theirs))
                if other.commits[&theirs].order() > self.commits[&ours].order()
                    || other.under([theirs]).contains(&ours) =>
            {
                Some(theirs)
            }
            (ours, theirs) => ours.or(theirs),
        }
    }

    /// The commits in the histories of `commits`, all in this one.
    fn under(&self, commits: impl IntoIterator<Item = CommitId>) -> HashSet<CommitId> {
        let mut below = HashSet::new();
        let mut queue: Vec<CommitId> = commits.into_iter().collect();
        while let Some(id) = queue.pop() {
            for parent in &self.commits[&id].parents {
                if below.insert(*parent) {
                    queue.push(*parent);
                }
            }
        }
        below
    }

    /// Of the commits `other` holds all of that no other such commit goes on from, the one that
    /// holds the most of the order, then the nearest this history's head (`common_ancestor`).
    /// With `numbered`, a seal counts as held where `other` counts as much of its order.
    fn nearest_in(&self, other: &History, numbered: bool) -> Option<CommitId> {
        let mut held: HashSet<CommitId> = self
            .commits
            .iter()
            .filter(|(id, _)| self.content.contains(id))
            .filter(|(id, reached)| other.holds(**id) || numbered && other.counts(reached.sealed))
            .map(|(id, _)| *id)
            .collect();
        // A merge comes after what it merges, which may be merges too: again until none is found.
        loop {
            let merges: Vec<CommitId> = self
                .commits
                .iter()
                .filter(|(id, reached)| {
                    reached.merge
                        && self.content.contains(id)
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
        let below = self.under(held.iter().copied());
        held.into_iter()
            .filter(|id| !below.contains(id))
            .min_by_key(|id| {
                let reached = &self.commits[id];
                (std::cmp::Reverse(reached.order()), reached.depth, *id)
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

/// A walk that tells whether one commit descends from another: from both back a level of parents
/// at a time, as what is behind the ancestor cannot descend from it. Of two commits in one history
/// it so reads what lies between them, or between each and where they meet, however long the
/// history is. Only where they never meet, or the ancestor's side cannot be read, is the
/// descendant's history read whole. The caller fetches `frontier` before each `step`, and
/// `behind` where it can.
pub struct DescentWalk {
    ancestor: CommitId,
    /// The parents of each commit reached from the descendant, none until they are read.
    reached: HashMap<CommitId, Vec<CommitId>>,
    frontier: Vec<CommitId>,
    /// The commits reached from the ancestor, none of which descends from it.
    behind: HashSet<CommitId>,
    behind_frontier: Vec<CommitId>,
    /// Whether the walk from the descendant reached a commit the store lacks.
    cut: bool,
}

impl DescentWalk {
    pub fn new(descendant: CommitId, ancestor: CommitId) -> Self {
        Self {
            ancestor,
            reached: HashMap::from([(descendant, Vec::new())]),
            frontier: vec![descendant],
            behind: HashSet::new(),
            behind_frontier: vec![ancestor],
            cut: false,
        }
    }

    /// The commits on the descendant's side whose parents the next `step` reads, to fetch first.
    pub fn frontier(&self) -> &[CommitId] {
        &self.frontier
    }

    /// Those on the ancestor's side. They only save reading: one that is not there or does not
    /// open ends its chain.
    pub fn behind(&self) -> &[CommitId] {
        &self.behind_frontier
    }

    /// Takes one level of parents from each end; answers once it is told.
    pub fn step<S: ObjectStore>(
        &mut self,
        store: &CommitStore<S>,
    ) -> Result<Option<Descent>, StoreError> {
        if let Some(over) = self.over() {
            return Ok(Some(over));
        }
        for id in std::mem::take(&mut self.frontier) {
            let Some(commit) = store.try_get(id)? else {
                self.cut = true;
                continue;
            };
            for parent in &commit.parents {
                if !self.behind.contains(parent) && !self.reached.contains_key(parent) {
                    self.reached.insert(*parent, Vec::new());
                    self.frontier.push(*parent);
                }
            }
            self.reached.insert(id, commit.parents);
        }
        if let Some(over) = self.over() {
            return Ok(Some(over));
        }
        for id in std::mem::take(&mut self.behind_frontier) {
            let commit = store.try_get(id).ok().flatten();
            // What the other end read already is behind too, down to where it is now.
            let mut parents = commit.map(|commit| commit.parents).unwrap_or_default();
            while let Some(parent) = parents.pop() {
                if self.behind.insert(parent) {
                    match self.reached.get(&parent) {
                        Some(read) if !read.is_empty() => parents.extend(read),
                        _ => self.behind_frontier.push(parent),
                    }
                }
            }
        }
        self.frontier.retain(|id| !self.behind.contains(id));
        Ok(self.over())
    }

    fn over(&self) -> Option<Descent> {
        if self.reached.contains_key(&self.ancestor) {
            return Some(Descent::Yes);
        }
        self.frontier.is_empty().then_some(match self.cut {
            true => Descent::Unreached,
            false => Descent::No,
        })
    }
}

/// Where two heads' histories meet, as far as a `MergeBaseWalk` looked.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MergeBase {
    /// `theirs` is in `ours`'s history: everything it holds, `ours` holds too.
    Behind,
    /// The common ancestor nearest the two heads.
    Base(CommitId),
    /// No commit holds just what both heads do: `on`, the nearest in both histories, does with
    /// the entries `shared` replayed on it.
    Replayed {
        on: Option<CommitId>,
        shared: SharedEntries,
    },
    /// The two histories share no commit: each was walked to its root.
    Unrelated,
    /// They did not meet within the walk's depth, or before a side reached a commit the store
    /// lacks (retention thinned it away), which says nothing of what lies past it. A caller falls
    /// back to the head its own side was made from: what reached past the gap was made on it.
    Unreached,
}

/// The entries of the server's order `order` (`Run::order`) two histories both hold past a commit:
/// those after what it counts (`Ordered::count`), none if it counts none, through the lower of
/// the two sides' counts. And of those from there through the higher one, `to`, the edits the
/// other side holds without counting them, as the server never answered them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SharedEntries {
    pub order: u64,
    pub after: Option<(u64, u64)>,
    pub through: (u64, u64),
    pub unanswered: Vec<Unanswered>,
    pub to: (u64, u64),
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
