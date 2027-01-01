use std::collections::BTreeMap;

use be_lib_stable_hash::HashSet;

use super::{DockMode, DockState, Entry, TabId, Tree, joined_key};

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
    pub going_back: DockGoingBack,
}

/// What going back from a page does with it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DockGoingBack {
    /// It was open before, and stays open.
    Stays,
    /// It was opened from there, and closes, unless both are documents of one tab: then it stays in
    /// that, still opened from there, and closes with the page it was opened from.
    Closes,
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
            self.open_from(tab, from);
        }
        self.show(tab);
    }

    /// Shows `tab` as one opened from `from`, which holds the link followed, wherever the focus is
    /// now.
    pub fn open_from(&mut self, tab: TabId, from: TabId) {
        if self.contains(tab) {
            self.opened(tab, self.shown_of(from), DockGoingBack::Stays);
            self.show(tab);
        }
    }

    pub(super) fn opened(&mut self, tab: TabId, from: TabId, going_back: DockGoingBack) {
        if tab == from {
            return;
        }
        let page = self.page_beside(tab, from);
        if self.leads_back(from, page) {
            // One nobody opened would show its first page rather than itself (`stacked_as`).
            if let Some(from) = self.first_page_beneath(tab)
                && self.opened_from(tab).next().is_none()
            {
                let going_back = DockGoingBack::Stays;
                self.openers.insert(page, DockOpener { from, going_back });
            }
            return;
        }
        let together = self.tab_of(tab) == self.tab_of(from);
        let from = self.page_beside(from, tab);
        // Opened again from beside it in one tab, it is still what was opened there first.
        let first = self.openers.get(&page).filter(|held| held.from == from);
        let first = first.is_some_and(|held| held.going_back != DockGoingBack::Stays);
        let going_back = match together && first {
            true => DockGoingBack::Closes,
            false => going_back,
        };
        self.openers.insert(page, DockOpener { from, going_back });
        self.opens += 1;
    }

    pub(super) fn tab_of(&self, tab: TabId) -> Entry {
        self.documents_of(Entry::Tab(tab)).tab
    }

    /// The outermost page that holds `tab` and not `other`.
    pub(super) fn page_beside(&self, tab: TabId, other: TabId) -> TabId {
        let beside = |group| !self.group_tabs(group).contains(&other);
        let pages = self.pages_of(tab).into_iter();
        let pages = pages.take_while(|page| self.hosted_by(*page).is_none_or(beside));
        pages.last().unwrap_or(tab)
    }

    /// `tab` and the tabs whose places the docks around it took, innermost first.
    pub(super) fn pages_of(&self, tab: TabId) -> Vec<TabId> {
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

    /// What the dock moves as `page`: the document it is, or the dock joined in its place.
    pub fn document_of(&self, page: TabId) -> Option<Entry> {
        let shown = self.shown_of(page);
        let held = self.contains(shown);
        held.then(|| self.documents_of(Entry::Tab(shown)).shown())
    }

    /// The tabs the pages `tab` is in were opened from, innermost first.
    pub(super) fn opened_from(&self, tab: TabId) -> impl Iterator<Item = TabId> + '_ {
        let pages = self.pages_of(tab).into_iter();
        let openers = pages.filter_map(|page| self.openers.get(&page));
        let openers = openers.map(|opener| self.shown_of(opener.from));
        openers.filter(|opener| self.contains(*opener) && !self.is_left(*opener))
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
                next.extend(self.opened_from(tab).chain(self.pages_beneath(tab).pop()));
                next.extend(self.first_page_beneath(tab));
            }
        }
        false
    }

    /// Where back goes, as a dock showing one tab at a time goes back (`back_from`).
    pub fn back(&self) -> Option<DockStep> {
        self.back_from(self.stacked_tab()?, DockMode::Stacked)
    }

    /// Where back goes from the page `to`: to the one it was opened from, or the one it lies over.
    /// One that shows with it is no page to go to unless it lies beneath it. Where panes show beside
    /// one another, only a page over another goes back, and stays in its tab.
    pub fn back_from(&self, to: TabId, mode: DockMode) -> Option<DockStep> {
        let beneath = self.pages_beneath(to);
        let leads = |from: &TabId| {
            if beneath.contains(from) {
                return true;
            }
            match mode {
                DockMode::Stacked => {
                    let tree = self.compact_tree_of(to);
                    tree.is_none() || self.compact_tree_of(*from) != tree
                }
                DockMode::Compact | DockMode::Tiled => {
                    !beneath.is_empty()
                        && self.tab_of(*from) == self.tab_of(to)
                        && !self.is_shown(*from, mode)
                }
            }
        };
        let mut from = self.opened_from(to).chain(beneath.last().copied());
        let from = from.find(leads)?;
        let from = match mode {
            DockMode::Stacked => self.stacked_as(from),
            DockMode::Compact | DockMode::Tiled => from,
        };
        Some(DockStep { from, to })
    }

    /// The steps back from the tab shown to the page `tab` is in, if they come to it.
    pub fn way_back(&self, tab: TabId) -> Option<Vec<DockStep>> {
        let shown = self.stacked_tab()?;
        let page = self.page_beside(tab, shown);
        let mut steps: Vec<DockStep> = Vec::new();
        let mut at = shown;
        while let Some(visit) = self.back_from(at, DockMode::Stacked) {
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
            let going_back = match self.stays_going_back(*first) {
                true => DockGoingBack::Stays,
                false => DockGoingBack::Closes,
            };
            for step in between.iter().chain([last]) {
                self.forget_opener(*step);
            }
            let page = self.page_beside(first.to, last.from);
            let from = self.page_beside(last.from, first.to);
            self.openers.insert(page, DockOpener { from, going_back });
        }
    }

    /// The page `step` went back from stays open: whoever switches to it again was not led there by
    /// what opened it. One left in the tab of the page that opened it is still one of the pages that
    /// one opened, and leads back there.
    pub fn forget_opener(&mut self, step: DockStep) {
        let together = self.tab_of(step.from) == self.tab_of(step.to);
        for page in self.pages_of(step.to) {
            let opener = self.openers.get(&page).copied();
            let Some(opener) = opener.filter(|_| self.opened_by(page, step)) else {
                continue;
            };
            if !together || opener.going_back == DockGoingBack::Stays {
                self.openers.remove(&page);
            }
        }
    }

    fn opened_by(&self, page: TabId, step: DockStep) -> bool {
        let opener = self.openers.get(&page);
        opener.is_some_and(|opener| self.shown_of(opener.from) == step.from)
    }

    /// Whether the page `step` goes back from stays open: it was open before it was opened from
    /// there, or both are documents of one tab. A document's side pane is none, and no switcher
    /// lists it or a page over another, so those close.
    pub fn stays_going_back(&self, step: DockStep) -> bool {
        if !self.pages_beneath(step.to).is_empty() {
            return false;
        }
        let mut pages = self.pages_of(step.to).into_iter();
        let page = pages.find(|page| self.opened_by(*page, step));
        let opener = page.and_then(|page| self.openers.get(&page));
        opener.is_some_and(|opener| opener.going_back == DockGoingBack::Stays)
            || (self.tab_of(step.from) == self.tab_of(step.to) && !self.is_side_pane(step.to))
    }

    /// Has the side panes open now stay open going back from them, as the dock, which showed them
    /// beside their documents, comes to show one tab at a time.
    pub fn keep_side_panes(&mut self) {
        for pane in self.side_panes.keys() {
            if let Some(opener) = self.openers.get_mut(pane) {
                opener.going_back = DockGoingBack::Stays;
            }
        }
    }

    /// Goes back from a page that `closes` as it is left, which its owner sees to, or stays open.
    pub fn go_back(&mut self, closes: bool) -> Option<DockStep> {
        let step = self.back()?;
        self.go_back_by(step, closes);
        Some(step)
    }

    /// Goes back as `step` says (`back_from`), from a page that `closes` as `go_back`'s does.
    pub fn go_back_by(&mut self, step: DockStep, closes: bool) {
        self.uncover_for(step);
        self.show_again(step.from);
        if !closes {
            self.forget_opener(step);
        }
    }

    /// The page that `step` goes back from, by the tab whose owner closes it.
    pub fn page_left(&self, step: DockStep) -> TabId {
        let over = self.pages_above(step).into_iter().next();
        over.unwrap_or_else(|| self.page_beside(step.to, step.from))
    }

    /// The pages that close as `visit` goes back, and the tabs in each: the page it goes from and
    /// those opened from it, and from these, that are still in its tab. One that going back doesn't
    /// close (`closes`) stays with what was opened from it. What lies over the page gone to, all of
    /// `left_pages` once it shows, is none of them, but what was opened from there is; one left
    /// before is closing already.
    pub fn left_going_back(
        &self,
        visit: DockStep,
        closes: impl Fn(TabId) -> bool,
    ) -> Vec<(TabId, Vec<TabId>)> {
        let page = self.page_beside(visit.to, visit.from);
        let tab_of = |page| self.tab_of(self.shown_of(page));
        let tab = tab_of(page);
        let mut pages = self.pages_above(visit);
        let lies_over = !pages.is_empty();
        if !lies_over {
            pages.push(page);
        }
        pages.retain(|page| closes(*page));
        let over = if lies_over { pages.len() } else { 0 };
        let mut next = 0;
        while let Some(from) = pages.get(next).copied() {
            next += 1;
            for (opened, opener) in &self.openers {
                if opener.from == from
                    && opener.going_back != DockGoingBack::Stays
                    && tab_of(*opened) == tab
                    && !pages.contains(opened)
                    && !self.is_left(*opened)
                    && closes(*opened)
                {
                    pages.push(*opened);
                }
            }
        }
        let tabs = |page| match self.hosted_by(page) {
            Some(group) => self.group_tabs(group),
            None => vec![page],
        };
        let left = pages.into_iter().skip(over);
        left.map(|page| (page, tabs(page))).collect()
    }

    /// Has the pages opened from `page`, which leaves the dock, opened from what it was itself.
    pub fn forget_page(&mut self, page: TabId) {
        let opener = self.openers.remove(&page);
        let held = std::mem::take(&mut self.openers).into_iter();
        let handed = held.filter_map(|(opened, held)| {
            if held.from != page {
                return Some((opened, held));
            }
            let from = opener?.from;
            Some((opened, DockOpener { from, ..held }))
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
