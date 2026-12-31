//! Carrying blocks from one of this device's accounts to another
//! (projects/be3/plans/attaching_an_account.md): their ids, data keys, objects and commits stay as
//! they are, and their access logs, scope keys and every wrap are made anew.

use std::collections::HashMap;

use be_block_commit::CommitId;
use be_block_graph::BlockParent;
use be_block_protocol::{BlockSummary, ErrorCode, KeyKind, KeySet};
use be_block_store::ObjectStore;
use uuid::Uuid;

use super::{Peer, import::Scopes, scope_of};
use crate::{
    ClientError,
    refs::{Creation, Op, Pending},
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

/// What of a block goes into the outbox of the account it is carried to.
struct Carried {
    block: Uuid,
    /// None where that account has the block.
    creation: Option<Creation>,
    commits: Vec<Pending>,
    history: Vec<Op>,
}

impl<S: ObjectStore> Peer<S> {
    /// Carries `blocks`, each after the one it goes under, from `from`, another account of this
    /// device whose objects lie in the same store, beside `made`, which come first. Each is made
    /// under the parent named where this account does not have it, with all of its history held
    /// here. On one it has goes what was made of it since, to be merged as edits made offline
    /// are, and it stays where it is.
    ///
    /// All of it waits in the outbox from one write on, or nothing does: done again after a stop,
    /// it carries what is not here yet.
    pub async fn carry(
        &self,
        from: &Self,
        made: &[Made],
        blocks: &[(Uuid, BlockParent)],
    ) -> Result<(), ClientError> {
        let (mut prepared, mut carried) = (Vec::with_capacity(made.len()), Vec::new());
        let kept: Result<(), ClientError> = async {
            let made_ids = made.iter().map(|made| made.block.id);
            let ids: Vec<Uuid> = (made_ids.chain(blocks.iter().map(|(block, _)| *block))).collect();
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

    /// Takes `block`, which its owner `from` offered this account (`transfer`), with all that lies
    /// in it: it moves to the top of this account's files, whose space it counts against from
    /// then on, and `from` opens none of it any more. Done again after a stop, it does what is
    /// left.
    pub async fn take_over(&self, block: Uuid, from: Uuid) -> Result<(), ClientError> {
        if self.summary(block).await?.author != Some(self.account) {
            self.accept_ownership(block).await?;
        }
        self.refresh_keys(Some(vec![block])).await?;
        self.set_parent(block, BlockParent::Root).await?;
        self.grant(block, from, be_block_graph::Access::None).await
    }

    /// The blocks this account keeps summaries of on this device: all it has, for a local one.
    pub fn held_summaries(&self) -> Vec<BlockSummary> {
        self.refs.summaries()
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

    /// Whether `from` made anything of the block `there` tells of that this account does not have.
    pub async fn has_less_than(
        &self,
        from: &Self,
        there: &BlockSummary,
    ) -> Result<bool, ClientError> {
        let summary = from.summary(there.id).await?;
        match (from.newest(&summary), self.head_of(there)) {
            (Some(newest), Some(has)) => Ok(!self.contains(has, newest).await?),
            (newest, _) => Ok(newest.is_some()),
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
            commits,
            history: Vec::new(),
        })
    }

    /// `block` of `from`, which this account does not have.
    async fn carried_whole(
        &self,
        from: &Self,
        block: Uuid,
        parent: BlockParent,
        scopes: &mut Scopes,
    ) -> Result<Carried, ClientError> {
        let summary = from.summary(block).await?;
        let commits = self.sent_after(from, &summary, None).await?;
        let owner_only = summary.owner_only;
        let kept = from.data_keys(&summary)?;
        let log = from.export_log(block).await?;
        let metadata = from.metadata(&summary)?;
        let under = match owner_only {
            true => None,
            false => self.scope_among(parent, scopes).await?,
        };
        let unchecked = under.is_some_and(|(_, unchecked)| unchecked);
        let (root, placement, made) = self.new_log(block, parent).await?;
        let ready: Result<Carried, ClientError> = async {
            let scope = self.scope_made(block, under, owner_only)?;
            scopes.insert(block, (scope.0, unchecked));
            let (key, keys) = self.keys_under(block, scope, (&from.keys, &kept))?;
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

    /// What `from` made of the block `there` tells of, since it was last what this account has.
    /// Its keys are given to those who read the block only where the signed logs, not the
    /// server's word, say that it lies in the scope named and that this account may edit it.
    async fn carried_onto(
        &self,
        from: &Self,
        there: &BlockSummary,
    ) -> Result<Carried, ClientError> {
        let block = there.id;
        let summary = from.summary(block).await?;
        let commits = self.sent_after(from, &summary, self.head_of(there)).await?;
        if !commits.is_empty() {
            let kept = from.data_keys(&summary)?;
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
            self.keep_online(from, &summary, scope, &kept).await?;
        }
        Ok(Carried {
            block,
            creation: None,
            commits,
            history: Vec::new(),
        })
    }

    /// Puts those of `kept`, data keys that `from` holds of the block `summary` tells of, on the
    /// server that this account does not have. Before what is sealed under them waits here: a stop in between leaves keys
    /// that nothing is sealed under, which are found there the next time.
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
