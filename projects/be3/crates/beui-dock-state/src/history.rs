use super::{DockState, Entry, TabId, Tree};

const HISTORY_LENGTH: usize = 64;

/// One change of the focused tab, which back undoes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DockVisit {
    pub from: TabId,
    pub to: TabId,
}

impl DockState {
    pub fn history(&self) -> &[DockVisit] {
        &self.history
    }

    pub fn keep_visits(&mut self, recent: Vec<TabId>, history: Vec<DockVisit>) {
        self.recent = recent
            .into_iter()
            .filter(|tab| self.contains(*tab))
            .collect();
        self.history = history
            .into_iter()
            .filter(|visit| self.contains(visit.from) && self.contains(visit.to))
            .collect();
    }

    /// What back undoes, as a dock showing one tab at a time goes back: the last visit to the
    /// tab shown, or, for one no visit led to (a layout that opened on it), one from the root, which
    /// is under every other. From the root itself there is nowhere to go, however it was reached.
    pub fn back(&self) -> Option<DockVisit> {
        let to = self.stacked_tab()?;
        if self.root == Some(to) {
            return None;
        }
        match self.back_index() {
            Some(index) => Some(self.history[index]),
            None => {
                let from = self.root.filter(|root| self.contains(*root))?;
                Some(DockVisit { from, to })
            }
        }
    }

    pub(super) fn back_index(&self) -> Option<usize> {
        let current = self.stacked_tab()?;
        self.history.iter().rposition(|visit| visit.to == current)
    }

    /// Drops the last visit to the shown tab and every visit after it. A tab that leaves the dock hands
    /// its visits to the tab it was reached from.
    pub fn go_back(&mut self) -> Option<DockVisit> {
        let visit = self.back()?;
        if let Some(index) = self.back_index() {
            self.history.truncate(index);
        }
        self.return_to(visit.from);
        Some(visit)
    }

    /// What undoing `visit` leaves, with the tabs that are in it: the outermost document joined in a
    /// tab's place that holds the tab left and not the one gone to, named by that tab, else the tab
    /// itself.
    pub fn left_going_back(&self, visit: DockVisit) -> (TabId, Vec<TabId>) {
        let mut left = (visit.to, vec![visit.to]);
        let mut within = self.locate(Entry::Tab(visit.to));
        while let Some((leaf, _)) = within {
            let Some(Tree::Group(group)) = self.tree_of(leaf) else {
                break;
            };
            let tabs = self.group_tabs(group);
            if tabs.contains(&visit.from) {
                break;
            }
            if let Some(host) = self.joined_in_place_of(group) {
                left = (host, tabs);
            }
            within = self.holder(group);
        }
        left
    }

    pub(super) fn return_to(&mut self, tab: TabId) {
        let kept = self.history.clone();
        self.show(tab);
        self.history = kept;
    }

    pub(super) fn record_visit(&mut self, to: TabId) {
        let Some(from) = self.recent.first().copied() else {
            return;
        };
        self.history.push(DockVisit { from, to });
        if self.history.len() > HISTORY_LENGTH {
            self.history.remove(0);
        }
    }

    pub(super) fn forget_visits(&mut self, tab: TabId) {
        let opener = self
            .history
            .iter()
            .rev()
            .find(|visit| visit.to == tab)
            .map(|visit| visit.from);
        self.history.retain(|visit| visit.to != tab);
        self.history.retain_mut(|visit| {
            if visit.from != tab {
                return true;
            }
            match opener {
                Some(opener) if opener != visit.to => {
                    visit.from = opener;
                    true
                }
                _ => false,
            }
        });
    }
}
