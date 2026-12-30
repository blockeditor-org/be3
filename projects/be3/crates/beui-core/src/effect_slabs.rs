//! The slabs of the effect a window's host draws under it: its panes (`Document::effect_panes`) by
//! how they lie over each other and over what the window places among them.

use be_lib_stable_hash::HashMap;
use be_lib_ui_types::effect::{EffectPane, EffectSlab};
use beui_types::{HostTransform, NodeId, Rect, WindowId};

use crate::base::frame::FrameNode;
use crate::base::overlay::OverlayNode;
use crate::document::Document;
use crate::node::NodeOf;

/// The effect a window's host draws, by name: under each window, and under the layers that escape
/// each.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct HostedEffects {
    pub(crate) windows: HashMap<WindowId, &'static str>,
    pub(crate) escaped: HashMap<WindowId, &'static str>,
}

/// How far a pane may lie over something placed, in points, before it is over it: places are rounded.
const OVERLAP: f32 = 0.5;

/// A pane of an effect as `stack` places it.
struct Piece {
    own: Rect,
    /// Its `Document::paint_orders`: its layer, then where it is in that.
    order: Vec<usize>,
    pane: EffectPane,
    /// How many of what is placed lie under its slab, its layer, and how many slabs of those lie
    /// under this one.
    slab: (usize, usize, usize),
}

/// Sorts `panes` as they are painted and puts each in the lowest slab that lies over all of
/// `placed`, by its paint order and place, and of `panes` that it is painted over. One that another
/// holds is of the same slab.
fn stack(panes: &mut [Piece], mut placed: Vec<(Vec<usize>, Rect)>) {
    let layer = |order: &[usize]| order.first().copied().unwrap_or(0);
    placed.sort_by(|(left, _), (right, _)| left.cmp(right));
    panes.sort_by(|left, right| left.order.cmp(&right.order));
    for at in 0..panes.len() {
        let (before, rest) = panes.split_at_mut(at);
        let Piece {
            own, order, slab, ..
        } = &mut rest[0];
        let of = layer(order);
        let under = placed.iter().rposition(|(placed, rect)| {
            layer(placed) < of || *placed < *order && own.intersect(*rect).is_positive()
        });
        let over = before.iter().filter_map(|piece| {
            let (under, layer_, level) = piece.slab;
            let holds = order.starts_with(&piece.order);
            // What is held may be too thin to lie over anything.
            let over = holds || own.intersect(piece.own).is_positive();
            (over && layer(&piece.order) == of).then_some((
                under,
                layer_,
                level + usize::from(!holds),
            ))
        });
        *slab = over.fold((under.map_or(0, |last| last + 1), of, 0), Ord::max);
    }
}

impl Document {
    /// The slabs in `window` of the effect its host draws, as last painted, bottom first and in its
    /// points, each with how many of the nodes `placed` it lies over. A slab is of one of the
    /// window's layers, over what is placed in those beneath, with what is placed in its own on it,
    /// but for a pane drawn over some of that, as a bar floating over a page is, which is of another
    /// slab over the last of those.
    pub fn effect_slabs(&self, window: WindowId, placed: &[NodeId]) -> Vec<(usize, EffectSlab)> {
        let Some(effect) = self.painted_effects.windows.get(&window) else {
            return Vec::new();
        };
        self.slabs_of(effect, self.effect_panes(window), placed)
    }

    /// The slabs under the layer of `overlay`, which escapes its window to where `to_host` takes it,
    /// in host coordinates.
    pub(crate) fn escaped_slabs(
        &self,
        window: WindowId,
        overlay: NodeOf<OverlayNode>,
        to_host: HostTransform,
    ) -> Vec<EffectSlab> {
        let Some(effect) = self.painted_effects.escaped.get(&window) else {
            return Vec::new();
        };
        let slabs = self.slabs_of(effect, self.escaped_panes(effect, overlay), &[]);
        let slabs = slabs.into_iter();
        slabs
            .map(|(_, slab)| {
                slab.scaled(to_host.scale.x)
                    .translated(to_host.origin.to_vec2())
            })
            .collect()
    }

    /// What shows of the pane that the frame `node` is, with all it is the edge of.
    fn shows_of_pane(&self, node: NodeId) -> Option<Rect> {
        let shown = self.rects.visible(&node)?;
        let frame = self.arena.kind_of::<FrameNode>(node)?;
        let edge = self.arena.get_as::<FrameNode>(frame).is_edge();
        let around = edge.then(|| self.arena.parent(node)).flatten();
        let around = around.and_then(|around| self.rects.visible(&around));
        Some(around.map_or(shown, |around| shown.union(around)))
    }

    fn slabs_of(
        &self,
        effect: &str,
        panes: Vec<(NodeId, EffectPane)>,
        placed: &[NodeId],
    ) -> Vec<(usize, EffectSlab)> {
        if panes.is_empty() {
            return Vec::new();
        }
        let (mut nodes, panes): (Vec<NodeId>, Vec<EffectPane>) = panes.into_iter().unzip();
        nodes.extend(placed);
        let place = |node: &NodeId| self.node_rect(*node).unwrap_or(Rect::NOTHING);
        let mut orders = self.paint_orders(&nodes);
        let below = orders.split_off(panes.len()).into_iter();
        let below: Vec<(Vec<usize>, Rect)> = below.zip(placed.iter().map(place)).collect();
        let mut panes: Vec<Piece> = (nodes.iter().zip(orders))
            .zip(panes)
            .map(|((node, order), pane)| Piece {
                // As much of the frame as shows, without how far its pane reaches past its edges.
                own: self
                    .shows_of_pane(*node)
                    .map_or(Rect::NOTHING, |shown| shown.shrink(OVERLAP)),
                order,
                pane,
                slab: (0, 0, 0),
            })
            .collect();
        stack(&mut panes, below);
        panes.sort_by_key(|piece| piece.slab);
        let runs = panes.chunk_by(|piece, next| piece.slab == next.slab);
        runs.map(|run| {
            let slab = EffectSlab {
                effect: effect.to_owned(),
                panes: run.iter().map(|piece| piece.pane.clone()).collect(),
            };
            (run[0].slab.0, slab)
        })
        .collect()
    }
}
