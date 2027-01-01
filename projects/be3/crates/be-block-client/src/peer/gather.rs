//! Having all of an account's files on this device, before it goes on without its server
//! (projects/be3/guides/blocks/client.md, "Detaching an account from its server").

use be_block_graph::BlockParent;
use be_block_protocol::{BlockSummary, ChangeCursor, Listing, MAX_CHANGES_PER_PAGE};
use be_block_store::ObjectStore;
use be_lib_parts::Hash;
use futures_util::StreamExt;
use uuid::Uuid;

use super::{Peer, transfers::TOLD};
use crate::ClientError;

/// How many blocks' edits are asked for at once.
const READS: usize = 16;

impl<S: ObjectStore> Peer<S> {
    /// The blocks at the top of what this account may know of, what lies in the trash too, as the
    /// server lists them now.
    pub async fn tops(&self) -> Result<Vec<BlockSummary>, ClientError> {
        let (_, mut tops) = self
            .list_online(Listing::Children(BlockParent::Root))
            .await?;
        let (_, deleted) = self.list_online(Listing::Deleted).await?;
        let detached = |summary: &BlockSummary| summary.parent == Some(BlockParent::Detached);
        tops.extend(deleted.into_iter().filter(detached));
        Ok(tops)
    }

    /// What others share with this account, as the server lists it now.
    pub async fn shared_with_me(&self) -> Result<Vec<BlockSummary>, ClientError> {
        Ok(self.list_online(Listing::Shared).await?.1)
    }

    /// All this account may know of that lies in `top`, and `top`, their keys read.
    pub async fn tree(&self, top: Uuid) -> Result<Vec<BlockSummary>, ClientError> {
        let mut tree = Vec::new();
        let mut after = ChangeCursor {
            changed: 0,
            block: Uuid::max(),
        };
        loop {
            let page = self.changed_page(top, after, MAX_CHANGES_PER_PAGE).await?;
            tree.extend(page.summaries);
            match page.next {
                Some(next) => after = next,
                None => break,
            }
        }
        self.note(&tree);
        for blocks in tree.chunks(be_block_protocol::MAX_SUMMARIES_ASKED) {
            let blocks = blocks.iter().map(|summary| summary.id).collect();
            self.refresh_keys(Some(blocks)).await?;
        }
        Ok(tree)
    }

    /// Those of `blocks` that the server has edits of which no commit holds.
    pub async fn with_open_edits(&self, blocks: &[Uuid]) -> Result<Vec<Uuid>, ClientError> {
        let asked = blocks.iter().map(|block| async move {
            let journal = self.server_journal(*block).await?;
            let open = journal.is_some_and(|journal| !journal.entries.is_empty());
            Ok::<_, ClientError>(open.then_some(*block))
        });
        let mut asked = futures_util::stream::iter(asked).buffered(READS);
        let mut open = Vec::new();
        while let Some(block) = asked.next().await {
            open.extend(block?);
        }
        Ok(open)
    }

    /// Fetches all the server has of the block `summary` tells of and this device lacks: every
    /// version in its history and what it holds for good. Tells `got` how many bytes of it are
    /// here, as they come. Fails with `ClientError::MissingObject` where the server lists what it
    /// does not have.
    pub async fn fetch_whole(
        &self,
        summary: &BlockSummary,
        got: &(dyn Fn(u64) + Sync),
    ) -> Result<(), ClientError> {
        let block = summary.id;
        let mut lacking = Vec::new();
        for entry in self.read_history(block, None).await?.entries {
            if !self.held_whole(entry.commit)? && !self.try_hold_telling(entry.commit, got).await? {
                lacking.push(entry.commit);
            }
        }
        for some in self.held_for_good(block).await?.chunks(TOLD) {
            self.fetch(some).await?;
            for object in some {
                got(self.commits.vault().store().len(*object)?.unwrap_or(0) as u64);
            }
        }
        if !lacking.is_empty() {
            // The server lets go of a version as a newer one takes its place.
            let listed = self.read_history(block, None).await?.entries;
            if let Some(entry) = listed.iter().find(|entry| lacking.contains(&entry.commit)) {
                return Err(ClientError::MissingObject(entry.commit.hash()));
            }
        }
        Ok(())
    }

    /// Whether this device holds what the block `summary` tells of reads as now, and what it holds
    /// for good, though older versions of it may be gone.
    pub async fn holds_newest(&self, summary: &BlockSummary) -> Result<bool, ClientError> {
        if let Some(head) = summary.head
            && !self.held_whole(head)?
        {
            return Ok(false);
        }
        for object in self.held_for_good(summary.id).await? {
            if !self.commits.vault().store().has(object)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// What `block` holds for good, in the order of the hashes.
    pub(super) async fn held_for_good(&self, block: Uuid) -> Result<Vec<Hash>, ClientError> {
        if self.local {
            return Ok(self.refs.held_for_good(block));
        }
        let mut held: Vec<Hash> = Vec::new();
        loop {
            let after = held.last().copied();
            let asked = be_block_protocol::read::<Vec<Hash>, _>(
                &self.connection(),
                Some(self.organization),
                be_block_protocol::Query::HeldForGood { block, after },
            );
            let more = crate::ask(asked).await?;
            if more
                .first()
                .is_some_and(|first| after.is_some_and(|after| *first <= after))
            {
                return Err(ClientError::Unexpected);
            }
            let whole = more.len() < be_block_protocol::MAX_HOLDS_READ;
            held.extend(more);
            if whole {
                return Ok(held);
            }
        }
    }
}
