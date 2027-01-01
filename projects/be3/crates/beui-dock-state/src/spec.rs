use std::collections::BTreeMap;

use be_lib_stable_hash::HashSet;

use be_lib_geometry::Direction;
use be_lib_geometry::{Pos2, Rect, Vec2};

use super::{
    Bar, DockBand, DockBarPlacement, DockCompact, DockGroupKind, DockLock, DockOutside, DockState,
    Entry, FLOATING_SIZE, Group, GroupId, Leaf, LeafId, MIN_SIDEBAR_WIDTH, Node, Restored,
    SIDE_PANEL_WIDTH, Side, Split, SplitId, SplitSize, Surface, SurfaceId, TabId, Tree,
    joined_host,
    names::{is_made, made_key},
};

const FLOAT_ORIGIN: Pos2 = Pos2::new(64.0, 48.0);

/// Where a tab goes as it is added, in the tab of a document that is open.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum DockOpensIn<T> {
    /// After the document, in its pane, as what a link in it opens does.
    After(T),
    /// In a side pane at the document's right, as what is about it does.
    Beside(T),
    /// Over the document, whose tab shows and is named after this one until back uncovers it.
    Over(T),
}

impl<T> DockOpensIn<T> {
    pub fn map<U>(self, to: impl FnOnce(T) -> U) -> DockOpensIn<U> {
        match self {
            Self::After(document) => DockOpensIn::After(to(document)),
            Self::Beside(document) => DockOpensIn::Beside(to(document)),
            Self::Over(document) => DockOpensIn::Over(to(document)),
        }
    }

    pub fn document(self) -> T {
        match self {
            Self::After(document) | Self::Beside(document) | Self::Over(document) => document,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DockSpec {
    pub main: Option<DockSpecNode>,
    pub windows: Vec<DockSpecWindow>,
    pub focus: Option<TabId>,
    /// What each page was opened from (`DockState::openers`).
    pub openers: BTreeMap<TabId, super::DockOpener>,
    /// Where each tab declared here goes as it is added.
    pub opens_in: BTreeMap<TabId, DockOpensIn<TabId>>,
    /// A tab closed before, whose documents declared here go back as they lay in it
    /// (`DockState::parts`).
    pub putting_back: Option<DockState>,
    /// The document each tab is a side pane of (`DockOpensIn::Beside`).
    pub side_panes: BTreeMap<TabId, TabId>,
    pub see_through: Vec<TabId>,
    pub bars: Vec<DockSpecBar>,
    pub outside: Vec<DockOutside>,
    pub unlocked: Vec<DockLock>,
    pub compact: Vec<DockCompact>,
    /// The tabs whose panes show together (`DockState::together`).
    pub together: Vec<(String, f32)>,
    pub auto_hidden: Vec<DockBand>,
    /// The pinned group, by its key, that each tab lying out of the one it was declared in may go
    /// back into.
    pub belongs: Vec<(TabId, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DockSpecBar {
    pub bar: TabId,
    pub owner: Option<TabId>,
    pub placement: DockBarPlacement,
    pub hidden: bool,
    /// The display the dock's own bar is declared on (`DockState::bar_display`), by the name its
    /// host knows it by; `None` is the first, whichever that is.
    pub home: Option<String>,
    /// The one it was moved to since.
    pub display: Option<String>,
}

/// Where a window opens the first time it is added: one already there stays where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DockWindowOpening {
    At(Rect),
    /// At this size, where the window manager puts new windows.
    Sized(Vec2),
    /// Filling the area of its display, to go back to this size.
    Filling(Vec2),
}

impl DockWindowOpening {
    /// Where the window is until the window manager places it.
    pub fn rect(self) -> Rect {
        match self {
            Self::At(rect) => rect,
            Self::Sized(size) | Self::Filling(size) => Rect::from_min_size(FLOAT_ORIGIN, size),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DockSpecWindow {
    pub key: String,
    pub opens: DockWindowOpening,
    /// Where the host last put the window when it shows it on its own (its opaque host place),
    /// which `opens` may not say while the host keeps the window on smaller displays.
    pub placed: Option<String>,
    /// The window opens hidden and unfocused when it is first added (`DockState::hide_window`);
    /// a window already there keeps whether it shows.
    pub hidden: bool,
    pub root: Option<DockSpecNode>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DockSpecNode {
    Split {
        key: String,
        direction: Direction,
        size: SplitSize,
        first: Box<DockSpecNode>,
        second: Box<DockSpecNode>,
    },
    Pane(DockSpecPane),
}

#[derive(Clone, Debug, PartialEq)]
pub struct DockSpecPane {
    pub key: String,
    pub entries: Vec<DockSpecEntry>,
    pub active: usize,
    pub vertical: bool,
    pub icons_only: bool,
    pub sidebar: f32,
    pub keep: bool,
    pub area: Option<String>,
    pub bare: bool,
    /// Draws no bar (no grip, no menu) while the pane holds no tab, so only its `empty` view shows.
    pub hide_empty_bar: bool,
    /// The tab whose first page its one tab is, which then stands beside the other panes, with no
    /// bar, and takes no other tab (`beside`).
    pub first_page_of: Option<TabId>,
}

impl DockSpecPane {
    pub fn locked(&self) -> bool {
        self.area.as_deref() == Some(self.key.as_str())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum DockSpecEntry {
    Tab(TabId),
    Group {
        key: String,
        kind: DockGroupKind,
        root: Box<DockSpecNode>,
    },
}

#[derive(Clone, Copy)]
enum Holder<'a> {
    Main,
    Window(&'a DockSpecWindow),
    Group(&'a str),
}

#[derive(Clone, Copy)]
struct Step<'a> {
    split: &'a DockSpecNode,
    first: bool,
}

pub(super) struct Site<'a> {
    pub(super) pane: &'a DockSpecPane,
    path: Vec<usize>,
    holder: Holder<'a>,
    steps: Vec<Step<'a>>,
}

#[derive(Default)]
struct Keys {
    panes: HashSet<String>,
    splits: HashSet<String>,
    windows: HashSet<String>,
    groups: HashSet<String>,
}

impl DockSpec {
    pub fn owner_tab(&self, owner: TabId) -> Option<TabId> {
        if self.roots().any(|root| holds_tab(root, owner)) {
            return Some(owner);
        }
        self.roots()
            .find_map(|root| hosted_root(root, owner))
            .and_then(first_shown)
    }

    pub fn tabs(&self) -> Vec<TabId> {
        let mut tabs = Vec::new();
        for site in self.sites() {
            for entry in &site.pane.entries {
                if let DockSpecEntry::Tab(tab) = entry {
                    tabs.push(*tab);
                }
            }
        }
        tabs
    }

    /// Each tab a pinned group declares, with the key of the innermost.
    pub fn pinned_tabs(&self) -> BTreeMap<TabId, String> {
        let mut tabs = BTreeMap::new();
        for root in self.roots() {
            pinned_tabs(root, None, &mut tabs);
        }
        tabs.extend(self.belongs.iter().cloned());
        tabs
    }

    /// Leaves out the tabs `gone`, and the docks joined in their place.
    pub fn without(mut self, gone: &[TabId]) -> Self {
        if !gone.is_empty() {
            self.each_root(&mut |root| leave_out(root, gone));
        }
        self
    }

    pub(super) fn each_root(&mut self, change: &mut dyn FnMut(&mut DockSpecNode)) {
        let windows = self.windows.iter_mut();
        (self.main.iter_mut())
            .chain(windows.filter_map(|window| window.root.as_mut()))
            .for_each(change);
    }

    pub(super) fn roots(&self) -> impl Iterator<Item = &DockSpecNode> {
        let windows = self.windows.iter();
        (self.main.iter()).chain(windows.filter_map(|window| window.root.as_ref()))
    }

    fn sites(&self) -> Vec<Site<'_>> {
        let mut sites = Vec::new();
        if let Some(main) = &self.main {
            collect(main, vec![0], Holder::Main, Vec::new(), &mut sites);
        }
        for (index, window) in self.windows.iter().enumerate() {
            if let Some(root) = &window.root {
                collect(
                    root,
                    vec![index + 1],
                    Holder::Window(window),
                    Vec::new(),
                    &mut sites,
                );
            }
        }
        sites
    }

    fn keys(&self) -> Keys {
        let mut keys = Keys::default();
        if let Some(main) = &self.main {
            gather(main, &mut keys);
        }
        for window in &self.windows {
            keys.windows.insert(window.key.clone());
            if let Some(root) = &window.root {
                gather(root, &mut keys);
            }
        }
        keys
    }
}

fn leave_out(node: &mut DockSpecNode, gone: &[TabId]) {
    match node {
        DockSpecNode::Split { first, second, .. } => {
            leave_out(first, gone);
            leave_out(second, gone);
        }
        DockSpecNode::Pane(pane) => pane.entries.retain_mut(|entry| match entry {
            DockSpecEntry::Tab(tab) => !gone.contains(tab),
            DockSpecEntry::Group { key, root, .. } => {
                leave_out(root, gone);
                joined_host(key).is_none_or(|host| !gone.contains(&host))
            }
        }),
    }
}

fn pinned_tabs(node: &DockSpecNode, within: Option<&str>, tabs: &mut BTreeMap<TabId, String>) {
    match node {
        DockSpecNode::Split { first, second, .. } => {
            pinned_tabs(first, within, tabs);
            pinned_tabs(second, within, tabs);
        }
        DockSpecNode::Pane(pane) => {
            for entry in &pane.entries {
                match entry {
                    DockSpecEntry::Tab(tab) => {
                        tabs.extend(within.map(|key| (*tab, key.to_owned())));
                    }
                    DockSpecEntry::Group { key, kind, root } => {
                        let host = within.zip(joined_host(key));
                        tabs.extend(host.map(|(key, host)| (host, key.to_owned())));
                        let pinned = *kind == DockGroupKind::Pinned;
                        let within = pinned.then_some(key.as_str()).or(within);
                        pinned_tabs(root, within, tabs);
                    }
                }
            }
        }
    }
}

fn collect<'a>(
    node: &'a DockSpecNode,
    path: Vec<usize>,
    holder: Holder<'a>,
    steps: Vec<Step<'a>>,
    sites: &mut Vec<Site<'a>>,
) {
    match node {
        DockSpecNode::Split { first, second, .. } => {
            for (index, child) in [first, second].into_iter().enumerate() {
                let mut path = path.clone();
                path.push(index);
                let mut steps = steps.clone();
                steps.push(Step {
                    split: node,
                    first: index == 0,
                });
                collect(child, path, holder, steps, sites);
            }
        }
        DockSpecNode::Pane(pane) => {
            sites.push(Site {
                pane,
                path: path.clone(),
                holder,
                steps,
            });
            for (index, entry) in pane.entries.iter().enumerate() {
                if let DockSpecEntry::Group { key, root, .. } = entry {
                    let mut path = path.clone();
                    path.push(index);
                    collect(root, path, Holder::Group(key), Vec::new(), sites);
                }
            }
        }
    }
}

fn gather(node: &DockSpecNode, keys: &mut Keys) {
    match node {
        DockSpecNode::Split {
            key, first, second, ..
        } => {
            keys.splits.insert(key.clone());
            gather(first, keys);
            gather(second, keys);
        }
        DockSpecNode::Pane(pane) => {
            keys.panes.insert(pane.key.clone());
            for entry in &pane.entries {
                if let DockSpecEntry::Group { key, root, .. } = entry {
                    keys.groups.insert(key.clone());
                    gather(root, keys);
                }
            }
        }
    }
}

fn distance(first: &[usize], second: &[usize]) -> usize {
    let shared = first
        .iter()
        .zip(second)
        .take_while(|(first, second)| first == second)
        .count();
    first.len() + second.len() - 2 * shared
}

pub(super) fn visit_leaves(node: &mut Node, visit: &mut impl FnMut(&mut Leaf)) {
    match node {
        Node::Leaf(leaf) => visit(leaf),
        Node::Split(split) => {
            visit_leaves(&mut split.first, visit);
            visit_leaves(&mut split.second, visit);
        }
    }
}

pub(super) fn visit_splits(node: &mut Node, visit: &mut impl FnMut(&mut Split)) {
    if let Node::Split(split) = node {
        visit(split);
        visit_splits(&mut split.first, visit);
        visit_splits(&mut split.second, visit);
    }
}

fn find_leaf(node: &Node, key: &str) -> Option<LeafId> {
    match node {
        Node::Leaf(leaf) => (leaf.key == key).then_some(leaf.id),
        Node::Split(split) => {
            find_leaf(&split.first, key).or_else(|| find_leaf(&split.second, key))
        }
    }
}

fn has_split(node: &Node, key: &str) -> bool {
    match node {
        Node::Leaf(_) => false,
        Node::Split(split) => {
            split.key == key || has_split(&split.first, key) || has_split(&split.second, key)
        }
    }
}

impl DockState {
    pub fn is_seeded(&self) -> bool {
        self.seeded
    }

    pub fn mark_seeded(&mut self) {
        self.seeded = true;
    }

    /// Says it is a layout kept from before, as each host does on being asked to restore one. A tab
    /// declared that it lacks is then one it was kept without, not one just opened, so it doesn't
    /// come to the front as that does. One that is anew (`seeded` by what is declared) lacks none,
    /// and one marked in a joined dock's group (`graft`) stays marked there alone.
    pub fn mark_restored(&mut self) {
        if self.seeded && self.restored == Restored::None {
            self.restored = Restored::Whole;
        }
    }

    pub fn reconcile(&mut self, spec: &DockSpec) {
        let restored = std::mem::take(&mut self.restored);
        self.see_through.clone_from(&spec.see_through);
        self.side_panes.clone_from(&spec.side_panes);
        self.declared_in = spec.pinned_tabs();
        self.reconcile_bars(spec);
        if !self.seeded {
            self.seed(spec);
            return;
        }
        let known = self.known_pages();
        let declared: HashSet<TabId> = spec.tabs().into_iter().collect();
        for tab in self.all_tabs() {
            if !declared.contains(&tab) {
                self.close(tab);
            }
        }
        let mut before = self.stacked_tab();
        let sites = spec.sites();
        self.forget_keys(&spec.keys());
        self.sync(spec, &sites);
        self.restore_kept(&sites);
        match restored {
            Restored::None => {
                if let Some(part) = &spec.putting_back {
                    self.put_back(part, &sites, &declared);
                }
                self.place_in_tabs(spec, &declared);
                // Those that go in the tab of a document declared together with them, after it.
                let waiting = spec.opens_in.iter().filter(|(tab, opens)| {
                    let of = opens.document();
                    declared.contains(&of) && !self.contains(of) && !self.contains(**tab)
                });
                let waiting: HashSet<TabId> = waiting.map(|(tab, _)| *tab).collect();
                self.place_missing(&sites, &waiting);
                if !waiting.is_empty() {
                    self.count_opened(spec, &known, before);
                    before = self.stacked_tab();
                    self.place_in_tabs(spec, &declared);
                    self.place_missing(&sites, &HashSet::default());
                }
            }
            restored => {
                // A page behind the one it lies over would be one gone back from.
                for (tab, opens) in &spec.opens_in {
                    if let DockOpensIn::Over(page) = opens
                        && declared.contains(tab)
                        && !self.contains(*tab)
                    {
                        self.lay_over(*page, *tab);
                    }
                }
                self.place_behind(&sites, spec.focus, &restored);
            }
        }
        self.settle_areas(&sites);
        self.normalize();
        self.settle_focus();
        self.forget_gone_pages();
        self.count_opened(spec, &known, before);
    }

    /// A tab just declared that came to the front was opened from the document it opens in, else
    /// from the tab shown before. So was one that opens over a page, which need not have asked.
    fn count_opened(&mut self, spec: &DockSpec, known: &HashSet<TabId>, before: Option<TabId>) {
        if let (Some(tab), Some(before)) = (self.stacked_tab(), before) {
            let mut page = self.page_beside(tab, before);
            // Of a tab put back, the document the one shown was opened from.
            while let Some(opener) = self.openers.get(&page)
                && !known.contains(&opener.from)
            {
                page = opener.from;
            }
            let from = spec.opens_in.get(&page).and_then(|opens| match opens {
                DockOpensIn::After(from) | DockOpensIn::Beside(from) => Some(self.shown_of(*from)),
                DockOpensIn::Over(_) => None,
            });
            let from = from.filter(|from| self.contains(*from)).unwrap_or(before);
            if !known.contains(&page) {
                self.opened(self.shown_of(page), from, super::DockGoingBack::Closes);
            }
        }
    }

    fn reconcile_bars(&mut self, spec: &DockSpec) {
        let seeded = self.seeded;
        self.bars.retain(|held| {
            seeded
                && spec
                    .bars
                    .iter()
                    .any(|declared| declared.bar == held.bar && declared.owner == held.owner)
        });
        for (index, declared) in spec.bars.iter().enumerate() {
            if self.bars.iter().any(|held| held.bar == declared.bar) {
                continue;
            }
            let after = spec.bars[..index]
                .iter()
                .rev()
                .find_map(|earlier| self.bars.iter().position(|held| held.bar == earlier.bar));
            self.bars.insert(
                after.map_or(0, |at| at + 1),
                Bar {
                    bar: declared.bar,
                    owner: declared.owner,
                    placement: declared.placement,
                    hidden: declared.hidden,
                    home: declared.home.clone(),
                    display: declared.display.clone(),
                },
            );
        }
    }

    fn seed(&mut self, spec: &DockSpec) {
        let main = self.main();
        self.invalidate();
        self.groups.clear();
        self.unlocked.clear();
        self.together.clone_from(&spec.together);
        self.recent.clear();
        self.openers.clear();
        self.surfaces.retain(|surface| surface.id == main);
        let root = match &spec.main {
            Some(node) => self.build_spec(node, &|_| true),
            None => None,
        };
        let root = root.unwrap_or_else(|| Node::Leaf(self.new_leaf(Vec::new())));
        if let Some(surface) = self.surface_mut(main) {
            surface.root = root;
        }
        for window in &spec.windows {
            let Some(root) = window
                .root
                .as_ref()
                .and_then(|root| self.build_spec(root, &|_| true))
            else {
                continue;
            };
            let id = self.add_window(window.opens.rect(), window.key.clone(), root);
            if let Some(surface) = self.surface_mut(id) {
                surface.placed.clone_from(&window.placed);
            }
            if window.hidden {
                self.hide_window(id);
            }
        }
        self.settle_areas(&spec.sites());
        self.seeded = true;
        self.focus = None;
        match spec.focus.filter(|tab| self.contains(*tab)) {
            Some(tab) => self.show(tab),
            None => {
                let leaves = self.leaves(main);
                let leaf = leaves
                    .iter()
                    .copied()
                    .find(|leaf| !self.entries(*leaf).is_empty())
                    .or_else(|| leaves.first().copied());
                self.focus = leaf;
                self.remember_focus();
            }
        }
    }

    fn add_window(&mut self, rect: Rect, key: String, root: Node) -> SurfaceId {
        let key = self.named(&key);
        let id = SurfaceId(self.mint());
        self.invalidate();
        self.surfaces.push(Surface {
            id,
            root,
            window: Some(super::framed(rect)),
            placed: None,
            key,
        });
        id
    }

    fn build_spec(&mut self, node: &DockSpecNode, wanted: &dyn Fn(TabId) -> bool) -> Option<Node> {
        match node {
            DockSpecNode::Split {
                key,
                direction,
                size,
                first,
                second,
            } => {
                let first = self.build_spec(first, wanted);
                let second = self.build_spec(second, wanted);
                match (first, second) {
                    (Some(first), Some(second)) => Some(Node::Split(Split {
                        id: SplitId(self.mint()),
                        direction: *direction,
                        size: size.clamped(),
                        first: Box::new(first),
                        second: Box::new(second),
                        key: self.named(key),
                        adjusted: false,
                    })),
                    (Some(only), None) | (None, Some(only)) => Some(only),
                    (None, None) => None,
                }
            }
            DockSpecNode::Pane(pane) => {
                let mut entries = Vec::new();
                for entry in &pane.entries {
                    match entry {
                        DockSpecEntry::Tab(tab) if wanted(*tab) => entries.push(Entry::Tab(*tab)),
                        DockSpecEntry::Tab(_) => {}
                        DockSpecEntry::Group { key, kind, root } => {
                            if let Some(group) = self.build_group(key, *kind, root, wanted) {
                                entries.push(Entry::Group(group));
                            }
                        }
                    }
                }
                if entries.is_empty() && !pane.keep {
                    return None;
                }
                Some(Node::Leaf(self.spec_leaf(pane, entries)))
            }
        }
    }

    fn spec_leaf(&mut self, pane: &DockSpecPane, entries: Vec<Entry>) -> Leaf {
        let mut leaf = self.new_leaf(entries);
        leaf.active = pane
            .entries
            .get(pane.active)
            .and_then(|entry| {
                let entry = match entry {
                    DockSpecEntry::Tab(tab) => Entry::Tab(*tab),
                    DockSpecEntry::Group { key, .. } => Entry::Group(self.group_by_key(key)?),
                };
                leaf.entries.iter().position(|held| *held == entry)
            })
            .unwrap_or(0);
        leaf.vertical = pane.vertical;
        leaf.icons_only = pane.icons_only;
        leaf.sidebar = pane.sidebar.max(MIN_SIDEBAR_WIDTH);
        leaf.key = self.named(&pane.key);
        leaf.keep = pane.keep;
        leaf.area = pane.locked().then(|| pane.key.clone());
        leaf.bare = pane.bare;
        leaf.hide_empty_bar = pane.hide_empty_bar;
        leaf.first_page_of = pane.first_page_of;
        leaf
    }

    pub(super) fn build_group(
        &mut self,
        key: &str,
        kind: DockGroupKind,
        root: &DockSpecNode,
        wanted: &dyn Fn(TabId) -> bool,
    ) -> Option<GroupId> {
        let root = self.build_spec(root, wanted)?;
        let group = GroupId(self.mint());
        let named = self.named(key);
        self.invalidate();
        self.groups.push(Group {
            id: group,
            root,
            kind,
            key: named,
        });
        if kind == DockGroupKind::Pinned {
            for tab in self.group_tabs(group) {
                self.declared_in.insert(tab, key.to_owned());
            }
        }
        Some(group)
    }

    pub(super) fn roots_mut(&mut self) -> impl Iterator<Item = &mut Node> {
        self.invalidate();
        self.surfaces
            .iter_mut()
            .map(|surface| &mut surface.root)
            .chain(self.groups.iter_mut().map(|group| &mut group.root))
    }

    pub(super) fn leaf_by_key(&self, key: &str) -> Option<LeafId> {
        self.roots().find_map(|root| find_leaf(root, key))
    }

    fn split_exists(&self, key: &str) -> bool {
        self.roots().any(|root| has_split(root, key))
    }

    pub(super) fn group_by_key(&self, key: &str) -> Option<GroupId> {
        self.groups
            .iter()
            .find(|group| group.key == key)
            .map(|group| group.id)
    }

    pub fn surface_by_key(&self, key: &str) -> Option<SurfaceId> {
        self.surfaces
            .iter()
            .find(|surface| surface.key == key)
            .map(|surface| surface.id)
    }

    /// What is no longer declared is the user's from now on.
    fn forget_keys(&mut self, keys: &Keys) {
        let mut loosened = Vec::new();
        let mut next = self.next;
        let named = self.untidied;
        let mut loosen = |key: &mut String, declared: &HashSet<String>| {
            let undeclared = !is_made(key) && !declared.contains(key);
            if undeclared && !named {
                *key = made_key(&mut next);
            }
            undeclared
        };
        for root in self.roots_mut() {
            visit_leaves(root, &mut |leaf| {
                if loosen(&mut leaf.key, &keys.panes) {
                    if leaf.keep && leaf.entries.is_empty() {
                        loosened.push(leaf.id);
                    }
                    leaf.keep = false;
                }
            });
            visit_splits(root, &mut |split| {
                loosen(&mut split.key, &keys.splits);
            });
        }
        for surface in &mut self.surfaces {
            loosen(&mut surface.key, &keys.windows);
        }
        for group in &mut self.groups {
            loosen(&mut group.key, &keys.groups);
        }
        self.next = next;
        self.prune_loose(loosened);
    }

    fn prune_loose(&mut self, leaves: Vec<LeafId>) {
        let main = self.main();
        for leaf in leaves {
            if self.leaves(main) == [leaf] || self.is_kept(leaf) {
                continue;
            }
            if self.entries(leaf).is_empty() {
                self.prune(leaf);
            }
        }
    }

    fn sync(&mut self, spec: &DockSpec, sites: &[Site<'_>]) {
        let mut loosened = Vec::new();
        for site in sites {
            let Some(leaf) = self.leaf_by_key(&site.pane.key) else {
                continue;
            };
            let keep = site.pane.keep;
            let bare = site.pane.bare;
            let hide_empty_bar = site.pane.hide_empty_bar;
            let first_page_of = site.pane.first_page_of;
            if let Some(held) = self.leaf_mut(leaf) {
                if held.keep && !keep && held.entries.is_empty() {
                    loosened.push(leaf);
                }
                held.keep = keep;
                held.bare = bare;
                held.hide_empty_bar = hide_empty_bar;
                held.first_page_of = first_page_of;
            }
        }
        self.prune_loose(loosened);
        let mut sizes = Vec::new();
        if let Some(main) = &spec.main {
            split_sizes(main, &mut sizes);
        }
        for window in &spec.windows {
            if let Some(root) = &window.root {
                split_sizes(root, &mut sizes);
            }
        }
        for (key, direction, size) in sizes {
            let size = size.clamped();
            for root in self.roots_mut() {
                visit_splits(root, &mut |split| {
                    if split.key == key && !split.adjusted && split.direction == direction {
                        split.size = size;
                    }
                });
            }
        }
    }

    fn restore_kept(&mut self, sites: &[Site<'_>]) {
        for site in sites {
            if !site.pane.keep || self.leaf_by_key(&site.pane.key).is_some() {
                continue;
            }
            let focus = self.focus;
            self.recreate(site);
            self.focus = focus;
            self.settle_focus();
        }
    }

    fn recreate(&mut self, site: &Site<'_>) -> Option<LeafId> {
        let leaf = self.spec_leaf(site.pane, Vec::new());
        for (depth, step) in site.steps.iter().enumerate().rev() {
            let DockSpecNode::Split {
                key,
                direction,
                size,
                first,
                second,
            } = step.split
            else {
                continue;
            };
            let sibling = match step.first {
                true => second,
                false => first,
            };
            let Some(anchor) = self.first_present(sibling) else {
                continue;
            };
            let side = side_of(*direction, step.first);
            let share = match step.first {
                true => *size,
                false => size.mirrored(),
            };
            let named = depth + 1 == site.steps.len()
                && matches!(**sibling, DockSpecNode::Pane(_))
                && !self.split_exists(key);
            let key = named.then(|| key.clone());
            return self.split_off(anchor, side, share, leaf, key);
        }
        let tree = match site.holder {
            Holder::Main => Tree::Surface(self.main()),
            Holder::Window(window) => match self.surface_by_key(&window.key) {
                Some(surface) => Tree::Surface(surface),
                None => {
                    let id = leaf.id;
                    let surface =
                        self.add_window(window.opens.rect(), window.key.clone(), Node::Leaf(leaf));
                    if window.hidden {
                        self.hide_window(surface);
                    }
                    return Some(id);
                }
            },
            Holder::Group(key) => Tree::Group(self.group_by_key(key)?),
        };
        self.attach(tree, site, leaf)
    }

    fn attach(&mut self, tree: Tree, site: &Site<'_>, leaf: Leaf) -> Option<LeafId> {
        let id = leaf.id;
        let vacant = match self.root(tree)? {
            Node::Leaf(held) => held.entries.is_empty() && !held.keep && !held.is_declared(),
            Node::Split(_) => false,
        };
        if vacant {
            let root = self.root_mut(tree)?;
            *root = Node::Leaf(leaf);
            return Some(id);
        }
        let (side, share) = match site.steps.first().map(|step| (step.split, step.first)) {
            Some((
                DockSpecNode::Split {
                    direction, size, ..
                },
                first,
            )) => (
                side_of(*direction, first),
                match first {
                    true => *size,
                    false => size.mirrored(),
                },
            ),
            _ => (Side::Right, SplitSize::default()),
        };
        let split = SplitId(self.mint());
        let key = self.made();
        let share = share.clamped();
        let size = match side.leads() {
            true => share,
            false => share.mirrored(),
        };
        let root = self.root_mut(tree)?;
        let existing =
            std::mem::replace(root, Node::Leaf(Leaf::new(id, String::new(), Vec::new())));
        let added = Node::Leaf(leaf);
        let (first, second) = match side.leads() {
            true => (added, existing),
            false => (existing, added),
        };
        *root = Node::Split(Split {
            id: split,
            direction: side.direction(),
            size,
            first: Box::new(first),
            second: Box::new(second),
            key,
            adjusted: false,
        });
        Some(id)
    }

    fn first_present(&self, node: &DockSpecNode) -> Option<LeafId> {
        match node {
            DockSpecNode::Split { first, second, .. } => self
                .first_present(first)
                .or_else(|| self.first_present(second)),
            DockSpecNode::Pane(pane) => self.leaf_by_key(&pane.key),
        }
    }

    /// Places the tabs missing without showing those that belong in what was `restored`: each pane
    /// there goes on showing what it did, and one that showed nothing what is declared for it.
    fn place_behind(&mut self, sites: &[Site<'_>], focus: Option<TabId>, restored: &Restored) {
        let mut shown: BTreeMap<LeafId, Entry> = BTreeMap::new();
        for root in self.roots_mut() {
            visit_leaves(root, &mut |leaf| {
                if let Some(entry) = leaf.entries.get(leaf.active) {
                    shown.insert(leaf.id, *entry);
                }
            });
        }
        let focused = self.focused_tab();
        let recent = self.recent.clone();
        self.place_missing(sites, &HashSet::default());
        let declared: BTreeMap<LeafId, Entry> = sites
            .iter()
            .filter_map(|site| {
                let leaf = self.leaf_by_key(&site.pane.key)?;
                let entry = match site.pane.entries.get(site.pane.active)? {
                    DockSpecEntry::Tab(tab) => Entry::Tab(*tab),
                    DockSpecEntry::Group { key, .. } => Entry::Group(self.group_by_key(key)?),
                };
                Some((leaf, entry))
            })
            .collect();
        let mut kept: HashSet<LeafId> = HashSet::default();
        for root in self.roots() {
            let mut leaves = Vec::new();
            root.walk(&mut leaves);
            kept.extend(
                leaves
                    .into_iter()
                    .map(|leaf| leaf.id)
                    .filter(|leaf| match restored {
                        Restored::None => false,
                        Restored::Whole => true,
                        Restored::Groups(groups) => {
                            let mut groups = groups.iter();
                            groups.any(|group| self.within(*leaf, Tree::Group(*group)))
                        }
                    }),
            );
        }
        for root in self.roots_mut() {
            visit_leaves(root, &mut |leaf| {
                if !kept.contains(&leaf.id) {
                    return;
                }
                let entry = shown.get(&leaf.id).or_else(|| declared.get(&leaf.id));
                leaf.active = entry
                    .and_then(|entry| leaf.entries.iter().position(|held| held == entry))
                    .unwrap_or(0);
            });
        }
        if self.focus.is_some_and(|focus| !kept.contains(&focus)) {
            // A tab opened beside what was restored.
            return;
        }
        self.recent = recent;
        let front = focused.or(focus).and_then(|tab| self.find(tab));
        self.focus = front.map(|found| found.leaf).or_else(|| {
            let leaves = self.leaves(self.main());
            let mut held = leaves.into_iter();
            held.find(|leaf| !self.entries(*leaf).is_empty())
        });
        self.settle_focus();
        self.remember_focus();
    }

    fn place_missing(&mut self, sites: &[Site<'_>], waiting: &HashSet<TabId>) {
        for (index, site) in sites.iter().enumerate() {
            for (position, entry) in site.pane.entries.iter().enumerate() {
                match entry {
                    DockSpecEntry::Tab(tab) => {
                        if self.contains(*tab) || waiting.contains(tab) {
                            continue;
                        }
                        self.settle_entry(sites, index, position, Entry::Tab(*tab));
                    }
                    DockSpecEntry::Group { key, kind, root } => {
                        if self.group_by_key(key).is_some() {
                            continue;
                        }
                        let missing: HashSet<TabId> = {
                            let mut tabs = Vec::new();
                            spec_tabs(root, &mut tabs);
                            tabs.into_iter()
                                .filter(|tab| !self.contains(*tab))
                                .collect()
                        };
                        if missing.is_empty() {
                            continue;
                        }
                        let Some(group) =
                            self.build_group(key, *kind, root, &|tab| missing.contains(&tab))
                        else {
                            continue;
                        };
                        self.settle_entry(sites, index, position, Entry::Group(group));
                    }
                }
            }
        }
    }

    fn settle_areas(&mut self, sites: &[Site<'_>]) {
        let locked: Vec<&Site<'_>> = sites.iter().filter(|site| site.pane.locked()).collect();
        let areas: HashSet<&str> = locked.iter().map(|site| site.pane.key.as_str()).collect();
        for root in self.roots_mut() {
            visit_leaves(root, &mut |leaf| {
                if leaf
                    .area
                    .as_deref()
                    .is_some_and(|area| !areas.contains(area))
                {
                    leaf.area = None;
                }
            });
        }
        for site in &locked {
            if let Some(leaf) = self.leaf_by_key(&site.pane.key)
                && let Some(leaf) = self.leaf_mut(leaf)
            {
                leaf.area = Some(site.pane.key.clone());
            }
        }
        self.unlocked.retain(|lock| match lock {
            DockLock::Area(area) => areas.contains(area.as_str()),
            DockLock::Group(_) => true,
        });
    }

    pub(super) fn settle_entry(
        &mut self,
        sites: &[Site<'_>],
        index: usize,
        position: usize,
        entry: Entry,
    ) {
        let site = &sites[index];
        if let Some(leaf) = self.leaf_by_key(&site.pane.key) {
            let at = self.neighbour_index(leaf, site.pane, position);
            self.insert_entry(leaf, at, entry);
            return;
        }
        if let Holder::Window(window) = site.holder
            && self.surface_by_key(&window.key).is_none()
        {
            let leaf = self.spec_leaf(site.pane, vec![entry]);
            let id = leaf.id;
            let surface =
                self.add_window(window.opens.rect(), window.key.clone(), Node::Leaf(leaf));
            match window.hidden {
                true => self.hide_window(surface),
                false => self.focus(id),
            }
            return;
        }
        if (site.pane.locked() || matches!(site.holder, Holder::Group(_)))
            && let Some(leaf) = self.recreate(site)
        {
            self.insert_entry(leaf, 0, entry);
            return;
        }
        if let Some((leaf, at)) = self.nearest(sites, index, position, entry) {
            self.insert_entry(leaf, at + 1, entry);
            return;
        }
        let leaf = self.spec_leaf(site.pane, vec![entry]);
        let id = leaf.id;
        let rect = Rect::from_min_size(FLOAT_ORIGIN, FLOATING_SIZE);
        let key = self.made();
        self.add_window(rect, key, Node::Leaf(leaf));
        self.focus(id);
    }

    /// Puts each declared tab still missing in the tab of the document it opens in, in the order of
    /// their ids: of several declared at once, each opened from the last, one whose id comes before
    /// its opener's waits for `reconcile`'s next pass, after which it is a tab of its own.
    fn place_in_tabs(&mut self, spec: &DockSpec, declared: &HashSet<TabId>) {
        for (tab, opens) in &spec.opens_in {
            if declared.contains(tab) && !self.contains(*tab) {
                self.place_in_tab_of(*tab, *opens);
            }
        }
    }

    /// Puts `tab` in the tab of the document `opens` names, unless that is gone.
    fn place_in_tab_of(&mut self, tab: TabId, opens: DockOpensIn<TabId>) {
        let from = self.under_pages(self.entry_of(opens.document()));
        let Some((leaf, at)) = self.locate(from) else {
            return;
        };
        let nested = self.document_group_of(leaf).is_some();
        match opens {
            DockOpensIn::After(_) if nested => self.insert_entry(leaf, at + 1, Entry::Tab(tab)),
            DockOpensIn::After(_) => {
                self.join(from, vec![Entry::Tab(tab)], Some(Entry::Tab(tab)));
            }
            DockOpensIn::Over(page) => self.lay_over(page, tab),
            DockOpensIn::Beside(_) => {
                let pane = match nested {
                    true => Some(leaf),
                    false => self.hold(from, DockGroupKind::Documents),
                };
                let added = self.new_leaf(vec![Entry::Tab(tab)]);
                let id = added.id;
                let share = SplitSize::First(SIDE_PANEL_WIDTH);
                if let Some(pane) = pane
                    && self
                        .split_off(pane, Side::Right, share, added, None)
                        .is_some()
                {
                    self.focus(id);
                }
            }
        }
    }

    fn neighbour_index(&self, leaf: LeafId, pane: &DockSpecPane, position: usize) -> usize {
        let held = self.entries(leaf);
        let index_of = |entry: &DockSpecEntry| {
            let entry = match entry {
                DockSpecEntry::Tab(tab) => Entry::Tab(*tab),
                DockSpecEntry::Group { key, .. } => Entry::Group(self.group_by_key(key)?),
            };
            held.iter().position(|candidate| *candidate == entry)
        };
        if let Some(before) = pane.entries[..position].iter().rev().find_map(index_of) {
            return before + 1;
        }
        if let Some(after) = pane.entries[position + 1..].iter().find_map(index_of) {
            return after;
        }
        held.len()
    }

    fn nearest(
        &self,
        sites: &[Site<'_>],
        index: usize,
        position: usize,
        entry: Entry,
    ) -> Option<(LeafId, usize)> {
        let origin = &sites[index].path;
        let mut seen = 0;
        let mut here = 0;
        let mut candidates: Vec<(usize, usize, bool, TabId)> = Vec::new();
        for (other, site) in sites.iter().enumerate() {
            let apart = distance(origin, &site.path);
            for (at, candidate) in site.pane.entries.iter().enumerate() {
                if other == index && at == position {
                    here = seen;
                }
                if let DockSpecEntry::Tab(tab) = candidate {
                    candidates.push((apart, seen, false, *tab));
                    seen += 1;
                }
            }
        }
        for candidate in &mut candidates {
            candidate.2 = candidate.1 >= here;
            candidate.1 = candidate.1.abs_diff(here);
        }
        candidates.sort_by_key(|(apart, gap, after, _)| (*apart, *gap, *after));
        let own = self.entry_tabs(entry);
        candidates.into_iter().find_map(|(_, _, _, tab)| {
            if own.contains(&tab) {
                return None;
            }
            let (leaf, at) = self.locate(self.under_pages(Entry::Tab(tab)))?;
            if self.pinned_group_of(leaf).is_some() {
                return None;
            }
            match self.document_group_of(leaf) {
                Some(group) => self.holder(group),
                None => Some((leaf, at)),
            }
        })
    }
}

fn holds_tab(node: &DockSpecNode, tab: TabId) -> bool {
    let mut tabs = Vec::new();
    spec_tabs(node, &mut tabs);
    tabs.contains(&tab)
}

fn hosted_root(node: &DockSpecNode, host: TabId) -> Option<&DockSpecNode> {
    match node {
        DockSpecNode::Split { first, second, .. } => {
            hosted_root(first, host).or_else(|| hosted_root(second, host))
        }
        DockSpecNode::Pane(pane) => pane.entries.iter().find_map(|entry| match entry {
            DockSpecEntry::Tab(_) => None,
            DockSpecEntry::Group { key, root, .. } => match super::joined_host(key) == Some(host) {
                true => Some(&**root),
                false => hosted_root(root, host),
            },
        }),
    }
}

fn first_shown(node: &DockSpecNode) -> Option<TabId> {
    match node {
        DockSpecNode::Split { first, .. } => first_shown(first),
        DockSpecNode::Pane(pane) => match pane.entries.get(pane.active).or(pane.entries.first())? {
            DockSpecEntry::Tab(tab) => Some(*tab),
            DockSpecEntry::Group { root, .. } => first_shown(root),
        },
    }
}

fn spec_tabs(node: &DockSpecNode, out: &mut Vec<TabId>) {
    match node {
        DockSpecNode::Split { first, second, .. } => {
            spec_tabs(first, out);
            spec_tabs(second, out);
        }
        DockSpecNode::Pane(pane) => {
            for entry in &pane.entries {
                match entry {
                    DockSpecEntry::Tab(tab) => out.push(*tab),
                    DockSpecEntry::Group { root, .. } => spec_tabs(root, out),
                }
            }
        }
    }
}

pub(super) fn split_sizes(node: &DockSpecNode, out: &mut Vec<(String, Direction, SplitSize)>) {
    match node {
        DockSpecNode::Split {
            key,
            direction,
            size,
            first,
            second,
        } => {
            out.push((key.clone(), *direction, *size));
            split_sizes(first, out);
            split_sizes(second, out);
        }
        DockSpecNode::Pane(pane) => {
            for entry in &pane.entries {
                if let DockSpecEntry::Group { root, .. } = entry {
                    split_sizes(root, out);
                }
            }
        }
    }
}

fn side_of(direction: Direction, first: bool) -> Side {
    match (direction, first) {
        (Direction::Horizontal, true) => Side::Left,
        (Direction::Horizontal, false) => Side::Right,
        (Direction::Vertical, true) => Side::Above,
        (Direction::Vertical, false) => Side::Below,
    }
}
