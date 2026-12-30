//! What goes into a block from a file and out of one into a file.

use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex, OnceLock, PoisonError},
    time::Duration,
};

use be_block_client::{ClientError, Peer};
use be_block_content::Misread;
use be_block_graph::BlockParent;
use be_block_type_host::{
    DroppedChunk,
    transfer::{self, Asked, Collected, For, NotCollected},
};
use be_lib_parts::PartRef;
use be_sdk_api::SavedFile;
use be_sdk_type_api::Description;
use futures_util::{FutureExt, future::Shared};
use tokio::sync::oneshot;
use uuid::Uuid;

use crate::{
    Request,
    calls::{After, Ask, At, LoopAsk, Unmade, call, from_loop, in_loop},
    replies::{Reply, STOPPED},
    version::{Here, LoopCalls},
    worker::{Store, named_block, sentence, stored},
};

/// Writes the next chunk of a file dropped on an editor of `block`, which `writer` numbers,
/// into a part of the block, pinned while the block's replica is open: answered once it is
/// sealed, for the `last` with the part (`Replicas::write_dropped`).
pub fn store_dropped(
    block: Uuid,
    writer: u64,
    chunk: Vec<u8>,
    last: bool,
) -> impl Request<Result<Option<PartRef>, String>> {
    let ask = LoopAsk::on("store dropped", block);
    from_loop(ask, async move |here, reply| {
        let chunk = DroppedChunk {
            bytes: chunk,
            last,
            answer: Box::new(move |written| {
                reply.send(written);
                crate::changes::wake();
            }),
        };
        here.replicas.write_dropped(here.peer, block, writer, chunk);
    })
}

/// The part `stored` names, as be-sdk-api's `StoredFile` does.
fn part_of(stored: &[u8]) -> Result<PartRef, String> {
    be_sdk_api::ops::decode(stored).ok_or_else(|| "the stored file names no part".to_owned())
}

const CANCELED: &str = "The import was canceled.";

/// What `read` answers, given to `make` to make blocks of: only in the organization it was asked in,
/// and only while what asked still wants them (`wanted`).
fn made<T, U>(
    read: impl Request<Result<T, String>>,
    wanted: impl Fn() -> bool + Send + 'static,
    make: impl FnOnce(T) -> Result<U, String>,
) -> impl Future<Output = Result<U, String>> {
    let open = || crate::account().zip(crate::running_organization());
    let asked_in = open();
    async move {
        let read = read.await?;
        if asked_in != open() {
            return Err("The organization was closed before the import was done.".to_owned());
        }
        if !wanted() {
            return Err(CANCELED.to_owned());
        }
        make(read)
    }
}

/// Makes `block`, under `parent`, of `kind`, which must take it, or without one of the type that
/// takes a file named `name`, one stored for an editor (`store_dropped`) as `stored`, named after
/// the file. Its content reuses the part where its type keeps a file's bytes in the store, so a
/// large file is never read whole here. `created_by` is the app that asked (`CREATED_BY`). Answers
/// the block's type, or why none was made (`made`).
pub fn import_stored(
    block: Uuid,
    (name, stored): (String, Vec<u8>),
    kind: Option<Uuid>,
    parent: BlockParent,
    created_by: Option<String>,
    wanted: impl Fn() -> bool + Send + 'static,
) -> impl Request<Result<Uuid, String>> {
    let mut metadata = be_block_content::BlockMetadata::named(&name);
    metadata.put(&be_block_content::CREATED_BY, created_by.as_ref());
    // It may read the part from the server.
    let ask = LoopAsk {
        after: After::Lane,
        ..LoopAsk::of("of stored file")
    };
    let content = in_loop(ask, async move |here| {
        let ctx = (here.peer, here.shared);
        let part = part_of(&stored)?;
        here.replicas.of_stored_file(ctx, &name, part, kind).await
    });
    made(content, wanted, move |(content_type, content)| {
        crate::create(block, content_type, parent, metadata, Some(content), false);
        Ok(content_type)
    })
}

/// Brings in, under `parent`, the blocks of a block file stored as `import_stored` takes one,
/// which is read whole to parse. Answers the top one and its type, or why none was made (`made`).
pub fn import_block_file(
    stored: Vec<u8>,
    parent: BlockParent,
    created_by: Option<String>,
    wanted: impl Fn() -> bool + Send + 'static,
) -> impl Request<Result<(Uuid, Uuid), String>> {
    // Read beside the loop, as the part may have to come from the server.
    let file = from_loop(LoopAsk::of("read stored"), async move |here, reply| {
        let peer = Arc::clone(here.peer);
        here.tasks.spawn(async move {
            let read = async {
                let part = part_of(&stored)?;
                let read = peer.read_part(part, 0, part.length()).await;
                read.map_err(|error| error.to_string())
            };
            reply.send(read.await);
        });
    });
    made(file, wanted, move |file| {
        crate::import(&file, parent, created_by.as_deref())
    })
}

/// Makes a copy of `source`, with everything in it and what goes only whole with it
/// (`apps::exported_whole`), under `parent`, answered as `import_block_file` is, once all of it is
/// kept on this device. The person is told of one that takes longer than `COPYING_GRACE`.
pub fn import_copy(
    source: Uuid,
    parent: BlockParent,
    created_by: Option<String>,
    wanted: impl Fn() -> bool + Send + 'static,
) -> impl Request<Result<(Uuid, Uuid), String>> {
    let whole = crate::apps::exported_whole;
    copy(source, parent, whole, created_by, wanted)
}

/// `block` and everything in it copied into `container`, which is to name it in the place of
/// `block`: without what `block` goes only whole with, whose place is not there.
pub fn copy_alone(block: Uuid, container: Uuid) -> Copying {
    let copied = copy(
        block,
        BlockParent::Block(container),
        |_| false,
        None,
        || true,
    );
    let copied: Pin<Box<dyn Request<_>>> = Box::pin(copied);
    Copying(copied.shared())
}

/// What `copy_alone` came to, none while it goes on. Polled on a frame.
#[derive(Clone)]
pub struct Copying(Shared<Pin<Box<dyn Request<Result<(Uuid, Uuid), String>>>>>);

impl Copying {
    pub fn answer(&self) -> Option<Result<(Uuid, Uuid), String>> {
        self.0.clone().now_or_never()
    }
}

fn copy(
    source: Uuid,
    parent: BlockParent,
    whole: fn(Uuid) -> bool,
    created_by: Option<String>,
    wanted: impl Fn() -> bool + Send + 'static,
) -> impl Request<Result<(Uuid, Uuid), String>> {
    let told = tell_of_copy(source);
    let copied = call(Ask::tree("copy", source), async move |at: At| {
        let collected = collected(&at, source, whole, For::Copy).await;
        let Collected { blocks, unseen } = collected.map_err(|error| {
            eprintln!("be-host: a block was not copied: {error}");
            Unmade::Refused(not_copied(&error))
        })?;
        if !wanted() {
            return Err(Unmade::Refused(CANCELED.to_owned()));
        }
        let author = at.peer.account();
        let blocks = crate::placed(blocks, parent, author, created_by.as_deref());
        let copy = (blocks[0].0.id, blocks[0].0.block_type);
        let (kept, keeping) = oneshot::channel();
        at.uploads.clone().add(blocks, Some(kept));
        let kept = keeping.await;
        kept.unwrap_or_else(|_| Err(STOPPED.to_owned()))
            .map_err(Unmade::Refused)?;
        if unseen {
            let named = named_block(&at.peer, source);
            crate::worker::refused(format!(
                "The copy of {named} still links to some of the original, which you can't open."
            ));
        }
        Ok(copy)
    });
    async move {
        let copied = copied.await;
        drop(told);
        copied
    }
}

/// How long a copy may take before the person is told of it: as long as what loads may before it
/// says so (beui's `LOADING_GRACE`).
const COPYING_GRACE: Duration = Duration::from_millis(250);

/// Tells the person that `source` is being copied, once that took `COPYING_GRACE`, until what it
/// answers is dropped.
fn tell_of_copy(source: Uuid) -> Arc<Told> {
    let told = Arc::new(Told::default());
    let late = Arc::downgrade(&told);
    let ask = LoopAsk::of("tell of a copy");
    drop(from_loop(
        ask,
        async move |here, _: Reply<Result<(), String>>| {
            let named = named_block(here.peer, source);
            let clock = here.peer.connection().clock().clone();
            here.tasks.spawn(async move {
                clock.sleep(COPYING_GRACE).await;
                crate::seen::hold_answer(Box::new(move || {
                    if let Some(told) = late.upgrade() {
                        let notice = be_host_base::notices::tell(format!("Copying {named}…"));
                        let _ = told.0.set(notice);
                    }
                }));
                crate::changes::wake();
            });
        },
    ));
    told
}

/// The notice that a copy is under way, once there is one, let go of with it.
#[derive(Default)]
struct Told(OnceLock<u64>);

impl Drop for Told {
    fn drop(&mut self) {
        if let Some(notice) = self.0.get() {
            be_host_base::notices::dismiss(*notice);
        }
    }
}

/// Why a block and what is in it was not copied, for the person.
fn not_copied(error: &NotCollected) -> String {
    match error {
        NotCollected::OwnerOnly => {
            "Only you can see some of it, which a copy wouldn't keep.".to_owned()
        }
        NotCollected::Unread(Misread::Newer) => "A newer version of be-host changed some of it. \
             Update this device, then try again."
            .to_owned(),
        NotCollected::Unread(Misread::Damaged) => {
            "Some of it is damaged on this device.".to_owned()
        }
        NotCollected::Moving => "It kept changing while it was being copied. Try again.".to_owned(),
        NotCollected::Failed(error) => format!("{}.", sentence(&crate::why(error))),
    }
}

/// `block` with everything under it, as a block file.
pub fn export(block: Uuid) -> impl Request<Result<SavedFile, String>> {
    call(Ask::tree("export", block), async move |at: At| {
        let whole = crate::apps::exported_whole;
        let collected = collected(&at, block, whole, For::File).await;
        let Collected { blocks, .. } =
            collected.map_err(|error| Unmade::Refused(error.to_string()))?;
        let name = blocks[0].metadata.name().unwrap_or_default();
        Ok(SavedFile {
            name: be_block_client::transfer::file_name(&name),
            mime_type: be_block_client::transfer::MIME_TYPE.to_owned(),
            data: be_block_client::transfer::encode(blocks),
        })
    })
}

/// `block` and what is in it (`transfer::collect`), read beside the loop as a version command reads
/// a tree: the open replicas are sealed first, so one that closes meanwhile is read with all it
/// held, and what this device made is sent.
async fn collected(
    at: &At,
    block: Uuid,
    whole: fn(Uuid) -> bool,
    collected_for: For,
) -> Result<Collected, NotCollected> {
    let sealed = at.loops.call(move |replicas, ctx| {
        Box::pin(async move {
            // At once, before asking the server for anything: what it holds is not to be had yet.
            if replicas.not_yet(block) {
                return Err(ClientError::NotYet(block));
            }
            replicas.seal_all(ctx).await;
            Ok(())
        })
    });
    sealed.await.map_err(ClientError::Disconnected)??;
    at.tasks.sent(&at.peer, &at.shared, None).await;
    let mut open = Exporting(&at.loops);
    transfer::collect(&at.peer, block, whole, collected_for, &mut open).await
}

/// `block`'s content as its open replica has it, if one is.
async fn held(
    replicas: &mut crate::replicas::Replicas,
    ctx: (&Arc<Peer<Store>>, &Arc<Mutex<crate::worker::Shared>>),
    block: Uuid,
) -> Result<Option<Vec<u8>>, ClientError> {
    // Not asked at all when not to be had, and checked again after, as it may find out only as it
    // is asked.
    let content = match replicas.is_open(block) && !replicas.not_yet(block) {
        true => replicas.content(ctx, block).await,
        false => None,
    };
    match content.is_none() && replicas.not_yet(block) {
        true => Err(ClientError::NotYet(block)),
        false => Ok(content),
    }
}

/// What a copy or an export reads beside what is stored: the replicas the host holds open, through
/// the loop.
struct Exporting<'a>(&'a LoopCalls);

impl transfer::Open for Exporting<'_> {
    fn logged(&mut self, content_type: Uuid) -> Asked<'_, bool> {
        let kind = self.0.call(move |replicas, _| {
            Box::pin(async move { replicas.modules.kind(content_type).await })
        });
        Box::pin(async move { kind.await.ok().flatten().is_some_and(|kind| kind.log) })
    }

    fn content(&mut self, block: Uuid) -> Asked<'_, Result<Option<Vec<u8>>, ClientError>> {
        let content = (self.0).call(move |replicas, ctx| Box::pin(held(replicas, ctx, block)));
        Box::pin(async move { content.await.map_err(ClientError::Disconnected)? })
    }

    fn readable<'a, S: be_block_store::ObjectStore>(
        &'a mut self,
        _: &'a Peer<S>,
        read: be_block_client::BlockRead,
    ) -> Asked<'a, Result<Option<Vec<u8>>, ClientError>> {
        let content = self.0.call(move |replicas, (peer, _)| {
            Box::pin(async move { replicas.modules.readable(peer, read).await })
        });
        Box::pin(async move { content.await.map_err(ClientError::Disconnected)? })
    }

    fn describe(
        &mut self,
        content_type: Uuid,
        content: Vec<u8>,
        organization: Uuid,
    ) -> Asked<'_, Option<Description>> {
        let described = self.0.call(move |replicas, _| {
            Box::pin(async move {
                let described = (replicas.modules).describe(content_type, &content, organization);
                described.await.ok()
            })
        });
        Box::pin(async move { described.await.ok().flatten() })
    }
}

/// What `block` holds, as the plain file its type writes it as.
pub fn plain_file(block: Uuid) -> impl Request<Result<SavedFile, String>> {
    let ask = LoopAsk {
        after: After::Lane,
        ..LoopAsk::on("plain file", block)
    };
    in_loop(ask, async move |here| {
        let (content_type, name) = here
            .shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .graph
            .get(block)
            .map(|node| (node.content_type, node.metadata.name().unwrap_or_default()))
            .ok_or("This block isn't known yet.")?;
        let content = held(here.replicas, (here.peer, here.shared), block)
            .await
            .map_err(|error| error.to_string())?;
        let content = match content {
            Some(content) => Some(content),
            None => stored(here.peer, block)
                .await
                .map_err(|error| error.to_string())?,
        };
        let content = match content {
            Some(content) => content,
            None => here
                .replicas
                .modules
                .kind(content_type)
                .await
                .map(|kind| kind.blank)
                .ok_or("This block's type isn't known.")?,
        };
        as_file(here, content_type, content, &name).await
    })
}

/// `content` of `content_type` as the plain file its type writes it as, named after `name` when
/// the file names nothing itself: what `plain_file` reads for a block that holds it.
pub fn file_of_content(
    content_type: Uuid,
    content: Vec<u8>,
    name: String,
) -> impl Request<Result<SavedFile, String>> {
    in_loop(LoopAsk::of("file of content"), async move |here| {
        as_file(here, content_type, content, &name).await
    })
}

async fn as_file(
    here: Here<'_>,
    content_type: Uuid,
    content: Vec<u8>,
    name: &str,
) -> Result<SavedFile, String> {
    let file = here
        .replicas
        .to_file((here.peer, here.shared), content_type, content)
        .await?
        .ok_or("This block has no plain-file form.")?;
    let named = || be_block_content::plain::export_name(name, &file.extension);
    Ok(SavedFile {
        name: file.name.unwrap_or_else(named),
        mime_type: file.media_type,
        data: file.bytes,
    })
}
