//! What attaching an account on a server to a local account of this device brings there
//! (projects/be3/guides/blocks/client.md, "Attaching a local account"): shown whole before anything is sent (`survey`),
//! then carried as shown (`attach`).

use std::collections::{HashMap, HashSet};

use be_block_client::peer::carry::{Goes, Made};
use be_block_client::transfer::SavedBlock;
use be_block_client::{ClientError, Peer};
use be_block_commit::CommitId;
use be_block_content::{
    BlockMetadata, BlockMove, DeletedFrom, Misread, MoveStep, MovedBlock, NAME,
};
use be_block_graph::{
    BlockParent, SEARCH_INDEX_TYPE, SETTINGS_TYPE, THUMBNAIL_TYPE, UNFILED_TYPE, WORKSPACE_TYPE,
};
use be_block_protocol::{BlockSummary, ErrorCode};
use be_block_store::{ObjectStore, StoreError};
use be_sdk_type_api::{Change, Description};
use uuid::Uuid;

use crate::transfer::Asked;

mod places;

use places::{Place, Places};

/// Why nothing is attached.
#[derive(Debug)]
pub enum NotAttached {
    /// Files belong to another account, or there is no room for all (`Survey`).
    Stopped,
    /// It brings something else than was shown.
    Changed,
    /// Why a type module does not list what goes into a folder.
    Unlisted(String),
    /// None of the ids (`PLACES`) for the workspace made for My files and Unfiled is free.
    NoPlace,
    Failed(ClientError),
}

/// How many ids are tried for the workspace made for My files and Unfiled, and the folder in it:
/// it is the server that says which are taken.
pub(crate) const PLACES: u128 = 32;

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
    /// On both sides and moved here, to this place there.
    Moved { to: BlockParent },
    /// Deleted there, and it comes back to this place: it was changed here, or what lies in it was.
    Back { to: BlockParent },
    /// New, in this block that is there.
    Added { inside: Uuid },
    /// Another's there, who does not let this account edit it, if it may know who: nothing is
    /// attached while there is one.
    Another { of: Option<Uuid> },
    /// Not carried: it stays in the local account, with what is new in it.
    Stays(Why),
}

/// Why a file stays in the local account (`Arrives::Stays`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Why {
    /// It is damaged, or lies in what is not to be found.
    Unread,
    /// The server no longer has all it lists of it, so nobody does.
    Lost,
    /// A newer version of the app wrote it.
    Newer,
    /// What the server says of it, which has it too, is not what its signed logs say.
    Forged,
    /// It holds edits that were never saved.
    Unsaved,
    /// It holds what was set aside, as it could not be sent or read.
    SetAside,
    /// Its log went on in both places.
    BothWrote,
    /// This device has no key yet for what the server has of it, or of what it goes into.
    Locked,
}

impl Why {
    /// Why a block that `error` met is not carried: `error` again where it says nothing of the
    /// block.
    pub(crate) fn of(error: ClientError) -> Result<Self, ClientError> {
        match error {
            ClientError::NotYet(_) => Ok(Self::Unsaved),
            ClientError::Contended => Ok(Self::BothWrote),
            ClientError::MissingObject(_)
            | ClientError::Store(StoreError::MissingObject(_))
            | ClientError::Locked(_) => Ok(Self::Unread),
            ClientError::Newer(_) => Ok(Self::Newer),
            ClientError::Forged(_) | ClientError::Withheld(_) | ClientError::LogForked(_) => {
                Ok(Self::Forged)
            }
            error => match error.misread() {
                Some(Misread::Newer) => Ok(Self::Newer),
                Some(Misread::Damaged) => Ok(Self::Unread),
                None => Err(error),
            },
        }
    }
}

/// A block of the local account that arrives, with all that is new in it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Row {
    /// None for what lay in My files and Unfiled.
    pub block: Option<Uuid>,
    pub name: Option<String>,
    pub arrives: Arrives,
    /// Who else reads what it goes onto or into, and so sees it too.
    pub shared: Option<Shared>,
    /// What the account has where it goes, if only the account reads that.
    pub there: Option<There>,
    /// Of `block` and what is new in it.
    pub blocks: u64,
    /// At most: what the account's space already holds of it counts too.
    pub bytes: u64,
}

/// What the account has where a file goes (`Row::there`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum There {
    /// The workspace it goes into, by its name.
    In(Option<String>),
    /// A workspace of the same name as the one that arrives.
    SameName,
}

/// A block that others were let into, as its signed logs say (`Peer::shared_at`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Shared {
    pub block: Uuid,
    pub name: Option<String>,
    /// Whose it is, if this account may know.
    pub owner: Option<Uuid>,
}

/// A file that both sides have, and that was moved or deleted there alone: it stays where it is
/// there.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Apart {
    pub block: Uuid,
    pub name: Option<String>,
    pub lies: Lies,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Lies {
    Elsewhere,
    /// In the trash of the local account alone.
    TrashedHere,
    /// In the trash of the account on the server alone.
    TrashedThere,
}

/// The type modules, as a comparison asks them to list what goes into a folder.
pub trait Lists {
    /// The type of a folder called `name`.
    fn folder(&mut self, name: &str) -> Asked<'_, Option<Uuid>>;

    /// `content`, of a block of type `kind`, after `change`, and what that says of itself: none
    /// where a block of that type lists no other.
    fn list(
        &mut self,
        kind: Uuid,
        content: Option<Vec<u8>>,
        change: Change,
    ) -> Asked<'_, Result<Option<(Vec<u8>, Description)>, String>>;
}

/// The name of the local account, and of what is made for the files of its My files and Unfiled
/// where the account on the server has its own.
pub struct Names {
    pub account: String,
    pub workspace: String,
    pub unfiled: String,
}

/// What attaching brings (`survey`).
pub struct Survey {
    pub rows: Vec<Row>,
    pub apart: Vec<Apart>,
    /// The bytes the account has room for: none where there is no limit.
    pub room: Option<u64>,
    made: Vec<Made>,
    goes: Vec<Goes>,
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

    /// The workspaces that are new to the account, whose `own` My files and Unfiled are not.
    fn arriving(&self, own: &[Uuid; 2]) -> impl Iterator<Item = Uuid> {
        let rows = (self.rows.iter()).filter(|row| row.arrives == Arrives::Workspace);
        let made = (self.made.iter()).filter(|made| made.over.is_none());
        let made = made.filter(|made| made.parent == BlockParent::Root);
        let made = made.map(|made| made.block.id);
        (rows.filter_map(|row| row.block)).chain(made.filter(|made| !own.contains(made)))
    }

    fn row(&mut self, row: Row) -> usize {
        self.rows.push(row);
        self.rows.len() - 1
    }
}

/// Puts in the outbox of `to` all that `from` brings, which is what `shown` tells, or nothing.
/// Done again after a stop, it brings what is not there yet.
pub async fn attach<S: ObjectStore>(
    from: &Peer<S>,
    to: &Peer<S>,
    modules: &mut impl Lists,
    names: &Names,
    shown: &[Row],
) -> Result<(), NotAttached> {
    let survey = survey(from, to, modules, names).await?;
    if survey.rows != shown {
        return Err(NotAttached::Changed);
    }
    if survey.stopped() {
        return Err(NotAttached::Stopped);
    }
    // Every device of an account makes the same My files and Unfiled: one it doesn't have yet is
    // asked for at once, as one another device made meanwhile would have what it lists here refused.
    let own = files(to);
    for made in (survey.made.iter()).filter(|made| own.contains(&made.block.id)) {
        let made = &made.block;
        if !to.known_summaries(&[made.id]).await?.is_empty() {
            continue;
        }
        let (kind, metadata) = (made.block_type, &made.metadata);
        let created = to.create_block(made.id, kind, BlockParent::Root, metadata, false);
        match created.await {
            Ok(_) | Err(ClientError::Refused(ErrorCode::BlockAlreadyExists, _)) => {}
            Err(error) => return Err(error.into()),
        }
    }
    // Before they are carried: a stop in between leaves it named, and carried again.
    if !survey.rows.is_empty() {
        let workspaces: Vec<Uuid> = survey.arriving(&own).collect();
        to.keep_former(from, &names.account, &workspaces).await?;
    }
    let made = survey.made.into_iter().map(Goes::Writes);
    let goes: Vec<Goes> = made.chain(survey.goes).collect();
    match to.carry(from, &goes).await {
        Err(ClientError::Contended) => Err(NotAttached::Changed),
        carried => Ok(carried?),
    }
}

/// Has My files of `peer`'s account, online, list none of `blocks`, which another account took over:
/// it would go on showing each as one it may not open.
pub async fn unlist<S: ObjectStore>(
    peer: &Peer<S>,
    modules: &mut impl Lists,
    blocks: &[Uuid],
) -> Result<(), NotAttached> {
    let [files, _] = files(peer);
    let there = known(peer, &[files]).await?;
    if !there.contains_key(&files) {
        return Ok(());
    }
    let mut into = Into {
        to: peer,
        modules,
        there: &there,
        leaves: HashMap::from([(files, blocks.to_vec())]),
    };
    let files = blank(files, WORKSPACE_TYPE, "My files");
    if let Some(made) = into.listed(files, BlockParent::Root, &[]).await? {
        peer.carry(peer, &[Goes::Writes(made)]).await?;
        peer.drain(|_| false).await?;
    }
    Ok(())
}

/// My files and Unfiled of `peer`'s account.
pub(crate) fn files<S: ObjectStore>(peer: &Peer<S>) -> [Uuid; 2] {
    let (organization, account) = (peer.organization(), peer.account());
    [
        be_block::my_files(organization, account),
        be_block::unfiled(organization, account),
    ]
}

/// Compares `from`, a local account, with `to`, an account on a server: nothing is sent, and
/// nothing kept. Settings and the account's own block, which `to` has of its own, and what is
/// drawn from other blocks are left out.
pub async fn survey<S: ObjectStore>(
    from: &Peer<S>,
    to: &Peer<S>,
    modules: &mut impl Lists,
    names: &Names,
) -> Result<Survey, NotAttached> {
    let held = from.held_summaries();
    let (own, theirs) = (files(from), files(to));
    // Those of every local account are the same: what is made in their place is this one's, and
    // something else each `time` it is made again.
    let beside = |time: u128| {
        let time = Uuid::from_u128(time);
        [
            be_block::my_files(time, from.account()),
            be_block::unfiled(time, from.account()),
        ]
    };
    let Walked { order, lost } = walk(&held);
    let order: Vec<&BlockSummary> = (order.into_iter())
        .filter(|summary| !own.contains(&summary.id))
        .collect();

    let ids: Vec<Uuid> = (order.iter().map(|summary| summary.id))
        .chain(theirs)
        .chain(beside(0))
        .collect();
    let mut there = known(to, &ids).await?;
    let unknown: Vec<Uuid> = (ids.into_iter())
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
    let detached = (from.former_accounts().iter()).any(|(account, _)| *account == to.account());
    let mut in_own = !there.contains_key(&beside(0)[0]) && (empty || came_from_there || detached);
    // Whoever made one under its id first would read all that goes into it.
    for files in theirs.iter().filter_map(|files| there.get(files)) {
        in_own = in_own && is_mine(to, files).await?;
    }
    let mut places = theirs;
    let mut asides = vec![theirs];
    if !in_own {
        // Kept are those that lie as `Into::beside` makes them, the workspace with those at the top
        // and the folder in it. They may be another account's, which this local account was
        // attached to before or which made them for what goes into them, or were deleted or moved
        // since.
        let mut time = 0;
        let mut taken: HashSet<Uuid> = taken.intersection(&beside(0).into()).copied().collect();
        for at in 0..2 {
            loop {
                let place = beside(time)[at];
                let free = match there.get(&place) {
                    Some(block) => {
                        let within = (at == 1).then_some(places[0]);
                        is_mine(to, block).await? && lies_as_made(to, &there, block, within).await?
                    }
                    None => !taken.contains(&place),
                };
                if free {
                    places[at] = place;
                    break;
                }
                time += 1;
                if time == PLACES {
                    return Err(NotAttached::NoPlace);
                }
                there.extend(known(to, &beside(time)).await?);
                taken.extend(to.ids_taken(&beside(time)).await?);
            }
        }
        asides.extend((0..=time).map(beside));
    }

    let storage = to.storage().await?;
    let mut survey = Survey {
        rows: Vec::new(),
        apart: Vec::new(),
        room: (storage.quota).map(|most| most.saturating_sub(storage.held + storage.pending)),
        made: Vec::new(),
        goes: Vec::new(),
    };
    let stand_for: HashSet<Uuid> = asides.iter().map(|pair| pair[0]).collect();
    let mut lies = Places::new((from, to), &order, &there, (own, places, asides)).await?;
    let mut goes: Vec<(usize, Goes)> = Vec::new();
    // The row of each block that both have, and the blocks of which something goes.
    let mut told: HashMap<Uuid, usize> = HashMap::new();
    let mut brought: HashSet<Uuid> = HashSet::new();
    // What goes from each My files there.
    let mut leaves: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
    let row = |summary: &BlockSummary, arrives, shared, blocks, bytes| Row {
        block: Some(summary.id),
        name: name_of(from, summary),
        arrives,
        shared,
        there: None,
        blocks,
        bytes,
    };
    // The row each new block counts in.
    let mut counted_in: HashMap<Uuid, usize> = HashMap::new();
    let mut my_files = None;
    // Who else reads each block that something new goes into (`goes_onto`).
    let mut readers: HashMap<Uuid, Result<Option<Shared>, Why>> = HashMap::new();
    // What comes into My files and into Unfiled.
    let mut into_files: [Vec<Uuid>; 2] = Default::default();
    for (order_at, summary) in order.iter().copied().enumerate() {
        let block = summary.id;
        if taken.contains(&block) {
            let at = survey.row(row(summary, Arrives::Another { of: None }, None, 1, 0));
            counted_in.insert(block, at);
            continue;
        }
        let all_there = &there;
        let there = there.get(&block);
        let brings = match to.brings(from, summary, there).await {
            Ok(brings) => Ok(brings),
            Err(error) => Err(Why::of(error)?),
        };
        if let Some(there) = there {
            let above = summary.parent.and_then(|parent| parent.block());
            let listed = above.is_some_and(|above| brought.contains(&above));
            let mut place = lies.of(summary, there, listed).await?;
            let changed = !matches!(brings, Ok(None));
            if !there.access.can_edit() && changed {
                let another = Arrives::Another { of: there.author };
                survey.row(row(summary, another, None, 1, 0));
                continue;
            }
            // Who else reads where it goes reads it from then on.
            let mut readers_there = None;
            if let Place::Moves(into) = place {
                let stays = |at: &usize| matches!(survey.rows[*at].arrives, Arrives::Stays(_));
                let into = into.block();
                let reads = match into.and_then(|into| all_there.get(&into)) {
                    Some(into) => goes_onto(to, into).await?,
                    None => Ok(None),
                };
                match reads {
                    Ok(reads)
                        if !into.is_some_and(|into| counted_in.get(&into).is_some_and(stays)) =>
                    {
                        readers_there = reads;
                    }
                    _ => place = Place::Stays(Lies::Elsewhere),
                }
            }
            if let Place::Stays(lies) = place {
                let name = name_of(from, summary);
                survey.apart.push(Apart { block, name, lies });
            }
            let arrives = match place {
                Place::Moves(to) if !lies.is_gone(block) => Arrives::Moved { to },
                Place::Moves(_) | Place::LetGo | Place::Unlisted => Arrives::Deleted,
                Place::Same | Place::Stays(_) if changed => Arrives::Changed,
                Place::Same | Place::Stays(_) => continue,
            };
            let onto = goes_onto(to, there).await?;
            let (brings, shared) = match onto.and_then(|shared| Ok((brings?, shared))) {
                Ok(both) => both,
                // What is new in it stays too, as nothing there would list it.
                Err(why) => {
                    let at = survey.row(row(summary, Arrives::Stays(why), None, 1, 0));
                    counted_in.insert(block, at);
                    continue;
                }
            };
            if let Place::Moves(into) = place {
                lies.moves(block, into);
                goes.push((order_at, Goes::Moves(block, into)));
                if let Some(files) = lies_in(summary, &own).filter(|_| !lies.is_gone(block)) {
                    into_files[files].push(block);
                }
            }
            if let (Place::Moves(_) | Place::Unlisted, Some(BlockParent::Block(files))) =
                (place, there.parent)
                && stand_for.contains(&files)
            {
                leaves.entry(files).or_default().push(block);
            }
            let bytes = match brings.is_some() {
                true => summary.size.saturating_sub(there.size),
                false => 0,
            };
            if let Some(brings) = brings {
                brought.insert(block);
                goes.push((order_at, Goes::Brings(brings, BlockParent::Detached)));
            }
            let shared = readers_there.or(shared);
            told.insert(block, survey.row(row(summary, arrives, shared, 1, bytes)));
            continue;
        }
        let brings = brings.and_then(|brings| brings.ok_or(Why::Unread));
        let lay_in = lies_in(summary, &own);
        let parent = match lay_in {
            Some(at) => BlockParent::Block(places[at]),
            None => summary.parent.unwrap_or_default(),
        };
        let known = parent.block().and_then(|parent| counted_in.get(&parent));
        let known = known.copied().filter(|_| lay_in.is_none());
        let onto = parent.block().filter(|_| known.is_none());
        // A folder not there yet for what is loose is made in the workspace.
        let made_in = lay_in.filter(|_| !in_own).map(|_| places[0]);
        let onto =
            onto.and_then(|inside| (all_there.get(&inside)).or_else(|| all_there.get(&made_in?)));
        if let Some(onto) = onto.filter(|onto| !onto.access.can_edit()) {
            let another = Arrives::Another { of: onto.author };
            let at = survey.row(row(summary, another, None, 1, 0));
            counted_in.insert(block, at);
            continue;
        }
        if let Some(onto) = onto
            && !readers.contains_key(&onto.id)
        {
            readers.insert(onto.id, goes_onto(to, onto).await?);
        }
        let shared = onto.map_or(Ok(None), |onto| readers[&onto.id].clone());
        let stays = |at: usize| matches!(survey.rows[at].arrives, Arrives::Stays(_));
        let (at, brings) = match (brings, known) {
            (_, Some(at)) if stays(at) => (at, None),
            (Err(why), _) => {
                let stays = row(summary, Arrives::Stays(why), None, 0, 0);
                (survey.row(stays), None)
            }
            (Ok(_), None) if let Err(why) = shared => {
                let stays = row(summary, Arrives::Stays(why), None, 0, 0);
                (survey.row(stays), None)
            }
            (Ok(brings), Some(at)) => (at, Some(brings)),
            (Ok(brings), None) if lay_in.is_some() => {
                let at = *my_files.get_or_insert_with(|| {
                    survey.row(Row {
                        block: None,
                        name: (!in_own).then(|| names.workspace.clone()),
                        arrives: Arrives::MyFiles { own: in_own },
                        shared: None,
                        there: None,
                        blocks: 0,
                        bytes: 0,
                    })
                });
                let others = &mut survey.rows[at].shared;
                *others = others.take().or(shared.ok().flatten());
                (at, Some(brings))
            }
            (Ok(brings), None) => {
                let arrives = match parent {
                    BlockParent::Root => Arrives::Workspace,
                    BlockParent::Detached => Arrives::Deleted,
                    BlockParent::Block(inside) => Arrives::Added { inside },
                };
                let shared = shared.ok().flatten();
                (
                    survey.row(row(summary, arrives, shared, 0, 0)),
                    Some(brings),
                )
            }
        };
        survey.rows[at].blocks += 1;
        counted_in.insert(block, at);
        if let Some(brings) = brings {
            survey.rows[at].bytes += summary.size;
            goes.push((order_at, Goes::Brings(brings, parent)));
            if let Some(files) = lay_in {
                into_files[files].push(block);
            }
        }
    }
    // What was deleted there comes back where something goes to it, or into it.
    let places_of: HashMap<Uuid, usize> = (order.iter().enumerate())
        .map(|(at, summary)| (summary.id, at))
        .collect();
    let mut again: Vec<(Uuid, Vec<Uuid>)> = Vec::new();
    for summary in &order {
        let at = told.get(&summary.id).or(counted_in.get(&summary.id));
        let goes_there = at.is_some_and(|at| {
            let arrives = survey.rows[*at].arrives;
            !matches!(arrives, Arrives::Stays(_) | Arrives::Another { .. })
        });
        if !goes_there || lies.is_gone(summary.id) {
            continue;
        }
        for back in lies.back(summary.id).await? {
            let (at, above) = (places_of[&back], order[places_of[&back]].parent);
            let above = above.unwrap_or_default();
            let into = lies.there(above);
            let over = above.block().and_then(|above| counted_in.get(&above));
            let stays = over.and_then(|over| match survey.rows[*over].arrives {
                Arrives::Stays(why) => Some(why),
                _ => None,
            });
            let readers = match into.block().and_then(|into| there.get(&into)) {
                Some(into) => goes_onto(to, into).await?,
                None => Ok(None),
            };
            survey.apart.retain(|apart| apart.block != back);
            let row_at = *told
                .entry(back)
                .or_insert_with(|| survey.row(row(order[at], Arrives::Changed, None, 1, 0)));
            let told = &mut survey.rows[row_at];
            let readers = match (stays, readers) {
                (None, Ok(readers)) => readers,
                (Some(why), _) | (None, Err(why)) => {
                    told.arrives = Arrives::Stays(why);
                    continue;
                }
            };
            told.arrives = Arrives::Back { to: into };
            told.shared = readers.or(told.shared.take());
            if there.get(&back).and_then(|there| there.parent) != Some(into) {
                goes.push((at, Goes::Moves(back, into)));
            }
            match (
                own.iter().position(|own| above.block() == Some(*own)),
                above,
            ) {
                (Some(files), _) => into_files[files].push(back),
                (None, BlockParent::Block(above)) => {
                    match again.iter_mut().find(|(block, _)| *block == above) {
                        Some((_, blocks)) => blocks.push(back),
                        None => again.push((above, vec![back])),
                    }
                }
                _ => {}
            }
        }
    }
    let stay: HashSet<Option<Uuid>> = (survey.rows.iter())
        .filter(|row| matches!(row.arrives, Arrives::Stays(_)))
        .map(|row| row.block)
        .collect();
    let unread = unread(from, &lost).into_iter();
    (survey.rows).extend(unread.filter(|row| !stay.contains(&row.block)));
    // What the account's own My files and Unfiled say themselves goes nowhere, so nothing of them
    // may be unread: without it, all in My files is taken as listed.
    let mut listed = Vec::new();
    for summary in held.iter().filter(|summary| own.contains(&summary.id)) {
        let read = async {
            to.brings(from, summary, None).await?;
            from.content_references(summary).await
        };
        match read.await {
            Ok(lists) if summary.id == own[0] => listed = lists,
            Ok(_) => {}
            Err(error) => {
                let why = Why::of(error)?;
                survey.row(row(summary, Arrives::Stays(why), None, 1, 0));
                if summary.id == own[0] {
                    listed.clone_from(&into_files[0]);
                }
            }
        }
    }
    let mut into = Into {
        to,
        modules,
        there: &there,
        leaves,
    };
    let mut lists = Vec::new();
    for (above, blocks) in again {
        let above = order[places_of[&above]];
        if let Some(made) = into.again(from, above, &blocks).await? {
            lists.push(Goes::Lists(made));
            continue;
        }
        // It takes none back, so they go where one goes whose place is gone.
        for back in blocks {
            let unfiled = BlockParent::Block(places[1]);
            survey.rows[told[&back]].arrives = Arrives::Back { to: unfiled };
            goes.retain(|(_, goes)| !matches!(goes, Goes::Moves(block, _) if *block == back));
            goes.push((places_of[&back], Goes::Moves(back, unfiled)));
            into_files[1].push(back);
        }
    }
    goes.sort_by_key(|(at, _)| *at);
    survey.goes = (goes.into_iter().map(|(_, goes)| goes))
        .chain(lists)
        .collect();
    let made = match in_own {
        true => "My files",
        false => &names.workspace,
    };
    meet(&mut lies, &mut survey.rows, made).await?;
    let [filed, loose] = into_files;
    // In the order My files lists them: one it doesn't is in the trash, and stays there.
    let filed: HashSet<Uuid> = filed.into_iter().collect();
    let listed: Vec<Uuid> = (listed.into_iter())
        .filter(|block| filed.contains(block))
        .collect();
    survey.made = match in_own {
        _ if filed.is_empty() && loose.is_empty() => Vec::new(),
        true => into.own(theirs, &listed, !loose.is_empty()).await?,
        false => into.beside(places, names, listed, &loose).await?,
    };
    let left: Vec<Uuid> = into.leaves.keys().copied().collect();
    for files in left {
        if let Some(files) = there.get(&files)
            && is_mine(to, files).await?
        {
            let files = blank(files.id, files.content_type, "");
            let made = into.listed(files, BlockParent::Root, &[]).await?;
            survey.made.extend(made);
        }
    }
    Ok(survey)
}

/// Says of each of `rows` that only the account reads what it has where that goes: the workspace for
/// what lay in My files is called `made` where it is yet to be made.
async fn meet<S: ObjectStore>(
    lies: &mut Places<'_, S>,
    rows: &mut [Row],
    made: &str,
) -> Result<(), ClientError> {
    let to = lies.to;
    let arrives = |row: &&mut Row| row.arrives == Arrives::Workspace && row.name.is_some();
    let mut arriving = rows.iter_mut().filter(arrives).peekable();
    if arriving.peek().is_some() {
        let top = be_block_protocol::Listing::Children(BlockParent::Root);
        let workspaces = to.listing(top).await?.blocks;
        let workspaces =
            (workspaces.iter()).filter(|summary| be_block::is_workspace_type(summary.content_type));
        let names: HashSet<String> = workspaces.filter_map(|it| name_of(to, it)).collect();
        for row in arriving.filter(|row| (row.name.as_ref()).is_some_and(|it| names.contains(it))) {
            row.there = Some(There::SameName);
        }
    }
    for row in rows.iter_mut().filter(|row| row.shared.is_none()) {
        row.there = match row.arrives {
            Arrives::Added { inside }
            | Arrives::Moved {
                to: BlockParent::Block(inside),
            }
            | Arrives::Back {
                to: BlockParent::Block(inside),
            } => Some(There::In(lies.workspace_over(inside, made).await?)),
            _ => continue,
        };
    }
    Ok(())
}

pub(crate) fn name_of<S: ObjectStore>(peer: &Peer<S>, summary: &BlockSummary) -> Option<String> {
    (peer.metadata(summary).ok()).and_then(|metadata| metadata.name())
}

/// The rows of what stays in `from` beside what was compared: the blocks that say nothing of
/// themselves, the `lost` ones by what they lie in, and the edits that were set aside.
fn unread<S: ObjectStore>(from: &Peer<S>, lost: &[&BlockSummary]) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut stays =
        |block, name, why, blocks| match rows.iter_mut().find(|row| row.block == Some(block)) {
            Some(row) => row.blocks += blocks,
            None => rows.push(Row {
                block: Some(block),
                name,
                arrives: Arrives::Stays(why),
                shared: None,
                there: None,
                blocks,
                bytes: 0,
            }),
        };
    for (block, _) in from.unsummarized() {
        let why = from.check_reads(block).map_err(Why::of);
        let why = why.err().and_then(Result::ok).unwrap_or(Why::Unread);
        stays(block, None, why, 1);
    }
    for summary in lost {
        let inside = summary.parent.and_then(|parent| parent.block());
        stays(inside.unwrap_or(summary.id), None, Why::Unread, 1);
    }
    for unsent in from.unsent() {
        stays(unsent.block, unsent.name, Why::SetAside, 1);
    }
    for (block, name) in from.holding_set_aside() {
        stays(block, name, Why::SetAside, 1);
    }
    rows
}

/// The files of an account.
pub(crate) struct Walked<'a> {
    /// Each after the one it lies in.
    pub(crate) order: Vec<&'a BlockSummary>,
    /// Those that lie in what is not to be found, or in themselves.
    pub(crate) lost: Vec<&'a BlockSummary>,
}

/// The files among `held`, all blocks of an account's.
pub(crate) fn walk(held: &[BlockSummary]) -> Walked<'_> {
    let left_out = |summary: &BlockSummary| {
        let kind = summary.content_type;
        let top = matches!(
            summary.parent,
            Some(BlockParent::Root | BlockParent::Detached)
        );
        [THUMBNAIL_TYPE, SEARCH_INDEX_TYPE].contains(&kind)
            || (top && kind == SETTINGS_TYPE)
            || (top && kind != UNFILED_TYPE && !be_block::is_workspace_type(kind))
    };
    let mut sorted: Vec<&BlockSummary> = held.iter().collect();
    sorted.sort_unstable_by_key(|summary| summary.id);
    let mut lost = Vec::new();
    let mut lying: HashMap<BlockParent, Vec<&BlockSummary>> = HashMap::new();
    for summary in sorted {
        match summary.parent {
            Some(parent) => lying.entry(parent).or_default().push(summary),
            None => lost.push(summary),
        }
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
    lost.extend(lying.into_values().flatten());
    lost.sort_unstable_by_key(|summary| summary.id);
    Walked { order, lost }
}

/// Whether the block `there` tells of is this account's, as its signed logs say, not the server.
async fn is_mine<S: ObjectStore>(to: &Peer<S>, there: &BlockSummary) -> Result<bool, ClientError> {
    match to.signed_onto(there, there.owner_only).await {
        Ok(owner) => Ok(owner == to.account()),
        Err(error) => Why::of(error).map(|_| false),
    }
}

/// Who else reads what goes onto or into the block `there` tells of, as its signed logs say.
async fn goes_onto<S: ObjectStore>(
    to: &Peer<S>,
    there: &BlockSummary,
) -> Result<Result<Option<Shared>, Why>, ClientError> {
    let shared = async {
        to.signed_onto(there, there.owner_only).await?;
        let Some((block, owner)) = to.shared_at(there.id).await? else {
            return Ok(None);
        };
        let name = name_of(to, &to.summary(block).await?);
        Ok(Some(Shared { block, name, owner }))
    };
    match shared.await {
        Ok(shared) => Ok(Ok(shared)),
        Err(ClientError::Locked(_)) => Ok(Err(Why::Locked)),
        Err(error) => Why::of(error).map(Err),
    }
}

/// Whether `block` lies where `Into::beside` makes it: at the top, or listed in the workspace
/// `within`, which `there` tells of if it is there.
async fn lies_as_made<S: ObjectStore>(
    to: &Peer<S>,
    there: &HashMap<Uuid, BlockSummary>,
    block: &BlockSummary,
    within: Option<Uuid>,
) -> Result<bool, ClientError> {
    let above = within.map_or(BlockParent::Root, BlockParent::Block);
    if block.parent != Some(above) {
        return Ok(false);
    }
    match within.and_then(|within| there.get(&within)) {
        Some(workspace) => Ok((to.content_references(workspace).await?).contains(&block.id)),
        None => Ok(within.is_none()),
    }
}

/// What `to` has of `blocks`, by their ids, its keys read.
async fn known<S: ObjectStore>(
    to: &Peer<S>,
    blocks: &[Uuid],
) -> Result<HashMap<Uuid, BlockSummary>, ClientError> {
    let known = to.known_summaries(blocks).await?;
    to.learn(&known).await?;
    Ok((known.into_iter())
        .map(|summary| (summary.id, summary))
        .collect())
}

pub(crate) fn blank(id: Uuid, block_type: Uuid, name: &str) -> SavedBlock {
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
struct Into<'a, S: ObjectStore, M: Lists> {
    to: &'a Peer<S>,
    modules: &'a mut M,
    /// What `to` has of the blocks compared.
    there: &'a HashMap<Uuid, BlockSummary>,
    /// What each My files there lists no longer.
    leaves: HashMap<Uuid, Vec<Uuid>>,
}

impl<S: ObjectStore, M: Lists> Into<'_, S, M> {
    /// What the account's own My files and Unfiled, `files`, need for `listed` to come into the first,
    /// and `loose` things into the second.
    async fn own(
        &mut self,
        files: [Uuid; 2],
        listed: &[Uuid],
        loose: bool,
    ) -> Result<Vec<Made>, NotAttached> {
        let [files, unfiled] = files;
        let files = blank(files, WORKSPACE_TYPE, "My files");
        let mut made = Vec::new();
        made.extend(self.listed(files, BlockParent::Root, listed).await?);
        if loose {
            let section = be_block::FilesSection::Unfiled;
            let unfiled = SavedBlock {
                metadata: section.metadata(),
                ..blank(unfiled, section.block_type(), section.name())
            };
            made.extend(self.listed(unfiled, BlockParent::Root, &[]).await?);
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
        let mut folders = None;
        if !loose.is_empty() {
            listed.push(folder);
            let kind = self.modules.folder(&names.unfiled).await;
            let kind = kind.ok_or_else(|| NotAttached::Unlisted("no type is a folder".into()))?;
            let made = blank(folder, kind, &names.unfiled);
            let parent = BlockParent::Block(workspace);
            folders = self.listed(made, parent, loose).await?;
        }
        let made = blank(workspace, WORKSPACE_TYPE, &names.workspace);
        let made = self.listed(made, BlockParent::Root, &listed).await?;
        Ok(made.into_iter().chain(folders).collect())
    }

    /// The block `made`, or what the account has of it, listing `children` after what it holds,
    /// and none of what leaves it: none where it is there and does so already.
    async fn listed(
        &mut self,
        mut made: SavedBlock,
        parent: BlockParent,
        children: &[Uuid],
    ) -> Result<Option<Made>, NotAttached> {
        let (mut over, mut lists) = (None, HashSet::new());
        if let Some(there) = self.there.get(&made.id) {
            lists.extend(self.to.content_references(there).await?);
            over = self.to.head_of(there);
            made = held(self.to, there, over).await?;
        }
        let gone = self.leaves.remove(&made.id).unwrap_or_default();
        let gone: Vec<Uuid> = (gone.into_iter())
            .filter(|block| lists.contains(block))
            .collect();
        let new: Vec<Uuid> = (children.iter().copied())
            .filter(|child| !lists.contains(child))
            .collect();
        if new.is_empty() && gone.is_empty() && self.there.contains_key(&made.id) {
            return Ok(None);
        }
        for (blocks, into) in [(gone, false), (new, true)] {
            if !blocks.is_empty() && !self.relist(&mut made, &blocks, into).await? {
                let kind = made.block_type;
                let none = format!("a block of type {kind} lists no other");
                return Err(NotAttached::Unlisted(none));
            }
        }
        Ok(Some(Made {
            block: made,
            parent,
            over,
        }))
    }

    /// What `from` has of the block `summary` tells of, listing `blocks` anew, which the same block
    /// there lists no longer: merged, they are listed. None where it can't.
    async fn again<F: ObjectStore>(
        &mut self,
        from: &Peer<F>,
        summary: &BlockSummary,
        blocks: &[Uuid],
    ) -> Result<Option<Made>, NotAttached> {
        let over = from.newest(summary);
        let mut made = held(from, summary, over).await?;
        for into in [false, true] {
            if !matches!(self.relist(&mut made, blocks, into).await, Ok(true)) {
                return Ok(None);
            }
        }
        Ok(Some(Made {
            block: made,
            parent: summary.parent.unwrap_or_default(),
            over,
        }))
    }

    /// Has `made` take `blocks` in (`into`), or let them go: whether a block of its type can.
    async fn relist(
        &mut self,
        made: &mut SavedBlock,
        blocks: &[Uuid],
        into: bool,
    ) -> Result<bool, NotAttached> {
        let parent = Some(DeletedFrom::Block(made.id));
        let blocks = blocks.iter().map(|block| MovedBlock {
            block: *block,
            parent,
        });
        let change = Change::Move {
            of: BlockMove {
                id: Uuid::now_v7(),
                blocks: blocks.collect(),
                from: (!into).then_some(made.id),
                to: into.then_some(made.id),
            },
            step: MoveStep::Made,
            into,
            made: None,
        };
        let content = made.content.take();
        let listed = self.modules.list(made.block_type, content, change).await;
        let Some((listed, described)) = listed.map_err(NotAttached::Unlisted)? else {
            return Ok(false);
        };
        made.content = Some(listed);
        made.references = described.references;
        made.metadata.derived = described.derived;
        Ok(true)
    }
}

/// The block `summary` tells of as `peer` has it at `head`.
async fn held<S: ObjectStore>(
    peer: &Peer<S>,
    summary: &BlockSummary,
    head: Option<CommitId>,
) -> Result<SavedBlock, ClientError> {
    let mut block = blank(summary.id, summary.content_type, "");
    block.metadata = peer.metadata(summary)?;
    if let Some(head) = head {
        let manifest = peer.load_head(summary.id, head).await?.manifest;
        block.content = Some(peer.read_manifest(&manifest).await?);
    }
    Ok(block)
}
