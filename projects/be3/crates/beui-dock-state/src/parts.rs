use be_lib_stable_hash::{HashMap, HashSet};

use super::joined::Copied;
use super::spec::Site;
use super::{DockMapping, DockOpener, DockSpecEntry, DockState, Entry, TabId};

impl DockState {
    /// The tabs the person knows, each a layout with it alone: its documents in their rows and
    /// splits, which of them were shown last, and what each was opened from among them. The one
    /// shown last comes first.
    pub fn parts(&self) -> Vec<DockState> {
        let recent = self.recent_tabs();
        let places = recent.iter().enumerate();
        let places: HashMap<TabId, usize> = places.map(|(at, tab)| (*tab, at)).collect();
        let mut placed = HashSet::default();
        let mut parts = Vec::new();
        for tab in recent {
            if placed.contains(&tab) {
                continue;
            }
            let entry = self.tab_of(tab);
            let mut tabs = self.entry_tabs(entry);
            tabs.sort_by_key(|tab| places.get(tab));
            placed.extend(tabs.iter().copied());
            placed.insert(tab);
            parts.push(self.part(entry, tabs, &Some));
        }
        parts
    }

    /// The one tab of this layout, a part, with its tabs known as `tab` says, without those it
    /// says nothing of.
    pub fn renamed(&self, tab: &dyn Fn(TabId) -> Option<TabId>) -> DockState {
        match self.only_entry() {
            Some(entry) => self.part(entry, self.recent_tabs(), tab),
            None => DockState::default(),
        }
    }

    fn only_entry(&self) -> Option<Entry> {
        let leaves = self.leaves(self.main());
        leaves
            .into_iter()
            .flat_map(|leaf| self.entries(leaf))
            .next()
    }

    /// `entry` alone, whose tabs are `recent`, the one shown last first.
    fn part(
        &self,
        entry: Entry,
        recent: Vec<TabId>,
        tab: &dyn Fn(TabId) -> Option<TabId>,
    ) -> DockState {
        let mut part = DockState::new(Vec::new());
        let map = mapping(tab);
        let copied = part.copy_entry(self, entry, &map, &mut Copied::default());
        let main = part.leaves(part.main()).first().copied();
        if let (Some(copied), Some(main)) = (copied, main) {
            part.push_entry(main, copied);
        }
        let openers = recent.iter().filter_map(|page| {
            let opener = self.openers.get(page)?;
            let from = tab(opener.from).filter(|from| part.contains(*from))?;
            Some((tab(*page)?, DockOpener { from, ..*opener }))
        });
        let openers: Vec<_> = openers.collect();
        part.keep_recent(recent.into_iter().filter_map(tab));
        if let Some(shown) = part.recent_tabs().first().copied() {
            part.show(shown);
        }
        part.set_openers(openers);
        part.mark_seeded();
        part
    }

    /// Adds the tabs of `part` that are declared and not here as they lie there, where the first of
    /// them is declared, showing the one shown last.
    pub(super) fn put_back(
        &mut self,
        part: &DockState,
        sites: &[Site<'_>],
        declared: &HashSet<TabId>,
    ) {
        let recent = part.recent_tabs().into_iter();
        let missing = recent.filter(|tab| declared.contains(tab) && !self.contains(*tab));
        let missing: Vec<TabId> = missing.collect();
        let tab = |tab: TabId| missing.contains(&tab).then_some(tab);
        let map = mapping(&tab);
        let site = sites.iter().enumerate().find_map(|(index, site)| {
            let mut entries = site.pane.entries.iter();
            let here = entries.position(|entry| match entry {
                DockSpecEntry::Tab(tab) => missing.contains(tab),
                DockSpecEntry::Group { .. } => false,
            })?;
            Some((index, here))
        });
        let (Some((index, position)), Some(entry)) = (site, part.only_entry()) else {
            return;
        };
        let copied = self.copy_entry(part, entry, &map, &mut Copied::default());
        let Some(copied) = copied else {
            return;
        };
        self.settle_entry(sites, index, position, copied);
        self.set_openers(map.openers(part));
        for tab in missing.into_iter().rev() {
            self.show(tab);
        }
    }
}

fn mapping<'a>(tab: &'a dyn Fn(TabId) -> Option<TabId>) -> DockMapping<'a> {
    DockMapping {
        tab,
        key: &|key| Some(key.to_owned()),
        group: &|_| None,
        pane: None,
    }
}
