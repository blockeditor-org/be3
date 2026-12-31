//! Carrying blocks from one of this device's accounts to another
//! (projects/be3/plans/attaching_an_account.md): their ids, data keys, objects and commits stay as
//! they are, and their access logs, scope keys and every wrap are made anew.

use std::collections::HashMap;

use be_block_commit::CommitId;
use be_block_graph::BlockParent;
use be_block_protocol::{BlockSummary, ErrorCode, KeyKind};
use be_block_store::ObjectStore;
use uuid::Uuid;

use super::{Peer, import::Scopes, scope_of};
use crate::{
    ClientError,
    refs::{Creation, Op, Pending},
    transfer::SavedBlock,
};

/// What of a block goes into the outbox of the account it is carried to.
struct Carried {
    block: Uuid,
    /// None where that account's server has the block.
    creation: Option<Creation>,
    commits: Vec<Pending>,
    history: Vec<Op>,
}

impl<S: ObjectStore> Peer<S> {
    /// Carries `blocks`, each after the one it goes under, from `from`, another account of this
    /// device whose objects lie in the same store, beside `made`, which are made here first. Each
    /// is made under the parent named where this account's server does not have it, with all of
    /// its history held here. On one that is there goes what was made of it since, to be merged as
    /// edits made offline are, and it stays where it is.
    ///
    /// All of it waits in the outbox from one write on, or nothing does.
    pub async fn carry(
        &self,
        from: &Self,
        made: &[(SavedBlock, BlockParent)],
        blocks: &[(Uuid, BlockParent)],
    ) -> Result<(), ClientError> {
        let (mut prepared, mut carried) = (Vec::with_capacity(made.len()), Vec::new());
        let kept: Result<(), ClientError> = async {
            let ids: Vec<Uuid> = blocks.iter().map(|(block, _)| *block).collect();
            let there: HashMap<Uuid, BlockSummary> = match self.local {
                true => HashMap::new(),
                false => (self.read_summaries(&ids).await?.into_iter())
                    .map(|summary| (summary.id, summary))
                    .collect(),
            };
            let mut scopes = Scopes::new();
            for (block, parent) in made {
                let ready = self.prepare(block, *parent, &mut scopes, &async || {});
                prepared.push(ready.await?);
            }
            for (block, parent) in blocks {
                carried.push(match there.get(block) {
                    Some(there) => self.carried_onto(from, there).await?,
                    None => {
                        self.carried_whole(from, *block, *parent, &mut scopes)
                            .await?
                    }
                });
            }
            let beside = |batch: &mut crate::refs::batch::Batch<'_>| {
                for Carried {
                    block,
                    creation,
                    commits,
                    history,
                } in &carried
                {
                    if let Some(creation) = creation {
                        self.record_creation(batch, creation);
                        batch.push(vec![Op::Create(creation.clone())]);
                        self.keep_made_log(batch, creation);
                    }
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
        self.settle_locally()?;
        Ok(())
    }

    /// `block` of `from`, which this account's server does not have.
    async fn carried_whole(
        &self,
        from: &Self,
        block: Uuid,
        parent: BlockParent,
        scopes: &mut Scopes,
    ) -> Result<Carried, ClientError> {
        let summary = from.summary(block).await?;
        let commits = self.sent_after(from, &summary, None).await?;
        let kept = from.data_keys(block)?;
        let log = from.export_log(block).await?;
        let metadata = from.metadata(&summary)?;
        let under = self.scope_among(parent, scopes).await?;
        let unchecked = under.is_some_and(|(_, unchecked)| unchecked);
        let (root, placement, made) = self.new_log(block, parent).await?;
        let ready: Result<Carried, ClientError> = async {
            let under = under.map(|(under, _)| under);
            let (scope, key, keys) = self.keys_under(block, under, (&from.keys, &kept))?;
            scopes.insert(block, (scope, unchecked));
            let creation = Creation {
                block,
                content_type: summary.content_type,
                parent,
                metadata: self.commits.vault().seal(key, &metadata.encode())?,
                references: metadata.references(),
                key,
                keys,
                owner_only: false,
                root,
                placement,
                unchecked,
            };
            let history = self
                .imported_history(block, &log, key, &async || {})
                .await?;
            Ok(Carried {
                block,
                creation: Some(creation),
                commits,
                history,
            })
        }
        .await;
        match ready {
            Ok(_) => made.hold(),
            Err(_) => self.keys.let_go(&kept),
        }
        ready
    }

    /// What `from` made of the block `there` tells of, since it was last what this account's
    /// server has. Its keys are given to those who read the block only where the signed logs, not
    /// the server's word, say that it lies in the scope named and that this account may edit it.
    async fn carried_onto(
        &self,
        from: &Self,
        there: &BlockSummary,
    ) -> Result<Carried, ClientError> {
        let block = there.id;
        let summary = from.summary(block).await?;
        let commits = self.sent_after(from, &summary, there.head).await?;
        if !commits.is_empty() {
            let kept = from.data_keys(block)?;
            self.note(std::slice::from_ref(there));
            let scope = scope_of(there)?;
            self.signed_below(block, scope).await?;
            if !self.may_write_signed(block).await? {
                return Err(ClientError::Refused(
                    ErrorCode::PermissionDenied,
                    format!(
                        "block {block} is another account's, which does not let this one edit it"
                    ),
                ));
            }
            self.keep_online(from, block, scope, &kept).await?;
        }
        Ok(Carried {
            block,
            creation: None,
            commits,
            history: Vec::new(),
        })
    }

    /// Puts those of `kept`, data keys of `block` that `from` holds, on the server that it does not
    /// have. Before what is sealed under them waits here: a stop in between leaves keys that
    /// nothing is sealed under, which are found there the next time.
    async fn keep_online(
        &self,
        from: &Self,
        block: Uuid,
        scope: Uuid,
        kept: &[Uuid],
    ) -> Result<(), ClientError> {
        let mut again = true;
        loop {
            let served = self.read_keys(Some(vec![block])).await?.served;
            let kept: Vec<Uuid> = (kept.iter().copied())
                .filter(|key| !served.contains(key))
                .collect();
            if kept.is_empty() {
                return Ok(());
            }
            let under = self.scope_key(scope).await?;
            let put = match self.keys_under(block, Some(under), (&from.keys, &kept)) {
                Ok((_, _, keys)) => self.put_keys(keys).await,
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

    /// The data keys of `block`, oldest first: refused where one is not known to be the block's,
    /// as what is sealed under it would no longer open, and for a block its owner alone reads.
    fn data_keys(&self, block: Uuid) -> Result<Vec<Uuid>, ClientError> {
        let rows = self.keys.keys_of(block, KeyKind::Data);
        rows.into_iter()
            .map(|row| match self.keys.owner_only_covers(row.id) {
                true => Err(ClientError::Refused(
                    ErrorCode::InvalidRequest,
                    format!("block {block} is for its owner alone"),
                )),
                false => self.own_key(block, row.id),
            })
            .collect()
    }

    fn own_key(&self, block: Uuid, key: Uuid) -> Result<Uuid, ClientError> {
        match self.keys.trusted(key) && self.keys.block_of(key) == Some(block) {
            true => Ok(key),
            false => Err(ClientError::Locked(block)),
        }
    }

    /// The commits `from` has of the block `summary` tells of, from its newest back to one that
    /// `has`, the newest of this account's server, holds, along the first parent of each, to be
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
        let mut at = from.held_head(block).or(summary.head);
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
