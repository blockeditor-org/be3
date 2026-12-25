use be_lib_stable_hash::HashMap;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use be_lib_geometry::Direction;
pub use be_lib_geometry::Side;
use be_lib_geometry::{Pos2, Rect, Vec2};

mod bars;
mod compact;
mod following;
mod hidden;
mod history;
mod joined;
mod snapshot;
mod spec;
mod switch;

use bars::Bar;
pub use bars::{DockAlign, DockBand, DockBarPane, DockBarPlacement, DockEdge};
pub use compact::{COMPACT_SHARE, COMPACT_SIDE, DockCompact, compact_length};
pub use history::DockVisit;
pub use joined::{
    DockMapping, DockOutside, DockOutsidePlace, joined_host, joined_key, joined_prefix,
};
pub use spec::{
    DockSpec, DockSpecBar, DockSpecEntry, DockSpecHome, DockSpecNode, DockSpecPane, DockSpecPlace,
    DockSpecWindow, DockWindowOpening,
};
pub use switch::DockSwitch;

/// Picked by the host from the dock's own size. `Stacked` draws only the focused tab, with no bars
/// or windows, but keeps the whole state (locks included, though ignored) so widening tiles it
/// again. `Compact` is a compact tree with a stage pane (`DockState::stage_of`): the stage keeps its
/// pane and every other pane's tabs gather into one.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum DockMode {
    #[default]
    Tiled,
    Compact,
    Stacked,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct TabId(u64);

impl TabId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn value(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct LeafId(u64);

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SplitId(u64);

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SurfaceId(u64);

impl LeafId {
    pub fn raw(self) -> u64 {
        self.0
    }
}

impl SplitId {
    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct GroupId(u64);

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Entry {
    Tab(TabId),
    Group(GroupId),
}

impl Entry {
    pub fn tab(self) -> Option<TabId> {
        match self {
            Entry::Tab(tab) => Some(tab),
            Entry::Group(_) => None,
        }
    }

    pub fn group(self) -> Option<GroupId> {
        match self {
            Entry::Tab(_) => None,
            Entry::Group(group) => Some(group),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Tree {
    Surface(SurfaceId),
    Group(GroupId),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DockDrop {
    Tab { leaf: LeafId, index: usize },
    Group { leaf: LeafId, index: usize },
    Split { leaf: LeafId, side: Side },
    Window { pos: Pos2 },
}

impl DockDrop {
    pub fn leaf(self) -> Option<LeafId> {
        match self {
            DockDrop::Tab { leaf, .. }
            | DockDrop::Group { leaf, .. }
            | DockDrop::Split { leaf, .. } => Some(leaf),
            DockDrop::Window { .. } => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TabPosition {
    pub surface: SurfaceId,
    pub leaf: LeafId,
    pub index: usize,
}

pub const MIN_FRACTION: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SplitSize {
    Fraction(f32),
    First(f32),
    Second(f32),
}

fn shown_fraction(fraction: f32, available: f32) -> f32 {
    if available < MIN_PANE_LENGTH * 2.0 {
        return fraction;
    }
    let least = MIN_PANE_LENGTH / available;
    fraction.clamp(least, 1.0 - least)
}

impl Default for SplitSize {
    fn default() -> Self {
        SplitSize::Fraction(0.5)
    }
}

impl SplitSize {
    pub fn clamped(self) -> Self {
        match self {
            SplitSize::Fraction(fraction) => {
                SplitSize::Fraction(fraction.clamp(MIN_FRACTION, 1.0 - MIN_FRACTION))
            }
            SplitSize::First(points) => SplitSize::First(points.max(0.0)),
            SplitSize::Second(points) => SplitSize::Second(points.max(0.0)),
        }
    }

    pub fn mirrored(self) -> Self {
        match self {
            SplitSize::Fraction(fraction) => SplitSize::Fraction(1.0 - fraction),
            SplitSize::First(points) => SplitSize::Second(points),
            SplitSize::Second(points) => SplitSize::First(points),
        }
    }

    pub fn first_length(self, available: f32) -> f32 {
        let available = available.max(0.0);
        let wanted = match self {
            SplitSize::Fraction(fraction) => {
                return (available * shown_fraction(fraction, available)).round();
            }
            SplitSize::First(points) => points,
            SplitSize::Second(points) => available - points,
        };
        let least = MIN_PANE_LENGTH.min(available / 2.0);
        wanted.clamp(least, available - least).round()
    }

    pub fn shown(self, available: f32) -> Self {
        let first = self.first_length(available);
        match self {
            SplitSize::Fraction(fraction) => {
                SplitSize::Fraction(shown_fraction(fraction, available))
            }
            SplitSize::First(_) => SplitSize::First(first),
            SplitSize::Second(_) => SplitSize::Second(available.max(0.0) - first),
        }
    }

    pub fn moved(self, available: f32, moved: f32) -> Self {
        match self {
            SplitSize::Fraction(fraction) => match available > 0.0 {
                true => SplitSize::Fraction(fraction + moved / available),
                false => self,
            },
            SplitSize::First(points) => SplitSize::First(points + moved),
            SplitSize::Second(points) => SplitSize::Second(points - moved),
        }
        .clamped()
    }
}
/// Each side of a split keeps at least this where there is room, so a layout made on a wide screen
/// stays usable on a phone.
pub const MIN_PANE_LENGTH: f32 = 120.0;
/// A floating window is framed at least this wide whatever its tab asks for, so a tiny program's
/// window is wide enough for its bar.
pub const MIN_WINDOW_SIZE: Vec2 = Vec2::new(200.0, 140.0);
pub(crate) fn framed(rect: Rect) -> Rect {
    let width = rect.width().max(MIN_WINDOW_SIZE.x);
    Rect::from_min_size(rect.min, Vec2::new(width, rect.height()))
}

pub const FLOATING_SIZE: Vec2 = Vec2::new(420.0, 300.0);
pub const SIDEBAR_WIDTH: f32 = 180.0;
/// The width a split with a stage gives its other side, an editor's side panel.
pub const SIDE_PANEL_WIDTH: f32 = 260.0;
pub const MIN_SIDEBAR_WIDTH: f32 = 80.0;

#[derive(Clone, Debug, PartialEq)]
struct Leaf {
    id: LeafId,
    entries: Vec<Entry>,
    active: usize,
    vertical: bool,
    icons_only: bool,
    sidebar: f32,
    key: Option<String>,
    keep: bool,
    area: Option<String>,
    bare: bool,
    hide_empty_bar: bool,
}

impl Leaf {
    fn new(id: LeafId, entries: Vec<Entry>) -> Self {
        Self {
            id,
            entries,
            active: 0,
            vertical: false,
            icons_only: false,
            sidebar: SIDEBAR_WIDTH,
            key: None,
            keep: false,
            area: None,
            bare: false,
            hide_empty_bar: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Split {
    id: SplitId,
    direction: Direction,
    size: SplitSize,
    first: Box<Node>,
    second: Box<Node>,
    key: Option<String>,
    adjusted: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Leaf(Leaf),
    Split(Split),
}

impl Node {
    fn walk<'a>(&'a self, out: &mut Vec<&'a Leaf>) {
        match self {
            Node::Leaf(leaf) => out.push(leaf),
            Node::Split(split) => {
                split.first.walk(out);
                split.second.walk(out);
            }
        }
    }

    fn at(&self, path: &[bool]) -> Option<&Leaf> {
        match (self, path.split_first()) {
            (Node::Leaf(leaf), None) => Some(leaf),
            (Node::Split(split), Some((second, rest))) => match second {
                false => split.first.at(rest),
                true => split.second.at(rest),
            },
            _ => None,
        }
    }

    fn at_mut(&mut self, path: &[bool]) -> Option<&mut Leaf> {
        match (self, path.split_first()) {
            (Node::Leaf(leaf), None) => Some(leaf),
            (Node::Split(split), Some((second, rest))) => match second {
                false => split.first.at_mut(rest),
                true => split.second.at_mut(rest),
            },
            _ => None,
        }
    }

    fn first_leaf(&self) -> &Leaf {
        match self {
            Node::Leaf(leaf) => leaf,
            Node::Split(split) => split.first.first_leaf(),
        }
    }

    fn split(&self, id: SplitId) -> Option<&Split> {
        let Node::Split(split) = self else {
            return None;
        };
        if split.id == id {
            return Some(split);
        }
        split.first.split(id).or_else(|| split.second.split(id))
    }

    fn split_mut(&mut self, id: SplitId) -> Option<&mut Split> {
        let Node::Split(split) = self else {
            return None;
        };
        if split.id == id {
            return Some(split);
        }
        match split.first.split_mut(id) {
            Some(found) => Some(found),
            None => split.second.split_mut(id),
        }
    }

    fn replace_leaf<F: FnOnce(Node) -> Node>(&mut self, target: LeafId, build: F) -> bool {
        let Some(slot) = self.slot_of(target) else {
            return false;
        };
        let placeholder = Node::Leaf(Leaf::new(target, Vec::new()));
        let existing = std::mem::replace(slot, placeholder);
        *slot = build(existing);
        true
    }

    fn slot_of(&mut self, target: LeafId) -> Option<&mut Node> {
        match self {
            Node::Leaf(leaf) if leaf.id == target => Some(self),
            Node::Leaf(_) => None,
            Node::Split(split) => match split.first.slot_of(target) {
                Some(slot) => Some(slot),
                None => split.second.slot_of(target),
            },
        }
    }

    fn without_leaf(self, id: LeafId) -> Option<Node> {
        match self {
            Node::Leaf(leaf) => (leaf.id != id).then_some(Node::Leaf(leaf)),
            Node::Split(split) => {
                let Split { first, second, .. } = split;
                match (first.without_leaf(id), second.without_leaf(id)) {
                    (Some(first), Some(second)) => Some(Node::Split(Split {
                        first: Box::new(first),
                        second: Box::new(second),
                        ..split
                    })),
                    (Some(node), None) | (None, Some(node)) => Some(node),
                    (None, None) => None,
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Surface {
    id: SurfaceId,
    root: Node,
    window: Option<Rect>,
    /// Where the host last put this window (`DockSpecWindow::placed`).
    placed: Option<String>,
    key: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct Group {
    id: GroupId,
    root: Node,
    pinned: bool,
    key: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DockTree {
    Tabs {
        entries: Vec<DockTreeEntry>,
        active: usize,
        vertical: bool,
        icons_only: bool,
        sidebar: f32,
        bare: bool,
    },
    Split {
        direction: Direction,
        size: SplitSize,
        first: Box<DockTree>,
        second: Box<DockTree>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum DockTreeEntry {
    Tab(TabId),
    Group(DockTree),
}

impl Default for DockTree {
    fn default() -> Self {
        DockTree::Tabs {
            entries: Vec::new(),
            active: 0,
            vertical: false,
            icons_only: false,
            sidebar: SIDEBAR_WIDTH,
            bare: false,
        }
    }
}

impl DockTree {
    pub fn tabs(&self) -> Vec<TabId> {
        let mut tabs = Vec::new();
        self.collect_tabs(&mut tabs);
        tabs
    }

    fn collect_tabs(&self, out: &mut Vec<TabId>) {
        match self {
            DockTree::Tabs { entries, .. } => {
                for entry in entries {
                    match entry {
                        DockTreeEntry::Tab(tab) => out.push(*tab),
                        DockTreeEntry::Group(group) => group.collect_tabs(out),
                    }
                }
            }
            DockTree::Split { first, second, .. } => {
                first.collect_tabs(out);
                second.collect_tabs(out);
            }
        }
    }

    pub fn without(&self, dropped: &[TabId]) -> DockTree {
        match self {
            DockTree::Tabs {
                entries,
                active,
                vertical,
                icons_only,
                sidebar,
                bare,
            } => {
                let shown = entries.get(*active);
                let kept: Vec<DockTreeEntry> = entries
                    .iter()
                    .filter_map(|entry| match entry {
                        DockTreeEntry::Tab(tab) => {
                            (!dropped.contains(tab)).then_some(DockTreeEntry::Tab(*tab))
                        }
                        DockTreeEntry::Group(group) => {
                            let group = group.without(dropped);
                            (!group.tabs().is_empty()).then_some(DockTreeEntry::Group(group))
                        }
                    })
                    .collect();
                let active = shown
                    .and_then(|shown| kept.iter().position(|entry| entry == shown))
                    .unwrap_or_else(|| (*active).min(kept.len().saturating_sub(1)));
                DockTree::Tabs {
                    entries: kept,
                    active,
                    vertical: *vertical,
                    icons_only: *icons_only,
                    sidebar: *sidebar,
                    bare: *bare,
                }
            }
            DockTree::Split {
                direction,
                size,
                first,
                second,
            } => {
                let emptied = |before: &DockTree, after: &DockTree| {
                    !before.tabs().is_empty() && after.tabs().is_empty()
                };
                let kept_first = first.without(dropped);
                let kept_second = second.without(dropped);
                let first_gone = emptied(first, &kept_first);
                let second_gone = emptied(second, &kept_second);
                match (first_gone, second_gone) {
                    (false, false) => DockTree::Split {
                        direction: *direction,
                        size: *size,
                        first: Box::new(kept_first),
                        second: Box::new(kept_second),
                    },
                    (true, false) => kept_second,
                    (false, true) | (true, true) => kept_first,
                }
            }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DockHome {
    Group(GroupId),
    Area(String),
}

#[derive(Clone, Debug, PartialEq)]
struct Home {
    tab: TabId,
    place: DockHome,
    within: Option<GroupId>,
}

#[derive(Debug, Default, PartialEq)]
struct Index {
    leaves: HashMap<LeafId, (Tree, Vec<bool>)>,
    entries: HashMap<Entry, (LeafId, usize)>,
}

impl Index {
    fn build(state: &DockState) -> Self {
        let mut index = Self::default();
        let mut path = Vec::new();
        for surface in &state.surfaces {
            index.add(Tree::Surface(surface.id), &surface.root, &mut path);
        }
        for group in &state.groups {
            index.add(Tree::Group(group.id), &group.root, &mut path);
        }
        index
    }

    fn add(&mut self, tree: Tree, node: &Node, path: &mut Vec<bool>) {
        match node {
            Node::Leaf(leaf) => {
                self.leaves.entry(leaf.id).or_insert((tree, path.clone()));
                for (position, entry) in leaf.entries.iter().enumerate() {
                    self.entries.entry(*entry).or_insert((leaf.id, position));
                }
            }
            Node::Split(split) => {
                path.push(false);
                self.add(tree, &split.first, path);
                path.pop();
                path.push(true);
                self.add(tree, &split.second, path);
                path.pop();
            }
        }
    }
}

#[derive(Default)]
struct Lookup(RefCell<Option<Rc<Index>>>);

impl Clone for Lookup {
    fn clone(&self) -> Self {
        Self(RefCell::new(self.0.borrow().clone()))
    }
}

impl PartialEq for Lookup {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl fmt::Debug for Lookup {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Lookup")
    }
}

/// Everything about a dock's layout as plain data, with no reactivity: surfaces (the main one, then
/// floating windows bottom to top, the focused one topmost), their trees, groups, homes and locks,
/// history, bars and compact sizes. The tree tidies itself after every change: a group left with
/// one tab becomes that tab, and a tab bar holding only a group takes the group's contents.
#[derive(Clone, Debug, PartialEq)]
pub struct DockState {
    surfaces: Vec<Surface>,
    groups: Vec<Group>,
    homes: Vec<Home>,
    unlocked: Vec<DockHome>,
    unlocked_keys: Vec<String>,
    focus: Option<LeafId>,
    recent: Vec<TabId>,
    history: Vec<DockVisit>,
    next: u64,
    seeded: bool,
    bars: Vec<Bar>,
    outside: Vec<DockOutside>,
    fullscreen: Option<TabId>,
    switch: Option<DockSwitch>,
    lookup: Lookup,
    shows: u64,
    root: Option<TabId>,
    see_through: Vec<TabId>,
    compact: Vec<DockCompact>,
    hidden: Vec<SurfaceId>,
    auto_hidden: Vec<DockBand>,
}

impl Default for DockState {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl DockState {
    pub fn new(tabs: impl IntoIterator<Item = TabId>) -> Self {
        let mut state = Self {
            surfaces: Vec::new(),
            groups: Vec::new(),
            homes: Vec::new(),
            unlocked: Vec::new(),
            unlocked_keys: Vec::new(),
            focus: None,
            recent: Vec::new(),
            history: Vec::new(),
            next: 0,
            seeded: false,
            bars: Vec::new(),
            outside: Vec::new(),
            fullscreen: None,
            switch: None,
            lookup: Lookup::default(),
            shows: 0,
            root: None,
            see_through: Vec::new(),
            compact: Vec::new(),
            hidden: Vec::new(),
            auto_hidden: Vec::new(),
        };
        let leaf = state.new_leaf(tabs.into_iter().map(Entry::Tab).collect());
        let focus = leaf.id;
        let id = SurfaceId(state.mint());
        state.surfaces.push(Surface {
            id,
            root: Node::Leaf(leaf),
            window: None,
            placed: None,
            key: None,
        });
        state.focus = Some(focus);
        state.remember_focus();
        state
    }

    fn index(&self) -> Rc<Index> {
        let cached = self.lookup.0.borrow().clone();
        let index = match cached {
            Some(index) => index,
            None => {
                let index = Rc::new(Index::build(self));
                *self.lookup.0.borrow_mut() = Some(Rc::clone(&index));
                index
            }
        };
        #[cfg(test)]
        assert_eq!(
            *index,
            Index::build(self),
            "the dock lookup went stale after a change"
        );
        index
    }

    fn invalidate(&mut self) {
        *self.lookup.0.get_mut() = None;
    }

    fn mint(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn new_leaf(&mut self, entries: Vec<Entry>) -> Leaf {
        Leaf::new(LeafId(self.mint()), entries)
    }

    fn surface(&self, id: SurfaceId) -> Option<&Surface> {
        self.surfaces.iter().find(|surface| surface.id == id)
    }

    fn surface_mut(&mut self, id: SurfaceId) -> Option<&mut Surface> {
        self.invalidate();
        self.surfaces.iter_mut().find(|surface| surface.id == id)
    }

    fn group(&self, id: GroupId) -> Option<&Group> {
        self.groups.iter().find(|group| group.id == id)
    }

    fn root(&self, tree: Tree) -> Option<&Node> {
        match tree {
            Tree::Surface(surface) => self.surface(surface).map(|surface| &surface.root),
            Tree::Group(group) => self.group(group).map(|group| &group.root),
        }
    }

    fn root_mut(&mut self, tree: Tree) -> Option<&mut Node> {
        self.invalidate();
        match tree {
            Tree::Surface(surface) => self.surface_mut(surface).map(|surface| &mut surface.root),
            Tree::Group(group) => self
                .groups
                .iter_mut()
                .find(|candidate| candidate.id == group)
                .map(|group| &mut group.root),
        }
    }

    fn roots(&self) -> impl Iterator<Item = &Node> {
        self.surfaces
            .iter()
            .map(|surface| &surface.root)
            .chain(self.groups.iter().map(|group| &group.root))
    }

    fn leaf(&self, id: LeafId) -> Option<&Leaf> {
        let index = self.index();
        let (tree, path) = index.leaves.get(&id)?;
        self.root(*tree)?.at(path)
    }

    fn leaf_mut(&mut self, id: LeafId) -> Option<&mut Leaf> {
        let (tree, path) = self.index().leaves.get(&id)?.clone();
        self.root_mut(tree)?.at_mut(&path)
    }

    pub fn main(&self) -> SurfaceId {
        self.surfaces[0].id
    }

    pub fn surfaces(&self) -> Vec<SurfaceId> {
        self.surfaces.iter().map(|surface| surface.id).collect()
    }

    pub fn windows(&self) -> Vec<SurfaceId> {
        self.surfaces
            .iter()
            .filter(|surface| surface.window.is_some())
            .map(|surface| surface.id)
            .collect()
    }

    pub fn window_rect(&self, surface: SurfaceId) -> Option<Rect> {
        self.surface(surface).and_then(|surface| surface.window)
    }

    /// Where the host last put this window, to open it there again (`DockSpecWindow::placed`).
    pub fn window_placed(&self, surface: SurfaceId) -> Option<&str> {
        self.surface(surface)?.placed.as_deref()
    }

    pub fn set_window_placed(&mut self, surface: SurfaceId, placed: String) {
        if let Some(surface) = self.surface_mut(surface)
            && surface.window.is_some()
        {
            surface.placed = Some(placed);
        }
    }

    pub fn set_window_rect(&mut self, surface: SurfaceId, rect: Rect) {
        if let Some(surface) = self.surface_mut(surface)
            && surface.window.is_some()
        {
            surface.window = Some(framed(rect));
        }
    }

    pub fn open_window(&mut self, rect: Rect, tabs: Vec<TabId>) -> SurfaceId {
        self.open_window_with(rect, tabs.into_iter().map(Entry::Tab).collect())
    }

    fn open_window_with(&mut self, rect: Rect, entries: Vec<Entry>) -> SurfaceId {
        let leaf = self.new_leaf(entries);
        let focus = leaf.id;
        let id = SurfaceId(self.mint());
        self.invalidate();
        self.surfaces.push(Surface {
            id,
            root: Node::Leaf(leaf),
            window: Some(framed(rect)),
            placed: None,
            key: None,
        });
        self.focus = Some(focus);
        id
    }

    pub fn close_window(&mut self, surface: SurfaceId) {
        if self
            .surface(surface)
            .is_none_or(|surface| surface.window.is_none())
        {
            return;
        }
        let nested = self.nested_groups(Tree::Surface(surface));
        self.invalidate();
        self.groups.retain(|group| !nested.contains(&group.id));
        self.surfaces.retain(|candidate| candidate.id != surface);
        self.hidden.retain(|hidden| *hidden != surface);
        self.settle_focus();
    }

    pub fn tree_of(&self, leaf: LeafId) -> Option<Tree> {
        self.index().leaves.get(&leaf).map(|(tree, _)| *tree)
    }

    pub fn holder(&self, group: GroupId) -> Option<(LeafId, usize)> {
        self.locate(Entry::Group(group))
    }

    pub fn surface_of(&self, leaf: LeafId) -> Option<SurfaceId> {
        let mut leaf = leaf;
        loop {
            match self.tree_of(leaf)? {
                Tree::Surface(surface) => return Some(surface),
                Tree::Group(group) => leaf = self.holder(group)?.0,
            }
        }
    }

    pub fn is_nested(&self, leaf: LeafId) -> bool {
        matches!(self.tree_of(leaf), Some(Tree::Group(_)))
    }

    pub fn leaves(&self, surface: SurfaceId) -> Vec<LeafId> {
        self.tree_leaves(Tree::Surface(surface))
    }

    pub fn tree_leaves(&self, tree: Tree) -> Vec<LeafId> {
        let Some(root) = self.root(tree) else {
            return Vec::new();
        };
        let mut leaves = Vec::new();
        root.walk(&mut leaves);
        leaves.into_iter().map(|leaf| leaf.id).collect()
    }

    pub fn entries(&self, leaf: LeafId) -> Vec<Entry> {
        self.leaf(leaf)
            .map(|leaf| leaf.entries.clone())
            .unwrap_or_default()
    }

    pub fn active_index(&self, leaf: LeafId) -> usize {
        self.leaf(leaf).map_or(0, |leaf| leaf.active)
    }

    pub fn active_entry(&self, leaf: LeafId) -> Option<Entry> {
        let leaf = self.leaf(leaf)?;
        leaf.entries.get(leaf.active).copied()
    }

    pub fn active_tab(&self, leaf: LeafId) -> Option<TabId> {
        self.active_entry(leaf).and_then(Entry::tab)
    }

    /// The tabs whose menus `leaf`'s bar shows, one after another: its active tab, or the tab of the
    /// bare pane a joined group there is, with the tab that hosts each group on the way after it.
    pub fn menu_tabs(&self, leaf: LeafId) -> Vec<TabId> {
        let mut tabs = Vec::new();
        let mut entry = self.active_entry(leaf);
        for _ in 0..16 {
            entry = match entry {
                Some(Entry::Group(group)) => {
                    let key = self.group(group).and_then(|group| group.key.as_deref());
                    tabs.extend(key.and_then(joined_host));
                    match self.tree_leaves(Tree::Group(group))[..] {
                        [inner] if self.is_bare(inner) => self.active_entry(inner),
                        _ => None,
                    }
                }
                Some(Entry::Tab(tab)) => {
                    tabs.push(tab);
                    None
                }
                None => break,
            };
        }
        tabs.reverse();
        tabs
    }

    pub fn set_active_index(&mut self, leaf: LeafId, index: usize) {
        if let Some(leaf) = self.leaf_mut(leaf)
            && index < leaf.entries.len()
        {
            leaf.active = index;
        }
        self.remember_focus();
    }

    pub fn is_vertical(&self, leaf: LeafId) -> bool {
        self.leaf(leaf).is_some_and(|leaf| leaf.vertical)
    }

    pub fn set_vertical(&mut self, leaf: LeafId, vertical: bool) {
        if let Some(leaf) = self.leaf_mut(leaf) {
            leaf.vertical = vertical;
        }
    }

    pub fn is_icons_only(&self, leaf: LeafId) -> bool {
        self.leaf(leaf).is_some_and(|leaf| leaf.icons_only)
    }

    pub fn set_icons_only(&mut self, leaf: LeafId, icons_only: bool) {
        if let Some(leaf) = self.leaf_mut(leaf) {
            leaf.icons_only = icons_only;
        }
    }

    pub fn drag_sidebar(&mut self, leaf: LeafId, width: f32, moved: f32) {
        let Some(leaf) = self.leaf_mut(leaf) else {
            return;
        };
        match leaf.icons_only {
            true if moved > 0.0 => {
                leaf.icons_only = false;
                leaf.sidebar = width.max(MIN_SIDEBAR_WIDTH);
            }
            true => {}
            false if moved < 0.0 && width < MIN_SIDEBAR_WIDTH => leaf.icons_only = true,
            false => leaf.sidebar = width.max(MIN_SIDEBAR_WIDTH),
        }
    }

    pub fn is_bare(&self, leaf: LeafId) -> bool {
        self.leaf(leaf).is_some_and(|leaf| leaf.bare)
    }

    /// Whether the leaf draws no bar while it holds no tab (`DockSpecPane::hide_empty_bar`).
    pub fn hides_empty_bar(&self, leaf: LeafId) -> bool {
        self.leaf(leaf).is_some_and(|leaf| leaf.hide_empty_bar)
    }

    pub fn is_one_bare_pane(&self) -> bool {
        self.surfaces.len() == 1
            && matches!(self.leaves(self.main()).as_slice(), [leaf] if self.is_bare(*leaf))
    }

    pub fn is_kept(&self, leaf: LeafId) -> bool {
        self.leaf(leaf).is_some_and(|leaf| leaf.keep)
    }

    pub fn pane_key(&self, leaf: LeafId) -> Option<&str> {
        self.leaf(leaf).and_then(|leaf| leaf.key.as_deref())
    }

    pub fn group_key(&self, group: GroupId) -> Option<&str> {
        self.group(group).and_then(|group| group.key.as_deref())
    }

    pub fn sidebar_width(&self, leaf: LeafId) -> f32 {
        self.leaf(leaf).map_or(SIDEBAR_WIDTH, |leaf| leaf.sidebar)
    }

    pub fn set_sidebar_width(&mut self, leaf: LeafId, width: f32) {
        if let Some(leaf) = self.leaf_mut(leaf) {
            leaf.sidebar = width.max(MIN_SIDEBAR_WIDTH);
        }
    }

    pub fn locate(&self, entry: Entry) -> Option<(LeafId, usize)> {
        self.index().entries.get(&entry).copied()
    }

    pub fn find(&self, tab: TabId) -> Option<TabPosition> {
        let (leaf, index) = self.locate(Entry::Tab(tab))?;
        Some(TabPosition {
            surface: self.surface_of(leaf)?,
            leaf,
            index,
        })
    }

    /// The tab that covers its display, bars and all.
    pub fn fullscreen(&self) -> Option<TabId> {
        self.fullscreen.filter(|tab| self.contains(*tab))
    }

    pub fn set_fullscreen(&mut self, tab: Option<TabId>) {
        let fullscreen = tab.filter(|tab| self.contains(*tab));
        if let Some(tab) = fullscreen {
            self.show(tab);
        }
        self.fullscreen = fullscreen;
    }

    pub fn contains(&self, tab: TabId) -> bool {
        self.find(tab).is_some()
    }

    pub fn is_shown(&self, tab: TabId, mode: crate::DockMode) -> bool {
        if self.fullscreen() == Some(tab) {
            return true;
        }
        match mode {
            DockMode::Stacked => {
                let Some(shown) = self.stacked_tab() else {
                    return false;
                };
                return match self.compact_tree_of(shown) {
                    Some(tree) => self.compact_shows(tab, Some(tree)),
                    None => shown == tab,
                };
            }
            DockMode::Compact => return self.compact_shows(tab, None),
            DockMode::Tiled => {}
        }
        let Some(position) = self.find(tab) else {
            return false;
        };
        if self.is_hidden(position.surface) {
            return false;
        }
        let mut leaf = position.leaf;
        if self.active_tab(leaf) != Some(tab) {
            return false;
        }
        while let Some(Tree::Group(group)) = self.tree_of(leaf) {
            let Some((holder, index)) = self.holder(group) else {
                return false;
            };
            if self.active_index(holder) != index {
                return false;
            }
            leaf = holder;
        }
        true
    }

    pub fn all_tabs(&self) -> Vec<TabId> {
        self.surfaces
            .iter()
            .flat_map(|surface| self.tree_tabs(Tree::Surface(surface.id)))
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.all_tabs().is_empty()
    }

    pub fn surface_tabs(&self, surface: SurfaceId) -> Vec<TabId> {
        self.tree_tabs(Tree::Surface(surface))
    }

    pub fn group_tabs(&self, group: GroupId) -> Vec<TabId> {
        self.tree_tabs(Tree::Group(group))
    }

    pub fn standing_tabs(&self, entry: Entry) -> Vec<TabId> {
        match entry {
            Entry::Group(group) => match self.stands_for(group) {
                Some(host) => vec![host],
                None => self.group_tabs(group),
            },
            Entry::Tab(tab) => vec![tab],
        }
    }

    pub fn entry_tabs(&self, entry: Entry) -> Vec<TabId> {
        match entry {
            Entry::Tab(tab) => vec![tab],
            Entry::Group(group) => self.group_tabs(group),
        }
    }

    fn tree_tabs(&self, tree: Tree) -> Vec<TabId> {
        let Some(root) = self.root(tree) else {
            return Vec::new();
        };
        let mut leaves = Vec::new();
        root.walk(&mut leaves);
        leaves
            .into_iter()
            .flat_map(|leaf| leaf.entries.iter().copied())
            .flat_map(|entry| self.entry_tabs(entry))
            .collect()
    }

    fn nested_groups(&self, tree: Tree) -> Vec<GroupId> {
        let Some(root) = self.root(tree) else {
            return Vec::new();
        };
        let mut leaves = Vec::new();
        root.walk(&mut leaves);
        let mut groups = Vec::new();
        for group in leaves
            .into_iter()
            .flat_map(|leaf| leaf.entries.iter().filter_map(|entry| entry.group()))
        {
            groups.push(group);
            groups.extend(self.nested_groups(Tree::Group(group)));
        }
        groups
    }

    pub fn contains_leaf(&self, entry: Entry, leaf: LeafId) -> bool {
        let Entry::Group(group) = entry else {
            return false;
        };
        let mut leaf = leaf;
        loop {
            match self.tree_of(leaf) {
                Some(Tree::Group(inside)) if inside == group => return true,
                Some(Tree::Group(inside)) => match self.holder(inside) {
                    Some((holder, _)) => leaf = holder,
                    None => return false,
                },
                _ => return false,
            }
        }
    }

    pub fn focused_leaf(&self) -> Option<LeafId> {
        self.focus
    }

    pub fn focused_tab(&self) -> Option<TabId> {
        self.focus.and_then(|leaf| self.active_tab(leaf))
    }

    /// Tabs from the one shown last: the switcher's order, and saved with the layout.
    pub fn recent_tabs(&self) -> Vec<TabId> {
        let all = self.all_tabs();
        let mut recent: Vec<TabId> = self
            .recent
            .iter()
            .copied()
            .filter(|tab| all.contains(tab))
            .collect();
        recent.extend(all.into_iter().filter(|tab| !self.recent.contains(tab)));
        recent
    }

    /// The focused tab, or the one shown last when the focused pane is empty.
    pub fn stacked_tab(&self) -> Option<TabId> {
        self.focused_tab()
            .or_else(|| self.recent_tabs().first().copied())
    }

    fn lift_focused(&mut self) {
        let Some(surface) = self.focus.and_then(|leaf| self.surface_of(leaf)) else {
            return;
        };
        let Some(at) = self
            .surfaces
            .iter()
            .position(|held| held.id == surface && held.window.is_some())
        else {
            return;
        };
        if at + 1 == self.surfaces.len() {
            return;
        }
        let lifted = self.surfaces.remove(at);
        self.surfaces.push(lifted);
    }

    fn remember_focus(&mut self) {
        self.lift_focused();
        let Some(tab) = self.focused_tab() else {
            return;
        };
        if self.recent.first() == Some(&tab) {
            return;
        }
        self.record_visit(tab);
        self.recent.retain(|other| *other != tab);
        self.recent.insert(0, tab);
    }

    pub fn focus(&mut self, leaf: LeafId) {
        if self.leaf(leaf).is_none() {
            return;
        }
        if let Some(surface) = self.surface_of(leaf) {
            self.unhide(surface);
        }
        self.focus = Some(leaf);
        self.reveal(leaf);
        self.remember_focus();
    }

    fn reveal(&mut self, leaf: LeafId) {
        let mut leaf = leaf;
        while let Some(Tree::Group(group)) = self.tree_of(leaf) {
            let Some((holder, index)) = self.holder(group) else {
                return;
            };
            self.set_active_index(holder, index);
            leaf = holder;
        }
    }

    /// Looks through groups, selecting the group in every bar above the tab, shows a hidden window and
    /// unfolds a gathered pane, so a host can bring back a tab something covered.
    pub fn show(&mut self, tab: TabId) {
        let Some(position) = self.find(tab) else {
            return;
        };
        self.set_active_index(position.leaf, position.index);
        self.focus(position.leaf);
        self.shows += 1;
        self.reveal_gathered(tab);
    }

    pub fn in_window(&self, tab: TabId) -> bool {
        self.find(tab)
            .is_some_and(|found| self.window_rect(found.surface).is_some())
    }

    pub fn shows(&self) -> u64 {
        self.shows
    }

    pub fn push(&mut self, leaf: LeafId, tab: TabId) {
        self.push_entry(leaf, Entry::Tab(tab));
    }

    fn push_entry(&mut self, leaf: LeafId, entry: Entry) {
        let index = self.entries(leaf).len();
        self.insert_entry(leaf, index, entry);
    }

    pub fn insert(&mut self, leaf: LeafId, index: usize, tab: TabId) {
        self.insert_entry(leaf, index, Entry::Tab(tab));
    }

    fn insert_entry(&mut self, leaf: LeafId, index: usize, entry: Entry) {
        let Some(target) = self.leaf_mut(leaf) else {
            return;
        };
        let index = index.min(target.entries.len());
        target.entries.insert(index, entry);
        target.active = index;
        self.focus(leaf);
    }

    pub fn push_to_focused(&mut self, tab: TabId) {
        let leaf = self
            .focus
            .or_else(|| self.leaves(self.main()).first().copied());
        if let Some(leaf) = leaf {
            self.push(leaf, tab);
        }
    }

    pub fn split(
        &mut self,
        leaf: LeafId,
        side: Side,
        share: f32,
        tabs: Vec<TabId>,
    ) -> Option<LeafId> {
        self.split_with(
            leaf,
            side,
            share,
            tabs.into_iter().map(Entry::Tab).collect(),
        )
    }

    fn split_with(
        &mut self,
        leaf: LeafId,
        side: Side,
        share: f32,
        entries: Vec<Entry>,
    ) -> Option<LeafId> {
        let area = self
            .leaf(leaf)
            .and_then(|leaf| leaf.area.clone())
            .filter(|area| {
                let home = Some(DockHome::Area(area.clone()));
                entries.iter().any(|entry| {
                    self.entry_tabs(*entry)
                        .into_iter()
                        .any(|tab| self.home(tab) == home)
                })
            });
        let mut added = self.new_leaf(entries);
        added.area = area;
        let id = self.split_off(leaf, side, SplitSize::Fraction(share), added, None)?;
        self.focus(id);
        Some(id)
    }

    fn split_off(
        &mut self,
        leaf: LeafId,
        side: Side,
        share: SplitSize,
        added: Leaf,
        key: Option<String>,
    ) -> Option<LeafId> {
        let tree = self.tree_of(leaf)?;
        let id = added.id;
        let split = SplitId(self.mint());
        let share = share.clamped();
        let size = match side.leads() {
            true => share,
            false => share.mirrored(),
        };
        let direction = side.direction();
        let leads = side.leads();
        let root = self.root_mut(tree)?;
        root.replace_leaf(leaf, move |existing| {
            let added = Node::Leaf(added);
            let (first, second) = match leads {
                true => (added, existing),
                false => (existing, added),
            };
            Node::Split(Split {
                id: split,
                direction,
                size,
                first: Box::new(first),
                second: Box::new(second),
                key,
                adjusted: false,
            })
        });
        Some(id)
    }

    pub fn remove(&mut self, tab: TabId) -> bool {
        self.homes.retain(|home| home.tab != tab);
        if !self.take(Entry::Tab(tab)) {
            return false;
        }
        self.recent.retain(|other| *other != tab);
        self.forget_visits(tab);
        if self.fullscreen == Some(tab) {
            self.fullscreen = None;
        }
        self.normalize();
        self.settle_focus();
        true
    }

    pub fn close(&mut self, tab: TabId) -> bool {
        let shown = self.stacked_tab() == Some(tab);
        let opener = self.back_index().map(|index| self.history[index].from);
        if !self.remove(tab) {
            return false;
        }
        if !shown {
            return true;
        }
        let next = opener
            .filter(|opener| self.contains(*opener))
            .or_else(|| self.recent_tabs().first().copied());
        if let Some(next) = next {
            self.return_to(next);
        }
        true
    }

    pub fn drop_tab(&mut self, tab: TabId, target: DockDrop) {
        self.drop_entry(Entry::Tab(tab), target);
    }

    pub fn drop_entry(&mut self, entry: Entry, target: DockDrop) {
        let Some((source, from)) = self.locate(entry) else {
            return;
        };
        if target
            .leaf()
            .is_some_and(|leaf| self.contains_leaf(entry, leaf))
        {
            return;
        }
        if !self.admits(entry, target) {
            return;
        }
        let alone = self.entries(source).len() == 1;
        match target {
            DockDrop::Tab { leaf, index } if leaf == source => {
                let Some(target) = self.leaf_mut(leaf) else {
                    return;
                };
                let index = index.min(target.entries.len());
                let index = index - usize::from(index > from);
                target.entries.remove(from);
                target.entries.insert(index, entry);
                target.active = index;
                self.focus(leaf);
            }
            DockDrop::Tab { leaf, index } => {
                self.take(entry);
                self.place(leaf, entry, |state, leaf| {
                    state.insert_entry(leaf, index, entry);
                });
            }
            DockDrop::Group { leaf, index } => {
                let Some(onto) = self.entries(leaf).get(index).copied() else {
                    return;
                };
                if onto == entry {
                    return;
                }
                self.take(entry);
                self.join(onto, vec![entry], Some(entry));
            }
            DockDrop::Split { leaf, side } => {
                if leaf == source && alone {
                    return;
                }
                self.take(entry);
                self.place(leaf, entry, |state, leaf| {
                    state.split_with(leaf, side, 0.5, vec![entry]);
                });
            }
            DockDrop::Window { pos } => {
                let window = self
                    .surface_of(source)
                    .filter(|_| !self.is_nested(source))
                    .and_then(|surface| Some((surface, self.window_rect(surface)?)));
                if let Some((surface, rect)) = window
                    && alone
                {
                    self.set_window_rect(surface, Rect::from_min_size(pos, rect.size()));
                    return;
                }
                self.take(entry);
                self.open_window_with(Rect::from_min_size(pos, FLOATING_SIZE), vec![entry]);
            }
        }
        self.normalize();
        self.settle_focus();
    }

    pub fn drop_leaf(&mut self, leaf: LeafId, target: DockDrop) {
        if !self.admits_leaf(leaf, target) {
            return;
        }
        let Some(moved) = self.leaf(leaf).cloned() else {
            return;
        };
        let relocates = matches!(target, DockDrop::Split { .. } | DockDrop::Window { .. });
        if let [only] = moved.entries.as_slice()
            && !(moved.keep && relocates)
        {
            let only = *only;
            self.drop_entry(only, target);
            if let Some((landed, _)) = self.locate(only)
                && landed != leaf
                && self.entries(landed).len() == 1
            {
                let gone = self.leaf(leaf).is_none();
                self.dress(landed, &moved, gone);
            }
            return;
        }
        if let Some(onto) = target.leaf()
            && (onto == leaf
                || moved
                    .entries
                    .iter()
                    .any(|entry| self.contains_leaf(*entry, onto)))
        {
            return;
        }
        let shown = moved.entries.get(moved.active).copied();
        let entries = moved.entries.clone();
        let landed = match target {
            DockDrop::Tab { leaf: onto, index } => {
                self.vacate(leaf, moved.keep);
                self.insert_entries(onto, index, entries, shown)
            }
            DockDrop::Group { leaf: onto, index } => {
                let Some(target) = self.entries(onto).get(index).copied() else {
                    return;
                };
                self.vacate(leaf, moved.keep);
                self.join(target, entries, shown)
            }
            DockDrop::Split { leaf: onto, side } => {
                self.prune(leaf);
                let landed = match self.leaf(onto).is_some() {
                    true => self.split_with(onto, side, 0.5, entries),
                    false => self.insert_entries(onto, usize::MAX, entries, shown),
                };
                if let Some(landed) = landed {
                    self.dress(landed, &moved, true);
                }
                landed
            }
            DockDrop::Window { pos } => {
                let window = self
                    .surface_of(leaf)
                    .filter(|_| !self.is_nested(leaf))
                    .filter(|surface| self.leaves(*surface).len() == 1)
                    .and_then(|surface| Some((surface, self.window_rect(surface)?)));
                if let Some((surface, rect)) = window {
                    self.set_window_rect(surface, Rect::from_min_size(pos, rect.size()));
                    return;
                }
                self.prune(leaf);
                let surface =
                    self.open_window_with(Rect::from_min_size(pos, FLOATING_SIZE), entries);
                let landed = self.leaves(surface).first().copied();
                if let Some(landed) = landed {
                    self.dress(landed, &moved, true);
                }
                landed
            }
        };
        if let (Some(landed), Some(shown)) = (landed, shown)
            && let Some(index) = self
                .entries(landed)
                .iter()
                .position(|entry| *entry == shown)
        {
            self.set_active_index(landed, index);
            self.focus(landed);
        }
        self.normalize();
        self.settle_focus();
    }

    fn dress(&mut self, leaf: LeafId, like: &Leaf, identity: bool) {
        if let Some(leaf) = self.leaf_mut(leaf) {
            leaf.vertical = like.vertical;
            leaf.icons_only = like.icons_only;
            leaf.sidebar = like.sidebar;
            if identity {
                leaf.key.clone_from(&like.key);
                leaf.keep = like.keep;
                leaf.area.clone_from(&like.area);
                leaf.bare = like.bare;
                leaf.hide_empty_bar = like.hide_empty_bar;
            }
        }
    }

    fn vacate(&mut self, leaf: LeafId, keep: bool) {
        if !keep {
            self.prune(leaf);
            return;
        }
        if let Some(leaf) = self.leaf_mut(leaf) {
            leaf.entries.clear();
            leaf.active = 0;
        }
    }

    fn insert_entries(
        &mut self,
        leaf: LeafId,
        index: usize,
        entries: Vec<Entry>,
        shown: Option<Entry>,
    ) -> Option<LeafId> {
        let leaf = match self.leaf(leaf).is_some() {
            true => leaf,
            false => self.leaves(self.main()).first().copied()?,
        };
        let target = self.leaf_mut(leaf)?;
        let index = index.min(target.entries.len());
        target.entries.splice(index..index, entries);
        if let Some(shown) = shown
            && let Some(active) = target.entries.iter().position(|entry| *entry == shown)
        {
            target.active = active;
        }
        Some(leaf)
    }

    pub fn group_with_next(&mut self, leaf: LeafId, index: usize) {
        let Some(next) = self.entries(leaf).get(index + 1).copied() else {
            return;
        };
        self.drop_entry(next, DockDrop::Group { leaf, index });
    }

    pub fn split_with_next(&mut self, leaf: LeafId, index: usize) {
        let Some(next) = self.entries(leaf).get(index + 1).copied() else {
            return;
        };
        self.drop_entry(next, DockDrop::Group { leaf, index });
        let Some((inner, _)) = self.locate(next) else {
            return;
        };
        if !self.is_nested(inner) {
            return;
        }
        self.drop_entry(
            next,
            DockDrop::Split {
                leaf: inner,
                side: Side::Right,
            },
        );
    }

    pub fn ungroup(&mut self, group: GroupId) {
        if self.is_pinned(group) {
            return;
        }
        let Some((holder, index)) = self.holder(group) else {
            return;
        };
        let entries: Vec<Entry> = self
            .tree_leaves(Tree::Group(group))
            .into_iter()
            .flat_map(|leaf| self.entries(leaf))
            .collect();
        let shown = self
            .focus
            .filter(|focus| self.tree_of(*focus) == Some(Tree::Group(group)))
            .and_then(|focus| self.active_entry(focus))
            .or_else(|| entries.first().copied());
        self.invalidate();
        self.groups.retain(|candidate| candidate.id != group);
        let Some(leaf) = self.leaf_mut(holder) else {
            return;
        };
        leaf.entries.splice(index..=index, entries.iter().copied());
        leaf.active = shown
            .and_then(|shown| entries.iter().position(|entry| *entry == shown))
            .map_or(index, |offset| index + offset);
        self.focus(holder);
        self.normalize();
        self.settle_focus();
    }

    fn place(&mut self, leaf: LeafId, entry: Entry, put: impl FnOnce(&mut Self, LeafId)) {
        if self.leaf(leaf).is_some() {
            put(self, leaf);
            return;
        }
        let fallback = self.leaves(self.main()).first().copied();
        if let Some(fallback) = fallback {
            self.push_entry(fallback, entry);
        }
    }

    fn join(&mut self, onto: Entry, entries: Vec<Entry>, shown: Option<Entry>) -> Option<LeafId> {
        match onto {
            Entry::Group(group) => {
                let inner = self
                    .focus
                    .filter(|focus| self.tree_of(*focus) == Some(Tree::Group(group)))
                    .or_else(|| self.group(group).map(|group| group.root.first_leaf().id))?;
                let landed = self.insert_entries(inner, usize::MAX, entries, shown)?;
                self.focus(landed);
                Some(landed)
            }
            Entry::Tab(_) => {
                let (leaf, index) = self.locate(onto)?;
                let mut held = vec![onto];
                held.extend(entries);
                let mut inner = self.new_leaf(held);
                inner.active = shown
                    .and_then(|shown| inner.entries.iter().position(|entry| *entry == shown))
                    .unwrap_or(1);
                let inner_id = inner.id;
                let group = GroupId(self.mint());
                self.invalidate();
                self.groups.push(Group {
                    id: group,
                    root: Node::Leaf(inner),
                    pinned: false,
                    key: None,
                });
                if let Some(leaf) = self.leaf_mut(leaf) {
                    leaf.entries[index] = Entry::Group(group);
                }
                self.focus(inner_id);
                Some(inner_id)
            }
        }
    }

    fn take(&mut self, entry: Entry) -> bool {
        let Some((leaf_id, index)) = self.locate(entry) else {
            return false;
        };
        if let Entry::Tab(tab) = entry {
            let entries = self.entries(leaf_id);
            let staying = std::iter::once(self.active_index(leaf_id))
                .chain(0..entries.len())
                .filter(|at| *at != index)
                .filter_map(|at| entries.get(at))
                .find_map(|held| held.tab());
            if let Some(staying) = staying {
                self.repoint_bars(tab, staying);
            }
        }
        let Some(leaf) = self.leaf_mut(leaf_id) else {
            return false;
        };
        leaf.entries.remove(index);
        if leaf.active > index || leaf.active >= leaf.entries.len() {
            leaf.active = leaf.active.saturating_sub(1);
        }
        if leaf.entries.is_empty() && !leaf.keep {
            self.prune(leaf_id);
        }
        true
    }

    fn prune(&mut self, leaf: LeafId) {
        let Some(tree) = self.tree_of(leaf) else {
            return;
        };
        let replacement = LeafId(self.mint());
        let main = self.main();
        let Some(root) = self.root_mut(tree) else {
            return;
        };
        let placeholder = Node::Leaf(Leaf::new(replacement, Vec::new()));
        let taken = std::mem::replace(root, placeholder);
        match taken.without_leaf(leaf) {
            Some(rest) => *root = rest,
            None => match tree {
                Tree::Surface(surface) if surface == main => {}
                Tree::Surface(surface) => {
                    self.invalidate();
                    self.surfaces.retain(|candidate| candidate.id != surface);
                }
                Tree::Group(group) if self.is_pinned(group) => {}
                Tree::Group(group) => {
                    self.take(Entry::Group(group));
                    self.invalidate();
                    self.groups.retain(|candidate| candidate.id != group);
                }
            },
        }
    }

    fn normalize(&mut self) {
        while self.normalize_once() {}
    }

    fn normalize_once(&mut self) -> bool {
        let groups: Vec<GroupId> = self
            .groups
            .iter()
            .filter(|group| !group.pinned)
            .map(|group| group.id)
            .collect();
        for group in groups {
            let Some((holder, index)) = self.holder(group) else {
                self.invalidate();
                self.groups.retain(|candidate| candidate.id != group);
                return true;
            };
            let Some(root) = self.group(group).map(|group| group.root.clone()) else {
                continue;
            };
            if let Node::Leaf(inner) = &root
                && inner.entries.len() <= 1
            {
                self.invalidate();
                self.groups.retain(|candidate| candidate.id != group);
                let Some(leaf) = self.leaf_mut(holder) else {
                    return true;
                };
                match inner.entries.first() {
                    Some(only) => leaf.entries[index] = *only,
                    None => {
                        leaf.entries.remove(index);
                        leaf.active = leaf.active.min(leaf.entries.len().saturating_sub(1));
                        if leaf.entries.is_empty() && !leaf.keep {
                            self.prune(holder);
                        }
                    }
                }
                self.redirect_focus(inner.id, holder);
                return true;
            }
            if self.entries(holder).len() != 1 {
                continue;
            }
            match root {
                Node::Leaf(inner) => {
                    self.invalidate();
                    self.groups.retain(|candidate| candidate.id != group);
                    if let Some(leaf) = self.leaf_mut(holder) {
                        leaf.entries = inner.entries;
                        leaf.active = inner.active;
                    }
                    self.redirect_focus(inner.id, holder);
                    return true;
                }
                Node::Split(_) => {
                    let windowed = self
                        .tree_of(holder)
                        .and_then(|tree| match tree {
                            Tree::Surface(surface) => self.window_rect(surface),
                            Tree::Group(_) => None,
                        })
                        .is_some();
                    if windowed {
                        continue;
                    }
                    let Some(tree) = self.tree_of(holder) else {
                        continue;
                    };
                    let first = root.first_leaf().id;
                    let area = self.leaf(holder).and_then(|leaf| leaf.area.clone());
                    let mut root = root;
                    spec::visit_leaves(&mut root, &mut |leaf| {
                        if leaf.area.is_none() {
                            leaf.area.clone_from(&area);
                        }
                    });
                    self.invalidate();
                    self.groups.retain(|candidate| candidate.id != group);
                    if let Some(parent) = self.root_mut(tree) {
                        parent.replace_leaf(holder, move |_| root);
                    }
                    self.redirect_focus(holder, first);
                    return true;
                }
            }
        }
        false
    }

    fn redirect_focus(&mut self, from: LeafId, to: LeafId) {
        if self.focus == Some(from) {
            self.focus = Some(to);
        }
    }

    pub fn is_pinned(&self, group: GroupId) -> bool {
        self.group(group).is_some_and(|group| group.pinned)
    }

    /// The locked area or pinned group a tab was declared in. While that place is locked, the tab at
    /// home is held (`is_tab_locked`): it moves and splits inside but cannot leave or float. A tab away
    /// from home is free, so locking again holds only the tabs in the place.
    pub fn home(&self, tab: TabId) -> Option<DockHome> {
        self.homes
            .iter()
            .find(|home| home.tab == tab)
            .map(|home| home.place.clone())
    }

    pub fn is_locked(&self, place: &DockHome) -> bool {
        !self.unlocked.contains(place)
    }

    pub fn set_locked(&mut self, place: DockHome, locked: bool) {
        self.unlocked.retain(|held| *held != place);
        if !locked {
            self.unlocked.push(place);
        }
    }

    fn park_lock(&mut self, group: GroupId) {
        let place = DockHome::Group(group);
        if !self.is_locked(&place)
            && let Some(key) = self.group(group).and_then(|group| group.key.clone())
        {
            self.unlocked_keys.push(key);
        }
        self.unlocked.retain(|held| *held != place);
    }

    fn unpark_lock(&mut self, group: GroupId) {
        let Some(key) = self.group(group).and_then(|group| group.key.clone()) else {
            return;
        };
        if self.unlocked_keys.contains(&key) {
            self.unlocked_keys.retain(|held| *held != key);
            self.set_locked(DockHome::Group(group), false);
        }
    }

    pub fn is_tab_locked(&self, tab: TabId) -> bool {
        self.home(tab)
            .is_some_and(|home| self.is_locked(&home) && self.at_home(tab))
    }

    fn placed(&self, tab: TabId) -> Option<(LeafId, usize)> {
        self.locate(Entry::Tab(tab)).or_else(|| {
            self.hosted_by(tab)
                .and_then(|group| self.locate(Entry::Group(group)))
        })
    }

    pub fn at_home(&self, tab: TabId) -> bool {
        self.home(tab)
            .zip(self.placed(tab))
            .is_some_and(|(home, (leaf, _))| self.is_home(leaf, &home))
    }

    fn is_home(&self, leaf: LeafId, home: &DockHome) -> bool {
        match home {
            DockHome::Group(group) => {
                self.contains_leaf(Entry::Group(*group), leaf)
                    && self
                        .area_leaf(leaf)
                        .is_none_or(|area| !self.contains_leaf(Entry::Group(*group), area))
            }
            DockHome::Area(area) => self.area_of(leaf) == Some(area.as_str()),
        }
    }

    pub fn lock_of(&self, leaf: LeafId) -> Option<DockHome> {
        let mut leaf = leaf;
        loop {
            if let Some(area) = &self.leaf(leaf)?.area {
                return Some(DockHome::Area(area.clone()));
            }
            match self.tree_of(leaf)? {
                Tree::Surface(_) => return None,
                Tree::Group(group) if self.is_pinned(group) => {
                    return Some(DockHome::Group(group));
                }
                Tree::Group(group) => leaf = self.holder(group)?.0,
            }
        }
    }

    pub fn area_of(&self, leaf: LeafId) -> Option<&str> {
        self.leaf(self.area_leaf(leaf)?)?.area.as_deref()
    }

    fn area_leaf(&self, leaf: LeafId) -> Option<LeafId> {
        let mut leaf = leaf;
        loop {
            if self.leaf(leaf)?.area.is_some() {
                return Some(leaf);
            }
            match self.tree_of(leaf)? {
                Tree::Surface(_) => return None,
                Tree::Group(group) => leaf = self.holder(group)?.0,
            }
        }
    }

    fn area_leaves(&self, area: &str) -> Vec<LeafId> {
        self.surfaces
            .iter()
            .flat_map(|surface| self.leaves(surface.id))
            .filter(|leaf| self.area_of(*leaf) == Some(area))
            .collect()
    }

    pub fn pinned_group_of(&self, leaf: LeafId) -> Option<GroupId> {
        let mut leaf = leaf;
        loop {
            match self.tree_of(leaf)? {
                Tree::Surface(_) => return None,
                Tree::Group(group) if self.is_pinned(group) => return Some(group),
                Tree::Group(group) => leaf = self.holder(group)?.0,
            }
        }
    }

    /// Whether a drop is allowed under the locks and pinned groups. A refused drop shows no marker and
    /// does nothing, so a drag test that changes nothing has usually been refused here.
    pub fn admits(&self, entry: Entry, target: DockDrop) -> bool {
        if let DockDrop::Tab { leaf, .. } | DockDrop::Group { leaf, .. } = target
            && self.is_bare(leaf)
        {
            return false;
        }
        let away = target
            .leaf()
            .is_none_or(|leaf| self.surface_of(leaf) != Some(self.main()));
        if away
            && self
                .entry_tabs(entry)
                .iter()
                .any(|tab| self.is_see_through(*tab))
        {
            return false;
        }
        let destination = match target {
            DockDrop::Window { .. } => None,
            DockDrop::Group { leaf, index } => match self.entries(leaf).get(index) {
                None => return false,
                Some(onto) if *onto == entry => return false,
                Some(Entry::Group(group)) if self.is_pinned(*group) => Some(*group),
                _ => self.pinned_group_of(leaf),
            },
            DockDrop::Tab { leaf, .. } | DockDrop::Split { leaf, .. } => self.pinned_group_of(leaf),
        };
        let tabs = self.entry_tabs(entry);
        let mut guarded = tabs.clone();
        if let Entry::Group(group) = entry {
            guarded.extend(self.stands_for(group));
        }
        let held = guarded.iter().any(|tab| {
            let Some(home) = self.home(*tab).filter(|_| self.is_tab_locked(*tab)) else {
                return false;
            };
            match &home {
                DockHome::Group(group) => {
                    entry != Entry::Group(*group) && !self.lands_in(target, *group)
                }
                DockHome::Area(_) => {
                    let carried = self
                        .placed(*tab)
                        .and_then(|(leaf, _)| self.area_leaf(leaf))
                        .is_some_and(|area| self.contains_leaf(entry, area));
                    !carried && !target.leaf().is_some_and(|leaf| self.is_home(leaf, &home))
                }
            }
        });
        if held || self.keeps_out(entry, &guarded, target) {
            return false;
        }
        let Some(destination) = destination else {
            return true;
        };
        if matches!(entry, Entry::Group(group) if self.is_pinned(group)) {
            return false;
        }
        tabs.into_iter()
            .all(|tab| self.home_group(tab) == Some(destination))
    }

    fn keeps_out(&self, entry: Entry, tabs: &[TabId], target: DockDrop) -> bool {
        let Some(area) = target.leaf().and_then(|leaf| self.area_of(leaf)) else {
            return false;
        };
        if !self.is_locked(&DockHome::Area(area.to_owned()))
            || self
                .locate(entry)
                .is_some_and(|(leaf, _)| self.area_of(leaf) == Some(area))
        {
            return false;
        }
        let outsiders: Vec<TabId> = tabs
            .iter()
            .copied()
            .filter(|tab| !self.carries_home(entry, *tab))
            .collect();
        outsiders.is_empty()
            || outsiders.into_iter().any(|tab| match self.home(tab) {
                Some(DockHome::Area(home)) if home == area => false,
                Some(_) => self.is_tab_locked(tab),
                None => true,
            })
    }

    fn carries_home(&self, entry: Entry, tab: TabId) -> bool {
        let Entry::Group(carried) = entry else {
            return false;
        };
        match self.home(tab) {
            Some(DockHome::Group(group)) => {
                group == carried
                    || self
                        .holder(group)
                        .is_some_and(|(leaf, _)| self.contains_leaf(entry, leaf))
            }
            Some(DockHome::Area(_)) => self
                .placed(tab)
                .and_then(|(leaf, _)| self.area_leaf(leaf))
                .is_some_and(|area| self.contains_leaf(entry, area)),
            None => false,
        }
    }

    pub fn is_see_through(&self, tab: TabId) -> bool {
        self.see_through.contains(&tab)
    }

    pub fn shows_see_through(&self, leaf: LeafId) -> bool {
        self.active_entry(leaf).is_some_and(|entry| {
            self.entry_tabs(entry)
                .iter()
                .any(|tab| self.is_see_through(*tab))
        })
    }

    pub fn admits_leaf(&self, leaf: LeafId, target: DockDrop) -> bool {
        self.entries(leaf)
            .into_iter()
            .all(|entry| self.admits(entry, target))
    }

    fn lands_in(&self, target: DockDrop, group: GroupId) -> bool {
        if let DockDrop::Group { leaf, index } = target
            && self.entries(leaf).get(index) == Some(&Entry::Group(group))
        {
            return true;
        }
        target
            .leaf()
            .is_some_and(|leaf| self.contains_leaf(Entry::Group(group), leaf))
    }

    /// A pinned group is never tidied away, cannot be ungrouped or closed from its menu, and admits only
    /// the tabs whose home it is. While locked its tabs are held in it.
    pub fn insert_pinned_group(
        &mut self,
        leaf: LeafId,
        index: usize,
        layout: &DockTree,
    ) -> GroupId {
        let group = GroupId(self.mint());
        let root = Node::Leaf(self.new_leaf(Vec::new()));
        self.invalidate();
        self.groups.push(Group {
            id: group,
            root,
            pinned: true,
            key: None,
        });
        if let Some(target) = self.leaf_mut(leaf) {
            let index = index.min(target.entries.len());
            target.entries.insert(index, Entry::Group(group));
            target.active = index;
        }
        self.set_tree(Tree::Group(group), layout);
        group
    }

    pub fn unpin(&mut self, group: GroupId) {
        let Some(pinned) = self
            .groups
            .iter_mut()
            .find(|candidate| candidate.id == group)
        else {
            return;
        };
        pinned.pinned = false;
        self.homes
            .retain(|home| home.place != DockHome::Group(group));
        self.unlocked
            .retain(|place| *place != DockHome::Group(group));
        self.normalize();
        self.settle_focus();
    }

    pub fn from_tree(layout: &DockTree) -> Self {
        let mut state = Self::new(Vec::new());
        let main = Tree::Surface(state.main());
        state.set_tree(main, layout);
        state
    }

    /// Names tabs but no leaf, split or group ids, so it can be compared, sent and rebuilt.
    pub fn tree(&self, tree: Tree) -> Option<DockTree> {
        self.root(tree).map(|root| self.export(root))
    }

    fn export(&self, node: &Node) -> DockTree {
        match node {
            Node::Leaf(leaf) => DockTree::Tabs {
                entries: leaf
                    .entries
                    .iter()
                    .map(|entry| match entry {
                        Entry::Tab(tab) => DockTreeEntry::Tab(*tab),
                        Entry::Group(group) => {
                            DockTreeEntry::Group(self.tree(Tree::Group(*group)).unwrap_or_default())
                        }
                    })
                    .collect(),
                active: leaf.active,
                vertical: leaf.vertical,
                icons_only: leaf.icons_only,
                sidebar: leaf.sidebar,
                bare: leaf.bare,
            },
            Node::Split(split) => DockTree::Split {
                direction: split.direction,
                size: split.size,
                first: Box::new(self.export(&split.first)),
                second: Box::new(self.export(&split.second)),
            },
        }
    }

    /// Moves in any of the layout's tabs that were elsewhere and keeps the focused tab focused.
    pub fn set_tree(&mut self, tree: Tree, layout: &DockTree) {
        if self.tree(tree).as_ref() == Some(layout) || self.root(tree).is_none() {
            return;
        }
        let shown = self
            .focus
            .filter(|focus| self.within(*focus, tree))
            .and_then(|focus| self.active_entry(focus))
            .and_then(Entry::tab);
        let nested = self.nested_groups(tree);
        self.invalidate();
        self.groups.retain(|group| !nested.contains(&group.id));
        let emptied = Node::Leaf(self.new_leaf(Vec::new()));
        if let Some(root) = self.root_mut(tree) {
            *root = emptied;
        }
        let incoming = layout.tabs();
        for tab in &incoming {
            self.take(Entry::Tab(*tab));
        }
        let built = self.build(layout);
        if let Some(root) = self.root_mut(tree) {
            *root = built;
        }
        if let Tree::Group(group) = tree
            && self.is_pinned(group)
        {
            self.homes.retain(|home| !incoming.contains(&home.tab));
            self.homes.extend(incoming.iter().map(|tab| Home {
                tab: *tab,
                place: DockHome::Group(group),
                within: None,
            }));
        }
        self.normalize();
        let refocus = shown
            .and_then(|tab| self.locate(Entry::Tab(tab)))
            .map(|(leaf, _)| leaf);
        match refocus {
            Some(leaf) => self.focus = Some(leaf),
            None => self.settle_focus(),
        }
    }

    fn within(&self, leaf: LeafId, tree: Tree) -> bool {
        let mut leaf = leaf;
        loop {
            let Some(found) = self.tree_of(leaf) else {
                return false;
            };
            if found == tree {
                return true;
            }
            match found {
                Tree::Surface(_) => return false,
                Tree::Group(group) => match self.holder(group) {
                    Some((holder, _)) => leaf = holder,
                    None => return false,
                },
            }
        }
    }

    fn build(&mut self, layout: &DockTree) -> Node {
        match layout {
            DockTree::Tabs {
                entries,
                active,
                vertical,
                icons_only,
                sidebar,
                bare,
            } => {
                let entries: Vec<Entry> = entries
                    .iter()
                    .map(|entry| match entry {
                        DockTreeEntry::Tab(tab) => Entry::Tab(*tab),
                        DockTreeEntry::Group(inner) => {
                            let root = self.build(inner);
                            let group = GroupId(self.mint());
                            self.invalidate();
                            self.groups.push(Group {
                                id: group,
                                root,
                                pinned: false,
                                key: None,
                            });
                            Entry::Group(group)
                        }
                    })
                    .collect();
                let mut leaf = self.new_leaf(entries);
                leaf.active = (*active).min(leaf.entries.len().saturating_sub(1));
                leaf.vertical = *vertical;
                leaf.icons_only = *icons_only;
                leaf.sidebar = sidebar.max(MIN_SIDEBAR_WIDTH);
                leaf.bare = *bare;
                Node::Leaf(leaf)
            }
            DockTree::Split {
                direction,
                size,
                first,
                second,
            } => {
                let first = self.build(first);
                let second = self.build(second);
                Node::Split(Split {
                    id: SplitId(self.mint()),
                    direction: *direction,
                    size: size.clamped(),
                    first: Box::new(first),
                    second: Box::new(second),
                    key: None,
                    adjusted: false,
                })
            }
        }
    }

    pub fn split_direction(&self, split: SplitId) -> Option<Direction> {
        self.roots()
            .find_map(|root| root.split(split))
            .map(|split| split.direction)
    }

    pub fn split_key(&self, split: SplitId) -> Option<&str> {
        self.roots()
            .find_map(|root| root.split(split))
            .and_then(|split| split.key.as_deref())
    }

    pub fn split_size(&self, split: SplitId) -> SplitSize {
        self.roots()
            .find_map(|root| root.split(split))
            .map_or_else(SplitSize::default, |split| split.size)
    }

    pub fn set_split_size(&mut self, split: SplitId, size: SplitSize) {
        let size = size.clamped();
        for root in self
            .surfaces
            .iter_mut()
            .map(|surface| &mut surface.root)
            .chain(self.groups.iter_mut().map(|group| &mut group.root))
        {
            if let Some(found) = root.split_mut(split) {
                found.size = size;
                found.adjusted = true;
                return;
            }
        }
    }

    fn settle_focus(&mut self) {
        if self.focus.is_some_and(|leaf| self.leaf(leaf).is_some()) {
            return;
        }
        self.focus = self
            .surfaces
            .iter()
            .rev()
            .find(|surface| !self.hidden.contains(&surface.id))
            .or(self.surfaces.first())
            .map(|surface| surface.root.first_leaf().id);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockSplitter {
    pub id: SplitId,
    pub direction: Direction,
    pub handle: Rect,
    pub area: Rect,
    pub size: SplitSize,
}

impl DockSplitter {
    pub fn available(&self, thickness: f32) -> f32 {
        self.direction.main(self.area.size()) - thickness
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DockLayout {
    pub leaves: Vec<(LeafId, Rect)>,
    pub splitters: Vec<DockSplitter>,
}

impl DockLayout {
    pub fn leaf_rect(&self, leaf: LeafId) -> Option<Rect> {
        self.leaves
            .iter()
            .find_map(|(id, rect)| (*id == leaf).then_some(*rect))
    }

    pub fn leaf_at(&self, pos: Pos2) -> Option<LeafId> {
        self.leaves
            .iter()
            .find_map(|(id, rect)| rect.contains(pos).then_some(*id))
    }

    pub fn splitter(&self, split: SplitId) -> Option<DockSplitter> {
        self.splitters
            .iter()
            .find(|splitter| splitter.id == split)
            .copied()
    }
}

/// The rectangles a surface's panes and splitters are drawn at; drop targets and tests resolve
/// against it.
pub fn layout_surface(
    state: &DockState,
    surface: SurfaceId,
    area: Rect,
    thickness: f32,
) -> DockLayout {
    layout_tree(state, Tree::Surface(surface), area, thickness)
}

pub fn layout_tree(state: &DockState, tree: Tree, area: Rect, thickness: f32) -> DockLayout {
    tree_shape(state, tree).map_or_else(DockLayout::default, |shape| shape.layout(area, thickness))
}

pub fn tree_shape(state: &DockState, tree: Tree) -> Option<DockShape> {
    state.root(tree).map(DockShape::of)
}

#[derive(Clone, Debug, PartialEq)]
pub enum DockShape {
    Leaf(LeafId),
    Split {
        id: SplitId,
        direction: Direction,
        size: SplitSize,
        first: Box<DockShape>,
        second: Box<DockShape>,
    },
}

impl DockShape {
    fn of(node: &Node) -> Self {
        match node {
            Node::Leaf(leaf) => Self::Leaf(leaf.id),
            Node::Split(split) => Self::Split {
                id: split.id,
                direction: split.direction,
                size: split.size,
                first: Box::new(Self::of(&split.first)),
                second: Box::new(Self::of(&split.second)),
            },
        }
    }

    pub fn leaves(&self) -> Vec<LeafId> {
        let mut out = Vec::new();
        self.walk(&mut |shape| {
            if let Self::Leaf(leaf) = shape {
                out.push(*leaf);
            }
        });
        out
    }

    pub fn splits(&self) -> Vec<SplitId> {
        let mut out = Vec::new();
        self.walk(&mut |shape| {
            if let Self::Split { id, .. } = shape {
                out.push(*id);
            }
        });
        out
    }

    fn walk(&self, visit: &mut impl FnMut(&Self)) {
        visit(self);
        if let Self::Split { first, second, .. } = self {
            first.walk(visit);
            second.walk(visit);
        }
    }

    pub fn layout(&self, area: Rect, thickness: f32) -> DockLayout {
        let mut layout = DockLayout::default();
        self.place(area, thickness, &mut layout);
        layout
    }

    fn place(&self, area: Rect, thickness: f32, out: &mut DockLayout) {
        match self {
            Self::Leaf(leaf) => out.leaves.push((*leaf, area)),
            Self::Split {
                id,
                direction,
                size,
                first,
                second,
            } => {
                let available = (direction.main(area.size()) - thickness).max(0.0);
                let (first_area, handle, second_area) =
                    divide(area, *direction, size.first_length(available), thickness);
                out.splitters.push(DockSplitter {
                    id: *id,
                    direction: *direction,
                    handle,
                    area,
                    size: size.shown(available),
                });
                first.place(first_area, thickness, out);
                second.place(second_area, thickness, out);
            }
        }
    }
}

fn divide(area: Rect, direction: Direction, first: f32, thickness: f32) -> (Rect, Rect, Rect) {
    match direction {
        Direction::Horizontal => {
            let split = area.left() + first;
            (
                Rect::from_min_max(area.min, Pos2::new(split, area.bottom())),
                Rect::from_min_max(
                    Pos2::new(split, area.top()),
                    Pos2::new(split + thickness, area.bottom()),
                ),
                Rect::from_min_max(Pos2::new(split + thickness, area.top()), area.max),
            )
        }
        Direction::Vertical => {
            let split = area.top() + first;
            (
                Rect::from_min_max(area.min, Pos2::new(area.right(), split)),
                Rect::from_min_max(
                    Pos2::new(area.left(), split),
                    Pos2::new(area.right(), split + thickness),
                ),
                Rect::from_min_max(Pos2::new(area.left(), split + thickness), area.max),
            )
        }
    }
}

#[cfg(test)]
mod tests;
