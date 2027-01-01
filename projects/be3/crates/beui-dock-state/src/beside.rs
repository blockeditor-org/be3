//! A pane whose tab is the first page of another tab (`DockSpecPane::first_page_of`): where panes
//! show beside one another it stands beside them, and where one tab shows at a time it is the page
//! at the bottom of that tab.

use super::{DockState, DockStep, Entry, Leaf, LeafId, TabId, Tree};

impl DockState {
    /// The pane of `tree` that stands beside its others.
    pub fn first_page_pane(&self, tree: Tree) -> Option<LeafId> {
        let mut leaves = self.tree_leaves(tree).into_iter();
        leaves.find(|leaf| self.stands_beside(*leaf))
    }

    pub fn stands_beside(&self, leaf: LeafId) -> bool {
        self.leaf(leaf)
            .is_some_and(|leaf| leaf.first_page_of.is_some())
    }

    fn every_pane(&self) -> impl Iterator<Item = &Leaf> {
        self.roots().flat_map(|root| {
            let mut leaves = Vec::new();
            root.walk(&mut leaves);
            leaves
        })
    }

    /// Whether a pane stands beside the others with the first page of `tab`.
    pub(super) fn has_first_page(&self, tab: TabId) -> bool {
        self.every_pane()
            .any(|leaf| leaf.first_page_of == Some(tab))
    }

    /// The first page of the tab `tab` lies in, and that tab.
    fn first_page(&self, tab: TabId) -> Option<(TabId, TabId)> {
        self.every_pane().find_map(|leaf| {
            let of = leaf.first_page_of?;
            let lies = self.pages_of(tab).contains(&of)
                || self.bottom_page(tab) == Some(self.entry_of(of));
            let first = leaf.entries.get(leaf.active).filter(|_| lies)?;
            Some((self.shown_tab(*first)?, of))
        })
    }

    /// The first page of the tab `tab` lies in, which stands in another pane.
    pub fn first_page_beneath(&self, tab: TabId) -> Option<TabId> {
        self.first_page(tab).map(|(first, _)| first)
    }

    /// The tab shown last of those that `pane`, which stands beside the others of its tree, does so
    /// with.
    pub fn shown_beside(&self, pane: LeafId) -> Option<TabId> {
        let tree = self.tree_of(pane)?;
        let mut others = self.tree_leaves(tree);
        others.retain(|leaf| *leaf != pane);
        let shown: Vec<Entry> = others
            .iter()
            .filter_map(|leaf| self.active_entry(*leaf))
            .collect();
        let holds = |tab: &TabId| {
            shown.iter().any(|entry| match entry {
                Entry::Tab(held) => held == tab,
                Entry::Group(_) => {
                    let leaf = self.find(*tab).map(|at| at.leaf);
                    leaf.is_some_and(|leaf| self.contains_leaf(*entry, leaf))
                }
            })
        };
        let recent = self.recent_tabs().into_iter().find(holds);
        recent.or_else(|| self.shown_tab(*shown.first()?))
    }

    /// What shows for `tab` where one tab shows at a time: the first page of the one nothing lies
    /// over yet, as it is that tab's own page, unless that was opened from somewhere.
    pub(super) fn stacked_as(&self, tab: TabId) -> TabId {
        match self.first_page_beneath(tab) {
            Some(first)
                if self.pages_beneath(tab).is_empty() && self.opened_from(tab).next().is_none() =>
            {
                first
            }
            _ => tab,
        }
    }

    /// Whether `tab` is the one of a tab and its first page that no list names, as they are one to
    /// the person: the first page once something lies over the tab, or it was opened, else the tab.
    pub(super) fn goes_unlisted(&self, tab: TabId) -> bool {
        let first_of = self
            .find(tab)
            .and_then(|at| self.leaf(at.leaf)?.first_page_of);
        let of = first_of.or_else(|| Some(self.first_page(tab)?.1));
        let shown = of.and_then(|of| self.shown_tab(self.under_pages(self.entry_of(of))));
        shown.is_some_and(|shown| first_of.is_some() == (self.stacked_as(shown) == shown))
    }

    /// Has what `step` goes back from no longer lie over what it goes to.
    pub fn uncover_for(&mut self, step: DockStep) {
        match self.first_page_beneath(step.to) == Some(step.from) {
            true => self.uncover_all(step.to),
            false => self.uncover(step.to),
        }
    }

    /// Whether `target`, a pane or what is in it, is no place for another tab, as the pane stands
    /// beside the others.
    pub(super) fn is_beside(&self, target: super::DockDrop) -> bool {
        target.leaf().is_some_and(|leaf| self.stands_beside(leaf))
    }

    fn bottom_page(&self, tab: TabId) -> Option<Entry> {
        let pages = self.pages_around(tab)?;
        self.entries(pages).first().copied()
    }
}
