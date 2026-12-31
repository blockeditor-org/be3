//! What attaching an account on a server to a local account of this device brings there
//! (projects/be3/plans/attaching_an_account.md): shown whole before anything is sent (`survey`),
//! then carried as shown (`Survey::attach`).

use std::collections::{HashMap, HashSet};

use be_block_client::peer::carry::Made;
use be_block_client::transfer::SavedBlock;
use be_block_client::{ClientError, Peer};
use be_block_content::be_block_model::local_client;
use be_block_content::{BlockMetadata, ChildChange, NAME};
use be_block_graph::{
    BlockParent, SEARCH_INDEX_TYPE, SETTINGS_TYPE, THUMBNAIL_TYPE, UNFILED_TYPE, WORKSPACE_TYPE,
};
use be_block_protocol::{BlockSummary, ErrorCode};
use be_block_store::ObjectStore;
use be_sdk_type_api::Change;
use uuid::Uuid;

use crate::Modules;

/// Why nothing is attached.
#[derive(Debug)]
pub enum NotAttached {
    /// Files belong to another account, or there is no room for all (`Survey`).
    Stopped,
    /// The local account changed since it was surveyed.
    Changed,
    /// This block lies in one that this device does not read.
    Unplaced(Uuid),
    /// Why a type module does not list what goes into a folder.
    Unlisted(String),
    Failed(ClientError),
}

impl From<ClientError> for NotAttached {
    fn from(error: ClientError) -> Self {
        Self::Failed(error)
    }
}

/// What becomes of the files of a `Row`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arrives {
    /// A workspace, beside those there.
    Workspace,
    /// What lay in My files and Unfiled: in the account's own, or in a workspace made for it.
    MyFiles { own: bool },
    /// Deleted here, so deleted there.
    Deleted,
    /// On both sides and changed here.
    Changed,
    /// New, in this block that is there.
    Added { inside: Uuid },
    /// Changed here, and another's there, who lets this account edit it.
    Shared { by: Option<Uuid> },
    /// Another's there, who does not let this account edit it, if it may know who: nothing is
    /// attached while there is one.
    Another { of: Option<Uuid> },
}

/// A block of the local account that arrives, with all that is new in it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Row {
    /// None for what lay in My files and Unfiled.
    pub block: Option<Uuid>,
    pub name: Option<String>,
    pub arrives: Arrives,
    /// Of `block` and what is new in it.
    pub blocks: u64,
    /// At most: what the account's space already holds of it counts too.
    pub bytes: u64,
}

/// The names of what is made for the files of My files and Unfiled where the account has its own.
pub struct Names {
    pub workspace: String,
    pub unfiled: String,
}

/// What attaching brings (`survey`).
pub struct Survey {
    pub rows: Vec<Row>,
    /// The bytes the account has room for: none where there is no limit.
    pub room: Option<u64>,
    /// Each block of the local account and where it lies in it.
    found: Vec<(Uuid, Option<BlockParent>)>,
    made: Vec<Made>,
    carried: Vec<(Uuid, BlockParent)>,
}

impl Survey {
    /// The bytes there is no room for.
    pub fn lacks(&self) -> u64 {
        let wanted: u64 = self.rows.iter().map(|row| row.bytes).sum();
        (self.room).map_or(0, |room| wanted.saturating_sub(room))
    }

    pub fn stopped(&self) -> bool {
        let another = |row: &Row| matches!(row.arrives, Arrives::Another { .. });
        self.lacks() > 0 || self.rows.iter().any(another)
    }

    /// Puts all it shows in the outbox of `to`, or nothing. Surveyed again after a stop, it shows
    /// nothing where all of it is there.
    pub async fn attach<S: ObjectStore>(
        &self,
        from: &Peer<S>,
        to: &Peer<S>,
    ) -> Result<(), NotAttached> {
        if self.stopped() {
            return Err(NotAttached::Stopped);
        }
        if places(&from.held_summaries()) != self.found {
            return Err(NotAttached::Changed);
        }
        Ok(to.carry(from, &self.made, &self.carried).await?)
    }
}

fn places(summaries: &[BlockSummary]) -> Vec<(Uuid, Option<BlockParent>)> {
    let mut places: Vec<_> = (summaries.iter())
        .map(|summary| (summary.id, summary.parent))
        .collect();
    places.sort_unstable_by_key(|(block, _)| *block);
    places
}

/// Compares `from`, a local account, with `to`, an account on a server: nothing is sent, and
/// nothing kept. Settings and the account's own block, which `to` has of its own, and what is
/// drawn from other blocks are left out.
pub async fn survey<S: ObjectStore>(
    from: &Peer<S>,
    to: &Peer<S>,
    modules: &mut Modules,
    names: &Names,
) -> Result<Survey, NotAttached> {
    let held = from.held_summaries();
    let found = places(&held);
    let files = |peer: &Peer<S>| {
        let (organization, account) = (peer.organization(), peer.account());
        [
            be_block::my_files(organization, account),
            be_block::unfiled(organization, account),
        ]
    };
    let (own, theirs) = (files(from), files(to));
    let order: Vec<&BlockSummary> = (walk(&held)?.into_iter())
        .filter(|summary| !own.contains(&summary.id))
        .collect();

    let ids: Vec<Uuid> = order.iter().map(|summary| summary.id).collect();
    let asked: Vec<Uuid> = ids.iter().chain(&theirs).copied().collect();
    let known = to.known_summaries(&asked).await?;
    to.learn(&known).await?;
    let there: HashMap<Uuid, BlockSummary> = (known.into_iter())
        .map(|summary| (summary.id, summary))
        .collect();
    let unknown: Vec<Uuid> = (ids.iter().copied())
        .filter(|block| !there.contains_key(block))
        .collect();
    let taken: HashSet<Uuid> = to.ids_taken(&unknown).await?.into_iter().collect();

    let lies_in = |summary: &BlockSummary, files: &[Uuid; 2]| {
        let parent = summary.parent.and_then(|parent| parent.block());
        parent.and_then(|parent| files.iter().position(|files| *files == parent))
    };
    let came_from_there = order.iter().any(|summary| {
        lies_in(summary, &own).is_some()
            && (there.get(&summary.id)).is_some_and(|there| lies_in(there, &theirs).is_some())
    });
    let mut empty = true;
    for files in theirs.iter().filter(|files| there.contains_key(files)) {
        let listing = be_block_protocol::Listing::Children(BlockParent::Block(*files));
        empty &= to.listing(listing).await?.blocks.is_empty();
    }
    let in_own = empty || came_from_there;
    let places = match in_own {
        true => theirs,
        false => [(); 2].map(|()| Uuid::now_v7()),
    };

    let storage = to.storage().await?;
    let mut survey = Survey {
        rows: Vec::new(),
        room: (storage.quota).map(|most| most.saturating_sub(storage.held + storage.pending)),
        found,
        made: Vec::new(),
        carried: Vec::new(),
    };
    // The row each new block counts in.
    let mut counted_in: HashMap<Uuid, usize> = HashMap::new();
    let mut my_files = None;
    // What comes into My files and into Unfiled.
    let mut into: [Vec<Uuid>; 2] = Default::default();
    for summary in order {
        let block = summary.id;
        let row = |arrives, blocks, bytes| -> Result<Row, ClientError> {
            Ok(Row {
                block: Some(block),
                name: from.metadata(summary)?.name(),
                arrives,
                blocks,
                bytes,
            })
        };
        if let Some(there) = there.get(&block) {
            let another = match mine(to, there).await? {
                true => None,
                false => Some(there.author),
            };
            if !there.access.can_edit() {
                let of = another.unwrap_or(there.author);
                survey.rows.push(row(Arrives::Another { of }, 1, 0)?);
            } else if to.has_less_than(from, there).await? {
                let arrives = another.map_or(Arrives::Changed, |by| Arrives::Shared { by });
                let bytes = summary.size.saturating_sub(there.size);
                survey.rows.push(row(arrives, 1, bytes)?);
                let lies = there.parent.unwrap_or(BlockParent::Detached);
                survey.carried.push((block, lies));
            }
            continue;
        }
        if taken.contains(&block) {
            survey.rows.push(row(Arrives::Another { of: None }, 1, 0)?);
            counted_in.insert(block, survey.rows.len() - 1);
            continue;
        }
        let lay_in = lies_in(summary, &own);
        let parent = match (lay_in, summary.parent) {
            (Some(at), _) => BlockParent::Block(places[at]),
            (None, Some(parent)) => parent,
            (None, None) => return Err(NotAttached::Unplaced(block)),
        };
        let known = parent.block().and_then(|parent| counted_in.get(&parent));
        let at = match (lay_in, known) {
            (Some(at), _) => {
                into[at].push(block);
                *my_files.get_or_insert_with(|| {
                    survey.rows.push(Row {
                        block: None,
                        name: (!in_own).then(|| names.workspace.clone()),
                        arrives: Arrives::MyFiles { own: in_own },
                        blocks: 0,
                        bytes: 0,
                    });
                    survey.rows.len() - 1
                })
            }
            (None, Some(row)) => *row,
            (None, None) => {
                let arrives = match parent {
                    BlockParent::Root => Arrives::Workspace,
                    BlockParent::Detached => Arrives::Deleted,
                    BlockParent::Block(inside) => Arrives::Added { inside },
                };
                survey.rows.push(row(arrives, 0, 0)?);
                survey.rows.len() - 1
            }
        };
        survey.rows[at].blocks += 1;
        survey.rows[at].bytes += summary.size;
        counted_in.insert(block, at);
        survey.carried.push((block, parent));
    }
    if my_files.is_none() {
        return Ok(survey);
    }
    let [filed, loose] = into;
    // In the order My files lists them: one it doesn't is in the trash, and stays there.
    let listed = match held.iter().find(|summary| summary.id == own[0]) {
        Some(summary) => from.content_references(summary).await?,
        None => Vec::new(),
    };
    let listed: Vec<Uuid> = (listed.into_iter())
        .filter(|block| filed.contains(block))
        .collect();
    let mut into = Into { to, modules };
    survey.made = match in_own {
        true => into.own(theirs, &there, &listed, !loose.is_empty()).await?,
        false => into.beside(places, names, listed, &loose).await?,
    };
    Ok(survey)
}

/// Those of `held`, all blocks of a local account, that are its files, each after the one
/// it lies in.
fn walk<'a>(held: &'a [BlockSummary]) -> Result<Vec<&'a BlockSummary>, NotAttached> {
    let left_out = |summary: &BlockSummary| {
        let kind = summary.content_type;
        let top = matches!(
            summary.parent,
            Some(BlockParent::Root | BlockParent::Detached)
        );
        summary.owner_only
            || [THUMBNAIL_TYPE, SEARCH_INDEX_TYPE].contains(&kind)
            || (top && kind == SETTINGS_TYPE)
            || (top && kind != UNFILED_TYPE && !be_block::is_workspace_type(kind))
    };
    let mut sorted: Vec<&BlockSummary> = held.iter().collect();
    sorted.sort_unstable_by_key(|summary| summary.id);
    let mut lying: HashMap<BlockParent, Vec<&BlockSummary>> = HashMap::new();
    for summary in sorted.into_iter() {
        let parent = summary.parent.ok_or(NotAttached::Unplaced(summary.id))?;
        lying.entry(parent).or_default().push(summary);
    }
    let mut order = Vec::with_capacity(held.len());
    let mut level: Vec<(&BlockSummary, bool)> = [BlockParent::Root, BlockParent::Detached]
        .into_iter()
        .flat_map(|top| lying.remove(&top).unwrap_or_default())
        .map(|summary| (summary, !left_out(summary)))
        .collect();
    while !level.is_empty() {
        let mut below = Vec::new();
        for (summary, goes) in level {
            order.extend(goes.then_some(summary));
            let children = lying.remove(&BlockParent::Block(summary.id));
            let children = children.into_iter().flatten();
            below.extend(children.map(|child| (child, goes && !left_out(child))));
        }
        level = below;
    }
    // What lies in a block that isn't here, or that lies in itself.
    match lying.into_values().flatten().next() {
        Some(lost) => Err(NotAttached::Unplaced(lost.id)),
        None => Ok(order),
    }
}

/// Whether the block `there` tells of is this account's: it made it, or one it lies in, as what lies
/// in a workspace handed over goes on naming who made it.
async fn mine<S: ObjectStore>(to: &Peer<S>, there: &BlockSummary) -> Result<bool, ClientError> {
    let mut seen = HashSet::new();
    let mut at = there.clone();
    loop {
        if at.author == Some(to.account()) {
            return Ok(true);
        }
        let Some(above) = at.parent.and_then(|parent| parent.block()) else {
            return Ok(false);
        };
        if !seen.insert(above) {
            return Ok(false);
        }
        at = match to.summary(above).await {
            Ok(summary) => summary,
            Err(ClientError::Refused(
                ErrorCode::BlockNotFound | ErrorCode::PermissionDenied,
                _,
            )) => return Ok(false),
            Err(error) => return Err(error),
        };
    }
}

fn blank(id: Uuid, block_type: Uuid, name: &str) -> SavedBlock {
    let mut metadata = BlockMetadata::default();
    metadata.insert(&NAME, &name.to_owned());
    SavedBlock {
        id,
        block_type,
        parent: None,
        metadata,
        references: Vec::new(),
        content: None,
        log: Vec::new(),
    }
}

/// Makes the lists of what comes from My files and Unfiled, in the account they go to.
struct Into<'a, S: ObjectStore> {
    to: &'a Peer<S>,
    modules: &'a mut Modules,
}

impl<S: ObjectStore> Into<'_, S> {
    /// What the account's own My files and Unfiled, `files`, need for `listed` to come into the first,
    /// and `loose` things into the second.
    async fn own(
        &mut self,
        files: [Uuid; 2],
        there: &HashMap<Uuid, BlockSummary>,
        listed: &[Uuid],
        loose: bool,
    ) -> Result<Vec<Made>, NotAttached> {
        let [files, unfiled] = files;
        let mut made = Vec::new();
        made.extend(match there.get(&files) {
            Some(there) => self.listed_there(there, listed).await?,
            None => {
                let files = blank(files, WORKSPACE_TYPE, "My files");
                Some(self.listed(files, BlockParent::Root, listed).await?)
            }
        });
        if loose && !there.contains_key(&unfiled) {
            let unfiled = blank(unfiled, UNFILED_TYPE, "Unfiled");
            made.push(self.listed(unfiled, BlockParent::Root, &[]).await?);
        }
        Ok(made)
    }

    /// A workspace that lists `listed`, and a folder in it for `loose` things, by the ids `places`.
    async fn beside(
        &mut self,
        places: [Uuid; 2],
        names: &Names,
        mut listed: Vec<Uuid>,
        loose: &[Uuid],
    ) -> Result<Vec<Made>, NotAttached> {
        let [workspace, folder] = places;
        let mut folders = Vec::new();
        if !loose.is_empty() {
            listed.push(folder);
            let kind = self.modules.claims(&names.unfiled, &[], true).await;
            let kind = kind.ok_or_else(|| NotAttached::Unlisted("no type is a folder".into()))?;
            let made = blank(folder, kind, &names.unfiled);
            let parent = BlockParent::Block(workspace);
            folders.push(self.listed(made, parent, loose).await?);
        }
        let made = blank(workspace, WORKSPACE_TYPE, &names.workspace);
        let mut made = vec![self.listed(made, BlockParent::Root, &listed).await?];
        made.extend(folders);
        Ok(made)
    }

    /// `made`, which lists `children` after what it holds already.
    async fn listed(
        &mut self,
        mut made: SavedBlock,
        parent: BlockParent,
        children: &[Uuid],
    ) -> Result<Made, NotAttached> {
        let kind = made.block_type;
        for child in children {
            let add = Change::Child(ChildChange::Add(*child));
            let content = made.content.clone();
            let listed = self.modules.apply(kind, content, local_client(), add).await;
            let listed = listed.map_err(NotAttached::Unlisted)?;
            made.content = Some(listed.ok_or_else(|| {
                NotAttached::Unlisted(format!("a block of type {kind} lists no other"))
            })?);
        }
        if let Some(content) = &made.content {
            let organization = self.to.organization();
            let described = self.modules.describe(kind, content, organization).await;
            let described = described.map_err(NotAttached::Unlisted)?;
            made.references = described.references;
            made.metadata.derived = described.derived;
        }
        Ok(Made {
            block: made,
            parent,
            over: None,
        })
    }

    /// The block `there` tells of, listing those of `children` it doesn't yet: none where it lists
    /// them all.
    async fn listed_there(
        &mut self,
        there: &BlockSummary,
        children: &[Uuid],
    ) -> Result<Option<Made>, NotAttached> {
        let lists = self.to.content_references(there).await?;
        let children: Vec<Uuid> = (children.iter().copied())
            .filter(|child| !lists.contains(child))
            .collect();
        if children.is_empty() {
            return Ok(None);
        }
        let over = self.to.head_of(there);
        let content = match over {
            Some(head) => {
                let manifest = self.to.load_head(there.id, head).await?.manifest;
                Some(self.to.read_manifest(&manifest).await?)
            }
            None => None,
        };
        let holds = SavedBlock {
            metadata: self.to.metadata(there)?,
            content,
            ..blank(there.id, there.content_type, "")
        };
        let parent = there.parent.unwrap_or(BlockParent::Root);
        let made = self.listed(holds, parent, &children).await?;
        Ok(Some(Made { over, ..made }))
    }
}
