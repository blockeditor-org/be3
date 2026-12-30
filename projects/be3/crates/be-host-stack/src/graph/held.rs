//! What the mirror holds, kept with what its questions read of it, so that answering one block's
//! listing costs what is in that listing rather than what the mirror holds.

use std::ops::Deref;
use std::sync::Arc;

use be_block_graph::BlockParent;
use uuid::Uuid;

use super::{Listed, Listing, Node};

/// The blocks held, those of each parent, and how often what tells which are deleted changed.
#[derive(Clone, Debug, Default)]
pub(super) struct Nodes {
    by_id: imbl::OrdMap<Uuid, Arc<Node>>,
    below: imbl::OrdMap<BlockParent, imbl::OrdSet<Uuid>>,
    holdings: u64,
}

impl Nodes {
    pub(super) fn insert(&mut self, node: Arc<Node>) {
        let (block, parent) = (node.id, node.parent);
        let before = self.by_id.insert(block, Arc::clone(&node));
        self.compare(before.as_deref(), &node);
        self.moved(block, before.and_then(|before| before.parent), parent);
    }

    pub(super) fn remove(&mut self, block: Uuid) -> Option<Arc<Node>> {
        let removed = self.by_id.remove(&block)?;
        self.holds_anew();
        self.moved(block, removed.parent, None);
        Some(removed)
    }

    /// Changes a copy of `block`, which a `Seen` handed over may share.
    pub(super) fn change(&mut self, block: Uuid, change: impl FnOnce(&mut Node)) {
        let Some(node) = self.by_id.get_mut(&block) else {
            return;
        };
        let before = Arc::clone(node);
        change(Arc::make_mut(node));
        let after = Arc::clone(node);
        self.compare(Some(&before), &after);
        self.moved(block, before.parent, after.parent);
    }

    /// Counts what `Deletions` reads: it answers otherwise only once this is another.
    pub(super) fn holdings(&self) -> u64 {
        self.holdings
    }

    /// Something else that tells which blocks are deleted changed.
    pub(super) fn holds_anew(&mut self) {
        self.holdings += 1;
    }

    /// Whether a block is held whose parent is `parent`.
    pub(super) fn holds_some(&self, parent: Uuid) -> bool {
        self.below.contains_key(&BlockParent::Block(parent))
    }

    fn compare(&mut self, before: Option<&Node>, after: &Node) {
        let lies = |node: &Node| (node.parent, node.held, node.unplaced);
        let holds = |a: &Node, b: &Node| {
            (a.head, a.access) == (b.head, b.access) && a.references == b.references
        };
        let same = before.is_some_and(|before| {
            lies(before) == lies(after) && (!self.holds_some(after.id) || holds(before, after))
        });
        if !same {
            self.holds_anew();
        }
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

/// The listings read, and which of them hold each block.
#[derive(Clone, Debug, Default)]
pub(super) struct Listings {
    by_listing: imbl::OrdMap<Listing, Listed>,
    holding: imbl::OrdMap<Uuid, imbl::OrdSet<Listing>>,
    /// The blocks that left the last listing holding them, or lost another reason to be kept
    /// (`check`), since `take_to_check`.
    to_check: imbl::OrdSet<Uuid>,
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
