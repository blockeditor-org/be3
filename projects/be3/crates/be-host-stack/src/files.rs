//! What goes into a block from a file and out of one into a file.

use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, PoisonError},
};

use be_block_client::ClientError;
use be_block_graph::BlockParent;
use be_block_type_host::{DroppedChunk, Modules, transfer};
use be_lib_parts::PartRef;
use be_sdk_api::SavedFile;
use uuid::Uuid;

use crate::{
    Request,
    calls::{After, LoopAsk, from_loop, in_loop},
    version::Here,
    worker::stored,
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
            return Err("The import was canceled.".to_owned());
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

/// Makes a copy of `source`, with everything under it, under `parent`, answered as
/// `import_block_file` is.
pub fn import_copy(
    source: Uuid,
    parent: BlockParent,
    created_by: Option<String>,
    wanted: impl Fn() -> bool + Send + 'static,
) -> impl Request<Result<(Uuid, Uuid), String>> {
    made(export(source), wanted, move |file| {
        crate::import(&file.data, parent, created_by.as_deref())
    })
}

/// `block` with everything under it, as a block file.
pub fn export(block: Uuid) -> impl Request<Result<SavedFile, String>> {
    // It reads a whole tree from the server.
    let ask = LoopAsk {
        after: After::Outbox,
        ..LoopAsk::on("export", block)
    };
    in_loop(ask, async move |mut here| {
        // At once, before asking the server for anything: what it holds is not to be had yet.
        if here.replicas.not_yet(block) {
            return Err(ClientError::NotYet(block).to_string());
        }
        let peer = here.peer;
        let blocks = transfer::collect(peer, block, crate::apps::exported_whole, &mut here)
            .await
            .map_err(|error| error.to_string())?;
        let name = blocks[0].metadata.name().unwrap_or_default();
        Ok(SavedFile {
            name: be_block_client::transfer::file_name(&name),
            mime_type: be_block_client::transfer::MIME_TYPE.to_owned(),
            data: be_block_client::transfer::encode(blocks),
        })
    })
}

/// What an export reads beside what is stored: the replicas the host holds open, and the
/// metadata the graph derived.
impl transfer::Open for Here<'_> {
    fn modules(&mut self) -> &mut Modules {
        &mut self.replicas.modules
    }

    fn content(&mut self, block: Uuid) -> Pin<Box<dyn Future<Output = Option<Vec<u8>>> + '_>> {
        Box::pin(async move {
            match self.replicas.is_open(block) {
                true => self.replicas.content((self.peer, self.shared), block).await,
                false => None,
            }
        })
    }

    fn not_yet(&self, block: Uuid) -> bool {
        self.replicas.not_yet(block)
    }

    fn derived(&self, block: Uuid) -> Option<be_block_content::Entries> {
        self.shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .graph
            .get(block)
            .map(|node| node.metadata.derived.clone())
    }
}

/// What `block` holds, as the plain file its type writes it as.
pub fn plain_file(block: Uuid) -> impl Request<Result<SavedFile, String>> {
    let ask = LoopAsk {
        after: After::Lane,
        ..LoopAsk::on("plain file", block)
    };
    in_loop(ask, async move |mut here| {
        let (content_type, name) = here
            .shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .graph
            .get(block)
            .map(|node| (node.content_type, node.metadata.name().unwrap_or_default()))
            .ok_or("This block isn't known yet.")?;
        let not_yet = || ClientError::NotYet(block).to_string();
        if here.replicas.not_yet(block) {
            return Err(not_yet());
        }
        let content = transfer::Open::content(&mut here, block).await;
        if content.is_none() && here.replicas.not_yet(block) {
            return Err(not_yet());
        }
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
