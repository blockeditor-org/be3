use be_lib_geometry::{Vec2, pos2, vec2};
use be_sdk_api::accesskit::{Tree, TreeId};

use super::*;

mod a_forgotten_tree_leaves_its_pane_empty;
mod a_long_value_typed_into_crosses_as_its_edit;
mod a_node_sent_unchanged_still_claims_its_children;
mod a_node_with_no_runs_takes_no_selection;
mod a_range_over_runs_that_moved_is_let_go;
mod a_root_that_is_a_text_run_is_never_one_to_another_node;
mod a_row_added_to_a_long_list_sends_the_row_and_the_list;
mod a_selection_that_no_longer_ends_in_its_runs_is_left_out;
mod a_tree_too_deep_is_refused_and_selections_are_checked_in_linear_time;
mod an_action_reaches_the_app_in_its_own_ids_and_coordinates;
mod an_app_tree_hangs_under_a_pane_where_its_screen_is_drawn;
mod an_app_tree_update_sends_only_what_changed;
mod an_empty_run_is_one_only_alone_in_its_text;
mod an_empty_run_under_a_node_that_takes_a_selection_is_one_only_alone;
mod an_invalid_tree_update_is_refused_and_the_tree_kept;
mod line_links_go_with_the_run_they_name;
mod line_links_stay_in_the_node_that_holds_their_run;
mod line_links_that_loop_or_name_no_run_are_left_out;
mod many_nodes_moved_at_once_are_renumbered_in_linear_time;
mod updates_leave_the_tree_that_sending_it_whole_would;

fn update(nodes: Vec<(u64, Node)>, root: Option<u64>, focus: u64) -> TreeUpdate {
    TreeUpdate {
        nodes: nodes
            .into_iter()
            .map(|(id, node)| (NodeId(id), node))
            .collect(),
        tree: root.map(|root| Tree::new(NodeId(root))),
        tree_id: TreeId::ROOT,
        focus: NodeId(focus),
    }
}

fn parent(role: Role, children: &[u64]) -> Node {
    let mut node = Node::new(role);
    node.set_children(children.iter().copied().map(NodeId).collect::<Vec<_>>());
    node
}

fn labelled(role: Role, label: &str) -> Node {
    let mut node = Node::new(role);
    node.set_label(label);
    node
}

fn placing(title: Option<&str>, origin: Vec2) -> Placing<'_> {
    Placing {
        title,
        area: Rect::from_min_size(pos2(origin.x, origin.y), vec2(200.0, 100.0)),
        transform: Affine::translate((origin.x.into(), origin.y.into())),
    }
}

/// The node sent with this app label, and its host id.
fn sent<'a>(grafted: &'a Grafted, label: &str) -> Option<(NodeId, &'a Node)> {
    grafted
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some(label))
        .map(|(id, node)| (*id, node))
}

/// The window node the host puts the graft's pane under, in a document no graft uses.
const WINDOW: NodeId = NodeId(1);

struct NoChanges;

impl accesskit_consumer::TreeChangeHandler for NoChanges {
    fn node_added(&mut self, _: &accesskit_consumer::Node) {}
    fn node_updated(&mut self, _: &accesskit_consumer::Node, _: &accesskit_consumer::Node) {}
    fn focus_moved(
        &mut self,
        _: Option<&accesskit_consumer::Node>,
        _: Option<&accesskit_consumer::Node>,
    ) {
    }
    fn node_removed(&mut self, _: &accesskit_consumer::Node) {}
}

/// What a platform's AccessKit adapter holds of a graft: its output, applied to a real
/// `accesskit_consumer::Tree` under a window, as be-host's window tree takes it.
struct Consumer {
    tree: Option<accesskit_consumer::Tree>,
}

impl Consumer {
    fn new() -> Self {
        Self { tree: None }
    }

    /// Takes what `graft` sends now, as a host frame takes it.
    fn take(&mut self, graft: &mut Graft) -> &accesskit_consumer::Tree {
        let full = self.tree.is_none();
        let grafted = graft.grafted(placing(Some("App"), Vec2::ZERO), true, full);
        let mut window = Node::new(Role::Window);
        window.set_children(vec![grafted.root]);
        let mut nodes = vec![(WINDOW, window)];
        nodes.extend(grafted.nodes);
        let update = TreeUpdate {
            nodes,
            tree: full.then(|| Tree::new(WINDOW)),
            tree_id: TreeId::ROOT,
            focus: grafted.focus.unwrap_or(WINDOW),
        };
        match &mut self.tree {
            Some(tree) => tree.update_and_process_changes(update, &mut NoChanges),
            None => self.tree = Some(accesskit_consumer::Tree::new(update, true)),
        }
        self.tree.as_ref().expect("taken above")
    }
}

/// Every node of `tree` that its root reaches, walked as a platform walks it.
fn walked(tree: &accesskit_consumer::Tree) -> Vec<accesskit_consumer::Node<'_>> {
    let mut walked = Vec::new();
    let mut pending = vec![tree.state().root()];
    while let Some(node) = pending.pop() {
        pending.extend(node.children());
        walked.push(node);
    }
    walked
}

/// The node of `tree` labelled `label`.
fn labelled_in<'a>(
    tree: &'a accesskit_consumer::Tree,
    label: &str,
) -> accesskit_consumer::Node<'a> {
    walked(tree)
        .into_iter()
        .find(|node| node.label().as_deref() == Some(label))
        .unwrap_or_else(|| panic!("the tree holds a node labelled {label}"))
}

/// A text run over `text`, a character a byte.
fn run(text: &str) -> Node {
    let mut node = Node::new(Role::TextRun);
    node.set_value(text);
    node.set_character_lengths(vec![1; text.len()]);
    node
}

/// A text input labelled `label` over `runs`, selecting from the start of the first to
/// `focus` characters into the last.
fn input(label: &str, runs: &[u64], focus: usize) -> Node {
    let mut node = parent(Role::TextInput, runs);
    node.set_label(label);
    node.set_text_selection(be_sdk_api::accesskit::TextSelection {
        anchor: be_sdk_api::accesskit::TextPosition {
            node: NodeId(runs[0]),
            character_index: 0,
        },
        focus: be_sdk_api::accesskit::TextPosition {
            node: NodeId(*runs.last().expect("an input has a run")),
            character_index: focus,
        },
    });
    node
}
