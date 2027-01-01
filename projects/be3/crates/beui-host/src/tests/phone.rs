//! A phone: a platform that opens top-level windows, and what its screen reader makes of them.

use std::collections::BTreeMap;

use accesskit::{Node, NodeId};
use be_lib_window_system::app::Setup;
use be_lib_window_system::platform::{PlatformHandle, Surface};
use be_lib_window_system::top_level::TopLevels;

use super::*;
use crate::WindowId;
use crate::reactive::*;

/// A platform that opens every window it is asked for, and keeps what it is told of each.
pub(super) struct Phone {
    pub(super) raised: Signal<Vec<WindowId>>,
    /// The texts of the nodes each update brought that begin with "In".
    pub(super) described: Signal<Vec<(WindowId, Vec<String>)>>,
    /// Each window's tree, as what listens to it has it after every update.
    pub(super) trees: Signal<Trees>,
}

pub(super) type Trees = BTreeMap<WindowId, BTreeMap<NodeId, Node>>;

impl Default for Phone {
    fn default() -> Self {
        Self {
            raised: create_signal(Vec::new()),
            described: create_signal(Vec::new()),
            trees: create_signal(Trees::new()),
        }
    }
}

/// The text of `node`, if it is one of a test's.
fn said(node: &Node) -> Option<String> {
    let said = node.label().or(node.value())?;
    said.starts_with("In ").then(|| said.to_owned())
}

/// What a reader of `window` finds from its root on, in `trees`.
pub(super) fn found(trees: Signal<Trees>, window: WindowId) -> Vec<String> {
    trees.with_untracked(|trees| {
        let tree = &trees[&window];
        let mut found = Vec::new();
        let mut left = vec![beui_core::accessibility::WINDOW_NODE];
        while let Some(id) = left.pop() {
            let node = tree.get(&id).expect("a node's children are all told of");
            found.extend(said(node));
            left.extend(node.children().iter().rev());
        }
        found
    })
}

impl PlatformHandle for Phone {
    fn surface(&self, _window: WindowId) -> Option<Surface> {
        Some(Surface::Offscreen {
            width: 300,
            height: 200,
        })
    }

    fn window_size(&self, _window: WindowId) -> Option<(u32, u32)> {
        Some((300, 200))
    }

    fn raise_window(&mut self, window: WindowId) {
        self.raised.update(|raised| raised.push(window));
    }

    fn publish_accessibility(
        &mut self,
        window: WindowId,
        tree: &mut dyn FnMut() -> accesskit::TreeUpdate,
    ) {
        let update = tree();
        let labels: Vec<_> = update
            .nodes
            .iter()
            .filter_map(|(_, node)| said(node))
            .collect();
        self.trees
            .update(|trees| trees.entry(window).or_default().extend(update.nodes));
        if !labels.is_empty() {
            self.described
                .update(|described| described.push((window, labels)));
        }
    }

    fn provide(&self, setup: &mut Setup) {
        setup.provide(TopLevels);
    }
}
