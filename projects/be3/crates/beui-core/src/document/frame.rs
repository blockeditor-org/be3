//! A frame of the document: what it follows of its context, the input it takes, layout, what
//! it places after layout, paint and what it publishes, in that order (`show_content`).

use super::*;
use crate::damage::{Moves, Taken};
use crate::effect_slabs::HostedEffects;
use crate::escape::EscapedView;
use beui_types::{Key, KeyChord, Modifiers};

/// What a frame painted, for its windows and their escaped layers to be shown.
struct PaintedFrame {
    damage: Option<Taken>,
    moves: Moves,
    escaped: Vec<EscapedView>,
}

impl Document {
    pub fn show_content(&mut self, ctx: &Context, rect: Rect) {
        self.now = ctx.clock().now();
        self.follow_preferences(ctx.preferences().layers());
        if std::mem::take(&mut self.hidden) {
            ctx.report_damage(rect);
            self.conceal_embeds(false);
        }
        // An embed's listener hears only where the frame leaves it: one whose node moves to
        // another parent (a kept panel shown in another pane, its old pane removed by the
        // frame's input) is never heard unplaced on the way.
        let embeds: Vec<_> = self
            .embeds
            .iter()
            .filter_map(|embed| embed.upgrade())
            .collect();
        for embed in &embeds {
            embed.hold();
        }
        let mut measurement = FrameMeasurement::new();
        self.work.reset();
        let resized = self.follow_viewport(ctx, rect);
        self.follow_windows(ctx);
        self.follow_layer_spaces(ctx);
        self.begin_escapes();
        self.take_input(ctx, &mut measurement, resized);
        measurement.layout_passes =
            FrameMeasurement::measure(&mut measurement.timings.layout, || {
                let passes = self.lay_out_frame(ctx, rect);
                // Laid out here, what it made leaves nothing to the next frame.
                match self.ready_a_row(ctx, passes > 0) {
                    true => self.lay_out_frame(ctx, rect),
                    false => passes,
                }
            });
        for embed in embeds {
            embed.release();
        }
        self.place_after_layout(ctx);
        let reach = self.with_insets(WindowId::MAIN, rect);
        self.step_jumps();
        let painted = self.paint_frame(ctx, reach, &mut measurement);
        self.publish_frame(ctx, reach, measurement, painted);
    }

    /// Follows the viewport `rect` and the context's scale and fonts, relaying out or
    /// invalidating what they change; whether the viewport was resized.
    fn follow_viewport(&mut self, ctx: &Context, rect: Rect) -> bool {
        let scale = ctx.pixels_per_point();
        let fonts_generation = ctx.fonts_generation();
        let resized = self
            .viewport
            .as_ref()
            .is_some_and(|(old_ctx, old_rect, _)| {
                ctx.same(old_ctx) && old_rect.size() != rect.size()
            });
        let refonted =
            std::mem::replace(&mut self.fonts_generation, fonts_generation) != fonts_generation;
        if refonted
            || self
                .viewport
                .as_ref()
                .is_none_or(|(old_ctx, old_rect, old_scale)| {
                    !ctx.same(old_ctx) || *old_rect != rect || *old_scale != scale
                })
        {
            let reattached = refonted
                || self
                    .viewport
                    .as_ref()
                    .is_none_or(|(old_ctx, _, _)| !ctx.same(old_ctx));
            self.reattached.set(self.reattached.get() || reattached);
            let only_moved = !reattached
                && self
                    .viewport
                    .as_ref()
                    .is_some_and(|(_, _, old_scale)| *old_scale == scale);
            match only_moved {
                true => self.relay_for_viewport(),
                false => self.arena.invalidate(),
            }
            if self
                .viewport
                .as_ref()
                .is_none_or(|(old_ctx, _, _)| !ctx.same(old_ctx))
            {
                ::beui_reactive::wake_zone_with(self.zone, ctx.zone_waker(self.zone));
            }
            self.viewport = Some((ctx.clone(), rect, scale));
        }
        resized
    }

    /// The frame's input: accessibility actions, due timers, requested actions, file dialogs'
    /// answers and the pointer and keys, then what they ask of the context.
    fn take_input(&mut self, ctx: &Context, measurement: &mut FrameMeasurement, resized: bool) {
        FrameMeasurement::measure(&mut measurement.timings.accessibility, || {
            let actions = ctx.accessibility().take_actions(self.accessibility_id);
            if !actions.is_empty() {
                crate::current::run_in(self, |document| {
                    for request in actions {
                        document.handle_accessibility_action(request);
                    }
                });
            }
        });

        // A frame may come much later than its input: what was due before the first happens before
        // it, and the rest once all of it is handled, unless that stopped it.
        let first = ctx.input(|input| input.first_happened(self.now));
        crate::current::run_in(self, |document| {
            document.open_frame();
            if let Some(first) = first {
                document.fire_due_timers(first);
            }
        });
        self.hand_over_actions(ctx);
        self.deliver_file_dialogs(ctx);

        {
            FrameMeasurement::measure(&mut measurement.timings.interaction, || {
                if let Some(root) = self.root {
                    let rects = Rc::clone(&self.rects);
                    interact::interact(self, ctx, &rects, root);
                }
            });
        }
        crate::current::run_in(self, |document| document.fire_due_timers(document.now));
        if let Some(interacted) = self.interaction_done.clone() {
            crate::current::enter(self, || interacted());
        }
        self.dismiss_layers(ctx);
        if self.wants_back || self.dragging() {
            ctx.requests().handle_back();
        }
        if let Some(end) = self.tabbed_past.take() {
            ctx.tabbed_past(end);
        }
        let layers = self.layers();
        let focused_modal = self
            .input
            .focused
            .and_then(|focused| self.layer_of(&layers, focused))
            .is_some_and(|layer| layer > 0 && layers[layer].kind != crate::layer::LayerKind::Pass);
        if layers.takes_keyboard() || focused_modal {
            ctx.text_input().want_keyboard();
        }
        self.input
            .intercepted_keys
            .read_only()
            .with_untracked(|chords| ctx.intercept_keys(chords));
        // What is carried is put down by Escape whatever has the keyboard: an editor shown over
        // the document, too.
        if self.dragging() {
            ctx.intercept_keys(&[KeyChord::new(Key::Escape, Modifiers::NONE)]);
        }

        if self.requests.send_asked(ctx) {
            self.input.paste_for = Some(self.input.focused);
        }
        ctx.requests().accept_pastes(&self.paste_formats());
        ctx.keep_keys(self.clipboard_keys(), self.focus_has_caret());
        let window_resized = std::mem::take(&mut self.windows.focus_resized);
        if (resized || window_resized) && self.focus_takes_text() {
            self.reveal_focus(beui_types::OffsetMove::Puts);
        }
    }

    /// Lays out until settled, firing the timers that came due meanwhile; the passes it took.
    fn lay_out_frame(&mut self, ctx: &Context, rect: Rect) -> usize {
        let mut passes = self.update_layout(ctx, rect);
        // A timer started during the frame and due already (a zero-delay one, started
        // by what the frame's input, effects or layout changed) is work due now: the
        // frame fires it once laid out and lays out what it changed, rather than
        // leaving it to a frame that asks for no time and so, with the clock stopped,
        // to whatever else draws one.
        for _ in 0..LATE_TIMER_ROUNDS {
            if !crate::current::run_in(self, |document| document.fire_left_timers()) {
                break;
            }
            passes += self.update_layout(ctx, rect);
        }
        passes
    }

    /// What layout placed that the frame hands on: escapes, embeds, windows, the keyboard's
    /// window and the input method's area.
    fn place_after_layout(&mut self, ctx: &Context) {
        // After layout, in which a field may have come to be.
        ctx.requests().show_masked(self.masked_fields.get() > 0);
        self.sync_escapes();
        crate::current::run_in(self, Document::refresh_inert_embeds);
        self.ask_for_windows(ctx);
        let layers = self.layers();
        let keyboard_window = match self.input.focused {
            Some(focused) => self.window_of(focused),
            None if layers.takes_keyboard() => layers[layers.keyboard()].window,
            None => WindowId::MAIN,
        };
        ctx.set_keyboard_window(keyboard_window);
        if self.input().has_keyboard()
            && let Some(area) = self.focused_ime_area()
        {
            ctx.text_input().set_ime_area(Some(area));
        }
        for window in self.every_sample_windows() {
            ctx.windows().want_every_sample(window);
        }
        if let Some(window) = crate::interact::pointer::finger_kept_in(self) {
            ctx.windows().keep_finger(window);
        }
    }

    /// Paints what changed, settles the damage and moves of each window, and checks the
    /// painting when paint tools are installed.
    fn paint_frame(
        &mut self,
        ctx: &Context,
        rect: Rect,
        measurement: &mut FrameMeasurement,
    ) -> PaintedFrame {
        let now = self.now;
        if let Some(flashes) = &self.flashes {
            flashes.prune(now);
        }
        let effects = HostedEffects {
            windows: ctx.windows().hosted_effects(),
            escaped: self.escapes.effects(),
        };
        let hosted_anew = self.painted_effects != effects;
        self.painted_effects = effects;
        // What is drawn of a window follows its effect by itself (`PainterState::effect`).
        if self.arena.take_everything() {
            self.damage.everything();
            self.paint_cache.get_mut().clear();
        }
        self.raise_handled();
        self.hang_handles();
        let released = self.arena.take_released();
        for id in self.arena.take_changed() {
            if let Some(flashes) = &self.flashes {
                flashes.record_change(id, now);
            }
        }
        let mut repaints = self.arena.take_repaints();
        let cache = self.paint_cache.get_mut();
        repaints.extend(cache.take_due(now));
        cache.mark(&repaints, &self.arena);
        self.arena.recycle(released);
        let mut window_damage = None;
        let mut window_moves = Moves::default();
        let mut views = None;
        if !repaints.is_empty() || self.paint_revision != self.arena.revision || hosted_anew {
            measurement.painted = true;
            let tools = crate::paint_tools::installed_paint_tools();
            let previous = tools.is_some().then(|| {
                (
                    self.painting.clone(),
                    self.windows.paintings.clone(),
                    self.escapes.paintings.clone(),
                )
            });
            FrameMeasurement::measure(&mut measurement.timings.paint, || self.paint(ctx));
            self.paint_revision = self.arena.revision;
            let cache = self.paint_cache.get_mut();
            let mut moves = cache.take_moves();
            let mut stale = cache.take_stale();
            let mut taken = self.damage.take();
            let everything = taken.is_everything();
            let escaped = self.escaped_views(ctx);
            let region = taken.of(WindowId::MAIN, rect);
            let (region, moved) = match everything {
                true => (region, None),
                false => self.settle_moves(WindowId::MAIN, &moves, &stale, region, rect),
            };
            if !everything {
                for view in &escaped {
                    let mut held = Region::NOTHING;
                    for rect in taken.of(view.paint, Rect::EVERYTHING).rects() {
                        held.add(view.to_host.rect(*rect));
                    }
                    let shown = |window: WindowId| window == view.paint;
                    let stale = stale.iter_mut().filter(|stale| shown(stale.window));
                    for stale in stale.filter(|stale| stale.rect.is_positive()) {
                        stale.rect = view.to_host.rect(stale.rect);
                    }
                    let moves = moves.iter_mut().filter(|moved| shown(moved.window));
                    for moved in moves.filter(|moved| moved.viewport.is_positive()) {
                        moved.viewport = view.to_host.rect(moved.viewport);
                        moved.by = moved.by * view.to_host.scale;
                    }
                    taken.set(view.paint, held);
                }
                let windows = self.open_windows().into_iter();
                let windows = windows
                    .filter_map(|window| Some((window, self.window_rect(window)?)))
                    .chain(escaped.iter().map(|view| (view.paint, view.layer.rect)));
                for (window, viewport) in windows {
                    let held = taken.of(window, viewport);
                    let (settled, moved) =
                        self.settle_moves(window, &moves, &stale, held, viewport);
                    taken.set(window, settled);
                    if let Some(moved) = moved {
                        window_moves.add(window, moved);
                    }
                }
            }
            if let (Some((painting, windows, layers)), Some(tools)) = (previous, tools) {
                let mut checks = vec![Check {
                    window: WindowId::MAIN,
                    viewport: rect,
                    previous: painting,
                    region,
                    moved,
                    pixels_per_point: ctx.window_pixels_per_point(WindowId::MAIN),
                }];
                let open = self.open_windows();
                for (window, painting) in windows {
                    if !open.contains(&window) {
                        continue;
                    }
                    let Some(viewport) = self.window_rect(window) else {
                        continue;
                    };
                    checks.push(Check {
                        window,
                        viewport,
                        previous: painting,
                        region: taken.of(window, viewport),
                        moved: window_moves.of(window),
                        pixels_per_point: ctx.window_pixels_per_point(window),
                    });
                }
                for (window, painting) in layers {
                    let Some(view) = escaped.iter().find(|view| view.paint == window) else {
                        continue;
                    };
                    let viewport = view.layer.rect;
                    let (region, moved) = match view.stands {
                        true => (taken.of(window, viewport), window_moves.of(window)),
                        false => (viewport.into(), None),
                    };
                    checks.push(Check {
                        window,
                        viewport,
                        previous: painting,
                        region,
                        moved,
                        pixels_per_point: view.pixels_per_point,
                    });
                }
                self.verify_paint(ctx, &*tools, &checks, everything);
            }
            window_damage = Some(taken);
            views = Some(escaped);
            if let Some(flashes) = &self.flashes {
                for damaged in region.rects() {
                    flashes.record_damage(*damaged, now);
                }
            }
            match moved {
                Some(moved) => {
                    let roots = self.painting.iter().map(|(display, _)| Rc::clone(display));
                    ctx.report_move(moved, roots.collect(), region);
                }
                None => {
                    for damaged in region.rects() {
                        ctx.report_damage(*damaged);
                    }
                }
            }
            self.next_paint = self.paint_cache.get_mut().next_deadline();
        }
        PaintedFrame {
            damage: window_damage,
            moves: window_moves,
            escaped: views.unwrap_or_else(|| self.escaped_views(ctx)),
        }
    }

    /// Shows the painting and the windows, asks for the next frame, and publishes overflows,
    /// file dialogs, accessibility and the frame's performance.
    fn publish_frame(
        &mut self,
        ctx: &Context,
        rect: Rect,
        mut measurement: FrameMeasurement,
        painted: PaintedFrame,
    ) {
        let PaintedFrame {
            damage,
            moves,
            escaped,
        } = painted;
        if let Some(deadline) = self.next_paint {
            ctx.request_repaint_after(deadline.saturating_duration_since(self.now));
        }
        self.timers.close_frame();
        if let Some(deadline) = self.timers.next_due() {
            ctx.request_repaint_after(deadline.saturating_duration_since(self.now));
        }
        if self.animations.get() > 0 || self.jumps.any() {
            ctx.note_animating();
        }
        if self.jumps.any() {
            ctx.request_repaint_after(std::time::Duration::ZERO);
        }
        self.ask_to_ready_rows(ctx);
        ctx.show_painting(&self.painting, rect);
        self.show_windows(ctx, damage.as_ref(), &moves);
        self.publish_escapes(ctx, escaped, damage.as_ref(), &moves);
        if !ctx.drive().overflows_wanted() {
            self.out_of_bounds = None;
        } else {
            if measurement.painted || measurement.layout_passes > 0 || self.out_of_bounds.is_none()
            {
                self.out_of_bounds = Some(self.window_overflows());
            }
            ctx.report_overflows(self.out_of_bounds.as_deref().unwrap_or_default());
        }
        self.requests.send_file_dialogs(ctx);
        FrameMeasurement::measure(&mut measurement.timings.accessibility, || {
            let full = !ctx.accessibility().known(self.accessibility_id);
            let asked = ctx.accessibility().asked();
            if let Some(fragment) = self.accessibility_update(full, &asked) {
                ctx.accessibility().publish(self.accessibility_id, fragment);
            }
        });
        measurement.work = self.work.gathered();
        let shapes = self.painting.iter().map(|(display, _)| display.count).sum();
        let frame = measurement.finish(self.arena.len(), shapes);
        self.performance.record(frame);
    }

    pub(super) fn paint(&mut self, ctx: &Context) {
        let mut roots = Vec::new();
        if let Some(root) = self.root.filter(|_| ctx.shows_window(ctx.drawing_window())) {
            self.paint_cache.get_mut().paint_into(WindowId::MAIN);
            paint::paint(
                self,
                &ctx.window_painter(ctx.drawing_window())
                    .over_effect(self.painted_effects.windows.get(&WindowId::MAIN).copied()),
                &self.rects,
                root,
            );
            roots.push((WindowId::MAIN, root));
        }
        let layers = self.layers();
        let open = self.open_windows();
        for layer in layers.iter().skip(1) {
            let Some(overlay) = layer.overlay else {
                continue;
            };
            let shown = match layer.window.is_main() {
                true => ctx.windows().shows_main(),
                false => open.contains(&layer.window),
            };
            if !shown {
                continue;
            }
            // An escaped layer's host fills its scrim (`EscapedLayer::scrim`).
            let scrim = (!layer.escapes).then(|| self.overlay_scrim(overlay));
            let content = self.overlay_content(overlay);
            let beak = self.overlay_beak(overlay);
            let window = ctx.window_painter(layer.window);
            let effects = match layer.escapes {
                true => &self.painted_effects.escaped,
                false => &self.painted_effects.windows,
            };
            let painter = window.over_effect(effects.get(&layer.window).copied());
            let into = match layer.escapes {
                true => self.escapes.paint_window(overlay).unwrap_or(layer.window),
                false => layer.window,
            };
            self.paint_cache.get_mut().paint_into(into);
            let zoomed = layer
                .escapes
                .then(|| {
                    self.arena
                        .get_as::<crate::base::overlay::OverlayNode>(overlay)
                        .escape_zoom()
                })
                .flatten()
                .map(|(by, zoom)| {
                    painter.zoomed(
                        crate::node::SpaceId::inside(overlay.id(), 1),
                        by,
                        zoom,
                        Rect::EVERYTHING,
                    )
                });
            for root in [scrim, content, beak].into_iter().flatten() {
                if self.rects.contains_key(&root) {
                    let painter = zoomed.as_ref().unwrap_or(&painter);
                    paint::paint(self, painter, &self.rects, root);
                    roots.push((into, root));
                }
            }
        }
        let cache = self.paint_cache.get_mut();
        cache.settle_roots(&roots);
        if cache.take_recorded() {
            let mut main = Vec::new();
            let mut windows: Vec<(WindowId, Painting)> = Vec::new();
            let mut escaped: Vec<(WindowId, Painting)> = Vec::new();
            for (window, root) in &roots {
                let Some(painted) = cache.painting_of(*root) else {
                    continue;
                };
                let into = match self.escapes.paints_into(*window) {
                    true => &mut escaped,
                    false => &mut windows,
                };
                match window.is_main() {
                    true => main.push(painted),
                    false => match into.iter_mut().find(|(id, _)| id == window) {
                        Some((_, painting)) => painting.push(painted),
                        None => into.push((*window, vec![painted])),
                    },
                }
            }
            self.painting = main;
            self.windows.paintings = windows;
            self.escapes.paintings = escaped;
        }
        self.damage.add_regions(cache.take_damage());
    }

    pub(super) fn settle_moves(
        &self,
        window: WindowId,
        moves: &[paint::Move],
        stale: &[paint::Stale],
        region: Region,
        viewport: Rect,
    ) -> (Region, Option<Moved>) {
        let moves: Vec<&paint::Move> = moves
            .iter()
            .filter(|moved| moved.window == window)
            .collect();
        let stale: Vec<&paint::Stale> = stale
            .iter()
            .filter(|stale| stale.window == window)
            .collect();
        let painting = match window.is_main() {
            true => self.painting.as_slice(),
            false => self
                .windows
                .paintings
                .iter()
                .chain(&self.escapes.paintings)
                .find(|(held, _)| *held == window)
                .map_or(&[][..], |(_, painting)| painting.as_slice()),
        };
        let shown_area = |moved: &paint::Move| {
            let visible = moved.viewport.intersect(viewport);
            visible.width().max(0.0) * visible.height().max(0.0)
        };
        let Some(largest) =
            (0..moves.len()).max_by(|a, b| shown_area(moves[*a]).total_cmp(&shown_area(moves[*b])))
        else {
            let mut region = region;
            for stale in &stale {
                region.add(stale.rect.intersect(viewport));
            }
            return (region, None);
        };
        let mut region = region;
        for (index, moved) in moves.iter().enumerate() {
            if index != largest {
                region.add(moved.viewport.intersect(viewport));
            }
        }
        let only = moves[largest];
        let visible = only.viewport.intersect(viewport);
        let (fixed, inner) = paint::fixed_damage(painting, only.space, visible, only.by);
        let shown = visible.intersect(inner);
        let landed = shown.intersect(shown.translate(only.by));
        let source = landed.translate(-only.by);
        let cache = self.paint_cache.borrow();
        let mut damaged: Vec<Rect> = region.rects().to_vec();
        for stale in &stale {
            damaged.push(stale.rect);
            if !cache.scrolls_within(stale.scroll, only.space) {
                damaged.push(stale.rect.intersect(source).translate(only.by));
            }
        }
        damaged.extend(fixed.rects().iter().copied());
        let mut settled = Region::NOTHING;
        for rect in paint::uncovered(visible, shown)
            .into_iter()
            .chain(paint::uncovered(shown, landed))
        {
            settled.add(rect);
        }
        for rect in damaged {
            settled.add(rect.intersect(shown));
            for outside in paint::uncovered(rect, visible) {
                settled.add(outside);
            }
        }
        if !landed.is_positive()
            || settled
                .rects()
                .iter()
                .any(|rect| rect.contains_rect(landed))
        {
            settled.add(visible);
            return (settled, None);
        }
        let moved = Moved {
            from: source,
            by: only.by,
        };
        (settled, Some(moved))
    }
}
