use be_lib_stable_hash::{HashMap, HashSet};

use super::{DockState, Entry, GroupId, Leaf, LeafId, Node, SplitId, SurfaceId, TabId};

/// The ids of a state's parts by those of the one it follows, each given once.
struct Ids {
    held: HashMap<u64, u64>,
    given: HashSet<u64>,
    /// Past every id of the state followed.
    after: u64,
}

impl Ids {
    fn same(&mut self, id: u64, held: Option<u64>) {
        if let Some(held) = held.filter(|held| self.given.insert(*held)) {
            self.held.insert(id, held);
        }
    }

    fn of(&self, id: u64) -> u64 {
        self.held.get(&id).copied().unwrap_or(self.after + id)
    }

    fn renumber(&self, node: &mut Node) {
        match node {
            Node::Leaf(leaf) => {
                leaf.id = LeafId(self.of(leaf.id.0));
                for entry in &mut leaf.entries {
                    if let Entry::Group(group) = entry {
                        *group = GroupId(self.of(group.0));
                    }
                }
            }
            Node::Split(split) => {
                split.id = SplitId(self.of(split.id.0));
                self.renumber(&mut split.first);
                self.renumber(&mut split.second);
            }
        }
    }
}

fn splits(node: &Node) -> Vec<(SplitId, &str)> {
    match node {
        Node::Leaf(_) => Vec::new(),
        Node::Split(split) => {
            let mut found = vec![(split.id, split.key.as_str())];
            found.extend(splits(&split.first));
            found.extend(splits(&split.second));
            found
        }
    }
}

impl DockState {
    /// `held` laid out as this state is, which was built of a layout `held` was last seen in
    /// (`from_spec`): a window, a pane, a split and a group that were there are the same ones, and
    /// what is not of the layout (the focus, the bars, which tab fills its display, the tabs
    /// focused before) is as it was.
    pub fn following(mut self, held: &DockState) -> Self {
        let ids = self.ids_in(held);
        let surface = |id: SurfaceId| SurfaceId(ids.of(id.0));
        let group = |id: GroupId| GroupId(ids.of(id.0));
        for shown in &mut self.surfaces {
            shown.id = surface(shown.id);
            ids.renumber(&mut shown.root);
        }
        for held in &mut self.groups {
            held.id = group(held.id);
            ids.renumber(&mut held.root);
        }
        let hidden = std::mem::take(&mut self.hidden);
        let mut next = Self {
            surfaces: std::mem::take(&mut self.surfaces),
            groups: std::mem::take(&mut self.groups),
            unlocked: std::mem::take(&mut self.unlocked),
            together: std::mem::take(&mut self.together),
            hidden: hidden.into_iter().map(surface).collect(),
            next: held.next + self.next,
            seeded: true,
            ..held.clone()
        };
        next.invalidate();
        next.fullscreen = held.fullscreen().filter(|tab| next.contains(*tab));
        let recent = held.recent.iter();
        next.recent = recent.filter_map(|tab| next.now_of(held, *tab)).collect();
        let mut seen = HashSet::default();
        next.recent.retain(|tab| seen.insert(*tab));
        next.show_before_closed(held);
        let focused = held.focused_tab();
        let focused = focused.and_then(|tab| next.find(next.now_of(held, tab)?));
        if let Some(found) = focused {
            next.set_active_index(found.leaf, found.index);
            next.reveal(found.leaf);
            next.focus = Some(found.leaf);
        }
        let at = next.focus.and_then(|leaf| next.surface_of(leaf));
        if at.is_none_or(|window| next.is_hidden(window)) {
            next.focus = None;
        }
        next.settle_focus();
        next.remember_focus();
        next
    }

    /// The tab here that `tab` of `held` is: itself, or, as a dock joined in a tab goes or comes,
    /// that tab for one of the dock, and the one the dock shows for that tab.
    fn now_of(&self, held: &DockState, tab: TabId) -> Option<TabId> {
        if self.contains(tab) {
            return Some(tab);
        }
        let mut groups = held.joined_groups().into_iter();
        let host = groups.find(|(group, host)| {
            self.contains(*host) && held.group_tabs(*group).contains(&tab)
        });
        match host {
            Some((_, host)) => Some(host),
            None => self.shown_tab(Entry::Group(self.hosted_by(tab)?)),
        }
    }

    /// Has each pane that showed what was closed since `held` show what was shown before that,
    /// unless what it shows is new.
    fn show_before_closed(&mut self, held: &DockState) {
        let mut stay = HashSet::default();
        let tabs = |state: &DockState, pane| {
            let entry = state.active_entry(pane);
            entry.map_or_else(Vec::new, |entry| state.entry_tabs(entry))
        };
        stay.extend(held.all_tabs().iter().filter_map(|tab| self.now_of(held, *tab)));
        let recent = self.recent.clone();
        let panes: Vec<LeafId> = self.panes().into_iter().map(|pane| pane.id).collect();
        for pane in panes {
            let shown = tabs(held, pane);
            let mut kept = shown.iter().filter_map(|tab| self.now_of(held, *tab));
            let closed = !shown.is_empty() && kept.next().is_none();
            if closed && tabs(self, pane).iter().any(|tab| stay.contains(tab)) {
                self.show_last_of(pane, &recent);
            }
        }
    }

    /// Which of `held`'s parts each of this state's is: the one of its key.
    fn ids_in(&self, held: &DockState) -> Ids {
        let mut ids = Ids {
            held: HashMap::default(),
            given: HashSet::default(),
            after: held.next,
        };
        ids.same(self.main().0, Some(held.main().0));
        let keyed: HashMap<&str, SurfaceId> = (held.surfaces.iter())
            .map(|was| (was.key.as_str(), was.id))
            .collect();
        for window in self.surfaces.iter().skip(1) {
            let keyed = keyed.get(window.key.as_str()).copied();
            ids.same(window.id.0, keyed.map(|id| id.0));
        }
        let keyed: HashMap<&str, GroupId> = (held.groups.iter())
            .map(|was| (was.key.as_str(), was.id))
            .collect();
        for group in &self.groups {
            let same = keyed.get(group.key.as_str());
            ids.same(group.id.0, same.map(|was| was.0));
        }
        let keyed: HashMap<&str, LeafId> = held
            .panes()
            .into_iter()
            .map(|pane| (pane.key.as_str(), pane.id))
            .collect();
        for pane in self.panes() {
            let same = keyed.get(pane.key.as_str());
            ids.same(pane.id.0, same.map(|leaf| leaf.0));
        }
        let keyed: HashMap<&str, SplitId> = (held.roots().flat_map(splits))
            .map(|(id, key)| (key, id))
            .collect();
        for (split, key) in self.roots().flat_map(splits) {
            let same = keyed.get(key);
            ids.same(split.0, same.map(|id| id.0));
        }
        ids
    }

    fn panes(&self) -> Vec<&Leaf> {
        let mut panes = Vec::new();
        self.roots().for_each(|root| root.walk(&mut panes));
        panes
    }
}
