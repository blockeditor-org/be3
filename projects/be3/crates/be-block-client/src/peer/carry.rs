//! Carrying a block from one of this device's accounts to another
//! (projects/be3/plans/attaching_an_account.md): its id, data keys, objects and commits stay as
//! they are, and its access log, scope key and every wrap are made anew.

use be_block_commit::CommitId;
use be_block_graph::BlockParent;
use be_block_protocol::KeyKind;
use be_block_store::ObjectStore;
use uuid::Uuid;

use super::{Peer, scope_of};
use crate::{
    ClientError,
    refs::{Creation, Op, Pending},
};

impl<S: ObjectStore> Peer<S> {
    /// Carries `block` from `from`, another account of this device whose objects lie in the same
    /// store: made under `parent` where this account does not have it, else its commits put on
    /// what this account has of it, to be merged as edits made offline are.
    pub async fn carry(
        &self,
        from: &Self,
        block: Uuid,
        parent: BlockParent,
    ) -> Result<(), ClientError> {
        let carried = from.summary(block).await?;
        let known = match self.local {
            true => self.refs.summary(block),
            false => match self.summary_now(block).await {
                Ok(summary) => Some(summary),
                Err(ClientError::Refused(be_block_protocol::ErrorCode::BlockNotFound, _)) => None,
                Err(error) => return Err(error),
            },
        };
        let mut ops = Vec::new();
        let creation = match &known {
            Some(known) => {
                let under = self.scope_key(scope_of(known)?).await?;
                if !self.local {
                    self.refresh_keys(Some(vec![block])).await?;
                }
                let keys = self.keys.keep_data(&from.keys, block, under)?;
                match self.local {
                    true => self.recorded(&keys),
                    false => self.put_keys(keys).await?,
                }
                None
            }
            None => {
                let (root, placement, made) = self.new_log(block, parent).await?;
                let (under, mut keys, unchecked) = match parent {
                    BlockParent::Block(parent) => {
                        let (under, unchecked) = self.scope_key_making(parent).await?;
                        (under, Default::default(), unchecked)
                    }
                    BlockParent::Root | BlockParent::Detached => {
                        let (scope, keys) = self.keys.mint_scope(block, None)?;
                        (scope, keys, false)
                    }
                };
                keys.extend(self.keys.keep_data(&from.keys, block, under)?);
                let key = (keys.keys.iter().rev())
                    .find(|row| row.kind == KeyKind::Data)
                    .map(|row| row.id)
                    .ok_or(ClientError::Locked(block))?;
                made.hold();
                let creation = Creation {
                    block,
                    content_type: carried.content_type,
                    parent,
                    metadata: carried.metadata,
                    references: Vec::new(),
                    key,
                    keys,
                    owner_only: false,
                    root,
                    placement,
                    unchecked,
                };
                ops.push(Op::Create(creation.clone()));
                Some(creation)
            }
        };
        let has = known.and_then(|known| known.head);
        let head = from.held_head(block).or(carried.head);
        if let Some(has) = has {
            self.fetch_history(has).await?;
        }
        ops.extend(
            self.sent_after(block, head, has)
                .await?
                .into_iter()
                .map(Op::Publish),
        );
        let mut batch = self.refs.batch();
        if let Some(creation) = &creation {
            self.record_creation(&mut batch, creation);
            self.keep_made_log(&mut batch, creation);
        }
        if let Some(head) = head.filter(|_| ops.iter().any(|op| matches!(op, Op::Publish(_)))) {
            batch.set_head(block, head);
        }
        batch.push(ops);
        batch.write()?;
        self.settle_locally()?;
        Ok(())
    }

    /// The commits of `block` from `head` back to one `has` holds, along the first parent of
    /// each, to be sent oldest first: what a merge brought in goes with it.
    async fn sent_after(
        &self,
        block: Uuid,
        head: Option<CommitId>,
        has: Option<CommitId>,
    ) -> Result<Vec<Pending>, ClientError> {
        let mut sent = Vec::new();
        let mut at = head;
        while let Some(id) = at {
            if let Some(has) = has
                && self.contains(has, id).await?
            {
                break;
            }
            let Some(commit) = self.commits.try_get(id)? else {
                break;
            };
            let expected = match commit.parents.first() {
                Some(parent) if self.commits.try_get(*parent)?.is_some() => Some(*parent),
                _ => None,
            };
            let brought: Vec<CommitId> = match expected {
                Some(_) => commit.parents.clone(),
                None => Vec::new(),
            };
            let mut chunks = self.objects_of(&commit.manifest).await?;
            chunks.extend(self.brought_in(expected, &brought, None).await?);
            let key = self.commits.vault().sealed_under(id.hash())?;
            sent.push(Pending {
                block,
                commit: id,
                expected,
                references: self.references_of(block, &commit).await?,
                metadata: self.commits.vault().seal(key, &commit.metadata)?,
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
