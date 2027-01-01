//! A dock's layout as the nodes of its owners' layout trees and back. An instance's own dock is
//! one tree (`own_state`, `own_nodes`); the one a root shows is made of the tree of each dock
//! joined in it (`Trees`).

use std::collections::BTreeMap;

use be_lib_stable_hash::{HashMap, HashSet};
use be_sdk_api as api;
use be_sdk_api::{
    ChildId, ChildTree, DockArea, DockFree, DockLength, DockNodeId, DockNodeKind, DockNodePlace,
    DockParent, DockSide, DockStack, DockTabHold, DockTabPath, DockTreeNode,
};
use beui::dock::{
    DockGroupKind, DockLock, DockOutside, DockOutsidePlace, DockSpec, DockSpecEntry, DockSpecNode,
    DockSpecPane, DockSpecWindow, DockState, DockWindowOpening, SplitSize, TabId, is_made,
    joined_host, joined_key, joined_prefix,
};

use crate::Paths;
use crate::convert::{direction_from_api, direction_to_api, opening_from_api, opening_to_api};

/// What a node is beside a tab: each has names of its own.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Part {
    Pane,
    Split,
    Window,
    Group,
}

impl Part {
    fn prefix(self) -> &'static str {
        match self {
            Self::Pane => "pane:",
            Self::Split => "split:",
            Self::Window => "window:",
            Self::Group => "group:",
        }
    }

    fn id(self, key: &str) -> DockNodeId {
        DockNodeId::Own(format!("{}{key}", self.prefix()))
    }

    /// What its owner calls the part `id` is.
    fn name(self, id: &DockNodeId) -> String {
        match id {
            DockNodeId::Own(name) => name.strip_prefix(self.prefix()).unwrap_or(name).to_owned(),
            DockNodeId::Made(number) => format!("made:{number}"),
        }
    }
}

/// The number of a part the user made in the dock that names it, joined in no other.
fn made(key: &str) -> Option<u64> {
    let number = key.strip_prefix("made:")?;
    number.parse().ok()
}

/// The node of the tab its owner knows as `key`.
pub fn tab_node(key: &str) -> DockNodeId {
    DockNodeId::Own(format!("tab:{key}"))
}

/// The node of the locked tab the group `group` of an instance's own dock is.
pub(crate) fn group_node(group: &str, keys: &TabKeys) -> DockNodeId {
    let joined = joined_host(group).and_then(|host| keys.node(host));
    joined.unwrap_or_else(|| Part::Group.id(group))
}

/// A tree to make a layout of, with the tab it is joined in place of and the tree that is in.
struct Layer<'a> {
    nodes: Vec<&'a DockTreeNode>,
    joined: Option<(usize, TabId)>,
}

/// What the parts of the trees are called in the dock made of them.
trait Named {
    fn key(&mut self, layer: usize, part: Part, id: &DockNodeId) -> String;
    fn tab(&self, layer: usize, id: &DockNodeId) -> Option<TabId>;
}

struct Building<'a> {
    layers: &'a [Layer<'a>],
    /// The tree of the dock joined in place of each tab.
    hosts: HashMap<TabId, usize>,
    children: HashMap<(usize, &'a DockNodeId), Vec<(usize, &'a DockTreeNode)>>,
    named: &'a mut dyn Named,
    /// What each pane shows now, for one showing another owner's tab, which no tree says.
    shown: HashMap<String, DockSpecEntry>,
    /// Whether to leave out what holds nothing, as the one who shows the dock does.
    tidy: bool,
    unlocked: Vec<DockLock>,
    together: Vec<(String, f32)>,
}

fn rank(node: &DockTreeNode) -> u32 {
    match &node.place {
        DockNodePlace::Body => 0,
        DockNodePlace::At(at) => *at,
        DockNodePlace::Side(side) => u32::from(side.second),
        DockNodePlace::Free(free) => free.order,
    }
}

pub fn split_size(first: DockLength, second: DockLength) -> SplitSize {
    match (first, second) {
        (DockLength::Points(points), _) => SplitSize::First(points),
        (_, DockLength::Points(points)) => SplitSize::Second(points),
        (DockLength::Share(first), DockLength::Share(second)) => {
            let whole = first + second;
            match (whole - 1.0).abs() < 1e-5 || whole <= 0.0 {
                true => SplitSize::Fraction(first),
                false => SplitSize::Fraction(first / whole),
            }
        }
    }
}

pub fn lengths(size: SplitSize) -> (DockLength, DockLength) {
    match size {
        SplitSize::Fraction(share) => (DockLength::Share(share), DockLength::Share(1.0 - share)),
        SplitSize::First(points) => (DockLength::Points(points), DockLength::Share(1.0)),
        SplitSize::Second(points) => (DockLength::Share(1.0), DockLength::Points(points)),
    }
}

impl<'a> Building<'a> {
    fn new(
        layers: &'a [Layer<'a>],
        named: &'a mut dyn Named,
        current: Option<&DockSpec>,
        tidy: bool,
    ) -> Self {
        let there: HashSet<(usize, &DockNodeId)> = (layers.iter().enumerate())
            .flat_map(|(layer, held)| held.nodes.iter().map(move |node| (layer, &node.id)))
            .collect();
        let mut children: HashMap<_, Vec<_>> = HashMap::default();
        let mut lost: Vec<(usize, &DockTreeNode)> = Vec::new();
        for (layer, held) in layers.iter().enumerate() {
            for node in &held.nodes {
                let Some(parent) = &node.parent else {
                    continue;
                };
                let mut of = Some(layer);
                for _ in 0..parent.up {
                    of = of.and_then(|of| Some(layers[of].joined?.0));
                }
                match of.filter(|of| there.contains(&(*of, &parent.id))) {
                    Some(of) => children
                        .entry((of, &parent.id))
                        .or_default()
                        .push((layer, *node)),
                    None => lost.push((layer, *node)),
                }
            }
        }
        // What it was moved into is not there: it lies in its own dock's first pane.
        for (layer, node) in lost {
            let stacks = layers[layer].nodes.iter().filter(|held| {
                matches!(held.kind, DockNodeKind::Stack(_)) && node.parent.is_some()
            });
            if let Some(stack) = stacks.min_by_key(|held| &held.id) {
                children
                    .entry((layer, &stack.id))
                    .or_default()
                    .push((layer, node));
            }
        }
        for ((of, _), held) in &mut children {
            held.sort_by_key(|(layer, node)| (rank(node), layer.abs_diff(*of), &node.id));
        }
        let panes = current.into_iter().flat_map(crate::convert::spec_panes);
        let shown = panes
            .filter_map(|pane| Some((pane.key.clone(), pane.entries.get(pane.active)?.clone())));
        let hosts = layers.iter().enumerate();
        let hosts = hosts.filter_map(|(layer, held)| Some((held.joined?.1, layer)));
        Self {
            layers,
            hosts: hosts.collect(),
            children,
            named,
            shown: shown.collect(),
            tidy,
            unlocked: Vec::new(),
            together: Vec::new(),
        }
    }

    fn held(&self, layer: usize, id: &DockNodeId) -> Vec<(usize, &'a DockTreeNode)> {
        let held = self.children.get(&(layer, id));
        held.cloned().unwrap_or_default()
    }

    fn body(&mut self, layer: usize, id: &DockNodeId) -> Option<DockSpecNode> {
        let (layer, body) = self.held(layer, id).into_iter().next()?;
        self.part(layer, body)
    }

    /// What fills the dock whose tree `layer` is: an empty pane while all of its tabs are moved out
    /// of it.
    fn main(&mut self, layer: usize) -> Option<DockSpecNode> {
        let nodes = self.layers[layer].nodes.iter();
        let mut main = nodes
            .copied()
            .find(|node| node.parent.is_none() && node.place == DockNodePlace::Body)?;
        if let Some(built) = self.part(layer, main) {
            return Some(built);
        }
        while let DockNodeKind::Split(_) = main.kind {
            (_, main) = self.held(layer, &main.id).into_iter().next()?;
        }
        let tidy = std::mem::take(&mut self.tidy);
        let pane = self.part(layer, main);
        self.tidy = tidy;
        pane
    }

    fn part(&mut self, layer: usize, node: &'a DockTreeNode) -> Option<DockSpecNode> {
        match &node.kind {
            DockNodeKind::Stack(stack) => self.pane(layer, node, stack),
            DockNodeKind::Split(direction) => {
                let mut sides = [None, None];
                for (_, child) in self.held(layer, &node.id) {
                    if let DockNodePlace::Side(side) = &child.place {
                        let built = self.part(layer, child);
                        sides[usize::from(side.second)] = built.map(|built| (built, side.length));
                    }
                }
                match sides {
                    [Some((first, leading)), Some((second, after))] => Some(DockSpecNode::Split {
                        key: self.named.key(layer, Part::Split, &node.id),
                        direction: direction_from_api(*direction),
                        size: split_size(leading, after),
                        first: Box::new(first),
                        second: Box::new(second),
                    }),
                    [first, second] => first.or(second).map(|(only, _)| only),
                }
            }
            DockNodeKind::View(_) | DockNodeKind::Tab(_) | DockNodeKind::Window => None,
        }
    }

    fn pane(
        &mut self,
        layer: usize,
        node: &DockTreeNode,
        stack: &DockStack,
    ) -> Option<DockSpecNode> {
        let key = self.named.key(layer, Part::Pane, &node.id);
        let mut entries = Vec::new();
        let mut active = None;
        let held = self.held(layer, &node.id);
        // One closed since names no tab.
        let named = stack.active.as_ref().filter(|named| {
            held.iter()
                .any(|(of, tab)| *of == layer && tab.id == **named)
        });
        for (of, tab) in held {
            let Some(entry) = self.entry(of, tab) else {
                continue;
            };
            let shown = self
                .shown
                .get(&key)
                .is_some_and(|shown| same(shown, &entry));
            if (of == layer && named == Some(&tab.id)) || (named.is_none() && shown) {
                active = Some(entries.len());
            }
            entries.push(entry);
        }
        if entries.is_empty() && self.tidy && !stack.keep {
            return None;
        }
        let area = stack.area.as_ref().map(|area| {
            let name = self.named.key(layer, Part::Pane, &Part::Pane.id(&area.key));
            let lock = DockLock::Area(name.clone());
            if !area.locked && !self.unlocked.contains(&lock) {
                self.unlocked.push(lock);
            }
            name
        });
        Some(DockSpecNode::Pane(DockSpecPane {
            key,
            entries,
            active: active.unwrap_or(0),
            vertical: stack.vertical,
            icons_only: stack.icons_only,
            sidebar: stack.sidebar,
            keep: stack.keep,
            area,
            bare: stack.bare,
            hide_empty_bar: stack.hide_empty_bar,
            first_page_of: (stack.first_page_of.as_ref()).and_then(|of| self.named.tab(layer, of)),
        }))
    }

    fn entry(&mut self, layer: usize, node: &DockTreeNode) -> Option<DockSpecEntry> {
        let DockNodeKind::Tab(hold) = node.kind else {
            return None;
        };
        let tab = self.named.tab(layer, &node.id);
        let group = match tab {
            Some(tab) => joined_key(tab),
            None => self.named.key(layer, Part::Group, &node.id),
        };
        let root = match tab.and_then(|tab| self.hosts.get(&tab).copied()) {
            Some(joined) => self.dock(joined),
            None => self.body(layer, &node.id),
        };
        match hold {
            DockTabHold::Unlocked => self.unlocked.push(DockLock::Group(group.clone())),
            DockTabHold::Together(share) => self.together.push((group.clone(), share)),
            DockTabHold::Loose | DockTabHold::Over | DockTabHold::Locked => {}
        }
        match (root, tab) {
            (Some(root), _) => Some(DockSpecEntry::Group {
                key: group,
                kind: match hold {
                    DockTabHold::Loose | DockTabHold::Together(_) => DockGroupKind::Documents,
                    DockTabHold::Over => DockGroupKind::Pages,
                    DockTabHold::Locked | DockTabHold::Unlocked => DockGroupKind::Pinned,
                },
                root: Box::new(root),
            }),
            (None, Some(tab)) => Some(DockSpecEntry::Tab(tab)),
            (None, None) => None,
        }
    }

    /// The dock whose tree `layer` is, joined in place of a tab: none while no tab of it is known.
    fn dock(&mut self, layer: usize) -> Option<DockSpecNode> {
        let mut nodes = self.layers[layer].nodes.iter();
        nodes.find(|node| self.named.tab(layer, &node.id).is_some())?;
        self.main(layer)
    }

    fn windows(&mut self) -> Vec<DockSpecWindow> {
        let mut free: Vec<(u32, usize, &DockTreeNode, &DockFree)> = Vec::new();
        for (layer, held) in self.layers.iter().enumerate() {
            free.extend(held.nodes.iter().filter_map(|node| match &node.place {
                DockNodePlace::Free(place) => Some((place.order, layer, *node, place)),
                _ => None,
            }));
        }
        free.sort_by_key(|(order, layer, node, _)| (*order, *layer, &node.id));
        let mut windows = Vec::new();
        for (_, layer, node, place) in free {
            let root = self.body(layer, &node.id);
            if root.is_none() && self.tidy {
                continue;
            }
            windows.push(DockSpecWindow {
                key: self.named.key(layer, Part::Window, &node.id),
                opens: opening_from_api(place.opens),
                placed: place.placed.clone(),
                hidden: place.hidden,
                root,
            });
        }
        windows
    }

    fn spec(mut self) -> DockSpec {
        let main = match self.layers.is_empty() {
            true => None,
            false => self.main(0),
        };
        let windows = self.windows();
        DockSpec {
            main,
            windows,
            unlocked: self.unlocked,
            together: self.together,
            ..DockSpec::default()
        }
    }
}

/// Whether two entries are one, whatever a group of them holds.
fn same(one: &DockSpecEntry, other: &DockSpecEntry) -> bool {
    match (one, other) {
        (DockSpecEntry::Tab(one), DockSpecEntry::Tab(other)) => one == other,
        (DockSpecEntry::Group { key: one, .. }, DockSpecEntry::Group { key: other, .. }) => {
            one == other
        }
        _ => false,
    }
}

/// A tab of one of the trees.
struct OwnedTab {
    layer: usize,
    id: DockNodeId,
    /// Its body, where the one who asks names it.
    view: Option<(DockNodeId, u64)>,
}

/// Whose the parts of a dock are.
trait Owners {
    /// The tree the part `key` is a node of, if it is one of any.
    fn layer(&self, part: Part, key: &str) -> Option<usize>;
    /// The node `key` is of the tree `layer`, one it has from now on where it had none.
    fn id(&mut self, layer: usize, part: Part, key: &str) -> DockNodeId;
    fn tab(&self, tab: TabId) -> Option<OwnedTab>;
    /// The tree of the dock joined in place of `host`.
    fn joined(&self, host: TabId) -> Option<usize>;
    /// The tree the one of `layer` is joined in.
    fn outer(&self, layer: usize) -> Option<usize>;
    fn empty(&self, layer: usize, id: &DockNodeId, key: &str) -> Option<u64>;
    fn opens(&self, key: &str) -> Option<DockWindowOpening>;
}

struct Splitting<'a> {
    owners: &'a mut dyn Owners,
    unlocked: &'a [DockLock],
    together: &'a [(String, f32)],
    nodes: Vec<(usize, DockTreeNode)>,
}

impl Splitting<'_> {
    fn hold(&self, key: String, kind: DockGroupKind) -> DockTabHold {
        match kind {
            DockGroupKind::Documents => {
                let mut together = self.together.iter();
                let share = together.find(|(held, _)| *held == key);
                share.map_or(DockTabHold::Loose, |(_, share)| {
                    DockTabHold::Together(*share)
                })
            }
            DockGroupKind::Pages => DockTabHold::Over,
            DockGroupKind::Pinned if self.unlocked.contains(&DockLock::Group(key)) => {
                DockTabHold::Unlocked
            }
            DockGroupKind::Pinned => DockTabHold::Locked,
        }
    }

    /// How many docks outwards of `inner` `outer` is.
    fn up(&self, inner: usize, outer: usize) -> Option<u32> {
        let mut at = inner;
        let mut up = 0;
        while at != outer {
            at = self.owners.outer(at)?;
            up += 1;
        }
        Some(up)
    }

    /// The innermost tree whose dock both `one`'s and `other`'s are in.
    fn common(&self, one: usize, other: usize) -> usize {
        let mut at = one;
        while self.up(other, at).is_none() {
            match self.owners.outer(at) {
                Some(outer) => at = outer,
                None => return at,
            }
        }
        at
    }

    /// The trees whose tabs `node` holds, not those of a dock joined in one.
    fn owners_of(&self, node: &DockSpecNode, out: &mut Vec<usize>) {
        match node {
            DockSpecNode::Split { first, second, .. } => {
                self.owners_of(first, out);
                self.owners_of(second, out);
            }
            DockSpecNode::Pane(pane) => {
                for entry in &pane.entries {
                    match entry {
                        DockSpecEntry::Tab(tab) => {
                            out.extend(self.owners.tab(*tab).map(|tab| tab.layer));
                        }
                        DockSpecEntry::Group { key, root, .. } => {
                            let host = joined_host(key).and_then(|host| self.owners.tab(host));
                            match host {
                                Some(host) => out.push(host.layer),
                                None => self.owners_of(root, out),
                            }
                        }
                    }
                }
            }
        }
    }

    /// The tree the group or window `key`, which holds `node`, is of: the innermost with all of
    /// its tabs, and the one it was of where that is further out.
    fn owner_of(&self, part: Part, key: &str, node: &DockSpecNode) -> Option<usize> {
        let mut owners = Vec::from_iter(self.owners.layer(part, key));
        self.owners_of(node, &mut owners);
        let owners = owners.into_iter();
        owners.reduce(|one, other| self.common(one, other))
    }

    fn put(
        &mut self,
        layer: usize,
        id: DockNodeId,
        parent: Option<DockParent>,
        place: DockNodePlace,
        kind: DockNodeKind,
    ) {
        let node = DockTreeNode {
            id,
            parent,
            place,
            kind,
        };
        self.nodes.push((layer, node));
    }

    /// `node`, in the dock whose tree `layer` is.
    fn part(
        &mut self,
        node: &DockSpecNode,
        layer: usize,
        parent: Option<&DockNodeId>,
        place: DockNodePlace,
    ) {
        let parent = parent.map(|id| DockParent {
            up: 0,
            id: id.clone(),
        });
        match node {
            DockSpecNode::Split {
                key,
                direction,
                size,
                first,
                second,
            } => {
                let id = self.owners.id(layer, Part::Split, key);
                let kind = DockNodeKind::Split(direction_to_api(*direction));
                self.put(layer, id.clone(), parent, place, kind);
                let (leading, after) = lengths(*size);
                for (child, second, length) in [(first, false, leading), (second, true, after)] {
                    let side = DockNodePlace::Side(DockSide { second, length });
                    self.part(child, layer, Some(&id), side);
                }
            }
            DockSpecNode::Pane(pane) => self.pane(pane, layer, parent, place),
        }
    }

    fn pane(
        &mut self,
        pane: &DockSpecPane,
        layer: usize,
        parent: Option<DockParent>,
        place: DockNodePlace,
    ) {
        let id = self.owners.id(layer, Part::Pane, &pane.key);
        let area = pane.area.as_ref().map(|area| {
            let node = self.owners.id(layer, Part::Pane, area);
            DockArea {
                key: Part::Pane.name(&node),
                locked: !self.unlocked.contains(&DockLock::Area(area.clone())),
            }
        });
        let at = self.nodes.len();
        let stack = DockStack {
            active: None,
            vertical: pane.vertical,
            icons_only: pane.icons_only,
            sidebar: pane.sidebar,
            keep: pane.keep,
            area,
            empty: self.owners.empty(layer, &id, &pane.key),
            bare: pane.bare,
            hide_empty_bar: pane.hide_empty_bar,
            first_page_of: (pane.first_page_of)
                .and_then(|of| self.owners.tab(of))
                .filter(|of| of.layer == layer)
                .map(|of| of.id),
        };
        self.put(layer, id.clone(), parent, place, DockNodeKind::Stack(stack));
        let mut rank = 0;
        for (index, entry) in pane.entries.iter().enumerate() {
            let Some((of, tab)) = self.entry(entry, layer, &id, rank) else {
                continue;
            };
            rank += 1;
            if index == pane.active
                && of == layer
                && let DockNodeKind::Stack(stack) = &mut self.nodes[at].1.kind
            {
                stack.active = Some(tab);
            }
        }
    }

    /// `entry` in the pane `pane` of the tree `layer`, `rank`th of its tabs: the node it is, and
    /// of which tree.
    fn entry(
        &mut self,
        entry: &DockSpecEntry,
        layer: usize,
        pane: &DockNodeId,
        rank: u32,
    ) -> Option<(usize, DockNodeId)> {
        let place = DockNodePlace::At(rank);
        let within = |up| {
            Some(DockParent {
                up,
                id: pane.clone(),
            })
        };
        match entry {
            DockSpecEntry::Tab(tab) => {
                let owned = self.owners.tab(*tab)?;
                let up = self.up(owned.layer, layer)?;
                let hold = self.hold(joined_key(*tab), DockGroupKind::Pinned);
                let kind = DockNodeKind::Tab(hold);
                self.put(owned.layer, owned.id.clone(), within(up), place, kind);
                if let Some((view, shown)) = owned.view {
                    let parent = DockParent {
                        up: 0,
                        id: owned.id.clone(),
                    };
                    let kind = DockNodeKind::View(shown);
                    self.put(owned.layer, view, Some(parent), DockNodePlace::Body, kind);
                }
                Some((owned.layer, owned.id))
            }
            DockSpecEntry::Group { key, kind, root } => {
                let host = joined_host(key);
                let kind = DockNodeKind::Tab(self.hold(key.clone(), *kind));
                if let Some(inner) = host.and_then(|host| self.owners.joined(host)) {
                    let owned = self.owners.tab(host?)?;
                    let up = self.up(owned.layer, layer)?;
                    self.put(owned.layer, owned.id.clone(), within(up), place, kind);
                    self.part(root, inner, None, DockNodePlace::Body);
                    return Some((owned.layer, owned.id));
                }
                let (of, id) = match host.and_then(|host| self.owners.tab(host)) {
                    Some(owned) => (owned.layer, owned.id),
                    None => {
                        let of = self.owner_of(Part::Group, key, root).unwrap_or(layer);
                        (of, self.owners.id(of, Part::Group, key))
                    }
                };
                let up = self.up(of, layer)?;
                self.put(of, id.clone(), within(up), place, kind);
                self.part(root, of, Some(&id), DockNodePlace::Body);
                Some((of, id))
            }
        }
    }

    fn spec(&mut self, spec: &DockSpec) {
        if let Some(main) = &spec.main {
            self.part(main, 0, None, DockNodePlace::Body);
        }
        for (order, window) in spec.windows.iter().enumerate() {
            let Some(root) = &window.root else {
                continue;
            };
            let layer = self.owner_of(Part::Window, &window.key, root).unwrap_or(0);
            let id = self.owners.id(layer, Part::Window, &window.key);
            let opens = self.owners.opens(&window.key);
            let place = DockNodePlace::Free(DockFree {
                opens: opening_to_api(opens.unwrap_or(window.opens)),
                placed: window.placed.clone(),
                hidden: window.hidden,
                // One it opens now goes over the others.
                order: opens.map_or(order as u32, |_| u32::MAX),
            });
            self.put(layer, id.clone(), None, place, DockNodeKind::Window);
            self.part(root, layer, Some(&id), DockNodePlace::Body);
        }
    }
}

/// What an instance knows each tab of its own dock as, for good.
#[derive(Clone, Debug, Default)]
pub struct TabKeys {
    keys: BTreeMap<TabId, String>,
    tabs: HashMap<DockNodeId, TabId>,
}

impl FromIterator<(TabId, String)> for TabKeys {
    fn from_iter<T: IntoIterator<Item = (TabId, String)>>(tabs: T) -> Self {
        let keys: BTreeMap<TabId, String> = tabs.into_iter().collect();
        let tabs = keys.iter().map(|(tab, key)| (tab_node(key), *tab));
        Self {
            tabs: tabs.collect(),
            keys,
        }
    }
}

impl TabKeys {
    /// These tabs, and those of `was` that are gone from them.
    fn with(&self, was: &Self) -> Self {
        let all = was.keys.iter().chain(&self.keys);
        all.map(|(tab, key)| (*tab, key.clone())).collect()
    }

    pub(crate) fn node(&self, tab: TabId) -> Option<DockNodeId> {
        self.keys.get(&tab).map(|key| tab_node(key))
    }
}

struct OwnNamed<'a>(&'a TabKeys);

impl Named for OwnNamed<'_> {
    fn key(&mut self, _: usize, part: Part, id: &DockNodeId) -> String {
        part.name(id)
    }

    fn tab(&self, _: usize, id: &DockNodeId) -> Option<TabId> {
        self.0.tabs.get(id).copied()
    }
}

/// A pane of another's dock a tab was moved into, as a key none of the tab's own dock has.
fn outer_key(parent: &DockParent) -> String {
    match &parent.id {
        DockNodeId::Own(name) => format!("{}/own/{name}", parent.up),
        DockNodeId::Made(number) => format!("{}/made/{number}", parent.up),
    }
}

fn outer_parent(key: &str) -> Option<DockParent> {
    let mut parts = key.splitn(3, '/');
    let up = parts.next()?.parse().ok()?;
    let kind = parts.next()?;
    let name = parts.next()?;
    let id = match kind {
        "own" => DockNodeId::Own(name.to_owned()),
        "made" => DockNodeId::Made(name.parse().ok()?),
        _ => return None,
    };
    Some(DockParent { up, id })
}

/// The layout an instance's own tree `nodes` is, with those of its tabs that `keys` has.
pub fn own_state(nodes: &[DockTreeNode], keys: &TabKeys) -> DockState {
    if nodes.is_empty() {
        return DockState::default();
    }
    let layers = [Layer {
        nodes: nodes.iter().collect(),
        joined: None,
    }];
    // One moved into another's dock is no part of this one's.
    let away = |node: &DockTreeNode| node.parent.as_ref().filter(|parent| parent.up > 0).cloned();
    let outside = nodes.iter().filter_map(|node| {
        Some(DockOutside {
            tab: *keys.tabs.get(&node.id)?,
            place: DockOutsidePlace::Pane {
                key: outer_key(&away(node)?),
                index: rank(node) as usize,
            },
        })
    });
    let layers = layers.map(|mut layer| {
        layer.nodes.retain(|node| away(node).is_none());
        layer
    });
    let mut named = OwnNamed(keys);
    let mut spec = Building::new(&layers, &mut named, None, false).spec();
    spec.outside = outside.collect();
    DockState::from_spec(&spec)
}

struct OwnOwners<'a> {
    keys: &'a TabKeys,
    /// The nodes of the tree the user made, where not all that `made:` keys name are.
    made: Option<HashSet<u64>>,
    /// The names the tree has for parts this dock made, and those given now.
    given: HashSet<DockNodeId>,
    named: HashMap<(Part, String), DockNodeId>,
    empty: &'a dyn Fn(&str) -> Option<u64>,
    opens: &'a dyn Fn(&str) -> Option<DockWindowOpening>,
}

impl Owners for OwnOwners<'_> {
    fn layer(&self, _: Part, _: &str) -> Option<usize> {
        Some(0)
    }

    fn id(&mut self, _: usize, part: Part, key: &str) -> DockNodeId {
        match made(key) {
            Some(number) if self.made.as_ref().is_none_or(|made| made.contains(&number)) => {
                DockNodeId::Made(number)
            }
            // Only the one who shows the dock numbers what is made.
            None if !is_made(key) => part.id(key),
            _ => {
                let given = &mut self.given;
                let named = self.named.entry((part, key.to_owned()));
                let named = named.or_insert_with(|| {
                    let mut names = (1..).map(|number: u64| part.id(&format!("new:{number}")));
                    let free = names.find(|name| given.insert(name.clone()));
                    free.expect("there are more names than parts")
                });
                named.clone()
            }
        }
    }

    fn tab(&self, tab: TabId) -> Option<OwnedTab> {
        let key = self.keys.keys.get(&tab)?;
        Some(OwnedTab {
            layer: 0,
            id: tab_node(key),
            view: Some((DockNodeId::Own(format!("view:{key}")), tab.value())),
        })
    }

    fn joined(&self, _: TabId) -> Option<usize> {
        None
    }

    fn outer(&self, _: usize) -> Option<usize> {
        None
    }

    fn empty(&self, _: usize, _: &DockNodeId, key: &str) -> Option<u64> {
        (self.empty)(key)
    }

    fn opens(&self, key: &str) -> Option<DockWindowOpening> {
        (self.opens)(key)
    }
}

/// The nodes an instance's dock laid out as `state` is, to keep: with no views, which are of a run,
/// and no window hidden, as nothing may list it when the dock is laid out so again.
pub fn kept_nodes(state: &DockState, keys: &TabKeys) -> Vec<DockTreeNode> {
    let mut nodes = own_nodes(state, keys, None, &|_| None, &|_| None);
    nodes.retain(|node| !matches!(node.kind, DockNodeKind::View(_)));
    for node in &mut nodes {
        if let DockNodePlace::Free(free) = &mut node.place {
            free.hidden = false;
        }
    }
    nodes
}

/// What to put in an instance's own tree `held`, and what to take away, for its dock to be laid
/// out as `state`, one worked out of `held` (`own_state`) unless `anew`. `empty` is the view of
/// each pane while it holds no tab, and `opens` where each window it opens now goes. `was` are the
/// tabs the dock had as `held` was last worked on.
pub fn own_edit(
    held: &[DockTreeNode],
    was: &TabKeys,
    keys: &TabKeys,
    state: &DockState,
    anew: bool,
    empty: &dyn Fn(&str) -> Option<u64>,
    opens: &dyn Fn(&str) -> Option<DockWindowOpening>,
) -> (Vec<DockTreeNode>, Vec<DockNodeId>) {
    let mut put = own_nodes(state, keys, Some(held), empty, opens);
    let kept: HashSet<DockNodeId> = put.iter().map(|node| node.id.clone()).collect();
    let gone = held.iter().map(|node| &node.id);
    let gone = gone
        .filter(|id| !kept.contains(id))
        .cloned()
        .collect::<Vec<_>>();
    let held_as: HashMap<&DockNodeId, &DockTreeNode> =
        held.iter().map(|node| (&node.id, node)).collect();
    // Whether nothing of what the node was is left: not a group its last tab came out of.
    let closed = |id: &DockNodeId| {
        let left = held
            .iter()
            .filter(|node| matches!(node.kind, DockNodeKind::Tab(_)) && kept.contains(&node.id));
        let parent = |node: &&DockTreeNode| held_as.get(&node.parent.as_ref()?.id).copied();
        gone.contains(id)
            && !left.into_iter().any(|node| {
                std::iter::successors(Some(node), parent).any(|around| around.id == *id)
            })
    };
    for node in &mut put {
        // Which tab shows once the one shown is closed is for the one who shows the dock to say: it
        // knows what was shown before.
        if let DockNodeKind::Stack(stack) = &mut node.kind
            && let Some(DockNodeKind::Stack(before)) = held_as.get(&node.id).map(|held| &held.kind)
            && before.active.as_ref().is_some_and(closed)
            && stack
                .active
                .as_ref()
                .is_some_and(|tab| held_as.contains_key(tab))
        {
            stack.active = None;
        }
    }
    if !anew && !held.is_empty() {
        // What the tree says that a dock does not, such as how many tabs of others are before one
        // of its own, is no change. That a part moved is one, also where it did as the dock was
        // read: a pane left alone in its split takes the place of that.
        let empty = |key: &str| match &held_as.get(&Part::Pane.id(key))?.kind {
            DockNodeKind::Stack(stack) => stack.empty,
            _ => None,
        };
        let was = keys.with(was);
        let before = own_state(held, &was);
        let before = own_nodes(&before, &was, Some(held), &empty, &|_| None);
        let before: HashMap<&DockNodeId, &DockTreeNode> =
            before.iter().map(|node| (&node.id, node)).collect();
        put.retain(|node| {
            let stays = held_as.get(&node.id).map(|held| &held.parent) == Some(&node.parent);
            !stays || before.get(&node.id) != Some(&node)
        });
    }
    (put, gone)
}

fn own_nodes(
    state: &DockState,
    keys: &TabKeys,
    held: Option<&[DockTreeNode]>,
    empty: &dyn Fn(&str) -> Option<u64>,
    opens: &dyn Fn(&str) -> Option<DockWindowOpening>,
) -> Vec<DockTreeNode> {
    let made = held.map(|held| {
        let made = held.iter().filter_map(|node| match node.id {
            DockNodeId::Made(number) => Some(number),
            DockNodeId::Own(_) => None,
        });
        made.collect()
    });
    let held = held.unwrap_or_default();
    let mut owners = OwnOwners {
        keys,
        made,
        given: held.iter().map(|node| node.id.clone()).collect(),
        named: HashMap::default(),
        empty,
        opens,
    };
    let spec = state.spec();
    name_parts(&spec, &mut owners.given);
    let mut splitting = Splitting {
        owners: &mut owners,
        unlocked: &spec.unlocked,
        together: &spec.together,
        nodes: Vec::new(),
    };
    splitting.spec(&spec);
    for outside in &spec.outside {
        let DockOutsidePlace::Pane { key, index } = &outside.place else {
            continue;
        };
        let parent = outer_parent(key).filter(|_| !state.contains(outside.tab));
        if let Some(parent) = parent {
            let entry = DockSpecEntry::Tab(outside.tab);
            let put = splitting.entry(&entry, 0, &parent.id, *index as u32);
            let mut nodes = splitting.nodes.iter_mut();
            let tab = put.and_then(|(_, tab)| nodes.find(|(_, node)| node.id == tab));
            if let Some((_, node)) = tab {
                node.parent = Some(parent);
            }
        }
    }
    splitting.nodes.into_iter().map(|(_, node)| node).collect()
}

/// Adds what the parts of `spec` that have a name are in its tree to `named`, among them those that
/// were given one when it was last kept.
fn name_parts(spec: &DockSpec, named: &mut HashSet<DockNodeId>) {
    fn walk(node: &DockSpecNode, name: &mut dyn FnMut(Part, &str)) {
        match node {
            DockSpecNode::Split {
                key, first, second, ..
            } => {
                name(Part::Split, key);
                walk(first, name);
                walk(second, name);
            }
            DockSpecNode::Pane(pane) => {
                name(Part::Pane, &pane.key);
                for entry in &pane.entries {
                    if let DockSpecEntry::Group { key, root, .. } = entry {
                        name(Part::Group, key);
                        walk(root, name);
                    }
                }
            }
        }
    }
    let mut name = |part: Part, key: &str| {
        if !is_made(key) {
            named.insert(part.id(key));
        }
    };
    if let Some(main) = &spec.main {
        walk(main, &mut name);
    }
    for window in &spec.windows {
        name(Part::Window, &window.key);
        if let Some(root) = &window.root {
            walk(root, &mut name);
        }
    }
}

/// What the parts of the dock a root shows are in the trees of the docks joined in it.
#[derive(Default)]
pub(crate) struct Names {
    ids: HashMap<(Part, String), (u64, DockNodeId)>,
    keys: HashMap<(u64, Part, DockNodeId), String>,
}

impl Names {
    fn give(&mut self, tree: u64, part: Part, id: DockNodeId, key: String) {
        if let Some((of, was)) = self.ids.insert((part, key.clone()), (tree, id.clone())) {
            self.keys.remove(&(of, part, was));
        }
        self.keys.insert((tree, part, id), key);
    }
}

struct Joined<'a> {
    held: &'a ChildTree,
    /// The tree it is joined in, and the tab there.
    outer: Option<(usize, TabId)>,
    tabs: HashMap<DockNodeId, TabId>,
}

/// The trees of the docks a root shows as one, outermost first.
pub(crate) struct Trees<'a> {
    joined: Vec<Joined<'a>>,
    /// Where in `joined` the tree of each number is, and that of the dock each path leads to.
    numbers: HashMap<u64, usize>,
    paths: HashMap<&'a [ChildId], usize>,
    /// That of the dock joined in place of each tab.
    hosts: HashMap<TabId, usize>,
    owners: HashMap<TabId, (usize, DockNodeId)>,
    names: &'a mut Names,
}

impl<'a> Trees<'a> {
    /// `trees` as `ChildDocks::trees` has them, with the tabs `looks` describes.
    pub(crate) fn new(
        trees: &'a [ChildTree],
        looks: &api::DockDeclaration,
        paths: &mut Paths,
        names: &'a mut Names,
    ) -> Self {
        let mut joined: Vec<Joined<'_>> = Vec::new();
        let mut numbers = HashMap::default();
        let mut hosts = HashMap::default();
        let mut at_path: HashMap<&[ChildId], usize> = HashMap::default();
        for held in trees {
            let owner = &held.joined.owner;
            let outer = match owner.split_last() {
                None if joined.is_empty() => None,
                None => continue,
                Some((_, around)) => {
                    let Some(at) = at_path.get(around).copied() else {
                        continue;
                    };
                    let host = DockTabPath {
                        via: around.to_vec(),
                        tab: held.joined.tab,
                    };
                    Some((at, paths.tab(&host)))
                }
            };
            hosts.extend(outer.map(|(_, host)| (host, joined.len())));
            numbers.insert(held.joined.tree, joined.len());
            at_path.insert(owner, joined.len());
            joined.push(Joined {
                held,
                outer,
                tabs: HashMap::default(),
            });
        }
        let mut owners = HashMap::default();
        for tab in &looks.tabs {
            if let Some(at) = at_path.get(&*tab.tab.via).copied() {
                let id = paths.tab(&tab.tab);
                joined[at].tabs.insert(tab.node.clone(), id);
                owners.insert(id, (at, tab.node.clone()));
            }
        }
        Self {
            joined,
            numbers,
            paths: at_path,
            hosts,
            owners,
            names,
        }
    }

    fn tree(&self, layer: usize) -> u64 {
        self.joined[layer].held.joined.tree
    }

    /// The dock the trees make. `current` is what it is now, which says what no tree does.
    pub(crate) fn spec(&mut self, current: Option<&DockSpec>) -> DockSpec {
        let trees: Vec<&'a ChildTree> = self.joined.iter().map(|joined| joined.held).collect();
        let outer: Vec<Option<(usize, TabId)>> =
            self.joined.iter().map(|joined| joined.outer).collect();
        let layers: Vec<Layer<'_>> = (trees.iter().zip(outer))
            .map(|(held, joined)| Layer {
                nodes: held.tree.nodes().collect(),
                joined,
            })
            .collect();
        Building::new(&layers, self, current, true).spec()
    }

    /// The locked group each tab may go back into where it lies out of it.
    pub(crate) fn belongs(&mut self, looks: &api::DockDeclaration) -> Vec<(TabId, String)> {
        let mut belongs = Vec::new();
        for tab in &looks.tabs {
            let Some(at) = self.paths.get(&*tab.tab.via).copied() else {
                continue;
            };
            let Some(id) = self.joined[at].tabs.get(&tab.node).copied() else {
                continue;
            };
            let group = match &tab.within {
                Some(node) => Some(self.group(at, node)),
                None => self.joined[at].outer.map(|(_, host)| joined_key(host)),
            };
            belongs.extend(group.map(|group| (id, group)));
        }
        belongs
    }

    /// The group the node `node` of the tree `layer` is.
    fn group(&mut self, layer: usize, node: &DockNodeId) -> String {
        match self.joined[layer].tabs.get(node).copied() {
            Some(host) => joined_key(host),
            None => self.key(layer, Part::Group, node),
        }
    }

    /// What the groups are called, by their keys.
    pub(crate) fn titles(&mut self, looks: &api::DockDeclaration) -> Vec<(String, String)> {
        let mut titles = Vec::new();
        for group in &looks.groups {
            if let Some(at) = self.paths.get(&*group.via).copied() {
                titles.push((self.group(at, &group.node), group.title.clone()));
            }
        }
        titles
    }

    /// The changes that make each tree what `now` has, where the dock `was` as that said: all of
    /// a tree it says nothing of.
    pub(crate) fn changes(
        &self,
        was: &BTreeMap<u64, Vec<DockTreeNode>>,
        now: &BTreeMap<u64, Vec<DockTreeNode>>,
    ) -> Vec<(u64, Vec<DockTreeNode>, Vec<DockNodeId>)> {
        let mut changes = Vec::new();
        for joined in &self.joined {
            let tree = joined.held.joined.tree;
            let Some(nodes) = now.get(&tree) else {
                continue;
            };
            let held: Vec<&DockTreeNode> = match was.get(&tree) {
                Some(was) => was.iter().collect(),
                None => {
                    // A view is for its owner alone to say.
                    let view = |node: &&DockTreeNode| matches!(node.kind, DockNodeKind::View(_));
                    joined
                        .held
                        .tree
                        .nodes()
                        .filter(|node| !view(node))
                        .collect()
                }
            };
            let there: HashMap<&DockNodeId, &DockTreeNode> =
                held.iter().map(|node| (&node.id, *node)).collect();
            let same = |node: &&DockTreeNode| there.get(&node.id) == Some(node);
            let put: Vec<DockTreeNode> = nodes.iter().filter(|node| !same(node)).cloned().collect();
            let kept: HashSet<&DockNodeId> = nodes.iter().map(|node| &node.id).collect();
            let gone = held.iter().map(|node| &node.id);
            let mut gone: HashSet<&DockNodeId> = gone.filter(|id| !kept.contains(id)).collect();
            // What its owner left in a part goes with that, such as the empty group in place of a
            // tab that closed.
            let around = |node: &DockTreeNode| {
                let next = |id: &&DockNodeId| joined.held.tree.node(id).and_then(own_parent);
                let around = std::iter::successors(own_parent(node), next);
                around
                    .take_while(|id| !kept.contains(id))
                    .any(|id| gone.contains(id))
            };
            let left = joined
                .held
                .tree
                .nodes()
                .filter(|node| !kept.contains(&node.id));
            let left: Vec<&DockTreeNode> = left.filter(|node| around(node)).collect();
            gone.extend(left.iter().map(|node| &node.id));
            if !put.is_empty() || !gone.is_empty() {
                let gone = gone.into_iter().cloned().collect();
                changes.push((tree, put, gone));
            }
        }
        changes
    }

    /// The nodes of each tree whose tabs are all in `spec`, by its number. Of one with a tab that
    /// closed, whether the root or its owner took that away first, there is nothing to say until its
    /// owner took it out of the tree.
    pub(crate) fn split(&mut self, spec: &DockSpec) -> BTreeMap<u64, Vec<DockTreeNode>> {
        let mut tabs: HashSet<TabId> = spec.tabs().into_iter().collect();
        fn hosts(node: &DockSpecNode, out: &mut HashSet<TabId>) {
            match node {
                DockSpecNode::Split { first, second, .. } => {
                    hosts(first, out);
                    hosts(second, out);
                }
                DockSpecNode::Pane(pane) => {
                    for entry in &pane.entries {
                        if let DockSpecEntry::Group { key, root, .. } = entry {
                            out.extend(joined_host(key));
                            hosts(root, out);
                        }
                    }
                }
            }
        }
        let windows = spec
            .windows
            .iter()
            .filter_map(|window| window.root.as_ref());
        (spec.main.iter().chain(windows)).for_each(|root| hosts(root, &mut tabs));
        let there: Vec<bool> = self
            .joined
            .iter()
            .map(|joined| {
                let mut nodes = joined.held.tree.nodes();
                let whole = nodes.all(|node| {
                    // A tab has its view in the tree for as long as its owner has it there.
                    let of = match node.kind {
                        DockNodeKind::View(_) => own_parent(node),
                        _ => Some(&node.id).filter(|id| joined.tabs.contains_key(id)),
                    };
                    of.is_none_or(|of| joined.tabs.get(of).is_some_and(|tab| tabs.contains(tab)))
                });
                whole && joined.tabs.values().any(|tab| tabs.contains(tab))
            })
            .collect();
        let mut splitting = Splitting {
            owners: self,
            unlocked: &spec.unlocked,
            together: &spec.together,
            nodes: Vec::new(),
        };
        splitting.spec(spec);
        let nodes = splitting.nodes;
        let mut split: BTreeMap<u64, Vec<DockTreeNode>> = BTreeMap::new();
        for (at, _) in there.iter().enumerate().filter(|(_, there)| **there) {
            split.insert(self.tree(at), Vec::new());
        }
        for (at, node) in nodes {
            if let Some(held) = split.get_mut(&self.tree(at)) {
                held.push(node);
            }
        }
        let put: HashSet<(u64, &DockNodeId)> = (split.iter())
            .flat_map(|(tree, nodes)| nodes.iter().map(|node| (*tree, &node.id)))
            .collect();
        let gone: Vec<(Part, String)> = (self.names.ids.iter())
            .filter(|(_, (tree, id))| {
                let held = self.numbers.get(tree).map(|at| self.joined[*at].held);
                !put.contains(&(*tree, id)) && held.is_none_or(|held| held.tree.node(id).is_none())
            })
            .map(|(key, _)| key.clone())
            .collect();
        for key in gone {
            if let Some((tree, id)) = self.names.ids.remove(&key) {
                self.names.keys.remove(&(tree, key.0, id));
            }
        }
        split
    }
}

impl Named for Trees<'_> {
    fn key(&mut self, layer: usize, part: Part, id: &DockNodeId) -> String {
        let tree = self.tree(layer);
        if let Some(key) = self.names.keys.get(&(tree, part, id.clone())) {
            return key.clone();
        }
        let name = part.name(id);
        let mut key = match self.joined[layer].outer {
            Some((_, host)) => format!("{}{name}", joined_prefix(host)),
            None => name,
        };
        // The user made one of another's that is called the same.
        while self.names.ids.contains_key(&(part, key.clone())) {
            key = format!("{tree}/{key}");
        }
        self.names.give(tree, part, id.clone(), key.clone());
        key
    }

    fn tab(&self, layer: usize, id: &DockNodeId) -> Option<TabId> {
        self.joined[layer].tabs.get(id).copied()
    }
}

impl Owners for Trees<'_> {
    fn layer(&self, part: Part, key: &str) -> Option<usize> {
        let (tree, _) = self.names.ids.get(&(part, key.to_owned()))?;
        self.numbers.get(tree).copied()
    }

    fn id(&mut self, layer: usize, part: Part, key: &str) -> DockNodeId {
        let tree = self.tree(layer);
        if let Some((of, id)) = self.names.ids.get(&(part, key.to_owned()))
            && *of == tree
        {
            return id.clone();
        }
        let given = |id: &DockNodeId| {
            let parts = [Part::Pane, Part::Split, Part::Window, Part::Group];
            self.joined[layer].held.tree.node(id).is_some()
                || (parts.into_iter())
                    .any(|part| self.names.keys.contains_key(&(tree, part, id.clone())))
        };
        let from = made(key).unwrap_or(1);
        let mut free = (from..).map(DockNodeId::Made);
        let id = free.find(|id| !given(id));
        let id = id.expect("there are more numbers than parts");
        self.names.give(tree, part, id.clone(), key.to_owned());
        id
    }

    fn tab(&self, tab: TabId) -> Option<OwnedTab> {
        let (layer, id) = self.owners.get(&tab)?.clone();
        Some(OwnedTab {
            layer,
            id,
            view: None,
        })
    }

    fn joined(&self, host: TabId) -> Option<usize> {
        self.hosts.get(&host).copied()
    }

    fn outer(&self, layer: usize) -> Option<usize> {
        self.joined[layer].outer.map(|(outer, _)| outer)
    }

    fn empty(&self, layer: usize, id: &DockNodeId, _: &str) -> Option<u64> {
        match &self.joined[layer].held.tree.node(id)?.kind {
            DockNodeKind::Stack(stack) => stack.empty,
            _ => None,
        }
    }

    fn opens(&self, _: &str) -> Option<DockWindowOpening> {
        None
    }
}

fn own_parent(node: &DockTreeNode) -> Option<&DockNodeId> {
    let parent = node.parent.as_ref().filter(|parent| parent.up == 0);
    parent.map(|parent| &parent.id)
}

/// The view of the pane `key` of the dock made of `trees` while it holds no tab.
pub(crate) fn empty_of(trees: &[ChildTree], names: &Names, key: &str) -> Option<DockTabPath> {
    let (tree, id) = names.ids.get(&(Part::Pane, key.to_owned()))?;
    let held = trees.iter().find(|held| held.joined.tree == *tree)?;
    let DockNodeKind::Stack(stack) = &held.tree.node(id)?.kind else {
        return None;
    };
    Some(DockTabPath {
        via: held.joined.owner.clone(),
        tab: stack.empty?,
    })
}

/// Whether the tab `path` leads to stands aside of its document's page in the dock made of `trees`:
/// a panel beside the stage (the first bare pane) or, where there is none, in a locked pane beside
/// others, whose tabs are each a page. The same goes for each dock it is joined through.
pub(crate) fn stands_aside(trees: &[ChildTree], path: &DockTabPath) -> bool {
    let (mut via, mut view) = (&path.via[..], path.tab);
    while let Some(held) = trees.iter().find(|held| held.joined.owner == via) {
        if aside_in(&held.tree, view) {
            return true;
        }
        let Some((_, outer)) = via.split_last() else {
            break;
        };
        (via, view) = (outer, held.joined.tab);
    }
    false
}

fn aside_in(tree: &api::HeldTree, view: u64) -> bool {
    let up = |node: &DockTreeNode| {
        let parent = node.parent.as_ref().filter(|parent| parent.up == 0)?;
        tree.node(&parent.id)
    };
    let stack = |node: &DockTreeNode| match &node.kind {
        DockNodeKind::Stack(stack) => {
            // Pages laid over each other are in a bare stack too, in the tab they share.
            let over = |on: &DockTreeNode| on.kind == DockNodeKind::Tab(DockTabHold::Over);
            (!up(node).is_some_and(over)).then(|| stack.clone())
        }
        _ => None,
    };
    let is_locked = |stack: &DockStack| stack.area.as_ref().is_some_and(|area| area.locked);
    // Where a node lies from the top, by which the panes come in order.
    let place = |node: &DockTreeNode| {
        let above = std::iter::successors(Some(node), |node| up(node));
        let mut places: Vec<u32> = above
            .map(|node| match node.place {
                DockNodePlace::At(at) => at,
                DockNodePlace::Side(side) => u32::from(side.second),
                DockNodePlace::Body | DockNodePlace::Free(_) => 0,
            })
            .collect();
        places.reverse();
        places
    };
    let Some(shown) = tree
        .nodes()
        .find(|node| node.kind == DockNodeKind::View(view))
    else {
        return false;
    };
    let mut around = std::iter::successors(Some(shown), |node| up(node));
    let stacks = || tree.nodes().filter_map(|node| Some((node, stack(node)?)));
    let stages = stacks().filter(|(_, stack)| stack.bare);
    match stages.min_by_key(|(node, _)| place(node)) {
        Some((stage, _)) => around.all(|node| node.id != stage.id),
        None => {
            let locked = around.any(|node| stack(node).is_some_and(|stack| is_locked(&stack)));
            locked && stacks().any(|(_, stack)| !is_locked(&stack))
        }
    }
}
