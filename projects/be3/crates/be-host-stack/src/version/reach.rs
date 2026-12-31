//! How version control reaches the open replicas and the type modules, which the worker's loop
//! owns: directly while a status is computed in the loop, and through the loop (`LoopCalls`)
//! while a version command, a copy or an export runs in the lane beside it (projects/be3/guides/blocks/host.md, Commands that
//! need the server). Each call through the loop is short, a module's answer or a replica's
//! head; what waits on the server stays in the lane.

use std::{future::Future, pin::Pin, sync::Arc};

use be_block_client::{ClientError, Peer};
use be_block_commit::CommitId;
use be_block_type_host::{Merged, UNANSWERED};
use be_lib_parts::Manifest;
use be_sdk_type_api::{Change, ClientId, Description};
use std::sync::Mutex;
use tokio::sync::{mpsc::UnboundedSender, oneshot};
use uuid::Uuid;

use super::with_graph;
use crate::{
    replicas::Replicas,
    worker::{Shared, Store, Tasks},
};

pub(crate) type Ctx<'a> = (&'a Arc<Peer<Store>>, &'a Arc<Mutex<Shared>>);

/// What work reaches in the worker's loop.
pub(crate) struct Here<'a> {
    pub(crate) peer: &'a Arc<Peer<Store>>,
    pub(crate) replicas: &'a mut Replicas,
    pub(crate) shared: &'a Arc<Mutex<Shared>>,
    /// For what goes on beside the loop, which enters it again through them.
    pub(crate) loops: &'a LoopCalls,
}

/// Work for the loop to do with its replicas, handed over by the lane.
pub(crate) type LoopCall =
    Box<dyn for<'a> FnOnce(Here<'a>) -> Pin<Box<dyn Future<Output = ()> + 'a>>>;

/// Hands calls to the worker's loop, which runs each when it next wakes, and spawns tasks beside it
/// and waits on the outbox's drains as the loop's tasks do.
#[derive(Clone)]
pub(crate) struct LoopCalls {
    pub(crate) calls: UnboundedSender<LoopCall>,
    pub(crate) tasks: Tasks,
}

impl LoopCalls {
    pub(crate) async fn call<T: 'static>(
        &self,
        work: impl for<'a> FnOnce(&'a mut Replicas, Ctx<'a>) -> Pin<Box<dyn Future<Output = T> + 'a>>
        + 'static,
    ) -> Result<T, String> {
        let (answer, answered) = oneshot::channel();
        let call: LoopCall = Box::new(move |here: Here<'_>| {
            Box::pin(async move {
                let _ = answer.send(work(here.replicas, (here.peer, here.shared)).await);
            })
        });
        self.calls
            .send(call)
            .map_err(|_| "The block store stopped.".to_owned())?;
        crate::changes::wake();
        answered
            .await
            .map_err(|_| "The block store stopped.".to_owned())
    }
}

pub(crate) enum Reach<'a> {
    /// In the loop, which owns the replicas.
    Here(&'a mut Replicas),
    /// In the lane: through the loop.
    Loop(&'a LoopCalls),
}

impl Reach<'_> {
    pub(crate) async fn apply(
        &mut self,
        ctx: Ctx<'_>,
        content_type: Uuid,
        bytes: Option<Vec<u8>>,
        client: ClientId,
        change: Change,
    ) -> Result<Option<Vec<u8>>, String> {
        match self {
            Reach::Here(replicas) => {
                replicas
                    .apply(ctx, content_type, bytes, client, change)
                    .await
            }
            Reach::Loop(calls) => calls
                .call(move |replicas, ctx| {
                    Box::pin(replicas.apply(ctx, content_type, bytes, client, change))
                })
                .await
                .and_then(|answer| answer),
        }
    }

    pub(crate) async fn describe(
        &mut self,
        ctx: Ctx<'_>,
        content_type: Uuid,
        bytes: &[u8],
    ) -> Option<Description> {
        match self {
            Reach::Here(replicas) => replicas.describe(ctx, content_type, bytes).await,
            Reach::Loop(calls) => {
                let bytes = bytes.to_vec();
                calls
                    .call(move |replicas, ctx| {
                        Box::pin(async move { replicas.describe(ctx, content_type, &bytes).await })
                    })
                    .await
                    .ok()
                    .flatten()
            }
        }
    }

    /// Merges three sides of a block's content. Through the loop, the sides are read from the
    /// server here first, so the loop finds them on the device.
    pub(crate) async fn merge(
        &mut self,
        ctx: Ctx<'_>,
        content_type: Uuid,
        sides: [Option<&Manifest>; 3],
    ) -> Result<Option<Merged>, ClientError> {
        match self {
            Reach::Here(replicas) => replicas.merge(ctx, content_type, sides).await,
            Reach::Loop(calls) => {
                for side in sides.into_iter().flatten() {
                    ctx.0.read_manifest(side).await?;
                }
                let sides = sides.map(|side| side.cloned());
                calls
                    .call(move |replicas, ctx| {
                        Box::pin(async move {
                            replicas
                                .merge(ctx, content_type, sides.each_ref().map(Option::as_ref))
                                .await
                        })
                    })
                    .await
                    .map_err(ClientError::Disconnected)?
            }
        }
    }

    pub(crate) async fn open(
        &mut self,
        ctx: Ctx<'_>,
        block: Uuid,
        content_type: Uuid,
        reader: bool,
    ) {
        match self {
            // A repository that does not open is recorded as it gives up (`Host::record`), and
            // nothing here waits on it.
            Reach::Here(replicas) => {
                let _ = replicas.open(ctx, block, content_type, reader).await;
            }
            Reach::Loop(calls) => {
                let _ = calls
                    .call(move |replicas, ctx| {
                        Box::pin(replicas.open(ctx, block, content_type, reader))
                    })
                    .await;
            }
        }
    }

    /// Has every open block seal what it owes, and waits until all have.
    pub(crate) async fn seal_all(&mut self) {
        match self {
            Reach::Here(replicas) => replicas.seal_all().await,
            Reach::Loop(calls) => {
                let sealing = calls
                    .call(move |replicas, _| Box::pin(std::future::ready(replicas.seal_all())));
                if let Ok(sealed) = sealing.await {
                    sealed.await;
                }
            }
        }
    }

    /// Waits for what this device made of `block`, its content included, to be sent: in the
    /// lane, through a drain of the outbox; in the loop there is nothing to wait on, as nothing
    /// there writes a block.
    pub(crate) async fn content_sent(&mut self, ctx: Ctx<'_>, block: Uuid) {
        if let Reach::Loop(calls) = self {
            calls.tasks.content_sent(ctx.0, ctx.1, block).await;
        }
    }

    /// Refused while a block open in `checkout` is `Replicas::in_doubt`: a change saved then
    /// would lack that edit.
    pub(crate) async fn answered(&mut self, ctx: Ctx<'_>, checkout: Uuid) -> Result<(), String> {
        let answered = move |replicas: &Replicas, shared: &Arc<Mutex<Shared>>| {
            let mut doubtful = replicas.open_blocks();
            doubtful.retain(|block| replicas.in_doubt(*block));
            let within =
                |block: &Uuid| with_graph(shared, |graph| graph.is_within(*block, checkout));
            match doubtful.iter().any(within) {
                true => Err(UNANSWERED.to_owned()),
                false => Ok(()),
            }
        };
        match self {
            Reach::Here(replicas) => answered(replicas, ctx.1),
            Reach::Loop(calls) => {
                calls
                    .call(move |replicas, ctx| {
                        Box::pin(std::future::ready(answered(replicas, ctx.1)))
                    })
                    .await?
            }
        }
    }

    /// Moves an open replica to a head this device published.
    pub(crate) async fn moved_here(&mut self, block: Uuid, head: CommitId) {
        match self {
            Reach::Here(replicas) => replicas.moved_here(block, head),
            Reach::Loop(calls) => {
                let _ = calls
                    .call(move |replicas, _| {
                        replicas.moved_here(block, head);
                        Box::pin(std::future::ready(()))
                    })
                    .await;
            }
        }
    }
}
