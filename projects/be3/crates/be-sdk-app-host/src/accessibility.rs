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
    parents: HashMap<NodeId, NodeId>,
    /// Nodes an update took from their parent, let go of unless another took them.
    detached: Vec<NodeId>,
    next: u64,
    changed: HashSet<NodeId>,
    restructured: bool,
    /// The tree's order and its runs, while its shape holds (`order`).
    order: Option<Order>,
    placed: Option<(Option<String>, Rect, Affine)>,
}

/// The tree as sent, worked out once a shape (`Graft::order`): each node's index in preorder and
/// the last index under it, by which a text selection's ends are known to be its own runs and a
/// line link to point onwards; which nodes are sent as text runs; and how many of those come
/// before each index, by which the runs under a node are counted.
#[derive(Default)]
struct Order {
    places: HashMap<NodeId, (u32, u32)>,
    runs: HashSet<NodeId>,
    runs_before: Vec<u32>,
}

impl Order {
    /// How many nodes sent as runs lie strictly under `id`.
    fn runs_under(&self, id: NodeId) -> u32 {
        let Some(&(first, last)) = self.places.get(&id) else {
            return 0;
        };
        self.runs_before[last as usize + 1] - self.runs_before[first as usize + 1]
    }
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
            parents: HashMap::default(),
            detached: Vec::new(),
            next: PANE + 1,
            changed: HashSet::default(),
            restructured: false,
            order: None,
            placed: None,
        }
    }

    /// The document its host ids are in, by which the host routes an action back to it.
    pub fn document(&self) -> u32 {
        self.document
    }

    /// Forgets the app's tree, as a restart does (`Run::restart`): the pane stays, empty, until
    /// the new run describes the screen. Host ids are not reused, so one the old run's node had
    /// never names a node of the new run's.
    pub(crate) fn restarted(&mut self) {
        self.nodes.clear();
        self.local.clear();
        self.remote.clear();
        self.parents.clear();
        self.detached.clear();
        self.root = None;
        self.focus = None;
        self.changed.clear();
        self.restructured = true;
        self.order = None;
    }

    /// Takes the app's update to its tree, sent with its frame report, once it checked it
    /// (`InvalidTree`): an update that would not leave a tree, or that holds what AccessKit's
    /// consumer would panic on, is refused whole, and the graft keeps the tree it had. The check
    /// costs the update's size plus, for each child it gives a new parent, the walk up from that
    /// parent, which stops at a node already walked this update. What an update cuts off from
    /// the root is let go, as AccessKit lets it go. A selection and line links, which depend on
    /// other nodes, are decided as a node is sent (`translate`). A tree deeper than `MAX_DEPTH`
    /// is found once an update that changed its shape is taken, so the graft lets go of all of
    /// it (`InvalidTree::TooDeep`).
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
        let ids: HashSet<NodeId> = update.nodes.iter().map(|(id, _)| *id).collect();
        if self.root != Some(root) {
            if let Some(old) = self.root {
                self.detached.push(old);
            }
            self.root = Some(root);
            self.restructured = true;
        }
        // Every node the update defines claims its children, one it sends unchanged too: the
        // tree it leaves is the one `check` looked at.
        let held_parents: HashMap<NodeId, NodeId> = update
            .nodes
            .iter()
            .flat_map(|(_, node)| node.children())
            .filter_map(|child| Some((*child, *self.parents.get(child)?)))
            .collect();
        let mut claimed = Vec::new();
        for (id, node) in update.nodes {
            claimed.extend(
                node.children()
                    .iter()
                    .map(|child| (*child, id)),
            );
            match self.nodes.get(&id) {
                Some(old) if *old == node => continue,
                Some(old) => {
                    if old.children() != node.children() {
                        self.restructured = true;
                        for child in old.children() {
                            if self.parents.get(child) == Some(&id) {
                                self.parents.remove(child);
                                self.detached.push(*child);
                            }
                        }
                    }
                    // What a node is decides whether another's selection or line link may
                    // name it, and whether a run with no text is sent as one (`translate`),
                    // so every node is sent again.
                    self.restructured |= old.role() != node.role()
                        || empty_run(old) != empty_run(&node)
                        || old.text_selection().is_some() != node.text_selection().is_some()
                        || old.supports_action(Action::SetTextSelection)
                            != node.supports_action(Action::SetTextSelection);
                }
                None => self.restructured = true,
            }
            self.changed.insert(id);
            self.nodes.insert(id, node);
        }
        let mut moved = Vec::new();
        for (child, parent) in claimed {
            self.restructured |= self.parents.insert(child, parent) != Some(parent);
            if held_parents.get(&child).is_some_and(|held| *held != parent) {
                moved.push(child);
            }
        }
        // What the update defines that no one lists is let go with what it cut off.
        self.detached.extend(
            ids.into_iter()
                .filter(|id| Some(*id) != self.root && !self.parents.contains_key(id)),
        );
        self.focus = Some(update.focus);
        self.let_go_of_detached();
        if self.restructured {
            self.order = None;
            // Known only once taken: a graft that went too deep lets go of the whole tree, an
            // empty pane, as the app is stopped for it.
            if self.deeper_than(MAX_DEPTH) {
                self.restarted();
                return Err(InvalidTree::TooDeep { limit: MAX_DEPTH });
            }
        }
        // A screen reader may hold a range over runs it read (Windows' UI Automation does),
        // which AccessKit takes back while its ends are still runs, wherever they now are:
        // moved under another parent, the runs under a node are new nodes to it.
        self.renumber_runs_under(moved);
        debug_assert!(
            self.holds_only_its_tree(),
            "a graft holds the nodes its root reaches, and those only"
        );
        Ok(())
    }

    /// Gives every text run at or under each of `moved` a host id it never had: one walk, which
    /// passes each node once however many of `moved` it is under.
    fn renumber_runs_under(&mut self, moved: Vec<NodeId>) {
        let mut walked = HashSet::default();
        let mut pending = moved;
        while let Some(id) = pending.pop() {
            if !walked.insert(id) {
                continue;
            }
            let Some(node) = self.nodes.get(&id) else {
                continue;
            };
            if node.role() == Role::TextRun
                && let Some(local) = self.local.remove(&id)
            {
                self.remote.remove(&local);
            }
            pending.extend(
                node.children()
                    .iter()
                    .filter(|child| self.parents.get(child) == Some(&id)),
            );
        }
    }

    /// Whether a node it holds is more than `limit` below its root: one walk, ending at the
    /// first such node.
    fn deeper_than(&self, limit: usize) -> bool {
        let Some(root) = self.root.filter(|root| self.nodes.contains_key(root)) else {
            return false;
        };
        let mut pending = vec![(root, 0usize)];
        while let Some((id, depth)) = pending.pop() {
            if depth > limit {
                return true;
            }
            pending.extend(
                self.nodes[&id]
                    .children()
                    .iter()
                    .filter(|child| self.parents.get(child) == Some(&id))
                    .map(|child| (*child, depth + 1)),
            );
        }
        false
    }

    /// Whether the nodes it holds are those its root reaches through `parents`, once each.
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
            pending.extend(
                self.nodes[&id]
                    .children()
                    .iter()
                    .filter(|child| self.parents.get(child) == Some(&id)),
            );
        }
        reached.len() == self.nodes.len()
    }

    /// The tree as sent (`Order`), worked out once a shape: a walk down the tree, and a pass
    /// over the nodes in its order.
    fn order(&mut self) -> &Order {
        if self.order.is_none() {
            let mut places =
                HashMap::with_capacity_and_hasher(self.nodes.len(), Default::default());
            let mut walked = Vec::with_capacity(self.nodes.len());
            if let Some(root) = self.root.filter(|root| self.nodes.contains_key(root)) {
                let mut next = 0u32;
                // A node and how many of its children were walked.
                let mut walking = vec![(root, 0usize)];
                places.insert(root, (0, 0));
                walked.push(root);
                while let Some((id, done)) = walking.last_mut() {
                    let id = *id;
                    let child = self.nodes[&id]
                        .children()
                        .iter()
                        .skip(*done)
                        .position(|child| self.parents.get(child) == Some(&id))
                        .map(|at| *done + at);
                    match child {
                        Some(at) => {
                            *done = at + 1;
                            let child = self.nodes[&id].children()[at];
                            next += 1;
                            places.insert(child, (next, next));
                            walked.push(child);
                            walking.push((child, 0));
                        }
                        None => {
                            walking.pop();
                            if let Some(place) = places.get_mut(&id) {
                                place.1 = next;
                            }
                        }
                    }
                }
            }
            // The app's root is sent as a container, so it is never a run.
            let is_run =
                |id: &NodeId| Some(*id) != self.root && self.nodes[id].role() == Role::TextRun;
            let counted = |runs: &dyn Fn(&NodeId) -> bool| {
                let mut before = Vec::with_capacity(walked.len() + 1);
                let mut count = 0;
                before.push(0);
                for id in &walked {
                    count += u32::from(runs(id));
                    before.push(count);
                }
                before
            };
            let all_runs = counted(&is_run);
            let under = |id: NodeId, before: &[u32]| {
                let (first, last) = places[&id];
                before[last as usize + 1] - before[first as usize + 1]
            };
            // A run with no text is one only as the one run of every node above it that holds
            // text: AccessKit steps over runs without a bound, and never past one that is empty.
            // One pass down the tree carries whether a node above holds text over other runs.
            let mut crowded: HashMap<NodeId, bool> =
                HashMap::with_capacity_and_hasher(walked.len(), Default::default());
            for id in &walked {
                let above = self
                    .parents
                    .get(id)
                    .is_some_and(|parent| crowded.get(parent).copied().unwrap_or(false));
                let here = holds_text(&self.nodes[id]) && under(*id, &all_runs) > 1;
                crowded.insert(*id, above || here);
            }
            let runs: HashSet<NodeId> = walked
                .iter()
                .filter(|id| is_run(id))
                .filter(|id| {
                    !empty_run(&self.nodes[*id])
                        || !self.parents.get(*id).is_some_and(|parent| crowded[parent])
                })
                .copied()
                .collect();
            let runs_before = counted(&|id| runs.contains(id));
            self.order = Some(Order {
                places,
                runs,
                runs_before,
            });
        }
        self.order.as_ref().expect("worked out above")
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
                if self.parents.get(child) != Some(parent) {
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

    /// Lets go of what updates cut off from the root (`detached`), and everything under it.
    fn let_go_of_detached(&mut self) {
        while let Some(id) = self.detached.pop() {
            if Some(id) == self.root || self.parents.contains_key(&id) {
                continue;
            }
            let Some(node) = self.nodes.remove(&id) else {
                continue;
            };
            self.changed.remove(&id);
            if let Some(local) = self.local.remove(&id) {
                self.remote.remove(&local);
            }
            for child in node.children() {
                if self.parents.get(child) == Some(&id) {
                    self.parents.remove(child);
                    self.detached.push(*child);
                }
            }
        }
    }

    /// What to send the host's tree for the screen placed at `placing`: everything when `full`
    /// (the host's tree does not have it) or when the app's tree changed shape, else what
    /// changed and, if the screen moved, the pane and the app's root. Its focus counts only while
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
        let restructured = std::mem::take(&mut self.restructured);
        let resend = full || restructured;
        let root = self.root.filter(|root| self.nodes.contains_key(root));
        let mut nodes = Vec::new();
        if resend || moved {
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
        let changed = std::mem::take(&mut self.changed);
        let mut sent: Vec<NodeId> = match resend {
            true => self.nodes.keys().copied().collect(),
            false => changed
                .into_iter()
                .filter(|id| self.nodes.contains_key(id))
                .collect(),
        };
        if moved
            && !resend
            && let Some(root) = root
            && !sent.contains(&root)
        {
            sent.push(root);
        }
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
        let children: Vec<NodeId> = node
            .children()
            .iter()
            .filter(|child| self.parents.get(child) == Some(&id))
            .copied()
            .collect();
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
        // A line link names a text run onwards in the tree (back, for the one before), under
        // the node that holds the run it links from: following links ends, as AccessKit walks
        // them to a line's ends without a bound, and stays in that node's text, as it expects.
        // The root is sent as a container, so it is never a run here.
        let runs_on = |graft: &mut Self, to: Option<NodeId>, forward: bool| {
            let to = to.filter(|_| Some(id) != graft.root)?;
            let holder = *graft.parents.get(&id)?;
            let order = graft.order();
            if !order.runs.contains(&to) {
                return None;
            }
            let places = &order.places;
            let (from, to_at) = (places.get(&id)?.0, places.get(&to)?.0);
            let &(first, last) = places.get(&holder)?;
            let onwards = if forward { to_at > from } else { to_at < from };
            (onwards && first < to_at && to_at <= last).then_some(to)
        };
        match runs_on(self, node.next_on_line(), true) {
            Some(next) => {
                let next = self.host(next);
                node.set_next_on_line(next);
            }
            None => node.clear_next_on_line(),
        }
        match runs_on(self, node.previous_on_line(), false) {
            Some(previous) => {
                let previous = self.host(previous);
                node.set_previous_on_line(previous);
            }
            None => node.clear_previous_on_line(),
        }
        // A selection's ends are text runs under the node that holds it, or AccessKit panics
        // reading it; one that is not is left out.
        if let Some(mut selection) = node.text_selection().copied() {
            let own = |graft: &mut Self, end: NodeId| {
                let order = graft.order();
                if !order.runs.contains(&end) {
                    return false;
                }
                match (order.places.get(&id), order.places.get(&end)) {
                    (Some(&(first, last)), Some(&(at, _))) => first < at && at <= last,
                    _ => false,
                }
            };
            match own(self, selection.anchor.node) && own(self, selection.focus.node) {
                true => {
                    selection.anchor.node = self.host(selection.anchor.node);
                    selection.focus.node = self.host(selection.focus.node);
                    node.set_text_selection(selection);
                }
                false => node.clear_text_selection(),
            }
        }
        // A run with no text that is not one (`Order::runs`) is sent as a container.
        if node.role() == Role::TextRun && !self.order().runs.contains(&id) {
            node.set_role(Role::GenericContainer);
        }
        // Android walks the text of a node that says it takes a selection, reading its first run:
        // only a node with runs under it says so, and none says it for its children.
        if node.supports_action(Action::SetTextSelection) && self.order().runs_under(id) == 0 {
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
            .parents
            .get(&id)
            .copied()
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
/// other nodes, are checked as the node is sent (`translate`).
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
