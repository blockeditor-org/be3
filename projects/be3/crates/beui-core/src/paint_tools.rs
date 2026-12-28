//! Hooks for the development tools that watch a document paint (the `beui-devtools` crate):
//! a check of every frame's retained painting against painting from scratch, and the flashes
//! that show what changed and what was painted again. The core paints from scratch and finds
//! the nodes a failure names; what to compare, and what to keep, is the tool's.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use beui_types::geometry::Region;
use beui_types::{NodeId, Rect, Vec2};

use crate::display::Display;
use crate::frame_output::Moved;

/// A window's painting, as its displays and where each is drawn.
pub type Displays = [(Rc<Display>, Vec2)];

/// What a frame changed in a window's painting outside what it damaged.
pub enum PaintFailure {
    /// An escaped layer's painting changed with nothing damaged, so its host keeps showing the
    /// old one; `needed` says what changed.
    EscapedUndamaged { needed: String },
    /// `rect` changed outside the damage, for `why`, about `node`.
    Outside {
        rect: Rect,
        why: String,
        node: NodeId,
    },
}

/// One window of one frame to check: what it showed before, what it shows now (retained), and
/// what the frame damaged.
pub struct PaintCheck<'a> {
    pub previous: &'a Displays,
    pub retained: &'a Displays,
    pub moved: Option<Moved>,
    pub viewport: Rect,
    pub region: &'a Region,
    pub pixels_per_point: f32,
    /// Whether this is an escaped layer's painting, which its host shows.
    pub escaped: bool,
    /// Whether the frame damaged everything.
    pub everything: bool,
}

/// Checks each frame's painting. While one is installed (`install_paint_tools`), a document
/// paints every frame again from scratch and panics when the retained painting differs from
/// it, or when what `check` finds changed lies outside the damage. It makes its accessibility tree
/// again from scratch too, and panics where the kept one differs.
pub trait PaintTools {
    fn check(&self, check: PaintCheck<'_>) -> Vec<PaintFailure>;
}

/// Hears what a document's nodes changed and what it painted again, for flashes over them.
pub trait PaintFlashes {
    fn record_change(&self, node: NodeId, at: Instant);
    fn record_damage(&self, rect: Rect, at: Instant);
    /// Forgets what is older than a flash lasts.
    fn prune(&self, now: Instant);
}

thread_local! {
    static PAINT_TOOLS: RefCell<Option<Rc<dyn PaintTools>>> = const { RefCell::new(None) };
}

/// Checks the painting of every document painted on this thread (this thread only: tests run
/// side by side, each installing its own) with `tools`, or nothing.
/// Paints made for the check run while `Context::is_verifying_paint` is set, so a test counting
/// paints skips them.
pub fn install_paint_tools(tools: Option<Rc<dyn PaintTools>>) {
    PAINT_TOOLS.set(tools);
}

pub(crate) fn installed_paint_tools() -> Option<Rc<dyn PaintTools>> {
    PAINT_TOOLS.with_borrow(Clone::clone)
}
