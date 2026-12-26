//! What the mirror holds, kept with what its questions read of it, so that answering one block's
//! listing costs what is in that listing rather than what the mirror holds.

use std::ops::Deref;
use std::sync::Arc;

use be_block_graph::BlockParent;
use uuid::Uuid;

use super::{Listed, Listing, Node};
use crate::diff::{Diff, MapDelta};

/// The blocks held, and those of each parent.
#[derive(Clone, Debug, Default)]
pub(super) struct Nodes {
    by_id: imbl::OrdMap<Uuid, Arc<Node>>,
    below: imbl::OrdMap<BlockParent, imbl::OrdSet<Uuid>>,
}

impl Nodes {
    pub(super) fn insert(&mut self, node: Arc<Node>) {
        let (block, parent) = (node.id, node.parent);
        let before = self.by_id.insert(block, node);
        self.moved(block, before.and_then(|before| before.parent), parent);
    }

    pub(super) fn remove(&mut self, block: Uuid) -> Option<Arc<Node>> {
        let removed = self.by_id.remove(&block)?;
        self.moved(block, removed.parent, None);
        Some(removed)
    }

    /// Changes `block`, copied first if a `Seen` handed over shares it.
    pub(super) fn change(&mut self, block: Uuid, change: impl FnOnce(&mut Node)) {
        let Some(node) = self.by_id.get_mut(&block) else {
            return;
        };
        let before = node.parent;
        let node = Arc::make_mut(node);
        change(node);
        let after = node.parent;
        self.moved(block, before, after);
    }

    /// The blocks held whose parent is `parent`.
    pub(super) fn below(&self, parent: BlockParent) -> impl Iterator<Item = &Arc<Node>> {
        self.below
            .get(&parent)
            .into_iter()
            .flat_map(imbl::OrdSet::iter)
            .filter_map(|block| self.by_id.get(block))
    }

    /// Those `listing` may hold: every block, where nothing narrows them down.
    pub(super) fn listable(&self, listing: Listing) -> Box<dyn Iterator<Item = &Arc<Node>> + '_> {
        match listing {
            Listing::Children(parent) => Box::new(self.below(parent)),
            Listing::Block(block) => Box::new(self.by_id.get(&block).into_iter()),
            Listing::References(block) => Box::new(
                self.by_id
                    .get(&block)
                    .into_iter()
                    .flat_map(|node| node.references.iter().flatten())
                    .filter_map(|reference| self.by_id.get(reference)),
            ),
            Listing::Deleted
            | Listing::Shared
            | Listing::Backrefs(_)
            | Listing::OpenSettings(_) => Box::new(self.by_id.values()),
        }
    }

    fn moved(&mut self, block: Uuid, before: Option<BlockParent>, after: Option<BlockParent>) {
        if before == after {
            return;
        }
        if let Some(before) = before
            && let Some(below) = self.below.get_mut(&before)
        {
            below.remove(&block);
            if below.is_empty() {
                self.below.remove(&before);
            }
        }
        if let Some(after) = after {
            self.below.entry(after).or_default().insert(block);
        }
    }
}

impl Deref for Nodes {
    type Target = imbl::OrdMap<Uuid, Arc<Node>>;

    fn deref(&self) -> &Self::Target {
        &self.by_id
    }
}

impl PartialEq for Nodes {
    fn eq(&self, other: &Self) -> bool {
        self.by_id == other.by_id
    }
}

impl Diff for Nodes {
    type Delta = MapDelta<Uuid, Arc<Node>>;

    fn diff(old: &Self, new: &Self) -> Option<Self::Delta> {
        Diff::diff(&old.by_id, &new.by_id)
    }

    fn apply(&mut self, delta: Self::Delta) {
        for block in delta.removed {
            self.remove(block);
        }
        for (_, node) in delta.put {
            self.insert(node);
        }
    }
}

/// The listings read, and which of them hold each block.
#[derive(Clone, Debug, Default)]
pub(super) struct Listings {
    by_listing: imbl::OrdMap<Listing, Listed>,
    holding: imbl::OrdMap<Uuid, imbl::OrdSet<Listing>>,
    /// The blocks that left the last listing holding them, or lost another reason to be kept
    /// (`check`), since `take_to_check`.
    to_check: imbl::OrdSet<Uuid>,
    /// How many blocks a listing was handed that it did not hold, or was handed without.
    #[cfg(test)]
    pub(super) changed: usize,
}

impl Listings {
    pub(super) fn insert(&mut self, listing: Listing, listed: Listed) {
        let members = listed.members.clone();
        let before = self.by_listing.insert(listing, listed);
        self.held(listing, before.map(|before| before.members), &members);
    }

    pub(super) fn remove(&mut self, listing: Listing) {
        if let Some(listed) = self.by_listing.remove(&listing) {
            for block in listed.members {
                self.let_go(listing, block);
            }
        }
    }

    /// A listing to change, but for its members, which `join`, `leave` and `hand` change.
    pub(super) fn get_mut(&mut self, listing: &Listing) -> Option<&mut Listed> {
        self.by_listing.get_mut(listing)
    }

    /// Has `listing` hold `members` and nothing else.
    pub(super) fn hand(&mut self, listing: Listing, members: imbl::OrdSet<Uuid>) {
        let Some(listed) = self.by_listing.get_mut(&listing) else {
            return;
        };
        let before = std::mem::replace(&mut listed.members, members.clone());
        self.held(listing, Some(before), &members);
    }

    /// `listing` holds `members` now, and held `before`.
    fn held(
        &mut self,
        listing: Listing,
        before: Option<imbl::OrdSet<Uuid>>,
        members: &imbl::OrdSet<Uuid>,
    ) {
        for change in before.unwrap_or_default().diff(members) {
            #[cfg(test)]
            {
                self.changed += 1;
            }
            match change {
                imbl::ordset::DiffItem::Add(block) => {
                    self.holding.entry(*block).or_default().insert(listing);
                }
                imbl::ordset::DiffItem::Remove(block) => self.let_go(listing, *block),
                imbl::ordset::DiffItem::Update { .. } => {}
            }
        }
    }

    pub(super) fn join(&mut self, listing: Listing, block: Uuid) {
        if let Some(listed) = self.by_listing.get_mut(&listing)
            && listed.members.insert(block).is_none()
        {
            self.holding.entry(block).or_default().insert(listing);
        }
    }

    pub(super) fn leave(&mut self, listing: Listing, block: Uuid) {
        if let Some(listed) = self.by_listing.get_mut(&listing)
            && listed.members.remove(&block).is_some()
        {
            self.let_go(listing, block);
        }
    }

    /// The listings that hold `block`.
    pub(super) fn holding(&self, block: Uuid) -> impl Iterator<Item = Listing> + '_ {
        self.holding
            .get(&block)
            .into_iter()
            .flat_map(imbl::OrdSet::iter)
            .copied()
    }

    /// Those that hold `node` or may, as it stands now.
    pub(super) fn of(&self, node: &Node) -> Vec<(Listing, &Listed)> {
        let kind = |of: fn(Uuid) -> Listing| {
            self.by_listing
                .range(of(Uuid::nil())..=of(Uuid::max()))
                .map(|(listing, _)| *listing)
        };
        let mut of: Vec<Listing> = self.holding(node.id).collect();
        of.extend(node.parent.map(Listing::Children));
        of.extend([Listing::Deleted, Listing::Shared, Listing::Block(node.id)]);
        of.extend(kind(Listing::Backrefs));
        of.extend(kind(Listing::References));
        of.extend(kind(Listing::OpenSettings));
        of.sort_unstable();
        of.dedup();
        of.into_iter()
            .filter_map(|listing| Some((listing, self.by_listing.get(&listing)?)))
            .collect()
    }

    /// Has `take_to_check` answer `block`.
    pub(super) fn check(&mut self, block: Uuid) {
        self.to_check.insert(block);
    }

    /// The blocks that may be held for nothing any more, once each.
    pub(super) fn take_to_check(&mut self) -> imbl::OrdSet<Uuid> {
        std::mem::take(&mut self.to_check)
    }

    /// `listing` no longer holds `block`.
    fn let_go(&mut self, listing: Listing, block: Uuid) {
        let Some(holding) = self.holding.get_mut(&block) else {
            return;
        };
        holding.remove(&listing);
        if holding.is_empty() {
            self.holding.remove(&block);
            self.check(block);
        }
    }
}

impl Deref for Listings {
    type Target = imbl::OrdMap<Listing, Listed>;

    fn deref(&self) -> &Self::Target {
        &self.by_listing
    }
}

impl PartialEq for Listings {
    fn eq(&self, other: &Self) -> bool {
        self.by_listing == other.by_listing
    }
}

/// The page is handed the listings alone and lets go of nothing itself, so what `take_to_check`
/// answers is the worker's.
impl Diff for Listings {
    type Delta = MapDelta<Listing, Listed>;

    fn diff(old: &Self, new: &Self) -> Option<Self::Delta> {
        Diff::diff(&old.by_listing, &new.by_listing)
    }

    fn apply(&mut self, delta: Self::Delta) {
        for listing in delta.removed {
            self.remove(listing);
        }
        for (listing, listed) in delta.put {
            self.insert(listing, listed);
        }
        self.to_check = imbl::OrdSet::new();
    }
}
