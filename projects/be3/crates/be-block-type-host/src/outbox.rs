//! What the replicas hear of the outbox: a program drains it beside its loop
//! (`be_block_client::Peer::drain`), keeps what each drain ended with (`Sent::hear`), and hands
//! that to the replicas on its next pass (`Replicas::settle_outbox`).

use std::collections::{BTreeSet, HashSet};

use be_block_client::{Drained, Peer};
use be_block_commit::CommitId;
use be_block_store::ObjectStore;
use uuid::Uuid;

use crate::{
    Ctx, Host, Replicas,
    replicas::{as_kept, unsent_commits},
};

/// What drains ended with that the replicas have yet to hear.
#[derive(Default)]
pub struct Sent {
    /// Each block whose commits met another head on the server, with this device's and that one
    /// (`Drained::Diverged`).
    diverged: Vec<(Uuid, CommitId, Option<CommitId>)>,
    /// Each commit the server took, by its block; none for a block only created.
    published: Vec<(Uuid, Option<CommitId>)>,
    /// Blocks a commit of was set aside or taken back, as the server refused it or this device
    /// could not send it.
    refused: BTreeSet<Uuid>,
    /// Blocks with entries of their log the server refused.
    not_appended: BTreeSet<Uuid>,
}

impl Sent {
    /// Whether something waits for `Replicas::settle_outbox` before the device is in step: a merge
    /// to write, or a refusal to tell a replica.
    pub fn unsettled(&self) -> bool {
        !self.diverged.is_empty() || !self.refused.is_empty()
    }

    /// Takes in what a drain of `peer`'s outbox ended with.
    pub fn hear<S: ObjectStore>(&mut self, peer: &Peer<S>, drained: &[Drained]) {
        // Something of each of these waits still.
        let missed: HashSet<Uuid> = drained
            .iter()
            .filter_map(|outcome| match outcome {
                // Let go of, and no commit.
                Drained::Refused {
                    restored: Some(_), ..
                } => None,
                Drained::SetAside { block, .. }
                | Drained::TakenBack { block, .. }
                | Drained::Unsent { block } => {
                    self.refused.insert(*block);
                    Some(*block)
                }
                // One refused for now waits still, and goes again.
                Drained::Diverged { block, .. }
                | Drained::Failed { block, .. }
                | Drained::Unread { block, .. }
                | Drained::Refused { block, .. } => Some(*block),
                _ => None,
            })
            .collect();
        for outcome in drained {
            match outcome {
                // Each published head names what drained, so a seal kept meanwhile stays sending.
                Drained::Published { block, head } => {
                    self.published.push((*block, Some(*head)));
                    // What it was sealed again in the place of (`Drained::Resealed`) is what a
                    // replica kept: it reached the server as this did.
                    let before = peer.resealed_as(*head).into_iter();
                    self.published
                        .extend(before.map(|commit| (*block, Some(commit))));
                }
                Drained::Created { block }
                    if !missed.contains(block) && peer.pending_commits(*block).is_empty() =>
                {
                    self.published.push((*block, None));
                }
                Drained::Diverged {
                    block,
                    local,
                    remote,
                } => self.diverged.push((*block, *local, *remote)),
                Drained::NotAppended { block, .. } => {
                    self.not_appended.insert(*block);
                }
                _ => {}
            }
        }
    }
}

impl<H: Host> Replicas<H> {
    /// Tells the replicas what became of the outbox, `sent`, and of the heads the server moved on
    /// to, and merges each block that diverged; `draining` while a drain is still under way.
    /// Whether any diverged. What a merge keeps waits for the next drain (`take_kept`).
    pub async fn settle_outbox(
        &mut self,
        (peer, shared): Ctx<'_, H>,
        draining: bool,
        sent: Sent,
    ) -> bool {
        if !draining {
            self.created((peer, shared));
        }
        // By whatever read learned them (`Peer::take_moved_heads`): an open block's replica
        // takes each unless it has it. One this device published past since is no news: the
        // replica holds a descendant.
        for (block, head) in peer.take_moved_heads() {
            if !peer.superseded(block, head) {
                self.heard_head((peer, shared), block, head);
            }
        }
        self.described_anew((peer, shared));
        for block in sent.refused {
            self.drained((peer, shared), block, true, unsent_commits(peer, block));
        }
        // Only what was published drains: a seal kept since stays sending.
        for (block, head) in sent.published {
            self.drained((peer, shared), block, false, head.into_iter().collect());
        }
        for block in sent.not_appended {
            self.not_appended((peer, shared), block);
        }
        let merges = !sent.diverged.is_empty();
        for (block, local, remote) in sent.diverged {
            let waiting = peer.pending_commits(block);
            match self.merge_diverged((peer, shared), block, remote).await {
                // The server holds what left the outbox: the replica's kept commits among them
                // are sent. One kept behind the merge stays sending.
                Ok(_) => {
                    self.unheld.remove(&block);
                    let mut left = unsent_commits(peer, block);
                    let still = peer.pending_commits(block).into_iter();
                    left.extend(still.flat_map(|commit| as_kept(peer, commit)));
                    let sent: Vec<CommitId> = waiting
                        .into_iter()
                        .chain([local])
                        .filter(|commit| !left.contains(commit))
                        .collect();
                    if !sent.is_empty() {
                        self.drained((peer, shared), block, false, sent);
                    }
                }
                // The person discarded the block's edits meanwhile: nothing is left to merge.
                Err(crate::ClientError::Discarded(_)) => {}
                Err(error) => match error.misread() {
                    None if !self.gone_twice(peer, block, remote).await => {
                        H::record(shared, error);
                    }
                    misread => H::uncombined(peer, shared, block, misread),
                },
            }
        }
        merges
    }

    /// Whether the server has `remote`, the head it answered that `block` has, no longer whole, and
    /// it answered the same when what waits was last sent: a head replaced since is gone once alone.
    async fn gone_twice(
        &mut self,
        peer: &Peer<H::Store>,
        block: Uuid,
        remote: Option<CommitId>,
    ) -> bool {
        let Some(head) = remote else {
            return false;
        };
        let held = peer.try_hold(head).await;
        let gone = matches!(
            held,
            Ok(false) | Err(crate::ClientError::MissingObject(_) | crate::ClientError::Tampered(_))
        );
        gone && self.unheld.insert(block, head) == Some(head)
    }
}
