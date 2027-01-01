//! Handing blocks over from one account of a device to another on the same server
//! (projects/be3/guides/blocks/client.md, "Attaching a local account"): the one offers them
//! (`hand_over`) and the other takes them, moves them to its own files and lets the first go
//! (`take_over`).

use std::collections::HashSet;

use be_block_graph::{Access, BlockParent};
use be_block_keys::{ContactCard, Level, Placement};
use be_block_store::ObjectStore;
use uuid::Uuid;

use super::Peer;
use crate::ClientError;
use crate::contacts::{Expected, accept_link, make_link};

impl<S: ObjectStore> Peer<S> {
    /// Offers `to`, another account, those of `blocks` that this one owns, as far as they do not
    /// lie in each other, and makes the two contacts if they aren't, as nothing is offered to
    /// anyone else. Nothing moves until they are taken. `cards` are those of this account and the
    /// other. Answers what was offered.
    pub async fn hand_over(
        &self,
        to: &Self,
        cards: [&ContactCard; 2],
        blocks: &[Uuid],
    ) -> Result<Vec<Uuid>, ClientError> {
        let mut known = Vec::new();
        for some in blocks.chunks(be_block_protocol::MAX_SUMMARIES_ASKED) {
            known.extend(self.known_summaries(some).await?);
        }
        self.learn(&known).await?;
        let mut owned = Vec::new();
        for summary in known {
            if self.signed_onto(&summary, summary.owner_only).await? == self.account {
                owned.push(summary);
            }
        }
        let ids: HashSet<Uuid> = owned.iter().map(|summary| summary.id).collect();
        let mut offered = Vec::new();
        'owned: for summary in owned {
            let (mut above, mut passed) = (summary.parent, HashSet::new());
            while let Some(BlockParent::Block(over)) = above.filter(|above| passed.insert(*above)) {
                if ids.contains(&over) {
                    continue 'owned;
                }
                above = self.summary(over).await?.parent;
            }
            offered.push(summary.id);
        }
        if offered.is_empty() {
            return Ok(offered);
        }
        if self.verified_identity(to.account).is_none()
            || to.verified_identity(self.account).is_none()
        {
            let [mine, theirs] = cards;
            let (here, there) = (self.connection(), to.connection());
            let code = make_link(&here, self.keys.identity(), mine).await?;
            let pins = to.contact_pins();
            let contact = Expected::Contact;
            accept_link(&there, to.keys.identity(), theirs, &code, contact, &pins).await?;
            self.finish_links().await?;
            self.refresh_contacts().await?;
            to.refresh_contacts().await?;
        }
        let identity = (self.verified_identity(to.account)).ok_or(ClientError::Unexpected)?;
        for block in &offered {
            // Only who may read it is offered it.
            self.share(*block, to.account, Access::View, &identity)
                .await?;
            self.transfer(*block, to.account).await?;
        }
        Ok(offered)
    }

    /// Takes each of `blocks`, which `from` offered this account, moves it to the top of its own
    /// files, or back to the trash where it lay there, and takes away what `from` may still do with
    /// it. One that was stopped goes on where it was, and what is offered no more stays with `from`.
    pub async fn take_over(&self, from: Uuid, blocks: &[Uuid]) -> Result<(), ClientError> {
        let (me, them) = (self.account.into_bytes(), from.into_bytes());
        // Each came with its keys, which say which log is its own.
        self.refresh_keys(Some(blocks.to_vec())).await?;
        let offers = self.owner_offers().await?;
        for block in blocks {
            if offers.iter().any(|offer| offer.block == *block) {
                self.accept_ownership(*block).await?;
            }
            let checked = match self.checked_access(*block).await {
                Ok((_, checked)) => checked,
                Err(error) if error.is_lost_access() => continue,
                Err(error) => return Err(error),
            };
            if checked.owner != Some(me) {
                continue;
            }
            let taken = checked.levels.get(&me).and_then(|levels| levels.last());
            let taken = taken.map_or(0, |(at, _)| *at);
            let (before, since): (Vec<_>, Vec<_>) =
                (checked.placements.iter()).partition(|(at, _)| *at < taken);
            // One at the top is moved there too, as what it takes counts against `from` until then.
            // Sent, never kept for later: until it lies elsewhere, `from` reads it where it lies.
            if since.is_empty() {
                self.send_parent(*block, BlockParent::Root).await?;
            }
            let trash = Some(Placement::Detached);
            let lies = |placed: &[&(usize, Option<Placement>)]| placed.last().and_then(|it| it.1);
            if lies(&before) == trash && lies(&since) != trash {
                self.send_parent(*block, BlockParent::Detached).await?;
            }
            let level = checked.levels.get(&them).and_then(|levels| levels.last());
            if level.is_some_and(|(_, level)| *level != Level::None) {
                self.grant(*block, from, Access::None).await?;
            }
        }
        Ok(())
    }
}
