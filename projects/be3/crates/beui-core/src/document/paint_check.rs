//! The core's half of checking paint (`crate::paint_tools`): painting a window again from
//! scratch and naming the nodes where it differs, and the same of its accessibility tree.

use super::*;
use crate::layer::Within;

impl Document {
    pub(super) fn verify_paint(
        &mut self,
        ctx: &Context,
        tools: &dyn crate::paint_tools::PaintTools,
        checks: &[Check],
        everything: bool,
    ) {
        let counted = (
            self.work.painted_nodes.get(),
            self.work.replayed_nodes.get(),
        );
        let retained = self.paint_cache.replace(PaintCache::default());
        self.paint_cache.get_mut().lend_as(&retained);
        let painting = std::mem::take(&mut self.painting);
        let windows = std::mem::take(&mut self.windows.paintings);
        let escaped = std::mem::take(&mut self.escapes.paintings);
        let damage = std::mem::take(&mut self.damage);
        ctx.verifying_paint(true);
        self.paint(ctx);
        ctx.verifying_paint(false);
        let fresh_escaped = std::mem::replace(&mut self.escapes.paintings, escaped);
        let fresh_main = std::mem::replace(&mut self.painting, painting);
        let fresh_windows = std::mem::replace(&mut self.windows.paintings, windows);
        self.paint_cache.replace(retained);
        self.damage = damage;
        self.work.painted_nodes.set(counted.0);
        self.work.replayed_nodes.set(counted.1);
        let of = |paintings: &[(WindowId, Painting)], window: WindowId| {
            paintings
                .iter()
                .find(|(held, _)| *held == window)
                .map(|(_, painting)| painting.clone())
                .unwrap_or_default()
        };
        for check in checks {
            let (fresh, retained) = match check.window.is_main() {
                true => (fresh_main.clone(), self.painting.clone()),
                false if self.escapes.paints_into(check.window) => (
                    of(&fresh_escaped, check.window),
                    of(&self.escapes.paintings, check.window),
                ),
                false => (
                    of(&fresh_windows, check.window),
                    of(&self.windows.paintings, check.window),
                ),
            };
            self.verify_window(ctx, tools, check, &fresh, &retained, everything);
        }
    }

    pub(super) fn verify_window(
        &self,
        ctx: &Context,
        tools: &dyn crate::paint_tools::PaintTools,
        check: &Check,
        fresh: &[(Rc<Display>, Vec2)],
        retained: &[(Rc<Display>, Vec2)],
        everything: bool,
    ) {
        let Check {
            window,
            viewport,
            ref previous,
            ref region,
            moved,
        } = *check;
        assert!(
            fresh.len() == retained.len()
                && fresh
                    .iter()
                    .zip(retained)
                    .all(|((fresh, at), (retained, held))| at == held && fresh.same_tree(retained)),
            "the retained painting of {window:?} differs from painting from scratch: {:?} against {:?}",
            fresh
                .iter()
                .zip(retained)
                .find(|((fresh, at), (retained, held))| at != held || !fresh.same_tree(retained))
                .map(|((fresh, _), _)| format!(
                    "{:?}, {}",
                    fresh.node,
                    self.node_chain(fresh.node)
                )),
            fresh
                .iter()
                .map(|(display, at)| display.bounds.translate(*at))
                .collect::<Vec<_>>(),
        );
        let escaped = self.escapes.paints_into(window);
        let failures = tools.check(crate::paint_tools::PaintCheck {
            previous,
            retained,
            moved,
            viewport,
            region,
            pixels_per_point: ctx.window_pixels_per_point(window),
            escaped,
            everything,
        });
        for failure in failures {
            match failure {
                crate::paint_tools::PaintFailure::EscapedUndamaged { needed } => panic!(
                    "the painting of the escaped layer {window:?} changed with nothing damaged, so its host keeps showing the old one: {needed}",
                ),
                crate::paint_tools::PaintFailure::Outside { rect, why, node } => panic!(
                    "the painting of {window:?} changed outside the damaged region: {rect:?} ({why}, {}) is not within {:?}{}",
                    self.node_chain(node),
                    region.rects(),
                    match moved {
                        Some(moved) => format!(" (with {moved:?} copied)"),
                        None => String::new(),
                    },
                ),
            }
        }
    }

    /// Panics where `kept`, the accessibility tree as marks alone keep it, is not what `fresh`, made
    /// from nothing, is.
    /// Every node's nearest overlay as it is kept (`Document::within`) against a climb from it,
    /// which ends early only at a node climbed from before in the same check.
    pub(super) fn verify_within(&self) {
        let mut climbed: Vec<Option<Option<Within>>> = Vec::new();
        let mut path = Vec::new();
        for node in (0..).map_while(|index| self.arena.id_at(index)) {
            if !self.arena.contains(node) {
                continue;
            }
            let mut at = Some(node);
            let found = loop {
                let Some(id) = at else {
                    break None;
                };
                let slot = id.index() as usize;
                if let Some(Some(known)) = climbed.get(slot) {
                    break *known;
                }
                if let Some(overlay) = self.arena.made_as::<OverlayNode>(id) {
                    break Some(Within::Overlay(overlay));
                }
                if Some(id) == self.root {
                    break Some(Within::Root);
                }
                path.push(slot);
                at = self.arena.parent(id);
            };
            for slot in path.drain(..) {
                if climbed.len() <= slot {
                    climbed.resize(slot + 1, None);
                }
                climbed[slot] = Some(found);
            }
            let kept = self.within(node);
            assert_eq!(kept, found, "what {} is kept as in", self.node_chain(node));
        }
    }

    pub(crate) fn verify_accessibility(&self, kept: &AccessibilityTree, fresh: &AccessibilityTree) {
        if let Some((node, why)) = kept.differs_from(fresh) {
            let chain = node.map_or_else(String::new, |node| self.node_chain(node));
            panic!(
                "the kept accessibility tree differs from one made from scratch: {chain}: {why}"
            );
        }
    }

    /// `id` and the nodes it is in, nearest first, by kind and detail (`text "Save" in button in
    /// list …`), for a check's panic to say which node it means.
    pub(super) fn node_chain(&self, id: NodeId) -> String {
        const SHOWN: usize = 12;
        let mut chain = Vec::new();
        let mut at = Some(id);
        while let Some(node) = at.filter(|node| self.arena.contains(*node)) {
            if chain.len() == SHOWN {
                chain.push("…".to_owned());
                break;
            }
            let element = self.arena.get(node);
            chain.push(match element.detail() {
                Some(detail) => format!("{} {detail}", element.kind()),
                None => element.kind().to_owned(),
            });
            at = self.arena.parent(node);
        }
        match chain.is_empty() {
            true => "a node no longer in the document".to_owned(),
            false => chain.join(" in "),
        }
    }
}
