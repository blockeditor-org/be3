//! The one read-change-write loop (projects/be3/guides/blocks/client.md, "Changing a block against its head"):
//! read a block's head, make its new content from it and write against that head, and when
//! another write landed first, read again and make again, up to `UPDATE_ATTEMPTS` writes.

use std::time::Duration;

use be_block_commit::CommitId;
use be_block_content::{BlockContent, Entries, LiveEdit, Misread, derived_metadata};
use be_block_store::ObjectStore;
use be_lib_parts::Part;
use uuid::Uuid;

use super::{BlockRead, Peer, Saved, Write};
use crate::ClientError;

/// How many writes an update makes before it gives up with `ClientError::Contended`: each after
/// the first follows a write that landed between its read and its write.
pub const UPDATE_ATTEMPTS: usize = 8;

/// How long an update waits before writing again after its `refused`th refusal: a step longer
/// each time, plus as much again at random, so devices of one account that sign in together and
/// write its block at once do not refuse each other in lockstep: between `10 × refused` and
/// `20 × refused` milliseconds, `jitter` picking where.
pub(crate) fn backoff(refused: usize, jitter: u128) -> Duration {
    const STEP_MS: u64 = 10;
    if refused == 0 {
        return Duration::ZERO;
    }
    let step = STEP_MS * refused as u64;
    Duration::from_millis(step + (jitter % u128::from(step + 1)) as u64)
}

/// The content an update writes: its stored form and what it says of itself
/// (`Write::described`).
#[derive(Clone, Debug)]
pub struct NewContent {
    pub parts: Part<'static>,
    pub references: Vec<Uuid>,
    pub derived: Entries,
}

impl NewContent {
    /// `content` as written by a member of `organization`, as `Peer::save` writes it.
    pub fn of<C: BlockContent>(content: &C, organization: Uuid) -> Self {
        Self {
            parts: content.parts().into_owned(),
            references: content.references_in(organization),
            derived: derived_metadata(content),
        }
    }

    fn write_on(&self, content_type: Uuid, expected: Option<CommitId>) -> Write<'_> {
        Write::encoded(content_type, self.parts.clone(), expected)
            .described(self.references.clone(), self.derived.clone())
    }
}

impl<S: ObjectStore> Peer<S> {
    /// Reads `block` as this device has it newest (`current`), asks `make` for its new content
    /// and writes that against the head read. When another write landed first, it reads again
    /// and asks `make` again, so nothing it writes goes over a write `make` did not see. None
    /// when `make` answers nothing; `ClientError::Contended` after `UPDATE_ATTEMPTS` writes
    /// refused. `make` answers a future that borrows nothing of it, so the update is `Send`
    /// whenever that future is: state it keeps across reads lives outside it.
    pub async fn update<E, Fut>(
        &self,
        block: Uuid,
        content_type: Uuid,
        mut make: impl FnMut(BlockRead) -> Fut,
    ) -> Result<Option<Saved>, E>
    where
        E: From<ClientError>,
        Fut: Future<Output = Result<Option<NewContent>, E>>,
    {
        for refused in 0..UPDATE_ATTEMPTS {
            self.back_off(refused).await;
            let read = self.current(block).await?;
            let head = read.summary.head;
            let Some(change) = make(read).await? else {
                return Ok(None);
            };
            match self
                .write(block, change.write_on(content_type, head))
                .await?
            {
                Saved::Rejected { .. } => continue,
                saved => return Ok(Some(saved)),
            }
        }
        Err(ClientError::Contended.into())
    }

    /// `update`'s force form: writes `change` as it is, against the newest head and, when
    /// another write landed first, against the head that write left, whatever that holds. For
    /// content that replaces the block's whole (a revision restored).
    pub async fn force_update(
        &self,
        block: Uuid,
        content_type: Uuid,
        change: &NewContent,
    ) -> Result<Saved, ClientError> {
        let mut head = self.newest_head(block).await?;
        for refused in 0..UPDATE_ATTEMPTS {
            self.back_off(refused).await;
            match self
                .write(block, change.write_on(content_type, head))
                .await?
            {
                Saved::Rejected { head: newer } => head = newer,
                saved => return Ok(saved),
            }
        }
        Err(ClientError::Contended)
    }

    /// Writes `blank` over `damaged`, a head whose content does not open, and over no other: what
    /// another write left (`Saved::Rejected`) may open. Nothing here can tell what such a head
    /// holds and references, so the server is told all the new commit does (`Write::whole`) and
    /// lets go of the rest. Any other write needs the content it goes on: one that fails as that
    /// does not open is to fail, never to be written this way instead. Where the head's commit does
    /// not open either, the blank is named and defined as the server's copy of that says, if it opens.
    pub async fn reset(
        &self,
        block: Uuid,
        content_type: Uuid,
        damaged: Option<CommitId>,
        blank: &NewContent,
    ) -> Result<Saved, ClientError> {
        let damage = |error: &ClientError| error.misread() == Some(Misread::Damaged);
        let defined = match self.metadata_at(block, damaged).await {
            Err(error) if damage(&error) => {
                let copy = self.metadata_of_summary(&self.summary(block).await?).await;
                match copy {
                    Err(error) if damage(&error) => Entries::default(),
                    copy => copy?.defined,
                }
            }
            read => read?.defined,
        };
        let write = blank.write_on(content_type, damaged).defined(defined);
        self.write(block, write.whole(true)).await
    }

    /// `update` for content this device decodes: `ops` gets the content as read and answers the
    /// operations to apply to it. None when they change nothing. The content is the head's
    /// stored form alone: what the block's live session sequenced past it (`BlockRead::journal`)
    /// is not applied, since only the block's type module reads a journal; an edit the session
    /// holds reaches the head when its owner seals it, and the type merges this write with it
    /// then. A caller with the type modules folds the journal in itself through `update`
    /// (be-tool-cli's tracker, `Modules::readable`).
    pub async fn update_content<C, Fut>(
        &self,
        block: Uuid,
        mut ops: impl FnMut(C) -> Fut,
    ) -> Result<Option<Saved>, ClientError>
    where
        C: LiveEdit + Clone + Default,
        Fut: Future<Output = Result<Vec<C::Op>, ClientError>>,
    {
        let organization = self.organization();
        self.update(block, C::CONTENT_TYPE, |read: BlockRead| {
            let content = match &read.stored {
                Some(stored) => C::from_stored(stored).map_err(ClientError::from),
                None => Ok(C::default()),
            };
            let asked = content.as_ref().ok().map(|content| ops(content.clone()));
            async move {
                let mut content = content?;
                let Some(asked) = asked else {
                    return Ok(None);
                };
                let ops = asked.await?;
                if ops.is_empty() {
                    return Ok(None);
                }
                let before = content.encode();
                for op in &ops {
                    content.apply(op);
                }
                if content.encode() == before {
                    return Ok(None);
                }
                Ok(Some(NewContent::of(&content, organization)))
            }
        })
        .await
    }

    /// `block` as this device has it newest. While this device has commits of it in the outbox
    /// (`pending_commits`), their head, read from its store with no journal: what the server
    /// holds is older than what this device wrote, and a write over it would wait behind them
    /// anyway. Otherwise, the server's head and the session's journal past it (`read_contents`,
    /// which offline answers what this device holds), even when this device remembers a head:
    /// a head it remembers may be one another device has written over since.
    pub async fn current(&self, block: Uuid) -> Result<BlockRead, ClientError> {
        if let Some(head) = self.local_head(block)
            && !self.pending_commits(block).is_empty()
        {
            let mut summary = match self.known_summary(block) {
                Some(summary) => summary,
                None => self.summary(block).await?,
            };
            summary.head = Some(head);
            return Ok(BlockRead {
                summary,
                stored: Some(self.read_at(block, head).await?),
                journal: Ok(None),
            });
        }
        let read = self
            .read_contents(&[(block, self.local_head(block))])
            .await?
            .into_iter()
            .next()
            .ok_or(ClientError::Unexpected)?;
        if let Some(head) = read.summary.head {
            self.remember(block, head)?;
        }
        Ok(read)
    }

    /// Waits `backoff` on the connection's clock before the write after a refusal. On a manual
    /// clock it waits for nothing: such a clock moves only when its test moves it, so no real
    /// time passes for the devices it would spread apart, and a test that contends on purpose
    /// (on a manual clock) neither waits nor has to move it.
    async fn back_off(&self, refused: usize) {
        let wait = backoff(refused, Uuid::new_v4().as_u128());
        let clock = self.connection().clock().clone();
        if !wait.is_zero() && clock.is_real() {
            clock.sleep(wait).await;
        }
    }
}
