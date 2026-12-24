//! A document's accessibility tree, held whole while it describes itself, and cut into one for
//! each surface it is drawn on (`Described::cut`).

use std::collections::{HashMap, HashSet};

use beui_core::accesskit::{Affine, Node, NodeId, Rect as AccessRect, Tree, TreeId, TreeUpdate};
use beui_types::{Rect, pos2};

/// The tree as its frames described it last.
#[derive(Default)]
pub(crate) struct Described {
    nodes: HashMap<NodeId, Node>,
    tree: Option<Tree>,
    focus: Option<NodeId>,
}

/// The part of a tree one surface shows, as its root last heard it.
#[derive(Default)]
pub(crate) struct Heard {
    nodes: HashMap<NodeId, Node>,
    focus: Option<NodeId>,
}

impl Heard {
    /// What `nodes` and `focus` change of it.
    fn change(
        &mut self,
        nodes: HashMap<NodeId, Node>,
        focus: NodeId,
        tree: &Tree,
    ) -> Option<TreeUpdate> {
        let changed = nodes.iter();
        let changed: Vec<_> = changed
            .filter(|(id, node)| self.nodes.get(id) != Some(node))
            .map(|(id, node)| (*id, node.clone()))
            .collect();
        self.nodes = nodes;
        let moved = self.focus.replace(focus) != Some(focus);
        (moved || !changed.is_empty()).then(|| TreeUpdate {
            nodes: changed,
            tree: Some(tree.clone()),
            tree_id: TreeId::ROOT,
            focus,
        })
    }
}

/// Cutting a tree among `areas`, in the document's points.
struct Cutting<'a> {
    nodes: &'a HashMap<NodeId, Node>,
    areas: Vec<Rect>,
    cut: Vec<HashMap<NodeId, Node>>,
}

impl Cutting<'_> {
    /// Gives the node `id`, whose place `to_document` takes to the document's points, to each
    /// area one of its children is in, or if it has none to the area its middle is in, else to
    /// that `beside` it. Answers which got it.
    fn node(&mut self, id: NodeId, to_document: Affine, beside: usize) -> Vec<usize> {
        let nodes = self.nodes;
        let Some(node) = nodes.get(&id) else {
            return Vec::new();
        };
        let to_document = to_document * node.transform().copied().unwrap_or(Affine::IDENTITY);
        let middle = node.bounds().map(|bounds| {
            let bounds = to_document.transform_rect_bbox(bounds);
            let middle = |from: f64, to: f64| ((from + to) / 2.0) as f32;
            pos2(middle(bounds.x0, bounds.x1), middle(bounds.y0, bounds.y1))
        });
        let mut areas = self.areas.iter();
        let here = middle.and_then(|middle| areas.position(|area| area.contains(middle)));
        let here = here.unwrap_or(beside);
        let children = node.children().iter();
        let children: Vec<_> = children
            .map(|child| (*child, self.node(*child, to_document, here)))
            .collect();
        let shown: Vec<usize> = match children.is_empty() {
            true => vec![here],
            false => (0..self.areas.len())
                .filter(|area| children.iter().any(|(_, shown)| shown.contains(area)))
                .collect(),
        };
        for area in &shown {
            let mut node = node.clone();
            let kept = children.iter().filter(|(_, shown)| shown.contains(area));
            node.set_children(kept.map(|(child, _)| *child).collect::<Vec<_>>());
            self.cut[*area].insert(id, node);
        }
        shown
    }
}

impl Described {
    /// Takes in what a frame changed of it.
    pub(crate) fn hear(&mut self, update: TreeUpdate) {
        self.nodes.extend(update.nodes);
        self.tree = update.tree.or(self.tree.take());
        self.focus = Some(update.focus);
    }

    /// What changed of the tree of each surface showing an area of the document, `(its points, the
    /// surface's pixels a point)`, since each `heard` its own: what is on the area, in the
    /// surface's pixels.
    pub(crate) fn cut<'a>(
        &mut self,
        shown: impl IntoIterator<Item = (Rect, f32, &'a mut Heard)>,
    ) -> Vec<Option<TreeUpdate>> {
        let shown: Vec<_> = shown.into_iter().collect();
        let nothing = shown.iter().map(|_| None).collect();
        let Some(tree) = &self.tree else {
            return nothing;
        };
        let Some(window) = self.nodes.get(&tree.root) else {
            return nothing;
        };
        let mut cutting = Cutting {
            nodes: &self.nodes,
            areas: shown.iter().map(|(area, ..)| *area).collect(),
            cut: shown.iter().map(|_| HashMap::default()).collect(),
        };
        let children = window.children().iter();
        let children: Vec<_> = children
            .map(|child| (*child, cutting.node(*child, Affine::IDENTITY, 0)))
            .collect();
        let mut updates = Vec::new();
        let cut = cutting.cut;
        let kept: HashSet<NodeId> = cut.iter().flat_map(HashMap::keys).copied().collect();
        for (at, ((area, raster, heard), mut nodes)) in shown.into_iter().zip(cut).enumerate() {
            let mut window = window.clone();
            let [left, top] = [area.min.x, area.min.y].map(f64::from);
            window.set_bounds(AccessRect::new(
                left,
                top,
                area.max.x.into(),
                area.max.y.into(),
            ));
            window.set_transform(Affine::scale(raster.into()) * Affine::translate((-left, -top)));
            let own = children.iter().filter(|(_, shown)| shown.contains(&at));
            window.set_children(own.map(|(child, _)| *child).collect::<Vec<_>>());
            nodes.insert(tree.root, window);
            let focus = self.focus.filter(|focus| nodes.contains_key(focus));
            updates.push(heard.change(nodes, focus.unwrap_or(tree.root), tree));
        }
        // What the tree no longer lists is gone.
        let root = tree.root;
        self.nodes.retain(|id, _| *id == root || kept.contains(id));
        updates
    }
}
