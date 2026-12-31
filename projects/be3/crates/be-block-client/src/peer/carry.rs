//! Carrying blocks from one of this device's accounts to another
//! (projects/be3/plans/attaching_an_account.md): their ids, data keys, objects and commits stay as
//! they are, and their access logs, scope keys and every wrap are made anew.

use std::collections::HashMap;

use be_block_commit::CommitId;
use be_block_content::BlockMetadata;
use be_block_graph::BlockParent;
use be_block_protocol::{BlockSummary, ErrorCode, KeyKind, KeySet};
use be_block_store::ObjectStore;
use be_lib_parts::Hash;
use uuid::Uuid;

use super::{Peer, import::Scopes, scope_of};
use crate::{
    ClientError, ExportedEntry,
    refs::{Creation, Defining, Holding, Op, Pending},
    transfer::SavedBlock,
};

/// A block made for an account that blocks are carried to, or the content one it has is given
/// (`Peer::carry`).
pub struct Made {
    pub block: SavedBlock,
    pub parent: BlockParent,
    /// The head the content was made from, where the account has the block.
    pub over: Option<CommitId>,
}

/// What a block of one account of this device brings to another (`Peer::brings`).
pub struct Brings {
    /// The account it comes from tells this of it.
    summary: BlockSummary,
    metadata: BlockMetadata,
    /// Whether the account it goes to has the block.
    there: bool,
    /// Defined since it was made, where no commit holds that.
    defined: bool,
    commits: Vec<Pending>,
    /// What it holds for good, which no commit names.
    for_good: Vec<Hash>,
    /// Its data keys, oldest first.
    keys: Vec<Uuid>,
    log: Vec<ExportedEntry>,
    /// How many of the entries of its log the account it goes to has.
    logged: usize,
}

/// What of a block goes into the outbox of the account it is carried to.
struct Carried {
    block: Uuid,
    /// None where that account has the block.
    creation: Option<Creation>,
    /// Sent before the commits.
    before: Vec<Op>,
    commits: Vec<Pending>,
    history: Vec<Op>,
}

impl<S: ObjectStore> Peer<S> {
    /// Carries what `blocks` bring, each after the one it goes under, from `from`, another account
    /// of this device whose objects lie in the same store, beside `made`, which come first. Each is
    /// made under the parent named where this account does not have it, with all of its history
    /// held here. On one it has goes what was made of it since, to be merged as edits made offline
    /// are, and it stays where it is.
    ///
    /// All of it waits in the outbox from one write on, or nothing does: done again after a stop,
    /// it carries what is not here yet.
    pub async fn carry(
        &self,
        from: &Self,
        made: &[Made],
        blocks: &[(Brings, BlockParent)],
    ) -> Result<(), ClientError> {
        let (mut prepared, mut carried) = (Vec::with_capacity(made.len()), Vec::new());
        let kept: Result<(), ClientError> = async {
            let made_ids = made.iter().map(|made| made.block.id);
            let ids: Vec<Uuid> =
                (made_ids.chain(blocks.iter().map(|(brings, _)| brings.summary.id))).collect();
            let there: HashMap<Uuid, BlockSummary> = (self.known_summaries(&ids).await?)
                .into_iter()
                .map(|summary| (summary.id, summary))
                .collect();
            let mut scopes = Scopes::new();
            for made in made {
                if there.contains_key(&made.block.id) {
                    carried.push(self.written_onto(made).await?);
                    continue;
                }
                let ready = self.prepare(&made.block, made.parent, &mut scopes, &async || {});
                prepared.push(ready.await?);
            }
            for (brings, parent) in blocks {
                carried.push(match (there.get(&brings.summary.id), brings.there) {
                    (Some(there), true) => self.carried_onto(from, brings, there).await?,
                    (None, false) => {
                        self.carried_whole(from, brings, *parent, &mut scopes)
                            .await?
                    }
                    // Made or gone since they were compared.
                    _ => return Err(ClientError::Contended),
                });
            }
            let beside = |batch: &mut crate::refs::batch::Batch<'_>| {
                for Carried {
                    block,
                    creation,
                    before,
                    commits,
                    history,
                } in &carried
                {
                    if let Some(creation) = creation {
                        self.record_creation(batch, creation);
                        batch.push(vec![Op::Create(creation.clone())]);
                        self.keep_made_log(batch, creation);
                    }
                    batch.push(before.clone());
                    if let Some(newest) = commits.last() {
                        batch.set_head(*block, newest.commit);
                    }
                    batch.push(commits.iter().cloned().map(Op::Publish).collect());
                    batch.push(history.clone());
                }
            };
            self.keep_import(&mut prepared, beside, &async || {})
                .await?;
            Ok(())
        }
        .await;
        if kept.is_err() {
            let creations = prepared.iter().map(|ready| &ready.creation);
            for creation in creations.chain(carried.iter().flat_map(|carried| &carried.creation)) {
                let _ = self.forget_made(creation);
            }
        }
        kept?;
        // What was defined of them went: the next time, only what is defined after it does.
        for summary in blocks.iter().map(|(brings, _)| &brings.summary) {
            if from.local && summary.version.is_some() {
                from.refs.revise(BlockSummary {
                    version: None,
                    ..summary.clone()
                })?;
            }
        }
        self.settle_locally()?;
        Ok(())
    }

    /// The blocks this account keeps summaries of on this device: all it has, for a local one.
    pub fn held_summaries(&self) -> Vec<BlockSummary> {
        self.refs.summaries()
    }

    /// The blocks this device keeps things of without a summary that reads, with where each lies if
    /// that is known (`Refs::unsummarized`).
    pub fn unsummarized(&self) -> Vec<(Uuid, Option<BlockParent>)> {
        self.refs.unsummarized()
    }

    /// Those of `blocks` the server has, whoever's they are.
    pub async fn ids_taken(&self, blocks: &[Uuid]) -> Result<Vec<Uuid>, ClientError> {
        let mut taken = Vec::new();
        for group in blocks.chunks(be_block_protocol::MAX_SUMMARIES_ASKED) {
            let asked = be_block_protocol::read::<Vec<Uuid>, _>(
                &self.connection(),
                Some(self.organization),
                be_block_protocol::Query::Taken(group.to_vec()),
            );
            taken.extend(crate::ask(asked).await?);
        }
        Ok(taken)
    }

    /// What the account's space holds and may.
    pub async fn storage(&self) -> Result<be_block_protocol::AccountStorage, ClientError> {
        crate::ask(be_block_protocol::read(
            &self.connection(),
            None,
            be_block_protocol::Query::Storage,
        ))
        .await
    }

    /// What the block of `from` that `summary` tells of brings to this account, which tells `there`
    /// of it where it has it: none where it has all of it. Fails where `from` holds not all of it,
    /// and with `ClientError::Contended` where both sides wrote on in its log, whose entries name
    /// each other by their places: they have no order that keeps both.
    pub async fn brings(
        &self,
        from: &Self,
        summary: &BlockSummary,
        there: Option<&BlockSummary>,
    ) -> Result<Option<Brings>, ClientError> {
        let block = summary.id;
        let has = there.and_then(|there| self.head_of(there));
        let commits = self.sent_after(from, summary, has).await?;
        let log = from.export_log(block).await?;
        let logged = match there {
            Some(there) if !log.is_empty() => self.logged_of(there, &log).await?,
            _ => 0,
        };
        let metadata = from.metadata(summary)?;
        let defined = match there {
            Some(there) => {
                from.newest(summary).is_none()
                    && summary.version.is_some()
                    && self.metadata(there)?.defined != metadata.defined
            }
            None => false,
        };
        if there.is_some() && commits.is_empty() && logged == log.len() && !defined {
            return Ok(None);
        }
        let for_good = from.refs.held_for_good(block);
        for object in &for_good {
            if !from.commits.vault().store().has(*object)? {
                return Err(ClientError::MissingObject(*object));
            }
        }
        Ok(Some(Brings {
            summary: summary.clone(),
            metadata,
            there: there.is_some(),
            defined,
            commits,
            for_good,
            keys: from.data_keys(summary)?,
            log,
            logged,
        }))
    }

    /// How many entries of `log`, its first, are what the log of the block `there` tells of holds.
    async fn logged_of(
        &self,
        there: &BlockSummary,
        log: &[ExportedEntry],
    ) -> Result<usize, ClientError> {
        let has = self.export_log(there.id).await?;
        let same = (has.iter().zip(log)).take_while(|(has, entry)| has.id == entry.id);
        let same = same.count();
        // Only its creator may add to its history (`verify_imported`).
        let goes_on = same == has.len() && there.author == Some(self.account);
        match same == log.len() || goes_on {
            true => Ok(same),
            false => Err(ClientError::Contended),
        }
    }

    fn newest(&self, summary: &BlockSummary) -> Option<CommitId> {
        self.held_head(summary.id).or(summary.head)
    }

    /// The content `made` gives a block this account has.
    async fn written_onto(&self, made: &Made) -> Result<Carried, ClientError> {
        let block = made.block.id;
        let key = self.sealing_key(block).await?;
        let commits = match &made.block.content {
            Some(content) => {
                let (pending, objects) = self.commit_of(&made.block, content, key, made.over)?;
                self.commits.vault().store().sync(&objects)?;
                vec![pending]
            }
            None => Vec::new(),
        };
        Ok(Carried {
            block,
            creation: None,
            before: Vec::new(),
            commits,
            history: Vec::new(),
        })
    }

    /// What `brings` holds of a block of `from` that this account does not have.
    async fn carried_whole(
        &self,
        from: &Self,
        brings: &Brings,
        parent: BlockParent,
        scopes: &mut Scopes,
    ) -> Result<Carried, ClientError> {
        let (summary, metadata, kept) = (&brings.summary, &brings.metadata, &brings.keys);
        let (block, owner_only) = (summary.id, summary.owner_only);
        let under = match owner_only {
            true => None,
            false => self.scope_among(parent, scopes).await?,
        };
        let unchecked = under.is_some_and(|(_, unchecked)| unchecked);
        let (root, placement, made) = self.new_log(block, parent).await?;
        let ready: Result<Carried, ClientError> = async {
            let scope = self.scope_made(block, under, owner_only)?;
            scopes.insert(block, (scope.0, unchecked));
            let (key, keys) = self.keys_under(block, scope, (&from.keys, kept))?;
            let creation = Creation {
                block,
                content_type: summary.content_type,
                parent,
                metadata: self.commits.vault().seal(key, &metadata.encode())?,
                references: metadata.references(),
                key,
                keys,
                owner_only,
                root,
                placement,
                unchecked,
            };
            let history = self
                .imported_history(block, &brings.log, 0, key, &async || {})
                .await?;
            Ok(Carried {
                block,
                creation: Some(creation),
                before: brings.held(),
                commits: brings.commits.clone(),
                history,
            })
        }
        .await;
        match ready {
            Ok(_) => made.hold(),
            Err(_) => self.keys.let_go(kept),
        }
        ready
    }

    /// What `brings` holds of the block `there` tells of, which `from` made since it was last what
    /// this account has. Its keys are given to those who read the block only where the signed logs,
    /// not the server's word, say that it lies in the scope named and that this account may edit it.
    async fn carried_onto(
        &self,
        from: &Self,
        brings: &Brings,
        there: &BlockSummary,
    ) -> Result<Carried, ClientError> {
        let block = there.id;
        self.note(std::slice::from_ref(there));
        let scope = scope_of(there)?;
        self.signed_below(block, scope).await?;
        if !self.may_write_signed(block).await? {
            return Err(ClientError::Refused(
                ErrorCode::PermissionDenied,
                format!("block {block} is another account's, which does not let this one edit it"),
            ));
        }
        self.keep_online(from, &brings.summary, scope, &brings.keys)
            .await?;
        let key = self.sealing_key(block).await?;
        let mut before = brings.held();
        if brings.defined {
            let metadata = &brings.metadata;
            before.push(Op::Define(Defining {
                block,
                metadata: self.commits.vault().seal(key, &metadata.encode())?,
                references: metadata.references(),
            }));
        }
        let history = self.imported_history(block, &brings.log, brings.logged, key, &async || {});
        Ok(Carried {
            block,
            creation: None,
            before,
            commits: brings.commits.clone(),
            history: history.await?,
        })
    }

    /// Puts those of `kept`, data keys that `from` holds of the block `summary` tells of, on the
    /// server that this account does not have, before what is sealed under them waits here: a stop in
    /// between leaves keys that nothing is sealed under, which are found there the next time.
    async fn keep_online(
        &self,
        from: &Self,
        summary: &BlockSummary,
        scope: Uuid,
        kept: &[Uuid],
    ) -> Result<(), ClientError> {
        let block = summary.id;
        let mut again = true;
        loop {
            self.refresh_keys(Some(vec![block])).await?;
            let kept: Vec<Uuid> = (kept.iter().copied())
                .filter(|key| self.own_key(block, *key).is_err() || self.keys.unmade(*key))
                .collect();
            if kept.is_empty() {
                return Ok(());
            }
            let under = self.scope_key(scope).await?;
            if self.keys.owner_only_covers(under) != summary.owner_only {
                return Err(ClientError::Forged(block));
            }
            let under = (under, KeySet::default());
            let put = match self.keys_under(block, under, (&from.keys, &kept)) {
                Ok((_, keys)) => self.put_keys(keys).await,
                Err(error) => Err(error),
            };
            let Err(error) = put else {
                return Ok(());
            };
            self.keys.let_go(&kept);
            // Another device of the account may have put them there since they were read.
            if !std::mem::take(&mut again) || !matches!(error, ClientError::Refused(..)) {
                return Err(error);
            }
        }
    }

    /// The data keys of the block `summary` tells of, oldest first: refused where one is not known
    /// to be the block's, as what is sealed under it would no longer open, and where the keys say
    /// otherwise than the summary whether its owner alone reads it.
    fn data_keys(&self, summary: &BlockSummary) -> Result<Vec<Uuid>, ClientError> {
        let block = summary.id;
        let rows = self.keys.keys_of(block, KeyKind::Data);
        rows.into_iter()
            .map(
                |row| match self.keys.owner_only_covers(row.id) == summary.owner_only {
                    true => self.own_key(block, row.id),
                    false => Err(ClientError::Forged(block)),
                },
            )
            .collect()
    }

    fn own_key(&self, block: Uuid, key: Uuid) -> Result<Uuid, ClientError> {
        match self.keys.trusted(key) && self.keys.block_of(key) == Some(block) {
            true => Ok(key),
            false => Err(ClientError::Locked(block)),
        }
    }

    /// The commits `from` has of the block `summary` tells of, from its newest back to one that
    /// `has`, the newest of this account, holds, along the first parent of each, to be
    /// sent oldest first: what a merge brought in goes with it.
    async fn sent_after(
        &self,
        from: &Self,
        summary: &BlockSummary,
        has: Option<CommitId>,
    ) -> Result<Vec<Pending>, ClientError> {
        let block = summary.id;
        if from.is_unsealed_here(block) {
            return Err(ClientError::NotYet(block));
        }
        let vault = from.commits.vault();
        let mut sent = Vec::new();
        let mut at = from.newest(summary);
        while let Some(id) = at {
            if let Some(has) = has
                && self.contains(has, id).await?
            {
                break;
            }
            let commit = from.commits.get(id)?;
            // What the device let go of ends what it can send.
            let expected = match commit.parents.first() {
                Some(parent) => match from.commits.try_get(*parent)? {
                    Some(held) if vault.holds_all(&held.manifest)? => Some(*parent),
                    _ => None,
                },
                None => None,
            };
            let brought: &[CommitId] = match expected {
                Some(_) => &commit.parents,
                None => &[],
            };
            let mut chunks = from.objects_of(&commit.manifest).await?;
            chunks.extend(from.brought_in(expected, brought, None).await?);
            let key = from.own_key(block, vault.sealed_under(id.hash())?)?;
            sent.push(Pending {
                block,
                commit: id,
                expected,
                references: from.references_of(block, &commit).await?,
                metadata: vault.seal(key, &commit.metadata)?,
                parents: commit.parents,
                chunks,
                time: commit.time,
                pinned: commit.kind.is_pinned(),
                whole: false,
                journals: Default::default(),
            });
            at = expected;
        }
        sent.reverse();
        Ok(sent)
    }
}

impl Brings {
    /// The hold of what it holds for good.
    fn held(&self) -> Vec<Op> {
        let hold = (!self.for_good.is_empty()).then(|| {
            Op::Hold(Holding {
                block: self.summary.id,
                objects: self.for_good.clone(),
                lasting: true,
            })
        });
        hold.into_iter().collect()
    }
}
