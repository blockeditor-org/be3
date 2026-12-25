//! Thumbnails (projects/be3/guides/blocks/host.md, "Thumbnails"): a picture of a block, kept in a block of
//! `be_block_graph::THUMBNAIL_TYPE` under it that its `THUMBNAIL` metadata names, so showing a
//! folder again starts no editor. This reads a block's thumbnail and says whether it still
//! shows the block's content, and writes a new picture: the first into a new thumbnail block
//! that the block's metadata is then defined to name, later ones as that block's new content.
//! Drawing the picture is the host's (be-sdk-root's previews); this only keeps it.

/// A kept thumbnail is drawn at most `THUMBNAIL_PIXELS` along a side, which a host offers as a
/// picture (`MAX_PICTURE_SIDE`).
#[cfg(all(test, not(target_arch = "wasm32")))]
const _: () = assert!(be_block::THUMBNAIL_PIXELS <= be_wasm_sandbox_host::MAX_PICTURE_SIDE);

use std::sync::{Arc, Mutex, PoisonError};

use be_block::{MAX_THUMBNAIL_BYTES, ThumbnailContent, ThumbnailHeader};
use be_block_client::{Peer, Write};
use be_block_commit::CommitId;
use be_block_content::{BlockContent, BlockMetadata, THUMBNAIL, be_block_model::BlockRef};
use be_block_graph::{BlockParent, THUMBNAIL_TYPE};
use uuid::Uuid;

use super::{
    Shared,
    replicas::Replicas,
    worker::{Command, Store, Tasks},
};

/// What is asked of a block's thumbnail.
#[derive(Clone, Debug, be_wasm_schema::Schema)]
#[schema(unfrozen, closed)]
pub enum ThumbnailAsk {
    /// Its picture, if it has one, whether it still shows the block's content, and that
    /// content's `source` now, which a picture drawn from here on shows at least.
    Read,
    /// Keeps `picture` (PNG, `width` by `height`), which the editor of the app `app` drew of
    /// the block's content from `source` (as a read before the drawing began answered it, so
    /// edits made while it was drawn leave it stale rather than wrongly current), as the
    /// block's thumbnail.
    Write {
        source: Vec<u8>,
        app: String,
        width: u32,
        height: u32,
        picture: Vec<u8>,
    },
}

#[derive(Debug, be_wasm_schema::Schema)]
#[schema(unfrozen, closed)]
pub enum ThumbnailAnswer {
    Read(Result<Read, String>),
    Written(Result<(), String>),
}

/// What a read of a block's thumbnail answers.
#[derive(Clone, Debug, Default, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct Read {
    /// The block's head it was read at.
    pub head: Option<CommitId>,
    /// Its kept thumbnail, if it has one.
    pub kept: Option<Kept>,
    /// The content its head holds now, as a thumbnail's `source` names it: none for a block
    /// with no content, which no picture shows.
    pub source: Option<Vec<u8>>,
}

/// A block's thumbnail as it is kept.
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct Kept {
    pub header: ThumbnailHeader,
    /// The picture, as PNG.
    pub picture: Vec<u8>,
    /// Whether it shows the content the block's head holds now (its `source`, and each of its
    /// `nested` blocks'): one that does not is still shown while a new one is drawn.
    pub current: bool,
}

/// Why a thumbnail is not kept: the account may not read the block. One who may read it but
/// not edit it keeps the picture for this device alone (projects/be3/guides/blocks/host.md, "Thumbnails").
pub const MAY_NOT_READ: &str = "only someone who may read a block keeps a thumbnail of it";

/// Why a thumbnail is not written yet: the block is open with edits not saved, which a define
/// would land under; the picture shown meanwhile is the live one.
pub const BEING_EDITED: &str = "the block has edits not saved yet";

pub fn request(
    block: Uuid,
    request: ThumbnailAsk,
    reply: impl FnOnce(ThumbnailAnswer) + Send + 'static,
) {
    let refused = crate::replies::NO_STACK.to_owned();
    let refusal = match &request {
        ThumbnailAsk::Read => ThumbnailAnswer::Read(Err(refused)),
        ThumbnailAsk::Write { .. } => ThumbnailAnswer::Written(Err(refused)),
    };
    super::send(Command::Thumbnail {
        block,
        request,
        reply: crate::replies::expect_or(reply, move || refusal),
    });
}

/// Answers a read (`ThumbnailAsk::Read`), which needs only the peer, beside the loop.
pub(super) async fn read_only(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    request: ThumbnailAsk,
) -> ThumbnailAnswer {
    match request {
        ThumbnailAsk::Read => ThumbnailAnswer::Read(read(peer, shared, block).await),
        ThumbnailAsk::Write { .. } => {
            ThumbnailAnswer::Written(Err("a write is no read".to_owned()))
        }
    }
}

/// Answers any request in the loop: a write, which may define the block.
pub(super) async fn run(
    peer: &Arc<Peer<Store>>,
    replicas: &mut Replicas,
    shared: &Arc<Mutex<Shared>>,
    tasks: &Tasks,
    block: Uuid,
    request: ThumbnailAsk,
) -> ThumbnailAnswer {
    match request {
        ThumbnailAsk::Write {
            source,
            app,
            width,
            height,
            picture,
        } => {
            let header = ThumbnailHeader {
                source,
                nested: Vec::new(),
                app,
                width,
                height,
            };
            ThumbnailAnswer::Written(
                write(peer, replicas, shared, tasks, block, header, picture).await,
            )
        }
        read => read_only(peer, shared, block, read).await,
    }
}

/// The hash of the manifest root of `block`'s newest commit on this device (one waiting in the
/// outbox first, else the server's head): its content alone, which a rename or a define leaves
/// as it was. None for a block with no content.
async fn source(peer: &Peer<Store>, block: Uuid) -> Result<Option<Vec<u8>>, String> {
    match head(peer, block).await? {
        Some(head) => source_at(peer, block, head).await,
        None => Ok(None),
    }
}

/// `block`'s newest head: what this device has yet to send, else the server's, as this device last
/// heard of it. Never this device's own once another moved it on.
async fn head(peer: &Peer<Store>, block: Uuid) -> Result<Option<CommitId>, String> {
    match peer.known_remote_head(block) {
        Some(head) if peer.pending_commits(block).is_empty() => Ok(Some(head)),
        _ => peer
            .newest_head(block)
            .await
            .map_err(|error| error.to_string()),
    }
}

/// `source` of `block`'s commit `head`.
async fn source_at(
    peer: &Peer<Store>,
    block: Uuid,
    head: CommitId,
) -> Result<Option<Vec<u8>>, String> {
    let commit = peer
        .load_head(block, head)
        .await
        .map_err(|error| error.to_string())?;
    Ok(commit
        .manifest
        .root
        .map(|root| root.hash().as_bytes().to_vec()))
}

/// The thumbnail `block`'s metadata names, as the mirror holds it, if it is one: a block of
/// `THUMBNAIL_TYPE` under `block`. Metadata is anyone's who may edit the block to write, so a
/// reference to any other block (one they could not read through it, or that pictures another)
/// names none, and the next write makes a thumbnail in its place. A check that could not be
/// made (the server not reached) fails, so a write never makes a second thumbnail beside one it
/// could not see.
async fn named(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
) -> Result<Option<Uuid>, String> {
    let named = {
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.graph
            .get(block)
            .and_then(|node| node.metadata.get(&THUMBNAIL))
            .map(|named| *named)
    };
    let Some(named) = named else {
        return Ok(None);
    };
    let summary = match peer.summary(named).await {
        Ok(summary) => summary,
        Err(error) if names_none(&error) => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    Ok((summary.content_type == THUMBNAIL_TYPE
        && summary.parent == Some(BlockParent::Block(block)))
    .then_some(named))
}

/// Whether `error`, from reading the summary of the block a `THUMBNAIL` names, says it is no
/// thumbnail of this block's: it is gone, or this account may not read it. Any other refusal
/// (the server busy, its storage failing, a sign-in lapsed) is a check not made.
pub(crate) fn names_none(error: &be_block_client::ClientError) -> bool {
    use be_block_protocol::ErrorCode;
    matches!(
        error,
        be_block_client::ClientError::Refused(
            ErrorCode::BlockNotFound | ErrorCode::PermissionDenied,
            _
        )
    )
}

/// The room a thumbnail's commit keeps beside its picture, for its header and commit, within
/// `MAX_THUMBNAIL_BYTES`.
const HEADER_ROOM: u64 = 64 * 1024;

/// The most bytes a thumbnail's `source` holds: a manifest root's hash is 32.
const MAX_SOURCE: usize = 64;

/// Why a picture is not written: it is larger than a thumbnail may be.
pub const TOO_LARGE: &str = "the picture is larger than a thumbnail may be";

async fn read(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
) -> Result<Read, String> {
    // The one kept here only while this account may still read the block, as the mirror has
    // it: the head and key a revoked reader still holds would show it otherwise. One it may no
    // longer read is forgotten, first, whatever the rest of the read finds.
    {
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        match held.graph.get(block).map(|node| node.access.can_view()) {
            Some(true) => {}
            // Listed, and no longer readable: forgotten, under the lock a write keeps it under.
            Some(false) => {
                let _ = peer.forget_local_thumbnail(block);
                return Ok(Read::default());
            }
            // Not listed (not yet, or no longer): nothing shown.
            None => {
                return Ok(Read::default());
            }
        }
    }
    let head = head(peer, block).await?;
    let source = match head {
        Some(head) => source_at(peer, block, head).await?,
        None => None,
    };
    let kept = kept(peer, shared, block, source.as_ref()).await?;
    // A shared thumbnail that is current wins over the one this device keeps for itself.
    if kept.as_ref().is_some_and(|kept| kept.current) {
        return Ok(Read { head, kept, source });
    }
    let kept = match (kept, kept_here(peer, block, source.as_ref())) {
        (_, Some(local)) if local.current => Some(local),
        (Some(kept), _) => Some(kept),
        (None, local) => local,
    };
    Ok(Read { head, kept, source })
}

/// The thumbnail this device keeps for itself of `block` (one drawn by an account that may
/// not edit it, projects/be3/guides/blocks/host.md, "Thumbnails"), current while its
/// `source` is `now`.
fn kept_here(peer: &Peer<Store>, block: Uuid, now: Option<&Vec<u8>>) -> Option<Kept> {
    let (source, bytes) = peer.local_thumbnail(block)?;
    let content = ThumbnailContent::decode(&bytes).ok()?;
    let header = content.header().clone();
    Some(Kept {
        current: now == Some(&source) && header.source == source,
        header,
        picture: content.data().to_vec(),
    })
}

/// The most nested blocks a current thumbnail's header names.
pub(crate) const MAX_NESTED: usize = 16;

/// Whether a thumbnail with `header` shows its block's content `now` and each nested block's
/// content as `source_of` reads it. A header naming more than `MAX_NESTED` is no current one,
/// and none of them is read: a thumbnail is anyone's who may edit its block to write, and each
/// is a read of that block's head, which may be a round trip.
pub(crate) async fn current<F, Read>(
    header: &ThumbnailHeader,
    now: Option<&Vec<u8>>,
    mut source_of: F,
) -> bool
where
    F: FnMut(Uuid) -> Read,
    Read: std::future::Future<Output = Option<Vec<u8>>>,
{
    if now != Some(&header.source) || header.nested.len() > MAX_NESTED {
        return false;
    }
    for nested in &header.nested {
        if source_of(nested.block).await.as_ref() != Some(&nested.source) {
            return false;
        }
    }
    true
}

/// `block`'s kept thumbnail, current while its `source` is `now`.
async fn kept(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    now: Option<&Vec<u8>>,
) -> Result<Option<Kept>, String> {
    let Some(thumbnail) = named(peer, shared, block).await? else {
        return Ok(None);
    };
    let Some(head) = head(peer, thumbnail).await? else {
        return Ok(None);
    };
    let commit = peer
        .load_head(thumbnail, head)
        .await
        .map_err(|error| error.to_string())?;
    if commit.manifest.length() > MAX_THUMBNAIL_BYTES {
        return Ok(None);
    }
    let bytes = peer
        .read_manifest(&commit.manifest)
        .await
        .map_err(|error| error.to_string())?;
    let content = ThumbnailContent::decode(&bytes).map_err(|error| error.to_string())?;
    let header = content.header().clone();
    let current = current(&header, now, |nested| async move {
        source(peer, nested).await.ok().flatten()
    })
    .await;
    Ok(Some(Kept {
        header,
        picture: content.data().to_vec(),
        current,
    }))
}

async fn write(
    peer: &Arc<Peer<Store>>,
    replicas: &mut Replicas,
    shared: &Arc<Mutex<Shared>>,
    tasks: &Tasks,
    block: Uuid,
    header: ThumbnailHeader,
    picture: Vec<u8>,
) -> Result<(), String> {
    let may_edit = {
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.graph
            .get(block)
            .is_some_and(|node| node.access.can_edit() && !node.locked)
    };
    if picture.len() as u64 + HEADER_ROOM > MAX_THUMBNAIL_BYTES || header.source.len() > MAX_SOURCE
    {
        return Err(TOO_LARGE.to_owned());
    }
    let source = header.source.clone();
    let content = ThumbnailContent::new(header, picture);
    // One who may not edit the block keeps the picture for this device alone: a picture they
    // drew is not for every reader.
    if !may_edit {
        let encoded = content.encode();
        // Checked and kept under the mirror's lock, so a read that finds the block no longer
        // readable, and forgets its picture under the same lock, never runs between them.
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        if !held
            .graph
            .get(block)
            .is_some_and(|node| node.access.can_view())
        {
            return Err(MAY_NOT_READ.to_owned());
        }
        return peer
            .keep_local_thumbnail(block, &source, &encoded)
            .map_err(|error| error.to_string());
    }
    let thumbnail = match named(peer, shared, block).await? {
        Some(thumbnail) => thumbnail,
        None => {
            // A define under edits not saved would lose to them: the live preview shows
            // meanwhile, and the picture is kept once they are saved.
            if !replicas.settled(block) {
                return Err(BEING_EDITED.to_owned());
            }
            let thumbnail = Uuid::now_v7();
            peer.create_block(
                thumbnail,
                THUMBNAIL_TYPE,
                BlockParent::Block(block),
                &BlockMetadata::default(),
                false,
            )
            .await
            .map_err(|error| error.to_string())?;
            seal(peer, thumbnail, &content, None).await?;
            let defined = peer
                .define(block, |metadata| {
                    metadata.insert(&THUMBNAIL, &BlockRef(thumbnail));
                })
                .await
                .map_err(|error| error.to_string())?;
            if let Some(head) = peer.local_head(block).or(defined.head) {
                replicas.moved_here(block, head);
            }
            let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
            held.graph.update(block, |node| {
                node.metadata.insert(&THUMBNAIL, &BlockRef(thumbnail));
            });
            held.graph.settle(block);
            drop(held);
            tasks.sync(peer, shared);
            return Ok(());
        }
    };
    let head = head(peer, thumbnail).await?;
    // What the thumbnail holds now, its picture as a part already saved, so a new picture with
    // the same bytes seals only its header.
    let kept = match head {
        Some(head) => holding(peer, thumbnail, head, content.data().len()).await,
        None => None,
    };
    let Some(content) = next_content(kept, content) else {
        return Ok(());
    };
    seal(peer, thumbnail, &content, head).await?;
    tasks.sync(peer, shared);
    Ok(())
}

/// What the thumbnail holds at `head`, its picture a part already saved, when that picture may
/// be the one about to be written (`length` bytes): read as far as its header first, and its
/// picture only when it is that long and its commit within `MAX_THUMBNAIL_BYTES`. None when it
/// cannot be read now (offline, with a head known only from a summary): the picture is then
/// written whole, through the outbox, as any write is.
async fn holding(
    peer: &Peer<Store>,
    thumbnail: Uuid,
    head: CommitId,
    length: usize,
) -> Option<ThumbnailContent> {
    let commit = peer.load_head(thumbnail, head).await.ok()?;
    if commit.manifest.length() > MAX_THUMBNAIL_BYTES {
        return None;
    }
    let header = peer.load_first_part(&commit.manifest).await.ok()?;
    let held = ThumbnailContent::from_stored(&header).ok()?;
    if held.payload_length() != length as u64 {
        return None;
    }
    let stored = peer.load_manifest(&commit.manifest).await.ok()?;
    ThumbnailContent::from_stored(&stored).ok()
}

/// What a thumbnail holding `kept` is written as to hold `drawn`: nothing when it holds it
/// already; `kept` with `drawn`'s header when their pictures' bytes are the same, so its saved
/// picture is reused and only the header is sealed and uploaded (`BlobOp::SetHeader`); else
/// `drawn`.
pub(crate) fn next_content(
    kept: Option<ThumbnailContent>,
    drawn: ThumbnailContent,
) -> Option<ThumbnailContent> {
    let Some(mut kept) = kept.filter(|kept| kept.is_loaded() && kept.data() == drawn.data()) else {
        return Some(drawn);
    };
    if kept.header() == drawn.header() {
        return None;
    }
    kept.set_header(drawn.header().clone());
    Some(kept)
}

/// Seals `content` into the outbox as the thumbnail's commit on `head`.
async fn seal(
    peer: &Peer<Store>,
    thumbnail: Uuid,
    content: &ThumbnailContent,
    head: Option<CommitId>,
) -> Result<(), String> {
    let write = Write::encoded(THUMBNAIL_TYPE, content.parts(), head)
        .described(Vec::new(), be_block_content::derived_metadata(content));
    peer.seal(thumbnail, write)
        .await
        .map(drop)
        .map_err(|error| error.to_string())
}
