//! Pages that lie over one another in one tab (`DockGroupKind::Pages`): the one shown stands for all
//! of them in every bar, and going back from it shows the one beneath.

use super::{DockGroupKind, DockState, DockStep, Entry, GroupId, LeafId, TabId, Tree};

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

    pub(super) fn beneath(&self, tab: TabId) -> Option<TabId> {
        self.pages_beneath(tab).pop()
    }

    /// Where back goes from `tab` in its pane, which shows beside what it was opened from: to a
    /// page of its own tab, the one it was opened from if that is one, else the one beneath.
    pub fn pane_back(&self, tab: TabId) -> Option<DockStep> {
        let beneath = self.beneath(tab)?;
        let within = self.tab_of(tab);
        let opener = self
            .opened_from(tab)
            .find(|from| self.tab_of(*from) == within);
        Some(DockStep {
            from: opener.unwrap_or(beneath),
            to: tab,
        })
    }

    /// `pane_back` from the page that `leaf` shows over another.
    pub fn back_in_pane(&self, leaf: LeafId) -> Option<DockStep> {
        let pages = self.active_entry(leaf)?;
        let lie = pages.group().is_some_and(|group| self.is_pages(group));
        self.pane_back(self.shown_tab(pages).filter(|_| lie)?)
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
            _ => top.max(1),
        };
        let pages = self.entries(leaf).into_iter().take(top + 1).skip(bottom);
        pages.rev().filter_map(|page| self.page_of(page)).collect()
    }

    /// Has the page beneath the one of `tab` show in its place.
    pub(super) fn uncover(&mut self, tab: TabId) {
        if let Some((leaf, index @ 1..)) = self.layer(tab)
            && let Some(pane) = self.leaf_mut(leaf)
        {
            pane.active = index - 1;
        }
    }

    /// The pages that lie over the one shown in their place: they were gone back from, and stay
    /// until their owner closes them.
    pub fn left_pages(&self) -> Vec<TabId> {
        let pages = self.groups.iter().filter(|group| self.is_pages(group.id));
        let leaves = pages.flat_map(|group| self.tree_leaves(Tree::Group(group.id)));
        leaves
            .flat_map(|leaf| {
                let left = self.active_index(leaf) + 1;
                self.entries(leaf).into_iter().skip(left)
            })
            .filter_map(|page| self.page_of(page))
            .collect()
    }

    pub(super) fn is_left(&self, tab: TabId) -> bool {
        self.layer(tab)
            .is_some_and(|(leaf, index)| index > self.active_index(leaf))
    }

    /// The tab the page `tab` is in is named after, if it lies among others over one another.
    pub fn page_named(&self, tab: TabId) -> Option<TabId> {
        let (leaf, index) = self.layer(tab)?;
        self.page_of(self.entries(leaf).into_iter().nth(index)?)
    }

    fn page_of(&self, entry: Entry) -> Option<TabId> {
        self.joined_entry(entry).tab()
    }
}
