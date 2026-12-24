use be_lib_stable_hash::{HashMap, HashSet};

use super::{DockHome, DockState, Entry, GroupId, Leaf, LeafId, Node, SplitId, SurfaceId, TabId};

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

fn splits(node: &Node) -> Vec<(SplitId, Option<&str>)> {
    match node {
        Node::Leaf(_) => Vec::new(),
        Node::Split(split) => {
            let mut found = vec![(split.id, split.key.as_deref())];
            found.extend(splits(&split.first));
            found.extend(splits(&split.second));
            found
        }
    }
}

impl DockState {
    /// This state, built anew of a layout that `held` was last seen in (`from_spec`), as what
    /// `held` goes on as: a window, a pane, a split and a group that were there are the same ones,
    /// and what a layout does not say (which windows are hidden, which tab fills its display, the
    /// tabs focused before) is as it was.
    pub fn following(mut self, held: &DockState) -> Self {
        let ids = self.ids_in(held);
        let surface = |id: SurfaceId| SurfaceId(ids.of(id.0));
        let group = |id: GroupId| GroupId(ids.of(id.0));
        let home = |home: &mut DockHome| {
            if let DockHome::Group(held) = home {
                *held = group(*held);
            }
        };
        for shown in &mut self.surfaces {
            shown.id = surface(shown.id);
            ids.renumber(&mut shown.root);
        }
        for held in &mut self.groups {
            held.id = group(held.id);
            ids.renumber(&mut held.root);
        }
        for held in &mut self.homes {
            home(&mut held.place);
            held.within = held.within.map(group);
        }
        self.unlocked.iter_mut().for_each(home);
        self.focus = self.focus.map(|leaf| LeafId(ids.of(leaf.0)));
        self.next += held.next;
        self.shows = held.shows;
        self.invalidate();

        let hidden = held.hidden.iter().copied();
        self.hidden = hidden
            .filter(|window| self.surface(*window).is_some())
            .collect();
        let focused = self.focus.and_then(|leaf| self.surface_of(leaf));
        if focused.is_some_and(|window| self.is_hidden(window)) {
            self.focus = None;
        }
        self.settle_focus();
        self.fullscreen = held.fullscreen().filter(|tab| self.contains(*tab));
        self.switch.clone_from(&held.switch);
        self.history.clone_from(&held.history);
        self.recent.clone_from(&held.recent);
        self.remember_focus();
        self
    }

    /// Which of `held`'s parts each of this state's is: the one of its key, or else the one one
    /// of its tabs was in.
    fn ids_in(&self, held: &DockState) -> Ids {
        let mut ids = Ids {
            held: HashMap::default(),
            given: HashSet::default(),
            after: held.next,
        };
        let was = |tabs: &[TabId]| tabs.iter().find_map(|tab| held.find(*tab));
        ids.same(self.main().0, Some(held.main().0));
        let keyed: HashMap<&str, SurfaceId> = (held.surfaces.iter())
            .filter_map(|was| Some((was.key.as_deref()?, was.id)))
            .collect();
        for window in self.surfaces.iter().skip(1) {
            let keyed = window
                .key
                .as_deref()
                .and_then(|key| keyed.get(key).copied());
            let tabs = self.surface_tabs(window.id);
            let same = keyed.or(was(&tabs).map(|at| at.surface));
            ids.same(window.id.0, same.map(|id| id.0));
        }
        let mut keyed = HashMap::<&str, GroupId>::default();
        let mut leading = HashMap::<TabId, GroupId>::default();
        for was in &held.groups {
            match (was.key.as_deref(), held.group_tabs(was.id).first()) {
                (Some(key), _) => _ = keyed.insert(key, was.id),
                (None, Some(first)) => _ = leading.insert(*first, was.id),
                (None, None) => {}
            }
        }
        for group in &self.groups {
            let same = match group.key.as_deref() {
                Some(key) => keyed.get(key),
                None => (self.group_tabs(group.id).first()).and_then(|first| leading.get(first)),
            };
            ids.same(group.id.0, same.map(|was| was.0));
        }
        let keyed: HashMap<&str, LeafId> = held
            .panes()
            .into_iter()
            .filter_map(|pane| Some((pane.key.as_deref()?, pane.id)))
            .collect();
        for pane in self.panes() {
            let same = match pane.key.as_deref() {
                Some(key) => keyed.get(key).copied(),
                None => pane.entries.iter().find_map(|entry| match entry {
                    Entry::Tab(tab) => held.find(*tab).map(|at| at.leaf),
                    Entry::Group(_) => None,
                }),
            };
            ids.same(pane.id.0, same.map(|leaf| leaf.0));
        }
        let keyed: HashMap<&str, SplitId> = (held.roots().flat_map(splits))
            .filter_map(|(id, key)| Some((key?, id)))
            .collect();
        for (split, key) in self.roots().flat_map(splits) {
            let same = key.and_then(|key| keyed.get(key));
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
