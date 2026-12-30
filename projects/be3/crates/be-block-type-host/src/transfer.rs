//! A block and everything inside it, collected for a block file (`be_block_client::transfer`) or a
//! copy: the host's exports and copies and `be download` share it. Import is `Peer::queue_import`.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;

use be_block_client::peer::Listed;
use be_block_client::transfer::SavedBlock;
use be_block_client::{BlockRead, ClientError, Peer};
use be_block_content::Misread;
use be_block_graph::{BlockParent, UNFILED_TYPE, Unplaced};
use be_block_protocol::{BlockSummary, ErrorCode, Listing};
use be_block_store::ObjectStore;
use be_sdk_type_api::Description;
use uuid::Uuid;

use crate::Modules;

/// What a tree is collected for (`collect`).
#[derive(Clone, Copy, PartialEq)]
pub enum For {
    /// A block file, which opens for anyone.
    File,
    /// A copy in the same organization.
    Copy,
}

/// Why nothing was collected (`collect`).
#[derive(Debug)]
pub enum NotCollected {
    /// Only this account reads some of it.
    OwnerOnly,
    /// This device does not read which block lies in it (`Listed::lacks`).
    Unread(Misread),
    /// Blocks were moved, added or deleted in it each time it was read.
    Moving,
    Failed(ClientError),
}

impl From<ClientError> for NotCollected {
    fn from(error: ClientError) -> Self {
        Self::Failed(error)
    }
}

impl std::fmt::Display for NotCollected {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OwnerOnly => formatter.write_str(
                "a block only you can read is not exported, since a block file opens for anyone",
            ),
            Self::Unread(Misread::Newer) => {
                formatter.write_str("a newer version of be-host changed some of it")
            }
            Self::Unread(Misread::Damaged) => {
                formatter.write_str("some of it is damaged on this device")
            }
            Self::Moving => formatter.write_str("it kept changing while it was read"),
            Self::Failed(error) => error.fmt(formatter),
        }
    }
}

/// What `collect` read.
#[derive(Debug)]
pub struct Collected {
    /// The first is the outermost.
    pub blocks: Vec<SavedBlock>,
    /// Whether some of what lies in them is not among them, as this account may not view it: what
    /// named it still does.
    pub unseen: bool,
}

/// What an `Open` answers once it can. A boxed future, not an `impl Future`: with the opaque type
/// in `collect`'s future, rustc 1.98 fails to lay that future out on be-host's wasi build (an
/// internal error in its drop glue), depending on what else be-host holds.
pub type Asked<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

/// What the exporter holds beside what is stored: the type modules, the replicas it keeps open,
/// whose content is newer than what they saved. `Modules` alone holds nothing open.
pub trait Open {
    /// Whether blocks of `content_type` keep a signed log.
    fn logged(&mut self, content_type: Uuid) -> Asked<'_, bool>;

    /// `block`'s content as a replica held open has it; none when no replica of it is open (or it
    /// did not answer), and the block is read as stored. `NotYet` where its replica waits for its
    /// head's objects (`Replicas::not_yet`): what is stored is not all of it.
    fn content(&mut self, block: Uuid) -> Asked<'_, Result<Option<Vec<u8>>, ClientError>>;

    /// What `read` holds as a reader outside its session sees it (`Modules::readable`).
    fn readable<'a, S: ObjectStore>(
        &'a mut self,
        peer: &'a Peer<S>,
        read: BlockRead,
    ) -> Asked<'a, Result<Option<Vec<u8>>, ClientError>>;

    /// What `content`, of a block of `content_type`, says of itself in `organization`: none when no
    /// type module reads it.
    fn describe(
        &mut self,
        content_type: Uuid,
        content: Vec<u8>,
        organization: Uuid,
    ) -> Asked<'_, Option<Description>>;
}

impl Open for Modules {
    fn logged(&mut self, content_type: Uuid) -> Asked<'_, bool> {
        Box::pin(async move { self.kind(content_type).await.is_some_and(|kind| kind.log) })
    }

    fn content(&mut self, _: Uuid) -> Asked<'_, Result<Option<Vec<u8>>, ClientError>> {
        Box::pin(std::future::ready(Ok(None)))
    }

    fn readable<'a, S: ObjectStore>(
        &'a mut self,
        peer: &'a Peer<S>,
        read: BlockRead,
    ) -> Asked<'a, Result<Option<Vec<u8>>, ClientError>> {
        Box::pin(Modules::readable(self, peer, read))
    }

    fn describe(
        &mut self,
        content_type: Uuid,
        content: Vec<u8>,
        organization: Uuid,
    ) -> Asked<'_, Option<Description>> {
        Box::pin(async move {
            let described = Modules::describe(self, content_type, &content, organization);
            described.await.ok()
        })
    }
}

/// `top` and every block below it this account may view, breadth first, the first the outermost
/// (a `parent` is a position in the list). A block only its author can read, or one inside
/// such a block, is refused, as neither a block file nor a copy keeps it so; one below that only
/// its author reads is left out of a file, and refuses a copy, which would be less than whole. When `top`'s parent is a type `exported_whole` says goes only whole
/// (a database view with its database), the export starts from that parent, if this account
/// may view it; otherwise, or when this account may not know of the parent, from `top` alone.
/// A block above that cannot be read for any other reason, a block listed inside itself, or one
/// below whose summary does not read fails it all. What lies in the trash is left out. Each block
/// carries its content as `open` holds it, or else as readers outside its session see it, and its
/// signed log when its type keeps one. A tree whose blocks move while it is read is read again;
/// what each holds may still be of another moment. A type that keeps parts after its first, which
/// bytes do not carry, is refused until a block file carries parts.
pub async fn collect<S: ObjectStore>(
    peer: &Peer<S>,
    top: Uuid,
    exported_whole: impl Fn(Uuid) -> bool,
    collected_for: For,
    open: &mut impl Open,
) -> Result<Collected, NotCollected> {
    let picked = peer.summary(top).await?;
    // The server marks only the block made readable by its author alone, not what lies in it,
    // so each block above is asked too, up to the first this account may not know of. Any other
    // failure to read one fails the export: what cannot be checked is not exported.
    let mut parent = None;
    let mut seen = HashSet::from([picked.id]);
    let mut above = Some(picked.clone());
    while let Some(summary) = above {
        if summary.owner_only {
            return Err(NotCollected::OwnerOnly);
        }
        above = match summary.parent {
            Some(BlockParent::Block(up)) if !seen.insert(up) => {
                return Err(ClientError::Refused(
                    ErrorCode::InvalidRequest,
                    format!("block {up} is listed inside itself"),
                )
                .into());
            }
            Some(BlockParent::Block(up)) => match peer.summary(up).await {
                Ok(summary) => Some(summary),
                Err(ClientError::Refused(
                    ErrorCode::BlockNotFound | ErrorCode::PermissionDenied,
                    _,
                )) => None,
                Err(error) => return Err(error.into()),
            },
            _ => None,
        };
        if summary.id == picked.id {
            parent = above.clone();
        }
    }
    let top = match parent {
        Some(whole) if whole.access.can_view() && exported_whole(whole.content_type) => whole,
        _ => picked,
    };
    let mut before = None;
    for _ in 0..ATTEMPTS {
        let Some(read) = below(peer, top.id, collected_for, open).await? else {
            before = None;
            continue;
        };
        if read.sure || before.as_ref() == Some(&read.shape) {
            return Ok(read.collected);
        }
        before = Some(read.shape);
    }
    Err(NotCollected::Moving)
}

/// `top` and what lies in it (`collect`), none when a block was moved, added or deleted there
/// while it was read, so that what was read of one block and of another do not go together.
///
/// Each block's content is read before its children are listed. One it does not name is in the
/// trash, unless it was put there since that content was saved, or that content does not read whole
/// and the server says that it lies there: then the block references it here.
async fn below<S: ObjectStore>(
    peer: &Peer<S>,
    top: Uuid,
    collected_for: For,
    open: &mut impl Open,
) -> Result<Option<Reading>, NotCollected> {
    let mut blocks: Vec<SavedBlock> = Vec::new();
    let mut listed: Vec<(Uuid, Below)> = Vec::new();
    let mut sure = true;
    let mut held = HashSet::from([top]);
    let mut unseen = false;
    // Per type, once: whether it keeps a signed log.
    let mut kinds: HashMap<Uuid, bool> = HashMap::new();
    let mut level = vec![(peer.summary(top).await?, None)];
    while !level.is_empty() {
        let first = blocks.len();
        let summaries: Vec<BlockSummary> =
            level.iter().map(|(summary, _)| summary.clone()).collect();
        let mut whole = Vec::with_capacity(level.len());
        for (block, read_whole) in read(peer, level, &mut kinds, open).await? {
            blocks.push(block);
            whole.push(read_whole);
        }
        let below = list(peer, summaries.iter().map(|summary| summary.id)).await?;
        level = Vec::new();
        for (position, (summary, children)) in (first..).zip(summaries.iter().zip(below)) {
            if let Some(why) = children.lacks {
                return Err(NotCollected::Unread(why));
            }
            listed.push((summary.id, places(&children.blocks)));
            let named: HashSet<Uuid> = blocks[position].references.iter().copied().collect();
            let whole = whole[position - first];
            for child in children.blocks {
                // Unfiled names none of what lies in it, and one just put in is yet to be named.
                let over = peer.head_of(summary);
                let lies_there = named.contains(&child.id)
                    || summary.content_type == UNFILED_TYPE
                    || child.unplaced == Some(Unplaced { over });
                if !lies_there {
                    // The server may say that it lies there all the same, for one that moved in
                    // as this was read, or one named by what this build does not read. Of a block
                    // it does not have, it says nothing.
                    let held = child.held && !peer.is_local() && !peer.uncreated(child.id);
                    sure &= !held;
                    if !held || whole {
                        continue;
                    }
                }
                let mut reference = || {
                    if !lies_there {
                        blocks[position].references.push(child.id);
                    }
                };
                // What only another account reads.
                if !child.access.can_view() {
                    reference();
                    unseen = true;
                    continue;
                }
                if child.owner_only && collected_for == For::Copy {
                    return Err(NotCollected::OwnerOnly);
                }
                // A thumbnail is drawn again wherever the file is imported.
                let left_out =
                    child.owner_only || child.content_type == be_block_graph::THUMBNAIL_TYPE;
                if left_out {
                    continue;
                }
                reference();
                if held.insert(child.id) {
                    level.push((child, Some(position)));
                }
            }
        }
    }
    let now = list(peer, listed.iter().map(|(block, _)| *block)).await?;
    let same = (listed.iter().zip(&now)).all(|((_, then), now)| *then == places(&now.blocks));
    let references = blocks.iter().map(|block| block.references.clone());
    let shape = (listed, references.collect());
    Ok(same.then_some(Reading {
        shape,
        sure,
        collected: Collected { blocks, unseen },
    }))
}

/// A tree read once.
struct Reading {
    /// What was listed in each block, and what each references.
    shape: (Vec<(Uuid, Below)>, Vec<Vec<Uuid>>),
    /// Whether each block names what is said to lie in it. What one leaves out as often as it is
    /// read is in the trash, which nobody says of a block the server does not have.
    sure: bool,
    collected: Collected,
}

/// How often a tree that changes while it is read is read again.
const ATTEMPTS: usize = 4;

/// The children of a block, and whether it holds each.
type Below = HashMap<Uuid, (bool, Option<Unplaced>)>;

fn places(children: &[BlockSummary]) -> Below {
    let place = |child: &BlockSummary| (child.id, (child.held, child.unplaced));
    children.iter().map(place).collect()
}

async fn list<S: ObjectStore>(
    peer: &Peer<S>,
    blocks: impl Iterator<Item = Uuid>,
) -> Result<Vec<Listed>, ClientError> {
    let listing = |block| peer.listing(Listing::Children(BlockParent::Block(block)));
    futures_util::future::try_join_all(blocks.map(listing)).await
}

/// Each block of `level`, with its parent's position, and whether its content reads whole.
async fn read<S: ObjectStore>(
    peer: &Peer<S>,
    level: Vec<(BlockSummary, Option<usize>)>,
    kinds: &mut HashMap<Uuid, bool>,
    open: &mut impl Open,
) -> Result<Vec<(SavedBlock, bool)>, ClientError> {
    let summaries: Vec<BlockSummary> = level.iter().map(|(summary, _)| summary.clone()).collect();
    peer.learn(&summaries).await?;
    let mut contents = Vec::with_capacity(level.len());
    for summary in &summaries {
        contents.push(open.content(summary.id).await?);
    }
    let wanted: Vec<_> = summaries
        .iter()
        .zip(&contents)
        .filter(|(_, content)| content.is_none())
        .map(|(summary, _)| (summary.id, summary.head))
        .collect();
    let mut stored = peer.read_contents(&wanted).await?.into_iter();
    let mut blocks = Vec::with_capacity(level.len());
    for ((summary, parent), mut content) in level.into_iter().zip(contents) {
        if content.is_none()
            && let Some(stored) = stored.next()
        {
            content = open.readable(peer, stored).await?;
        }
        let logged = match kinds.get(&summary.content_type) {
            Some(kind) => *kind,
            None => {
                let kind = open.logged(summary.content_type).await;
                kinds.insert(summary.content_type, kind);
                kind
            }
        };
        // A type with a signed log carries it, opened, each entry with its author's signature
        // in the block it was written in (`Peer::verify_exported`).
        let log = match logged {
            true => peer.export_log(summary.id).await?,
            false => Vec::new(),
        };
        let mut metadata = peer.metadata(&summary)?;
        let described = match &content {
            Some(content) => {
                let (kind, organization) = (summary.content_type, peer.organization());
                open.describe(kind, content.clone(), organization).await
            }
            None => None,
        };
        let whole = match &described {
            Some(described) => described.misread.is_none(),
            None => content.is_none(),
        };
        let references = match described {
            Some(described) => {
                metadata.derived = described.derived;
                let mut references = described.references;
                references.extend(metadata.references());
                peer.resolve(summary.id, references, &[])
            }
            // No type module reads it, so it is as it was stored.
            None => peer.content_references(&summary).await?,
        };
        let block = SavedBlock {
            id: summary.id,
            block_type: summary.content_type,
            parent,
            metadata,
            references,
            content,
            log,
        };
        blocks.push((block, whole));
    }
    Ok(blocks)
}
