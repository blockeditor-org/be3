//! The base of a merge no commit makes (`be_block_store::MergeBase::Replayed`): a commit both
//! sides hold, with the entries of the session's order both count replayed on it by the block's
//! type (projects/be3/decisions/a_merge_base_replays_the_shared_entries.md).

use be_block_client::{ClientError, Peer, SharedJournal, Write};
use be_block_commit::{CommitId, Unanswered};
use be_block_protocol::{Journal, JournalEntry};
use be_block_store::{ObjectStore, SharedEntries};
use be_sdk_type_api::ops::{Connection, OpError};
use be_sdk_type_api::replicas::embed as replicas;
use be_sdk_type_api::{Failure, Loaded, LoadedCommit, Ticket, Written};
use be_sdk_type_guest::wire::{BaseState, Entry, Submitted};
use uuid::Uuid;

use crate::modules::{Kind, Scope};

#[cfg(test)]
mod tests;

/// A replay to ask a block's type module for (`replicas::replay`).
pub struct Replay {
    pub(crate) base: Base,
    content: Option<Loaded>,
    shared: SharedJournal,
    commits: Vec<LoadedCommit>,
}

/// What a replay makes the base of.
#[derive(Clone, Copy)]
pub struct Base {
    pub(crate) block: Uuid,
    pub(crate) content_type: Uuid,
    /// The commit both sides of the merge hold.
    pub(crate) on: Option<CommitId>,
}

impl Base {
    /// What to replay on it for a merge of `ours`, and the parts the module may read for that;
    /// none where this device lacks some of the entries both sides count, in the formats `tag`
    /// names, or a commit they need.
    pub(crate) async fn replay<S: ObjectStore>(
        self,
        peer: &Peer<S>,
        kind: &Kind,
        tag: be_lib_parts::Hash,
        ours: CommitId,
        shared: &SharedEntries,
    ) -> Result<Option<(Replay, Scope)>, ClientError> {
        let counted = shared;
        let Some(mut shared) = peer.shared_journal(self.block, tag, self.on, ours, counted)? else {
            return Ok(None);
        };
        let held = match self.on {
            Some(on) => peer.commits().unanswered(on)?,
            None => Vec::new(),
        };
        let numbered = shared.held;
        shared
            .journal
            .entries
            .retain(|entry| replays(counted, numbered, &held, entry));
        match self.gathered(peer, kind, shared).await {
            Err(ClientError::MissingObject(_)) => Ok(None),
            gathered => gathered.map(Some),
        }
    }

    /// The commit that is the base where the order's entries no longer say it, as a seal trimmed
    /// them: the one of the side that holds edits unanswered with those of them the order had
    /// numbered by what the other side counts, which the session state that seal left names. None
    /// where that can't be told, or no commit holds just that.
    pub(crate) async fn holding_unanswered<S: ObjectStore>(
        self,
        peer: &Peer<S>,
        (ours, theirs): (CommitId, CommitId),
        shared: &SharedEntries,
    ) -> Result<Option<CommitId>, ClientError> {
        // Both sides hold more of the order than the commit does.
        if shared.after.unwrap_or_default() != shared.through {
            return Ok(None);
        }
        let Some(on) = self.on else {
            return Ok(None);
        };
        let Some(journal) = peer.server_journal(self.block).await? else {
            return Ok(None);
        };
        // Another seal came since: the head it left is merged with instead.
        if peer.remote_head(self.block).await? != Some(theirs) {
            return Err(ClientError::Contended);
        }
        let Some(taken) = taken(shared, &journal) else {
            return Ok(None);
        };
        let commits = peer.commits();
        let held = commits.unanswered(ours)?;
        let less = match shared.unanswered.iter().all(|edits| held.contains(edits)) {
            true => ours,
            false => theirs,
        };
        Ok(commits.holding_unanswered(less, on, &taken)?)
    }

    async fn gathered<S: ObjectStore>(
        self,
        peer: &Peer<S>,
        kind: &Kind,
        shared: SharedJournal,
    ) -> Result<(Replay, Scope), ClientError> {
        let journal = &shared.journal;
        let mut named = Vec::new();
        let mut parts: Vec<_> = BaseState::decode(&journal.base.state)
            .and_then(|state| state.part)
            .into_iter()
            .collect();
        if shared.held > journal.base.sequence {
            named.extend(journal.base.commit);
        }
        for entry in &journal.entries {
            let Some(Submitted { entry, .. }) = Submitted::decode(&entry.payload) else {
                continue;
            };
            parts.extend(entry.part());
            if let Entry::Reload { commit, state, .. } = entry {
                named.push(commit);
                if let be_block_session::Payload::Inline(state) = state {
                    parts.extend(BaseState::decode(&state).and_then(|state| state.part));
                }
            }
        }
        named.sort();
        named.dedup();
        let mut commits = Vec::new();
        for commit in named {
            let manifest = peer.load_head(self.block, commit).await?.manifest;
            let content = kind.load(peer, &manifest).await?;
            commits.push(LoadedCommit { commit, content });
        }
        let content = match self.on {
            Some(on) => {
                let manifest = peer.load_head(self.block, on).await?.manifest;
                Some(kind.load(peer, &manifest).await?)
            }
            None => None,
        };
        let loaded = commits.iter().map(|commit| &commit.content);
        let mut scope = Scope::of(loaded.chain(&content));
        for part in parts {
            if peer.is_part_of(part, self.block).await? {
                scope.allow(part);
            }
        }
        let replay = Replay {
            base: self,
            content,
            shared,
            commits,
        };
        Ok((replay, scope))
    }

    /// Keeps what the module answered as a commit of this device's, the base to merge from; none
    /// where the entries do not replay, or a part they need is gone.
    pub(crate) async fn keep<S: ObjectStore>(
        self,
        peer: &Peer<S>,
        answer: Result<Result<Written, Failure>, OpError>,
        mut scope: Scope,
    ) -> Result<Option<CommitId>, ClientError> {
        match scope.take_failure() {
            Some(ClientError::MissingObject(_)) => return Ok(None),
            Some(failed) => return Err(failed),
            None => {}
        }
        let content = match answer {
            Ok(Ok(content)) if scope.admits(&content) => content,
            Ok(_) => return Ok(None),
            Err(_) => return Err(ClientError::Unexpected),
        };
        let write = Write::encoded(
            self.content_type,
            be_lib_parts::written_parts(&content.bytes, &content.parts),
            self.on,
        )
        .described(content.references, content.derived);
        peer.merge_base_of(self.block, write).await.map(Some)
    }
}

/// Whether `entry` is replayed on a commit that counts the order through `numbered` and holds the
/// edits `held` says without counting them: one both sides count, or one that only one side does
/// and the other holds unanswered. One through `numbered` is replayed for the state it leaves.
fn replays(
    shared: &SharedEntries,
    numbered: u64,
    held: &[Unanswered],
    entry: &JournalEntry,
) -> bool {
    let holds = |unanswered: &[Unanswered]| {
        unanswered.iter().any(|edits| {
            edits.origin == entry.origin
                && Submitted::decode(&entry.payload).is_some_and(|sent| {
                    let edit = match sent.entry {
                        Entry::Operation(_) => true,
                        Entry::Reload { replaced, .. } => replaced.is_some(),
                        Entry::Keep { .. } => false,
                    };
                    edit && sent.through <= edits.through
                })
        })
    };
    entry.sequence <= numbered
        || !holds(held) && (entry.sequence <= shared.through.1 || holds(&shared.unanswered))
}

/// How far the order had numbered the edits of each origin `shared` names unanswered, past what the
/// commit both sides hold counts, by what the side that counts more does: of the entries `journal`
/// has, and of those the seal it starts from trimmed. None where that seal no longer says.
fn taken(shared: &SharedEntries, journal: &Journal) -> Option<Vec<(u64, u64)>> {
    let state = BaseState::decode(&journal.base.state)?;
    let run = journal.run.number;
    let taken = shared.unanswered.iter().map(|edits| {
        let sealed = state.origins.iter().find(|(of, ..)| *of == edits.origin);
        if sealed.is_none() && state.origins.len() >= BaseState::KEPT_ORIGINS {
            return None;
        }
        let sealed = sealed
            .filter(|(_, _, at)| shared.after < Some((run, *at)))
            .map(|(_, through, _)| *through);
        let counted = journal.entries.iter().filter(|entry| {
            // Numbers go on where a run starts amid them.
            entry.origin == edits.origin && run <= shared.to.0 && entry.sequence <= shared.to.1
        });
        let numbered = counted
            .filter_map(|entry| Submitted::decode(&entry.payload))
            .map(|sent| sent.through)
            .chain(sealed)
            .max();
        Some((edits.origin, numbered.unwrap_or_default()))
    });
    taken.collect()
}

impl Replay {
    pub(crate) fn ask(
        self,
        connection: &mut Connection,
        organization: Uuid,
    ) -> Ticket<Result<Written, Failure>> {
        replicas::replay(
            connection,
            self.base.content_type,
            self.content,
            self.shared.journal,
            self.shared.held,
            self.commits,
            organization,
        )
    }
}
