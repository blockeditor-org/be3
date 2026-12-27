use std::collections::{BTreeMap, BTreeSet};

use super::{DockState, Entry, LeafId, TabId};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DockSwitch {
    pub tabs: Vec<TabId>,
    pub chosen: TabId,
}

/// Next tab pressed over and over with its modifiers held: the order it walks, as it was at the first
/// press, and what had been shown until then, so that the tabs passed over are not shown last.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct DockWalk {
    tabs: Vec<Entry>,
    recent: Vec<TabId>,
    /// The tabs shown as its last step left them: others once something else showed one, from where
    /// the next press walks anew.
    left: Vec<TabId>,
}

impl DockState {
    /// The pane in whose bar the focused tab is, outside the documents it holds.
    pub fn tab_leaf(&self) -> Option<LeafId> {
        let leaf = self.standing_leaf(self.focused_leaf()?);
        match self.document_group_of(leaf) {
            Some(group) => Some(self.holder(group)?.0),
            None => Some(leaf),
        }
    }

    /// The pane of the focused tab, and those split from it in the same area.
    fn neighbouring_leaves(&self) -> impl Iterator<Item = LeafId> + '_ {
        let from = self.tab_leaf();
        let area = from.and_then(|leaf| self.area_of(leaf));
        let tree = from.and_then(|leaf| self.tree_of(leaf));
        let leaves = tree.map(|tree| self.tree_leaves(tree)).unwrap_or_default();
        leaves
            .into_iter()
            .filter(move |leaf| self.area_of(*leaf) == area)
    }

    /// Whether `walk_tabs` has another tab to go to.
    pub fn has_neighbouring_tabs(&self) -> bool {
        let tabs = self
            .neighbouring_leaves()
            .map(|leaf| self.entries(leaf).len());
        tabs.sum::<usize>() > 1
    }

    /// The tabs of those panes, from the one shown last.
    pub(super) fn neighbouring_tabs(&self) -> Vec<Entry> {
        let leaves = self.neighbouring_leaves();
        let mut tabs: Vec<Entry> = leaves.flat_map(|leaf| self.entries(leaf)).collect();
        let recent = self.recent_tabs().into_iter().enumerate();
        let places: BTreeMap<TabId, usize> = recent.map(|(at, tab)| (tab, at)).collect();
        tabs.sort_by_cached_key(|entry| {
            let held = self.entry_tabs(*entry).into_iter();
            held.filter_map(|tab| places.get(&tab)).min()
        });
        let shown = self.tab_leaf().and_then(|leaf| self.active_entry(leaf));
        // One that never had the focus is still the one to go from.
        tabs.sort_by_key(|entry| Some(*entry) != shown);
        tabs
    }

    /// Shows the tab shown before the focused one, or the one shown longest ago, and on from there
    /// at each step until `end_walk`.
    pub fn walk_tabs(&mut self, backwards: bool) {
        let walked = self.walk.take().filter(|walk| walk.left == self.recent);
        let mut walk = walked.unwrap_or_else(|| DockWalk {
            tabs: self.neighbouring_tabs(),
            recent: self.recent.clone(),
            left: Vec::new(),
        });
        let shown = self.tab_leaf().and_then(|leaf| self.active_entry(leaf));
        let tabs: Vec<Entry> = (walk.tabs.iter().copied())
            .filter(|entry| self.locate(*entry).is_some())
            .collect();
        let at = tabs.iter().position(|entry| Some(*entry) == shown);
        let count = tabs.len();
        let next = match (at, backwards) {
            (None, _) => 0,
            (Some(at), true) => (at + count - 1) % count,
            (Some(at), false) => (at + 1) % count,
        };
        self.keep_recent(walk.recent.iter().copied());
        if let Some(entry) = tabs.get(next) {
            self.show_entry(*entry);
        }
        walk.left.clone_from(&self.recent);
        self.walk = Some(walk);
    }

    pub fn end_walk(&mut self) {
        self.walk = None;
    }

    pub fn walks_tabs(&self) -> bool {
        self.walk.is_some()
    }

    pub fn switch(&self) -> Option<DockSwitch> {
        let held = self.switch.as_ref()?;
        let tabs: Vec<TabId> = held
            .tabs
            .iter()
            .copied()
            .filter(|tab| self.contains(*tab))
            .collect();
        let chosen = match self.contains(held.chosen) {
            true => held.chosen,
            false => {
                let at = held.tabs.iter().position(|tab| *tab == held.chosen)?;
                held.tabs[at..]
                    .iter()
                    .chain(&held.tabs[..at])
                    .copied()
                    .find(|tab| self.contains(*tab))?
            }
        };
        Some(DockSwitch { tabs, chosen })
    }

    /// `tabs` with one for each document they show, at its first: a side pane is its document's, an
    /// editor's panels are its stage's, and that is the tab it stands in for (`standing_in`).
    fn one_per_document(&self, tabs: Vec<TabId>) -> Vec<TabId> {
        let mut seen = BTreeSet::new();
        let tabs = tabs.into_iter().map(|tab| {
            let tab = self.document_of(tab);
            let editor = self.compact_tree_of(tab);
            let editor = editor.filter(|editor| self.gathered_tabs(*editor).contains(&tab));
            let stage = editor.and_then(|editor| self.stage_tab(editor));
            stage.unwrap_or(tab)
        });
        tabs.filter(|tab| seen.insert(self.standing_in(*tab)))
            .collect()
    }

    /// Goes from the tab shown last to the one before it, each document once. Those of
    /// hidden windows come last.
    pub fn begin_switch(&mut self, backwards: bool) {
        let (hidden, mut tabs): (Vec<_>, Vec<_>) = self
            .one_per_document(self.recent_tabs())
            .into_iter()
            .partition(|tab| self.is_tab_hidden(*tab));
        let shows = !tabs.is_empty();
        tabs.extend(hidden);
        let Some(first) = tabs.first().copied() else {
            self.switch = None;
            return;
        };
        self.switch = Some(DockSwitch {
            tabs,
            chosen: first,
        });
        // With none shown there is none to go from.
        if shows {
            self.step_switch(backwards);
        }
    }

    pub fn step_switch(&mut self, backwards: bool) {
        let Some(DockSwitch { tabs, chosen }) = self.switch() else {
            self.begin_switch(backwards);
            return;
        };
        let count = tabs.len();
        let at = tabs.iter().position(|tab| *tab == chosen).unwrap_or(0);
        let next = match backwards {
            true => (at + count - 1) % count,
            false => (at + 1) % count,
        };
        let chosen = tabs[next];
        self.switch = Some(DockSwitch { tabs, chosen });
    }

    pub fn choose_switch(&mut self, tab: TabId) {
        if let Some(switch) = &mut self.switch
            && switch.tabs.contains(&tab)
        {
            switch.chosen = tab;
        }
    }

    pub fn commit_switch(&mut self) {
        let chosen = self.switch().map(|switch| switch.chosen);
        self.switch = None;
        if let Some(chosen) = chosen {
            self.show(chosen);
        }
    }

    pub fn cancel_switch(&mut self) {
        self.switch = None;
    }
}
