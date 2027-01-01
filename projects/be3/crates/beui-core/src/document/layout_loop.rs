//! The layout loop: laying the tree out until it settles, the boundaries layout did not
//! reach, and what is reported once laid out.

use be_lib_stable_hash::HashMap;

use super::*;

impl Document {
    pub(super) fn report_laid_out(&mut self) {
        for id in std::mem::take(&mut self.invalidated) {
            if self.arena.contains(id) {
                self.arena.invalidate_node(id);
            }
        }
        self.relay_moved_overlays();
        self.settle_insets();
        let reports = std::mem::take(&mut self.reports);
        match delaying_measurement() {
            true => self.measure_pending |= self.measures.pending(),
            false => self.publish_measurements(),
        }
        if reports.is_empty() {
            return;
        }
        crate::current::enter(self, || {
            for report in reports {
                report();
            }
        });
    }

    pub(super) fn log_unsettled(&self, watermark: usize) {
        if !cfg!(debug_assertions) {
            return;
        }
        let relaid: Vec<String> = self
            .arena
            .relaid_since(watermark)
            .iter()
            .filter(|id| self.arena.contains(**id))
            .take(8)
            .map(|id| {
                let names = self.component_names(*id).join(" in ");
                format!("{} {id:?} ({names})", self.node_kind(*id))
            })
            .collect();
        let message = format!(
            "beui: layout did not settle in {LAYOUTS_PER_FRAME} layouts; what each reported kept \
             changing the layout of {relaid:?}"
        );
        assert!(!failing_unsettled_layout(), "{message}");
        eprintln!("{message}");
    }

    pub(super) fn run_laid_out(&mut self) {
        if let Some(laid_out) = self.laid_out.clone() {
            crate::current::enter(self, || laid_out());
        }
    }

    pub(super) fn update_layout(&mut self, ctx: &Context, rect: Rect) -> usize {
        self.layout_frame = self.layout_frame.wrapping_add(1);
        if std::mem::take(&mut self.measure_pending) {
            self.publish_measurements();
        }
        let passes = self.lay_out_until_settled(ctx, rect);
        if self.measure_pending {
            ctx.request_repaint();
        }
        passes
    }

    pub(super) fn lay_out_until_settled(&mut self, ctx: &Context, rect: Rect) -> usize {
        let mut passes = 0;
        self.settle_insets();
        if self.needs_layout() {
            self.lay_out_tree(ctx, rect);
            self.point_again(ctx);
            passes += 1;
        }
        let mut watermark = self.arena.relaid_len();
        self.report_laid_out();
        self.run_laid_out();
        let mut reruns = 0;
        loop {
            if !self.needs_layout() {
                if !std::mem::take(&mut self.laid_out_again) || reruns >= HOOK_RUNS_PER_FRAME {
                    self.laid_out_again = false;
                    return passes;
                }
                reruns += 1;
                self.run_laid_out();
                continue;
            }
            self.laid_out_again = false;
            if passes + 1 >= LAYOUTS_PER_FRAME {
                self.log_unsettled(watermark);
                self.lay_out_tree(ctx, rect);
                ctx.request_repaint();
                return passes + 1;
            }
            self.lay_out_tree(ctx, rect);
            self.point_again(ctx);
            passes += 1;
            watermark = self.arena.relaid_len();
            self.report_laid_out();
            self.run_laid_out();
        }
    }

    pub(super) fn point_again(&mut self, ctx: &Context) {
        let rects = Rc::clone(&self.rects);
        crate::current::run_in(self, |document| {
            crate::interact::pointer::rehover(document, ctx, &rects);
            crate::interact::forward::reforward(document, ctx, &rects);
        });
    }

    pub(super) fn lay_out_tree(&mut self, ctx: &Context, rect: Rect) {
        self.layout_pass = self.layout_pass.wrapping_add(1);
        let rects = Rc::clone(&self.rects);
        self.placements.clear();
        self.lift_over_escapes();
        let mut removing = false;
        if let Some(root) = self.root {
            let painter = ctx.window_painter(ctx.drawing_window());
            let placed = &*rects;
            self.layout_parent = None;
            ((), removing) = crate::current::enter_holding_removals(self, || {
                crate::current::with_document(|document| {
                    document.refit_windows(ctx);
                    layout::layout(document, &painter, root, rect, placed);
                    document.lay_out_boundaries(ctx, placed);
                    document.place_moved_overlays(ctx, placed);
                })
            });
        }
        self.placements.clear();
        self.canvas_moves_from += self.canvas_moves.len() as u64;
        self.canvas_moves.clear();
        self.anchor_shift = 0.0;
        self.layout_revision = self.arena.layout_revision;
        if removing {
            self.drain_removals();
        }
        self.layout_pass = self.layout_pass.wrapping_add(1);
    }

    /// Laying one out can change what another holds, as a list does that shows a row again for
    /// another of its items, so it goes on until there are none.
    pub(super) fn lay_out_boundaries(&mut self, ctx: &Context, rects: &Rects) {
        let mut windows = HashMap::default();
        let mut changed_again = Vec::new();
        loop {
            let boundaries = self.arena.take_boundaries();
            if boundaries.is_empty() {
                break;
            }
            for boundary in boundaries {
                if !self.arena.contains(boundary) || !self.arena.unplaced(boundary) {
                    continue;
                }
                if self.reached_pass.get(&boundary) == Some(&self.layout_pass) {
                    changed_again.push(boundary);
                    continue;
                }
                self.lay_out_boundary(ctx, rects, boundary, &mut windows);
            }
        }
        self.arena.keep_boundaries(changed_again);
    }

    fn lay_out_boundary(
        &mut self,
        ctx: &Context,
        rects: &Rects,
        boundary: NodeId,
        windows: &mut HashMap<NodeId, WindowId>,
    ) {
        let (Some(placed), Some(held)) = (
            rects.placed(&boundary),
            self.placements.get(boundary).copied(),
        ) else {
            return;
        };
        let transform = rects.transform(held.given.space);
        let window = self.window_among(boundary, windows);
        let at_window = ctx.window_painter(window);
        let state = PainterState {
            origin: transform.offset,
            scale: transform.scale,
            space_clip: rects.space_clip(held.given.space),
            raster: at_window.state().raster,
            pixels_per_point: at_window.state().pixels_per_point,
            ..held.given
        };
        let painter = Painter::resumed(ctx.clone(), state);
        self.layout_parent = self.arena.parent(boundary);
        let viewport = self.window_viewport(window);
        let held = self.swap_window_viewport(viewport);
        layout::lay_out_at(self, &painter, boundary, placed.rect, rects);
        self.swap_window_viewport(held);
        self.layout_parent = None;
        self.placements.clear();
    }
}

/// Panics when a frame's layout has not settled after eight layouts, instead of
/// painting the last one and asking for another frame (debug builds log what kept
/// changing). Always on in beui-core's tests; be-sdk-test turns it on. It holds for
/// documents laid out on the calling thread only, so a test turning it on or off
/// leaves the tests running beside it alone.
pub fn fail_unsettled_layout(enabled: bool) {
    FAIL_UNSETTLED_LAYOUT.set(enabled);
}

thread_local! {
    static FAIL_UNSETTLED_LAYOUT: Cell<bool> = const { Cell::new(false) };
    static DELAY_MEASUREMENT: Cell<bool> =
        Cell::new(std::env::var_os("BEUI_DELAY_MEASUREMENT").is_some_and(|value| value == "1"));
}

/// Publishes `measure` and `measure_text` at the start of the next frame, as the
/// HTML core does, instead of after each layout of this one (also
/// `BEUI_DELAY_MEASUREMENT=1`), so native tests take the late path.
pub fn delay_measurement(enabled: bool) {
    DELAY_MEASUREMENT.set(enabled);
}

fn delaying_measurement() -> bool {
    DELAY_MEASUREMENT.get()
}

fn failing_unsettled_layout() -> bool {
    cfg!(test) || FAIL_UNSETTLED_LAYOUT.get()
}
