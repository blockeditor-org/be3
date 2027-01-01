//! Pages that lie over one another in one tab (`DockGroupKind::Pages`): the one shown stands for all
//! of them in every bar, and going back from it shows the one beneath.

use super::{DockGroupKind, DockMode, DockState, DockStep, Entry, GroupId, LeafId, TabId, Tree};

impl DockState {
    /// The page `page`: the dock joined in its place, or itself.
    pub(super) fn entry_of(&self, page: TabId) -> Entry {
        self.hosted_by(page).map_or(Entry::Tab(page), Entry::Group)
    }

    /// The pages whose pane `leaf` is.
    pub(super) fn pages_in(&self, leaf: LeafId) -> Option<GroupId> {
        let group = match self.tree_of(leaf)? {
            Tree::Group(group) => group,
            Tree::Surface(_) => return None,
        };
        self.is_pages(group).then_some(group)
    }

    /// `entry`, or the pages it is one of.
    pub(super) fn under_pages(&self, entry: Entry) -> Entry {
        let pages = self.locate(entry).and_then(|(leaf, _)| self.pages_in(leaf));
        pages.map_or(entry, Entry::Group)
    }

    /// Lays `tab` over the page shown where `page` lies, unless that is gone.
    pub(super) fn lay_over(&mut self, page: TabId, tab: TabId) {
        let entry = self.entry_of(page);
        let Some((mut leaf, _)) = self.locate(entry) else {
            return;
        };
        if self.pages_in(leaf).is_none() {
            let Some(pane) = self.hold(entry, DockGroupKind::Pages) else {
                return;
            };
            if let Some(pane) = self.leaf_mut(pane) {
                pane.bare = true;
            }
            leaf = pane;
        }
        self.insert_entry(leaf, self.active_index(leaf) + 1, Entry::Tab(tab));
    }

    /// The pane of the pages that the one of `tab` lies among, and how many lie beneath it.
    fn layer(&self, tab: TabId) -> Option<(LeafId, usize)> {
        let mut entry = self.entry_of(tab);
        loop {
            let (leaf, index) = self.locate(entry)?;
            match self.tree_of(leaf)? {
                Tree::Group(group) if self.is_pages(group) => return Some((leaf, index)),
                Tree::Group(group) if self.is_pinned(group) => entry = Entry::Group(group),
                _ => return None,
            }
        }
    }

    /// The pages beneath the one of `tab`, from the first: each by the tab that shows in it.
    pub fn pages_beneath(&self, tab: TabId) -> Vec<TabId> {
        let Some((leaf, index)) = self.layer(tab) else {
            return Vec::new();
        };
        let beneath = self.entries(leaf).into_iter().take(index);
        beneath.filter_map(|entry| self.shown_tab(entry)).collect()
    }

    /// The pages that lie over one another where `tab` is among them, from the first to the one
    /// shown, each by the tab it goes by: `tab` alone where it lies among none.
    pub fn pages_with(&self, tab: TabId) -> Vec<TabId> {
        let Some((leaf, _)) = self.layer(tab) else {
            return vec![tab];
        };
        let to = self.active_index(leaf) + 1;
        let pages = self.entries(leaf).into_iter().take(to);
        pages.filter_map(|page| self.goes_by(page)).collect()
    }

    /// What shows where `tab` is: the page over it, or itself.
    pub(super) fn topmost(&self, tab: TabId) -> TabId {
        let covering = self.layer(tab).and_then(|(leaf, index)| {
            let covered = index < self.active_index(leaf);
            self.active_entry(leaf).filter(|_| covered)
        });
        let covering = covering.and_then(|entry| self.shown_tab(entry));
        covering.unwrap_or(tab)
    }

    /// Where back goes from the page that `leaf` shows over another, in its pane.
    pub fn back_in_pane(&self, leaf: LeafId, mode: DockMode) -> Option<DockStep> {
        let pages = self.active_entry(leaf)?;
        let lie = pages.group().is_some_and(|group| self.is_pages(group));
        self.back_from(self.shown_tab(pages).filter(|_| lie)?, mode)
    }

    /// The tab showing in the document that `leaf` shows and its bar names. A pane whose tab holds
    /// several documents, and one within a document, name none.
    pub fn document_in(&self, leaf: LeafId) -> Option<TabId> {
        let entry = self.active_entry(leaf)?;
        let tab = self.shown_tab(entry)?;
        (self.documents_of(Entry::Tab(tab)).shown() == entry).then_some(tab)
    }

    /// The pages `step` goes back from that lie over another, the topmost first: down to the one
    /// it goes to, or that of `step.to` alone where it goes elsewhere.
    pub(super) fn pages_above(&self, step: DockStep) -> Vec<TabId> {
        let Some((leaf, top)) = self.layer(step.to) else {
            return Vec::new();
        };
        let bottom = match self.layer(step.from) {
            Some((other, at)) if other == leaf => at + 1,
            _ if self.first_page_beneath(step.to) == Some(step.from) => 1,
            _ => top.max(1),
        };
        let pages = self.entries(leaf).into_iter().take(top + 1).skip(bottom);
        pages.rev().filter_map(|page| self.goes_by(page)).collect()
    }

    /// Has the page beneath the one of `tab` show in its place.
    pub fn uncover(&mut self, tab: TabId) {
        if let Some((leaf, index @ 1..)) = self.layer(tab)
            && let Some(pane) = self.leaf_mut(leaf)
        {
            pane.active = index - 1;
        }
    }

    /// Has the first of the pages that `tab` lies among show in their place.
    pub(super) fn uncover_all(&mut self, tab: TabId) {
        if let Some(leaf) = self.pages_around(tab)
            && let Some(pane) = self.leaf_mut(leaf)
        {
            pane.active = 0;
        }
    }

    /// The pane of the pages that `tab` lies among.
    pub(super) fn pages_around(&self, tab: TabId) -> Option<LeafId> {
        self.layer(tab).map(|(leaf, _)| leaf)
    }

    /// The pages that lie over the one shown in their place: they were gone back from, and stay
    /// until their owner closes them.
    pub fn left_pages(&self) -> Vec<TabId> {
        let pages = self.groups.iter().filter(|group| self.is_pages(group.id));
        let leaves = pages.flat_map(|group| self.tree_leaves(Tree::Group(group.id)));
        leaves.flat_map(|leaf| self.left_in(leaf)).collect()
    }

    /// Those of `left_pages` that lie over the page of `tab`.
    pub fn left_over(&self, tab: TabId) -> Vec<TabId> {
        let layer = self.layer(tab);
        layer.map_or_else(Vec::new, |(leaf, _)| self.left_in(leaf))
    }

    fn left_in(&self, leaf: LeafId) -> Vec<TabId> {
        let left = self.active_index(leaf) + 1;
        let left = self.entries(leaf).into_iter().skip(left);
        left.filter_map(|page| self.goes_by(page)).collect()
    }

    pub(super) fn is_left(&self, tab: TabId) -> bool {
        self.layer(tab)
            .is_some_and(|(leaf, index)| index > self.active_index(leaf))
    }

    /// Has the page of `tab`, which was gone back from and stays open, stand beside the tab it lay in
    /// as one of its own.
    pub fn stand_beside(&mut self, tab: TabId) {
        let Some((leaf, index)) = self.layer(tab).filter(|_| self.is_left(tab)) else {
            return;
        };
        let page = self.entries(leaf).get(index).copied();
        let pages = self.pages_in(leaf).map(Entry::Group);
        let holder = pages.and_then(|pages| self.locate(self.documents_of(pages).tab));
        let (Some(page), Some((holder, at))) = (page, holder) else {
            return;
        };
        for page in self.pages_of(tab) {
            self.openers.remove(&page);
        }
        self.take(page);
        if let Some(holder) = self.leaf_mut(holder) {
            holder.entries.insert(at + 1, page);
        }
        self.normalize();
        self.settle_focus();
    }

    /// The tab that the page or document `tab` is in goes by, which has the name and icon its
    /// editor's own tabs lack.
    pub fn page_named(&self, tab: TabId) -> TabId {
        let page = self.layer(tab);
        let page = page.and_then(|(leaf, index)| self.entries(leaf).get(index).copied());
        let page = page.unwrap_or_else(|| self.documents_of(Entry::Tab(tab)).shown());
        self.goes_by(page).unwrap_or(tab)
    }

    /// The tab a document goes by: itself, or the one its joined dock took the place of.
    pub fn goes_by(&self, document: Entry) -> Option<TabId> {
        match document {
            Entry::Tab(tab) => Some(tab),
            Entry::Group(group) => {
                (self.joined_in_place_of(group)).or_else(|| self.stands_for(group))
            }
        }
    }
}
