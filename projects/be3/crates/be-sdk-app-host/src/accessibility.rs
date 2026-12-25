//! Grafting an app's accessibility tree into the host's: the app describes each screen as an
//! AccessKit tree in its own ids and coordinates (`FrameReport::description`); the host
//! shows it as a pane under its own tree, in the host's ids and placed where the screen is
//! drawn. `Graft` keeps one screen's tree and sends only what changed (`Graft::grafted`), and
//! takes the actions the host is asked for back to the app's ids and coordinates
//! (`Graft::app_request`). It knows no GUI framework: the host puts the pane under its own tree.

use be_lib_geometry::Rect;
use be_lib_stable_hash::{HashMap, HashSet};
use be_sdk_api::accesskit::{
    Action, ActionData, ActionRequest, Affine, Node, NodeId, Rect as AccessRect, Role, TreeUpdate,
};

/// A host id is `document << DOCUMENT_SHIFT | local`: each grafted screen numbers its nodes in a
/// document of its own, which the host gives it (`Graft::new`) from the same space as its own
/// documents.
pub const DOCUMENT_SHIFT: u32 = 40;

const PANE: u64 = 0;

/// How deep an app's tree may go, its root at depth 0. AccessKit's adapters filter a node by
/// recursing through its ancestors, for each node they hand a screen reader: a deeper tree
/// would cost the square of its depth, and overflow the host's stack.
pub const MAX_DEPTH: usize = 256;

/// What a graft sends the host's tree this frame (`Graft::grafted`), in the host's ids.
pub struct Grafted {
    /// The nodes that changed, the pane among them when it did.
    pub nodes: Vec<(NodeId, Node)>,
    /// The pane the app's tree hangs under, for the host to make a child of its own node.
    pub root: NodeId,
    /// The app's focused node, while its screen has the keyboard.
    pub focus: Option<NodeId>,
}

/// Where a screen's tree is drawn this frame.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placing<'a> {
    /// The pane's label: the app's name, or none for a pane that is not a window of its own
    /// (an anchored view, a dock bar).
    pub title: Option<&'a str>,
    /// The pane's bounds, where the screen shows (its rect clipped), in host coordinates.
    pub area: Rect,
    /// From the screen's coordinates, as its app lays it out, to the host's: where its origin
    /// is drawn, at its zoom and turned as it is drawn.
    pub transform: Affine,
}

/// One screen's tree, grafted into the host's: what the app has described of it, and the host
/// ids its nodes were given.
pub struct Graft {
    document: u32,
    nodes: HashMap<NodeId, Node>,
    root: Option<NodeId>,
    focus: Option<NodeId>,
    local: HashMap<NodeId, u64>,
    remote: HashMap<u64, NodeId>,
    /// Where each node but the root is.
    places: HashMap<NodeId, Place>,
    /// The text runs strictly under each node that has any.
    runs: HashMap<NodeId, Runs>,
    /// The nodes that crowd the runs under them (`Graft::crowds`).
    crowding: HashSet<NodeId>,
    /// The nodes that name each node: in a relation, a line link or a selection.
    named_by: HashMap<NodeId, HashSet<NodeId>>,
    /// What each node is sent with that other nodes decide, for those sent with any.
    rules: HashMap<NodeId, Rules>,
    next: u64,
    /// The nodes sent differently than they last were.
    changed: HashSet<NodeId>,
    /// The pane has another root under it, or none, than was sent.
    rerooted: bool,
    placed: Option<(Option<String>, Rect, Affine)>,
}

/// A node's parent, and where it is in that parent's children: those before it have lower indices.
#[derive(Clone, Copy)]
struct Place {
    parent: NodeId,
    index: usize,
}

/// How many text runs there are, and how many of them have text.
#[derive(Clone, Copy, Default, PartialEq)]
struct Runs {
    all: usize,
    with_text: usize,
}

impl Runs {
    /// `node` itself, as a run.
    fn of(node: &Node) -> Self {
        let run = node.role() == Role::TextRun;
        Self {
            all: usize::from(run),
            with_text: usize::from(run && !empty_run(node)),
        }
    }

    fn and(self, other: Self) -> Self {
        Self {
            all: self.all + other.all,
            with_text: self.with_text + other.with_text,
        }
    }

    fn without(self, other: Self) -> Self {
        Self {
            all: self.all - other.all,
            with_text: self.with_text - other.with_text,
        }
    }
}

/// What a node is sent with that depends on other nodes, so an update of those can change it.
#[derive(Clone, Copy, Default, PartialEq)]
struct Rules {
    /// It is a text run, and sent as one.
    run: bool,
    /// Its links to the next and the previous run on its line.
    next: bool,
    previous: bool,
    /// Its text selection.
    selection: bool,
    /// That it takes one.
    selectable: bool,
}

/// What an update may have changed the rules of (`Graft::settle`).
#[derive(Default)]
struct Touched {
    /// Nodes that are new or not what they were.
    nodes: HashSet<NodeId>,
    /// Nodes with other children, or the same in another order.
    relisted: Vec<NodeId>,
    /// Nodes with a parent they did not have, and whether they had another before.
    moved: HashMap<NodeId, bool>,
    /// Nodes with other runs under them.
    recounted: HashSet<NodeId>,
    /// Nodes others name whose rule, as a run, may be another.
    named: Vec<NodeId>,
}

/// The nodes `node` names: in its relations, its line links and its selection.
fn named(node: &Node) -> impl Iterator<Item = NodeId> + '_ {
    [
        node.controls(),
        node.details(),
        node.described_by(),
        node.flow_to(),
        node.labelled_by(),
        node.owns(),
        node.radio_group(),
    ]
    .into_iter()
    .flatten()
    .copied()
    .chain(
        [
            node.active_descendant(),
            node.error_message(),
            node.in_page_link_target(),
            node.member_of(),
            node.popup_for(),
            node.next_on_line(),
            node.previous_on_line(),
            node.text_selection().map(|selection| selection.anchor.node),
            node.text_selection().map(|selection| selection.focus.node),
        ]
        .into_iter()
        .flatten(),
    )
}

/// Whether `node` holds text AccessKit reads as one: a text input, a label, a document, a
/// terminal, or a node with a selection of its own or that takes one (Android walks the text of
/// such a node).
fn holds_text(node: &Node) -> bool {
    node.text_selection().is_some()
        || node.supports_action(Action::SetTextSelection)
        || matches!(
            node.role(),
            Role::TextInput
                | Role::MultilineTextInput
                | Role::SearchInput
                | Role::DateInput
                | Role::DateTimeInput
                | Role::WeekInput
                | Role::MonthInput
                | Role::TimeInput
                | Role::EmailInput
                | Role::NumberInput
                | Role::PasswordInput
                | Role::PhoneNumberInput
                | Role::UrlInput
                | Role::EditableComboBox
                | Role::SpinButton
                | Role::Label
                | Role::Document
                | Role::Terminal
        )
}

/// Whether `node` is a text run with no text.
fn empty_run(node: &Node) -> bool {
    node.role() == Role::TextRun && node.value().is_none_or(str::is_empty)
}

impl Graft {
    /// A graft that names its nodes in `document`, which the host's tree must reserve for it:
    /// no other graft and none of the host's own nodes may use it.
    pub fn new(document: u32) -> Self {
        Self {
            document,
            nodes: HashMap::default(),
            root: None,
            focus: None,
            local: HashMap::default(),
            remote: HashMap::default(),
            places: HashMap::default(),
            runs: HashMap::default(),
            crowding: HashSet::default(),
            named_by: HashMap::default(),
            rules: HashMap::default(),
            next: PANE + 1,
            changed: HashSet::default(),
            rerooted: false,
            placed: None,
        }
    }

    /// The document its host ids are in, by which the host routes an action back to it.
    pub fn document(&self) -> u32 {
        self.document
    }

    /// Forgets the app's tree, as one too deep to take is (`InvalidTree::TooDeep`): the pane
    /// stays, empty, until the app describes the screen again. Host ids are not reused, so one
    /// a forgotten node had never names a node described after.
    pub(crate) fn forget_tree(&mut self) {
        self.nodes.clear();
        self.local.clear();
        self.remote.clear();
        self.places.clear();
        self.runs.clear();
        self.crowding.clear();
        self.named_by.clear();
        self.rules.clear();
        self.root = None;
        self.focus = None;
        self.changed.clear();
        self.rerooted = true;
    }

    /// Takes the app's update to its tree, sent with its frame report, once it checked it
    /// (`InvalidTree`): an update that would not leave a tree, or that holds what AccessKit's
    /// consumer would panic on, is refused whole, and the graft keeps the tree it had. The check
    /// costs the update's size plus, for each child it gives a new parent, the walk up from that
    /// parent, which stops at a node already walked this update. What an update cuts off from
    /// the root is let go, as AccessKit lets it go. A selection and line links, which depend on
    /// other nodes, are decided once it is taken (`Rules`), for the nodes whose it can have
    /// changed: taking an update costs what it holds and moves, not what the tree does. A tree
    /// deeper than `MAX_DEPTH` is found then too, so the graft lets go of all of it
    /// (`InvalidTree::TooDeep`).
    ///
    /// The nodes in `kept` come without what the graft holds of them
    /// (`Description::kept`): their children, or their value before the edits it lists. One
    /// the update does not define or the graft does not hold, or an edit that does not fit
    /// the value, is refused.
    pub fn update(
        &mut self,
        mut update: TreeUpdate,
        kept: &[be_sdk_api::accessibility::KeptNode],
    ) -> Result<(), InvalidTree> {
        if !kept.is_empty() {
            let at: HashMap<NodeId, usize> = update
                .nodes
                .iter()
                .enumerate()
                .map(|(at, (id, _))| (*id, at))
                .collect();
            for kept in kept {
                let id = NodeId(kept.node);
                let (Some(at), Some(held)) = (at.get(&id), self.nodes.get(&id)) else {
                    return Err(InvalidTree::KeptUnknown(id));
                };
                if !kept.restore(held, &mut update.nodes[*at].1) {
                    return Err(InvalidTree::KeptUnknown(id));
                }
            }
        }
        let root = self.check(&update)?;
        let mut touched = Touched::default();
        // Nodes the update took from their parent, let go of with what is under them.
        let mut detached = Vec::new();
        if self.root != Some(root) {
            detached.extend(self.root);
            touched.nodes.extend(self.root);
            touched.nodes.insert(root);
            touched.named.extend(self.root);
            touched.named.push(root);
            self.changed.insert(root);
            self.changed.extend(self.root);
            self.root = Some(root);
            self.rerooted = true;
        }
        // Every node the update defines claims its children, one it sends unchanged too: the
        // tree it leaves is the one `check` looked at.
        let claims: Vec<(NodeId, Place)> = update
            .nodes
            .iter()
            .flat_map(|(id, node)| {
                node.children()
                    .iter()
                    .enumerate()
                    .map(|(index, child)| (*child, Place { parent: *id, index }))
            })
            .collect();
        let claimed: HashSet<NodeId> = claims.iter().map(|(child, _)| *child).collect();
        for (id, node) in update.nodes {
            let old = self.nodes.get(&id);
            if old == Some(&node) {
                continue;
            }
            match old {
                Some(old) => {
                    if old.children() != node.children() {
                        touched.relisted.push(id);
                        detached.extend(
                            old.children()
                                .iter()
                                .filter(|child| {
                                    !claimed.contains(child) && self.parent(**child) == Some(id)
                                })
                                .copied(),
                        );
                    }
                    if old.role() != node.role() || empty_run(old) != empty_run(&node) {
                        touched.named.push(id);
                    }
                    let (was, is) = (Runs::of(old), Runs::of(&node));
                    if was != is {
                        self.recount(id, was, is, &mut touched);
                    }
                }
                // What names it is sent naming it.
                None => self
                    .changed
                    .extend(self.named_by.get(&id).into_iter().flatten()),
            }
            self.name(id, Some(&node));
            touched.nodes.insert(id);
            self.changed.insert(id);
            self.nodes.insert(id, node);
        }
        for child in &detached {
            self.detach(*child, &mut touched);
        }
        // All that move are taken from where they were before any is put where it goes: a node
        // may go under one that was under it.
        for (child, place) in &claims {
            match self.places.get_mut(child) {
                Some(held) if held.parent == place.parent => held.index = place.index,
                held => {
                    // Either may list the child as it did, and be sent with it or without.
                    let held = held.map(|held| held.parent);
                    self.changed.extend(held);
                    self.changed.insert(place.parent);
                    self.detach(*child, &mut touched);
                    touched.moved.insert(*child, held.is_some());
                }
            }
        }
        // An app describes a node before those under it, so backwards a node is counted under
        // those above it once, with all its own under it.
        for (child, place) in claims.into_iter().rev() {
            if !self.places.contains_key(&child) {
                self.places.insert(child, place);
                let under = self.runs_with(child);
                self.recount(child, Runs::default(), under, &mut touched);
            }
        }
        self.focus = Some(update.focus);
        self.let_go(detached, &mut touched);
        let settled = self.settle(touched);
        if settled.is_err() {
            // Known only once taken: a graft that went too deep lets go of the whole tree, an
            // empty pane, as the app is stopped for it.
            self.forget_tree();
        }
        debug_assert!(
            self.holds_only_its_tree(),
            "a graft holds the nodes its root reaches, and those only"
        );
        settled
    }

    fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.places.get(&id).map(|place| place.parent)
    }

    /// The nodes above `id`, its parent first.
    fn above(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        std::iter::successors(self.parent(id), |above| self.parent(*above))
    }

    /// The children `id` is sent with: those it lists that no other node claimed since.
    fn children(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.nodes[&id]
            .children()
            .iter()
            .copied()
            .filter(move |child| self.parent(*child) == Some(id))
    }

    fn runs_under(&self, id: NodeId) -> Runs {
        self.runs.get(&id).copied().unwrap_or_default()
    }

    /// The runs at and under `id`.
    fn runs_with(&self, id: NodeId) -> Runs {
        self.nodes
            .get(&id)
            .map(Runs::of)
            .unwrap_or_default()
            .and(self.runs_under(id))
    }

    /// Counts `is` where `was` was counted, at every node above `id`.
    fn recount(&mut self, id: NodeId, was: Runs, is: Runs, touched: &mut Touched) {
        if was == is {
            return;
        }
        let mut above = self.parent(id);
        while let Some(at) = above {
            let runs = self.runs.entry(at).or_default();
            *runs = runs.without(was).and(is);
            touched.recounted.insert(at);
            above = self.parent(at);
        }
    }

    /// Takes `id` from its parent.
    fn detach(&mut self, id: NodeId, touched: &mut Touched) {
        self.recount(id, self.runs_with(id), Runs::default(), touched);
        self.places.remove(&id);
    }

    /// Notes what `node`, held as `id` from now on, names, in place of what the node held did.
    fn name(&mut self, id: NodeId, node: Option<&Node>) {
        for name in self.nodes.get(&id).into_iter().flat_map(named) {
            if let Some(by) = self.named_by.get_mut(&name) {
                by.remove(&id);
                if by.is_empty() {
                    self.named_by.remove(&name);
                }
            }
        }
        for name in node.into_iter().flat_map(named) {
            self.named_by.entry(name).or_default().insert(id);
        }
    }

    /// Whether the runs with no text under `id` are sent as none: AccessKit steps over runs
    /// without a bound, and never past one that is empty, so a run with no text is one only as
    /// the one run of every node above it that holds text.
    fn crowds(&self, id: NodeId) -> bool {
        self.runs_under(id).all > 1 && holds_text(&self.nodes[&id])
    }

    /// Whether `id` is a text run, and sent as one. The app's root is sent as a container.
    fn is_run(&self, id: NodeId) -> bool {
        Some(id) != self.root
            && self.nodes.get(&id).is_some_and(|node| {
                node.role() == Role::TextRun && (!empty_run(node) || !self.is_crowded(id))
            })
    }

    fn is_crowded(&self, id: NodeId) -> bool {
        self.above(id).any(|above| self.crowding.contains(&above))
    }

    /// Where under `holder` the node `id` is: the index of the child of `holder` it is at or
    /// under, if it is under it.
    fn index_under(&self, id: NodeId, holder: NodeId) -> Option<usize> {
        let place = self.places.get(&id)?;
        std::iter::successors(Some(place), |place| self.places.get(&place.parent))
            .find(|place| place.parent == holder)
            .map(|place| place.index)
    }

    fn rules_of(&self, id: NodeId) -> Rules {
        let node = &self.nodes[&id];
        // A line link names a text run onwards in the tree (back, for the one before), under
        // the node that holds the run it links from: following links ends, as AccessKit walks
        // them to a line's ends without a bound, and stays in that node's text, as it expects.
        let runs_on = |to: Option<NodeId>, onwards: fn(&usize, &usize) -> bool| {
            to.is_some_and(|to| {
                self.is_run(to)
                    && self.places.get(&id).is_some_and(|place| {
                        self.index_under(to, place.parent)
                            .is_some_and(|index| onwards(&index, &place.index))
                    })
            })
        };
        // A selection's ends are text runs under the node that holds it, or AccessKit panics
        // reading it.
        let own = |end: NodeId| self.is_run(end) && self.index_under(end, id).is_some();
        // Android walks the text of a node that says it takes a selection, reading its first
        // run: only a node with runs under it says so.
        let selectable = node.supports_action(Action::SetTextSelection) && {
            let runs = self.runs_under(id);
            runs.with_text > 0 || (runs.all == 1 && !self.is_crowded(id))
        };
        Rules {
            run: self.is_run(id),
            next: runs_on(node.next_on_line(), usize::gt),
            previous: runs_on(node.previous_on_line(), usize::lt),
            selection: node
                .text_selection()
                .is_some_and(|held| own(held.anchor.node) && own(held.focus.node)),
            selectable,
        }
    }

    /// Works out again the rules (`Rules`) that `touched` can have changed, and gives the runs
    /// that moved new host ids. Fails if a node it moved is too deep.
    fn settle(&mut self, touched: Touched) -> Result<(), InvalidTree> {
        let Touched {
            nodes,
            relisted,
            moved,
            recounted,
            named,
        } = touched;
        let mut check: HashSet<NodeId> = HashSet::default();
        let mut named: HashSet<NodeId> = named.into_iter().collect();
        for id in recounted.union(&nodes) {
            if !self.nodes.contains_key(id) || self.crowds(*id) == self.crowding.contains(id) {
                continue;
            }
            if !self.crowding.remove(id) {
                self.crowding.insert(*id);
            }
            for run in self.empty_runs_under(*id) {
                check.insert(run);
                check.extend(self.above(run));
                named.insert(run);
            }
        }
        for id in relisted {
            if self.nodes.contains_key(&id) {
                check.extend(self.children(id).filter(|child| {
                    let node = &self.nodes[child];
                    node.next_on_line().is_some() || node.previous_on_line().is_some()
                }));
            }
        }
        // Everything under a node that moved is walked once, from the topmost that did.
        let mut pending: Vec<(NodeId, usize, bool)> = moved
            .keys()
            .filter(|id| {
                self.parent(**id)
                    .is_some_and(|parent| !moved.contains_key(&parent))
            })
            .map(|id| (*id, self.above(*id).count(), false))
            .collect();
        while let Some((id, depth, renumbered)) = pending.pop() {
            if depth > MAX_DEPTH {
                return Err(InvalidTree::TooDeep { limit: MAX_DEPTH });
            }
            check.insert(id);
            named.insert(id);
            // A screen reader may hold a range over runs it read (Windows' UI Automation does),
            // which AccessKit takes back while its ends are still runs, wherever they now are:
            // moved under another parent, the runs under a node are new nodes to it.
            let renumbered = renumbered || moved.get(&id).copied().unwrap_or(false);
            if renumbered
                && self.nodes[&id].role() == Role::TextRun
                && let Some(local) = self.local.remove(&id)
            {
                self.remote.remove(&local);
                self.changed.insert(id);
                self.changed.extend(self.parent(id));
                self.changed
                    .extend(self.named_by.get(&id).into_iter().flatten());
            }
            pending.extend(
                self.children(id)
                    .map(|child| (child, depth + 1, renumbered)),
            );
        }
        check.extend(nodes);
        check.extend(recounted);
        for id in named {
            check.extend(self.named_by.get(&id).into_iter().flatten());
        }
        for id in check {
            if !self.nodes.contains_key(&id) {
                continue;
            }
            let rules = self.rules_of(id);
            let held = match rules == Rules::default() {
                true => self.rules.remove(&id),
                false => self.rules.insert(id, rules),
            };
            if held.unwrap_or_default() != rules {
                self.changed.insert(id);
            }
        }
        Ok(())
    }

    /// The text runs with no text under `id`, found by the nodes that have one under them.
    fn empty_runs_under(&self, id: NodeId) -> Vec<NodeId> {
        let mut found = Vec::new();
        let mut pending = vec![id];
        while let Some(id) = pending.pop() {
            for child in self.children(id) {
                if empty_run(&self.nodes[&child]) {
                    found.push(child);
                }
                let runs = self.runs_under(child);
                if runs.all > runs.with_text {
                    pending.push(child);
                }
            }
        }
        found
    }

    /// Whether the nodes it holds are those its root reaches through `places`, once each.
    fn holds_only_its_tree(&self) -> bool {
        let Some(root) = self.root.filter(|root| self.nodes.contains_key(root)) else {
            return self.nodes.is_empty();
        };
        let mut reached = HashSet::default();
        let mut pending = vec![root];
        while let Some(id) = pending.pop() {
            if !reached.insert(id) {
                return false;
            }
            pending.extend(self.children(id));
        }
        reached.len() == self.nodes.len()
    }

    /// Checks `update` against the tree the graft holds, and says the root it leaves.
    fn check(&self, update: &TreeUpdate) -> Result<NodeId, InvalidTree> {
        let root = update
            .tree
            .as_ref()
            .map(|tree| tree.root)
            .or(self.root)
            .ok_or(InvalidTree::NoRoot)?;
        let mut defined: HashMap<NodeId, &Node> = HashMap::default();
        for (id, node) in &update.nodes {
            if defined.insert(*id, node).is_some() {
                return Err(InvalidTree::DefinedTwice(*id));
            }
        }
        // Each child's parent once the update is taken, as the update says it.
        let mut claimed: HashMap<NodeId, NodeId> = HashMap::default();
        for (id, node) in &update.nodes {
            for child in node.children() {
                if *child == root {
                    return Err(InvalidTree::RootIsAChild { parent: *id });
                }
                if let Some(other) = claimed.insert(*child, *id) {
                    return Err(InvalidTree::TwoParents {
                        child: *child,
                        parents: [other, *id],
                    });
                }
                // A parent the update leaves as it is may still list it: as AccessKit does,
                // the update's parent is its parent from now on, and the other's list leaves it
                // out (`translate`).
            }
        }
        let after = After {
            graft: self,
            defined: &defined,
            claimed: &claimed,
            root,
        };
        if !after.defines(root) {
            return Err(InvalidTree::NoRoot);
        }
        for (child, parent) in &claimed {
            if !after.defines(*child) {
                return Err(InvalidTree::UnknownChild {
                    parent: *parent,
                    child: *child,
                });
            }
        }
        for id in defined.keys() {
            if *id != root && after.parent(*id).is_none() {
                return Err(InvalidTree::Unlisted(*id));
            }
        }
        if let Some(parent) = after.parent(root) {
            return Err(InvalidTree::RootIsAChild { parent });
        }
        let mut climbed = Climbed::default();
        // A cycle has an edge the update made: from each child it gives a new parent, the way up
        // reaches the root, or a node the update cuts off, or the child again.
        for (parent, node) in &update.nodes {
            for child in node.children() {
                if self.parent(*child) != Some(*parent) {
                    after.climb(*parent, Some(*child), &mut climbed)?;
                }
            }
        }
        if !after.in_tree(update.focus, &mut climbed)? {
            return Err(InvalidTree::Focus(update.focus));
        }
        for (id, node) in &update.nodes {
            check_text(*id, node)?;
        }
        Ok(root)
    }

    /// Lets go of `detached`, which an update cut off from the root, and everything under it.
    fn let_go(&mut self, mut detached: Vec<NodeId>, touched: &mut Touched) {
        while let Some(id) = detached.pop() {
            if Some(id) == self.root || self.places.contains_key(&id) {
                continue;
            }
            self.name(id, None);
            let Some(node) = self.nodes.remove(&id) else {
                continue;
            };
            self.changed.remove(&id);
            self.runs.remove(&id);
            self.crowding.remove(&id);
            self.rules.remove(&id);
            // What names it is sent without it.
            self.changed
                .extend(self.named_by.get(&id).into_iter().flatten());
            touched.named.push(id);
            if let Some(local) = self.local.remove(&id) {
                self.remote.remove(&local);
            }
            for child in node.children() {
                if self.parent(*child) == Some(id) {
                    self.places.remove(child);
                    detached.push(*child);
                }
            }
        }
    }

    /// What to send the host's tree for the screen placed at `placing`: everything when `full`
    /// (the host's tree does not have it), else what changed and, if the screen moved, the pane
    /// and the app's root. Its focus counts only while
    /// the screen has the keyboard (`focused`).
    pub fn grafted(&mut self, placing: Placing, focused: bool, full: bool) -> Grafted {
        let Placing {
            title,
            area,
            transform,
        } = placing;
        let placed = (title.map(str::to_owned), area, transform);
        let moved = self.placed.as_ref() != Some(&placed);
        self.placed = Some(placed);
        let rerooted = std::mem::take(&mut self.rerooted);
        let root = self.root.filter(|root| self.nodes.contains_key(root));
        let mut nodes = Vec::new();
        if full || moved || rerooted {
            let mut pane = match title {
                Some(title) => {
                    let mut pane = Node::new(Role::Pane);
                    pane.set_label(title);
                    pane
                }
                None => Node::new(Role::GenericContainer),
            };
            pane.set_bounds(bounds(area));
            if let Some(root) = root {
                pane.set_children(vec![self.host(root)]);
            }
            nodes.push((self.host_id(PANE), pane));
        }
        let mut changed = std::mem::take(&mut self.changed);
        if moved {
            changed.extend(root);
        }
        let mut sent: Vec<NodeId> = match full {
            true => self.nodes.keys().copied().collect(),
            false => changed
                .into_iter()
                .filter(|id| self.nodes.contains_key(id))
                .collect(),
        };
        sent.sort_unstable_by_key(|id| id.0);
        for id in sent {
            let node = self.translate(id, transform);
            nodes.push((self.host(id), node));
        }
        let focus = self
            .focus
            .filter(|focus| focused && Some(*focus) != root && self.nodes.contains_key(focus))
            .map(|focus| self.host(focus));
        Grafted {
            nodes,
            root: self.host_id(PANE),
            focus,
        }
    }

    /// Whether the app described the screen yet (`update`): until it does, there is nothing
    /// to graft but an empty pane.
    pub fn described(&self) -> bool {
        !self.nodes.is_empty()
    }

    /// Whether it was grafted yet (`grafted`): until it is, the tree it is grafted into has
    /// none of its nodes, so its first grafting sends them all.
    pub fn grafted_yet(&self) -> bool {
        self.placed.is_some()
    }

    /// The app's id for a node of the host's, if it is one of this graft's: the pane stands
    /// for the app's root.
    pub fn app_node(&self, id: NodeId) -> Option<NodeId> {
        if id.0 >> DOCUMENT_SHIFT != u64::from(self.document) {
            return None;
        }
        match id.0 & ((1 << DOCUMENT_SHIFT) - 1) {
            PANE => self.root,
            local => self.remote.get(&local).copied(),
        }
    }

    /// An action the host was asked for on one of this graft's nodes, in the app's terms: its
    /// target and the ends of a text selection in the app's ids, and a point to scroll to
    /// (`ScrollToPoint`, in the host tree's coordinates) where the app's tree has it, undoing
    /// where `grafted` last placed the screen. A scroll offset is in the target's own
    /// coordinates, which grafting leaves as they are. None for one on a node it doesn't hold.
    pub fn app_request(&self, mut request: ActionRequest) -> Option<ActionRequest> {
        request.target_node = self.app_node(request.target_node)?;
        request.data = match request.data {
            Some(ActionData::SetTextSelection(mut selection)) => {
                selection.anchor.node = self.app_node(selection.anchor.node)?;
                selection.focus.node = self.app_node(selection.focus.node)?;
                Some(ActionData::SetTextSelection(selection))
            }
            Some(ActionData::ScrollToPoint(point)) => {
                let placed = self
                    .placed
                    .as_ref()
                    .map_or(Affine::IDENTITY, |(_, _, transform)| *transform);
                Some(ActionData::ScrollToPoint(placed.inverse() * point))
            }
            data => data,
        };
        Some(request)
    }

    fn translate(&mut self, id: NodeId, placed: Affine) -> Node {
        let mut node = self.nodes[&id].clone();
        let rules = self.rules.get(&id).copied().unwrap_or_default();
        let children: Vec<NodeId> = self.children(id).collect();
        node.set_children(
            children
                .into_iter()
                .map(|child| self.host(child))
                .collect::<Vec<_>>(),
        );
        macro_rules! relations {
            ($($getter:ident $setter:ident $clearer:ident),*) => {$(
                let related: Vec<NodeId> = node
                    .$getter()
                    .iter()
                    .filter(|related| self.nodes.contains_key(related))
                    .copied()
                    .collect();
                match related.is_empty() {
                    true => node.$clearer(),
                    false => node.$setter(
                        related.into_iter().map(|related| self.host(related)).collect::<Vec<_>>(),
                    ),
                }
            )*};
        }
        relations!(
            controls set_controls clear_controls,
            details set_details clear_details,
            described_by set_described_by clear_described_by,
            flow_to set_flow_to clear_flow_to,
            labelled_by set_labelled_by clear_labelled_by,
            owns set_owns clear_owns,
            radio_group set_radio_group clear_radio_group
        );
        macro_rules! relation {
            ($($getter:ident $setter:ident $clearer:ident),*) => {$(
                match node.$getter().filter(|related| self.nodes.contains_key(related)) {
                    Some(related) => {
                        let related = self.host(related);
                        node.$setter(related);
                    }
                    None => node.$clearer(),
                }
            )*};
        }
        relation!(
            active_descendant set_active_descendant clear_active_descendant,
            error_message set_error_message clear_error_message,
            in_page_link_target set_in_page_link_target clear_in_page_link_target,
            member_of set_member_of clear_member_of,
            popup_for set_popup_for clear_popup_for
        );
        match node.next_on_line().filter(|_| rules.next) {
            Some(next) => {
                let next = self.host(next);
                node.set_next_on_line(next);
            }
            None => node.clear_next_on_line(),
        }
        match node.previous_on_line().filter(|_| rules.previous) {
            Some(previous) => {
                let previous = self.host(previous);
                node.set_previous_on_line(previous);
            }
            None => node.clear_previous_on_line(),
        }
        match node.text_selection().copied().filter(|_| rules.selection) {
            Some(mut selection) => {
                selection.anchor.node = self.host(selection.anchor.node);
                selection.focus.node = self.host(selection.focus.node);
                node.set_text_selection(selection);
            }
            None => node.clear_text_selection(),
        }
        // A run with no text that is not one is sent as a container.
        if node.role() == Role::TextRun && !rules.run {
            node.set_role(Role::GenericContainer);
        }
        if !rules.selectable {
            node.remove_action(Action::SetTextSelection);
        }
        node.remove_child_action(Action::SetTextSelection);
        node.clear_tree_id();
        if Some(id) == self.root {
            let local = node.transform().copied().unwrap_or(Affine::IDENTITY);
            node.set_transform(placed * local);
            node.set_role(Role::GenericContainer);
            node.clear_label();
        }
        node
    }

    fn host(&mut self, id: NodeId) -> NodeId {
        let local = match self.local.get(&id) {
            Some(local) => *local,
            None => {
                let local = self.next;
                self.next += 1;
                self.local.insert(id, local);
                self.remote.insert(local, id);
                local
            }
        };
        self.host_id(local)
    }

    fn host_id(&self, local: u64) -> NodeId {
        NodeId((u64::from(self.document) << DOCUMENT_SHIFT) | local)
    }
}

/// Why an app's update to its tree was refused (`Graft::update`): it would not leave a tree, or
/// holds what AccessKit's consumer panics on. Ids are the app's.
#[derive(Clone, Debug, PartialEq)]
pub enum InvalidTree {
    /// No root: the first update names none, or the node it names is not defined.
    NoRoot,
    /// The update defines a node twice.
    DefinedTwice(NodeId),
    /// The root is listed as a node's child.
    RootIsAChild { parent: NodeId },
    /// A node is listed as a child twice in one update, by one parent or by two.
    TwoParents { child: NodeId, parents: [NodeId; 2] },
    /// A node is listed as a child that neither the update nor the tree defines.
    UnknownChild { parent: NodeId, child: NodeId },
    /// The update defines a node, not its root, that no node lists as a child.
    Unlisted(NodeId),
    /// A node that is its own ancestor.
    Cycle(NodeId),
    /// A focus that is not a node of the tree.
    Focus(NodeId),
    /// A tree deeper than `MAX_DEPTH`. Found only once the update is taken, so the graft lets go
    /// of the whole tree.
    TooDeep { limit: usize },
    /// A node whose text AccessKit cannot read.
    Text { node: NodeId, problem: &'static str },
    /// A node sent to keep what the graft holds of it that the update does not define, the
    /// graft does not hold, or whose value edit does not fit.
    KeptUnknown(NodeId),
}

impl std::fmt::Display for InvalidTree {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoRoot => write!(f, "it names no root, or a root it does not define"),
            Self::DefinedTwice(id) => write!(f, "it defines node {} twice", id.0),
            Self::RootIsAChild { parent } => {
                write!(f, "it lists its root as a child of node {}", parent.0)
            }
            Self::TwoParents { child, parents } if parents[0] == parents[1] => write!(
                f,
                "node {} lists node {} as a child twice",
                parents[0].0, child.0
            ),
            Self::TwoParents { child, parents } => write!(
                f,
                "nodes {} and {} both list node {} as a child",
                parents[0].0, parents[1].0, child.0
            ),
            Self::UnknownChild { parent, child } => write!(
                f,
                "node {} lists node {} as a child, which it never defines",
                parent.0, child.0
            ),
            Self::Unlisted(id) => write!(f, "no node lists node {} as a child", id.0),
            Self::Cycle(id) => write!(f, "node {} is its own ancestor", id.0),
            Self::Focus(id) => write!(f, "it focuses node {}, which is not in its tree", id.0),
            Self::Text { node, problem } => write!(f, "node {} {problem}", node.0),
            Self::KeptUnknown(id) => write!(
                f,
                "it keeps what it described of node {}, which the host does not hold so",
                id.0
            ),
            Self::TooDeep { limit } => {
                write!(f, "it nests nodes more than {limit} deep")
            }
        }
    }
}

impl std::error::Error for InvalidTree {}

/// The tree as it would be once an update is taken, for `Graft::check`: the update's nodes over
/// the graft's.
struct After<'a> {
    graft: &'a Graft,
    defined: &'a HashMap<NodeId, &'a Node>,
    claimed: &'a HashMap<NodeId, NodeId>,
    root: NodeId,
}

/// What `After::climb` found of the nodes it passed: those under the root, and those cut off.
#[derive(Default)]
struct Climbed {
    rooted: HashSet<NodeId>,
    cut: HashSet<NodeId>,
}

impl After<'_> {
    fn node(&self, id: NodeId) -> Option<&Node> {
        self.defined
            .get(&id)
            .copied()
            .or_else(|| self.graft.nodes.get(&id))
    }

    fn defines(&self, id: NodeId) -> bool {
        self.node(id).is_some()
    }

    fn parent(&self, id: NodeId) -> Option<NodeId> {
        if let Some(parent) = self.claimed.get(&id) {
            return Some(*parent);
        }
        // A parent the update redefines without it lets it go.
        self.graft
            .parent(id)
            .filter(|parent| !self.defined.contains_key(parent))
    }

    /// Walks up from `from`: whether it reaches the root, or false where the way up ends
    /// elsewhere (a node the update cuts off). Reaching `cycle` again, or any node twice, is a
    /// cycle.
    fn climb(
        &self,
        from: NodeId,
        cycle: Option<NodeId>,
        climbed: &mut Climbed,
    ) -> Result<bool, InvalidTree> {
        let mut path = Vec::new();
        let mut on_path = HashSet::default();
        let mut at = from;
        let reached = loop {
            if Some(at) == cycle || !on_path.insert(at) {
                return Err(InvalidTree::Cycle(at));
            }
            if at == self.root || climbed.rooted.contains(&at) {
                break true;
            }
            if climbed.cut.contains(&at) {
                break false;
            }
            path.push(at);
            match self.parent(at) {
                Some(parent) => at = parent,
                None => break false,
            }
        };
        match reached {
            true => climbed.rooted.extend(path),
            false => climbed.cut.extend(path),
        }
        Ok(reached)
    }

    /// Whether `id` is a node of the tree: defined, and under the root.
    fn in_tree(&self, id: NodeId, climbed: &mut Climbed) -> Result<bool, InvalidTree> {
        if !self.defines(id) {
            return Ok(false);
        }
        self.climb(id, None, climbed)
    }
}

/// Checks what AccessKit's consumer reads of a node's text without checking it: a text run's
/// value and the lengths and offsets that index it. A selection and line links, which depend on
/// other nodes, are decided once the update is taken (`Rules`).
fn check_text(id: NodeId, node: &Node) -> Result<(), InvalidTree> {
    let bad = |problem| Err(InvalidTree::Text { node: id, problem });
    if node.role() == Role::TextRun {
        // AccessKit reads a run's text from the run alone and never looks under it.
        if !node.children().is_empty() {
            return bad("is a text run with children");
        }
        let Some(value) = node.value() else {
            return bad("is a text run without a value");
        };
        let lengths = node.character_lengths();
        let mut end = 0usize;
        for length in lengths {
            end += usize::from(*length);
            if !value.is_char_boundary(end) {
                return bad("has character lengths that do not fall on its value's characters");
            }
        }
        if end != value.len() {
            return bad("has character lengths that do not add up to its value");
        }
        let starts = node.word_starts();
        if starts.windows(2).any(|pair| pair[0] >= pair[1])
            || starts
                .last()
                .is_some_and(|last| usize::from(*last) >= lengths.len())
        {
            return bad("has word starts out of order or past its characters");
        }
        if node
            .character_positions()
            .is_some_and(|positions| positions.len() != lengths.len())
            || node
                .character_widths()
                .is_some_and(|widths| widths.len() != lengths.len())
        {
            return bad("has character positions or widths that are not one a character");
        }
    }
    Ok(())
}

fn bounds(rect: Rect) -> AccessRect {
    AccessRect::new(
        rect.min.x.into(),
        rect.min.y.into(),
        rect.max.x.into(),
        rect.max.y.into(),
    )
}

#[cfg(test)]
mod tests;
