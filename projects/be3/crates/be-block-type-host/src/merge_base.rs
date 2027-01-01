//! The base of a merge no commit makes (`be_block_store::MergeBase::Replayed`): a commit both
//! sides hold, with the entries of the session's order both count replayed on it by the block's
//! type, or the edits the order took that one side sealed by themselves merged into it
//! (projects/be3/decisions/a_merge_base_replays_the_shared_entries.md).

use be_block_client::{ClientError, Peer, SharedJournal, Write};
use be_block_commit::{CommitId, Unanswered};
use be_block_protocol::{Journal, JournalEntry};
use be_block_store::{ObjectStore, SharedEntries};
use be_sdk_type_api::ops::{Connection, OpError};
use be_sdk_type_api::replicas::embed as replicas;
use be_sdk_type_api::{Failure, Loaded, LoadedCommit, SealedEdit, Ticket, Written};
use be_sdk_type_guest::wire::{BaseState, Entry, Submitted};
use uuid::Uuid;

use crate::modules::{Kind, Scope};

#[cfg(test)]
mod tests;

/// The base of a merge a block's type module is asked for.
pub struct Making {
    pub(crate) base: Base,
    content: Option<Loaded>,
    of: Of,
}

/// What the commit both sides hold is made the base with.
enum Of {
    /// The order's entries (`replicas::replay`).
    Entries {
        shared: SharedJournal,
        commits: Vec<LoadedCommit>,
    },
    /// Edits a seal trimmed from those (`replicas::with_edits`).
    Edits(Vec<SealedEdit>),
}

/// Where the base of a merge comes from (`Base::found`).
pub(crate) enum Found {
    /// This commit, or nothing where both sides began on their own.
    Held(Option<CommitId>),
    /// The module makes it, reading no part out of the scope.
    Made(Making, Scope),
    /// This device cannot tell it, and nothing is merged.
    Unknown,
}

/// What a base is made of.
#[derive(Clone, Copy)]
pub struct Base {
    pub(crate) block: Uuid,
    pub(crate) content_type: Uuid,
    /// The commit both sides of the merge hold.
    pub(crate) on: Option<CommitId>,
}

impl Base {
    /// The base of a merge of `ours` and `theirs`, whose sides both hold `shared`, in the formats
    /// `tag` names.
    pub(crate) async fn found<S: ObjectStore>(
        self,
        peer: &Peer<S>,
        kind: &Kind,
        tag: be_lib_parts::Hash,
        (ours, theirs): (CommitId, CommitId),
        shared: &SharedEntries,
    ) -> Result<Found, ClientError> {
        let made = match peer.shared_journal(self.block, tag, self.on, ours, shared)? {
            Some(journal) => {
                let held = match self.on {
                    Some(on) => peer.commits().unanswered(on)?,
                    None => Vec::new(),
                };
                let mut journal = journal;
                let numbered = journal.held;
                journal
                    .journal
                    .entries
                    .retain(|entry| replays(shared, numbered, &held, entry));
                self.replaying(peer, kind, journal).await
            }
            None => self.with_edits(peer, kind, (ours, theirs), shared).await,
        };
        match made {
            Err(ClientError::MissingObject(_)) => Ok(Found::Unknown),
            made => made,
        }
    }

    /// The base where the order's entries no longer say it, as a seal trimmed them: of the edits
    /// one side holds unanswered, those the order had numbered by what the other side counts, which
    /// the session state that seal left names. Each is sealed by itself.
    async fn with_edits<S: ObjectStore>(
        self,
        peer: &Peer<S>,
        kind: &Kind,
        (ours, theirs): (CommitId, CommitId),
        shared: &SharedEntries,
    ) -> Result<Found, ClientError> {
        let Some(journal) = peer.server_journal(self.block).await? else {
            return Ok(Found::Unknown);
        };
        let mut shared = shared.clone();
        // The order goes on from the commit itself, which holds all numbered before.
        let started = (journal.run.number, journal.base.sequence);
        if self.on.is_some() && journal.base.commit == self.on && shared.through <= started {
            shared.after = Some(shared.through);
        }
        // Both sides hold more of the order than the commit does.
        if shared.after.unwrap_or_default() != shared.through {
            return Ok(Found::Unknown);
        }
        // Another seal came since: the head it left is merged with instead.
        if peer.remote_head(self.block).await? != Some(theirs) {
            return Err(ClientError::Contended);
        }
        let Some(taken) = taken(&shared, &journal, peer.began(&journal)?) else {
            return Ok(Found::Unknown);
        };
        let commits = peer.commits();
        let held = commits.unanswered(ours)?;
        let less = match shared.unanswered.iter().all(|edits| held.contains(edits)) {
            true => ours,
            false => theirs,
        };
        let Some(sealed) = commits.unanswered_past(less, self.on, &taken)? else {
            return Ok(Found::Unknown);
        };
        let mut base = self.on;
        let mut edits = Vec::new();
        for edit in sealed {
            let before = commits.get(edit)?.parents.first().copied();
            if edits.is_empty() && before == base {
                base = Some(edit);
                continue;
            }
            edits.push(SealedEdit {
                before: self.load_any(peer, kind, before).await?,
                after: self.load(peer, kind, edit).await?,
            });
        }
        if edits.is_empty() {
            return Ok(Found::Held(base));
        }
        let content = self.load_any(peer, kind, base).await?;
        let sides = (edits.iter()).flat_map(|edit| edit.before.iter().chain([&edit.after]));
        let scope = Scope::of(sides.chain(&content));
        let base = Base { on: base, ..self };
        let making = Making {
            base,
            content,
            of: Of::Edits(edits),
        };
        Ok(Found::Made(making, scope))
    }

    async fn load<S: ObjectStore>(
        self,
        peer: &Peer<S>,
        kind: &Kind,
        commit: CommitId,
    ) -> Result<Loaded, ClientError> {
        let manifest = peer.load_head(self.block, commit).await?.manifest;
        kind.load(peer, &manifest).await
    }

    async fn load_any<S: ObjectStore>(
        self,
        peer: &Peer<S>,
        kind: &Kind,
        commit: Option<CommitId>,
    ) -> Result<Option<Loaded>, ClientError> {
        Ok(match commit {
            Some(commit) => Some(self.load(peer, kind, commit).await?),
            None => None,
        })
    }

    async fn replaying<S: ObjectStore>(
        self,
        peer: &Peer<S>,
        kind: &Kind,
        shared: SharedJournal,
    ) -> Result<Found, ClientError> {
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
            let content = self.load(peer, kind, commit).await?;
            commits.push(LoadedCommit { commit, content });
        }
        let content = self.load_any(peer, kind, self.on).await?;
        let loaded = commits.iter().map(|commit| &commit.content);
        let mut scope = Scope::of(loaded.chain(&content));
        for part in parts {
            if peer.is_part_of(part, self.block).await? {
                scope.allow(part);
            }
        }
        let making = Making {
            base: self,
            content,
            of: Of::Entries { shared, commits },
        };
        Ok(Found::Made(making, scope))
    }

    /// Keeps what the module answered as a commit of this device's, the base to merge from; none
    /// where the entries do not replay or the edits conflict, or a part they need is gone.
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
                    debug_assert!(
                        sent.first > edits.through || sent.through <= edits.through,
                        "{edits:?} ends amid an entry of {} through {}",
                        sent.first,
                        sent.through
                    );
                    edit && sent.through <= edits.through
                })
        })
    };
    entry.sequence <= numbered
        || !holds(held) && (entry.sequence <= shared.through.1 || holds(&shared.unanswered))
}

/// How far the order had numbered the edits of each origin `shared` names unanswered, past what the
/// commit both sides hold counts, by what the side that counts more does: of the entries `journal`
/// has, numbered in the run `run`, and of those the seal it starts from trimmed. None where that
/// seal no longer says.
fn taken(shared: &SharedEntries, journal: &Journal, run: u64) -> Option<Vec<(u64, u64)>> {
    let state = BaseState::decode(&journal.base.state)?;
    let taken = shared.unanswered.iter().map(|edits| {
        let sealed = state.origins.iter().find(|(of, ..)| *of == edits.origin);
        if sealed.is_none() && state.origins.len() >= BaseState::KEPT_ORIGINS {
            return None;
        }
        let sealed = sealed
            .filter(|(_, _, at)| shared.after < Some(*at))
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

impl Making {
    pub(crate) fn ask(self, connection: &mut Connection) -> Ticket<Result<Written, Failure>> {
        let content_type = self.base.content_type;
        match self.of {
            Of::Entries { shared, commits } => replicas::replay(
                connection,
                content_type,
                self.content,
                shared.journal,
                shared.held,
                commits,
            ),
            Of::Edits(edits) => replicas::with_edits(connection, content_type, self.content, edits),
        }
    }
}
