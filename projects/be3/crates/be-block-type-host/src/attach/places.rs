//! Where the files that both accounts have lie once the local one is attached
//! (projects/be3/guides/blocks/client.md, "Attaching a local account"): one moved or deleted on one
//! side since the two parted is so on both, where both moved it it goes where it is here, and one
//! deleted there and changed here comes back.

use std::collections::{HashMap, HashSet};

use be_block_client::{ClientError, Peer};
use be_block_graph::BlockParent;
use be_block_protocol::{BlockSummary, Listing};
use be_block_store::ObjectStore;
use uuid::Uuid;

use super::{Lies, name_of};

/// What becomes of where a file lies that both sides have.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Place {
    /// It lies in the same place, or in the trash, in both.
    Same,
    /// It stays where it is there.
    Stays(Lies),
    /// It was moved here, to this place there.
    Moves(BlockParent),
    /// What it lies in no longer lists it here: the changes of that take it out there too.
    LetGo,
    /// It is gone from My files here, which is never sent.
    Unlisted,
}

pub(super) struct Places<'a, S: ObjectStore> {
    from: &'a Peer<S>,
    pub(super) to: &'a Peer<S>,
    /// My files and Unfiled of the local account, and where what lies in them goes.
    own: [Uuid; 2],
    goes: [Uuid; 2],
    /// Each pair of blocks there that stands for those two.
    stand_for: Vec<[Uuid; 2]>,
    here: HashMap<Uuid, &'a BlockSummary>,
    there: &'a HashMap<Uuid, BlockSummary>,
    /// What lies at the top of the trash of each.
    trash_here: HashSet<Uuid>,
    trash_there: HashSet<Uuid>,
    /// What lies in the trash here, all within what does among them.
    gone: HashSet<Uuid>,
    /// Where those go that move.
    moves: HashMap<Uuid, BlockParent>,
    /// Where blocks lie that the account has and the local one does not.
    beside: HashMap<Uuid, BlockParent>,
    /// What My files here listed when the local account was made.
    first: Option<HashSet<Uuid>>,
}

impl<'a, S: ObjectStore> Places<'a, S> {
    /// `order` has each block of the local account after the one it lies in.
    pub(super) async fn new(
        (from, to): (&'a Peer<S>, &'a Peer<S>),
        order: &[&'a BlockSummary],
        there: &'a HashMap<Uuid, BlockSummary>,
        (own, goes, stand_for): ([Uuid; 2], [Uuid; 2], Vec<[Uuid; 2]>),
    ) -> Result<Self, ClientError> {
        let trash = |listed: be_block_client::peer::Listed| {
            let blocks = listed.blocks.into_iter();
            blocks.map(|summary| summary.id).collect::<HashSet<Uuid>>()
        };
        let trash_here = trash(from.listing(Listing::Deleted).await?);
        let trash_there = trash(to.listing(Listing::Deleted).await?);
        let mut gone = HashSet::new();
        for summary in order {
            let parent = summary.parent.and_then(|parent| parent.block());
            if trash_here.contains(&summary.id) || parent.is_some_and(|it| gone.contains(&it)) {
                gone.insert(summary.id);
            }
        }
        Ok(Self {
            from,
            to,
            own,
            goes,
            stand_for,
            here: (order.iter())
                .map(|summary| (summary.id, *summary))
                .collect(),
            there,
            trash_here,
            trash_there,
            gone,
            moves: HashMap::new(),
            beside: HashMap::new(),
            first: None,
        })
    }

    /// Where what lies in `here` goes.
    pub(super) fn there(&self, here: BlockParent) -> BlockParent {
        let own = self.own.iter();
        match own
            .zip(self.goes)
            .find(|(own, _)| here.block() == Some(**own))
        {
            Some((_, goes)) => BlockParent::Block(goes),
            None => here,
        }
    }

    /// The place here that `there` is.
    fn here(&self, there: BlockParent) -> BlockParent {
        let at = |pair: &[Uuid; 2]| pair.iter().position(|it| there.block() == Some(*it));
        match self.stand_for.iter().find_map(at) {
            Some(at) => BlockParent::Block(self.own[at]),
            None => there,
        }
    }

    /// Whether `block` lies in the trash here, in what does among them.
    pub(super) fn is_gone(&self, block: Uuid) -> bool {
        self.gone.contains(&block)
    }

    /// What becomes of the place of the block `summary` tells of here and `there` there. `brought`
    /// is whether what it lies in here brings changes.
    pub(super) async fn of(
        &mut self,
        summary: &BlockSummary,
        there: &BlockSummary,
        brought: bool,
    ) -> Result<Place, ClientError> {
        let (Some(here), Some(lies)) = (summary.parent, there.parent) else {
            return Ok(Place::Same);
        };
        let block = summary.id;
        let trashed = (
            self.trash_here.contains(&block),
            self.trash_there.contains(&block),
        );
        let apart = Place::Stays(match trashed {
            (true, true) => return Ok(Place::Same),
            (true, false) => Lies::TrashedHere,
            (false, true) => Lies::TrashedThere,
            (false, false) => Lies::Elsewhere,
        });
        if here != self.here(lies) {
            let to = self.there(here);
            let moves = there.access.can_manage()
                && self.was_moved(summary).await?
                && !self.lies_in(to, block).await?;
            return Ok(match moves {
                true => Place::Moves(to),
                false => apart,
            });
        }
        Ok(match apart {
            Place::Stays(Lies::Elsewhere) => Place::Same,
            Place::Stays(Lies::TrashedHere) if here == BlockParent::Block(self.own[0]) => {
                if !self.listed_first().await?.contains(&block) {
                    return Ok(apart);
                }
                let files = lies.block().and_then(|files| self.there.get(&files));
                match files {
                    Some(files) if self.to.content_references(files).await?.contains(&block) => {
                        Place::Unlisted
                    }
                    // That waits to be sent.
                    _ => Place::Same,
                }
            }
            Place::Stays(Lies::TrashedHere) if brought => Place::LetGo,
            apart => apart,
        })
    }

    /// Notes that `block` moves `to`.
    pub(super) fn moves(&mut self, block: Uuid, to: BlockParent) {
        self.moves.insert(block, to);
    }

    /// Whether the place here of the block `summary` tells of is one that the account does not know:
    /// it was moved there since the two accounts parted, or the other had the file from another
    /// account. The log here begins where it lay then, and there it says each move since.
    async fn was_moved(&self, summary: &BlockSummary) -> Result<bool, ClientError> {
        let here = summary.parent;
        let was = self.from.lay_in(summary.id).await?;
        let was = was.first().copied().flatten();
        if was.is_none() {
            return Ok(false);
        }
        let there = self.to.lay_in(summary.id).await?;
        let there: Vec<_> = (there.iter())
            .map(|lay| lay.map(|lay| self.here(lay)))
            .collect();
        let parted = there.iter().rposition(|lay| *lay == was);
        let since = &there[parted.map_or(0, |at| at + 1)..];
        Ok((was != here || parted.is_none()) && !since.contains(&here))
    }

    async fn listed_first(&mut self) -> Result<&HashSet<Uuid>, ClientError> {
        if self.first.is_none() {
            let files = self.from.known_summary(self.own[0]);
            let first = match &files {
                Some(files) => self.from.oldest(files)?,
                None => None,
            };
            let listed = match first {
                Some(first) => self.from.references_of(self.own[0], &first).await?,
                None => Vec::new(),
            };
            self.first = Some(listed.into_iter().collect());
        }
        Ok(self.first.get_or_insert_default())
    }

    /// Where `block` lies there once all that moves did: none where nothing says.
    async fn over(&mut self, block: Uuid) -> Result<Option<BlockParent>, ClientError> {
        let known = self.moves.get(&block).or_else(|| self.beside.get(&block));
        if let Some(lies) = known {
            return Ok(Some(*lies));
        }
        if let Some(there) = self.there.get(&block) {
            return Ok(there.parent);
        }
        if let Some(here) = self.here.get(&block) {
            return Ok(here.parent.map(|here| self.there(here)));
        }
        if self.goes.contains(&block) {
            return Ok(None);
        }
        let lies = self.to.summary(block).await?.parent;
        if let Some(lies) = lies {
            self.beside.insert(block, lies);
        }
        Ok(lies)
    }

    /// Whether `place` is `block`, or lies in it there.
    async fn lies_in(&mut self, place: BlockParent, block: Uuid) -> Result<bool, ClientError> {
        let (mut at, mut passed) = (place, HashSet::new());
        while let BlockParent::Block(over) = at
            && passed.insert(over)
        {
            if over == block {
                return Ok(true);
            }
            at = self.over(over).await?.unwrap_or_default();
        }
        Ok(false)
    }

    /// The name of the workspace that `block` lies in there, or is, with all that moves moved: `made`
    /// where that is the one made for what lay in My files.
    pub(super) async fn workspace_over(
        &mut self,
        block: Uuid,
        made: &str,
    ) -> Result<Option<String>, ClientError> {
        let (mut top, mut passed) = (block, HashSet::from([block]));
        while let Some(BlockParent::Block(over)) = self.over(top).await?
            && passed.insert(over)
        {
            top = over;
        }
        Ok(match (self.there.get(&top), self.here.get(&top)) {
            (Some(there), _) => name_of(self.to, there),
            (None, Some(here)) => name_of(self.from, here),
            (None, None) if self.goes.contains(&top) => Some(made.to_owned()),
            (None, None) => name_of(self.to, &self.to.summary(top).await?),
        })
    }

    /// The blocks that have to come out of the trash there for what was made or changed in `block`
    /// not to lie in it, each where it lies here, and that it does now.
    pub(super) async fn back(&mut self, block: Uuid) -> Result<Vec<Uuid>, ClientError> {
        let mut back = Vec::new();
        if self.trash_there.is_empty() {
            return Ok(back);
        }
        // The last one the local account has too.
        let mut known = None;
        let (mut at, mut passed) = (Some(block), HashSet::new());
        while let Some(block) = at.filter(|block| passed.insert(*block)) {
            known = self.here.get(&block).copied().or(known);
            let trashed = self.trash_there.contains(&block) && !self.moves.contains_key(&block);
            let Some(here) = known.filter(|_| trashed) else {
                at = self.over(block).await?.and_then(|over| over.block());
                continue;
            };
            let Some(there) = self.there.get(&here.id) else {
                break;
            };
            if self.gone.contains(&here.id) || !there.access.can_manage() {
                break;
            }
            let to = self.there(here.parent.unwrap_or_default());
            self.moves(here.id, to);
            back.push(here.id);
            at = to.block();
        }
        Ok(back)
    }
}
