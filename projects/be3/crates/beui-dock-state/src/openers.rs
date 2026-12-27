use std::collections::BTreeMap;

use be_lib_stable_hash::HashSet;

use super::{DockState, Entry, TabId, Tree, joined_key};

/// A step back: from the tab shown, `to`, to the one it was opened from, `from`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DockStep {
    pub from: TabId,
    pub to: TabId,
}

/// How a page was opened.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DockOpener {
    /// The page it was opened from.
    pub from: TabId,
    /// Whether it was open before, so going back leaves it open.
    pub stays: bool,
}

impl DockState {
    /// What each page was opened from. A page is a tab or, for one an editor's dock joined in the
    /// place of, that tab still, however many tabs it holds now: the outermost that does not hold
    /// the other page too.
    pub fn openers(&self) -> &BTreeMap<TabId, DockOpener> {
        &self.openers
    }

    /// Has the pages of `openers` opened from what it says, and leaves the others as they are.
    pub fn set_openers(&mut self, openers: impl IntoIterator<Item = (TabId, DockOpener)>) {
        for (page, opener) in openers {
            if page != opener.from && !self.leads_back(opener.from, page) {
                self.openers.insert(page, opener);
            }
        }
    }

    /// Counts the pages opened, not those gone back or switched to.
    pub fn opens(&self) -> u64 {
        self.opens
    }

    /// Shows `tab` as one opened from the tab shown, which back returns to. One the tab shown was
    /// itself opened from, however far back, is gone back to: it keeps what it was opened from, so
    /// back always ends.
    pub fn open(&mut self, tab: TabId) {
        if !self.contains(tab) {
            return;
        }
        if let Some(from) = self.stacked_tab() {
            self.opened(tab, from, true);
        }
        self.show(tab);
    }

    /// `stays` says that `tab` was open before.
    pub(super) fn opened(&mut self, tab: TabId, from: TabId, stays: bool) {
        if tab == from {
            return;
        }
        let page = self.page_beside(tab, from);
        if self.leads_back(from, page) {
            return;
        }
        let from = self.page_beside(from, tab);
        // Opened from there again, it is still what was opened there first.
        let held = self.openers.get(&page).filter(|held| held.from == from);
        let stays = held.map_or(stays, |held| held.stays);
        self.openers.insert(page, DockOpener { from, stays });
        self.opens += 1;
    }

    /// The outermost page that holds `tab` and not `other`.
    pub(super) fn page_beside(&self, tab: TabId, other: TabId) -> TabId {
        let beside = |group| !self.group_tabs(group).contains(&other);
        let pages = self.pages_of(tab).into_iter();
        let pages = pages.take_while(|page| self.hosted_by(*page).is_none_or(beside));
        pages.last().unwrap_or(tab)
    }

    /// `tab` and the tabs whose places the docks around it took, innermost first.
    fn pages_of(&self, tab: TabId) -> Vec<TabId> {
        let mut pages = vec![tab];
        let mut within = self.locate(Entry::Tab(tab));
        while let Some((leaf, _)) = within {
            let Some(Tree::Group(group)) = self.tree_of(leaf) else {
                break;
            };
            pages.extend(self.joined_in_place_of(group));
            within = self.holder(group);
        }
        pages
    }

    /// The tab that shows where `page` does: itself or, once a dock joined in its place, the tab of
    /// that dock shown last.
    pub fn shown_of(&self, page: TabId) -> TabId {
        if self.contains(page) {
            return page;
        }
        let Some(group) = self.find_group(&joined_key(page)) else {
            return page;
        };
        let inside = self.group_tabs(group);
        self.recent_tabs()
            .into_iter()
            .find(|recent| inside.contains(recent))
            .or_else(|| inside.first().copied())
            .unwrap_or(page)
    }

    /// The tabs the pages `tab` is in were opened from, innermost first.
    fn opened_from(&self, tab: TabId) -> impl Iterator<Item = TabId> + '_ {
        let pages = self.pages_of(tab).into_iter();
        let openers = pages.filter_map(|page| self.openers.get(&page));
        let openers = openers.map(|opener| self.shown_of(opener.from));
        openers.filter(|opener| self.contains(*opener))
    }

    /// Whether going back from `tab` over and over comes to `page`.
    fn leads_back(&self, tab: TabId, page: TabId) -> bool {
        let mut passed = HashSet::default();
        let mut next = vec![tab];
        while let Some(tab) = next.pop() {
            if self.pages_of(tab).contains(&page) {
                return true;
            }
            if passed.insert(tab) {
                next.extend(self.opened_from(tab));
            }
        }
        false
    }

    /// Where back goes, as a dock showing one tab at a time goes back: to the page the one shown
    /// was opened from. One that shows together with it, as a pane beside its stage does, is no
    /// page to go to.
    pub fn back(&self) -> Option<DockStep> {
        self.back_from(self.stacked_tab()?)
    }

    fn back_from(&self, to: TabId) -> Option<DockStep> {
        let shows_with = self.compact_tree_of(to);
        let from = self
            .opened_from(to)
            .find(|from| shows_with.is_none() || self.compact_tree_of(*from) != shows_with)?;
        Some(DockStep { from, to })
    }

    /// The steps back from the tab shown to the page `tab` is in, if they come to it.
    pub fn way_back(&self, tab: TabId) -> Option<Vec<DockStep>> {
        let shown = self.stacked_tab()?;
        let page = self.page_beside(tab, shown);
        let mut steps: Vec<DockStep> = Vec::new();
        let mut at = shown;
        while let Some(visit) = self.back_from(at) {
            if steps.contains(&visit) {
                return None;
            }
            steps.push(visit);
            if self.is_of(visit.from, page) {
                return Some(steps);
            }
            at = visit.from;
        }
        None
    }

    /// Has the page shown opened from the one the steps of `way` lead back to, and those between,
    /// which stay open, from nothing any more.
    pub fn shorten(&mut self, way: &[DockStep]) {
        if let [first, between @ .., last] = way {
            let stays = self.stays_going_back(*first);
            for step in between.iter().chain([last]) {
                self.forget_opener(*step);
            }
            let page = self.page_beside(first.to, last.from);
            let from = self.page_beside(last.from, first.to);
            self.openers.insert(page, DockOpener { from, stays });
        }
    }

    /// The page `step` went back from stays open: whoever switches to it again was not led there by
    /// what opened it.
    pub fn forget_opener(&mut self, step: DockStep) {
        for page in self.pages_of(step.to) {
            if self.opened_by(page, step) {
                self.openers.remove(&page);
            }
        }
    }

    fn opened_by(&self, page: TabId, step: DockStep) -> bool {
        let opener = self.openers.get(&page);
        opener.is_some_and(|opener| self.shown_of(opener.from) == step.from)
    }

    /// Whether the page `step` goes back from stays open: it was open before it was opened from
    /// there, or both are documents of one tab.
    pub fn stays_going_back(&self, step: DockStep) -> bool {
        let mut pages = self.pages_of(step.to).into_iter();
        let page = pages.find(|page| self.opened_by(*page, step));
        let opener = page.and_then(|page| self.openers.get(&page));
        opener.is_some_and(|opener| opener.stays)
            || self.top_entry(step.from) == self.top_entry(step.to)
    }

    /// Goes back from a page that `closes` as it is left, which its owner sees to, or stays open.
    pub fn go_back(&mut self, closes: bool) -> Option<DockStep> {
        let step = self.back()?;
        self.show(step.from);
        if !closes {
            self.forget_opener(step);
        }
        Some(step)
    }

    /// The page going back as `visit` says leaves, and the tabs in it.
    pub fn left_going_back(&self, visit: DockStep) -> (TabId, Vec<TabId>) {
        let page = self.page_beside(visit.to, visit.from);
        let tabs = match self.hosted_by(page) {
            Some(group) => self.group_tabs(group),
            None => vec![page],
        };
        (page, tabs)
    }

    /// Has the pages opened from `page`, which leaves the dock, opened from what it was itself.
    pub fn forget_page(&mut self, page: TabId) {
        let opener = self.openers.remove(&page);
        let held = std::mem::take(&mut self.openers).into_iter();
        let handed = held.filter_map(|(opened, from)| match from.from == page {
            true => Some((
                opened,
                DockOpener {
                    from: opener?.from,
                    ..from
                },
            )),
            false => Some((opened, from)),
        });
        self.openers = handed.collect();
    }

    pub(super) fn forget_gone_pages(&mut self) {
        let known = self.known_pages();
        self.openers
            .retain(|page, opener| known.contains(page) && known.contains(&opener.from));
    }

    pub(super) fn known_pages(&self) -> HashSet<TabId> {
        let hosts = self.joined_groups().into_iter().map(|(_, host)| host);
        self.all_tabs().into_iter().chain(hosts).collect()
    }

    /// Has the tabs of `recent` shown last, in that order.
    pub fn keep_recent(&mut self, recent: impl IntoIterator<Item = TabId>) {
        let recent = recent.into_iter();
        self.recent = recent.filter(|tab| self.contains(*tab)).collect();
    }
}
