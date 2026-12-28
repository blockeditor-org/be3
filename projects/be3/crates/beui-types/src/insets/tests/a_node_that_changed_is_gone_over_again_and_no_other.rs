use std::cell::Cell;

use super::*;

/// Nodes named by their place, the first the root, each with its children and the padding it
/// offers them on top of what it is offered.
#[derive(Default)]
struct Tree {
    nodes: Vec<(Option<usize>, Vec<usize>, f32)>,
    /// How often a node's children were gone over.
    passes: Cell<usize>,
}

impl Tree {
    fn add(&mut self, parent: Option<usize>, padding: f32) -> usize {
        let node = self.nodes.len();
        self.nodes.push((parent, Vec::new(), padding));
        if let Some(parent) = parent {
            self.nodes[parent].1.push(node);
        }
        node
    }

    fn lift(&mut self, node: usize) {
        if let Some(parent) = self.nodes[node].0 {
            self.nodes[parent].1.retain(|child| *child != node);
        }
    }

    fn passes(&self) -> usize {
        self.passes.take()
    }
}

impl InsetTree for Tree {
    type Node = usize;

    fn parent(&self, node: &usize) -> Option<usize> {
        self.nodes[*node].0
    }

    fn pass(&self, parent: &usize, offered: Sides, offer: &mut dyn FnMut(usize, Sides)) {
        self.passes.set(self.passes.get() + 1);
        let (_, children, padding) = &self.nodes[*parent];
        for child in children {
            offer(*child, offered + Sides::all(*padding));
        }
    }
}

#[test]
fn a_node_that_changed_is_gone_over_again_and_no_other() {
    let mut tree = Tree::default();
    let root = tree.add(None, 1.0);
    let scroll = tree.add(Some(root), 2.0);
    let rows = tree.add(Some(scroll), 0.0);
    let frames: Vec<usize> = (0..20)
        .map(|_| {
            let row = tree.add(Some(rows), 4.0);
            tree.add(Some(row), 0.0)
        })
        .collect();
    let mut offers = Offers::default();
    for frame in &frames {
        assert_eq!(offers.offered(&tree, *frame), Sides::all(7.0));
    }
    assert_eq!(tree.passes(), 23, "each node that holds one, once");

    offers.pass_again(&tree, scroll);
    for frame in &frames {
        assert_eq!(offers.offered(&tree, *frame), Sides::all(7.0));
    }
    assert_eq!(tree.passes(), 1, "it passes on what it did");

    let row = tree.add(Some(rows), 5.0);
    let frame = tree.add(Some(row), 0.0);
    offers.pass_again(&tree, rows);
    assert_eq!(offers.offered(&tree, frame), Sides::all(8.0));
    assert_eq!(tree.passes(), 2, "the rows, and the one that came");

    tree.nodes[scroll].2 = 3.0;
    offers.pass_again(&tree, scroll);
    assert_eq!(offers.offered(&tree, frames[0]), Sides::all(8.0));
    assert_eq!(offers.offered(&tree, frame), Sides::all(9.0));
    assert_eq!(tree.passes(), 23, "all that is beneath what changed");

    let row = tree.nodes[frame].0.expect("a row holds it");
    tree.lift(row);
    offers.pass_again(&tree, rows);
    assert_eq!(
        offers.offered(&tree, frame),
        Sides::all(5.0),
        "one its parent leaves out is offered none"
    );
}
