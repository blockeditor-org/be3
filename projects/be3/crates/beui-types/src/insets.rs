//! Insets: a `Frame`'s padding, offered to what it holds, and which of it each child is offered
//! by where it sits (projects/be3/guides/beui/core.md, Insets). Both cores work out what their
//! frames take here, over their own trees.

use be_lib_stable_hash::HashMap;
use std::hash::Hash;

use crate::layout::{Direction, Extent, Sides};

/// The CSS properties in which a scroll on the HTML core tells what it holds how far in from its
/// left and its top it is clear, where a sticky child stops.
pub const CLEAR_LEFT: &str = "--beui-clear-left";
pub const CLEAR_TOP: &str = "--beui-clear-top";

/// The sides a `Frame` takes the insets it is offered on (its `takes_insets`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct InsetSides {
    pub left: bool,
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
}

impl InsetSides {
    pub const NONE: Self = Self::new(false, false);
    pub const HORIZONTAL: Self = Self::new(true, false);
    pub const VERTICAL: Self = Self::new(false, true);
    pub const ALL: Self = Self::new(true, true);

    /// The sides across `direction`.
    pub const fn across(direction: Direction) -> Self {
        match direction {
            Direction::Horizontal => Self::VERTICAL,
            Direction::Vertical => Self::HORIZONTAL,
        }
    }

    const fn new(horizontal: bool, vertical: bool) -> Self {
        Self {
            left: horizontal,
            top: vertical,
            right: horizontal,
            bottom: vertical,
        }
    }

    pub const fn left(self, left: bool) -> Self {
        Self { left, ..self }
    }

    pub const fn top(self, top: bool) -> Self {
        Self { top, ..self }
    }

    pub const fn right(self, right: bool) -> Self {
        Self { right, ..self }
    }

    pub const fn bottom(self, bottom: bool) -> Self {
        Self { bottom, ..self }
    }

    /// What is taken of the insets `offered`.
    pub fn of(self, offered: Sides) -> Sides {
        kept(offered, self)
    }
}

/// `sides` where `keep` names them, none elsewhere.
fn kept(sides: Sides, keep: InsetSides) -> Sides {
    let side = |keep: bool, side: f32| if keep { side } else { 0.0 };
    Sides::new(
        side(keep.left, sides.left),
        side(keep.top, sides.top),
        side(keep.right, sides.right),
        side(keep.bottom, sides.bottom),
    )
}

/// What a frame does with insets.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct FrameInsets {
    pub padding: Sides,
    pub takes: InsetSides,
    /// Whether it is a surface, which passes on nothing from outside it: one given a fill, an
    /// outline, a radius or faded edges, though it may show none now.
    pub surface: bool,
    pub width: Extent,
    pub height: Extent,
}

impl FrameInsets {
    /// What it offers its child, `offered` insets itself: its padding, and what it leaves of them
    /// along a side of its own that is as long as its place.
    pub fn passed(self, offered: Sides) -> Sides {
        let passes = |length: Extent| !self.surface && length.fills();
        let passes = InsetSides::new(passes(self.width), passes(self.height));
        let left = kept(offered + -self.takes.of(offered), passes);
        let Sides {
            left,
            top,
            right,
            bottom,
        } = left + self.padding;
        Sides::new(left.max(0.0), top.max(0.0), right.max(0.0), bottom.max(0.0))
    }
}

/// Offers each child of a list along `direction` what of `offered` reaches it: the cross
/// direction's insets all of them, the start one the first shown and the end one the last.
pub fn pass_along<N>(
    direction: Direction,
    offered: Sides,
    children: impl IntoIterator<Item = (N, bool)>,
    offer: &mut dyn FnMut(N, Sides),
) {
    let mut started = false;
    let mut last = None;
    let along = |first: bool, last: bool| match direction {
        Direction::Horizontal => InsetSides::ALL.left(first).right(last),
        Direction::Vertical => InsetSides::ALL.top(first).bottom(last),
    };
    // One child behind, so the last shown is known when it is offered its insets.
    for (child, shown) in children {
        if !shown {
            offer(child, Sides::ZERO);
            continue;
        }
        if let Some((held, first)) = last.replace((child, !started)) {
            offer(held, kept(offered, along(first, false)));
        }
        started = true;
    }
    if let Some((held, first)) = last {
        offer(held, kept(offered, along(first, true)));
    }
}

/// Offers each child of a grid of `columns`, spanning as many as each says, what of `offered`
/// reaches it: a side's inset those in the row or column at that side.
pub fn pass_to_cells<N>(
    columns: usize,
    offered: Sides,
    children: impl IntoIterator<Item = (N, usize)>,
    offer: &mut dyn FnMut(N, Sides),
) {
    let (children, spans): (Vec<N>, Vec<usize>) = children.into_iter().unzip();
    let cells = grid_cells(columns, spans);
    let last = cells.last().map_or(0, |cell| cell.row);
    for (child, cell) in children.into_iter().zip(cells) {
        let sides = InsetSides {
            left: cell.column == 0,
            top: cell.row == 0,
            right: cell.column + cell.span == columns,
            bottom: cell.row == last,
        };
        offer(child, kept(offered, sides));
    }
}

/// Where a grid places a child.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GridCell {
    pub row: usize,
    pub column: usize,
    pub span: usize,
}

/// Where a grid of `columns` places children spanning as many columns as `spans` says: in order,
/// each on the next row where the one it is on has no room for it.
pub fn grid_cells(columns: usize, spans: impl IntoIterator<Item = usize>) -> Vec<GridCell> {
    let (mut row, mut column) = (0, 0);
    let place = |span: usize| {
        let span = span.clamp(1, columns);
        if column + span > columns {
            row += 1;
            column = 0;
        }
        let cell = GridCell { row, column, span };
        column += span;
        cell
    };
    spans.into_iter().map(place).collect()
}

/// The tree a core works insets out over.
pub trait InsetTree {
    type Node: Clone + Eq + Hash;

    fn parent(&self, node: &Self::Node) -> Option<Self::Node>;

    /// What `node`, which has no parent, is offered: what its window keeps clear, on a core that
    /// lays its root out clear of it.
    fn at_root(&self, _node: &Self::Node) -> Sides {
        Sides::ZERO
    }

    /// Hands `offer` each child of `parent`, itself offered `offered`, with what it passes that
    /// child. One left out is offered none.
    fn pass(&self, parent: &Self::Node, offered: Sides, offer: &mut dyn FnMut(Self::Node, Sides));
}

/// What each node of a tree is offered, worked out for those asked about and what holds them, each
/// node's children once: all of them take no longer than the tree is large. It holds while the tree
/// does: `forget` drops it all, and `pass_again` follows one node that changed.
#[derive(Debug)]
pub struct Offers<N> {
    /// What the children of each in `passing` are offered.
    offered: HashMap<N, Sides>,
    /// The nodes that offered their children what they pass on, with those children.
    passing: HashMap<N, Vec<N>>,
}

impl<N> Default for Offers<N> {
    fn default() -> Self {
        Self {
            offered: HashMap::default(),
            passing: HashMap::default(),
        }
    }
}

impl<N: Clone + Eq + Hash> Offers<N> {
    pub fn forget(&mut self) {
        self.offered.clear();
        self.passing.clear();
    }

    pub fn offered(&mut self, tree: &impl InsetTree<Node = N>, node: N) -> Sides {
        // Up to the nearest that has offered its children what they get, or to the root.
        let mut unknown = Vec::new();
        let mut current = node.clone();
        while let Some(parent) = tree.parent(&current)
            && !self.passing.contains_key(&parent)
        {
            unknown.push(parent.clone());
            current = parent;
        }
        // And down again. Each offers every child, so no node's children are gone over twice.
        while let Some(parent) = unknown.pop() {
            let offered = self.known(tree, &parent);
            self.pass(tree, parent, offered);
        }
        self.known(tree, &node)
    }

    /// What `node` is offered, everything above it having passed on what it does.
    fn known(&self, tree: &impl InsetTree<Node = N>, node: &N) -> Sides {
        let known = self.offered.get(node).copied();
        known.unwrap_or_else(|| match tree.parent(node) {
            Some(_) => Sides::ZERO,
            None => tree.at_root(node),
        })
    }

    fn pass(&mut self, tree: &impl InsetTree<Node = N>, parent: N, passed: Sides) {
        let mut children = Vec::new();
        tree.pass(&parent, passed, &mut |child, passed| {
            self.offered.insert(child.clone(), passed);
            children.push(child);
        });
        self.passing.insert(parent, children);
    }

    /// `node` changed in itself or in which children it holds: what it passes on is worked out
    /// again, and what of its children pass on what they are offered otherwise.
    pub fn pass_again(&mut self, tree: &impl InsetTree<Node = N>, node: N) {
        let mut again = vec![node];
        while let Some(node) = again.pop() {
            let Some(children) = self.passing.remove(&node) else {
                continue;
            };
            let passing = |(child, _): &(N, Sides)| self.passing.contains_key(child);
            let before: Vec<(N, Sides)> = children
                .into_iter()
                .filter_map(|child| {
                    let offered = self.offered.remove(&child)?;
                    Some((child, offered))
                })
                .filter(passing)
                .collect();
            let offered = self.known(tree, &node);
            self.pass(tree, node, offered);
            let changed = before
                .into_iter()
                .filter(|(child, before)| self.known(tree, child) != *before);
            again.extend(changed.map(|(child, _)| child));
        }
    }

    /// `node` is gone: what its children were offered is dropped with it.
    pub fn let_go(&mut self, node: &N) {
        for child in self.passing.remove(node).into_iter().flatten() {
            self.offered.remove(&child);
        }
    }
}

#[cfg(test)]
mod tests;
