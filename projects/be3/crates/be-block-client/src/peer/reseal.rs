//! Sealing an edit made offline again: under a new epoch of its scope, when the logs show the
//! one it was sealed under outdated by the time it is sent (projects/be3/guides/blocks/keys.md, "Outdated
//! epochs"), or with a time the server takes, when it was stamped by a clock running fast
//! before this device measured the server's (projects/be3/guides/blocks/client.md, "Saving and the
//! outbox").

use std::collections::HashMap;

use be_block_commit::{COMMIT_CLOCK_SLACK, Commit, CommitId};
use be_block_store::ObjectStore;
use be_lib_parts::Part;
use uuid::Uuid;

use super::{Peer, scope_of};
use crate::{
    ClientError,
    refs::{InJournals, Op, Pending},
};

impl<S: ObjectStore> Peer<S> {
    /// Seals every commit of `block` waiting in the outbox again under the key the block is
    /// written under now, one this device vouches for (`sealing_key`, which gives the scope a
    /// new epoch first when the logs outdate the one at hand), each on the commits it went on
    /// as sealed again: the edit was this account's, only its key may be held by someone who
    /// lost access. False when it cannot be: this account may no longer write the block as the
    /// logs show now, or no epoch it can vouch for can be made. Offline, or while a log stops at
    /// what only a newer build knows, the error; and while a log the block's keys are judged by
    /// is short of a lowering this device appended, or unsure of one (`KeyBook::awaiting`),
    /// `Withheld`: the server is reachable but lags or withholds the lowering, so the drain tries
    /// the block again next time, as it would with no server (`Drained::Failed`), rather than set
    /// the edit aside for the person to restore.
    pub(super) async fn reseal(&self, block: Uuid) -> Result<bool, ClientError> {
        if !self.may_write_signed(block).await? {
            return Ok(false);
        }
        let Some(key) = self.key_to_seal_again(block).await? else {
            return Ok(false);
        };
        let summary = match self.refs.summary(block) {
            Some(summary) => summary,
            None => self.summary(block).await?,
        };
        let scope = scope_of(&summary)?;
        if self.keys.outdated(key, scope) {
            if self.awaiting(key, scope) {
                return Err(ClientError::Withheld(block));
            }
            return Ok(false);
        }
        self.seal_waiting_again(block, key, None, &[]).await
    }

    /// Has the first commit that waits on `damaged` and reads whole sent in its place, as each holds
    /// all of the content: sealed again on what `damaged` went on, as it and those between leave the
    /// outbox. Whether one reads.
    pub(super) async fn pass_over(&self, damaged: &Pending) -> Result<bool, ClientError> {
        let block = damaged.block;
        let mut over = vec![damaged.commit];
        let waiting = self.waiting_publishes(block);
        for (_, pending) in &waiting {
            if pending.expected != over.last().copied() {
                continue;
            }
            if self.unread_waiting(block, pending.commit).await?.is_some() {
                over.push(pending.commit);
                continue;
            }
            // Another beside it on one of those holds changes it does not: neither goes in the place.
            let beside = |other: &Pending| {
                !over.contains(&other.commit)
                    && other.commit != pending.commit
                    && other.parents.iter().any(|parent| over.contains(parent))
            };
            if waiting.iter().any(|(_, other)| beside(other)) {
                return Err(ClientError::Contended);
            }
            let Some(key) = self.key_to_seal_again(block).await? else {
                return Err(ClientError::Locked(
                    self.commits.vault().sealed_under(pending.commit.hash())?,
                ));
            };
            return self.seal_waiting_again(block, key, None, &over).await;
        }
        Ok(false)
    }

    /// The key `sealing_key` gives `block` to seal its waiting edits again under: none when no
    /// epoch can be made; the error when it cannot be told for now (`ClientError::is_for_now`), or
    /// when a log its keys are judged by is short of a lowering this device appended, or unsure of
    /// one (`ClientError::Withheld`, as `reseal` says).
    async fn key_to_seal_again(&self, block: Uuid) -> Result<Option<Uuid>, ClientError> {
        match self.sealing_key(block).await {
            Ok(key) => Ok(Some(key)),
            Err(error) if error.is_for_now() => Err(error),
            Err(_) if self.withholding(block) => Err(ClientError::Withheld(block)),
            Err(_) => Ok(None),
        }
    }

    /// Whether a log the keys of `block` this device holds are judged by is short of a lowering
    /// this device appended, or unsure of one (`Peer::awaiting`).
    pub(super) fn withholding(&self, block: Uuid) -> bool {
        let Some(scope) = self
            .refs
            .summary(block)
            .and_then(|summary| scope_of(&summary).ok())
        else {
            return false;
        };
        self.keys
            .keys_of(block, be_block_protocol::KeyKind::Data)
            .iter()
            .any(|row| self.awaiting(row.id, scope))
    }

    /// Stamps the commits of `block` waiting in the outbox again, when the server refused one
    /// for a time past its clock (`ErrorCode::CommitAhead`): sealed by a clock running fast
    /// before this device measured the server's. Each one too late moves back by as much as
    /// the newest must to be the latest the server takes, so they keep their order and
    /// spacing, and is never before a commit it follows; their change ids stay. False with no
    /// measurement of the server's clock, or none of them too late: sending again would be
    /// refused again. `Withheld` as `reseal` answers it.
    pub(super) async fn restamp(&self, block: Uuid) -> Result<bool, ClientError> {
        let Some(server) = self.server_now() else {
            return Ok(false);
        };
        let latest = server.saturating_add(COMMIT_CLOCK_SLACK);
        let Some(newest) = self
            .waiting_publishes(block)
            .iter()
            .map(|(_, pending)| pending.time)
            .max()
        else {
            return Ok(false);
        };
        if newest <= latest {
            return Ok(false);
        }
        let Some(key) = self.key_to_seal_again(block).await? else {
            return Ok(false);
        };
        self.seal_waiting_again(
            block,
            key,
            Some(Retime {
                latest,
                back: newest - latest,
            }),
            &[],
        )
        .await
    }

    pub(super) fn waiting_publishes(&self, block: Uuid) -> Vec<(u64, Pending)> {
        self.refs.pending_for(block, |ops| {
            ops.filter_map(|(sequence, op)| match op {
                Op::Publish(pending) => Some((sequence, pending.clone())),
                _ => None,
            })
            .collect()
        })
    }

    /// Seals every commit of `block` waiting in the outbox again under `key`, each on the
    /// commits it went on as sealed again and `retime` moving its time (never before a commit it
    /// follows), but for those of `over`, one after the other, whose place the one on the last of
    /// them takes (`pass_over`), and puts them in their places in one refs write, which keeps what replaced
    /// what. A seal of the block that lands meanwhile is among them next time round: the refs
    /// take the rewrite only while the outbox holds what it read (`Refs::replace_publishes`),
    /// and one that comes after goes on the replacements (`Refs::push_publish`). If seals keep
    /// landing through four tries, `Contended`, and the outbox is left as it is: the drain
    /// counts the block as failed this round and tries again on the next (`Drained::Failed`).
    async fn seal_waiting_again(
        &self,
        block: Uuid,
        key: Uuid,
        retime: Option<Retime>,
        over: &[CommitId],
    ) -> Result<bool, ClientError> {
        for _ in 0..4 {
            let waiting = self.waiting_publishes(block);
            let mut moved: HashMap<CommitId, CommitId> = HashMap::new();
            let mut times: HashMap<CommitId, i64> = HashMap::new();
            let mut rewritten = Vec::with_capacity(waiting.len());
            let mut passed: Vec<Pending> = Vec::new();
            for (sequence, mut pending) in waiting {
                if over.contains(&pending.commit) {
                    rewritten.push((sequence, pending.commit, None));
                    passed.push(pending);
                    continue;
                }
                let takes_place = !over.is_empty() && pending.expected == over.last().copied();
                if takes_place {
                    pending.take_place_of(&passed);
                }
                // The commits it follows, as stamped again, or as this device holds them.
                let mut parents_at = None;
                for parent in &pending.parents {
                    let at = match moved.get(parent) {
                        Some(again) => times.get(again).copied(),
                        None => self.commits.try_get(*parent)?.map(|commit| commit.time),
                    };
                    parents_at = parents_at.max(at);
                }
                let time = match retime {
                    Some(retime) if pending.time > retime.latest => {
                        pending.time.saturating_sub(retime.back)
                    }
                    _ => pending.time,
                };
                let time = parents_at.map_or(time, |parent| time.max(parent));
                let again = self.reseal_pending(key, &pending, &moved, time).await?;
                moved.insert(pending.commit, again.commit);
                times.insert(again.commit, time);
                if takes_place {
                    moved.extend(over.iter().map(|passed| (*passed, again.commit)));
                }
                rewritten.push((sequence, pending.commit, Some(again)));
            }
            let objects: Vec<_> = rewritten
                .iter()
                .filter_map(|(_, _, again)| again.as_ref())
                .flat_map(Pending::objects)
                .collect();
            self.commits.vault().store().sync(&objects)?;
            if self.refs.replace_publishes(block, rewritten, &moved)? {
                return Ok(true);
            }
        }
        Err(ClientError::Contended)
    }

    /// The commits `commit` was sealed again in the place of (`reseal`, `restamp`), as the refs
    /// keep them across restarts, for a host whose replica kept them: they reach the server as
    /// it does.
    pub fn resealed_as(&self, commit: CommitId) -> Vec<CommitId> {
        self.refs.replaced_by(commit)
    }

    /// `pending`, its content, commit, metadata and journal state sealed again under `key`, on
    /// its parents as `moved` sealed them again, stamped `time`.
    async fn reseal_pending(
        &self,
        key: Uuid,
        pending: &Pending,
        moved: &HashMap<CommitId, CommitId>,
        time: i64,
    ) -> Result<Pending, ClientError> {
        let vault = self.commits.vault();
        let again = |commit: CommitId| moved.get(&commit).copied().unwrap_or(commit);
        let before = self.commits.get(pending.commit)?;
        let parts = before
            .manifest
            .root
            .map_or_else(|| Part::from(Vec::new()), Part::Reused);
        let manifest = self
            .write_content_under(key, before.manifest.content_type, parts)
            .await?;
        let expected = pending.expected.map(again);
        let parents: Vec<CommitId> = pending.parents.iter().copied().map(again).collect();
        // A merge's journal seal may name a seal it goes over, which it holds (`brought_in`).
        let trimmed = pending
            .journals
            .seal
            .as_ref()
            .and_then(|seal| seal.base.commit)
            .filter(|base| *base != pending.commit)
            .map(again);
        let mut chunks = self.objects_of(&manifest).await?;
        chunks.extend(self.brought_in(expected, &parents, trimmed).await?);
        // Its change stays the one it was, whatever its id becomes.
        let change = before.change_id(pending.commit);
        let commit = Commit {
            manifest,
            parents,
            time,
            ..before
        }
        .with_change(change);
        let id = self.commits.put(key, &commit)?;
        let journal = match &pending.journals.seal {
            Some(seal) => {
                let mut seal = seal.clone();
                let state = vault.open(&seal.base.state)?;
                seal.base.state = vault.seal(key, &state)?;
                seal.base.commit = seal.base.commit.map(|base| match base == pending.commit {
                    true => id,
                    false => again(base),
                });
                Some(seal)
            }
            None => None,
        };
        Ok(Pending {
            commit: id,
            expected,
            parents: commit.parents,
            chunks,
            time,
            metadata: vault.seal(key, &commit.metadata)?,
            journals: InJournals {
                seal: journal,
                ..pending.journals.clone()
            },
            ..pending.clone()
        })
    }
}

/// How `Peer::restamp` moves the times of commits stamped too late: those past `latest` go
/// back by `back`.
#[derive(Clone, Copy)]
struct Retime {
    latest: i64,
    back: i64,
}
