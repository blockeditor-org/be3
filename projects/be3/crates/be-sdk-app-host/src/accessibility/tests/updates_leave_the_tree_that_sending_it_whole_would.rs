use std::collections::{BTreeMap, BTreeSet};

use be_sdk_api::accesskit::{TextPosition, TextSelection};

use super::*;

/// The same numbers every run, from `seed` on.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % limit
    }

    fn one_of(&mut self, ids: &[u64]) -> u64 {
        ids[self.below(ids.len())]
    }
}

/// An app's tree, and which of its nodes changed since it described them.
struct Described {
    nodes: BTreeMap<u64, Node>,
    root: u64,
    focus: u64,
    next: u64,
    changed: BTreeSet<u64>,
    /// The nodes that changed only by losing a child another one now has, by that child: left
    /// out while that is told instead.
    left_out: BTreeMap<u64, u64>,
}

impl Described {
    fn ids(&self) -> Vec<u64> {
        self.nodes.keys().copied().collect()
    }

    fn children(&self, id: u64) -> Vec<u64> {
        self.nodes[&id]
            .children()
            .iter()
            .map(|child| child.0)
            .collect()
    }

    fn list(&mut self, id: u64, children: &[u64]) {
        let children: Vec<NodeId> = children.iter().copied().map(NodeId).collect();
        self.node(id).set_children(children);
    }

    fn node(&mut self, id: u64) -> &mut Node {
        self.changed.insert(id);
        self.nodes.get_mut(&id).expect("a node it holds")
    }

    fn parent(&self, id: u64) -> Option<u64> {
        self.ids()
            .into_iter()
            .find(|parent| self.children(*parent).contains(&id))
    }

    fn under(&self, id: u64) -> Vec<u64> {
        let mut under = vec![id];
        let mut at = 0;
        while at < under.len() {
            under.extend(self.children(under[at]));
            at += 1;
        }
        under
    }

    /// `id` and what is under it, each node before those under it, as the tree reads.
    fn in_order(&self, id: u64) -> Vec<u64> {
        let under = self.children(id).into_iter();
        let under = under.flat_map(|child| self.in_order(child));
        std::iter::once(id).chain(under).collect()
    }

    /// Drops `id` and what is under it, taken from its parent before.
    fn drop(&mut self, id: u64) {
        for gone in self.under(id) {
            self.nodes.remove(&gone);
            self.changed.remove(&gone);
            self.changed.extend(self.left_out.remove(&gone));
            if self.focus == gone {
                self.focus = self.root;
            }
        }
    }

    /// Lists `child` among `parent`'s children, somewhere.
    fn place(&mut self, child: u64, parent: u64, numbers: &mut Numbers) {
        let mut children = self.children(parent);
        children.insert(numbers.below(children.len() + 1), child);
        self.list(parent, &children);
    }

    fn change(&mut self, numbers: &mut Numbers) {
        const ROLES: [Role; 4] = [Role::Group, Role::Label, Role::TextInput, Role::Document];
        const TEXTS: [&str; 5] = ["", "a", "bc", "def", "ghij"];
        let ids = self.ids();
        let id = numbers.one_of(&ids);
        let other = numbers.one_of(&ids);
        let is_run = |held: &Self, id| held.nodes[&id].role() == Role::TextRun;
        match numbers.below(16) {
            0..=3 if !is_run(self, id) => {
                let added = self.next;
                self.next += 1;
                let node = match numbers.below(3) {
                    0 => Node::new(ROLES[numbers.below(ROLES.len())]),
                    _ => run(TEXTS[numbers.below(TEXTS.len())]),
                };
                self.nodes.insert(added, node);
                self.changed.insert(added);
                self.place(added, id, numbers);
            }
            4 | 5 if id != self.root && !is_run(self, other) => {
                let under = self.under(id);
                if under.contains(&other) {
                    return;
                }
                let parent = self.parent(id).expect("only the root has none");
                let told = self.changed.contains(&parent);
                let mut left = self.children(parent);
                left.retain(|child| *child != id);
                self.list(parent, &left);
                self.place(id, other, numbers);
                // An app may leave out the node it took one from, which then lists it still.
                if parent != other && !told && numbers.below(2) == 0 {
                    self.changed.remove(&parent);
                    self.left_out.insert(id, parent);
                }
            }
            6 | 7 if id != self.root && ids.len() > 6 => {
                let parent = self.parent(id).expect("only the root has none");
                let mut left = self.children(parent);
                left.retain(|child| *child != id);
                self.list(parent, &left);
                self.drop(id);
            }
            8 => {
                let mut children = self.children(id);
                children.reverse();
                self.list(id, &children);
            }
            9 if is_run(self, id) => {
                let text = TEXTS[numbers.below(TEXTS.len())];
                let node = self.node(id);
                node.set_value(text);
                node.set_character_lengths(vec![1; text.len()]);
            }
            9 => self.node(id).set_role(ROLES[numbers.below(ROLES.len())]),
            // A run and one after it in the tree name each other, as two on a line do.
            10 | 11 => {
                let runs: Vec<u64> = self
                    .in_order(self.root)
                    .into_iter()
                    .filter(|id| is_run(self, *id))
                    .collect();
                if runs.len() > 1 {
                    let at = numbers.below(runs.len() - 1);
                    let after = numbers.one_of(&runs[at + 1..]);
                    self.node(runs[at]).set_next_on_line(NodeId(after));
                    self.node(after).set_previous_on_line(NodeId(runs[at]));
                }
            }
            12 => self.node(id).set_labelled_by(vec![NodeId(other)]),
            13 => match numbers.below(2) {
                0 => self.focus = id,
                _ => self.node(id).set_active_descendant(NodeId(other)),
            },
            // Another root is put over this one, or in place of it and all it holds.
            14 if numbers.below(4) == 0 => {
                let old = std::mem::replace(&mut self.root, self.next);
                self.next += 1;
                self.nodes.insert(self.root, Node::new(Role::Window));
                self.changed.insert(self.root);
                match numbers.below(4) {
                    0 => {
                        self.drop(old);
                        self.focus = self.root;
                    }
                    _ => self.place(old, self.root, numbers),
                }
            }
            15 if !is_run(self, id) => {
                let at = |node| TextPosition {
                    node: NodeId(node),
                    character_index: 0,
                };
                let under = self.under(id);
                let (anchor, focus) = (numbers.one_of(&under), numbers.one_of(&under));
                self.node(id).set_text_selection(TextSelection {
                    anchor: at(anchor),
                    focus: at(focus),
                });
            }
            14 if !is_run(self, id) => self.node(id).add_action(Action::SetTextSelection),
            _ => {}
        }
    }

    /// What it describes of itself: what changed, or `whole`.
    fn describe(&mut self, whole: bool) -> TreeUpdate {
        let changed = std::mem::take(&mut self.changed);
        self.left_out.clear();
        let nodes = self
            .nodes
            .iter()
            .filter(|(id, _)| whole || changed.contains(id))
            .map(|(id, node)| (*id, node.clone()))
            .collect();
        update(nodes, Some(self.root), self.focus)
    }
}

/// What `consumer` holds of `graft`, and what has the focus, in the app's ids.
fn held(graft: &mut Graft, consumer: &mut Consumer) -> (BTreeMap<u64, Node>, Option<u64>) {
    let tree = consumer.take(graft);
    let nodes: Vec<(NodeId, Node)> = walked(tree)
        .into_iter()
        .map(|node| (node.locate().0, node.data().clone()))
        .collect();
    let focus = tree.state().focus().map(|focus| focus.locate().0);
    let focus = focus
        .and_then(|focus| graft.app_node(focus))
        .map(|focus| focus.0);
    let nodes = nodes
        .into_iter()
        .filter_map(|(id, mut node)| {
            // The window and the pane are the host's.
            if id.0 & ((1 << DOCUMENT_SHIFT) - 1) == PANE || id == WINDOW {
                return None;
            }
            let of_app = |id: NodeId| graft.app_node(id).expect("a node it was sent names");
            node.set_children(
                node.children()
                    .iter()
                    .map(|child| of_app(*child))
                    .collect::<Vec<_>>(),
            );
            node.set_labelled_by(
                node.labelled_by()
                    .iter()
                    .map(|by| of_app(*by))
                    .collect::<Vec<_>>(),
            );
            if let Some(next) = node.next_on_line() {
                node.set_next_on_line(of_app(next));
            }
            if let Some(previous) = node.previous_on_line() {
                node.set_previous_on_line(of_app(previous));
            }
            if let Some(mut selection) = node.text_selection().copied() {
                selection.anchor.node = of_app(selection.anchor.node);
                selection.focus.node = of_app(selection.focus.node);
                node.set_text_selection(selection);
            }
            if let Some(descendant) = node.active_descendant() {
                node.set_active_descendant(of_app(descendant));
            }
            Some((of_app(id).0, node))
        })
        .collect();
    (nodes, focus)
}

#[test]
fn updates_leave_the_tree_that_sending_it_whole_would() {
    for seed in 0..200 {
        let mut numbers = Numbers(seed);
        let mut app = Described {
            nodes: BTreeMap::from([(1, Node::new(Role::Window))]),
            root: 1,
            focus: 1,
            next: 2,
            changed: BTreeSet::from([1]),
            left_out: BTreeMap::new(),
        };
        let mut graft = Graft::new(3);
        let mut consumer = Consumer::new();
        for round in 0..60 {
            for _ in 0..=numbers.below(4) {
                app.change(&mut numbers);
            }
            graft
                .update(app.describe(false), &[])
                .unwrap_or_else(|error| panic!("seed {seed}, round {round}: {error}"));
            // A host's frame may take several updates at once.
            if numbers.below(3) == 0 {
                continue;
            }
            let mut afresh = Graft::new(4);
            afresh
                .update(app.describe(true), &[])
                .unwrap_or_else(|error| panic!("seed {seed}, round {round}: {error}"));
            assert_eq!(
                held(&mut graft, &mut consumer),
                held(&mut afresh, &mut Consumer::new()),
                "seed {seed}, round {round}"
            );
        }
    }
}
