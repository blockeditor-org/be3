use be_lib_stable_hash::HashMap;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::rc::Rc;

use be_lib_geometry::Direction;
pub use be_lib_geometry::Side;
use be_lib_geometry::{Pos2, Rect, Vec2};

mod bars;
mod beside;
mod compact;
mod following;
mod halves;
mod hidden;
mod joined;
mod names;
mod openers;
mod owned;
mod pages;
mod parts;
mod snapshot;
mod spec;
mod switch;

use bars::Bar;
pub use bars::{DockAlign, DockBand, DockBarPlacement, DockEdge};
pub use compact::{COMPACT_SHARE, COMPACT_SIDE, DockCompact, compact_length};
pub use halves::DockHalves;
pub use joined::{
    DockMapping, DockOutside, DockOutsidePlace, joined_host, joined_key, joined_prefix,
};
pub use names::is_made;
pub use openers::{DockGoingBack, DockOpener, DockStep};
pub use spec::{
    DockOpensIn, DockSpec, DockSpecBar, DockSpecEntry, DockSpecNode, DockSpecPane, DockSpecWindow,
    DockWindowOpening,
};
pub use switch::DockSwitch;
use switch::DockWalk;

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

/// A tab as the person knows it (`DockState::documents_of`).
#[derive(Clone, Debug, PartialEq)]
pub struct TabDocuments {
    pub tab: Entry,
    /// Its documents (`DockState::documents`).
    pub documents: Vec<Entry>,
    /// Which of them is meant.
    pub at: usize,
}

impl TabDocuments {
    pub fn shown(&self) -> Entry {
        self.documents[self.at]
    }

    /// The document right after that one, or right before it.
    pub fn beside(&self, after: bool) -> Option<Entry> {
        let beside = match after {
            true => self.at + 1,
            false => self.at.checked_sub(1)?,
        };
        self.documents.get(beside).copied()
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Tree {
    Surface(SurfaceId),
    Group(GroupId),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DockDrop {
    Tab {
        leaf: LeafId,
        index: usize,
    },
    /// Into the tab `onto` of `leaf`.
    Group {
        leaf: LeafId,
        onto: Entry,
    },
    Split {
        leaf: LeafId,
        side: Side,
    },
    /// Into the tab `onto` of `leaf`, which holds one document so far, in a pane beside it.
    Within {
        leaf: LeafId,
        onto: Entry,
        side: Side,
    },
    /// Beside what a dock that shows one tab at a time shows, in the same tab, the two together.
    Half {
        side: Side,
    },
    Window {
        pos: Pos2,
    },
}

impl DockDrop {
    pub fn leaf(self) -> Option<LeafId> {
        match self {
            DockDrop::Tab { leaf, .. }
            | DockDrop::Group { leaf, .. }
            | DockDrop::Split { leaf, .. }
            | DockDrop::Within { leaf, .. } => Some(leaf),
            DockDrop::Half { .. } | DockDrop::Window { .. } => None,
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

    /// `second` is what the second part keeps at least.
    fn first_length(self, available: f32, second: f32) -> f32 {
        let available = available.max(0.0);
        let wanted = match self {
            SplitSize::Fraction(fraction) => {
                return (available * shown_fraction(fraction, available)).round();
            }
            SplitSize::First(points) => points,
            SplitSize::Second(points) => available - points,
        };
        let least = MIN_PANE_LENGTH.min(available / 2.0);
        let most = (available - second).max(least);
        wanted.clamp(least, most.min(available - least)).round()
    }

    fn shown(self, available: f32, second: f32) -> Self {
        let first = self.first_length(available, second);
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
/// What the panes that a first page stands beside (`DockSpecPane::first_page_of`) keep at least.
pub const MIN_BESIDE_LENGTH: f32 = 640.0;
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
    key: String,
    keep: bool,
    area: Option<String>,
    bare: bool,
    hide_empty_bar: bool,
    first_page_of: Option<TabId>,
}

impl Leaf {
    fn new(id: LeafId, key: String, entries: Vec<Entry>) -> Self {
        Self {
            id,
            entries,
            active: 0,
            vertical: false,
            icons_only: false,
            sidebar: SIDEBAR_WIDTH,
            key,
            keep: false,
            area: None,
            bare: false,
            hide_empty_bar: false,
            first_page_of: None,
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
    key: String,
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
        let placeholder = Node::Leaf(Leaf::new(target, String::new(), Vec::new()));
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
    key: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Group {
    id: GroupId,
    root: Node,
    kind: DockGroupKind,
    key: String,
}

/// What a tab that holds more tabs is to the person.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DockGroupKind {
    /// A tab of several documents, which they made or a link followed did. One left with a single
    /// document is that document.
    Documents,
    /// One document, whose pages lie over one another (`DockOpensIn::Over`) in one bare pane, from
    /// the first up to the one shown. Those after it are being left.
    Pages,
    /// One document, whose tabs keep to it while it is locked: a dock joined in a tab's place.
    Pinned,
}

/// A part of the dock that keeps its tabs in and others out while it is locked: a pane declared
/// locked with those split off it, or a pinned group, each by its key.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DockLock {
    Area(String),
    Group(String),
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

/// Which of a layout is as it was kept, and not yet held against what is declared.
#[derive(Clone, Debug, Default, PartialEq)]
enum Restored {
    #[default]
    None,
    Whole,
    /// Only what lies in these groups, of docks joined in this one.
    Groups(Vec<GroupId>),
}

/// Everything about a dock's layout as plain data, with no reactivity: surfaces (the main one, then
/// floating windows bottom to top, the focused one topmost), their trees, groups and locks,
/// openers, bars and compact sizes. The tree tidies itself after every change: a group left with
/// one tab becomes that tab, and a tab bar holding only a group takes the group's contents.
#[derive(Clone, Debug, PartialEq)]
pub struct DockState {
    surfaces: Vec<Surface>,
    groups: Vec<Group>,
    unlocked: Vec<DockLock>,
    /// The pinned group each tab was last declared in, by its key: the one it may come back into.
    /// A tab a joined dock took the place of is here too.
    declared_in: BTreeMap<TabId, String>,
    focus: Option<LeafId>,
    recent: Vec<TabId>,
    openers: BTreeMap<TabId, DockOpener>,
    opens: u64,
    next: u64,
    seeded: bool,
    restored: Restored,
    bars: Vec<Bar>,
    outside: Vec<DockOutside>,
    fullscreen: Option<TabId>,
    switch: Option<DockSwitch>,
    walk: Option<DockWalk>,
    lookup: Lookup,
    shows: u64,
    see_through: Vec<TabId>,
    /// The document each tab is a side pane of (`DockSpec::side_panes`).
    side_panes: BTreeMap<TabId, TabId>,
    compact: Vec<DockCompact>,
    /// The tabs whose panes show together (`DockState::together`).
    together: Vec<(String, f32)>,
    hidden: Vec<SurfaceId>,
    auto_hidden: Vec<DockBand>,
    /// Parts left empty stay, as whoever shows the dock tidies it (`work_in`).
    untidied: bool,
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
            unlocked: Vec::new(),
            declared_in: BTreeMap::new(),
            focus: None,
            recent: Vec::new(),
            openers: BTreeMap::new(),
            opens: 0,
            next: 0,
            seeded: false,
            restored: Restored::None,
            bars: Vec::new(),
            outside: Vec::new(),
            fullscreen: None,
            switch: None,
            walk: None,
            lookup: Lookup::default(),
            shows: 0,
            see_through: Vec::new(),
            side_panes: BTreeMap::new(),
            compact: Vec::new(),
            together: Vec::new(),
            hidden: Vec::new(),
            auto_hidden: Vec::new(),
            untidied: false,
        };
        let leaf = state.new_leaf(tabs.into_iter().map(Entry::Tab).collect());
        let focus = leaf.id;
        let id = SurfaceId(state.mint());
        let key = state.made();
        state.surfaces.push(Surface {
            id,
            root: Node::Leaf(leaf),
            window: None,
            placed: None,
            key,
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
        let key = self.made();
        Leaf::new(LeafId(self.mint()), key, entries)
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
        let key = self.made();
        self.invalidate();
        self.surfaces.push(Surface {
            id,
            root: Node::Leaf(leaf),
            window: Some(framed(rect)),
            placed: None,
            key,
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

    /// The splits `leaf` is in within its tree, the outermost first, each with whether it is in
    /// the split's second part.
    pub fn splits_around(&self, leaf: LeafId) -> Vec<(Direction, bool)> {
        let index = self.index();
        let Some((tree, path)) = index.leaves.get(&leaf) else {
            return Vec::new();
        };
        let mut node = self.root(*tree);
        let mut splits = Vec::new();
        for second in path {
            let Some(Node::Split(split)) = node else {
                break;
            };
            splits.push((split.direction, *second));
            node = Some(match second {
                true => &split.second,
                false => &split.first,
            });
        }
        splits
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
                    let key = self.group(group).map(|group| group.key.as_str());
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
        self.leaf(leaf).map(|leaf| leaf.key.as_str())
    }

    pub fn group_key(&self, group: GroupId) -> Option<&str> {
        self.group(group).map(|group| group.key.as_str())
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
        self.shows_among(tab, mode, &self.stacked_pages(mode))
    }

    /// The tabs that show.
    pub fn shown_tabs(&self, mode: crate::DockMode) -> Vec<TabId> {
        let pages = self.stacked_pages(mode);
        let mut tabs = self.all_tabs();
        tabs.retain(|tab| self.shows_among(*tab, mode, &pages));
        tabs
    }

    /// The pages a dock that shows one tab at a time shows, each with the tree it is.
    fn stacked_pages(&self, mode: crate::DockMode) -> Vec<(TabId, Option<Tree>)> {
        if mode != DockMode::Stacked {
            return Vec::new();
        }
        let tabs = self.stacked_tabs().into_iter();
        tabs.map(|tab| (tab, self.compact_tree_of(tab))).collect()
    }

    fn shows_among(
        &self,
        tab: TabId,
        mode: crate::DockMode,
        pages: &[(TabId, Option<Tree>)],
    ) -> bool {
        if self.fullscreen() == Some(tab) {
            return true;
        }
        match mode {
            DockMode::Stacked => {
                return pages.iter().any(|(shown, tree)| match tree {
                    Some(tree) => self.compact_shows(tab, Some(*tree)),
                    None => *shown == tab,
                });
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
        let open: BTreeSet<TabId> = all.iter().copied().collect();
        let seen: BTreeSet<TabId> = self.recent.iter().copied().collect();
        let mut recent = self.recent.clone();
        recent.retain(|tab| open.contains(tab));
        recent.extend(all.into_iter().filter(|tab| !seen.contains(tab)));
        recent
    }

    /// The focused tab, or the one shown last when the focused pane is empty, or the first page of
    /// that (`stacked_as`).
    pub fn stacked_tab(&self) -> Option<TabId> {
        let shown = self.focused_tab();
        let shown = shown.or_else(|| self.recent_tabs().first().copied());
        shown.map(|tab| self.stacked_as(tab))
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
    /// unfolds a gathered pane, so a host can bring back a tab something covered. Of a tab whose
    /// panes show together, it shows alone, unless it is in one of the two shown now.
    pub fn show(&mut self, tab: TabId) {
        if !self.in_halves(tab) {
            self.show_alone(tab);
        }
        self.show_again(tab);
    }

    /// `show`, with the pane that was beside it.
    fn show_again(&mut self, tab: TabId) {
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
        self.focus_entry(leaf, entry);
    }

    /// Focuses the pane of `entry`, which `leaf` shows, that had the focus last. The tab a joined
    /// dock shows may still lie where it was before the dock came (`reconcile` moves it after), so
    /// its stage may be empty: the dock's first tab then says which pane it is.
    fn focus_entry(&mut self, leaf: LeafId, entry: Entry) {
        let shown = self.shown_tab(entry);
        let shown = shown.or_else(|| self.entry_tabs(entry).first().copied());
        let shown = shown.and_then(|tab| self.find(tab));
        self.focus(shown.map_or(leaf, |shown| shown.leaf));
    }

    /// Focuses what `leaf` shows, as `focus_entry`: a pane showing a joined dock is none a page is in.
    fn focus_shown(&mut self, leaf: LeafId) {
        match self.active_entry(leaf) {
            Some(entry) => self.focus_entry(leaf, entry),
            None => self.focus(leaf),
        }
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
            self.leaf(leaf).and_then(|leaf| leaf.area.clone()),
        )
    }

    fn split_with(
        &mut self,
        leaf: LeafId,
        side: Side,
        share: f32,
        entries: Vec<Entry>,
        area: Option<String>,
    ) -> Option<LeafId> {
        let mut added = self.new_leaf(entries);
        added.area = area;
        let id = self.split_off(leaf, side, SplitSize::Fraction(share), added, None)?;
        self.focus_shown(id);
        Some(id)
    }

    /// The area a pane split off `onto` for what was in `source` is in: `onto`'s, if that was in it.
    fn area_split_off(&self, source: LeafId, onto: LeafId) -> Option<String> {
        let area = self.leaf(onto)?.area.clone()?;
        (self.area_of(source) == Some(area.as_str())).then_some(area)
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
        let key = key.unwrap_or_else(|| self.made());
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
        if !self.take(Entry::Tab(tab)) {
            return false;
        }
        self.recent.retain(|other| *other != tab);
        self.forget_page(tab);
        if self.fullscreen == Some(tab) {
            self.fullscreen = None;
        }
        self.normalize();
        self.settle_focus();
        true
    }

    pub fn close(&mut self, tab: TabId) -> bool {
        let shown = self.stacked_tab() == Some(tab);
        let beneath = self.pages_beneath(tab).pop();
        // The rest of its pane, or of the tab it was a document of.
        let beside: Vec<TabId> = self.find(tab).map_or_else(Vec::new, |position| {
            let leaf = self.standing_leaf(position.leaf);
            let entries = self.entries(leaf);
            let tabs = entries.iter().flat_map(|entry| self.entry_tabs(*entry));
            let tabs: Vec<TabId> = tabs.collect();
            match self.document_group_of(leaf) {
                Some(group) if tabs == [tab] => self.group_tabs(group),
                _ => tabs,
            }
        });
        if !self.remove(tab) {
            return false;
        }
        if !shown {
            return true;
        }
        let recent = self.recent_tabs();
        let next = recent.iter().find(|recent| beside.contains(recent));
        // What stands beside the panes was passed on the way to the tab, not shown before it.
        let first_page = |tab: &TabId| {
            self.find(*tab)
                .is_some_and(|at| self.stands_beside(at.leaf))
        };
        let last = recent.iter().find(|recent| !first_page(recent));
        let next = next.or(last).map(|next| self.topmost(*next));
        if let Some(next) = beneath.or(next) {
            self.show(next);
        }
        true
    }

    pub fn drop_tab(&mut self, tab: TabId, target: DockDrop) {
        self.drop_entry(Entry::Tab(tab), target);
    }

    /// Puts `entry`, just opened to go where `target` is, there: the places a tab yet to open is
    /// offered are those of a dock without it, and it is of no part of it yet. The pane it opened in
    /// shows again what it showed before.
    pub fn land(&mut self, entry: Entry, target: DockDrop) {
        let mut next = self.clone();
        let opened_in = next.locate(entry).map(|(leaf, _)| leaf);
        let area = opened_in.and_then(|leaf| self.area_beside(leaf, target));
        next.take(entry);
        if let Some(leaf) = opened_in {
            next.show_last_of(leaf, &self.recent);
        }
        if next.admits(entry, target) {
            next.drop_from(entry, target, area);
            *self = next;
        }
    }

    /// Has `leaf` show the first of `recent` that is in it, if any is.
    fn show_last_of(&mut self, leaf: LeafId, recent: &[TabId]) {
        let tabs = self.entries(leaf).into_iter();
        let tabs: Vec<_> = tabs.map(|entry| self.entry_tabs(entry)).collect();
        let mut recent = recent.iter();
        let shown = recent.find_map(|tab| tabs.iter().position(|tabs| tabs.contains(tab)));
        if let (Some(shown), Some(leaf)) = (shown, self.leaf_mut(leaf)) {
            leaf.active = shown;
        }
    }

    /// The area a pane is in that `target` makes for what was in `source`.
    fn area_beside(&self, source: LeafId, target: DockDrop) -> Option<String> {
        match target {
            DockDrop::Split { leaf, .. } => self.area_split_off(source, leaf),
            _ => None,
        }
    }

    /// Puts `entry` where `target` is, a tab it does not hold too (`admits`).
    pub fn drop_entry(&mut self, entry: Entry, target: DockDrop) {
        let source = self.locate(entry).map(|(leaf, _)| leaf);
        let area = source.and_then(|source| self.area_beside(source, target));
        self.drop_from(entry, target, area);
    }

    /// Puts `entry` where `target` is, in `area` if that makes a pane.
    fn drop_from(&mut self, entry: Entry, target: DockDrop, area: Option<String>) {
        let held = self.locate(entry);
        let source = held.map(|(leaf, _)| leaf);
        if target
            .leaf()
            .is_some_and(|leaf| self.contains_leaf(entry, leaf))
        {
            return;
        }
        if !self.admits(entry, target) {
            return;
        }
        let alone = source.is_some_and(|source| self.entries(source).len() == 1);
        match target {
            DockDrop::Tab { leaf, index }
                if let Some((source, from)) = held
                    && leaf == source =>
            {
                let Some(target) = self.leaf_mut(leaf) else {
                    return;
                };
                let index = index.min(target.entries.len());
                let index = index - usize::from(index > from);
                target.entries.remove(from);
                target.entries.insert(index, entry);
                target.active = index;
                self.focus_shown(leaf);
            }
            DockDrop::Tab { leaf, index } => {
                self.take(entry);
                self.place(leaf, entry, |state, leaf| {
                    state.insert_entry(leaf, index, entry);
                });
            }
            DockDrop::Group { onto, .. } => {
                self.take(entry);
                self.join(onto, vec![entry], Some(entry));
            }
            DockDrop::Within { onto, side, .. } => {
                self.take(entry);
                self.hold_beside(onto, side, vec![entry]);
            }
            DockDrop::Split { leaf, side } => {
                if source == Some(leaf) && alone {
                    return;
                }
                self.take(entry);
                self.place(leaf, entry, |state, leaf| {
                    state.split_with(leaf, side, 0.5, vec![entry], area);
                });
            }
            DockDrop::Half { side } => self.drop_half(entry, side),
            DockDrop::Window { pos } => {
                let window = source.filter(|source| !self.is_nested(*source));
                let window = window
                    .and_then(|source| self.surface_of(source))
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
            DockDrop::Group { onto, .. } => {
                self.vacate(leaf, moved.keep);
                self.join(onto, entries, shown)
            }
            DockDrop::Within { onto, side, .. } => {
                self.vacate(leaf, moved.keep);
                self.hold_beside(onto, side, entries)
            }
            DockDrop::Split { leaf: onto, side } => {
                let area = self.area_split_off(leaf, onto);
                // Inside a tab lie documents alone: a pane that stays when empty does so where it is.
                self.vacate(leaf, moved.keep && self.document_group_of(onto).is_some());
                let landed = match self.leaf(onto).is_some() {
                    true => self.split_with(onto, side, 0.5, entries, area),
                    false => self.insert_entries(onto, usize::MAX, entries, shown),
                };
                if let Some(landed) = landed {
                    self.dress(landed, &moved, true);
                }
                landed
            }
            // One document at a time goes beside another.
            DockDrop::Half { .. } => return,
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
            self.focus_shown(landed);
        }
        self.normalize();
        self.settle_focus();
    }

    fn dress(&mut self, leaf: LeafId, like: &Leaf, identity: bool) {
        let identity = identity && self.document_group_of(leaf).is_none();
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
                leaf.first_page_of = like.first_page_of;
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
        let Some(&[onto, next]) = self.entries(leaf).get(index..index + 2) else {
            return;
        };
        self.drop_entry(next, DockDrop::Group { leaf, onto });
    }

    pub fn split_with_next(&mut self, leaf: LeafId, index: usize) {
        let Some(&[onto, next]) = self.entries(leaf).get(index..index + 2) else {
            return;
        };
        self.drop_entry(next, DockDrop::Group { leaf, onto });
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
        if !self.holds_documents(group) {
            return;
        }
        let Some((holder, index)) = self.holder(group) else {
            return;
        };
        self.set_active_index(holder, index);
        self.dissolve(group);
        self.focus_shown(holder);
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
        match self.joined_by(onto, &entries) {
            Some(group) => {
                let inner = self.last_leaf(group)?;
                let landed = self.insert_entries(inner, usize::MAX, entries, shown)?;
                self.focus_shown(landed);
                Some(landed)
            }
            None => {
                let inner = self.hold(onto, DockGroupKind::Documents)?;
                self.insert_entries(inner, usize::MAX, entries, shown)?;
                self.focus_shown(inner);
                Some(inner)
            }
        }
    }

    /// Puts `onto` in a group that takes its place, for others to join: its pane.
    fn hold(&mut self, onto: Entry, kind: DockGroupKind) -> Option<LeafId> {
        let (leaf, index) = self.locate(onto)?;
        let inner = self.new_leaf(vec![onto]);
        let id = inner.id;
        let group = GroupId(self.mint());
        let key = self.made();
        self.invalidate();
        self.groups.push(Group {
            id: group,
            root: Node::Leaf(inner),
            kind,
            key,
        });
        self.leaf_mut(leaf)?.entries[index] = Entry::Group(group);
        Some(id)
    }

    fn hold_beside(&mut self, onto: Entry, side: Side, entries: Vec<Entry>) -> Option<LeafId> {
        let inner = self.hold(onto, DockGroupKind::Documents)?;
        self.split_with(inner, side, 0.5, entries, None)
    }

    fn take(&mut self, entry: Entry) -> bool {
        let Some((leaf_id, index)) = self.locate(entry) else {
            return false;
        };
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
        if self.untidied {
            return;
        }
        let Some(tree) = self.tree_of(leaf) else {
            return;
        };
        let replacement = LeafId(self.mint());
        let main = self.main();
        let Some(root) = self.root_mut(tree) else {
            return;
        };
        let placeholder = Node::Leaf(Leaf::new(replacement, String::new(), Vec::new()));
        let taken = std::mem::replace(root, placeholder);
        match taken.without_leaf(leaf) {
            Some(rest) => *root = rest,
            None => match tree {
                Tree::Surface(surface) if surface == main => self.name_leaf(replacement),
                Tree::Surface(surface) => {
                    self.invalidate();
                    self.surfaces.retain(|candidate| candidate.id != surface);
                }
                Tree::Group(group) if self.is_pinned(group) => self.name_leaf(replacement),
                Tree::Group(group) => {
                    self.take(Entry::Group(group));
                    self.invalidate();
                    self.groups.retain(|candidate| candidate.id != group);
                }
            },
        }
    }

    /// Names the pane an emptied tree has in place of those it had.
    fn name_leaf(&mut self, leaf: LeafId) {
        let key = self.named("");
        if let Some(leaf) = self.leaf_mut(leaf) {
            leaf.key = key;
        }
    }

    fn normalize(&mut self) {
        while !self.untidied && self.normalize_once() {}
    }

    fn normalize_once(&mut self) -> bool {
        self.forget_halves_gone();
        let groups: Vec<GroupId> = self
            .groups
            .iter()
            .filter(|group| group.kind != DockGroupKind::Pinned)
            .map(|group| group.id)
            .collect();
        for group in groups {
            let Some((holder, _)) = self.holder(group) else {
                self.invalidate();
                self.groups.retain(|candidate| candidate.id != group);
                return true;
            };
            let held = self.entries_in(group).len();
            if held == 0 {
                self.take(Entry::Group(group));
                self.invalidate();
                self.groups.retain(|candidate| candidate.id != group);
                return true;
            }
            let nested = self.holds_documents(group) && self.document_group_of(holder).is_some();
            if held == 1 || nested {
                self.dissolve(group);
                return true;
            }
        }
        false
    }

    /// The group the person made that `leaf` is in, a tab of several documents, looking no further
    /// than the document `leaf` is part of.
    pub fn document_group_of(&self, leaf: LeafId) -> Option<GroupId> {
        match self.tree_of(leaf)? {
            Tree::Group(group) if self.holds_documents(group) => Some(group),
            _ => None,
        }
    }

    /// The tab the person knows `entry` by, the documents of that tab, and which of them `entry` is,
    /// is part of (as the stage and the panels of a dock joined in a document's place are) or is a
    /// side pane of. Of a group the person made, the one it shows.
    pub fn documents_of(&self, entry: Entry) -> TabDocuments {
        let mut within = self.shown_in(entry);
        let mut document = within;
        let mut whole = true;
        while let Some((leaf, _)) = self.locate(within) {
            let Some(Tree::Group(group)) = self.tree_of(leaf) else {
                break;
            };
            let held = std::mem::replace(&mut within, Entry::Group(group));
            if self.holds_documents(group) {
                let documents = self.documents(within);
                let place = |of: Entry| documents.iter().position(|held| *held == of);
                let of = || place(self.side_pane_of(held)?);
                let at = place(held).or_else(of).unwrap_or(0);
                return TabDocuments {
                    tab: within,
                    documents,
                    at,
                };
            }
            // The tabs of one with no stage are each a document of their own.
            whole &= self.is_pages(group)
                || (self.joined_in_place_of(group))
                    .and(self.bare_stage(group))
                    .is_some();
            if whole {
                document = within;
            }
        }
        TabDocuments {
            tab: document,
            documents: vec![document],
            at: 0,
        }
    }

    /// Whether `tab` is a side pane of a document it is in one tab with.
    pub fn is_side_pane(&self, tab: TabId) -> bool {
        let of = self.side_pane_of(Entry::Tab(tab));
        of.is_some_and(|of| self.documents_of(Entry::Tab(tab)).shown() == of)
    }

    /// The documents a tab holds, in its panes' order: itself, or, for a group the person made, each
    /// tab or pinned group in it but the documents' side panes.
    pub fn documents(&self, entry: Entry) -> Vec<Entry> {
        let held = self.held(entry);
        let is_document = |entry: &Entry| {
            let of = self.side_pane_of(*entry);
            of.is_none_or(|of| !held.contains(&of))
        };
        held.iter().copied().filter(is_document).collect()
    }

    /// The document `entry` is a side pane of, which goes by the group in its place while a dock of
    /// its own is joined or pages lie over it.
    fn side_pane_of(&self, entry: Entry) -> Option<Entry> {
        let of = *self.side_panes.get(&entry.tab()?)?;
        Some(self.under_pages(self.entry_of(of)))
    }

    /// `documents`, and their side panes.
    fn held(&self, entry: Entry) -> Vec<Entry> {
        match entry {
            Entry::Group(group) if self.holds_documents(group) => self.entries_in(group),
            _ => vec![entry],
        }
    }

    fn entries_in(&self, group: GroupId) -> Vec<Entry> {
        let leaves = self.tree_leaves(Tree::Group(group)).into_iter();
        leaves.flat_map(|leaf| self.entries(leaf)).collect()
    }

    /// The pane of `group` shown last: the one with the focus, else the one with the tab shown last.
    pub fn last_leaf(&self, group: GroupId) -> Option<LeafId> {
        let leaves = self.tree_leaves(Tree::Group(group));
        let holding = |inner: LeafId| {
            let mut leaves = leaves.iter().copied();
            leaves.find(|leaf| {
                let shown = self.active_entry(*leaf);
                *leaf == inner || shown.is_some_and(|entry| self.contains_leaf(entry, inner))
            })
        };
        let mut recent = self.recent.iter().filter_map(|tab| self.find(*tab));
        self.focus
            .and_then(holding)
            .or_else(|| recent.find_map(|found| holding(found.leaf)))
            .or_else(|| leaves.first().copied())
    }

    /// What a tab shows, or showed last: of a group the person made, a document or a side pane of one.
    fn shown_in(&self, entry: Entry) -> Entry {
        match entry {
            Entry::Group(group) if self.holds_documents(group) => self
                .last_leaf(group)
                .and_then(|leaf| self.active_entry(leaf))
                .unwrap_or(entry),
            _ => entry,
        }
    }

    /// The tab `entry` shows when it is shown: its shown document or, for a joined editor's group,
    /// what its stage shows.
    pub fn shown_tab(&self, entry: Entry) -> Option<TabId> {
        let mut entry = entry;
        loop {
            entry = match self.shown_in(entry) {
                Entry::Tab(tab) => return Some(tab),
                Entry::Group(group) => {
                    let tree = Tree::Group(group);
                    let leaf = match self.tree_leaves(tree)[..] {
                        [only] => only,
                        _ => self.stage_of(tree)?,
                    };
                    self.active_entry(leaf)?
                }
            };
        }
    }

    /// Shows `entry` in its pane with the focus where it was in it.
    pub fn show_entry(&mut self, entry: Entry) {
        let Some((leaf, index)) = self.locate(entry) else {
            return;
        };
        // Not `set_active_index`, which counts what the focus is still on as shown.
        if let Some(leaf) = self.leaf_mut(leaf) {
            leaf.active = index;
        }
        self.focus_entry(leaf, entry);
    }

    /// Lays the entries of `group` into the bar holding it, in its place, showing the one it did.
    fn dissolve(&mut self, group: GroupId) {
        let Some((holder, index)) = self.holder(group) else {
            return;
        };
        let leaves = self.tree_leaves(Tree::Group(group));
        let entries = self.entries_in(group);
        let shown = match entries[..] {
            [only] => Some(only),
            _ => Some(self.shown_in(Entry::Group(group))),
        };
        let offset = entries.iter().position(|entry| Some(*entry) == shown);
        self.invalidate();
        self.groups.retain(|candidate| candidate.id != group);
        if let Some(leaf) = self.leaf_mut(holder) {
            let added = entries.len();
            leaf.entries.splice(index..=index, entries);
            leaf.active = match leaf.active.cmp(&index) {
                std::cmp::Ordering::Less => leaf.active,
                std::cmp::Ordering::Equal => index + offset.unwrap_or(0),
                std::cmp::Ordering::Greater => leaf.active + added - 1,
            };
        }
        for leaf in leaves {
            self.redirect_focus(leaf, holder);
        }
    }

    fn redirect_focus(&mut self, from: LeafId, to: LeafId) {
        if self.focus == Some(from) {
            self.focus = Some(to);
        }
    }

    pub fn is_pinned(&self, group: GroupId) -> bool {
        self.is_kind(group, DockGroupKind::Pinned)
    }

    /// Whether `group` is a tab of several documents.
    pub(crate) fn holds_documents(&self, group: GroupId) -> bool {
        self.is_kind(group, DockGroupKind::Documents)
    }

    pub(crate) fn is_pages(&self, group: GroupId) -> bool {
        self.is_kind(group, DockGroupKind::Pages)
    }

    fn is_kind(&self, group: GroupId, kind: DockGroupKind) -> bool {
        self.group(group).is_some_and(|group| group.kind == kind)
    }

    pub fn is_locked(&self, lock: &DockLock) -> bool {
        !self.unlocked.contains(lock)
    }

    /// Locks a part of the dock or unlocks it. A group keeps which it is while its dock is not
    /// joined.
    pub fn set_locked(&mut self, lock: DockLock, locked: bool) {
        self.unlocked.retain(|held| *held != lock);
        if !locked {
            self.unlocked.push(lock);
        }
    }

    /// Whether the tab is held where it is: it moves and splits inside but cannot leave or float.
    pub fn is_tab_locked(&self, tab: TabId) -> bool {
        self.placed(tab)
            .and_then(|(leaf, _)| self.lock_of(leaf))
            .is_some_and(|lock| self.is_locked(&lock))
    }

    fn placed(&self, tab: TabId) -> Option<(LeafId, usize)> {
        self.locate(Entry::Tab(tab)).or_else(|| {
            self.hosted_by(tab)
                .and_then(|group| self.locate(Entry::Group(group)))
        })
    }

    /// The innermost part of the dock `leaf` is in that can be locked.
    pub fn lock_of(&self, leaf: LeafId) -> Option<DockLock> {
        let mut leaf = leaf;
        loop {
            if let Some(area) = &self.leaf(leaf)?.area {
                return Some(DockLock::Area(area.clone()));
            }
            match self.tree_of(leaf)? {
                Tree::Surface(_) => return None,
                Tree::Group(group) if self.is_pinned(group) => {
                    return Some(DockLock::Group(self.group(group)?.key.clone()));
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

    /// Whether a drop is allowed under the locks and pinned groups, also of a tab the dock does not
    /// hold, which only a locked area that stays while empty takes, as tabs open there. A refused
    /// drop shows no marker and does nothing, so a drag test that changes nothing has usually been
    /// refused here.
    pub fn admits(&self, entry: Entry, target: DockDrop) -> bool {
        if let DockDrop::Half { side } = target {
            return self.admits_half(entry, side);
        }
        if self.is_beside(target) {
            return false;
        }
        // Pages lie over one another in one pane, whose place their tab has around it.
        if let DockDrop::Split { leaf, .. } = target
            && self.pages_in(leaf).is_some()
        {
            return false;
        }
        if let DockDrop::Tab { leaf, .. }
        | DockDrop::Group { leaf, .. }
        | DockDrop::Within { leaf, .. } = target
            && self.is_bare(leaf)
        {
            return false;
        }
        // Inside a tab lie documents, never another tab: all it holds join one pane of it.
        let splits_inside = match target {
            DockDrop::Split { leaf, .. } => self.document_group_of(leaf).is_some(),
            DockDrop::Within { .. } => true,
            _ => false,
        };
        if splits_inside && matches!(entry, Entry::Group(group) if self.holds_documents(group)) {
            return false;
        }
        let away = target
            .leaf()
            .is_none_or(|leaf| self.surface_of(leaf) != Some(self.main()));
        // Nor does a tab leave its first page, which stands beside it there.
        let stays = |tab: &TabId| self.is_see_through(*tab) || self.has_first_page(*tab);
        if away && self.entry_tabs(entry).iter().any(stays)
        {
            return false;
        }
        let source = self.locate(entry).map(|(leaf, _)| leaf);
        let landing = match target {
            DockDrop::Group { leaf, onto } => {
                if onto == entry || !self.entries(leaf).contains(&onto) {
                    return false;
                }
                match self.joined_by(onto, &[entry]) {
                    Some(group) => self.last_leaf(group),
                    None => Some(leaf),
                }
            }
            DockDrop::Within { leaf, onto, .. } => {
                let alone = onto != entry
                    && self.entries(leaf).contains(&onto)
                    && self.document_group_of(leaf).is_none()
                    && self.joined_by(onto, &[entry]).is_none();
                if !alone {
                    return false;
                }
                Some(leaf)
            }
            _ => target.leaf(),
        };
        if target.leaf().is_some_and(|leaf| self.leaf(leaf).is_none()) {
            return false;
        }
        let from = source.and_then(|source| self.lock_of(source));
        let within = source.and_then(|source| self.pinned_group_of(source));
        let to = landing.and_then(|leaf| match self.lock_of(leaf) {
            // A pane split off beside an area is no part of it, only of the group both are in.
            Some(DockLock::Area(area))
                if matches!(target, DockDrop::Split { .. })
                    && from != Some(DockLock::Area(area.clone())) =>
            {
                let group = self.pinned_group_of(leaf);
                let group = group.filter(|group| within != Some(*group))?;
                self.group_key(group)
                    .map(|key| DockLock::Group(key.to_owned()))
            }
            lock => lock,
        });
        let to = to.filter(|_| !self.splits_a_stage(target));
        let to = to.filter(|lock| source.is_some() || !self.opens_tabs(lock));
        let held = |lock: &Option<DockLock>| lock.as_ref().is_some_and(|lock| self.is_locked(lock));
        if from != to && (held(&from) || held(&to)) {
            return false;
        }
        let Some(group) = landing
            .and_then(|leaf| self.pinned_group_of(leaf))
            .filter(|group| within != Some(*group))
        else {
            return true;
        };
        self.lives_in(entry, group)
    }

    /// Whether `lock` is of a part whose pane stays without tabs, for those that open.
    fn opens_tabs(&self, lock: &DockLock) -> bool {
        let DockLock::Area(area) = lock else {
            return false;
        };
        let mut panes = Vec::new();
        self.roots().for_each(|root| root.walk(&mut panes));
        panes
            .iter()
            .any(|leaf| leaf.keep && leaf.area.as_ref() == Some(area))
    }

    /// Whether `target` puts a pane beside an editor's stage, which shows no bar to unlock it by and
    /// takes no tab itself.
    fn splits_a_stage(&self, target: DockDrop) -> bool {
        matches!(target, DockDrop::Split { leaf, .. }
            if self.is_bare(leaf) && !self.shows_see_through(leaf))
    }

    /// The group `entries` go into when dropped on `onto`: the one it is, but for pages and a pinned
    /// group other than their own, which are one document, grouped with as a tab is.
    pub fn joined_by(&self, onto: Entry, entries: &[Entry]) -> Option<GroupId> {
        let group = onto.group()?;
        let own = |entry: &Entry| self.lives_in(*entry, group);
        let takes = self.holds_documents(group);
        (takes || self.is_pinned(group) && entries.iter().all(own)).then_some(group)
    }

    /// Whether all of `entry` was declared in the pinned group `pinned`: a tab's own dock, joined in
    /// its place, where the tab was.
    fn lives_in(&self, entry: Entry, pinned: GroupId) -> bool {
        let key = self.group_key(pinned);
        let declared = |tab: TabId| self.declared_in.get(&tab).map(String::as_str) == key;
        match entry {
            Entry::Tab(tab) => declared(tab),
            Entry::Group(group) if self.is_pinned(group) => {
                (self.group_key(group).and_then(joined_host)).is_some_and(declared)
            }
            Entry::Group(group) => {
                (self.entries_in(group).into_iter()).all(|entry| self.lives_in(entry, pinned))
            }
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

    pub fn split_direction(&self, split: SplitId) -> Option<Direction> {
        self.roots()
            .find_map(|root| root.split(split))
            .map(|split| split.direction)
    }

    pub fn split_key(&self, split: SplitId) -> Option<&str> {
        self.roots()
            .find_map(|root| root.split(split))
            .map(|split| split.key.as_str())
    }

    pub fn split_size(&self, split: SplitId) -> SplitSize {
        if split == SplitId::HALVES {
            let halves = self.halves();
            return halves.map_or_else(SplitSize::default, |halves| {
                SplitSize::Fraction(halves.share)
            });
        }
        self.roots()
            .find_map(|root| root.split(split))
            .map_or_else(SplitSize::default, |split| split.size)
    }

    pub fn set_split_size(&mut self, split: SplitId, size: SplitSize) {
        let size = size.clamped();
        if split == SplitId::HALVES {
            if let (SplitSize::Fraction(share), Some(_)) = (size, self.halves()) {
                self.share_halves(Some(share));
            }
            return;
        }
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
        /// What the second part keeps at least.
        least: f32,
        first: Box<DockShape>,
        second: Box<DockShape>,
    },
}

impl DockShape {
    /// It with the room of `leaf` given to what is beside that, if anything is.
    pub fn without(self, leaf: LeafId) -> Option<Self> {
        match self {
            Self::Leaf(held) => (held != leaf).then_some(Self::Leaf(held)),
            Self::Split {
                id,
                direction,
                size,
                least,
                first,
                second,
            } => match (first.without(leaf), second.without(leaf)) {
                (Some(first), Some(second)) => Some(Self::Split {
                    id,
                    direction,
                    size,
                    least,
                    first: Box::new(first),
                    second: Box::new(second),
                }),
                (only, None) | (None, only) => only,
            },
        }
    }

    fn of(node: &Node) -> Self {
        match node {
            Node::Leaf(leaf) => Self::Leaf(leaf.id),
            Node::Split(split) => Self::Split {
                id: split.id,
                direction: split.direction,
                size: split.size,
                least: match &*split.first {
                    Node::Leaf(first) if first.first_page_of.is_some() => MIN_BESIDE_LENGTH,
                    _ => MIN_PANE_LENGTH,
                },
                first: Box::new(Self::of(&split.first)),
                second: Box::new(Self::of(&split.second)),
            },
        }
    }

    /// This with its split `split`, if it has it, at the size `to`.
    pub fn resized(mut self, split: SplitId, to: SplitSize) -> Self {
        fn resize(shape: &mut DockShape, split: SplitId, to: SplitSize) {
            let DockShape::Split {
                id,
                size,
                first,
                second,
                ..
            } = shape
            else {
                return;
            };
            match *id == split {
                true => *size = to,
                false => {
                    resize(first, split, to);
                    resize(second, split, to);
                }
            }
        }
        resize(&mut self, split, to);
        self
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
                least,
                first,
                second,
            } => {
                let available = (direction.main(area.size()) - thickness).max(0.0);
                let (first_area, handle, second_area) = divide(
                    area,
                    *direction,
                    size.first_length(available, *least),
                    thickness,
                );
                out.splitters.push(DockSplitter {
                    id: *id,
                    direction: *direction,
                    handle,
                    area,
                    size: size.shown(available, *least),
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
