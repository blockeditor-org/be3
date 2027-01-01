use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};

use be_block_commit::{CommitId, now_milliseconds};
use be_block_content::Misread;
use be_block_graph::{Access, BlockParent};
use be_block_protocol::{BlockSummary, ErrorCode, KeyKind, Listing, PublishOutcome};
use be_block_store::{Descent, MergeBase, ObjectStore, StoreError};
use be_lib_parts::Hash;
use uuid::Uuid;

use super::{Drained, Peer, Reconciled, Restored, scope_of};
use crate::{
    ClientError,
    refs::{
        Creation, Defining, Holding, Moving, Op, Pending, PendingCounts, Unsendable, UnsentBlock,
        batch::Batch,
    },
};

impl<S: ObjectStore> Peer<S> {
    pub fn pending(&self) -> PendingCounts {
        self.refs.counts()
    }

    /// The waiting operations read so far (`Refs::outbox_visited`).
    #[cfg(test)]
    pub(crate) fn outbox_visited(&self) -> u64 {
        self.refs.outbox_visited()
    }

    /// The first `most` operations waiting in the outbox, in the order the drain sends them: each
    /// one's kind and block, for a host to name what keeps it from being in step.
    pub fn outbox_front(&self, most: usize) -> Vec<(&'static str, Uuid)> {
        self.refs.outbox_front(most, |op| {
            let kind = match op {
                Op::Create(_) => "create",
                Op::Publish(_) => "publish",
                Op::Move(_) => "move",
                Op::Define(_) => "define",
                Op::Hold(_) => "hold",
                Op::Append(_) | Op::Unsealed(_) => "append",
                Op::Unread(_) => "unread",
            };
            (kind, op.block())
        })
    }

    pub fn has_pending(&self, block: Uuid) -> bool {
        self.refs.has_pending(block)
    }

    /// `Refs::taken_back`.
    pub fn taken_back(&self, commit: CommitId) -> bool {
        self.refs.taken_back(commit)
    }

    /// Whether `commit` was set aside from `block` and the block's head went back to the
    /// server's (`set_edit_aside`): nothing more is to go on it.
    pub fn left_aside(&self, block: Uuid, commit: CommitId) -> bool {
        self.refs.left_aside(block, commit)
    }

    /// Whether `commit` waits in `block`'s outbox and the server's journal holds every edit in it
    /// (`Write::journaled`), as it then does those of a merge of it.
    pub fn waits_journaled(&self, block: Uuid, commit: CommitId) -> bool {
        self.refs.waits_journaled(block, commit)
    }

    /// Whether what was made on an edit set aside of `block` went aside with it.
    pub fn more_went_aside(&self, block: Uuid) -> bool {
        self.refs.more_went_aside(block)
    }

    /// Takes back `commit`, a seal or merge of `block` whose edits the server's journal holds
    /// (`InJournals::journaled`), if `published` says the server will never take it, or that it goes
    /// on a commit set aside: set aside, it would keep those edits twice. The seal's replica makes another once its content may pass.
    pub fn take_back_refused(
        &self,
        block: Uuid,
        commit: CommitId,
        published: &Result<super::Saved, ClientError>,
    ) -> Result<bool, ClientError> {
        let why = match published {
            // Stamped too far ahead, it is stamped again as the outbox drains.
            Err(ClientError::Refused(code, _))
                if self.never_taken(*code) && *code != ErrorCode::CommitAhead =>
            {
                Some(crate::refs::Aside::Refused(*code))
            }
            Ok(super::Saved::Kept(_)) => self
                .pending_publish(block, commit)
                .and_then(|(_, pending)| self.refs.goes_on_refused(&pending)),
            _ => None,
        };
        match why {
            Some(why) => Ok(self.refs.withdraw_numbered(block, commit, why)?),
            None => Ok(false),
        }
    }

    /// Whether what this device made of the block is set aside (`unsent`).
    pub fn is_unsent(&self, block: Uuid) -> bool {
        self.refs.is_unsent(block)
    }

    /// Why the server does not have `block`, when its creation was refused and set aside among
    /// the unsent edits. One the server has, whose edit alone was refused, has none.
    pub fn refused_creation(&self, block: Uuid) -> Option<crate::refs::Aside> {
        self.refs.refused_creation(block)
    }

    /// Whether the block's creation waits in the outbox: the server does not know the block yet.
    pub fn creating(&self, block: Uuid) -> bool {
        self.refs.creating(block)
    }

    /// Whether the server does not have the block: its creation waits in the outbox, or was
    /// refused and set aside among the unsent edits, where it waits to be restored.
    pub fn uncreated(&self, block: Uuid) -> bool {
        self.refs.creating(block) || self.refs.creation_set_aside(block)
    }

    /// Where the server has the block while a move of it is not taken, and where that was to go
    /// (`Refs::moved`).
    pub fn moved(&self, block: Uuid) -> Option<(Option<BlockParent>, BlockParent)> {
        self.refs.moved(block)
    }

    /// The blocks whose moves wait in the outbox, each with where it came from.
    pub fn moves(&self) -> HashMap<Uuid, Option<BlockParent>> {
        self.refs.moves()
    }

    /// Whether a creation, move or definition of the block waits in the outbox, so what comes
    /// after it waits there too and goes in order.
    pub fn has_structural(&self, block: Uuid) -> bool {
        self.refs.has_structural(block)
    }

    /// Moves a block on this device and keeps the move in the outbox for the drain to send.
    pub fn keep_move(&self, block: Uuid, parent: BlockParent) -> Result<(), ClientError> {
        self.move_locally(block, parent)
    }

    pub fn pending_commits(&self, block: Uuid) -> Vec<CommitId> {
        self.refs.pending_for(block, |ops| {
            ops.filter_map(|(_, op)| match op {
                Op::Publish(pending) => Some(pending.commit),
                _ => None,
            })
            .collect()
        })
    }

    /// The commits of `block` waiting to be sent that history keeps, and what each keeps in it.
    pub(super) fn kept_by_waiting(&self, block: Uuid) -> impl Iterator<Item = CommitId> {
        let mut waiting = self.waiting_publishes(block);
        waiting.retain(|(_, pending)| pending.pinned);
        let pinned: HashSet<_> = waiting.iter().map(|(_, pending)| pending.commit).collect();
        waiting.into_iter().flat_map(move |(_, pending)| {
            let beside = usize::from(pending.expected.is_some());
            let mut kept: Vec<_> = pending.parents.into_iter().skip(beside).collect();
            // A merge sent in the place of another that waits is kept for that one's sake.
            match kept.iter().any(|parent| pinned.contains(parent)) {
                true => kept.clear(),
                false => kept.insert(0, pending.commit),
            }
            kept
        })
    }

    /// `pending_commits`, as the server's history will list them.
    pub fn pending_history(&self, block: Uuid) -> Vec<be_block_protocol::HistoryEntry> {
        self.refs.pending_for(block, |ops| {
            ops.filter_map(|(_, op)| match op {
                Op::Publish(pending) => Some(be_block_protocol::HistoryEntry {
                    commit: pending.commit,
                    parents: pending.parents.clone(),
                    time: pending.time,
                    pinned: pending.pinned,
                    head: false,
                }),
                _ => None,
            })
            .collect()
        })
    }

    /// The newest commit in `head`'s history the server took, as far as this device knows:
    /// `head` itself unless it waits in the outbox or was taken back from it
    /// (`taken_back`), else the head those commits under it were built on. None when they
    /// were built on no head, or one taken back does not load.
    pub fn left_head(&self, block: Uuid, head: CommitId) -> Option<CommitId> {
        let waiting: HashMap<CommitId, Option<CommitId>> = self.refs.pending_for(block, |ops| {
            ops.filter_map(|(_, op)| match op {
                Op::Publish(pending) => Some((pending.commit, pending.expected)),
                _ => None,
            })
            .collect()
        });
        let mut current = head;
        // Each goes on an older commit, so the walk ends.
        loop {
            current = match waiting.get(&current) {
                Some(expected) => (*expected)?,
                // A commit goes on its first parent, and brings the others in.
                None if self.refs.taken_back(current) => {
                    *(self.commits.try_get(current).ok()??.parents).first()?
                }
                None => return Some(current),
            };
        }
    }

    pub(crate) fn pending_publish(&self, block: Uuid, commit: CommitId) -> Option<(u64, Pending)> {
        self.refs.pending_for(block, |ops| {
            ops.filter_map(|(sequence, op)| match op {
                Op::Publish(pending) if pending.commit == commit => {
                    Some((sequence, pending.clone()))
                }
                _ => None,
            })
            .next()
        })
    }

    /// `Refs::withdraw`.
    pub fn withdraw(
        &self,
        block: Uuid,
        commit: CommitId,
        before: Option<CommitId>,
    ) -> Result<(), ClientError> {
        Ok(self.refs.withdraw(block, commit, before)?)
    }

    pub fn known_summary(&self, block: Uuid) -> Option<BlockSummary> {
        self.refs.summary(block)
    }

    /// The mark of a block given `parent`, whose content is not asked whether it lists the block
    /// already: that ends the mark wherever it is read.
    fn unplaced_over_head_of(&self, parent: BlockParent) -> Option<be_block_graph::Unplaced> {
        let parent = self.refs.summary(parent.block()?)?;
        Some(be_block_graph::Unplaced {
            over: self.head_of(&parent),
        })
    }

    pub(super) fn move_locally(&self, block: Uuid, parent: BlockParent) -> Result<(), ClientError> {
        let Some(mut summary) = self.refs.summary(block) else {
            return Err(ClientError::Disconnected(format!(
                "block {block} is not saved on this device, so it cannot move offline"
            )));
        };
        // Refused as the server refuses it, so a move that waits to be sent (offline, or on a
        // local account, which never sends it) never leaves a block its own ancestor here: up
        // from the new parent, as far as this device knows the blocks above.
        if let BlockParent::Block(target) = parent {
            let mut above = Some(target);
            let mut seen = HashSet::new();
            while let Some(up) = above {
                if up == block {
                    return Err(ClientError::Refused(
                        ErrorCode::ParentCycle,
                        "that parent would make the block its own ancestor".into(),
                    ));
                }
                if !seen.insert(up) {
                    break;
                }
                above = match self.refs.summary(up).and_then(|summary| summary.parent) {
                    Some(BlockParent::Block(next)) => Some(next),
                    _ => None,
                };
            }
        }
        let from = summary.parent;
        let unplaced = self.unplaced_over_head_of(parent);
        self.refs.push_move(Moving {
            block,
            parent,
            from,
            unplaced,
        })?;
        summary.parent = Some(parent);
        summary.unplaced = unplaced;
        self.refs.revise(summary)?;
        self.settle_locally()?;
        Ok(())
    }

    /// Has the block `there` tells of move to `to` as the rest of `batch` is kept.
    pub(super) fn move_in(&self, batch: &mut Batch<'_>, there: &BlockSummary, to: BlockParent) {
        let unplaced = self.unplaced_over_head_of(to);
        batch.push(vec![Op::Move(Moving {
            block: there.id,
            parent: to,
            from: there.parent,
            unplaced,
        })]);
        let moved = BlockSummary {
            parent: Some(to),
            unplaced,
            ..there.clone()
        };
        let listing = match to {
            BlockParent::Detached => Listing::Deleted,
            to => Listing::Children(to),
        };
        batch.add_to_listing(listing, &moved);
    }

    /// Keeps a hold of `objects` for `block` in the outbox, which uploads and holds them once it
    /// is sent (`drain_hold`): kept on this device meanwhile.
    pub(super) fn hold_later(
        &self,
        block: Uuid,
        objects: &[Hash],
        hold: be_block_protocol::Hold,
    ) -> Result<(), ClientError> {
        self.commits.vault().store().sync(objects)?;
        self.refs.push(Op::Hold(Holding {
            block,
            objects: objects.to_vec(),
            lasting: matches!(hold, be_block_protocol::Hold::Lasting),
        }))?;
        self.settle_locally()?;
        Ok(())
    }

    /// The block's history as far as this device holds it, from the server's head as last heard
    /// back through every parent it has: what `history` answers offline. A commit it never
    /// fetched ends the walk there. The walk from a later head stops at the commits the last
    /// walk of the block already put down (`HeldHistory`): a history listed again as each
    /// keystroke seals a commit read each commit of it again, which cost a keystroke more the
    /// longer the history grew.
    pub(super) fn history_held(
        &self,
        block: Uuid,
    ) -> Result<Vec<be_block_protocol::HistoryEntry>, ClientError> {
        let head = self
            .known_remote_head(block)
            .or_else(|| self.refs.summary(block).and_then(|summary| summary.head));
        let mut histories = self
            .held_histories
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !histories.contains_key(&block)
            && histories.len() >= HELD_HISTORIES
            && let Some(least) = histories
                .iter()
                .min_by_key(|(_, held)| held.used)
                .map(|(block, _)| *block)
        {
            histories.remove(&least);
        }
        let used = histories.values().map(|held| held.used).max().unwrap_or(0) + 1;
        let held = histories.entry(block).or_default();
        held.used = used;
        // What its head reaches through no commit this device has is listed all the same.
        let heads: Vec<CommitId> = head.into_iter().chain(self.refs.older(block)).collect();
        if held.head == head && held.missing.is_empty() {
            return Ok(held.entries.clone());
        }
        // Each commit after its parents (a walk that puts a commit down once every parent it
        // holds is down), then by time, which keeps that order where two share one, and listed
        // from the newest.
        let mut added = Vec::new();
        // A commit missing here is looked for again by the next walk: it may be fetched since.
        let mut missing = HashSet::new();
        let mut stack: Vec<(CommitId, bool)> = (heads.iter().copied())
            .chain(held.missing.drain())
            .map(|id| (id, false))
            .collect();
        while let Some((id, parents_down)) = stack.pop() {
            if held.done.contains(&id) || missing.contains(&id) {
                continue;
            }
            let Some(commit) = self.commits.try_get(id)? else {
                missing.insert(id);
                continue;
            };
            if !parents_down {
                stack.push((id, true));
                stack.extend(
                    commit
                        .parents
                        .iter()
                        .filter(|parent| !held.done.contains(*parent) && !missing.contains(*parent))
                        .map(|parent| (*parent, false)),
                );
                continue;
            }
            held.done.insert(id);
            added.push(be_block_protocol::HistoryEntry {
                commit: id,
                parents: commit.parents,
                time: commit.time,
                pinned: commit.kind.is_pinned(),
                head: false,
            });
        }
        // What the head reaches, of what any walk put down, each after its parents in the order
        // a walk from the head puts them down: a head moved back (another device's history
        // taking over) leaves out what it does not reach, and the order is a fresh walk's
        // whichever walk found each commit.
        let mut known: HashMap<CommitId, be_block_protocol::HistoryEntry> = held
            .entries
            .drain(..)
            .chain(added)
            .map(|entry| (entry.commit, entry))
            .collect();
        let mut entries: Vec<be_block_protocol::HistoryEntry> = Vec::new();
        let mut visited = HashSet::new();
        let mut stack: Vec<(CommitId, bool)> = heads.iter().map(|id| (*id, false)).collect();
        while let Some((id, parents_down)) = stack.pop() {
            if parents_down {
                if let Some(entry) = known.remove(&id) {
                    entries.push(be_block_protocol::HistoryEntry {
                        head: Some(entry.commit) == head,
                        ..entry
                    });
                }
                continue;
            }
            if !visited.insert(id) {
                continue;
            }
            let Some(entry) = known.get(&id) else {
                continue;
            };
            stack.push((id, true));
            stack.extend(
                entry
                    .parents
                    .iter()
                    .filter(|parent| !visited.contains(*parent))
                    .map(|parent| (*parent, false)),
            );
        }
        entries.sort_by_key(|entry| entry.time);
        entries.reverse();
        // Only what is listed stops a later walk: a commit left out here (the head moved off
        // it) is walked again should the head move back.
        held.done = entries.iter().map(|entry| entry.commit).collect();
        // Only what is still missing from what the head reaches is looked for again.
        let parents: HashSet<CommitId> = entries
            .iter()
            .flat_map(|entry| entry.parents.iter().copied())
            .collect();
        held.missing = missing
            .into_iter()
            .filter(|id| heads.contains(id) || parents.contains(id))
            .collect();
        held.entries = entries;
        held.head = head;
        Ok(held.entries.clone())
    }

    pub(super) fn define_locally(
        &self,
        mut summary: BlockSummary,
        metadata: Vec<u8>,
        references: Vec<Uuid>,
    ) -> Result<BlockSummary, ClientError> {
        self.refs.push(Op::Define(Defining {
            block: summary.id,
            metadata: metadata.clone(),
            references,
            from: None,
        }))?;
        summary.metadata = metadata;
        if self.local {
            // Counted as a server does, from none as it is made or carried (`Peer::brings`).
            summary.version = Some(summary.version.map_or(1, |version| version + 1));
        }
        self.refs.revise(summary.clone())?;
        self.settle_locally()?;
        Ok(summary)
    }

    /// The server holds `head` of `block`: drops from the outbox every commit `head` is or
    /// descends from. Fetch `head`'s history first (`fetch_history`): a commit past what this
    /// device holds of it is not found.
    pub(super) fn settle(&self, block: Uuid, head: CommitId) -> Result<(), ClientError> {
        let mut waiting = Vec::new();
        // A commit built on `head` is not below it: left out, or the walk below would read the
        // whole history for one it never meets. The outbox alone can not tell the others: a
        // commit the server took unanswered waits below a head another device published on it.
        let mut above = HashSet::from([head]);
        self.refs.pending_for(block, |ops| {
            for (sequence, op) in ops {
                let Op::Publish(pending) = op else { continue };
                if pending.parents.iter().any(|parent| above.contains(parent)) {
                    above.insert(pending.commit);
                } else {
                    waiting.push((sequence, pending.commit));
                }
                // A commit waits after every one it descends from, sealed again and restored
                // ones too (`Refs::replace_publishes`, `Refs::restore_unsent`): `head` descends
                // from none after it.
                if pending.commit == head {
                    break;
                }
            }
        });
        let targets = waiting.iter().map(|(_, commit)| *commit).collect();
        let reached = self.ancestors_among(head, &targets)?;
        let settled: Vec<u64> = waiting
            .iter()
            .filter(|(_, commit)| reached.contains(commit))
            .map(|(sequence, _)| *sequence)
            .collect();
        // One rejected is taken with what waited and holds it: found from there, as most are never
        // taken, and a walk for those would read the whole history.
        let mut taken: HashSet<CommitId> = targets.intersection(&reached).copied().collect();
        let mut holding: Vec<CommitId> = taken.iter().copied().collect();
        while let Some(commit) = holding.pop() {
            let Some(commit) = self.commits.try_get(commit)? else {
                continue;
            };
            for parent in commit.parents {
                if self.refs.rejected(parent) && taken.insert(parent) {
                    holding.push(parent);
                }
            }
        }
        self.refs
            .settle(block, &settled, &taken, head, self.behind(), |local| {
                local.is_none_or(|local| local == head || reached.contains(&local))
            })?;
        Ok(())
    }

    /// Whether a commit of `block` waits in the outbox ahead of `commit` (at `sequence`) that
    /// `commit` does not descend from: sent first, `commit` would leave it behind.
    pub(super) fn beside(
        &self,
        block: Uuid,
        sequence: u64,
        commit: CommitId,
    ) -> Result<bool, ClientError> {
        let ahead: HashSet<CommitId> = self.refs.pending_for(block, |ops| {
            ops.take_while(|(other, _)| *other < sequence)
                .filter_map(|(_, op)| match op {
                    Op::Publish(pending) => Some(pending.commit),
                    _ => None,
                })
                .collect()
        });
        if ahead.is_empty() {
            return Ok(false);
        }
        Ok(self.ancestors_among(commit, &ahead)?.len() < ahead.len())
    }

    /// Which of `targets` `head` is or descends from. Read breadth first until all are found, so
    /// recent ones on one side of a merge are found without the whole history of the other.
    fn ancestors_among(
        &self,
        head: CommitId,
        targets: &HashSet<CommitId>,
    ) -> Result<HashSet<CommitId>, ClientError> {
        let mut missing = targets.clone();
        missing.remove(&head);
        let mut seen = HashSet::from([head]);
        let mut frontier = VecDeque::from([head]);
        while !missing.is_empty()
            && let Some(id) = frontier.pop_front()
        {
            let Some(commit) = self.commits.try_get(id)? else {
                continue;
            };
            for parent in commit.parents {
                if seen.insert(parent) {
                    missing.remove(&parent);
                    frontier.push_back(parent);
                }
            }
        }
        Ok(targets.difference(&missing).copied().collect())
    }

    pub(super) fn create_locally(
        &self,
        creation: Creation,
        made: crate::peer::MadeRoot<'_>,
    ) -> Result<BlockSummary, ClientError> {
        let mut batch = self.refs.batch();
        let summary = self.record_creation(&mut batch, &creation);
        batch.push(vec![Op::Create(creation.clone())]);
        self.keep_made_log(&mut batch, &creation);
        made.hold();
        if let Err(error) = batch.write() {
            // The batch's own error says why, whether or not the disk takes this.
            let _ = self.forget_made(&creation);
            return Err(error.into());
        }
        self.settle_locally()?;
        Ok(summary)
    }

    /// Keeps on the device the log made with `creation` (`new_log`), once the outbox keeps it.
    pub(super) fn keep_made_log(&self, batch: &mut Batch<'_>, creation: &Creation) {
        let Some(root) = crate::peer::made_root(creation) else {
            return;
        };
        if let Some(mut kept) = self.keys.kept_log(creation.block)
            && kept.head == root
        {
            if self.local
                && let Ok(root) = be_block_keys::Entry::decode(&creation.root)
                && let Ok(placed) = be_block_keys::Entry::decode(&creation.placement)
            {
                // No server has where it was made (`lay_in`).
                kept.head = placed.hash();
                kept.place = 1;
                kept.current.push(kept.head);
                kept.steps = vec![root.into(), placed.into()];
            }
            batch.keep_new_log(creation.block, kept);
        }
    }

    /// Lets go of the root and log made with `creation` (`new_log`), on the device and in
    /// memory, as no server took it (`KeyBook::forget_made`).
    pub(super) fn forget_made(&self, creation: &Creation) -> Result<(), ClientError> {
        let Some(root) = crate::peer::made_root(creation) else {
            return Ok(());
        };
        let kept = creation.kept();
        let minted = creation.keys.keys.iter().map(|row| row.id);
        let unmade = crate::refs::Unmade {
            block: creation.block,
            root: Some(root),
            minted: minted.filter(|key| !kept.contains(key)).collect(),
            kept,
        };
        self.unmake(&unmade);
        Ok(self.refs.unmade_root(&unmade)?)
    }

    /// Lets go of the root and keys made with a block no server took, in memory.
    fn unmake(&self, unmade: &crate::refs::Unmade) {
        let (block, minted) = (&unmade.block, &unmade.minted);
        match unmade.root {
            Some(root) => self.keys.forget_made(*block, root, minted),
            None => self.keys.set_unmade(minted.iter().copied()),
        }
        self.keys.let_go(&unmade.kept);
        // Nothing is sealed under its keys any more: the block's key is the server's, read
        // again from its summary (`key_now`).
        let mut current = self.current.lock().unwrap();
        if current.get(block).is_some_and(|key| minted.contains(key)) {
            current.remove(block);
        }
    }

    /// A local account's outbox settled as a server would answer it (`Peer::local`): every
    /// creation, move, definition and hold is final as it was kept, and a commit is the block's
    /// head when it goes on the head the block has (`publish_locally`). One that does not waits
    /// as a divergence to merge, as the drain would find it, and what follows of its block
    /// waits behind it. Does nothing for a peer with a server.
    pub(super) fn settle_locally(&self) -> Result<Vec<Drained>, ClientError> {
        let mut outcomes = Vec::new();
        if !self.local {
            return Ok(outcomes);
        }
        let mut stopped = HashSet::new();
        for (sequence, op) in self.refs.outbox() {
            let block = op.block();
            if stopped.contains(&block) || !self.refs.holds(sequence) {
                continue;
            }
            if let Some(why) = self.refs.unread(block) {
                stopped.insert(block);
                outcomes.push(Drained::Unread { block, why });
                continue;
            }
            let outcome = match op {
                Op::Publish(pending) => match self.publish_locally(&pending)? {
                    PublishOutcome::Published(head) => {
                        self.settle(block, head)?;
                        let mut objects = pending.chunks.clone();
                        objects.push(pending.commit.hash());
                        self.grow_locally(block, &objects)?;
                        // Its summary says the head too, as a server's listing would.
                        if let Some(mut summary) = self.refs.summary(block)
                            && summary.head != Some(head)
                        {
                            summary.head = Some(head);
                            self.refs.revise(summary)?;
                        }
                        Drained::Published { block, head }
                    }
                    PublishOutcome::Rejected(remote) => {
                        stopped.insert(block);
                        Drained::Diverged {
                            block,
                            local: self.local_head(block).unwrap_or(pending.commit),
                            remote,
                        }
                    }
                },
                // Final as it was kept, all it made in rows of their own: nothing is lost with a
                // damaged one.
                Op::Create(_) | Op::Unread(_)
                    if op.creates() && op.misread() != Some(Misread::Newer) =>
                {
                    self.refs.remove(&[sequence])?;
                    Drained::Created { block }
                }
                Op::Move(moving) => {
                    self.refs.remove(&[sequence])?;
                    self.refs.carry_tree(block, moving.from, moving.parent)?;
                    Drained::Moved {
                        block,
                        from: moving.from,
                    }
                }
                Op::Define(_) => {
                    self.refs.remove(&[sequence])?;
                    Drained::Defined { block }
                }
                Op::Hold(holding) => {
                    // First: nothing else says that it is held.
                    if holding.lasting {
                        self.refs.hold_for_good(block, &holding.objects)?;
                    }
                    self.grow_locally(block, &holding.objects)?;
                    self.refs.remove(&[sequence])?;
                    Drained::Held { block }
                }
                Op::Append(appending) => self.append_locally(sequence, appending)?,
                // A local account holds every key it seals with, so seals at once: none waits.
                Op::Unsealed(_) => continue,
                Op::Create(_) | Op::Unread(_) => {
                    stopped.insert(block);
                    if let Some(why) = self.refs.holds_unread(block) {
                        outcomes.push(Drained::Unread { block, why });
                    }
                    continue;
                }
            };
            if !matches!(outcome, Drained::Diverged { .. }) {
                self.settled_here.lock().unwrap().insert(block);
            }
            outcomes.push(outcome);
        }
        Ok(outcomes)
    }

    /// A local account's `block` holds `objects` too: its size counts the bytes of those it did
    /// not hold yet, as a server counts the distinct objects a block holds (`Refs::grow`).
    pub(super) fn grow_locally(&self, block: Uuid, objects: &[Hash]) -> Result<(), ClientError> {
        let unheld = self.refs.unheld_objects(block, objects);
        let store = self.commits.vault().store();
        let mut bytes = 0u64;
        for object in &unheld {
            bytes += store.len(*object)?.unwrap_or_default() as u64;
        }
        self.refs.grow(block, &unheld, bytes)?;
        Ok(())
    }

    /// What a server answers a publish, for a local account: taken when it goes on the block's
    /// head, a commit already reached by it settled, and otherwise refused with that head.
    pub(super) fn publish_locally(&self, pending: &Pending) -> Result<PublishOutcome, ClientError> {
        let head = self.known_remote_head(pending.block);
        if pending.expected == head {
            return Ok(PublishOutcome::Published(pending.commit));
        }
        match head {
            Some(head) if self.commits.is_ancestor(pending.commit, head)? == Descent::Yes => {
                Ok(PublishOutcome::Published(head))
            }
            head => Ok(PublishOutcome::Rejected(head)),
        }
    }

    /// What this account may do with a block of `content_type` it makes in `parent`, of which it
    /// has `parent_access`.
    fn made_access(
        &self,
        content_type: Uuid,
        parent: BlockParent,
        parent_access: Access,
    ) -> Access {
        match parent {
            BlockParent::Block(above) if self.refs.summary(above).is_some() => {
                let mut below_settings = false;
                let mut current = self.refs.summary(above);
                for _ in 0..256 {
                    let Some(held) = current else {
                        break;
                    };
                    let Some(up) = held.parent else {
                        break;
                    };
                    if be_block_graph::holds_settings(held.content_type, up) {
                        below_settings = true;
                        break;
                    }
                    current = up.block().and_then(|up| self.refs.summary(up));
                }
                be_block_graph::created_access(content_type, parent, parent_access, below_settings)
            }
            BlockParent::Block(_) | BlockParent::Root | BlockParent::Detached => Access::Manage,
        }
    }

    /// What this account may do with `block`, none where no summary this device keeps says it: of
    /// one set aside before the server had it, as this account lost access to where it was made, no
    /// summary of the server's tells, so it is what making it there again gives.
    fn access_again(&self, block: Uuid) -> Option<Access> {
        let summary = self.refs.summary(block)?;
        if !self.refs.creation_set_aside(summary.id)
            || self.refs.refused_creation(summary.id).is_some()
        {
            return Some(summary.access);
        }
        let Some(parent) = summary.parent else {
            return Some(summary.access);
        };
        let above = match parent {
            BlockParent::Block(above) => self.access_again(above)?,
            // A guest makes nothing at the top.
            BlockParent::Root | BlockParent::Detached => match self.role() {
                be_block_protocol::OrganizationRole::Guest => Access::None,
                _ => Access::Manage,
            },
        };
        Some(match above.can_edit() {
            true => self.made_access(summary.content_type, parent, above),
            false => Access::None,
        })
    }

    /// `Refs::restore_unsent`, the block's summary no longer saying that access to it was lost:
    /// read as the server's, it would set the block aside again (`Peer::note`).
    fn restore_set_aside(&self, block: Uuid) -> Result<bool, ClientError> {
        if let Some(summary) = self.refs.summary(block)
            && let Some(access) = self.access_again(block)
            && access != summary.access
        {
            self.refs.note(&[BlockSummary { access, ..summary }])?;
        }
        Ok(self.refs.restore_unsent(block)?)
    }

    pub(super) fn record_creation(
        &self,
        batch: &mut Batch<'_>,
        creation: &Creation,
    ) -> BlockSummary {
        let scope = match creation.parent {
            BlockParent::Block(_) if creation.owner_only => Some(creation.block),
            BlockParent::Block(parent) => {
                self.refs.summary(parent).and_then(|summary| summary.scope)
            }
            BlockParent::Root | BlockParent::Detached => Some(creation.block),
        };
        let parent_access = creation
            .parent
            .block()
            .and_then(|parent| self.refs.summary(parent))
            .map_or(Access::None, |parent| parent.access);
        let summary = BlockSummary {
            id: creation.block,
            content_type: creation.content_type,
            access: self.made_access(creation.content_type, creation.parent, parent_access),
            author: Some(self.account),
            parent: Some(creation.parent),
            head: None,
            metadata: creation.metadata.clone(),
            version: None,
            key: Some(creation.key),
            scope,
            changed: 0,
            // Its tree is its parent's, as far as this device knows.
            entry: match creation.parent {
                BlockParent::Block(parent) => {
                    self.refs.summary(parent).and_then(|parent| parent.entry)
                }
                BlockParent::Root | BlockParent::Detached => Some(creation.block),
            },
            held: true,
            unplaced: self.unplaced_over_head_of(creation.parent),
            opens_inside: false,
            sets_access: false,
            size: 0,
            tree_size: 0,
            owner_only: creation.owner_only,
        };
        batch.add_keys(&creation.keys);
        self.recorded(&creation.keys);
        batch.add_to_listing(Listing::Children(creation.parent), &summary);
        self.make_current(creation.block, creation.key);
        summary
    }

    pub(super) async fn read_contents_cached(
        &self,
        blocks: &[(Uuid, Option<CommitId>)],
        reason: String,
    ) -> Result<Vec<super::BlockRead>, ClientError> {
        let mut read = Vec::with_capacity(blocks.len());
        for (block, _) in blocks {
            let mut summary = self
                .refs
                .summary(*block)
                .ok_or_else(|| ClientError::Disconnected(reason.clone()))?;
            summary.head = self.held_head(*block).or(summary.head);
            let content = match summary.head {
                Some(head) => Some(self.read_at(*block, head).await?),
                None => None,
            };
            let journal = self.local_journal(*block);
            read.push(super::BlockRead {
                summary,
                stored: content,
                journal,
            });
        }
        Ok(read)
    }

    pub(super) async fn read_at(
        &self,
        block: Uuid,
        head: CommitId,
    ) -> Result<be_lib_parts::Stored, ClientError> {
        let commit = self.load_head(block, head).await?;
        self.load_manifest(&commit.manifest).await
    }

    /// Publishes the outbox in order (projects/be3/guides/blocks/client.md, "Saving and the outbox").
    /// Announcements the drain makes held wait for its end, so a burst goes as one: its caller
    /// sends them (`send_announcements`). Its requests are out of step, not awaited
    /// (`crate::out_of_step`).
    pub async fn drain(&self, skip: impl Fn(Uuid) -> bool) -> Result<Vec<Drained>, ClientError> {
        let _draining = Draining::start(self);
        // Sending what waits is keeping in step, not work a driver's `settle` waits for.
        crate::out_of_step(self.drain_outbox(skip)).await
    }

    /// Whether `error` ends a drain, as nothing else would reach the server either. An access log
    /// that did not arrive while the connection stands (`Peer::bounded_read`, the one thing that
    /// times out on one) holds back only what it judges.
    fn out_of_reach(&self, error: &ClientError) -> bool {
        match error {
            ClientError::TimedOut(_) => !self.is_attached(),
            error => error.is_unreachable(),
        }
    }

    async fn drain_outbox(&self, skip: impl Fn(Uuid) -> bool) -> Result<Vec<Drained>, ClientError> {
        if self.local {
            return self.settle_locally();
        }
        self.measure_server_again().await?;
        let mut outcomes: Vec<Drained> = Vec::new();
        let mut stopped = HashSet::new();
        let mut logs = HashSet::new();
        let mut merged: HashMap<Uuid, HashSet<CommitId>> = HashMap::new();
        for sequence in self.refs.outbox_sequences() {
            // As it stands now: a commit sealed again (`reseal`) keeps its place.
            let Some(op) = self.refs.op(sequence) else {
                continue;
            };
            let block = op.block();
            // A log's entries wait only behind the block's creation, not behind its content:
            // a diverged or refused publish holds back none of them.
            if let Op::Append(_) | Op::Unsealed(_) = op {
                // All of a block's that wait go at once.
                if skip(block) || logs.contains(&block) {
                    continue;
                }
                if let Some(why) = self.refs.unread(block) {
                    if stopped.insert(block) {
                        outcomes.push(Drained::Unread { block, why });
                    }
                    continue;
                }
                if self.refs.creating(block) || self.refs.holds_log_back(block) {
                    continue;
                }
                logs.insert(block);
                match self.send_appends(block).await {
                    Ok(drained) => outcomes.extend(drained),
                    Err(error) if self.out_of_reach(&error) && outcomes.is_empty() => {
                        return Err(error);
                    }
                    Err(error) if self.out_of_reach(&error) => break,
                    Err(error) => outcomes.push(Drained::Failed {
                        block,
                        why: crate::Failure::from(error),
                    }),
                }
                continue;
            }
            if skip(block) || stopped.contains(&block) {
                continue;
            }
            // It says nothing this build could send, and what came after goes on it. Nor is a block
            // made before what waits of it reads: that may move it from where others would see it.
            let unread = match &op {
                Op::Create(_) | Op::Unread(_) => self.refs.holds_unread(block),
                _ => self.refs.unread(block),
            };
            if let Some(why) = unread {
                let outcome = match self.drain_unread(sequence, &op, why).await {
                    Ok(outcome) => outcome,
                    Err(error) if self.out_of_reach(&error) && outcomes.is_empty() => {
                        return Err(error);
                    }
                    Err(error) if self.out_of_reach(&error) => break,
                    Err(error) => Drained::Failed {
                        block,
                        why: crate::Failure::from(error),
                    },
                };
                if !matches!(outcome, Drained::Created { .. }) {
                    stopped.insert(block);
                }
                outcomes.push(outcome);
                continue;
            }
            // Made in or moved to a block whose creation did not go yet: it waits for that.
            let goes_to = match &op {
                Op::Create(creation) => self.goes_to(creation).block(),
                Op::Move(moving) => moving.parent.block(),
                _ => None,
            };
            if goes_to.is_some_and(|parent| self.refs.creating(parent)) {
                stopped.insert(block);
                continue;
            }
            // What was made since of a block set aside before the server had it joins it among the
            // unsent: the server would refuse it too, as a block it does not know.
            if self.refs.creation_set_aside(block) {
                self.move_to_unsent(block, None)?;
                continue;
            }
            // Made on an edit the server refused, before its maker heard so.
            if let Op::Publish(pending) = &op
                && let Some(why) = self.refs.goes_on_refused(pending)
            {
                outcomes.push(self.drop_refused(sequence, pending, why).await?);
                continue;
            }
            // Sent by itself it would only diverge from what the merge goes on, and hold the merge
            // back, whatever the server says of that.
            if let Op::Publish(pending) = &op {
                let merged = merged.entry(block).or_default();
                if !merged.contains(&pending.commit) {
                    *merged = self.refs.merged_by_waiting(block);
                }
                if merged.contains(&pending.commit) {
                    continue;
                }
            }
            let sent = match op {
                Op::Create(creation) => self.send_creation(sequence, creation).await,
                // Sealed again under a new epoch: sent once more as it now stands, and set
                // aside if that is refused as outdated too.
                Op::Publish(pending) => match self.drain_publish(sequence, pending, true).await {
                    Ok(resealed @ Drained::Resealed { .. }) => {
                        outcomes.push(resealed);
                        let Some(Op::Publish(pending)) = self.refs.op(sequence) else {
                            continue;
                        };
                        self.drain_publish(sequence, pending, false).await
                    }
                    sent => sent,
                },
                Op::Move(moving) => self.drain_move(sequence, moving).await,
                Op::Define(defining) => self.drain_define(sequence, defining).await,
                Op::Hold(holding) => self.drain_hold(sequence, holding).await,
                Op::Append(_) | Op::Unsealed(_) | Op::Unread(_) => {
                    unreachable!("sent, or passed over, above")
                }
            };
            let outcome = match sent {
                Ok(outcome) => outcome,
                Err(error) if self.out_of_reach(&error) && outcomes.is_empty() => {
                    return Err(error);
                }
                Err(error) if self.out_of_reach(&error) => break,
                Err(ClientError::Refused(code, _)) => {
                    stopped.insert(block);
                    Drained::Refused {
                        block,
                        code,
                        restored: None,
                    }
                }
                Err(error) => {
                    stopped.insert(block);
                    Drained::Failed {
                        block,
                        why: crate::Failure::from(error),
                    }
                }
            };
            match outcome {
                Drained::Published { .. } => {
                    self.withheld_drains.lock().unwrap().remove(&block);
                    outcomes.retain(|held| {
                        !matches!(held, Drained::Published { block: other, .. } if *other == block)
                    });
                }
                Drained::Diverged { .. } => {
                    stopped.insert(block);
                }
                // What came after goes on it.
                Drained::Unsent { .. } | Drained::Unread { .. } => {
                    stopped.insert(block);
                }
                Drained::Created { .. }
                | Drained::Moved { .. }
                | Drained::Defined { .. }
                | Drained::Held { .. }
                | Drained::Appended { .. }
                | Drained::NotAppended { .. }
                | Drained::Refused { .. }
                | Drained::SetAside { .. }
                | Drained::Resealed { .. }
                | Drained::TakenBack { .. }
                | Drained::Failed { .. } => {}
            }
            outcomes.push(outcome);
        }
        Ok(outcomes)
    }

    /// The journal seal a merge of `commit`, waiting in `block`'s outbox, carries in place of
    /// the waiting publishes it goes over (`Write::trims_journal_to`): that of the newest of
    /// them that carries one, down the commits each goes on from `commit`. Seals made offline
    /// above a seal of the server's order carry none, and the merge holds the seal below them.
    pub fn waiting_journal_seal(
        &self,
        block: Uuid,
        commit: CommitId,
    ) -> Option<be_block_protocol::JournalSeal> {
        let waiting: HashMap<CommitId, _> = self.refs.pending_for(block, |ops| {
            ops.filter_map(|(_, op)| match op {
                Op::Publish(pending) => Some((
                    pending.commit,
                    (pending.journals.seal.clone(), pending.expected),
                )),
                _ => None,
            })
            .collect()
        });
        let mut at = Some(commit);
        // Each waiting publish is visited at most once, whatever the outbox holds.
        for _ in 0..waiting.len() {
            let (journal, expected) = waiting.get(&at?)?;
            if journal.is_some() {
                return journal.clone();
            }
            at = *expected;
        }
        None
    }

    pub async fn reconcile(
        &self,
        block: Uuid,
        remote: Option<CommitId>,
    ) -> Result<Reconciled, ClientError> {
        let mut remote = remote;
        for _ in 0..4 {
            if let Some(theirs) = remote {
                self.fetch_history(theirs).await?;
                self.settle(block, theirs)?;
            }
            let waiting: Vec<Pending> = self
                .waiting_publishes(block)
                .into_iter()
                .map(|(_, pending)| pending)
                .collect();
            let Some(newest) = waiting.last() else {
                return Ok(Reconciled::Done);
            };
            let ours = match self.local_head(block) {
                Some(local) if waiting.iter().any(|pending| pending.commit == local) => local,
                _ => newest.commit,
            };
            if let Some(theirs) = remote
                && self.commits.is_ancestor(theirs, ours)? != Descent::Yes
            {
                // A common ancestor named by both sides' parents may not load: the server
                // prunes the head a publish replaces, with the parts no other commit holds, and
                // this device may have built on it as a head it heard of and could not fetch (a
                // holder's seal, followed while offline). Nor can one be walked to past what the
                // server thinned away of the new head's history: then too the merge is based on
                // the head the waiting commits left, as a merge base walk falls back; but a seal
                // that does not load is made again from what it sealed. One that entries are
                // replayed on is no base by itself: whoever replays them loads it, and merges
                // nothing where it does not load.
                let left = self.left_head(block, ours);
                let mut meets = self.commits.common_ancestor(ours, theirs, left)?;
                if let MergeBase::Base(base) = meets
                    && !self.try_hold(base).await?
                {
                    meets = (self.commits.resealed(base)?).unwrap_or(MergeBase::Unreached);
                    if let MergeBase::Replayed { on: Some(on), .. } = meets
                        && !self.try_hold(on).await?
                    {
                        meets = MergeBase::Unreached;
                    }
                }
                let (base, shared) = match meets {
                    MergeBase::Base(base) => (Some(base), None),
                    MergeBase::Replayed { on, shared } => (on, Some(shared)),
                    _ => (self.left_from(&waiting).await?, None),
                };
                return Ok(Reconciled::Merge {
                    base,
                    shared,
                    ours,
                    theirs,
                });
            }
            let Some(pending) = waiting.iter().find(|pending| pending.expected == remote) else {
                return Ok(match remote {
                    Some(theirs) => Reconciled::Merge {
                        base: Some(theirs),
                        shared: None,
                        ours,
                        theirs,
                    },
                    None => Reconciled::Done,
                });
            };
            match self.send_waiting(pending).await? {
                PublishOutcome::Published(head) => {
                    self.settle(block, head)?;
                    remote = Some(head);
                }
                PublishOutcome::Rejected(head) => remote = head,
            }
        }
        Err(ClientError::Contended)
    }

    /// The remote head the waiting commits were built on, which this device holds: the base of
    /// their merge when the server pruned the history between it and the new head, so no common
    /// ancestor can be walked to or the one walked to does not load. With none that loads, the
    /// merge has no base.
    async fn left_from(&self, waiting: &[Pending]) -> Result<Option<CommitId>, ClientError> {
        for pending in waiting.iter().rev() {
            let Some(expected) = pending.expected else {
                continue;
            };
            if waiting.iter().any(|other| other.commit == expected) {
                continue;
            }
            if self.try_hold(expected).await? {
                return Ok(Some(expected));
            }
        }
        Ok(None)
    }

    /// The scope keys that wrap those made with `creation`.
    fn wrapping_keys(&self, creation: &Creation) -> Vec<Uuid> {
        let wraps = creation.keys.wrapped.iter();
        wraps
            .filter_map(|wrap| match wrap.wrapped_by {
                be_block_protocol::WrappedBy::Key(key) => Some(key),
                _ => None,
            })
            // The escrow key is the organization's, under no block.
            .filter(|key| {
                let row = self.keys.row(*key);
                row.is_some_and(|row| row.kind == KeyKind::Scope)
            })
            .collect()
    }

    /// Where the block of `creation`, waiting in the outbox, is to be made: where it was moved
    /// since, so it does not depend on the block it was made in, which may never be there.
    fn goes_to(&self, creation: &Creation) -> BlockParent {
        self.refs
            .waiting_move(creation.block)
            .map_or(creation.parent, |moving| moving.parent)
    }

    /// The creation waiting at `sequence` as it may go up now: none where the signed parent records
    /// do not place where it goes in the scope the server says (`Peer::signed_below`), or a root on
    /// the way was never pinned here, which stays so.
    ///
    /// What it was made with is compared with what its place has now: the parent (`goes_to`), the
    /// root of it, the scope its keys are wrapped under, and the epoch, which the logs may outdate
    /// or a scope not sent yet have left (`KeyBook::unmade`). Where any differs, whatever moved or
    /// changed above it, it is made again, its name sealed again as a commit is (`reseal`), and the
    /// outbox keeps it so before it is sent, whose answer may be lost.
    async fn creation_now(
        &self,
        sequence: u64,
        creation: Creation,
    ) -> Result<Option<Creation>, ClientError> {
        let block = creation.block;
        let parent = self.goes_to(&creation);
        let placement = self.placement(parent).await?;
        let scope = match parent {
            BlockParent::Block(parent) if !creation.owner_only => {
                scope_of(&self.summary(parent).await?)?
            }
            _ => block,
        };
        let wraps = self.wrapping_keys(&creation);
        let as_made = crate::peer::placement_in(&creation.placement) == Some(placement)
            && !wraps.is_empty()
            && wraps
                .iter()
                .all(|key| self.keys.block_of(*key) == Some(scope) && !self.keys.unmade(*key))
            && !self.key_outdated_in(creation.key, scope).await?;
        if let BlockParent::Block(parent) = parent
            && scope != block
            && (creation.unchecked || !as_made)
        {
            match self.signed_below(parent, scope).await {
                Ok(()) => {}
                Err(ClientError::Forged(_) | ClientError::Locked(_)) => return Ok(None),
                Err(error) => return Err(error),
            }
        }
        if as_made {
            return Ok(Some(creation));
        }
        let kept = (&self.keys, &creation.kept()[..]);
        let (key, keys, unchecked) = self
            .new_keys(block, parent, creation.owner_only, kept)
            .await?;
        let vault = self.commits.vault();
        let root = crate::peer::made_root(&creation).ok_or(ClientError::Forged(block))?;
        let again = Creation {
            parent,
            placement: self.placed(block, root, placement),
            metadata: vault.seal(key, &vault.open(&creation.metadata)?)?,
            key,
            keys,
            unchecked,
            ..creation
        };
        self.refs.add_keys(&again.keys)?;
        self.refs.replace_op(sequence, Op::Create(again.clone()))?;
        self.recorded(&again.keys);
        if let Some(summary) = self.refs.summary(again.block) {
            self.refs.note(&[BlockSummary {
                key: Some(key),
                ..summary
            }])?;
        }
        Ok(Some(again))
    }

    /// Why what waits of `block` can not be sealed, as `error` says, to set it aside with: none
    /// where this account may no longer write to `judged`. Failing, it may be sealed at a later
    /// drain.
    async fn unsealable(
        &self,
        block: Uuid,
        judged: Option<Uuid>,
        error: ClientError,
    ) -> Result<Option<crate::refs::Aside>, ClientError> {
        if error.is_for_now() || matches!(error, ClientError::Contended) {
            return Err(error);
        }
        if let Some(judged) = judged {
            match self.server_summary(judged).await {
                Ok(summary) if summary.access.can_edit() => {}
                Ok(_) => return Ok(None),
                Err(ClientError::Refused(code, _)) if lost_access(code) => return Ok(None),
                Err(error) => return Err(error),
            }
        }
        match error {
            ClientError::Withheld(_) if self.withheld_again(block) => {
                Ok(Some(crate::refs::Aside::Withheld))
            }
            ClientError::Withheld(_) => Err(error),
            _ => Ok(Some(crate::refs::Aside::KeyOutdated)),
        }
    }

    /// Lets go of the keys made here for `block` that are not among `served`, those the server
    /// has of it (`creation_now` makes them more than once): they open what was sealed under
    /// them, which is sealed again before it is sent, and seal nothing.
    fn made_as(&self, block: Uuid, served: &HashSet<Uuid>) -> Result<(), ClientError> {
        let unmade: Vec<Uuid> = [KeyKind::Data, KeyKind::Scope]
            .into_iter()
            .flat_map(|kind| self.keys.keys_of(block, kind))
            .map(|row| row.id)
            .filter(|key| !served.contains(key) && !self.keys.unmade(*key))
            .collect();
        if unmade.is_empty() {
            return Ok(());
        }
        self.keys.set_unmade(unmade.iter().copied());
        // The block is sealed under the one its summary names.
        let mut current = self.current.lock().unwrap();
        if current.get(&block).is_some_and(|key| unmade.contains(key)) {
            current.remove(&block);
        }
        drop(current);
        Ok(self.refs.unmade_keys(block, &unmade)?)
    }

    /// What becomes of `op`, which waits with something of its block that does not read, as `why`
    /// says: it stays. But the server may have taken a creation and its answer been lost, so it is
    /// asked for the block once before that, and so the block, may be discarded (`Refs::absent`).
    async fn drain_unread(
        &self,
        sequence: u64,
        op: &Op,
        why: Misread,
    ) -> Result<Drained, ClientError> {
        let block = op.block();
        if op.creates() && why == Misread::Damaged && !self.refs.absent(block) {
            if self.served_from(block, self.keys.root(block)).await? {
                return self.created_unheard(sequence, block).await;
            }
            self.refs.found_absent(block);
        }
        Ok(Drained::Unread { block, why })
    }

    /// The server took the creation of `block` that waits at `sequence`, its answer lost.
    async fn created_unheard(&self, sequence: u64, block: Uuid) -> Result<Drained, ClientError> {
        // As it went the first time, or as rotated since.
        let served = self.read_keys(Some(vec![block])).await?.served;
        self.made_as(block, &served)?;
        let summary = self.asked_summary(block).await?;
        self.note(std::slice::from_ref(&summary));
        self.taken(block, summary.parent);
        self.refs.remove(&[sequence])?;
        self.keys.made_taken(block);
        Ok(Drained::Created { block })
    }

    async fn send_creation(
        &self,
        sequence: u64,
        creation: Creation,
    ) -> Result<Drained, ClientError> {
        let block = creation.block;
        let parent = self.goes_to(&creation).block();
        // Made in a block set aside before the server had it: it cannot be made either, and
        // waits set aside with it, restored with it (`restore_unsent`).
        if let Some(parent) = parent
            && self.refs.creation_set_aside(parent)
        {
            let why = self.refs.refused_creation(parent);
            self.move_to_unsent(block, why)?;
            return Ok(match why {
                Some(why) => Drained::SetAside { block, why },
                None => Drained::Unsent { block },
            });
        }
        let creation = match self.creation_now(sequence, creation).await {
            Ok(Some(creation)) => creation,
            // Made offline under the scope a kept summary named: its keys go up only wrapped
            // under the key of a block the signed parent records place it under.
            Ok(None) => {
                let why = crate::refs::Aside::Misplaced;
                self.move_to_unsent(block, Some(why))?;
                return Ok(Drained::SetAside { block, why });
            }
            // No current epoch may be made: this account may not write there now, or a log its
            // keys are judged by stays short of a lowering (`drain_publish`).
            Err(error) => {
                let why = self.unsealable(block, parent, error).await?;
                self.move_to_unsent(block, why)?;
                return Ok(match why {
                    Some(why) => Drained::SetAside { block, why },
                    None => Drained::Unsent { block },
                });
            }
        };
        let response = crate::ask(be_block_protocol::write_all::<
            be_block_protocol::BlockSummary,
            _,
        >(
            &self.connection(),
            Some(self.organization),
            creation.ops(),
        ))
        .await;
        match response {
            Ok(summary) => {
                self.made_as(
                    block,
                    &creation.keys.keys.iter().map(|row| row.id).collect(),
                )?;
                // Taken before its row goes, so a listing laid over between the two never
                // misses it (`Peer::with_outbox`).
                self.taken(block, summary.parent);
                self.refs.remove(&[sequence])?;
                self.keys.made_taken(block);
                self.note(std::slice::from_ref(&summary));
                self.escrow_created(&creation.keys).await;
                Ok(Drained::Created { block })
            }
            // Made by this device already, its answer lost; or by someone else, as one this
            // device made under its id offline with no summary of it: what was made here of
            // it is not the block, and is set aside but for its creation, its root and log let go.
            Err(ClientError::Refused(ErrorCode::BlockAlreadyExists, _)) => {
                if self.made_here(&creation).await? {
                    return self.created_unheard(sequence, block).await;
                }
                let why = crate::refs::Aside::Refused(ErrorCode::BlockAlreadyExists);
                let carried = !creation.kept().is_empty();
                self.forget_made(&creation)?;
                if let Ok(read) = self.read_keys(Some(vec![block])).await {
                    self.made_as(block, &read.served)?;
                }
                let aside = self.move_to_unsent(block, Some(why))?;
                // The block as the server has it, in place of what this device made of it. Its
                // answer is not needed here: failing, the block's next listing or summary reads
                // it, and the creation is set aside either way.
                let _ = self.server_summary(block).await;
                Ok(match aside || carried {
                    true => Drained::SetAside { block, why },
                    // Only opened, so nothing of this account's waits.
                    false => Drained::Created { block },
                })
            }
            Err(ClientError::Refused(code, _)) if lost_access(code) => {
                // What may be done with it is judged by where it was to be made (`access_again`).
                if let Some(parent) = parent {
                    let _ = self.server_summary(parent).await;
                }
                self.refused(sequence, block, code).await
            }
            // Its store failed, or it asks to be asked slower: the block waits to be sent again.
            Err(error) if error.is_for_now() => Err(error),
            // The server will not make the block as it is (over a quota, too large): what this
            // device made of it is set aside, to be restored or discarded, so nothing waits
            // behind a creation that never goes.
            Err(ClientError::Refused(code, _)) => {
                self.move_to_unsent(block, Some(crate::refs::Aside::Refused(code)))?;
                Ok(Drained::SetAside {
                    block,
                    why: crate::refs::Aside::Refused(code),
                })
            }
            Err(error) => Err(error),
        }
    }

    /// Whether the block the server has under `creation`'s id is one this account made: its
    /// log starts at the root made with it, which every device of the account makes the same
    /// (`Entry::root` signs the account and the block alone), so the first of two devices
    /// counts. A block this account may not read the log of is someone else's.
    pub(super) async fn made_here(&self, creation: &Creation) -> Result<bool, ClientError> {
        let Some(root) = crate::peer::made_root(creation) else {
            return Ok(false);
        };
        self.served_from(creation.block, Some(root)).await
    }

    /// Whether the server has `block` with a log that starts at `root` (`made_here`), or at any
    /// with none, where this device no longer knows which it made.
    async fn served_from(
        &self,
        block: Uuid,
        root: Option<be_block_keys::EntryHash>,
    ) -> Result<bool, ClientError> {
        match self.served_log(block).await {
            Ok(steps) => {
                Ok((steps.first())
                    .is_some_and(|first| root.is_none_or(|root| first.hash() == root)))
            }
            // Deliberately someone else's: this account may read the log of any block it made,
            // so one it may not read is not one it made.
            Err(ClientError::Refused(code, _)) if lost_access(code) => Ok(false),
            Err(error) => Err(error),
        }
    }

    async fn drain_move(&self, sequence: u64, moving: Moving) -> Result<Drained, ClientError> {
        let block = moving.block;
        match self.send_parent(block, moving.parent).await {
            Ok(()) => {
                self.taken(block, Some(moving.parent));
                self.refs.remove(&[sequence])?;
                let _ = self
                    .follow_prefixes(block, moving.from, moving.parent)
                    .await;
                Ok(Drained::Moved {
                    block,
                    from: moving.from,
                })
            }
            Err(ClientError::Refused(code, _)) if lost_access(code) => {
                self.refused(sequence, block, code).await
            }
            Err(error) if error.is_for_now() => Err(error),
            Err(ClientError::Refused(code, _)) => {
                self.refs.remove(&[sequence])?;
                self.unchanged(block).await;
                Ok(Drained::Refused {
                    block,
                    code,
                    restored: Some(Restored::Place {
                        refused: moving.parent,
                    }),
                })
            }
            Err(error) => Err(error),
        }
    }

    async fn drain_hold(&self, sequence: u64, holding: Holding) -> Result<Drained, ClientError> {
        let block = holding.block;
        let hold = match holding.lasting {
            true => be_block_protocol::Hold::Lasting,
            false => be_block_protocol::Hold::UntilCommitted,
        };
        match self.send_hold(block, &holding.objects, hold).await {
            Ok(()) => {
                self.refs.remove(&[sequence])?;
                Ok(Drained::Held { block })
            }
            Err(ClientError::Refused(code, _)) if lost_access(code) => {
                self.refused(sequence, block, code).await
            }
            // As a publish is: set aside only when sending it again cannot help, and otherwise
            // kept to try again (a quota, a missing key), since a hold dropped could let what a
            // commit still to publish uses be collected first.
            Err(ClientError::Refused(code, _)) if self.never_taken(code) => {
                self.set_edit_aside(sequence, block, crate::refs::Aside::Refused(code))
                    .await
            }
            Err(error) => Err(error),
        }
    }

    async fn drain_define(
        &self,
        sequence: u64,
        defining: Defining,
    ) -> Result<Drained, ClientError> {
        let block = defining.block;
        // Sealed under an epoch the logs outdate since, it is sealed again, as a commit is
        // (`reseal`): someone who lost access may hold that one.
        let sealed_under = be_block_store::sealed_key(&defining.metadata)?;
        let sealed = async {
            if !self.key_outdated(block, sealed_under).await? {
                return Ok(defining.metadata.clone());
            }
            let vault = self.commits.vault();
            let key = self.sealing_key(block).await?;
            Ok(vault.seal(key, &vault.open(&defining.metadata)?)?)
        };
        let metadata = match sealed.await {
            Ok(metadata) => metadata,
            Err(error) => {
                return match self.unsealable(block, Some(block), error).await? {
                    Some(why) => self.set_edit_aside(sequence, block, why).await,
                    None => {
                        self.move_to_unsent(block, None)?;
                        Ok(Drained::Unsent { block })
                    }
                };
            }
        };
        let response = crate::ask(be_block_protocol::write::<be_block_protocol::Described, _>(
            &self.connection(),
            Some(self.organization),
            be_block_protocol::Op::Publish {
                block: block,
                expected: None,
                commit: None,
                references: be_block_protocol::ReferenceChange::between(&[], &defining.references),
                metadata,
                journal: None,
            },
        ))
        .await;
        // Said before it leaves the outbox: a stop in between sends it again.
        let taken = || match defining.from {
            Some(from) => self.refs.defined_from(from, block),
            None => Ok(()),
        };
        match response {
            Ok(be_block_protocol::Described::Block(summary)) => {
                taken()?;
                self.refs.remove(&[sequence])?;
                self.note(std::slice::from_ref(&summary));
                Ok(Drained::Defined { block })
            }
            // It has content now: what it defined goes in a commit.
            Ok(be_block_protocol::Described::Rejected(_)) => {
                self.refs.remove(&[sequence])?;
                let plain = self
                    .commits
                    .vault()
                    .open(&defining.metadata)
                    .map_err(super::locked)?;
                let defined = be_block_content::BlockMetadata::decode(&plain)?.defined;
                self.define(block, |metadata| metadata.defined = defined.clone())
                    .await?;
                // One kept to be sent later may be let go of before it is.
                let waits = self.refs.pending_for(block, |ops| {
                    ops.map(|(_, op)| op)
                        .any(|op| matches!(op, Op::Publish(_) | Op::Define(_)))
                });
                if !waits {
                    taken()?;
                }
                Ok(Drained::Defined { block })
            }
            Err(ClientError::Refused(code, _)) if lost_access(code) => {
                self.refused(sequence, block, code).await
            }
            Err(error) if error.is_for_now() => Err(error),
            Err(ClientError::Refused(code, _)) => {
                self.refs.remove(&[sequence])?;
                self.unchanged(block).await;
                Ok(Drained::Refused {
                    block,
                    code,
                    restored: Some(Restored::Definition),
                })
            }
            Err(error) => Err(error),
        }
    }

    /// Sends a publish that waited in the outbox (`send_sealed`). One that seals a journal the
    /// server's will not start from, though its head is the server's (the order numbered a
    /// replacement meanwhile, say), goes without the seal too: no replica is there to make it
    /// again on what the order holds since.
    async fn send_waiting(&self, pending: &Pending) -> Result<PublishOutcome, ClientError> {
        match self.send_sealed(pending).await {
            Ok(PublishOutcome::Rejected(head)) if head == pending.expected => self
                .send_unsealing(pending)
                .await
                .unwrap_or(Ok(PublishOutcome::Rejected(head))),
            sent => sent,
        }
    }

    /// Sends a publish. Refused for good, it may be the journal seal it carries that the server
    /// never takes (a base naming a part's object the block does not hold, or a state too
    /// large): the commit then goes without the seal, or the edits it holds, and every later
    /// one's, would be sealed and refused again while the journal fills. Whoever opens the block
    /// next counts what it holds of the journal by its mark, and the journal is trimmed by the next
    /// seal whose base the server takes.
    pub(super) async fn send_sealed(
        &self,
        pending: &Pending,
    ) -> Result<PublishOutcome, ClientError> {
        match self.send_pending(pending).await {
            Err(ClientError::Refused(code, why)) if self.never_taken(code) => {
                let unsealing = self.send_unsealing(pending).await;
                if let Some(Ok(PublishOutcome::Published(_))) = unsealing {
                    tracing::warn!(
                        "the journal of {} was not trimmed, as the server does not take its new base: {why}",
                        pending.block
                    );
                }
                unsealing.unwrap_or(Err(ClientError::Refused(code, why)))
            }
            sent => sent,
        }
    }

    /// Sends `pending` without the journal seal it carries, or nothing if it carries none.
    async fn send_unsealing(
        &self,
        pending: &Pending,
    ) -> Option<Result<PublishOutcome, ClientError>> {
        pending.journals.seal.as_ref()?;
        let mut unsealing = pending.clone();
        unsealing.journals.seal = None;
        Some(self.send_pending(&unsealing).await)
    }

    /// Sends a commit waiting in the outbox. With `reseal`, one sealed offline under a key the
    /// logs now show outdated is sealed again under a new epoch (`Drained::Resealed`), to be
    /// sent as it then stands; otherwise, or when it cannot be, it is set aside.
    async fn drain_publish(
        &self,
        sequence: u64,
        pending: Pending,
        reseal: bool,
    ) -> Result<Drained, ClientError> {
        let block = pending.block;
        match self.send_waiting(&pending).await {
            Ok(PublishOutcome::Published(head)) => {
                self.settle(block, head)?;
                Ok(Drained::Published { block, head })
            }
            Ok(PublishOutcome::Rejected(Some(head)))
                if self.contains(head, pending.commit).await? =>
            {
                self.settle(block, head)?;
                Ok(Drained::Published { block, head })
            }
            // Another device wrote over the damaged head first: a merge would need that head, and
            // what it wrote may open, so the blank gives way to it.
            Ok(PublishOutcome::Rejected(_)) if pending.whole => {
                let why = crate::refs::Aside::Uncombined;
                self.drop_refused(sequence, &pending, why).await
            }
            Ok(PublishOutcome::Rejected(head)) => Ok(Drained::Diverged {
                block,
                local: self.local_head(block).unwrap_or(pending.commit),
                remote: head,
            }),
            Err(ClientError::Refused(code, _)) if lost_access(code) => {
                self.refused(sequence, block, code).await
            }
            // Stamped by a clock running fast before this device measured the server's: stamped
            // again by the server's clock, with what waits on it, and sent once more as a reseal
            // is. Set aside, as below, if that is refused too.
            Err(ClientError::Refused(ErrorCode::CommitAhead, _))
                if reseal && self.restamp(block).await? =>
            {
                Ok(Drained::Resealed { block })
            }
            // The server will never take this commit as it is: what this device made of the
            // block is set aside with the reason, to be restored or discarded, rather than
            // sent again every round, or taken back.
            Err(ClientError::Refused(code, _)) if self.never_taken(code) => {
                let why = crate::refs::Aside::Refused(code);
                self.drop_refused(sequence, &pending, why).await
            }
            // Sealed offline under a key the log now shows outdated (`send_pending`): the edit
            // is this account's and only its key may be held by someone who lost access, so it
            // is sealed again under a new epoch this device vouches for. Set
            // aside, never sent, when this account may no longer write the block as the logs
            // show now, or no such epoch can be made; tried again at the next drain while a log
            // is short of a lowering this device appended, or unsure of one (`Peer::reseal`).
            // A block tried again that often while the log stays withheld or unreadable is set
            // aside too, never sent (`WITHHELD_DRAINS`), to be restored once the log is served
            // (`Aside::Withheld`).
            Err(ClientError::Outdated(_)) => {
                let resealed = match reseal {
                    true => self.reseal(block).await,
                    false => Ok(false),
                };
                // Where it is this account that lost access, that is why, not who holds the key.
                if let Ok(false) = resealed
                    && let Some(ended) = self.access_ended(block).await?
                {
                    self.withheld_drains.lock().unwrap().remove(&block);
                    return Ok(ended);
                }
                let why = match resealed {
                    Ok(true) => {
                        self.withheld_drains.lock().unwrap().remove(&block);
                        return Ok(Drained::Resealed { block });
                    }
                    Ok(false) => crate::refs::Aside::KeyOutdated,
                    Err(ClientError::Withheld(_)) if self.withheld_again(block) => {
                        crate::refs::Aside::Withheld
                    }
                    Err(error) => return Err(error),
                };
                self.withheld_drains.lock().unwrap().remove(&block);
                self.set_edit_aside(sequence, block, why).await
            }
            Err(error) => self.drain_unreadable(sequence, &pending, error).await,
        }
    }

    /// What becomes of `pending`, whose sending met `error` on this device: the error, unless what
    /// it holds does not read here. It is settled then if the server took it, the answer lost. One
    /// that is damaged may be discarded with what goes on it (`Refs::found_damaged`).
    async fn drain_unreadable(
        &self,
        sequence: u64,
        pending: &Pending,
        error: ClientError,
    ) -> Result<Drained, ClientError> {
        let block = pending.block;
        let Some(why) = self.unread_waiting(block, pending.commit).await? else {
            return Err(error);
        };
        match self.summary_now(block).await {
            Ok(_) => {}
            Err(ClientError::Refused(code, _)) if lost_access(code) => {
                return self.refused(sequence, block, code).await;
            }
            Err(error) => return Err(error),
        }
        if let Some(head) = self.known_remote_head(block)
            && self.contains(head, pending.commit).await?
        {
            self.settle(block, head)?;
            return Ok(Drained::Published { block, head });
        }
        if why == Misread::Damaged {
            self.refs.found_damaged(sequence);
        }
        Ok(Drained::Unread { block, why })
    }

    /// Why `commit`, which waits, or its content does not read, none if all of it does. A damaged
    /// object may read as missing (`FileStore`): it is one the server does not have either.
    async fn unread_waiting(
        &self,
        block: Uuid,
        commit: CommitId,
    ) -> Result<Option<Misread>, ClientError> {
        let error = match self.read_at(block, commit).await {
            Ok(_) => return Ok(None),
            Err(error) => error,
        };
        match error {
            ClientError::MissingObject(hash)
            | ClientError::Store(StoreError::MissingObject(hash)) => {
                match self.try_fetch(hash).await? {
                    true => Err(error),
                    false => Ok(Some(Misread::Damaged)),
                }
            }
            error => error.misread().map(Some).ok_or(error),
        }
    }

    /// Whether sending the same change again cannot get past the refusal `code`: the change itself
    /// is wrong (a malformed request, an object over the size limit, a time too far ahead), where
    /// a quota, a missing key or the store may come right by the next try. So may the time while
    /// this device's clock is what is wrong (`clock_ahead_of_server`): the edit waits, and is
    /// stamped again (`restamp`) once the clock is set right.
    pub fn never_taken(&self, code: ErrorCode) -> bool {
        match code {
            ErrorCode::InvalidRequest | ErrorCode::ObjectTooLarge => true,
            ErrorCode::CommitAhead => self.clock_ahead_of_server().is_none(),
            _ => false,
        }
    }

    /// Takes back a seal of the server's order the server refused, or that goes on one it did
    /// (`Drained::TakenBack`), as the server's journal holds its edits, and a blank with nothing
    /// on it (`Pending::whole`); anything else is set aside.
    async fn drop_refused(
        &self,
        sequence: u64,
        pending: &Pending,
        why: crate::refs::Aside,
    ) -> Result<Drained, ClientError> {
        let block = pending.block;
        match self.refs.withdraw_numbered(block, pending.commit, why)? {
            true => Ok(Drained::TakenBack { block, why }),
            false => self.set_edit_aside(sequence, block, why).await,
        }
    }

    /// Sets the commits of `block` that wait aside, since this device cannot tell which of their
    /// edits the server's head counts too (`Aside::Uncombined`). None is taken back, whatever the
    /// server's journal held of it: a build of other formats may have started that over. Whether
    /// any waited.
    pub async fn set_uncombined_aside(&self, block: Uuid) -> Result<bool, ClientError> {
        let mut any = false;
        for (sequence, _) in self.waiting_publishes(block) {
            if self.refs.holds(sequence) {
                self.set_edit_aside(sequence, block, crate::refs::Aside::Uncombined)
                    .await?;
                any = true;
            }
        }
        Ok(any)
    }

    /// Sets the edit at `sequence`, to a block the server has, aside with what goes on it: the
    /// block stays, shown as the server has it again (a name the edit gave it is taken back), and
    /// what else this device made of it is sent.
    async fn set_edit_aside(
        &self,
        sequence: u64,
        block: Uuid,
        why: crate::refs::Aside,
    ) -> Result<Drained, ClientError> {
        self.refs
            .set_edit_aside(block, sequence, now_milliseconds(), why)?;
        self.unchanged(block).await;
        Ok(Drained::SetAside { block, why })
    }

    /// Counts a drain that could not seal what waits: a `block`'s edit, outdated while a log
    /// stays withheld or unreadable, or a log's entry, by its id, for want of a key
    /// (`Peer::withheld_drains`). Whether it has been tried `WITHHELD_DRAINS` times, so it is set
    /// aside rather than tried again.
    pub(super) fn withheld_again(&self, block: Uuid) -> bool {
        if self.draining.load(Ordering::SeqCst) == 0 {
            return false;
        }
        let mut drains = self.withheld_drains.lock().unwrap();
        let tried = drains.entry(block).or_default();
        *tried += 1;
        *tried >= crate::peer::WITHHELD_DRAINS
    }

    pub(super) async fn contains(
        &self,
        head: CommitId,
        commit: CommitId,
    ) -> Result<bool, ClientError> {
        if head == commit {
            return Ok(true);
        }
        self.fetch_history(head).await?;
        Ok(self
            .ancestors_among(head, &HashSet::from([commit]))?
            .contains(&commit))
    }

    /// Sets what waits of `block` aside where the server says, asked now, that this account may not
    /// edit it: none where it may. A server out of reach is the error, and what waits goes on
    /// waiting: what this device last heard may be from before.
    async fn access_ended(&self, block: Uuid) -> Result<Option<Drained>, ClientError> {
        match self.summary_now(block).await {
            Ok(summary) if summary.access.can_edit() => Ok(None),
            Ok(_) => {
                self.move_to_unsent(block, None)?;
                Ok(Some(Drained::Unsent { block }))
            }
            Err(ClientError::Refused(code, _)) if lost_access(code) => {
                self.lose_access(block).map(Some)
            }
            Err(error) => Err(error),
        }
    }

    async fn refused(
        &self,
        sequence: u64,
        block: Uuid,
        code: ErrorCode,
    ) -> Result<Drained, ClientError> {
        if let Some(ended) = self.access_ended(block).await? {
            return Ok(ended);
        }
        match self.refs.op(sequence) {
            Some(Op::Create(_)) => {
                self.refs.remove(&[sequence])?;
                Ok(Drained::Created { block })
            }
            Some(Op::Hold(_) | Op::Append(_) | Op::Unsealed(_)) => {
                self.refs.remove(&[sequence])?;
                Ok(Drained::Refused {
                    block,
                    code,
                    restored: Some(Restored::Dropped),
                })
            }
            Some(op @ (Op::Move(_) | Op::Define(_))) => {
                let restored = match op {
                    Op::Move(moving) => Restored::Place {
                        refused: moving.parent,
                    },
                    _ => Restored::Definition,
                };
                self.refs.remove(&[sequence])?;
                self.unchanged(block).await;
                Ok(Drained::Refused {
                    block,
                    code,
                    restored: Some(restored),
                })
            }
            Some(Op::Publish(_) | Op::Unread(_)) | None => Err(ClientError::Refused(
                code,
                format!("block {block} refused a change this account may otherwise make"),
            )),
        }
    }

    /// After the server refused a move, a definition or an edit: this device shows the block as the
    /// server has it again, not with the change it refused (its name, its place in a listing).
    /// What still waits in the outbox of it (a move or definition behind the refused one) is
    /// laid over the server's summary (`server_summary`), so it is kept.
    async fn unchanged(&self, block: Uuid) {
        if let Ok(summary) = self.server_summary(block).await {
            let _ = self.refs.revise(summary);
        }
    }

    pub fn forget_offline(&self, keep: impl Fn(Uuid) -> bool) -> Result<usize, ClientError> {
        let mut forgotten = 0;
        for summary in self.refs.summaries() {
            if summary.content_type == be_block::WORKSPACE_TYPE
                && summary.parent == Some(BlockParent::Root)
                && !keep(summary.id)
            {
                let blocks = self.refs.below(summary.id);
                self.forget_held_histories(blocks.iter().copied());
                self.refs.unlist(&blocks)?;
                forgotten += self.refs.forget(&blocks)?;
            }
        }
        Ok(forgotten)
    }

    pub fn forget_cached(&self, block: Uuid) -> Result<usize, ClientError> {
        let mut blocks = self.refs.below(block);
        blocks.insert(block);
        self.forget_held_histories(blocks.iter().copied());
        self.refs.unlist(&blocks)?;
        Ok(self.refs.forget(&blocks)?)
    }

    /// Lets go of the held histories walked of `blocks` (`HeldHistory`), which this device no
    /// longer keeps: what they held is not listed of them again.
    pub(super) fn forget_held_histories(&self, blocks: impl IntoIterator<Item = Uuid>) {
        let mut histories = self
            .held_histories
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for block in blocks {
            histories.remove(&block);
        }
    }

    /// Sets what this device keeps of `block` aside.
    /// With `refused`, the server refused it with that code; otherwise this account lost access.
    pub fn move_to_unsent(
        &self,
        block: Uuid,
        refused: Option<crate::refs::Aside>,
    ) -> Result<bool, ClientError> {
        Ok(self
            .refs
            .move_to_unsent(block, now_milliseconds(), refused)?)
    }

    fn lose_access(&self, block: Uuid) -> Result<Drained, ClientError> {
        self.forget_held_histories([block]);
        self.refs.lose_access(block)?;
        self.move_to_unsent(block, None)?;
        Ok(Drained::Unsent { block })
    }

    pub fn unsent(&self) -> Vec<UnsentBlock> {
        let mut listed: Vec<UnsentBlock> = self
            .refs
            .unsent()
            .into_iter()
            .map(|(block, unsent)| UnsentBlock {
                head: unsent.head,
                commits: unsent
                    .ops
                    .iter()
                    .filter_map(|op| match op {
                        Op::Publish(pending) => Some(pending.commit),
                        _ => None,
                    })
                    .collect(),
                since: unsent.since,
                refused: unsent.refused.map(Unsendable::SetAside),
                ..self.unsent_block(block)
            })
            .collect();
        for (block, kept) in self.not_appended() {
            match listed.iter_mut().find(|unsent| unsent.block == block) {
                Some(unsent) => {
                    unsent.entries = kept.count;
                    unsent.since = unsent.since.max(kept.since);
                }
                None => listed.push(UnsentBlock {
                    entries: kept.count,
                    since: kept.since,
                    refused: Some(Unsendable::Entries),
                    ..self.unsent_block(block)
                }),
            }
        }
        for goes in self.refs.stuck() {
            let top = goes[0].block;
            for block in goes.into_iter().map(|gone| gone.block) {
                let at = listed.iter().position(|unsent| unsent.block == block);
                let unsent = match at {
                    Some(at) => &mut listed[at],
                    None => listed.push_mut(self.unsent_block(block)),
                };
                unsent.refused = Some(Unsendable::Damaged);
                unsent.made_in = Some(top).filter(|top| *top != block).or(unsent.made_in);
            }
        }
        listed
    }

    /// `block` as `unsent` lists it, short of what of it was not sent.
    pub(super) fn unsent_block(&self, block: Uuid) -> UnsentBlock {
        let summary = self.refs.summary(block);
        UnsentBlock {
            block,
            head: None,
            commits: Vec::new(),
            since: 0,
            access: self.access_again(block),
            refused: None,
            entries: 0,
            kept_edits: self
                .refs
                .open_edits(block)
                .map_or(0, |kept| kept.edits.len()),
            name: summary
                .as_ref()
                .and_then(|summary| self.metadata(summary).ok())
                .and_then(|metadata| metadata.name()),
            made_in: Some(self.made_in(block)).filter(|top| *top != block),
            belongs_to: summary
                .filter(|summary| be_block_graph::held_by_metadata(summary.content_type))
                .and_then(|summary| summary.parent?.block()),
        }
    }

    /// Whether a newer build's change waits of `block`, which that build sends: nothing of the block
    /// that waits is discarded before (`Refs::goes`).
    pub fn waits_for_newer(&self, block: Uuid) -> bool {
        self.refs.holds_unread(block) == Some(Misread::Newer)
    }

    /// The topmost block set aside before the server had it that `block`, set aside so too, was
    /// made in, or `block`.
    pub fn made_in(&self, block: Uuid) -> Uuid {
        let mut top = block;
        while self.refs.creation_set_aside(top)
            && let Some(parent) = self
                .refs
                .summary(top)
                .and_then(|summary| summary.parent?.block())
            && self.refs.creation_set_aside(parent)
        {
            top = parent;
        }
        top
    }

    /// Puts what was set aside of `block` back in the outbox, with what was made in it, and with
    /// what it was made in (`made_in`), without which the server takes none of it: the blocks
    /// restored, none when nothing was set aside.
    pub fn restore_unsent(&self, block: Uuid) -> Result<Vec<Uuid>, ClientError> {
        let mut restored = Vec::new();
        let mut waiting = VecDeque::from([self.made_in(block)]);
        while let Some(block) = waiting.pop_front() {
            waiting.extend(self.refs.set_aside_in(block));
            if self.restore_set_aside(block)? {
                restored.push(block);
            }
        }
        Ok(restored)
    }

    /// Discards what of `block` was listed as not sent for `shown` (`UnsentBlock::refused`), as the
    /// person says who was shown that (`Refs::goes`): the blocks anything was discarded of, each with
    /// whether all of it was, as the server never had it; none where `block` is no longer unsent for
    /// that. Open replicas may still hold what is damaged, or a block that is gone, so nothing of
    /// those is kept until the host says that they are gone (`replica_gone`).
    pub fn discard_unsent(
        &self,
        block: Uuid,
        shown: Option<Unsendable>,
    ) -> Result<Vec<(Uuid, bool)>, ClientError> {
        self.discard(self.refs.goes(block, shown))
    }

    /// `discard_unsent` of a block that is made from other blocks: no replica of it may still hold
    /// what was discarded, so what is made of it next is kept at once.
    pub fn discard_derived(
        &self,
        block: Uuid,
        shown: Option<Unsendable>,
    ) -> Result<(), ClientError> {
        self.discard_unsent(block, shown)?;
        self.replica_gone(block);
        Ok(self.refs.may_edit_again(block)?)
    }

    /// Discards what losing access to the block of `unsent` deletes of what was not sent of it: what
    /// was set aside, and once this account may not read it the entries refused, which a person who
    /// may read it lets go of themselves (`discard_unsent`). Nothing, while no summary says what this
    /// account may do with it.
    pub fn expire_unsent(&self, unsent: &UnsentBlock) -> Result<Vec<(Uuid, bool)>, ClientError> {
        let Some(access) = unsent.access else {
            return Ok(Vec::new());
        };
        let mut goes = self.refs.goes(unsent.block, unsent.refused);
        if access.can_view() {
            goes.retain(|gone| gone.aside);
            goes.iter_mut().for_each(|gone| gone.entries = false);
        }
        self.discard(goes)
    }

    fn discard(&self, goes: Vec<crate::refs::Goes>) -> Result<Vec<(Uuid, bool)>, ClientError> {
        if goes.is_empty() {
            return Ok(Vec::new());
        }
        // The root, log and keys made with a block the server never had (`new_log`) are no block's,
        // and kept they would refuse making it again.
        let whole = goes.iter().filter(|gone| gone.whole).map(|gone| gone.block);
        let unmade: Vec<crate::refs::Unmade> = whole
            .map(|block| {
                let creation = self.refs.creation(block);
                let root = creation.as_ref().and_then(crate::peer::made_root);
                let kept = creation.map(|made| made.kept()).unwrap_or_default();
                let kinds = [KeyKind::Data, KeyKind::Scope].into_iter();
                let made = kinds.flat_map(|kind| self.keys.keys_of(block, kind));
                let made = made.map(|row| row.id).filter(|key| !kept.contains(key));
                crate::refs::Unmade {
                    block,
                    root: root.or_else(|| self.keys.root(block)),
                    minted: made.collect(),
                    kept,
                }
            })
            .collect();
        // Where one was to be made was kept for it alone, if access to that was lost.
        let places: HashSet<Uuid> = (unmade.iter())
            .filter_map(|unmade| self.refs.summary(unmade.block)?.parent?.block())
            .filter_map(|place| self.refs.summary(place))
            .filter(|place| !place.access.can_know_exists())
            .map(|place| place.id)
            .collect();
        self.refs.discard(&goes, &unmade)?;
        for unmade in &unmade {
            self.unmake(unmade);
            self.gone(unmade.block);
        }
        // The discard is done, whatever becomes of these: left, they are only more than is needed.
        let _ = self.refs.forget(&places);
        Ok((goes.into_iter().map(|gone| (gone.block, gone.whole))).collect())
    }
}

/// Counts a drain under way for as long as it lives, so one dropped mid-way (a canceled
/// future) or overlapping another still ends.
struct Draining<'a> {
    draining: &'a AtomicUsize,
    unanswered_logs: &'a std::sync::Mutex<HashSet<Uuid>>,
}

impl<'a> Draining<'a> {
    fn start<S: ObjectStore>(peer: &'a Peer<S>) -> Self {
        peer.draining.fetch_add(1, Ordering::SeqCst);
        Self {
            draining: &peer.draining,
            unanswered_logs: &peer.unanswered_logs,
        }
    }
}

impl Drop for Draining<'_> {
    fn drop(&mut self) {
        if self.draining.fetch_sub(1, Ordering::SeqCst) == 1 {
            self.unanswered_logs.lock().unwrap().clear();
        }
    }
}

pub(crate) fn unreachable(error: &ClientError) -> bool {
    error.is_unreachable()
}

pub(crate) fn lost_access(code: ErrorCode) -> bool {
    matches!(code, ErrorCode::PermissionDenied | ErrorCode::BlockNotFound)
}

/// A block's history as `Peer::history_held` last walked it: from `head`, `entries` oldest
/// first, and every commit a walk put down (`done`).
#[derive(Default)]
pub(super) struct HeldHistory {
    /// When it was last listed, by a count each listing raises: the least recent is let go
    /// first (`HELD_HISTORIES`).
    used: u64,
    head: Option<CommitId>,
    entries: Vec<be_block_protocol::HistoryEntry>,
    /// The commits of `entries`, which a walk stops at.
    done: HashSet<CommitId>,
    /// Commits the head reaches that the vault did not hold at the last walk: each walk looks
    /// for them again, as they may be fetched since.
    missing: HashSet<CommitId>,
}

/// How many blocks' held histories a peer keeps walked (`HeldHistory`).
const HELD_HISTORIES: usize = 16;
