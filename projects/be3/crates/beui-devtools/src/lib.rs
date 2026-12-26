//! Development tools that watch a beui document paint, installed through beui-core's hooks
//! (`beui_core::paint_tools`): `PaintVerifier`, which checks every frame's retained painting
//! against painting from scratch and that it changed only where the frame damaged, and
//! `Flashes`, which keep what changed and what was painted again for the inspector to flash.

pub mod flash;
pub mod verify;

use std::cell::{Cell, RefCell};
use std::time::Instant;

use beui_core::paint_tools::{PaintCheck, PaintFailure, PaintFlashes, PaintTools};
use beui_types::{NodeId, Rect};

use crate::flash::FlashLog;

const OVER_REPAINT_FACTOR: f32 = 4.0;
const OVER_REPAINT_SLACK: f32 = 64.0 * 64.0;

/// A frame whose damage is over four times the area of the shapes that changed.
#[derive(Clone, Debug, PartialEq)]
pub struct OverRepaint {
    pub damaged: Vec<Rect>,
    pub changed: Vec<Rect>,
}

/// Checks every frame's painting (`beui_core::paint_tools::install_paint_tools`), matched node
/// by node, in whole pixels; and, when asked (or with `BEUI_OVER_REPAINT=1`), reports frames that
/// paint over four times what changed, to stderr and `take_over_repaints`.
pub struct PaintVerifier {
    detect_over_repaint: Cell<bool>,
    over_repaints: RefCell<Vec<OverRepaint>>,
}

impl Default for PaintVerifier {
    fn default() -> Self {
        Self::new()
    }
}

impl PaintVerifier {
    pub fn new() -> Self {
        Self {
            detect_over_repaint: Cell::new(std::env::var_os("BEUI_OVER_REPAINT").is_some()),
            over_repaints: RefCell::new(Vec::new()),
        }
    }

    pub fn detect_over_repaint(&self, enabled: bool) {
        self.detect_over_repaint.set(enabled);
    }

    pub fn take_over_repaints(&self) -> Vec<OverRepaint> {
        std::mem::take(&mut *self.over_repaints.borrow_mut())
    }
}

impl PaintTools for PaintVerifier {
    fn check(&self, check: PaintCheck<'_>) -> Vec<PaintFailure> {
        let PaintCheck {
            previous,
            retained,
            moved,
            viewport,
            region,
            pixels_per_point,
            escaped,
            everything,
        } = check;
        let old = verify::Seen::of(previous, moved.map(|moved| moved.from));
        let new = verify::Seen::of(retained, moved.map(|moved| moved.to()));
        let changes = verify::changes(&old, &new, moved);
        if escaped {
            return match everything || changes.needed.is_empty() || !region.is_empty() {
                true => Vec::new(),
                false => vec![PaintFailure::EscapedUndamaged {
                    needed: format!("{:?}", changes.needed),
                }],
            };
        }
        if !everything && moved.is_none() && self.detect_over_repaint.get() {
            let area = |region: &beui_types::geometry::Region| {
                region
                    .rects()
                    .iter()
                    .map(|rect| rect.width() * rect.height())
                    .sum::<f32>()
            };
            let needed = verify::changed_area(&old, &new).clipped(viewport);
            let (damaged, changed_area) = (area(region), area(&needed));
            if damaged > changed_area * OVER_REPAINT_FACTOR + OVER_REPAINT_SLACK {
                let report = OverRepaint {
                    damaged: region.rects().to_vec(),
                    changed: needed.rects().to_vec(),
                };
                eprintln!("beui over-repaint: {report:?}");
                self.over_repaints.borrow_mut().push(report);
            }
        }
        changes
            .needed
            .into_iter()
            .map(|(rect, why)| (rect.intersect(viewport), why))
            .filter(|(rect, _)| !verify::covered(*rect, region, pixels_per_point))
            .map(|(rect, why)| PaintFailure::Outside {
                rect,
                why: format!("{why:?}"),
                node: why.node(),
            })
            .collect()
    }
}

/// What a document's nodes changed and what it painted again, for the inspector to flash over
/// them, each kind only while tracked. Hand it to `Document::set_paint_flashes`.
#[derive(Default)]
pub struct Flashes {
    changes: RefCell<FlashLog<NodeId>>,
    damage: RefCell<FlashLog<Rect>>,
}

impl Flashes {
    pub fn track(&self, changes: bool, damage: bool) {
        self.changes.borrow_mut().set_enabled(changes);
        self.damage.borrow_mut().set_enabled(damage);
    }

    pub fn tracking(&self) -> bool {
        self.changes.borrow().enabled() || self.damage.borrow().enabled()
    }

    pub fn changes(&self) -> Vec<(NodeId, Instant)> {
        self.changes
            .borrow()
            .entries()
            .map(|(id, at)| (*id, at))
            .collect()
    }

    pub fn damage(&self) -> Vec<(Rect, Instant)> {
        self.damage
            .borrow()
            .entries()
            .map(|(rect, at)| (*rect, at))
            .collect()
    }

    pub fn flashing(&self) -> bool {
        !self.changes.borrow().is_empty() || !self.damage.borrow().is_empty()
    }
}

impl PaintFlashes for Flashes {
    fn record_change(&self, node: NodeId, at: Instant) {
        self.changes.borrow_mut().record(node, at);
    }

    fn record_damage(&self, rect: Rect, at: Instant) {
        self.damage.borrow_mut().record(rect, at);
    }

    fn prune(&self, now: Instant) {
        self.changes.borrow_mut().prune(now);
        self.damage.borrow_mut().prune(now);
    }
}
