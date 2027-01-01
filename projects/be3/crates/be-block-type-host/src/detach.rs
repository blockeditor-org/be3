//! Having an account on a server go on without it, on this device alone
//! (projects/be3/guides/blocks/client.md, "Detaching an account
//! from its server"): all its files are had here first
//! (`gather`), and then a local account is given them whole (`detach`).

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use be_block_client::peer::carry::{Goes, Made};
use be_block_client::{ClientError, Peer};
use be_block_commit::CommitId;
use be_block_graph::{BlockParent, UNFILED_TYPE};
use be_block_protocol::{BlockSummary, Listing};
use be_block_store::ObjectStore;
use uuid::Uuid;

use crate::attach::{Walked, Why, blank, files, name_of, walk};
use crate::transfer::Asked;

/// How often what others keep writing is fetched again before they are named instead.
const TRIES: usize = 4;

/// The files of an account on a server, as it lists them now (`find`).
pub struct Found {
    /// Each after the one it lies in.
    pub files: Vec<BlockSummary>,
    /// What stays with the account on the server, as it is not the account's own.
    pub others: Vec<Other>,
    /// How many of the files in the account's own workspaces others keep from it.
    pub kept_private: u64,
    /// The account's own at the top whose logs do not say so.
    lacking: Vec<Lacking>,
    /// Those that are gone on without, as the server lost what they read as, and whether each lay
    /// in the trash.
    lost: HashMap<Uuid, bool>,
}

impl Found {
    /// The bytes the files hold: what this device has of them counts too.
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|summary| summary.size).sum()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Other {
    pub block: Uuid,
    pub name: Option<String>,
    /// Whose it is, if this account may know.
    pub owner: Option<Uuid>,
}

/// A file that this device can't have whole, so that nothing is detached.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Lacking {
    pub block: Uuid,
    pub name: Option<String>,
    pub why: Why,
}

/// How far the files are had (`gather`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Had {
    pub files: u64,
    pub of: u64,
    /// Fetched since it began.
    pub bytes: u64,
}

/// What takes edits into commits on the server.
pub trait Settles {
    /// Has the server have all that waits to be sent, and the edits of `blocks`, each with its type,
    /// that no commit holds in one: but for those of a block that does not open here.
    fn settle(&mut self, blocks: Vec<(Uuid, Uuid)>) -> Asked<'_, Result<(), ClientError>>;
}

/// Lists the files of `from`, and what stays with it. Nothing is fetched but keys and names.
pub async fn find<S: ObjectStore>(from: &Peer<S>) -> Result<Found, ClientError> {
    let tops = from.tops().await?;
    from.learn(&tops).await?;
    let (mut held, mut lacking) = (Vec::new(), Vec::new());
    let mut others: HashMap<Uuid, Other> = HashMap::new();
    let other = |summary: &BlockSummary, owner| Other {
        block: summary.id,
        name: name_of(from, summary),
        owner,
    };
    // Settings and the account's own block are of the account, not files.
    for top in walk(&tops).order {
        let owner = match from.signed_onto(top, top.owner_only).await {
            Ok(owner) => Some(owner),
            Err(error) => {
                let why = Why::of(error)?;
                if top.author == Some(from.account()) {
                    lacking.push(Lacking {
                        block: top.id,
                        name: name_of(from, top),
                        why,
                    });
                }
                top.author
            }
        };
        if owner == Some(from.account()) {
            held.extend(from.tree(top.id).await?);
        } else if top.parent == Some(BlockParent::Root) {
            others.insert(top.id, other(top, owner));
        }
    }
    let all = held.len();
    held.retain(|summary| summary.access.can_view());
    let kept_private = (all - held.len()) as u64;
    let mut seen = HashSet::new();
    held.retain(|summary| seen.insert(summary.id));
    let Walked { order, lost } = walk(&held);
    let files: Vec<BlockSummary> = order.into_iter().cloned().collect();
    // In what another keeps private: where it lies is not to be had.
    for summary in lost {
        others.insert(summary.id, other(summary, summary.author));
    }
    let shared = from.shared_with_me().await?;
    from.learn(&shared).await?;
    for summary in shared.iter().filter(|summary| !seen.contains(&summary.id)) {
        let shared = || other(summary, summary.author);
        others.entry(summary.id).or_insert_with(shared);
    }
    let mut others: Vec<Other> = others.into_values().collect();
    others.sort_unstable_by(|a, b| (&a.name, a.block).cmp(&(&b.name, b.block)));
    Ok(Found {
        files,
        others,
        kept_private,
        lacking,
        lost: HashMap::new(),
    })
}

/// Fetches all the server has of the files of `from` and this device lacks, every version with
/// them, until the server has nothing of them that is not here, telling `had` how far it is: the
/// files, or those that can't be had. What was fetched stays on the device, so done again after a
/// stop it goes on from there. Of the files `without`, which the
/// person was told of, it goes on without what the server lost: one it has no more, or an older
/// version of one.
pub async fn gather<S: ObjectStore>(
    from: &Peer<S>,
    without: &[Uuid],
    settles: &mut impl Settles,
    had: &(dyn Fn(Had) + Sync),
) -> Result<Result<Found, Vec<Lacking>>, ClientError> {
    let bytes = AtomicU64::new(0);
    let mut here: HashMap<Uuid, Here> = HashMap::new();
    settles.settle(Vec::new()).await?;
    loop {
        let found = find(from).await?;
        let of = found.files.len() as u64;
        let as_listed = |summary: &&BlockSummary| match here.get(&summary.id) {
            Some(here) => here.head == summary.head || here.times > TRIES,
            None => false,
        };
        let lacking: Vec<&BlockSummary> = (found.files.iter())
            .filter(|summary| !as_listed(summary))
            .collect();
        let again = !lacking.is_empty();
        let before = of - lacking.len() as u64;
        for (at, summary) in lacking.into_iter().enumerate() {
            let told = || Had {
                files: before + at as u64,
                of,
                bytes: bytes.load(Ordering::SeqCst),
            };
            had(told());
            let got = |more| {
                bytes.fetch_add(more, Ordering::SeqCst);
                had(told());
            };
            let why = match from.fetch_whole(summary, &got).await {
                Ok(()) => None,
                Err(ClientError::MissingObject(_)) => Some(Why::Lost),
                Err(error) => Some(Why::of(error)?),
            };
            let here = here.entry(summary.id).or_default();
            (here.head, here.why) = (summary.head, why);
            here.times += 1;
        }
        had(Had {
            files: of,
            of,
            bytes: bytes.load(Ordering::SeqCst),
        });
        let all: Vec<Uuid> = found.files.iter().map(|summary| summary.id).collect();
        let open: HashSet<Uuid> = from.with_open_edits(&all).await?.into_iter().collect();
        // What this device alone has of a block of another's would go with the account too.
        let unsealed = from.unsealed_here();
        let others = unsealed.iter().filter(|summary| !all.contains(&summary.id));
        let mut settled = Vec::new();
        for summary in (found.files.iter())
            .filter(|summary| open.contains(&summary.id) || from.is_unsealed_here(summary.id))
            .chain(others)
        {
            let here = here.entry(summary.id).or_default();
            here.opened += 1;
            if here.opened <= TRIES {
                settled.push((summary.id, summary.content_type));
            }
        }
        if !settled.is_empty() {
            settles.settle(settled).await?;
            continue;
        }
        if again {
            continue;
        }
        let mut found = found;
        if !without.is_empty() {
            let trash = from.listing(Listing::Deleted).await?.blocks;
            let trash: HashSet<Uuid> = trash.iter().map(|summary| summary.id).collect();
            // Each comes after the one it lies in.
            let mut trashed = HashSet::new();
            for summary in &found.files {
                let parent = summary.parent.and_then(|parent| parent.block());
                if trash.contains(&summary.id) || parent.is_some_and(|it| trashed.contains(&it)) {
                    trashed.insert(summary.id);
                }
                let here = here.get_mut(&summary.id);
                let here = here.filter(|_| without.contains(&summary.id));
                if let Some(here) = here.filter(|here| here.why == Some(Why::Lost)) {
                    here.why = None;
                    if !from.holds_newest(summary).await? {
                        let trashed = trashed.contains(&summary.id);
                        found.lost.insert(summary.id, trashed);
                    }
                }
            }
            let lost = &found.lost;
            found
                .files
                .retain(|summary| !lost.contains_key(&summary.id));
        }
        return whole(from, found, &here);
    }
}

/// What `gather` did for a file.
#[derive(Default)]
struct Here {
    /// The head it was fetched at, and how often it was: others write on meanwhile.
    head: Option<CommitId>,
    times: usize,
    /// How often it held edits no commit does.
    opened: usize,
    why: Option<Why>,
}

/// `found`, or those of it that are not here whole, or that hold what the server does not have.
fn whole<S: ObjectStore>(
    from: &Peer<S>,
    mut found: Found,
    here: &HashMap<Uuid, Here>,
) -> Result<Result<Found, Vec<Lacking>>, ClientError> {
    let mut lacking = std::mem::take(&mut found.lacking);
    let all: HashSet<Uuid> = found.files.iter().map(|summary| summary.id).collect();
    let others = from.held_summaries();
    let others = (others.iter())
        .filter(|summary| !all.contains(&summary.id) && !found.lost.contains_key(&summary.id));
    for summary in found.files.iter().chain(others) {
        let block = summary.id;
        let here = here.get(&block);
        let edited = here.is_some_and(|here| here.times > TRIES || here.opened > TRIES);
        let why = match here.and_then(|here| here.why) {
            Some(why) => Some(why),
            None => kept_here(from, block)?.or(edited.then_some(Why::Unsaved)),
        };
        if let Some(why) = why {
            let name = name_of(from, summary);
            lacking.push(Lacking { block, name, why });
        }
    }
    let waiting: HashSet<Uuid> = (from
        .outbox_front(usize::MAX)
        .into_iter()
        .map(|(_, block)| block))
    .collect();
    let names: HashMap<Uuid, Option<String>> = match waiting.is_empty() {
        true => HashMap::new(),
        false => (from.held_summaries().iter())
            .filter(|summary| waiting.contains(&summary.id))
            .map(|summary| (summary.id, name_of(from, summary)))
            .collect(),
    };
    let named = |block: Uuid| names.get(&block).cloned().flatten();
    let waiting = (waiting.into_iter()).map(|block| (block, named(block), Why::Unsaved));
    let unsent = from.unsent().into_iter();
    let unsent = unsent.map(|unsent| (unsent.block, unsent.name, Why::SetAside));
    let aside = from.holding_set_aside().into_iter();
    let aside = aside.map(|(block, name)| (block, name, Why::SetAside));
    for (block, name, why) in waiting.chain(unsent).chain(aside) {
        if !lacking.iter().any(|lacking| lacking.block == block) {
            lacking.push(Lacking { block, name, why });
        }
    }
    Ok(match lacking.is_empty() {
        true => Ok(found),
        false => Err(lacking),
    })
}

/// Why what this device alone has of `block` can't be given to another account, if it has any: it
/// does not read, or no commit holds it.
fn kept_here<S: ObjectStore>(from: &Peer<S>, block: Uuid) -> Result<Option<Why>, ClientError> {
    if let Err(error) = from.check_reads(block) {
        return Why::of(error).map(Some);
    }
    Ok(from.is_unsealed_here(block).then_some(Why::Unsaved))
}

/// Gives `to`, a local account that has nothing yet, the files `found` in `from`, which is called
/// `name`: all of them or none, and then which are not here whole.
pub async fn detach<S: ObjectStore>(
    from: &Peer<S>,
    to: &Peer<S>,
    found: &Found,
    name: &str,
) -> Result<Result<(), Vec<Lacking>>, ClientError> {
    let (own, theirs) = (files(from), files(to));
    let (mut made, mut carried): (Vec<Made>, Vec<Goes>) = Default::default();
    let mut lacking = Vec::new();
    for summary in &found.files {
        // Edited since it was gathered.
        if let Some(why) = kept_here(from, summary.id)? {
            let (block, name) = (summary.id, name_of(from, summary));
            lacking.push(Lacking { block, name, why });
            continue;
        }
        let at = own.iter().position(|own| *own == summary.id);
        let brought: Result<(), ClientError> = async {
            match at {
                Some(at) => made.push(own_files(from, summary, theirs[at]).await?),
                None => {
                    let lies = summary.parent.unwrap_or(BlockParent::Detached);
                    let lost = lies.block().and_then(|over| found.lost.get(&over));
                    let lies = match lost {
                        Some(true) => BlockParent::Detached,
                        Some(false) => BlockParent::Block(own[1]),
                        None => lies,
                    };
                    let own = own.iter().position(|own| lies == BlockParent::Block(*own));
                    let lies = own.map_or(lies, |at| BlockParent::Block(theirs[at]));
                    let brings = to.brings(from, summary, None).await?;
                    carried.extend(brings.map(|brings| Goes::Brings(brings, lies)));
                }
            }
            Ok(())
        }
        .await;
        if let Err(error) = brought {
            let why = Why::of(error)?;
            let (block, name) = (summary.id, name_of(from, summary));
            lacking.push(Lacking { block, name, why });
        }
    }
    if !lacking.is_empty() {
        return Ok(Err(lacking));
    }
    to.keep_former(from, name, &[]).await?;
    let made = made.into_iter().map(Goes::Writes);
    let goes: Vec<Goes> = made.chain(carried).collect();
    to.carry(from, &goes).await?;
    Ok(Ok(()))
}

/// My files or Unfiled, which `summary` tells of in `from`, as another account's of the id `id`,
/// listing the same.
async fn own_files<S: ObjectStore>(
    from: &Peer<S>,
    summary: &BlockSummary,
    id: Uuid,
) -> Result<Made, ClientError> {
    let mut block = blank(id, summary.content_type, "");
    block.metadata = from.metadata(summary)?;
    if let Some(head) = summary
        .head
        .filter(|_| summary.content_type != UNFILED_TYPE)
    {
        let commit = from.load_head(summary.id, head).await?;
        block.content = Some(from.read_manifest(&commit.manifest).await?);
        block.references = from.content_references(summary).await?;
    }
    Ok(Made {
        block,
        parent: BlockParent::Root,
        over: None,
    })
}
