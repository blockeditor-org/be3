use be_lib_stable_hash::{HashMap, HashSet};

use be_lib_geometry::Rect;

use super::{
    Bar, DockBarPane, DockCompact, DockHome, DockSpecNode, DockState, DockVisit, Entry, Group,
    GroupId, Home, LeafId, Node, Split, SplitId, TabId, Tree,
};

const JOINED: &str = "joined:";
/// How many joined groups `standing_in` follows outwards, as nesting is bounded.
const MAX_STANDING_DEPTH: usize = 16;

pub fn joined_key(host: TabId) -> String {
    format!("{JOINED}{}", host.value())
}

pub fn joined_host(key: &str) -> Option<TabId> {
    key.strip_prefix(JOINED)?.parse().ok().map(TabId::new)
}

pub fn joined_prefix(host: TabId) -> String {
    format!("{}/", joined_key(host))
}

/// Where a tab moved out of a joined group went, so restoring the inner dock can put it back.
#[derive(Clone, Debug, PartialEq)]
pub struct DockOutside {
    pub tab: TabId,
    pub place: DockOutsidePlace,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DockOutsidePlace {
    Pane { key: String, index: usize },
    Window { rect: Rect },
}

pub struct DockMapping<'a> {
    pub tab: &'a dyn Fn(TabId) -> Option<TabId>,
    pub key: &'a dyn Fn(&str) -> Option<String>,
    pub group: &'a dyn Fn(&str) -> Option<TabId>,
    /// Maps the pane a bar shows on (`DockBarPane`); `None` maps its first step with `tab`.
    pub pane: Option<&'a dyn Fn(&DockBarPane) -> Option<DockBarPane>>,
}

impl DockMapping<'_> {
    fn pane(&self, pane: &DockBarPane) -> Option<DockBarPane> {
        match self.pane {
            Some(map) => map(pane),
            None => pane.mapped(self.tab),
        }
    }
}

#[derive(Default)]
struct Copied {
    leaves: HashMap<LeafId, LeafId>,
    groups: HashMap<GroupId, GroupId>,
}

impl DockState {
    /// The focused tab or, while the focused pane shows a joined group or is an empty one inside
    /// one, the tab that group joins in place of: what has the focus, for a pane with no tab of its
    /// own.
    pub fn focused_or_host(&self) -> Option<TabId> {
        if let Some(tab) = self.focused_tab() {
            return Some(tab);
        }
        let mut leaf = self.focused_leaf()?;
        let shown = self.active_entry(leaf).and_then(Entry::group);
        if let Some(host) = shown.and_then(|group| joined_host(self.group_key(group)?)) {
            return Some(host);
        }
        while let Some(Tree::Group(group)) = self.tree_of(leaf) {
            if let Some(host) = self.group_key(group).and_then(joined_host) {
                return Some(host);
            }
            leaf = self.holder(group)?.0;
        }
        None
    }

    /// The pane whose bar says it has the focus: the focused one or, while that is bare, the one
    /// its group is in, if any.
    pub fn focused_bar(&self) -> Option<LeafId> {
        let mut leaf = self.focused_leaf()?;
        while self.is_bare(leaf)
            && let Some(Tree::Group(group)) = self.tree_of(leaf)
        {
            leaf = self.holder(group)?.0;
        }
        Some(leaf)
    }

    pub fn outside(&self) -> &[DockOutside] {
        &self.outside
    }

    pub fn set_outside(&mut self, outside: Vec<DockOutside>) {
        self.outside = outside;
    }

    pub fn outside_of(
        &self,
        group: GroupId,
        inner: &dyn Fn(TabId) -> Option<TabId>,
    ) -> Vec<DockOutside> {
        let inside = self.group_tabs(group);
        self.all_tabs()
            .into_iter()
            .filter(|tab| !inside.contains(tab))
            .filter_map(|tab| {
                let held = inner(tab)?;
                let position = self.find(tab)?;
                let place = match self.pane_key(position.leaf) {
                    Some(key) => DockOutsidePlace::Pane {
                        key: key.to_owned(),
                        index: position.index,
                    },
                    None if !self.is_nested(position.leaf) => DockOutsidePlace::Window {
                        rect: self.window_rect(position.surface)?,
                    },
                    None => return None,
                };
                Some(DockOutside { tab: held, place })
            })
            .collect()
    }

    fn put_outside(&mut self, group: GroupId, from: &DockState, map: &DockMapping<'_>) {
        let focus = self.focus;
        for outside in &from.outside {
            let Some(tab) = (map.tab)(outside.tab) else {
                continue;
            };
            match &outside.place {
                DockOutsidePlace::Pane { key, index } => {
                    let Some(leaf) = self
                        .leaf_by_key(key)
                        .filter(|leaf| !self.contains_leaf(Entry::Group(group), *leaf))
                    else {
                        continue;
                    };
                    self.take(Entry::Tab(tab));
                    if self.leaf(leaf).is_some() {
                        self.insert_entry(leaf, *index, Entry::Tab(tab));
                    }
                }
                DockOutsidePlace::Window { rect } => {
                    self.take(Entry::Tab(tab));
                    self.open_window_with(*rect, vec![Entry::Tab(tab)]);
                }
            }
            if self.contains(tab) {
                self.homes.retain(|home| home.tab != tab);
                self.homes.push(Home {
                    tab,
                    place: DockHome::Group(group),
                    within: None,
                });
            }
        }
        self.focus = focus.filter(|leaf| self.leaf(*leaf).is_some());
    }

    pub fn find_group(&self, key: &str) -> Option<GroupId> {
        self.group_by_key(key)
    }

    pub fn joined_groups(&self) -> Vec<(GroupId, TabId)> {
        self.groups
            .iter()
            .filter_map(|group| Some((group.id, joined_host(group.key.as_deref()?)?)))
            .collect()
    }

    pub fn host_group(
        &mut self,
        tab: TabId,
        key: &str,
        root: &DockSpecNode,
        focus: Option<TabId>,
    ) -> Option<GroupId> {
        let (leaf, index) = self.locate(Entry::Tab(tab))?;
        let focused = self.focused_tab() == Some(tab);
        let held: HashSet<TabId> = self.all_tabs().into_iter().collect();
        let group = self.build_group(key, true, root, &|inner| !held.contains(&inner))?;
        self.forget_hosting_tab(tab);
        if let Some(holder) = self.leaf_mut(leaf) {
            holder.entries[index] = Entry::Group(group);
        }
        let shown = focus
            .filter(|shown| self.group_tabs(group).contains(shown))
            .and_then(|shown| self.locate(Entry::Tab(shown)));
        if let Some((inner, at)) = shown {
            if let Some(holder) = self.leaf_mut(inner) {
                holder.active = at;
            }
            if focused {
                self.focus(inner);
                self.normalize();
                self.settle_focus();
                return Some(group);
            }
        }
        if focused {
            let inner = self
                .tree_leaves(Tree::Group(group))
                .into_iter()
                .find(|leaf| !self.entries(*leaf).is_empty());
            if let Some(inner) = inner {
                self.focus(inner);
            }
        }
        self.normalize();
        self.settle_focus();
        Some(group)
    }

    pub fn unhost_group(&mut self, group: GroupId, tab: TabId) {
        let inside = self.group_tabs(group);
        let focused = self
            .focus
            .is_some_and(|focus| self.within(focus, Tree::Group(group)));
        let holder = self.holder(group).filter(|_| !self.contains(tab));
        let nested = self.nested_groups(Tree::Group(group));
        for parked in std::iter::once(group).chain(nested.iter().copied()) {
            self.park_lock(parked);
        }
        self.invalidate();
        self.groups
            .retain(|candidate| candidate.id != group && !nested.contains(&candidate.id));
        for inner in inside {
            self.forget_tab(inner);
        }
        match holder.and_then(|(leaf, index)| Some((self.leaf_mut(leaf)?, leaf, index))) {
            Some((held, leaf, index)) => {
                held.entries[index] = Entry::Tab(tab);
                if focused {
                    self.focus(leaf);
                }
            }
            None => {
                let orphan: Vec<(LeafId, usize)> = self
                    .surfaces
                    .iter()
                    .flat_map(|surface| self.leaves(surface.id))
                    .flat_map(|leaf| {
                        self.entries(leaf)
                            .into_iter()
                            .enumerate()
                            .filter(|(_, entry)| *entry == Entry::Group(group))
                            .map(move |(index, _)| (leaf, index))
                    })
                    .collect();
                for (leaf, index) in orphan.into_iter().rev() {
                    if let Some(held) = self.leaf_mut(leaf) {
                        held.entries.remove(index);
                        held.active = held.active.min(held.entries.len().saturating_sub(1));
                    }
                }
            }
        }
        self.normalize();
        self.settle_focus();
    }

    fn forget_hosting_tab(&mut self, tab: TabId) {
        self.recent.retain(|other| *other != tab);
        self.forget_visits(tab);
        if self.fullscreen == Some(tab) {
            self.fullscreen = None;
        }
    }

    pub fn hosted_by(&self, tab: TabId) -> Option<GroupId> {
        let key = joined_key(tab);
        self.groups
            .iter()
            .find(|group| group.key.as_deref() == Some(key.as_str()))
            .map(|group| group.id)
    }

    /// The tab `tab` stands in for: itself, or, while it shows in the bare stage of a joined group
    /// (`joined_stage`), the tab that group took the place of, followed outwards. What a stacked
    /// dock names and counts, so a document reads as itself, not as its editor's stage.
    pub fn standing_in(&self, tab: TabId) -> TabId {
        let mut standing = tab;
        let mut entry = Entry::Tab(tab);
        for _ in 0..MAX_STANDING_DEPTH {
            let Some((leaf, _)) = self.locate(entry) else {
                break;
            };
            let Some((group, host)) = self.joined_stage(leaf) else {
                break;
            };
            // The host tab gave way to the group, so the group is what stands in the dock
            // around it: go on outwards from where the group is.
            standing = host;
            entry = Entry::Group(group);
        }
        standing
    }

    /// The pane whose tabs `leaf`'s tab commands (next, previous) walk: itself, or, while it is the
    /// bare stage of a group (`stage_group`), the pane that group sits in as the tab it took
    /// the place of, followed outwards. So with a joined editor's stage focused, the keys walk the
    /// documents beside it, not the stage's one tab.
    pub fn standing_leaf(&self, leaf: LeafId) -> LeafId {
        let mut standing = leaf;
        for _ in 0..MAX_STANDING_DEPTH {
            let Some((outer, _)) = self
                .stage_group(standing)
                .and_then(|group| self.locate(Entry::Group(group)))
            else {
                break;
            };
            standing = outer;
        }
        standing
    }

    /// The joined group `leaf` is the bare stage of, and the tab the group took the place of.
    fn joined_stage(&self, leaf: LeafId) -> Option<(GroupId, TabId)> {
        let group = self.stage_group(leaf)?;
        Some((group, self.joined_in_place_of(group)?))
    }

    /// The tab the joined group `group` took the place of.
    pub(super) fn joined_in_place_of(&self, group: GroupId) -> Option<TabId> {
        joined_host(self.group(group)?.key.as_deref()?)
    }

    /// The group `leaf` is the bare stage of: its only bare pane, or the bare pane beside its side
    /// panes (`stage_of`). It shows no tab bar of its own, as a joined editor's does not, however
    /// many docks it is joined through.
    fn stage_group(&self, leaf: LeafId) -> Option<GroupId> {
        let Some(Tree::Group(group)) = self.tree_of(leaf) else {
            return None;
        };
        let tree = Tree::Group(group);
        let stage = match self.tree_leaves(tree)[..] {
            [only] => self.is_bare(only).then_some(only),
            _ => self.stage_of(tree),
        };
        (stage == Some(leaf)).then_some(group)
    }

    /// A group of one bare pane stands for its hosting tab: its tab wears the host's title, icon and
    /// close, and the host's home holds it.
    pub fn stands_for(&self, group: GroupId) -> Option<TabId> {
        let host = self.joined_in_place_of(group)?;
        let [leaf] = self.tree_leaves(Tree::Group(group))[..] else {
            return None;
        };
        self.is_bare(leaf).then_some(host)
    }

    fn forget_tab(&mut self, tab: TabId) {
        self.homes.retain(|home| home.tab != tab);
        self.recent.retain(|other| *other != tab);
        self.forget_visits(tab);
        if self.fullscreen == Some(tab) {
            self.fullscreen = None;
        }
    }

    pub fn subtree(&self, group: GroupId, map: &DockMapping<'_>) -> DockState {
        let mut out = DockState::new(Vec::new());
        let mut copied = Copied::default();
        let root = self
            .group(group)
            .and_then(|held| out.copy_node(self, &held.root, map, &mut copied));
        let main = out.main();
        if let Some(root) = root
            && let Some(surface) = out.surface_mut(main)
        {
            surface.root = root;
        }
        out.focus = self
            .focus
            .and_then(|focus| copied.leaves.get(&focus).copied())
            .or_else(|| out.leaves(main).first().copied());
        out.root = self.root.and_then(|tab| (map.tab)(tab));
        out.recent = self
            .recent
            .iter()
            .filter_map(|tab| (map.tab)(*tab))
            .filter(|tab| out.contains(*tab))
            .collect();
        out.history = self
            .history
            .iter()
            .filter_map(|visit| {
                Some(DockVisit {
                    from: (map.tab)(visit.from)?,
                    to: (map.tab)(visit.to)?,
                })
            })
            .collect();
        for home in &self.homes {
            let Some(tab) = (map.tab)(home.tab).filter(|tab| out.contains(*tab)) else {
                continue;
            };
            let place = match &home.place {
                DockHome::Area(area) => (map.key)(area).map(DockHome::Area),
                DockHome::Group(group) => copied.groups.get(group).copied().map(DockHome::Group),
            };
            if let Some(place) = place {
                out.homes.push(Home {
                    tab,
                    place,
                    within: None,
                });
            }
        }
        let host = self
            .group(group)
            .and_then(|held| joined_host(held.key.as_deref()?));
        out.bars = self
            .bars
            .iter()
            .filter_map(|bar| {
                let owner = match bar.owner? {
                    owner if Some(owner) == host => None,
                    owner => Some((map.tab)(owner)?),
                };
                Some(Bar {
                    bar: (map.tab)(bar.bar)?,
                    owner,
                    placement: bar.placement,
                    hidden: bar.hidden,
                    pane: bar.pane.as_ref().and_then(|pane| map.pane(pane)),
                    home: None,
                    display: None,
                    slot: bar.slot,
                })
            })
            .collect();
        out.unlocked = self
            .unlocked
            .iter()
            .filter_map(|place| match place {
                DockHome::Area(area) => (map.key)(area).map(DockHome::Area),
                DockHome::Group(group) => copied.groups.get(group).copied().map(DockHome::Group),
            })
            .collect();
        out.compact = self
            .compact
            .iter()
            .filter_map(|held| {
                Some(DockCompact {
                    stage: (map.tab)(held.stage)?,
                    shown: held.shown.and_then(|tab| (map.tab)(tab)),
                    ..*held
                })
            })
            .collect();
        out.seeded = true;
        out
    }

    pub fn graft(&mut self, group: GroupId, from: &DockState, map: &DockMapping<'_>) {
        if self.group(group).is_none() {
            return;
        }
        let focused = self
            .focus
            .is_some_and(|focus| self.within(focus, Tree::Group(group)));
        let source = from.main();
        let arriving: Vec<(TabId, TabId)> = from
            .surface_tabs(source)
            .into_iter()
            .filter_map(|inner| Some((inner, (map.tab)(inner)?)))
            .collect();
        let nested = self.nested_groups(Tree::Group(group));
        let joined: HashSet<GroupId> = nested
            .iter()
            .copied()
            .filter(|nested| {
                self.group(*nested)
                    .and_then(|held| joined_host(held.key.as_deref()?))
                    .is_some()
            })
            .collect();
        let dropped: HashSet<GroupId> = nested
            .iter()
            .copied()
            .filter(|nested| {
                !joined.contains(nested)
                    && !joined
                        .iter()
                        .any(|kept| self.nested_groups(Tree::Group(*kept)).contains(nested))
            })
            .collect();
        self.invalidate();
        self.groups
            .retain(|candidate| !dropped.contains(&candidate.id));
        let emptied = Node::Leaf(self.new_leaf(Vec::new()));
        if let Some(root) = self.root_mut(Tree::Group(group)) {
            *root = emptied;
        }
        for (_, tab) in &arriving {
            self.take(Entry::Tab(*tab));
        }
        let mut copied = Copied::default();
        let root = from
            .root(Tree::Surface(source))
            .and_then(|root| self.copy_node(from, root, map, &mut copied))
            .unwrap_or_else(|| Node::Leaf(self.new_leaf(Vec::new())));
        if let Some(held) = self.root_mut(Tree::Group(group)) {
            *held = root;
        }
        let orphans: Vec<GroupId> = joined
            .into_iter()
            .filter(|orphan| self.holder(*orphan).is_none())
            .collect();
        for orphan in orphans {
            let inner = self.nested_groups(Tree::Group(orphan));
            self.invalidate();
            self.groups
                .retain(|candidate| candidate.id != orphan && !inner.contains(&candidate.id));
        }
        let tabs: Vec<TabId> = arriving.iter().map(|(_, tab)| *tab).collect();
        self.compact.retain(|held| !tabs.contains(&held.stage));
        for held in &from.compact {
            let Some(stage) = (map.tab)(held.stage) else {
                continue;
            };
            self.compact.push(DockCompact {
                stage,
                shown: held.shown.and_then(|tab| (map.tab)(tab)),
                ..*held
            });
        }
        self.homes.retain(|home| !tabs.contains(&home.tab));
        for (inner, tab) in arriving {
            if !self.contains(tab) {
                continue;
            }
            let given = from.homes.iter().find(|home| home.tab == inner);
            let place = given.and_then(|home| match &home.place {
                DockHome::Area(area) => (map.key)(area).map(DockHome::Area),
                DockHome::Group(held) => copied.groups.get(held).copied().map(DockHome::Group),
            });
            let home = match place {
                Some(place) => Home {
                    tab,
                    place,
                    within: Some(group),
                },
                None => Home {
                    tab,
                    place: DockHome::Group(group),
                    within: None,
                },
            };
            self.homes.push(home);
        }
        self.put_outside(group, from, map);
        let host = self
            .group(group)
            .and_then(|held| joined_host(held.key.as_deref()?));
        for bar in &from.bars {
            let owner = match bar.owner {
                Some(owner) => (map.tab)(owner),
                None => host,
            };
            let (Some(moved), Some(owner)) = ((map.tab)(bar.bar), owner) else {
                continue;
            };
            self.add_bar(moved, Some(owner), bar.placement);
            self.set_bar_placement(moved, bar.placement);
            self.set_bar_hidden(moved, bar.hidden);
            if let Some(held) = self.bars.iter_mut().find(|held| held.bar == moved) {
                held.pane = bar.pane.as_ref().and_then(|pane| map.pane(pane));
                held.slot = bar.slot;
            }
        }
        for bar in &from.bars {
            if let Some(moved) = (map.tab)(bar.bar) {
                self.place_by_slot(moved);
            }
        }
        let unlocked: Vec<DockHome> = from
            .unlocked
            .iter()
            .filter_map(|place| match place {
                DockHome::Area(area) => (map.key)(area).map(DockHome::Area),
                DockHome::Group(held) => copied.groups.get(held).copied().map(DockHome::Group),
            })
            .collect();
        let inner: HashSet<String> = std::iter::once(group)
            .chain(self.nested_groups(Tree::Group(group)))
            .flat_map(|tree| self.tree_leaves(Tree::Group(tree)))
            .filter_map(|leaf| self.leaf(leaf)?.area.clone())
            .collect();
        self.unlocked
            .retain(|place| !matches!(place, DockHome::Area(area) if inner.contains(area)));
        for place in unlocked {
            self.set_locked(place, false);
        }
        self.normalize();
        let refocus = from
            .focus
            .and_then(|focus| copied.leaves.get(&focus).copied())
            .filter(|leaf| focused && self.leaf(*leaf).is_some());
        if let Some(leaf) = refocus {
            self.focus = Some(leaf);
        }
        self.settle_focus();
    }

    fn copy_node(
        &mut self,
        from: &DockState,
        node: &Node,
        map: &DockMapping<'_>,
        copied: &mut Copied,
    ) -> Option<Node> {
        match node {
            Node::Leaf(leaf) => {
                let mut entries = Vec::new();
                let mut active = 0;
                for (index, entry) in leaf.entries.iter().enumerate() {
                    let entry = match entry {
                        Entry::Tab(tab) => (map.tab)(*tab).map(|tab| self.hosted_entry(tab)),
                        Entry::Group(group) => self.copy_group(from, *group, map, copied),
                    };
                    let Some(entry) = entry else {
                        continue;
                    };
                    if index == leaf.active {
                        active = entries.len();
                    }
                    entries.push(entry);
                }
                let key = leaf.key.as_deref().and_then(map.key);
                let keep = leaf.keep && key.is_some();
                if entries.is_empty() && !keep {
                    return None;
                }
                let mut copy = self.new_leaf(entries);
                copy.active = active;
                copy.vertical = leaf.vertical;
                copy.icons_only = leaf.icons_only;
                copy.sidebar = leaf.sidebar;
                copy.key = key;
                copy.keep = keep;
                copy.area = leaf.area.as_deref().and_then(map.key);
                copy.bare = leaf.bare;
                copy.hide_empty_bar = leaf.hide_empty_bar;
                copied.leaves.insert(leaf.id, copy.id);
                Some(Node::Leaf(copy))
            }
            Node::Split(split) => {
                let first = self.copy_node(from, &split.first, map, copied);
                let second = self.copy_node(from, &split.second, map, copied);
                match (first, second) {
                    (Some(first), Some(second)) => Some(Node::Split(Split {
                        id: SplitId(self.mint()),
                        direction: split.direction,
                        size: split.size,
                        first: Box::new(first),
                        second: Box::new(second),
                        key: split.key.as_deref().and_then(map.key),
                        adjusted: split.adjusted,
                    })),
                    (Some(only), None) | (None, Some(only)) => Some(only),
                    (None, None) => None,
                }
            }
        }
    }

    fn hosted_entry(&mut self, tab: TabId) -> Entry {
        match self.group_by_key(&joined_key(tab)) {
            Some(group) => {
                self.take(Entry::Group(group));
                Entry::Group(group)
            }
            None => Entry::Tab(tab),
        }
    }

    fn copy_group(
        &mut self,
        from: &DockState,
        group: GroupId,
        map: &DockMapping<'_>,
        copied: &mut Copied,
    ) -> Option<Entry> {
        let source = from.group(group)?;
        if let Some(tab) = source.key.as_deref().and_then(map.group) {
            return Some(Entry::Tab(tab));
        }
        let root = self.copy_node(from, &source.root, map, copied)?;
        let id = GroupId(self.mint());
        self.invalidate();
        self.groups.push(Group {
            id,
            root,
            pinned: source.pinned,
            key: source.key.as_deref().and_then(map.key),
        });
        copied.groups.insert(group, id);
        Some(Entry::Group(id))
    }

    pub fn rehome(&mut self, tab: TabId, group: GroupId) {
        let groups: HashSet<GroupId> = self.groups.iter().map(|held| held.id).collect();
        for home in &mut self.homes {
            if home.tab == tab
                && matches!(home.place, DockHome::Group(held) if !groups.contains(&held))
            {
                home.place = DockHome::Group(group);
                home.within = None;
            }
        }
    }

    pub(super) fn home_group(&self, tab: TabId) -> Option<GroupId> {
        let within = self
            .homes
            .iter()
            .find(|home| home.tab == tab)
            .and_then(|home| home.within)
            .filter(|group| self.group(*group).is_some());
        if within.is_some() {
            return within;
        }
        match self.home(tab)? {
            DockHome::Group(group) => Some(group),
            DockHome::Area(area) => {
                let trees = self
                    .surfaces
                    .iter()
                    .map(|surface| Tree::Surface(surface.id))
                    .chain(self.groups.iter().map(|group| Tree::Group(group.id)));
                let leaf = trees
                    .flat_map(|tree| self.tree_leaves(tree))
                    .find(|leaf| self.area_of(*leaf) == Some(area.as_str()))?;
                self.pinned_group_of(leaf)
            }
        }
    }
}
