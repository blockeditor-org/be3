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
    CLAIMED_BYTES, DroppedChunk,
    transfer::{self, Asked, Collected, For, NotCollected},
};
use be_lib_parts::{PartRef, WrittenContent};
use be_sdk_api::SavedFile;
use be_sdk_type_api::{Change, Description, FileChange};
use futures_util::{FutureExt, future::Shared};
use tokio::sync::oneshot;
use uuid::Uuid;

use crate::{
    Request,
    calls::{Ask, At, LoopAsk, Unmade, call, from_loop, in_loop},
    replicas::Replicas,
    replies::{Reply, STOPPED},
    version::{Ctx, LoopCalls},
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

/// Whether the organization open now, of the same account, still is.
pub(crate) fn same_organization() -> impl Fn() -> bool {
    let open = || crate::account().zip(crate::running_organization());
    let asked_in = open();
    move || asked_in == open()
}

const CANCELED: &str = "The import was canceled.";

/// What `read` answers, given to `make` to make blocks of: only in the organization it was asked in,
/// and only while what asked still wants them (`wanted`).
fn made<T, U>(
    read: impl Request<Result<T, String>>,
    wanted: impl Fn() -> bool + Send + 'static,
    make: impl FnOnce(T) -> Result<U, String>,
) -> impl Future<Output = Result<U, String>> {
    let open = same_organization();
    async move {
        // Asked first: one that closed before it was read says only that nothing answered.
        let read = read.await;
        if !open() {
            return Err("The organization was closed before the import was done.".to_owned());
        }
        let read = read?;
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
    // Read beside the loop, as the part may have to come from the server.
    let content = from_loop(LoopAsk::of("of stored file"), async move |here, reply| {
        let (peer, loops) = (Arc::clone(here.peer), here.loops.clone());
        here.loops.tasks.spawn(async move {
            reply.send(of_stored(&peer, &loops, name, &stored, kind).await);
            crate::changes::wake();
        });
    });
    made(content, wanted, move |(content_type, content)| {
        crate::create(block, content_type, parent, metadata, Some(content), false);
        Ok(content_type)
    })
}

/// The type that takes the file `stored` names, and the block's first content made of it
/// (`Replicas::of_stored_file`), of the whole file where the type keeps no part of it.
async fn of_stored(
    peer: &Peer<Store>,
    loops: &LoopCalls,
    name: String,
    stored: &[u8],
    kind: Option<Uuid>,
) -> Result<(Uuid, WrittenContent), String> {
    let part = part_of(stored)?;
    let read = async |length| {
        let read = peer.read_part(part, 0, length).await;
        read.map_err(|error| error.to_string())
    };
    let first = read(part.length().min(CLAIMED_BYTES as u64)).await?;
    let named = name.clone();
    let taken = loops.call(move |replicas, ctx| {
        Box::pin(async move {
            let taken = replicas.of_stored_file(ctx, &named, &first, part, kind);
            taken.await
        })
    });
    let (content_type, content) = taken.await??;
    if let Some(content) = content {
        return Ok((content_type, content));
    }
    let change = Change::FromFile(FileChange {
        name: name.clone(),
        bytes: read(part.length()).await?,
    });
    let made = loops
        .call(move |replicas, ctx| Box::pin(replicas.apply(ctx, content_type, None, 0, change)));
    let content = made.await??;
    let content = content.ok_or_else(|| format!("{name} has no block form."))?;
    Ok((content_type, WrittenContent::whole(content)))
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
        here.loops.tasks.spawn(async move {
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
    let wanted = move |_: &At| match wanted() {
        true => Ok(()),
        false => Err(CANCELED),
    };
    copy(source, parent, whole, created_by, wanted)
}

/// `block` and everything in it copied into `container`, which is to name it in the place of
/// `block`: without what `block` goes only whole with, whose place is not there.
pub fn copy_alone(block: Uuid, container: Uuid) -> Copying {
    // Once the stack stops, nobody is left to name it there.
    let wanted = |at: &At| {
        let shared = at.shared.lock().unwrap_or_else(PoisonError::into_inner);
        match shared.stopping {
            true => Err(STOPPED),
            false => Ok(()),
        }
    };
    let into = BlockParent::Block(container);
    let copied = copy(block, into, |_| false, None, wanted);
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
    wanted: impl FnOnce(&At) -> Result<(), &'static str> + Send + 'static,
) -> impl Request<Result<(Uuid, Uuid), String>> {
    let told = tell_of_copy(source);
    let copied = call(Ask::tree("copy", source), async move |at: At| {
        let collected = collected(&at, source, whole, For::Copy).await;
        let Collected { blocks, unseen } = collected.map_err(|error| {
            eprintln!("be-host: a block was not copied: {error}");
            Unmade::Refused(not_copied(&error))
        })?;
        wanted(&at).map_err(|why| Unmade::Refused(why.to_owned()))?;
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
            here.loops.tasks.spawn(async move {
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
    let sealed = at.loops.call(move |replicas, _| {
        // At once, before asking the server for anything: what it holds is not to be had yet.
        let sealed = match replicas.not_yet(block) {
            true => Err(ClientError::NotYet(block)),
            false => Ok(replicas.seal_all()),
        };
        Box::pin(std::future::ready(sealed))
    });
    sealed.await.map_err(ClientError::Disconnected)??.await;
    at.tasks.sent(&at.peer, &at.shared, None).await;
    let mut open = Exporting(&at.loops);
    transfer::collect(&at.peer, block, whole, collected_for, &mut open).await
}

/// `block`'s content as its open replica has it, if one is.
async fn held(
    replicas: &mut Replicas,
    ctx: Ctx<'_>,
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
    let ask = LoopAsk::on("plain file", block);
    from_loop(ask, async move |here, reply| {
        let (peer, shared) = (Arc::clone(here.peer), Arc::clone(here.shared));
        let loops = here.loops.clone();
        here.loops.tasks.spawn(async move {
            reply.send(plain(&peer, &shared, &loops, block).await);
            crate::changes::wake();
        });
    })
}

async fn plain(
    peer: &Peer<Store>,
    shared: &Mutex<crate::worker::Shared>,
    loops: &LoopCalls,
    block: Uuid,
) -> Result<SavedFile, String> {
    let (content_type, name) = shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .graph
        .get(block)
        .map(|node| (node.content_type, node.metadata.name().unwrap_or_default()))
        .ok_or("This block isn't known yet.")?;
    let said = |error: ClientError| error.to_string();
    let open = loops.call(move |replicas, ctx| Box::pin(held(replicas, ctx, block)));
    let content = match open.await?.map_err(said)? {
        Some(content) => Some(content),
        None => stored(peer, block).await.map_err(said)?,
    };
    let file = loops.call(move |replicas, ctx| {
        Box::pin(async move {
            let content = match content {
                Some(content) => content,
                None => (replicas.modules.kind(content_type).await)
                    .map(|kind| kind.blank)
                    .ok_or("This block's type isn't known.")?,
            };
            as_file(replicas, ctx, content_type, content, &name).await
        })
    });
    file.await?
}

/// `content` of `content_type` as the plain file its type writes it as, named after `name` when
/// the file names nothing itself: what `plain_file` reads for a block that holds it.
pub fn file_of_content(
    content_type: Uuid,
    content: Vec<u8>,
    name: String,
) -> impl Request<Result<SavedFile, String>> {
    in_loop(LoopAsk::of("file of content"), async move |here| {
        let ctx = (here.peer, here.shared);
        as_file(here.replicas, ctx, content_type, content, &name).await
    })
}

async fn as_file(
    replicas: &mut Replicas,
    ctx: Ctx<'_>,
    content_type: Uuid,
    content: Vec<u8>,
    name: &str,
) -> Result<SavedFile, String> {
    let file = replicas
        .to_file(ctx, content_type, content)
        .await?
        .ok_or("This block has no plain-file form.")?;
    let named = || be_block_content::plain::export_name(name, &file.extension);
    Ok(SavedFile {
        name: file.name.unwrap_or_else(named),
        mime_type: file.media_type,
        data: file.bytes,
    })
}
