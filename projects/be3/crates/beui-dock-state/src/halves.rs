//! Which documents of a tab a dock that shows one tab at a time shows together, and where a document
//! goes to be shown so.

use be_lib_geometry::{Direction, Side};

use super::{
    DockDrop, DockShape, DockState, DockStep, Entry, GroupId, LeafId, SplitId, SplitSize,
    TabDocuments, TabId, Tree,
};

/// The share of the first half as two come to be shown together.
const EVEN: f32 = 0.5;

/// The two panes of a tab that show together, in the order they lie in it, and the share of the
/// first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockHalves {
    pub first: LeafId,
    pub second: LeafId,
    pub share: f32,
}

impl DockHalves {
    /// The other of the two, if `leaf` is one of them.
    pub fn beside(&self, leaf: LeafId) -> Option<LeafId> {
        match leaf {
            leaf if leaf == self.first => Some(self.second),
            leaf if leaf == self.second => Some(self.first),
            _ => None,
        }
    }
}

impl LeafId {
    /// What a dock that shows one tab at a time shows it in, whichever pane of the layout that is.
    pub const STACK: Self = Self(0);
}

impl SplitId {
    /// What parts the two panes shown together, which need not be split from each other.
    pub const HALVES: Self = Self(0);
}

impl DockState {
    /// The panes shown together where the tab shown would be, if they are: the one with the focus and
    /// the one of the same tab that was shown last before it.
    pub fn halves(&self) -> Option<DockHalves> {
        let (group, shown) = self.held_in_tab(self.stacked_tab()?)?;
        let share = self.share_of(group)?;
        let leaves = self.tree_leaves(Tree::Group(group));
        let recent = self.recent.iter().filter_map(|tab| self.held_in_tab(*tab));
        let other = recent
            .map(|(_, leaf)| leaf)
            .chain(leaves.iter().copied())
            .find(|leaf| *leaf != shown && leaves.contains(leaf))?;
        let mut halves = leaves
            .into_iter()
            .filter(|leaf| [shown, other].contains(leaf));
        Some(DockHalves {
            first: halves.next()?,
            second: halves.next()?,
            share,
        })
    }

    /// What a dock that shows one tab at a time lays out, the halves of it `along` its length.
    pub fn stack_shape(&self, along: Direction) -> DockShape {
        match self.halves() {
            Some(DockHalves {
                first,
                second,
                share,
            }) => DockShape::Split {
                id: SplitId::HALVES,
                direction: along,
                size: SplitSize::Fraction(share),
                first: Box::new(DockShape::Leaf(first)),
                second: Box::new(DockShape::Leaf(second)),
            },
            None => DockShape::Leaf(LeafId::STACK),
        }
    }

    /// The tab shown in `leaf`, one of the halves or `LeafId::STACK`.
    pub fn stacked_in(&self, leaf: LeafId) -> Option<TabId> {
        match leaf {
            LeafId::STACK => self.stacked_tab(),
            leaf => {
                let entry = self.active_entry(leaf)?;
                // Where the focus is in it, which may be in a pane beside its stage.
                let focused = self.focused_tab();
                let within = |tab: &TabId| self.held_in_tab(*tab).map(|(_, leaf)| leaf);
                let focused = focused.filter(|tab| within(tab) == Some(leaf));
                focused.or_else(|| self.shown_tab(entry))
            }
        }
    }

    /// The documents `leaf`, one of the halves or `LeafId::STACK`, goes through, and which of them
    /// `tab` is.
    pub fn documents_in(&self, leaf: LeafId, tab: TabId) -> TabDocuments {
        let mut all = self.documents_of(Entry::Tab(tab));
        if leaf != LeafId::STACK {
            let shown = all.shown();
            let held = self.entries(leaf);
            all.documents.retain(|entry| held.contains(entry));
            if all.documents.is_empty() {
                all.documents.push(shown);
            }
            let mut documents = all.documents.iter();
            all.at = documents.position(|entry| *entry == shown).unwrap_or(0);
        }
        all
    }

    /// Where back goes from `leaf`, one of the halves or `LeafId::STACK`.
    pub fn back_in(&self, leaf: LeafId) -> Option<DockStep> {
        self.back_beside(self.stacked_in(leaf)?)
    }

    /// Where back goes from `tab`, shown now: nowhere while the other half shows that page.
    pub fn back_beside(&self, tab: TabId) -> Option<DockStep> {
        let step = self.back_from(tab)?;
        (!self.stacked_tabs().contains(&step.from)).then_some(step)
    }

    /// The tabs a dock that shows one tab at a time shows: one, or that of each half.
    pub fn stacked_tabs(&self) -> Vec<TabId> {
        match self.halves() {
            Some(halves) => [halves.first, halves.second]
                .into_iter()
                .filter_map(|leaf| self.stacked_in(leaf))
                .collect(),
            None => self.stacked_tab().into_iter().collect(),
        }
    }

    /// The tabs whose bars are around both halves: those of the docks that hold the two.
    pub fn owners_of_both(&self) -> Vec<TabId> {
        let Some(halves) = self.halves() else {
            return Vec::new();
        };
        let owners = |leaf| self.stacked_in(leaf).map(|tab| self.page_owners(tab));
        let mut both = owners(halves.first).unwrap_or_default();
        let second = owners(halves.second).unwrap_or_default();
        both.retain(|owner| second.contains(owner));
        both
    }

    /// Puts the document that came to the front since `before` in `half`, one of the two that showed
    /// then, where it can be put there.
    pub fn put_beside_half(&mut self, before: &DockState, half: LeafId) {
        let side = before.halves().map(|halves| match halves.first == half {
            true => Side::Above,
            false => Side::Below,
        });
        let (Some(side), Some(came), Some(was)) =
            (side, self.stacked_tab(), before.stacked_in(half))
        else {
            return;
        };
        self.show_again(was);
        let entry = self.tab_of(came);
        match self.admits_half(entry, side) {
            true => self.drop_half(entry, side),
            false => self.show(came),
        }
    }

    /// The pane of the tab shown, on `side` of the one that shows alone, that has `entry` already.
    fn pane_beside(&self, entry: Entry, side: Side) -> Option<LeafId> {
        let (group, shown) = self.held_in_tab(self.stacked_tab()?)?;
        let leaf = self.locate(entry)?.0;
        let leaves = self.tree_leaves(Tree::Group(group));
        let at = |leaf| leaves.iter().position(|held| *held == leaf);
        let (at, shown) = (at(leaf)?, at(shown)?);
        let there = match side.leads() {
            true => at < shown,
            false => at > shown,
        };
        (there && self.halves().is_none()).then_some(leaf)
    }

    pub(super) fn admits_half(&self, entry: Entry, side: Side) -> bool {
        self.pane_beside(entry, side).is_some()
            || (self.half_drop(entry, side)).is_some_and(|drop| self.admits(entry, drop))
    }

    /// Shows `entry` on `side`, together with what is shown now. A pane there that has it already
    /// stays as it is.
    pub(super) fn drop_half(&mut self, entry: Entry, side: Side) {
        if !self.admits_half(entry, side) {
            return;
        }
        if self.pane_beside(entry, side).is_some() {
            self.show_entry(entry);
        } else if let Some(drop) = self.half_drop(entry, side) {
            self.drop_entry(entry, drop);
        }
        self.show_halves();
    }

    /// Where the document `entry` goes to show on `side`, next to what is shown now. It takes the
    /// place of the half there, whose document stays beside it in its pane.
    fn half_drop(&self, entry: Entry, side: Side) -> Option<DockDrop> {
        if let Some(halves) = self.halves() {
            let (there, here) = match side.leads() {
                true => (halves.first, halves.second),
                false => (halves.second, halves.first),
            };
            let showing = |leaf| self.active_entry(leaf) == Some(entry);
            return match (showing(there), showing(here)) {
                (true, _) => None,
                (_, true) => Some(DockDrop::Split { leaf: there, side }),
                _ => Some(DockDrop::Tab {
                    leaf: there,
                    index: self.entries(there).len(),
                }),
            };
        }
        let shown = self.stacked_tab()?;
        let onto = self.documents_of(Entry::Tab(shown)).shown();
        if onto == entry {
            return None;
        }
        Some(match self.held_in_tab(shown) {
            Some((_, leaf)) => DockDrop::Split { leaf, side },
            None => DockDrop::Within {
                leaf: self.locate(onto)?.0,
                onto,
                side,
            },
        })
    }

    /// Has the panes of the tab shown show together, as a document was put beside it.
    fn show_halves(&mut self) {
        let Some(group) = self.stacked_group() else {
            return;
        };
        if self.tree_leaves(Tree::Group(group)).len() > 1 {
            let share = self.share_of(group).unwrap_or(EVEN);
            self.set_share(group, Some(share));
        }
    }

    /// The half with the focus, or `LeafId::STACK` where one tab shows alone.
    pub fn stacked_leaf(&self) -> LeafId {
        let focused = self.stacked_tab().filter(|_| self.halves().is_some());
        let focused = focused.and_then(|tab| self.held_in_tab(tab));
        focused.map_or(LeafId::STACK, |(_, leaf)| leaf)
    }

    /// Gives the first half `share` of the room, or shows the one with the focus alone.
    pub fn share_halves(&mut self, share: Option<f32>) {
        if let Some(group) = self.stacked_group() {
            self.set_share(group, share);
        }
    }

    /// Whether `tab` would show where a half is.
    pub(super) fn in_halves(&self, tab: TabId) -> bool {
        let halves = self.halves();
        halves
            .zip(self.held_in_tab(tab))
            .is_some_and(|(halves, (_, leaf))| halves.beside(leaf).is_some())
    }

    pub(super) fn show_alone(&mut self, tab: TabId) {
        if let Some((group, _)) = self.held_in_tab(tab) {
            self.set_share(group, None);
        }
    }

    /// The tabs of several documents whose panes show together, by the keys of their groups, and the
    /// share of the first of the two.
    pub fn together(&self) -> &[(String, f32)] {
        &self.together
    }

    pub(super) fn share_of(&self, group: GroupId) -> Option<f32> {
        let key = self.group_key(group)?;
        let mut together = self.together.iter();
        together
            .find(|(held, _)| held == key)
            .map(|(_, share)| *share)
    }

    /// Shows `leaf`, one of the halves, alone.
    pub fn show_half(&mut self, leaf: LeafId) {
        self.focus_half(leaf);
        self.share_halves(None);
    }

    /// Goes to `leaf`, one of the halves, with the focus where it was in it.
    pub fn focus_half(&mut self, leaf: LeafId) {
        if self.stacked_leaf() != leaf
            && let Some(entry) = self.active_entry(leaf)
        {
            self.show_entry(entry);
        }
    }

    fn stacked_group(&self) -> Option<GroupId> {
        Some(self.held_in_tab(self.stacked_tab()?)?.0)
    }

    pub(super) fn set_share(&mut self, group: GroupId, share: Option<f32>) {
        let Some(key) = self.group_key(group).map(str::to_owned) else {
            return;
        };
        let mut together = std::mem::take(&mut self.together);
        together.retain(|(held, _)| *held != key);
        together.extend(share.map(|share| (key, share)));
        self.together = together;
    }

    /// Forgets that the panes of a tab show together once it has not two.
    pub(super) fn forget_halves_gone(&mut self) {
        let mut together = std::mem::take(&mut self.together);
        together.retain(|(key, _)| {
            let group = self.group_by_key(key);
            group.is_some_and(|group| self.tree_leaves(Tree::Group(group)).len() > 1)
        });
        self.together = together;
    }

    /// The tab of several documents that `tab` is in, and the pane of it.
    fn held_in_tab(&self, tab: TabId) -> Option<(GroupId, LeafId)> {
        let mut entry = Entry::Tab(tab);
        loop {
            let (leaf, _) = self.locate(entry)?;
            match self.tree_of(leaf)? {
                Tree::Group(group) if self.is_pinned(group) => entry = Entry::Group(group),
                Tree::Group(group) => return Some((group, leaf)),
                Tree::Surface(_) => return None,
            }
        }
    }
}
