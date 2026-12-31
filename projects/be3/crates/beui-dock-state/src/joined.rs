use be_lib_stable_hash::{HashMap, HashSet};

use be_lib_geometry::Rect;

use super::DockOpener;
use super::{
    Bar, DockCompact, DockGroupKind, DockLock, DockSpecNode, DockState, Entry, Group, GroupId,
    LeafId, Node, Restored, Split, SplitId, TabId, Tree, names::is_made,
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
}

impl DockMapping<'_> {
    fn lock(&self, lock: &DockLock) -> Option<DockLock> {
        Some(match lock {
            DockLock::Area(area) => DockLock::Area((self.key)(area)?),
            DockLock::Group(group) => DockLock::Group((self.key)(group)?),
        })
    }

    pub(super) fn openers(&self, from: &DockState) -> Vec<(TabId, DockOpener)> {
        let openers = from.openers().iter();
        let mapped = openers.filter_map(|(page, opener)| {
            let from = (self.tab)(opener.from)?;
            Some(((self.tab)(*page)?, DockOpener { from, ..*opener }))
        });
        mapped.collect()
    }
}

#[derive(Default)]
pub(super) struct Copied {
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
                    Some(key) if !is_made(key) => DockOutsidePlace::Pane {
                        key: key.to_owned(),
                        index: position.index,
                    },
                    _ if !self.is_nested(position.leaf) => DockOutsidePlace::Window {
                        rect: self.window_rect(position.surface)?,
                    },
                    _ => return None,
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
        }
        self.focus = focus.filter(|leaf| self.leaf(*leaf).is_some());
    }

    pub fn find_group(&self, key: &str) -> Option<GroupId> {
        self.group_by_key(key)
    }

    pub fn joined_groups(&self) -> Vec<(GroupId, TabId)> {
        self.groups
            .iter()
            .filter_map(|group| Some((group.id, joined_host(&group.key)?)))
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
        let group = self.build_group(key, DockGroupKind::Pinned, root, &|inner| {
            !held.contains(&inner)
        })?;
        if self.fullscreen == Some(tab) {
            self.fullscreen = None;
        }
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
        }
        // It was shown when the tab was.
        let stands = shown.and(focus);
        match stands.or_else(|| self.shown_tab(Entry::Group(group))) {
            Some(shown) => self.recent.iter_mut().for_each(|held| {
                if *held == tab {
                    *held = shown;
                }
            }),
            None => self.recent.retain(|held| *held != tab),
        }
        if focused && let Some((inner, _)) = shown {
            self.focus(inner);
        } else if focused {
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
        self.invalidate();
        self.groups
            .retain(|candidate| candidate.id != group && !nested.contains(&candidate.id));
        // The tab was shown when any of them was.
        if holder.is_some()
            && let Some(at) = self.recent.iter().position(|held| inside.contains(held))
        {
            self.recent.insert(at, tab);
        }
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

    pub fn hosted_by(&self, tab: TabId) -> Option<GroupId> {
        let key = joined_key(tab);
        self.groups
            .iter()
            .find(|group| group.key == key)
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

    /// Whether `tab` is `page`, or one of what joined in its place since.
    pub fn is_of(&self, tab: TabId, page: TabId) -> bool {
        let mut within = self.locate(Entry::Tab(tab));
        while let Some((leaf, _)) = within {
            let Some(Tree::Group(group)) = self.tree_of(leaf) else {
                break;
            };
            if self.joined_in_place_of(group) == Some(page) {
                return true;
            }
            within = self.holder(group);
        }
        tab == page
    }

    /// The joined group `leaf` is the bare stage of, and the tab the group took the place of.
    fn joined_stage(&self, leaf: LeafId) -> Option<(GroupId, TabId)> {
        let group = self.stage_group(leaf)?;
        Some((group, self.joined_in_place_of(group)?))
    }

    /// `entry` by what stays of it: the tab a joined group took the place of, whose group is made anew
    /// as it is moved, and anything else as it is.
    pub fn joined_entry(&self, entry: Entry) -> Entry {
        let host = entry
            .group()
            .and_then(|group| self.joined_in_place_of(group));
        host.map_or(entry, Entry::Tab)
    }

    /// The tab the joined group `group` took the place of.
    pub(super) fn joined_in_place_of(&self, group: GroupId) -> Option<TabId> {
        joined_host(&self.group(group)?.key)
    }

    /// The group `leaf` is the bare stage of: its only bare pane, or the bare pane beside its side
    /// panes (`stage_of`). It shows no tab bar of its own, as a joined editor's does not, however
    /// many docks it is joined through.
    fn stage_group(&self, leaf: LeafId) -> Option<GroupId> {
        let Some(Tree::Group(group)) = self.tree_of(leaf) else {
            return None;
        };
        (self.bare_stage(group) == Some(leaf)).then_some(group)
    }

    pub(super) fn bare_stage(&self, group: GroupId) -> Option<LeafId> {
        let tree = Tree::Group(group);
        match self.tree_leaves(tree)[..] {
            [only] => self.is_bare(only).then_some(only),
            _ => self.stage_of(tree),
        }
    }

    /// A group of one bare pane stands for its hosting tab: its tab wears the host's title, icon and
    /// close, and the host's home holds it. Pages stand for the one shown.
    pub fn stands_for(&self, group: GroupId) -> Option<TabId> {
        if self.is_pages(group) {
            let pane = self.last_leaf(group)?;
            return match self.active_entry(pane)? {
                Entry::Tab(page) => Some(page),
                Entry::Group(page) => self.joined_in_place_of(page),
            };
        }
        let host = self.joined_in_place_of(group)?;
        let [leaf] = self.tree_leaves(Tree::Group(group))[..] else {
            return None;
        };
        self.is_bare(leaf).then_some(host)
    }

    fn forget_tab(&mut self, tab: TabId) {
        self.recent.retain(|other| *other != tab);
        self.forget_page(tab);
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
        out.recent = self
            .recent
            .iter()
            .filter_map(|tab| (map.tab)(*tab))
            .filter(|tab| out.contains(*tab))
            .collect();
        out.set_openers(map.openers(self));
        let host = self.group(group).and_then(|held| joined_host(&held.key));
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
                    home: None,
                    display: None,
                })
            })
            .collect();
        out.unlocked = self
            .unlocked
            .iter()
            .filter_map(|lock| map.lock(lock))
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
        out.share_as(self, &copied);
        out.seeded = true;
        out.restored = match &self.restored {
            Restored::Whole => Restored::Whole,
            Restored::Groups(groups) if groups.contains(&group) => Restored::Whole,
            Restored::None | Restored::Groups(_) => Restored::None,
        };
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
                    .and_then(|held| joined_host(&held.key))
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
        if from.restored != Restored::None {
            match &mut self.restored {
                Restored::None => self.restored = Restored::Groups(vec![group]),
                Restored::Whole => {}
                Restored::Groups(groups) => groups.push(group),
            }
        }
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
        if let Some(key) = self.group_key(group).map(str::to_owned) {
            for tab in tabs {
                self.declared_in.entry(tab).or_insert_with(|| key.clone());
            }
        }
        self.put_outside(group, from, map);
        self.set_openers(map.openers(from));
        let host = self.group(group).and_then(|held| joined_host(&held.key));
        for bar in &from.bars {
            let owner = match bar.owner {
                Some(owner) => (map.tab)(owner),
                None => host,
            };
            let (Some(moved), Some(owner)) = ((map.tab)(bar.bar), owner) else {
                continue;
            };
            // Held anew, for the bars to lie in the order `from` has them in.
            self.remove_bar(moved);
            self.add_bar(moved, Some(owner), bar.placement);
            self.set_bar_hidden(moved, bar.hidden);
        }
        let inner: HashSet<String> = std::iter::once(group)
            .chain(self.nested_groups(Tree::Group(group)))
            .flat_map(|tree| self.tree_leaves(Tree::Group(tree)))
            .filter_map(|leaf| self.leaf(leaf)?.area.clone())
            .collect();
        self.unlocked
            .retain(|lock| !matches!(lock, DockLock::Area(area) if inner.contains(area)));
        for group in copied.groups.values() {
            if let Some(key) = self.group_key(*group).map(str::to_owned) {
                self.set_locked(DockLock::Group(key), true);
            }
        }
        self.share_as(from, &copied);
        for lock in &from.unlocked {
            if let Some(lock) = map.lock(lock) {
                self.set_locked(lock, false);
            }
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

    /// Has the panes of each group copied from `from` show together where those of its own do.
    fn share_as(&mut self, from: &DockState, copied: &Copied) {
        for (source, copy) in &copied.groups {
            self.set_share(*copy, from.share_of(*source));
        }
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
                    let Some(entry) = self.copy_entry(from, *entry, map, copied) else {
                        continue;
                    };
                    if index == leaf.active {
                        active = entries.len();
                    }
                    entries.push(entry);
                }
                let key = (map.key)(&leaf.key);
                let keep = leaf.keep && key.is_some();
                if entries.is_empty() && !keep {
                    return None;
                }
                let mut copy = self.new_leaf(entries);
                copy.active = active;
                copy.vertical = leaf.vertical;
                copy.icons_only = leaf.icons_only;
                copy.sidebar = leaf.sidebar;
                if let Some(key) = key {
                    copy.key = self.named(&key);
                }
                copy.keep = keep;
                copy.area = leaf.area.as_deref().and_then(map.key);
                copy.bare = leaf.bare;
                copy.hide_empty_bar = leaf.hide_empty_bar;
                copy.first_page_of = leaf.first_page_of.and_then(map.tab);
                copied.leaves.insert(leaf.id, copy.id);
                Some(Node::Leaf(copy))
            }
            Node::Split(split) => {
                let first = self.copy_node(from, &split.first, map, copied);
                let second = self.copy_node(from, &split.second, map, copied);
                match (first, second) {
                    (Some(first), Some(second)) => Some(Node::Split(Split {
                        key: self.copied(&split.key, map),
                        id: SplitId(self.mint()),
                        direction: split.direction,
                        size: split.size,
                        first: Box::new(first),
                        second: Box::new(second),
                        adjusted: split.adjusted,
                    })),
                    (Some(only), None) | (None, Some(only)) => Some(only),
                    (None, None) => None,
                }
            }
        }
    }

    pub(super) fn copy_entry(
        &mut self,
        from: &DockState,
        entry: Entry,
        map: &DockMapping<'_>,
        copied: &mut Copied,
    ) -> Option<Entry> {
        match entry {
            Entry::Tab(tab) => (map.tab)(tab).map(|tab| self.hosted_entry(tab)),
            Entry::Group(group) => self.copy_group(from, group, map, copied),
        }
    }

    /// The key a copy of the part `key` names has here.
    fn copied(&mut self, key: &str, map: &DockMapping<'_>) -> String {
        let key = (map.key)(key).unwrap_or_default();
        self.named(&key)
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
        if let Some(tab) = (map.group)(&source.key) {
            return Some(Entry::Tab(tab));
        }
        let root = self.copy_node(from, &source.root, map, copied)?;
        let id = GroupId(self.mint());
        let key = self.copied(&source.key, map);
        self.invalidate();
        self.groups.push(Group {
            id,
            root,
            kind: source.kind,
            key,
        });
        copied.groups.insert(group, id);
        Some(Entry::Group(id))
    }
}
