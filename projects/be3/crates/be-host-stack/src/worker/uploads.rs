use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    rc::Rc,
    sync::{Arc, PoisonError},
};

use std::sync::Mutex;

use be_block_client::{ClientError, transfer::SavedBlock};
use be_block_graph::BlockParent;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use uuid::Uuid;

use crate::pace::Pace;

use super::{Command, Peer, Shared, Store, platform};

struct Queue {
    above: HashMap<Uuid, Vec<Uuid>>,
    below: HashMap<Uuid, usize>,
    unkept: HashSet<Uuid>,
    peer: Option<Arc<Peer<Store>>>,
    shared: Arc<Mutex<Shared>>,
    finished: UnboundedSender<()>,
}

/// Takes blocks to keep and send, in the loop or in the lane beside it.
#[derive(Clone)]
pub(super) struct Adding(Rc<RefCell<Queue>>);

pub(super) struct Uploads {
    queue: Rc<RefCell<Queue>>,
    finishing: UnboundedReceiver<()>,
    deferred: VecDeque<Command>,
}

impl Uploads {
    pub(super) fn new(shared: &Arc<Mutex<Shared>>) -> Self {
        let (finished, finishing) = unbounded_channel();
        Self {
            queue: Rc::new(RefCell::new(Queue {
                above: HashMap::new(),
                below: HashMap::new(),
                unkept: HashSet::new(),
                peer: None,
                shared: Arc::clone(shared),
                finished,
            })),
            finishing,
            deferred: VecDeque::new(),
        }
    }

    pub(super) fn connect(&mut self, peer: &Arc<Peer<Store>>) {
        self.queue.borrow_mut().peer = Some(Arc::clone(peer));
    }

    pub(super) fn adding(&self) -> Adding {
        Adding(Rc::clone(&self.queue))
    }

    /// Whether nothing is left that a stop would lose or cut short: with the line down (`up`),
    /// what is kept on this device waits there to be sent.
    pub(super) fn done(&self, up: bool) -> bool {
        self.is_empty() || (!up && self.queue.borrow().unkept.is_empty())
    }

    pub(super) fn is_empty(&self) -> bool {
        self.queue.borrow().above.is_empty() && self.deferred.is_empty()
    }

    pub(super) fn defer(&mut self, command: Command) -> Option<Command> {
        let needs = command.needs();
        let behind = self.deferred.iter().any(|earlier| {
            earlier
                .subject()
                .is_some_and(|subject| needs.contains(&subject))
        });
        if !behind && !self.waits(&command) {
            return Some(command);
        }
        self.deferred.push_back(command);
        None
    }

    /// Commands that wait for an upload: sent, but not yet carried out.
    pub(super) fn deferred(&self) -> usize {
        self.deferred.len()
    }

    /// Whether something the person made waits (`Command::makes`).
    pub(super) fn makes(&self) -> bool {
        self.deferred.iter().any(Command::makes)
    }

    pub(super) fn runnable(&mut self) -> Vec<Command> {
        let mut runnable = Vec::new();
        let mut waiting: HashSet<Uuid> = HashSet::new();
        for command in std::mem::take(&mut self.deferred) {
            let behind = command.needs().iter().any(|block| waiting.contains(block));
            match behind || self.waits(&command) {
                true => {
                    waiting.extend(command.subject());
                    self.deferred.push_back(command);
                }
                false => runnable.push(command),
            }
        }
        runnable
    }

    fn waits(&self, command: &Command) -> bool {
        let queue = self.queue.borrow();
        command
            .needs()
            .iter()
            .any(|block| queue.above.contains_key(block))
            || command
                .rekeys()
                .is_some_and(|block| queue.below.get(&block).is_some_and(|count| *count > 0))
    }

    pub(super) async fn next(&mut self) {
        if self.finishing.recv().await.is_none() {
            std::future::pending::<()>().await;
        }
    }
}

impl Adding {
    /// Keeps `blocks` and sends them. `reply` hears the first once they are kept, or why none of
    /// them is, which the person is told where there is none.
    pub(super) fn add(
        self,
        blocks: Vec<(SavedBlock, BlockParent)>,
        reply: Option<super::CopyReply>,
    ) {
        let peer = {
            let mut queue = self.0.borrow_mut();
            let ids: Vec<Uuid> = blocks.iter().map(|(block, _)| block.id).collect();
            for (block, parent) in &blocks {
                let above = match block.parent {
                    Some(position) => {
                        let mut above = queue.above[&ids[position]].clone();
                        above.push(ids[position]);
                        above
                    }
                    None => parent.block().into_iter().collect(),
                };
                for held in &above {
                    *queue.below.entry(*held).or_default() += 1;
                }
                queue.above.insert(block.id, above);
                queue.unkept.insert(block.id);
            }
            queue.report();
            queue.peer.clone()
        };
        let Some(peer) = peer else {
            return;
        };
        let queue = self.0;
        platform::spawn_local(async move {
            let shared = Arc::clone(&queue.borrow().shared);
            let (sender, mut receiver) = unbounded_channel();
            let uploading = {
                let queue = Rc::clone(&queue);
                let peer = Arc::clone(&peer);
                async move {
                    let (failed, pace) = (sender.clone(), Pace::new());
                    let mut why = None;
                    let queued = peer
                        .queue_import(
                            &blocks,
                            |block, imported| {
                                // The rest fail with the first (`Peer::queue_import`).
                                let quiet = reply.is_some() || why.is_some();
                                if let Err(error) = &imported {
                                    why.get_or_insert_with(|| crate::why(error));
                                }
                                let _ = failed.send((block, imported, quiet));
                            },
                            async || pace.pause().await,
                        )
                        .await;
                    queue.borrow_mut().kept(&blocks);
                    if let Some(reply) = reply {
                        let (top, _) = &blocks[0];
                        reply.send(match why {
                            None => Ok((top.id, top.block_type)),
                            Some(why) => Err(format!("{}.", super::sentence(&why))),
                        });
                        crate::changes::wake();
                    }
                    peer.upload_import(queued, move |block, imported| {
                        // Kept, the outbox sends it once it can.
                        let waits = matches!(imported, Err(ClientError::Disconnected(_)));
                        let _ = sender.send((block, imported, waits));
                    })
                    .await;
                }
            };
            let settling = async {
                while let Some((block, imported, quiet)) = receiver.recv().await {
                    super::imported(&peer, &shared, block, imported, quiet).await;
                    queue.borrow_mut().finish(block);
                    crate::changes::wake();
                }
            };
            futures_util::future::join(uploading, settling).await;
        });
    }
}

impl Queue {
    fn kept(&mut self, blocks: &[(SavedBlock, BlockParent)]) {
        for (block, _) in blocks {
            self.unkept.remove(&block.id);
        }
        self.report();
        let _ = self.finished.send(());
    }

    fn finish(&mut self, block: Uuid) {
        let Some(above) = self.above.remove(&block) else {
            return;
        };
        for held in above {
            if let Some(count) = self.below.get_mut(&held) {
                *count -= 1;
                if *count == 0 {
                    self.below.remove(&held);
                }
            }
        }
        self.shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .staged
            .remove(&block);
        self.report();
        let _ = self.finished.send(());
    }

    fn report(&self) {
        let mut shared = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        shared.uploading = self.above.len();
        shared.importing = self.unkept.len();
    }
}

#[cfg(test)]
mod tests;
