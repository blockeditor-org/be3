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
use be_wasm_schema::Schema;
use be_wasm_stack_api::{Given, GivenOf};
use uuid::Uuid;

use super::{
    Request, Shared,
    calls::{Ask, At, LoopAsk, Unmade, call, from_loop},
    given,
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
    /// Whether it shows the content the block's head holds now (its `source`), and what it was drawn
    /// from besides (`given`) stands as it did: one that does not is still shown while a new one is
    /// drawn.
    pub current: bool,
    /// What it may show of other blocks: nothing in a shared one.
    pub given: Vec<Given>,
}

/// Why a thumbnail is not kept: the account may not read the block, or one it may show.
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
/// it was drawn leave it stale rather than wrongly current), as the block's thumbnail. It is shared
/// only if that editor was `given` nothing of any other block.
pub fn keep(
    block: Uuid,
    header: ThumbnailHeader,
    given: Vec<Given>,
    picture: Vec<u8>,
) -> impl Request<Result<(), String>> {
    // One at a time, so that no two make one each. Offline the device keeps it; and it holds up no
    // change of the block's.
    let ask = Ask {
        offline: None,
        ..Ask::of("thumbnail")
    };
    call(ask, async move |at: At| {
        let written = write(&at, block, header, given, picture).await;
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

/// A thumbnail this device keeps for itself, with what it was drawn from of other blocks: how a
/// content stood is the `source` it had, as a thumbnail's own.
#[derive(Schema)]
#[schema(unfrozen)]
struct KeptHere {
    given: Vec<Given>,
    thumbnail: Vec<u8>,
}

/// The thumbnail this device keeps for itself of `block` (one drawn by an account that may
/// not edit it, from more than the block, or for the theme the shared one is not for,
/// projects/be3/guides/blocks/host.md, "Thumbnails"), current while its `source` is `now` and what it
/// was given stands as it did.
async fn kept_here(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    now: Option<&Vec<u8>>,
) -> Option<Kept> {
    let (source, bytes) = peer.local_thumbnail(block)?;
    let KeptHere {
        mut given,
        thumbnail,
    } = be_wasm_ops::decode(&bytes)?;
    let content = ThumbnailContent::decode(&thumbnail).ok()?;
    match readable(peer, shared, &given).await {
        Some(true) => {}
        // It would show what this account may read no more.
        Some(false) => {
            let _ = peer.forget_local_thumbnail(block);
            return None;
        }
        None => return None,
    }
    let header = content.header().clone();
    let mut current = header.source == source && now == Some(&source);
    let more = given.iter().any(|given| given.of == GivenOf::More);
    for item in &mut given {
        match &item.of {
            GivenOf::Content(block) if !item.was.is_empty() => {
                // What it stands at now, for the pictures it is drawn in (`write`).
                item.was = match head(peer, *block).await {
                    Ok(head) => {
                        current &= given::same(&item.was, &source_in(peer, *block, head).await);
                        stood(head)
                    }
                    Err(_) => {
                        current = false;
                        given::UNKNOWN.to_vec()
                    }
                };
            }
            GivenOf::Listing(_) if more => {
                // Some of what it listed may be read no more, and only it says so.
                if !given::now(&item.of).is_some_and(|now| given::same(&item.was, &now)) {
                    return None;
                }
            }
            GivenOf::Access(_) | GivenOf::More | GivenOf::Other => {}
            // One not known yet is told once it is (`previewed-heads`).
            GivenOf::Content(_) | GivenOf::Listing(_) => {
                current &= given::now(&item.of).is_none_or(|now| given::same(&item.was, &now));
            }
        }
    }
    Some(Kept {
        current,
        header,
        picture: content.data().to_vec(),
        given,
    })
}

/// Whether this account may still read all blocks that `given` shows, if it can tell: the server is
/// asked at once of all that the mirror does not list.
async fn readable(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    given: &[Given],
) -> Option<bool> {
    let mut unlisted = Vec::new();
    {
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        for block in blocks_given(given) {
            match held.graph.get(block) {
                Some(node) if !node.access.can_view() => return Some(false),
                Some(_) => {}
                None => unlisted.push(block),
            }
        }
    }
    let known = peer.known_summaries(&unlisted).await.ok()?;
    let read = known.iter().filter(|summary| summary.access.can_view());
    Some(read.count() == unlisted.len())
}

/// How a block's content stands whose head is `head` (`given::now`).
fn stood(head: Option<CommitId>) -> Vec<u8> {
    head.map_or_else(|| given::NO_CONTENT.to_vec(), given::head_bytes)
}

/// The blocks that `given` shows and that could be read then.
fn blocks_given(given: &[Given]) -> std::collections::BTreeSet<Uuid> {
    let readable = given.iter().filter(|given| !given.was.is_empty());
    readable
        .filter_map(|given| match given.of {
            GivenOf::Content(block) | GivenOf::Access(block) => Some(block),
            GivenOf::Listing(_) | GivenOf::More | GivenOf::Other => None,
        })
        .collect()
}

/// `source_at` of a block that may be read, as `KeptHere` has it.
async fn source_in(peer: &Peer<Store>, block: Uuid, head: Option<CommitId>) -> Vec<u8> {
    let Some(head) = head else {
        return given::NO_CONTENT.to_vec();
    };
    match source_at(peer, block, head).await {
        Ok(source) => source.unwrap_or_else(|| given::NO_CONTENT.to_vec()),
        Err(_) => given::UNKNOWN.to_vec(),
    }
}

/// `block`'s shared thumbnail, current while its `source` is `now`.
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
    Ok(Some(Kept {
        current: now == Some(&header.source),
        header,
        picture: content.data().to_vec(),
        given: Vec::new(),
    }))
}

async fn write(
    at: &At,
    block: Uuid,
    header: ThumbnailHeader,
    mut given: Vec<Given>,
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
    // drew is not for every reader. Nor is one that may show anything of another block. So is one
    // drawn beside a shared one for the other theme that others go on reading.
    let here = !may_edit || !given.is_empty() || {
        let now = source(peer, block).await?;
        let kept = kept(peer, shared, block, now.as_ref()).await?;
        kept.is_some_and(|kept| kept.current && kept.header.light != header.light)
    };
    let source = header.source.clone();
    let content = ThumbnailContent::new(header, picture);
    if here {
        for item in &mut given {
            if let GivenOf::Content(block) = item.of
                && !item.was.is_empty()
            {
                let head = head(peer, block).await?;
                item.was = match stood(head) == item.was {
                    true => source_in(peer, block, head).await,
                    // Edited while it was drawn.
                    false => given::UNKNOWN.to_vec(),
                };
            }
        }
        let shows = blocks_given(&given);
        let encoded = be_wasm_ops::encode(&KeptHere {
            given,
            thumbnail: content.encode(),
        });
        // Checked and kept under the mirror's lock, so a read that finds the block no longer
        // readable, and forgets its picture under the same lock, never runs between them.
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        let unreadable =
            |block: Uuid| (held.graph.get(block)).is_some_and(|node| !node.access.can_view());
        if held.graph.get(block).is_none() || unreadable(block) || shows.into_iter().any(unreadable)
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
            if let Some(head) = peer.head_of(&defined) {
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
