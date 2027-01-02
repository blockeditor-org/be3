//! The journal of a block's session (projects/be3/guides/blocks/client.md, "The journal"): the session's
//! order since its last seal, sealed with the block's key, kept on the server and in this
//! device's refs database.

use std::collections::BTreeMap;

use be_block_commit::CommitId;
use be_block_protocol::{Journal, JournalBase, JournalEntry, KeyKind};
use be_block_session::Submission;
use be_block_store::{Descent, ObjectStore, SharedEntries};
use be_lib_parts::Hash;
use uuid::Uuid;

use super::{Peer, locked};
use crate::{ClientError, connection::Answer};

/// Where a submission went: to the server's order, answered once it numbered it, or numbered
/// at once in this device's own order while offline.
pub enum Submitted {
    Server(Answer<()>),
    Offline(JournalEntry),
}

impl<S: ObjectStore> Peer<S> {
    /// `sealing_key` for an edit: refused, as the server refuses the edit, where this account may
    /// no longer edit `block`, rather than have it wait for keys, which would not send it. One
    /// for what stays on this `device` until a commit in the outbox holds it is
    /// `sealing_key_kept`'s, or, without the block's key of now, the newest of its keys here:
    /// nothing sealed with it leaves the device.
    async fn key_to_edit(&self, block: Uuid, device: bool) -> Result<Uuid, ClientError> {
        let sealing = self.sealing_key_for(block, device).await;
        if device && matches!(sealing, Err(ClientError::Locked(_))) {
            let mut held = self.keys.keys_of(block, KeyKind::Data).into_iter().rev();
            let held = held.find(|row| {
                self.usable_key(block, row.id) && self.keys.block_of(row.id) == Some(block)
            });
            if let Some(held) = held {
                return Ok(held.id);
            }
        }
        match sealing {
            Err(ClientError::Locked(key)) => match self.asked_summary(block).await {
                Ok(summary) if !summary.access.can_edit() => Err(ClientError::Refused(
                    be_block_protocol::ErrorCode::PermissionDenied,
                    "you may no longer edit this".to_owned(),
                )),
                _ => Err(ClientError::Locked(key)),
            },
            key => key,
        }
    }

    /// Seals `submission`'s payload and hands it to the block's order: the server's when
    /// `online`, which every participant hears as `Event::Sequenced`, otherwise this device's
    /// own (`Refs::number_offline`), whose entry the caller delivers to the replica.
    pub async fn submit(
        &self,
        block: Uuid,
        tag: Hash,
        submission: Submission,
        online: bool,
    ) -> Result<Submitted, ClientError> {
        let key = self.key_to_edit(block, !online).await?;
        let submission = Submission {
            payload: self.commits.vault().seal(key, &submission.payload)?,
            ..submission
        };
        if !online {
            let entry = self.refs.number_offline(block, tag, submission)?;
            return Ok(Submitted::Offline(self.open_entry(block, entry)?));
        }
        Ok(Submitted::Server(
            self.connection().submit(block, submission),
        ))
    }

    /// Keeps an entry the server's order numbered (sealed, as it arrived) in this device's
    /// journal, so a replica opened offline later opens on what this device heard.
    pub fn heard_entry(
        &self,
        block: Uuid,
        tag: Hash,
        entry: JournalEntry,
    ) -> Result<(), ClientError> {
        Ok(self.refs.append_journal(block, tag, vec![entry])?)
    }

    /// The run the order of a block with no journal starts in (`Run::first`).
    pub fn first_run(&self) -> be_block_commit::Run {
        self.refs.first_run()
    }

    /// Seals `base`'s state and starts this device's journal from it, in `run`, keeping what
    /// came after it.
    pub async fn rebase_journal(
        &self,
        block: Uuid,
        tag: Hash,
        run: be_block_commit::Run,
        base: JournalBase,
    ) -> Result<(), ClientError> {
        let base = self.sealed_base(block, base).await?;
        Ok(self.refs.rebase_journal(block, tag, run, base)?)
    }

    /// Has this device's journal of `block` start from `base` as the server's does in the later
    /// run `run`, sealed as the server told it: a merge this device heard and holds. Not where it
    /// lacks an entry the base holds, and so opened again offline would lose it.
    pub fn follow_journal(
        &self,
        block: Uuid,
        tag: Hash,
        run: be_block_commit::Run,
        base: JournalBase,
    ) -> Result<(), ClientError> {
        let Some(journal) = self.refs.journal(block) else {
            return Ok(());
        };
        let through =
            (journal.entries.last()).map_or(journal.base.sequence, |entry| entry.sequence);
        let later = journal.run.order == run.order && journal.run.number < run.number;
        // With no entry yet it is of no build's (`Refs::begin_journal`).
        let read = journal.tag == tag || journal.entries.is_empty();
        if read && later && through >= base.sequence {
            self.refs.rebase_journal(block, tag, run, base)?;
        }
        Ok(())
    }

    async fn sealed_base(
        &self,
        block: Uuid,
        base: JournalBase,
    ) -> Result<JournalBase, ClientError> {
        let key = self.sealing_key(block).await?;
        Ok(JournalBase {
            state: self.commits.vault().seal(key, &base.state)?,
            ..base
        })
    }

    /// Starts the server's journal from `base` with no new commit: a publish of its commit on
    /// itself (a seal that publishes a commit carries its base with it instead,
    /// `Write::seals_journal`). False when the server takes none, and the journal stays as it
    /// was: the head moved, the order holds what `base` lacks, or this device does not hold the
    /// session's lease by the server's derivation.
    pub async fn trim_journal(
        &self,
        block: Uuid,
        tag: Hash,
        run: be_block_commit::Run,
        base: JournalBase,
    ) -> Result<bool, ClientError> {
        let Some(head) = base.commit else {
            return Ok(false);
        };
        let base = self.sealed_base(block, base).await?;
        let connection = self.connection();
        let trimmed = be_block_protocol::write::<be_block_protocol::PublishOutcome, _>(
            &connection,
            Some(self.organization),
            be_block_protocol::Op::Publish {
                block: block,
                expected: Some(head),
                commit: Some(be_block_protocol::NewCommit {
                    id: head,
                    parents: vec![head],
                    held: Default::default(),
                    whole: false,
                    time: 0,
                    pinned: false,
                    objects: Vec::new(),
                    log_through: None,
                }),
                references: Default::default(),
                metadata: Vec::new(),
                journal: Some(be_block_protocol::JournalSeal { tag, run, base }),
            },
        );
        match crate::ask(trimmed).await {
            Ok(outcome) => Ok(matches!(
                outcome,
                be_block_protocol::PublishOutcome::Published(_)
            )),
            Err(ClientError::Refused(..)) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Makes this device's journal of `block` the server's `journal`, sealed as joining answered
    /// it: this device keeps what it opened on, and adds what it hears numbered after.
    pub fn keep_journal(&self, block: Uuid, journal: &Journal) -> Result<(), ClientError> {
        self.refs.replace_journal(block, journal.clone())?;
        Ok(())
    }

    /// Keeps what the host holds of an open block's local edits no journal holds yet, each
    /// sealed with the block's key (`refs::OpenEdits`): those `added` by sequence, those of
    /// `gone` dropped, or, `replace`, `added` alone. Only `added` are sealed and written, so an
    /// edit costs one seal and one row however many wait. Refused as `NothingKept`, unless
    /// `replace`, once this device keeps none of the block's edits, which are then to be given
    /// whole.
    pub async fn keep_open_edits(
        &self,
        block: Uuid,
        kept: crate::OpenEdits,
        added: Vec<(u64, crate::KeptEdit)>,
        gone: Vec<u64>,
        replace: bool,
        carried: Vec<crate::KeptCarried>,
    ) -> Result<(), ClientError> {
        // Refused before anything is sealed, which may ask the server for the block's key.
        if self.refs.discarded(block) {
            return Err(ClientError::Discarded(block));
        }
        if !replace && !self.refs.keeps_open_edits(block) {
            return Err(ClientError::NothingKept(block));
        }
        let mut sealed = Vec::with_capacity(added.len());
        let mut sealed_carried = Vec::with_capacity(carried.len());
        if !added.is_empty() || !carried.is_empty() {
            // Submitted once the replica opens again, sealed again then.
            let key = self.key_to_edit(block, true).await?;
            for (sequence, edit) in &added {
                let encoded = be_wasm_schema::encode(edit)
                    .map_err(|error| ClientError::Encoding(error.to_string()))?;
                sealed.push((*sequence, self.commits.vault().seal(key, &encoded)?));
            }
            for carried in &carried {
                let encoded = be_wasm_schema::encode(carried)
                    .map_err(|error| ClientError::Encoding(error.to_string()))?;
                sealed_carried.push(self.commits.vault().seal(key, &encoded)?);
            }
        }
        let kept = self.refs.keep_open_edits(
            block,
            crate::OpenEdits {
                carried: sealed_carried,
                ..kept
            },
            sealed,
            gone,
            replace,
        )?;
        match kept {
            crate::OpenEditsKept::Kept => Ok(()),
            crate::OpenEditsKept::Discarded => Err(ClientError::Discarded(block)),
            crate::OpenEditsKept::NothingKept => Err(ClientError::NothingKept(block)),
        }
    }

    /// What the host kept of `block`'s replica before it last stopped: its origin and counts,
    /// and its local edits and what became of those carried over a restart, opened. They fail to open while
    /// their key is not on this device (`ClientError::Locked`), and stay kept as they are.
    #[allow(clippy::type_complexity)]
    pub fn open_edits(
        &self,
        block: Uuid,
    ) -> Option<(
        crate::OpenEdits,
        Result<(Vec<crate::KeptEdit>, Vec<crate::KeptCarried>), ClientError>,
    )> {
        let kept = self.refs.open_edits(block)?;
        let sealed: Vec<Vec<u8>> = kept.edits.values().cloned().collect();
        let opened = self
            .open_kept(block, &sealed)
            .and_then(|edits| Ok((edits, self.open_kept(block, &kept.carried)?)));
        Some((kept, opened))
    }

    /// Opens each of `sealed`, kept sealed with one of `block`'s keys.
    fn open_kept<T: for<'any> be_wasm_schema::Decode<'any>>(
        &self,
        block: Uuid,
        sealed: &[Vec<u8>],
    ) -> Result<Vec<T>, ClientError> {
        sealed
            .iter()
            .map(|sealed| {
                let plain = self.open_for(block, sealed).map_err(locked)?;
                be_wasm_schema::decode(&plain)
                    .map_err(|error| ClientError::Encoding(error.to_string()))
            })
            .collect()
    }

    /// Moves `block`'s kept edits aside, unread and never sent, so a replica opens it under a
    /// fresh origin (`refs::SetAside`).
    pub fn set_aside_open_edits(&self, block: Uuid) -> Result<(), ClientError> {
        Ok(self.refs.set_aside(block)?)
    }

    /// Kept edits set aside that read now: each block's count of them, left as tombstones, to
    /// be told they read and were not sent.
    pub fn read_set_aside(&self) -> Vec<(Uuid, usize)> {
        let mut recovered = Vec::new();
        for (block, aside) in self.refs.set_aside_edits() {
            for (place, entry) in &aside {
                let Some(kept) = &entry.kept else {
                    continue;
                };
                let opened = self
                    .open_kept::<crate::KeptEdit>(
                        block,
                        &kept.edits.values().cloned().collect::<Vec<_>>(),
                    )
                    .and_then(|_| self.open_kept::<crate::KeptCarried>(block, &kept.carried));
                if opened.is_ok() && self.refs.tombstone_set_aside(block, *place).is_ok() {
                    recovered.push((block, entry.count));
                }
            }
        }
        recovered
    }

    /// The blocks that hold edits set aside that were not read since, with their names where those
    /// read.
    pub fn holding_set_aside(&self) -> Vec<(Uuid, Option<String>)> {
        let holds = |aside: &BTreeMap<u64, crate::SetAside>| {
            (aside.values()).any(|aside| aside.kept.is_some())
        };
        (self.refs.set_aside_edits().into_iter())
            .filter(|(_, aside)| holds(aside))
            .map(|(block, _)| (block, self.unsent_block(block).name))
            .collect()
    }

    /// Keeps `kept` as `block`'s, its edits sealed already, as another device kept them.
    #[cfg(test)]
    pub(crate) fn keep_sealed_open_edits(&self, block: Uuid, kept: crate::OpenEdits) {
        let edits = kept.edits.clone().into_iter().collect();
        assert_eq!(
            self.refs
                .keep_open_edits(block, kept, edits, Vec::new(), true)
                .unwrap(),
            crate::OpenEditsKept::Kept
        );
    }

    /// What this device keeps of `block`'s edits set aside.
    #[cfg(test)]
    pub(crate) fn set_aside_of(&self, block: Uuid) -> Vec<crate::SetAside> {
        self.refs
            .set_aside_edits()
            .into_iter()
            .find(|(of, _)| *of == block)
            .map(|(_, aside)| aside.into_values().collect())
            .unwrap_or_default()
    }

    /// What this device keeps of `block`'s replica, its edits sealed.
    #[cfg(test)]
    pub(crate) fn sealed_open_edits(&self, block: Uuid) -> Option<crate::OpenEdits> {
        self.refs.open_edits(block)
    }

    /// The run the entries of `journal` were numbered in: a merge starts a run on itself, where the
    /// one before stood, and what that numbered past what the merge holds is kept as the new run's.
    pub fn began(&self, journal: &Journal) -> Result<u64, ClientError> {
        let commit = (journal.base.commit).map(|commit| self.refs.replaced(commit));
        let counted = match commit {
            Some(commit) => self.commits.counted(commit, journal.run.order)?,
            None => None,
        };
        Ok(counted
            .filter(|counted| counted.1 == journal.base.sequence)
            .map_or(journal.run.number, |counted| counted.0))
    }

    /// The entries of `block`'s order that two sides of a merge both count and `on`, the commit
    /// they are replayed on, lacks (`MergeBase::Replayed`), as this device heard them: in its
    /// journal, or kept with its waiting commits as that moved on (`refs::InJournals::numbered`),
    /// written in the formats `tag` names; through `SharedEntries::to` where a side holds some
    /// unanswered. `ours` is this device's side, whose entries they are.
    /// None where this device does not have them all.
    pub fn shared_journal(
        &self,
        block: Uuid,
        tag: Hash,
        on: Option<CommitId>,
        ours: CommitId,
        shared: &SharedEntries,
    ) -> Result<Option<SharedJournal>, ClientError> {
        let below = |commit: CommitId, head: CommitId| {
            Ok::<_, ClientError>(
                commit == head || self.commits.is_ancestor(commit, head)? == Descent::Yes,
            )
        };
        let mut held: Vec<(Option<CommitId>, Journal, u64)> = Vec::new();
        for journal in self.refs.numbered(block) {
            if journal.tag != tag || journal.run.order != shared.order {
                continue;
            }
            let commit = journal.base.commit.map(|commit| self.refs.replaced(commit));
            let beside = match commit {
                Some(commit) => {
                    commit != ours
                        && self.commits.is_ancestor(commit, ours)? == Descent::No
                        && !self.commits.counts(ours, commit)?
                }
                None => false,
            };
            if beside {
                continue;
            }
            let began = self.began(&journal)?;
            held.push((commit, journal, began));
        }
        let (run, mut through) = match shared.unanswered.is_empty() {
            true => shared.through,
            false => shared.to,
        };
        let mut entries = Vec::new();
        loop {
            // The newest: after the last replica let go, the order counts from 0 again.
            let holds = held
                .iter()
                .find(|(_, journal, began)| holds_through(journal, *began, run, through));
            let Some((commit, journal, began)) = holds else {
                return Ok(None);
            };
            let from = (*began, journal.base.sequence);
            let earlier = journal
                .entries
                .iter()
                .filter(|entry| entry.sequence <= through)
                .cloned();
            entries = earlier.chain(entries).collect();
            // What `on` holds of the order is in these entries, or before them.
            let reaches = shared.after.is_some_and(|after| from <= after)
                || match (*commit, on) {
                    (None, _) => true,
                    (Some(commit), Some(on)) => {
                        below(commit, on)? || self.commits.merged_over(ours, commit, on)?
                    }
                    (Some(_), None) => false,
                };
            if reaches {
                let held = match shared.after {
                    Some(after) if after >= from => after.1,
                    _ => journal.base.sequence,
                };
                let journal = Journal {
                    base: JournalBase {
                        commit: *commit,
                        ..journal.base.clone()
                    },
                    entries,
                    ..journal.clone()
                };
                return Ok(Some(SharedJournal {
                    journal: self.open_journal(block, journal)?,
                    held,
                }));
            }
            through = journal.base.sequence;
        }
    }

    /// The blocks this account may edit holding edits this device made that no commit holds,
    /// as a kill before their seal leaves them: only a replica turns them into one.
    pub fn unsealed_here(&self) -> Vec<crate::peer::BlockSummary> {
        self.refs
            .unsealed_here()
            .into_iter()
            .filter_map(|block| self.refs.summary(block))
            .filter(|summary| summary.access.can_edit())
            .collect()
    }

    pub fn is_unsealed_here(&self, block: Uuid) -> bool {
        self.refs.is_unsealed_here(block)
    }

    /// Whether this device keeps edits of `block` the server may have numbered and no journal
    /// holds.
    pub fn keeps_submitted(&self, block: Uuid) -> bool {
        self.refs
            .open_edits(block)
            .is_some_and(|kept| !kept.edits.is_empty() && kept.submitted_through > 0)
    }

    /// Has this device's journal of `block`, which it has none of, start on `head`.
    pub fn begin_journal(&self, block: Uuid, head: Option<CommitId>) {
        self.refs.begin_journal(block, head);
    }

    /// This device's journal of `block`, sealed as it keeps it.
    pub fn sealed_journal(&self, block: Uuid) -> Option<Journal> {
        self.refs.journal(block)
    }

    /// Whether the base of this device's journal of `block` stands at a number this device gave
    /// offline, not the server.
    pub fn base_numbered_here(&self, block: Uuid) -> bool {
        self.refs.base_numbered_here(block)
    }

    /// The name of the order this device numbers `block`'s entries in while offline, which a seal
    /// of them says it counts (`SealedThrough::run`).
    pub fn own_order(&self, block: Uuid) -> u64 {
        self.refs.own_order(block)
    }

    /// This device's journal of `block`, opened.
    pub fn local_journal(&self, block: Uuid) -> Result<Option<Journal>, ClientError> {
        self.refs
            .journal(block)
            .map(|journal| self.open_journal(block, journal))
            .transpose()
    }

    /// Opens the payload of an entry of `block`, sealed under one of its keys (`open_for`).
    pub fn open_entry(
        &self,
        block: Uuid,
        entry: JournalEntry,
    ) -> Result<JournalEntry, ClientError> {
        Ok(JournalEntry {
            payload: self.open_for(block, &entry.payload).map_err(locked)?,
            ..entry
        })
    }

    /// Opens `block`'s sealed journal: its base state and each entry's payload, each sealed
    /// under one of `block`'s keys (`Peer::open_for`).
    pub fn open_journal(&self, block: Uuid, journal: Journal) -> Result<Journal, ClientError> {
        let open = |sealed: &[u8]| -> Result<Vec<u8>, ClientError> {
            match sealed.is_empty() {
                true => Ok(Vec::new()),
                false => self.open_for(block, sealed).map_err(locked),
            }
        };
        Ok(Journal {
            tag: journal.tag,
            run: journal.run,
            lost: journal.lost,
            base: JournalBase {
                state: open(&journal.base.state)?,
                ..journal.base
            },
            entries: journal
                .entries
                .into_iter()
                .map(|entry| -> Result<JournalEntry, ClientError> {
                    Ok(JournalEntry {
                        payload: open(&entry.payload)?,
                        ..entry
                    })
                })
                .collect::<Result<_, ClientError>>()?,
        })
    }
}

/// The entries two sides of a merge both count (`Peer::shared_journal`).
#[derive(Clone, Debug)]
pub struct SharedJournal {
    /// They end it, on a base this device has the session state of, and go on from its number.
    pub journal: Journal,
    /// The last number of `journal` the commit they are replayed on holds already.
    pub held: u64,
}

/// Whether `journal` holds what the server numbered through `through` past its base, in a run no
/// later than `run` that reaches it, where its base stands in the run `began`: a restart, its own
/// barrier (`JournalEntry::floor`), starts the next run where it goes on from the numbers before.
fn holds_through(journal: &Journal, began: u64, run: u64, through: u64) -> bool {
    let numbered: Vec<&JournalEntry> = journal
        .entries
        .iter()
        .zip(journal.base.sequence + 1..)
        .take_while(|(entry, next)| {
            entry.sequence == *next && entry.received.is_some() && *next <= through
        })
        .map(|(entry, _)| entry)
        .collect();
    let barriers = numbered
        .iter()
        .filter(|entry| entry.floor == entry.sequence)
        .count() as u64;
    began <= run
        && run <= journal.run.number + barriers
        && numbered.last().is_some_and(|last| last.sequence == through)
}
