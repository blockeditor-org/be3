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
    Request, Shared,
    calls::{Ask, At, LoopAsk, Unmade, call, from_loop},
    version::Reach,
    worker::Store,
};

/// What a read of a block's thumbnail answers.
#[derive(Clone, Debug, Default, PartialEq)]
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
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub header: ThumbnailHeader,
    /// The picture, as PNG.
    pub picture: Vec<u8>,
    /// Whether it shows the content the block's head holds now (its `source`, and each of its
    /// `nested` blocks'): one that does not is still shown while a new one is drawn.
    pub current: bool,
}

/// Why a thumbnail is not kept: the account may not read the block, or one shown inside it.
pub const MAY_NOT_READ: &str = "only someone who may read a block keeps a thumbnail of it";

/// Why a thumbnail is not written yet: the block is open with edits not saved, which a define
/// would land under; the picture shown meanwhile is the live one.
pub const BEING_EDITED: &str = "the block has edits not saved yet";

/// `block`'s picture, if it has one, whether it still shows the block's content, and that content's
/// `source` now, which a picture drawn from here on shows at least. It needs only the peer, so it
/// waits on the server beside the loop. Of two kept, for this device and shared, it is the one for
/// a theme that is `light` or not.
pub fn read(block: Uuid, light: bool) -> impl Request<Result<Read, String>> {
    from_loop(LoopAsk::on("thumbnail", block), async move |here, reply| {
        let (peer, shared) = (Arc::clone(here.peer), Arc::clone(here.shared));
        here.loops.tasks.spawn(async move {
            reply.send(kept_and_source(&peer, &shared, block, light).await);
            crate::changes::wake();
        });
    })
}

/// Keeps `picture` (PNG), which the editor of the app `header` names drew of the block's content
/// from the header's `source` (as a read before the drawing began answered it, so edits made while
/// it was drawn leave it stale rather than wrongly current), as the block's thumbnail.
pub fn keep(
    block: Uuid,
    header: ThumbnailHeader,
    picture: Vec<u8>,
) -> impl Request<Result<(), String>> {
    // One at a time, so that no two make one each. Offline the device keeps it; and it holds up no
    // change of the block's.
    let ask = Ask {
        offline: None,
        ..Ask::of("thumbnail")
    };
    call(ask, async move |at: At| {
        let written = write(&at, block, header, picture).await;
        written.map_err(Unmade::Refused)
    })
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

async fn kept_and_source(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    light: bool,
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
    let serves = |kept: &Kept| kept.current && kept.header.light == light;
    let kept = match kept {
        Some(kept)
            if kept.header.nested.len() <= MAX_NESTED
                && all_readable(peer, shared, &kept.header).await =>
        {
            Some(kept)
        }
        _ => None,
    };
    // A shared thumbnail that serves wins over the one this device keeps for itself.
    if kept.as_ref().is_some_and(serves) {
        return Ok(Read { head, kept, source });
    }
    let here = kept_here(peer, shared, block, source.as_ref()).await;
    Ok(Read {
        head,
        kept: chosen(kept, here, light),
        source,
    })
}

/// Which of a block's thumbnails, the `shared` one and the one kept `here`, a theme that is `light`
/// or not shows: one drawn in a like theme, a current one first, else a current one, else the
/// shared one.
pub(crate) fn chosen(shared: Option<Kept>, here: Option<Kept>, light: bool) -> Option<Kept> {
    let rank = |kept: &Kept| (kept.header.light == light, kept.current);
    match (shared, here) {
        (Some(shared), Some(here)) => Some(match rank(&here) > rank(&shared) {
            true => here,
            false => shared,
        }),
        (shared, here) => shared.or(here),
    }
}

/// The thumbnail this device keeps for itself of `block` (one drawn by an account that may
/// not edit it, or for the theme the shared one is not for, projects/be3/guides/blocks/host.md,
/// "Thumbnails"), current while its `source` is `now`.
async fn kept_here(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    now: Option<&Vec<u8>>,
) -> Option<Kept> {
    let (source, bytes) = peer.local_thumbnail(block)?;
    let content = ThumbnailContent::decode(&bytes).ok()?;
    let header = content.header().clone();
    if !all_readable(peer, shared, &header).await {
        // Forgotten, under the lock a write keeps it under, once one is known to be out of reach.
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        if (header.nested.iter()).any(|nested| unreadable(&held, nested.block)) {
            let _ = peer.forget_local_thumbnail(block);
        }
        return None;
    }
    // What it shows beyond the largest is not followed.
    let mut followed = header.clone();
    followed.nested.truncate(MAX_NESTED);
    Some(Kept {
        current: header.source == source && still(peer, &followed, now).await,
        header,
        picture: content.data().to_vec(),
    })
}

/// Whether a thumbnail with `header` still shows its block's content `now` and what it shows of
/// other blocks.
async fn still(peer: &Peer<Store>, header: &ThumbnailHeader, now: Option<&Vec<u8>>) -> bool {
    current(header, now, |nested| async move {
        source(peer, nested).await.ok().flatten()
    })
    .await
}

/// What decides who reads a block: its place, whether only its author does, and whether this
/// account may.
struct Place {
    parent: Option<BlockParent>,
    owner_only: bool,
    readable: bool,
}

/// Where `block` is, as the mirror has it, else as the peer hears of it.
async fn place(peer: &Peer<Store>, shared: &Arc<Mutex<Shared>>, block: Uuid) -> Option<Place> {
    let listed = {
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.graph.get(block).map(|node| Place {
            parent: node.parent,
            owner_only: node.owner_only,
            readable: node.access.can_view(),
        })
    };
    if listed.is_some() {
        return listed;
    }
    let summary = peer.summary(block).await.ok()?;
    Some(Place {
        parent: summary.parent,
        owner_only: summary.owner_only,
        readable: summary.access.can_view(),
    })
}

/// Whether this account may read every block that a thumbnail with `header` shows inside it. One
/// that shows any other is never answered: that block was moved out of the pictured one, or its
/// access taken, since the picture was drawn.
async fn all_readable(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    header: &ThumbnailHeader,
) -> bool {
    for nested in &header.nested {
        let place = place(peer, shared, nested.block).await;
        if !place.is_some_and(|place| place.readable) {
            return false;
        }
    }
    true
}

/// Whether the mirror has `block` as one this account may not read.
fn unreadable(held: &Shared, block: Uuid) -> bool {
    (held.graph.get(block)).is_some_and(|node| !node.access.can_view())
}

/// Whether everyone who may read `root` may read `block`: it is `root` or lies below it, where
/// access is only ever added, and neither it nor what is between them is its author's alone.
async fn read_with(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    root: Uuid,
) -> bool {
    let mut current = block;
    for _ in 0..DEEPEST {
        if current == root {
            return true;
        }
        match place(peer, shared, current).await {
            Some(Place {
                parent: Some(BlockParent::Block(parent)),
                owner_only: false,
                readable: true,
            }) => current = parent,
            _ => return false,
        }
    }
    false
}

/// How far below its block a block that a shared picture shows is looked for.
const DEEPEST: usize = 32;

/// Whether the picture of `block` that `header` describes may be shared, which everyone who reads
/// `block` then sees: only if each of them may read all it shows inside it (`read_with`), as far as
/// is known. Nor is one shared that lacks something its other readers may see: what `block`
/// references and this account only knows exists.
async fn shareable(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    header: &ThumbnailHeader,
) -> bool {
    {
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        let node = held.graph.get(block);
        let mut references = node
            .iter()
            .flat_map(|node| node.references.iter().flatten());
        if header.nested.len() > MAX_NESTED || references.any(|block| unreadable(&held, *block)) {
            return false;
        }
    }
    for nested in &header.nested {
        if !read_with(peer, shared, nested.block, block).await {
            return false;
        }
    }
    true
}

/// The most nested blocks a shared thumbnail names, and the most followed of any: the largest.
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
        if let Some(source) = &nested.source
            && source_of(nested.block).await.unwrap_or_default() != *source
        {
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
    // One that does not decode is none, for the next picture to replace.
    let Ok(content) = ThumbnailContent::decode(&bytes) else {
        return Ok(None);
    };
    let header = content.header().clone();
    let current = still(peer, &header, now).await;
    Ok(Some(Kept {
        header,
        picture: content.data().to_vec(),
        current,
    }))
}

async fn write(
    at: &At,
    block: Uuid,
    header: ThumbnailHeader,
    picture: Vec<u8>,
) -> Result<(), String> {
    let (peer, shared) = (&at.peer, &at.shared);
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
    // One who may not edit the block keeps the picture for this device alone: a picture they
    // drew is not for every reader. Nor is one that shows what not every reader may see. So is one
    // drawn beside a shared one for the other theme that others go on reading.
    let here = !may_edit || !shareable(peer, shared, block, &header).await || {
        let now = source(peer, block).await?;
        let kept = kept(peer, shared, block, now.as_ref()).await?;
        match kept {
            Some(kept) if kept.current && kept.header.light != header.light => {
                all_readable(peer, shared, &kept.header).await
            }
            _ => false,
        }
    };
    let source = header.source.clone();
    let nested: Vec<Uuid> = header.nested.iter().map(|nested| nested.block).collect();
    let content = ThumbnailContent::new(header, picture);
    if here {
        if !all_readable(peer, shared, content.header()).await {
            return Err(MAY_NOT_READ.to_owned());
        }
        let encoded = content.encode();
        // Checked and kept under the mirror's lock, so a read that finds the block no longer
        // readable, and forgets its picture under the same lock, never runs between them.
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        let readable = held
            .graph
            .get(block)
            .is_some_and(|node| node.access.can_view());
        if !readable || nested.iter().any(|nested| unreadable(&held, *nested)) {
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
            let settled = (at.loops)
                .call(move |replicas, _| Box::pin(std::future::ready(replicas.settled(block))));
            if !settled.await? {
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
                Reach::Loop(&at.loops).moved_here(block, head).await;
            }
            let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
            held.graph.update(block, |node| {
                node.metadata.insert(&THUMBNAIL, &BlockRef(thumbnail));
            });
            held.graph.settle(block);
            drop(held);
            at.tasks.sync(peer, shared);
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
    at.tasks.sync(peer, shared);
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
