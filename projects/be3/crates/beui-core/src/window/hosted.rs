//! Top-level windows: one `Document`, one reactive graph and one focus across every
//! window a program shows. A window is an `OverlayNode` carrying a `WindowSpec`; each
//! `Layer` names its window, and every window's rectangle starts at the origin, so
//! damage, scroll copies and hit testing are kept apart per window.

use std::rc::Rc;

use be_lib_stable_hash::{HashMap, HashSet};
use beui_reactive::{Get, Set};

use crate::base::overlay::OverlayNode;
use crate::context::Context;
use crate::damage::{Moves, Taken};
use crate::display::Display;
use crate::document::Document;
use crate::layer::Layers;
use crate::node::{ANCESTOR_LIMIT, NodeOf};
use beui_types::NodeId;
use beui_types::geometry::Region;
use beui_types::{Pos2, Rect, Vec2};

use beui_types::{WindowId, WindowPlacement, WindowReport, WindowRequest};

pub(crate) type Painting = Vec<(Rc<Display>, Vec2)>;

/// What Tab and the keys nothing focused takes stay within (`WindowSpec::group`).
#[derive(PartialEq)]
enum KeyView {
    Group(u64),
    Window(WindowId),
}

/// A document's windows (`Document::windows`): views read and follow what its host does with them
/// through these methods; its fields are private to beui-core.
pub struct DocumentWindows {
    nodes: Vec<(WindowId, NodeOf<OverlayNode>)>,
    opens: ::beui_reactive::OwnedSignal<bool>,
    placed: ::beui_reactive::OwnedSignal<bool>,
    top_level: ::beui_reactive::OwnedSignal<Option<WindowPlacement>>,
    asked: Vec<WindowId>,
    wanted: HashMap<WindowId, Vec2>,
    hung: HashMap<WindowId, WindowPlacement>,
    casts: HashMap<WindowId, (beui_types::WindowRole, beui_types::WindowLevel)>,
    closed_by_host: HashSet<WindowId>,
    requests: Vec<WindowRequest>,
    shown: HashMap<WindowId, Vec2>,
    pub(crate) paintings: Vec<(WindowId, Painting)>,
    pub(crate) viewport: Option<(WindowId, Rect)>,
    /// The windows being laid out, outermost first, with the rects they are laid out in: while
    /// one is, its node is out of the arena, so an overlay inside it shown in it (or in a window
    /// around it) finds it here.
    laying: Vec<(WindowId, Rect)>,
    /// The node each window had focused when the keyboard left it, with where it was among the
    /// window's focusables in order (`Document::keep_focus`).
    kept_focus: HashMap<WindowId, (NodeId, Option<usize>)>,
    host_focused: Option<WindowId>,
    /// The window whose view answers the key the host intercepted, while it does.
    pub(crate) intercepts: Option<WindowId>,
    pub(crate) focus_resized: bool,
    pub(crate) appearances: HashMap<WindowId, be_lib_window_system::window::Appearance>,
    fit_nodes: HashMap<WindowId, crate::window::WindowFit>,
    fitted: HashMap<WindowId, Vec2>,
    pub(crate) fullscreen: ::beui_reactive::OwnedSignal<bool>,
}

impl Default for DocumentWindows {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            opens: ::beui_reactive::OwnedSignal::new(false),
            placed: ::beui_reactive::OwnedSignal::new(false),
            top_level: ::beui_reactive::OwnedSignal::new(None),
            asked: Vec::new(),
            wanted: HashMap::default(),
            hung: HashMap::default(),
            casts: HashMap::default(),
            closed_by_host: HashSet::default(),
            requests: Vec::new(),
            shown: HashMap::default(),
            paintings: Vec::new(),
            viewport: None,
            laying: Vec::new(),
            kept_focus: HashMap::default(),
            host_focused: None,
            intercepts: None,
            focus_resized: false,
            appearances: HashMap::default(),
            fit_nodes: HashMap::default(),
            fitted: HashMap::default(),
            fullscreen: ::beui_reactive::OwnedSignal::new(false),
        }
    }
}

impl DocumentWindows {
    /// Whether its host opens every window it asks for, as that changes.
    pub fn watch_opens(&self) -> ::beui_reactive::ReadSignal<bool> {
        self.opens.read_only()
    }

    /// Whether its host shows only the windows it places, as that changes.
    pub fn watch_placed(&self) -> ::beui_reactive::ReadSignal<bool> {
        self.placed.read_only()
    }

    /// Where a window opens to be a top-level one beside the main one (`Windows::top_level`), as
    /// that changes.
    pub fn watch_top_level(&self) -> ::beui_reactive::ReadSignal<Option<WindowPlacement>> {
        self.top_level.read_only()
    }

    /// Whether its main window fills its screen, as that changes.
    pub fn watch_fullscreen(&self) -> ::beui_reactive::ReadSignal<bool> {
        self.fullscreen.read_only()
    }

    pub(crate) fn note(&mut self, id: WindowId, overlay: NodeOf<OverlayNode>) {
        self.nodes
            .retain(|(held, node)| *held != id && *node != overlay);
        self.nodes.push((id, overlay));
    }
}

impl Document {
    pub(crate) fn opens_windows(&self) -> bool {
        self.windows.opens.get_untracked() || self.windows.placed.get_untracked()
    }

    pub(crate) fn hosts_window(&self, spec: &beui_types::WindowSpec) -> bool {
        self.windows.opens.get_untracked()
            || (self.windows.placed.get_untracked()
                && matches!(spec.placement, WindowPlacement::Host(_)))
    }

    /// Whether `window` is a top-level one the platform opened beside the main one on request.
    pub(crate) fn stands_alone(&self, window: WindowId) -> bool {
        let top_level = self.windows.top_level.get_untracked();
        self.windows.placed.get_untracked()
            && top_level.is_some()
            && self.window_node(window).is_some_and(|node| {
                let spec = self.arena.get_as::<OverlayNode>(node).window.as_ref();
                spec.map(|spec| &spec.placement) == top_level.as_ref()
            })
    }

    /// The window of this document an overlay asked to be shown in `window` is shown in, where
    /// windows are hosted: that window, or the main one when this document holds no window of
    /// that id, as when it is the window of another document this one is drawn in (an app's
    /// editor in the region its platform opened for it).
    ///
    /// Only such a foreign id maps to main: every window this document opens is held (its node
    /// noted as it opens, and found in `laying` while it is out of the arena being laid out), so
    /// one of its own is never taken for another.
    pub(crate) fn shown_window(&self, window: WindowId) -> Option<WindowId> {
        let held = window.is_main()
            || self
                .windows
                .laying
                .iter()
                .any(|(laying, _)| *laying == window)
            || self.window_node(window).is_some();
        self.opens_windows().then_some(match held {
            true => window,
            false => WindowId::MAIN,
        })
    }

    /// Where the open windows of its own placed over `window` are, in its points: through
    /// where the host shows both once it said, else where they were placed.
    pub(crate) fn windows_over(&self, window: WindowId) -> Vec<Rect> {
        let origin = |id| self.context().and_then(|ctx| ctx.windows().origin(id));
        self.windows
            .nodes
            .iter()
            .filter(|(_, node)| self.contains(*node))
            .filter_map(|(id, node)| {
                let held = self.arena.get_as::<OverlayNode>(*node);
                let spec = held
                    .window
                    .as_ref()
                    .filter(|spec| self.hosts_window(spec))?;
                let WindowPlacement::Over { window: over, at } = spec.placement else {
                    return None;
                };
                if over != window || !held.is_open() {
                    return None;
                }
                let at = match (origin(*id), origin(window)) {
                    (Some(shown), Some(under)) => Pos2::ZERO + (shown - under),
                    _ => at,
                };
                Some(Rect::from_min_size(at, self.window_size(*id)?))
            })
            .collect()
    }

    pub(crate) fn shown_in(&self, overlay: NodeOf<OverlayNode>) -> Option<WindowId> {
        self.arena
            .get_as::<OverlayNode>(overlay)
            .shown_in
            .and_then(|window| self.shown_window(window))
    }

    pub(crate) fn real_window(&self, overlay: NodeOf<OverlayNode>) -> Option<WindowId> {
        self.arena
            .get_as::<OverlayNode>(overlay)
            .window
            .as_ref()
            .filter(|window| self.hosts_window(window))
            .map(|window| window.id)
    }

    pub(crate) fn window_node(&self, window: WindowId) -> Option<NodeOf<OverlayNode>> {
        self.windows
            .nodes
            .iter()
            .find(|(id, node)| {
                *id == window
                    && self.contains(*node)
                    && self
                        .arena
                        .get_as::<OverlayNode>(*node)
                        .window
                        .as_ref()
                        .is_some_and(|spec| spec.id == window)
            })
            .map(|(_, node)| *node)
    }

    /// Always `WindowId::MAIN` unless the host opens windows, so on the HTML core and in a
    /// host that shows windows as overlays everything is in the main window.
    pub fn window_of(&self, node: NodeId) -> WindowId {
        if !self.opens_windows() {
            return WindowId::MAIN;
        }
        self.window_near(node, None)
    }

    /// As `window_of`, where many nodes are asked of: `seen` is what was found so far, so what is
    /// above several of them is gone over once.
    pub(crate) fn window_among(
        &self,
        node: NodeId,
        seen: &mut HashMap<NodeId, WindowId>,
    ) -> WindowId {
        match self.opens_windows() {
            true => self.window_near(node, Some(seen)),
            false => WindowId::MAIN,
        }
    }

    fn window_near(&self, node: NodeId, seen: Option<&mut HashMap<NodeId, WindowId>>) -> WindowId {
        let window = self.arena.nearest(node, seen, |id| {
            if self.arena.current(id) && self.arena.try_get(id).is_none() {
                return Some(self.viewport_window());
            }
            let overlay = self.arena.kind_of::<OverlayNode>(id);
            overlay
                .and_then(|overlay| self.window_by(overlay))
                .or((Some(id) == self.root).then_some(WindowId::MAIN))
        });
        window.unwrap_or(WindowId::MAIN)
    }

    fn window_by(&self, overlay: NodeOf<OverlayNode>) -> Option<WindowId> {
        self.real_window(overlay).or_else(|| self.shown_in(overlay))
    }

    pub fn window_hosts(&self) -> Vec<(WindowId, WindowId)> {
        self.windows
            .nodes
            .iter()
            .filter(|(_, node)| self.contains(*node))
            .map(|(id, node)| (*id, self.window_of((*node).into())))
            .collect()
    }

    /// The window keys go to: the focused node's, else the one the host focused last.
    pub fn key_window(&self) -> Option<WindowId> {
        if !self.opens_windows() {
            return None;
        }
        self.input
            .focused
            .map(|focused| self.window_of(focused))
            .or(self.windows.host_focused)
    }

    /// The view `node` is in for the keyboard: the outermost window around it, or that window's
    /// group; `None` in the main window.
    fn view_of(&self, node: NodeId) -> Option<KeyView> {
        std::iter::successors(Some(node), |id| self.arena.parent(*id))
            .take(ANCESTOR_LIMIT)
            .filter_map(|id| self.arena.kind_of::<OverlayNode>(id))
            .filter(|overlay| self.real_window(*overlay).is_some())
            .last()
            .and_then(|overlay| self.arena.get_as::<OverlayNode>(overlay).window.as_ref())
            .map(|window| match window.group {
                Some(group) => KeyView::Group(group),
                None => KeyView::Window(window.id),
            })
    }

    /// Whether `node` is in the view that has the keyboard.
    pub(crate) fn in_key_view(&self, node: NodeId) -> bool {
        self.key_window()
            .is_none_or(|window| self.view_of(node) == self.view_of_window(window))
    }

    /// Whether `window` is of the view that has the keyboard, or that a key its host intercepted is
    /// for.
    pub fn window_in_key_view(&self, window: WindowId) -> bool {
        (self.windows.intercepts)
            .or_else(|| self.key_window())
            .is_none_or(|key| self.windows_in_one_view(window, key))
    }

    /// Whether both windows are of one view.
    pub fn windows_in_one_view(&self, one: WindowId, other: WindowId) -> bool {
        self.view_of_window(one) == self.view_of_window(other)
    }

    fn view_of_window(&self, window: WindowId) -> Option<KeyView> {
        self.window_node(window)
            .and_then(|root| self.view_of(root.into()))
    }

    /// Whether `node` is around the window keys go to, as an editor's scope is around the window
    /// of its view.
    pub(crate) fn around_key_window(&self, node: NodeId) -> bool {
        self.key_window()
            .and_then(|window| self.window_node(window))
            .is_some_and(|window| self.is_within(window.into(), node))
    }

    /// One window's layers, its own at index 0. Hit testing, press claims and forwarding
    /// use it, so a press in one window never reaches another's nodes at the same
    /// coordinates.
    pub fn window_layers(&self, window: WindowId) -> Option<Layers> {
        let layers = self.layers();
        self.layer_state.of_window(&layers, window)
    }

    pub(crate) fn window_size(&self, window: WindowId) -> Option<Vec2> {
        let node = self.window_node(window)?;
        let spec = self.arena.get_as::<OverlayNode>(node).window.as_ref()?;
        if let Some(max) = spec.fit {
            return Some(self.windows.fitted.get(&window).copied().unwrap_or(max));
        }
        let reported = self.context().and_then(|ctx| ctx.windows().size(window));
        Some(reported.unwrap_or(spec.size))
    }

    pub fn fit_window_to(&mut self, window: WindowId, fit: crate::window::WindowFit) {
        let changed = self.windows.fit_nodes.insert(window, fit) != Some(fit);
        if changed && let Some(overlay) = self.window_node(window) {
            self.arena.invalidate_node(overlay);
        }
    }

    pub fn fitted_window_size(&self, window: WindowId) -> Option<Vec2> {
        let node = self.window_node(window)?;
        self.arena
            .get_as::<OverlayNode>(node)
            .window
            .as_ref()?
            .fit?;
        self.windows.fitted.get(&window).copied()
    }

    pub(crate) fn fitted_size_of(&self, window: WindowId) -> Option<Vec2> {
        self.windows.fitted.get(&window).copied()
    }

    /// Before layout, sizes each window with `WindowSpec::fit`: measures its content (the
    /// window frame's child, or what `fit_window_to` names) unbounded, and again at the
    /// widest allowed if that overflows, then takes min(content, max), so the window is
    /// laid out once at a size whose full-width rows fill the width it took.
    pub(crate) fn refit_windows(&mut self, ctx: &crate::context::Context) {
        let fitting: Vec<(WindowId, NodeOf<OverlayNode>, Vec2)> = self
            .windows
            .nodes
            .iter()
            .filter(|(_, node)| self.contains(*node))
            .filter_map(|(id, node)| {
                let spec = self.arena.get_as::<OverlayNode>(*node).window.as_ref()?;
                Some((*id, *node, spec.fit?))
            })
            .collect();
        self.windows
            .fitted
            .retain(|window, _| fitting.iter().any(|(id, _, _)| id == window));
        for (window, overlay, max) in fitting {
            let fit = self
                .windows
                .fit_nodes
                .get(&window)
                .copied()
                .unwrap_or(crate::window::WindowFit::Content);
            let named = match fit {
                crate::window::WindowFit::Size(size) => {
                    let size = size.min(max).max(Vec2::splat(1.0));
                    if self.windows.fitted.insert(window, size) != Some(size) {
                        self.refitted(window, overlay);
                    }
                    continue;
                }
                crate::window::WindowFit::Node(node) => node
                    .try_get()
                    .filter(|node| self.arena.contains(*node))
                    .map(|node| self.content_of_overlay(node).unwrap_or(node)),
                crate::window::WindowFit::Content => None,
            };
            let measured = named.or_else(|| {
                let frame = self.overlay_content(overlay)?;
                self.children(frame).first().copied()
            });
            let Some(measured) = measured else {
                continue;
            };
            let painter = ctx.window_painter(window);
            let natural =
                crate::layout::measure(self, &painter, measured, Vec2::splat(f32::INFINITY));
            let natural = match natural.x.is_finite() && natural.x <= max.x {
                true => natural,
                false => crate::layout::measure(
                    self,
                    &painter,
                    measured,
                    Vec2::new(max.x, f32::INFINITY),
                ),
            };
            let size = Vec2::new(finite_or(natural.x, max.x), finite_or(natural.y, max.y))
                .min(max)
                .max(Vec2::splat(1.0));
            if self.windows.fitted.insert(window, size) != Some(size) {
                self.refitted(window, overlay);
            }
        }
    }

    /// `window` took a new size fitting what it holds: it is laid out again at it, and so is each
    /// overlay open in it, which places itself in the window's viewport rather than in its parent
    /// (one filling the window, one centred in it), as a resize of the document's own viewport
    /// does for every open overlay (`relay_for_viewport`).
    fn refitted(&mut self, window: WindowId, overlay: NodeOf<OverlayNode>) {
        self.arena.invalidate_node(overlay);
        for open in self.open_overlays() {
            if open != overlay && self.window_of(open.id()) == window {
                self.arena.invalidate_node(open);
            }
        }
    }

    pub fn window_rect(&self, window: WindowId) -> Option<Rect> {
        if window.is_main() || !self.opens_windows() {
            return None;
        }
        Some(Rect::from_min_size(Pos2::ZERO, self.window_size(window)?))
    }

    pub(crate) fn swap_window_viewport(
        &mut self,
        viewport: Option<(WindowId, Rect)>,
    ) -> Option<(WindowId, Rect)> {
        std::mem::replace(&mut self.windows.viewport, viewport)
    }

    /// Lays out `window`'s content in `rect` with `lay`, its viewport while it does.
    pub(crate) fn laying_out_window<T>(
        &mut self,
        window: WindowId,
        rect: Rect,
        lay: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let outer = self.swap_window_viewport(Some((window, rect)));
        self.windows.laying.push((window, rect));
        let laid = lay(self);
        self.windows.laying.pop();
        self.swap_window_viewport(outer);
        laid
    }

    pub(crate) fn viewport_window(&self) -> WindowId {
        self.windows
            .viewport
            .map_or(WindowId::MAIN, |(window, _)| window)
    }

    pub(crate) fn window_viewport(&self, window: WindowId) -> Option<(WindowId, Rect)> {
        if let Some(laying) = self
            .windows
            .laying
            .iter()
            .rev()
            .find(|(laying, _)| *laying == window)
        {
            return Some(*laying);
        }
        let rect = self.window_rect(window)?;
        Some((window, self.clear_within(window, rect)))
    }

    /// What is clear of `window`, which fills `rect`: what its platform keeps clear and the
    /// software keyboard leave of it.
    pub(crate) fn clear_within(&self, window: WindowId, rect: Rect) -> Rect {
        let clear = self.insets_of(window).inside(rect);
        self.context()
            .map_or(clear, |ctx| ctx.keyboard_trimmed(window, clear))
    }

    pub(crate) fn relayout_window(&mut self, window: WindowId) {
        if let Some(node) = self.window_node(window) {
            self.arena.invalidate_node(node);
        }
        for overlay in self.open_overlays() {
            if self.window_of(overlay.id()) == window {
                self.arena.invalidate_node(overlay);
            }
        }
    }

    pub fn open_windows(&self) -> Vec<WindowId> {
        if !self.opens_windows() {
            return Vec::new();
        }
        self.open_overlays()
            .into_iter()
            .filter_map(|overlay| self.real_window(overlay))
            .filter(|window| !self.windows.closed_by_host.contains(window))
            .collect()
    }

    pub fn request_window(&mut self, request: WindowRequest) -> bool {
        let shown = self.open_windows().contains(&request.window());
        if shown {
            self.windows.requests.push(request);
            if let Some(ctx) = self.context() {
                ctx.request_repaint();
            }
        }
        shown
    }

    pub(crate) fn follow_windows(&mut self, ctx: &Context) {
        let hosting = ctx.windows().window_hosting();
        let opens = hosting == super::WindowHosting::Any;
        let placed = hosting == super::WindowHosting::Placed;
        if opens != self.windows.opens.get_untracked()
            || placed != self.windows.placed.get_untracked()
        {
            self.windows.opens.set(opens);
            self.windows.placed.set(placed);
            self.layers_changed();
            self.arena.invalidate();
        }
        let top_level = ctx.windows().top_level();
        if top_level != self.windows.top_level.get_untracked() {
            self.windows.top_level.set(top_level);
        }
        self.hear_window_reports(ctx);
    }

    /// Takes in what the platform reported of the windows since the last call.
    pub(crate) fn hear_window_reports(&mut self, ctx: &Context) {
        let keyboard = ctx.keyboard(|state| state.own_window());
        let reports = ctx.take_window_reports(|window| {
            Some(window) != keyboard || self.window_node(window).is_some()
        });
        if reports.is_empty() {
            return;
        }
        let mut heard = Vec::new();
        let mut unfocused = Vec::new();
        let mut rastered = false;
        for report in reports {
            let node = self.window_node(report.window());
            match &report {
                WindowReport::Closed(window) => {
                    if self.windows.host_focused == Some(*window) {
                        self.windows.host_focused = None;
                        self.input.keyboard_window.set(None);
                    }
                    self.windows.closed_by_host.insert(*window);
                    self.windows.asked.retain(|asked| asked != window);
                    self.layers_changed();
                }
                WindowReport::Resized { window, .. } => {
                    self.windows.focus_resized |= self
                        .input
                        .focused
                        .is_some_and(|focused| self.window_of(focused) == *window);
                    self.relayout_window(*window);
                }
                WindowReport::Scaled { window, .. } => {
                    rastered = true;
                    if let Some(root) = self.root.filter(|_| node.is_none()) {
                        self.arena.invalidate_node(root);
                    }
                    self.relayout_window(*window);
                }
                WindowReport::Rastered { .. } => {
                    rastered = true;
                    if let Some(shown) = node.map(NodeId::from).or(self.root) {
                        self.arena.repaint_node(shown);
                    }
                }
                WindowReport::Placed { .. } | WindowReport::Moved { .. } => {}
                WindowReport::Covered { window, .. } => {
                    self.windows.focus_resized |= self
                        .input
                        .focused
                        .is_some_and(|focused| self.window_of(focused) == *window);
                    self.relayout_window(*window);
                }
                WindowReport::Focused { window, focused } => {
                    match focused {
                        true => self.windows.host_focused = Some(*window),
                        false if self.windows.host_focused == Some(*window) => {
                            self.windows.host_focused = None;
                        }
                        false => {}
                    }
                    if self.input.keyboard_window.get_untracked() != self.windows.host_focused {
                        self.input.keyboard_window.set(self.windows.host_focused);
                        // Back goes to what is in the top-level window the person is in.
                        if self.windows.top_level.get_untracked().is_some() {
                            self.layers_changed();
                        }
                    }
                    if !self.window_focused(*window, *focused) {
                        unfocused.extend(node.map(|node| (*window, node)));
                    }
                }
            }
            if let Some(node) = node {
                heard.push((self.arena.get_as::<OverlayNode>(node).on_report, report));
            }
        }
        let context = self.reactive_scope().context();
        let guard = crate::current::install(self);
        context.run(|| {
            for (on_report, report) in heard {
                on_report.call(report);
            }
        });
        drop(guard);
        if rastered {
            crate::current::run_in(self, Document::rerasterise_embeds);
        }
        for (window, node) in unfocused {
            let root = node.into();
            // One that lost the keyboard again by now is given nothing.
            if self.windows.host_focused == Some(window)
                && self.contains(root)
                && !self.focus_is_within(root)
                && !self.focus_pending_within(root)
            {
                crate::current::run_in(self, |document| document.focus_window(root));
            }
        }
    }

    /// A host's `Focused { focused: false }` takes the focus from a node in that window and
    /// remembers it; `true` gives it back if nothing took the focus since. Returns false
    /// when there was nothing to give back: after `on_report` has heard the report (a dock
    /// window then hands the keyboard to its shown tab), the caller focuses the window's
    /// first focusable unless the focus is inside it or a press there would leave it alone
    /// (`focus_window`). Where the platform opens only the
    /// windows it placed, focusing a window moves the focus into it instead and unfocusing
    /// leaves it where it is, remembered for the window: a dock tab whose window loses the
    /// keyboard before another takes it, and whose node goes as its tab is hidden, still has
    /// one to give back. One given the keyboard that ends with nothing focused in it falls back
    /// as above. The main window gets no fallback.
    fn window_focused(&mut self, window: WindowId, focused: bool) -> bool {
        let given = self.window_given_keyboard(window, focused);
        // Its caret, which stayed put while it was without the keyboard, shows again at once:
        // in any window given the keyboard, placed or not, and one that already held it. A focus
        // still waiting for its window's controls (`focus_into_nth`) restarts nothing here; its
        // caret starts shown as it is first set.
        if focused
            && let Some(node) = self
                .input
                .focused
                .filter(|node| self.window_of(*node) == window)
        {
            self.restart_carets_within(node);
        }
        given
    }

    fn window_given_keyboard(&mut self, window: WindowId, focused: bool) -> bool {
        // A focus waiting for another window's controls lands nowhere now: that window lost the
        // keyboard to this one.
        if focused
            && self
                .input
                .focus_into
                .is_some_and(|(root, _, _)| !self.contains(root) || self.window_of(root) != window)
        {
            self.input.focus_into = None;
        }
        if self.windows.placed.get_untracked() {
            match focused {
                true => {
                    // Still inside it, nothing left it: what was kept for it is not the focus to
                    // give back later, once the person moves the focus or blurs it on purpose.
                    if self
                        .input
                        .focused
                        .is_some_and(|node| self.window_of(node) == window)
                    {
                        self.windows.kept_focus.remove(&window);
                    }
                    self.move_focus_into(window);
                    return window.is_main()
                        || self
                            .input
                            .focused
                            .is_some_and(|node| self.window_of(node) == window)
                        || self
                            .window_node(window)
                            .is_some_and(|root| self.focus_pending_within(root.id()));
                }
                false => {
                    if let Some(node) = self
                        .input
                        .focused
                        .filter(|node| self.window_of(*node) == window)
                    {
                        self.keep_focus(window, node);
                    }
                    return true;
                }
            }
        }
        let current = self
            .input
            .focused
            .filter(|node| self.window_of(*node) == window);
        match focused {
            false => {
                if let Some(node) = current {
                    self.keep_focus(window, node);
                    crate::current::run_in(self, |document| document.update_focus(None));
                }
                true
            }
            true => match self.input.focused.is_none() {
                true => self.give_back_focus(window),
                false => self
                    .windows
                    .kept_focus
                    .remove(&window)
                    .is_some_and(|(node, _)| self.contains(node)),
            },
        }
    }

    fn move_focus_into(&mut self, window: WindowId) {
        if let Some(node) = self.input.focused {
            let holder = self.window_of(node);
            if holder == window {
                return;
            }
            self.keep_focus(holder, node);
            crate::current::run_in(self, |document| document.update_focus(None));
        }
        self.give_back_focus(window);
    }

    /// Forgets what the document keeps for `window`, which will not open again: what it had
    /// focused (`keep_focus`), a focus waiting for its controls (`focus_into_nth`), the focus in
    /// it now, which would be kept as its content goes (`keep_removed_focus`), and what was
    /// reported of it. A window
    /// is kept for while it is closed, as a hidden dock tab's view is, built again under the same
    /// id with its focus given back; whoever names a window says when it is gone for good
    /// (be-sdk-beui, as a dock tab closes).
    pub fn forget_window(&mut self, window: WindowId) {
        self.windows.kept_focus.remove(&window);
        if let Some(context) = self.context() {
            context.windows().forget(window);
        }
        if self
            .input
            .focus_into
            .is_some_and(|(root, _, _)| self.contains(root) && self.window_of(root) == window)
        {
            self.input.focus_into = None;
        }
        if self
            .input
            .focused
            .is_some_and(|node| self.window_of(node) == window)
        {
            crate::current::run_in(self, |document| document.update_focus(None));
        }
    }

    /// Whether the window `window` has the keyboard: the document has it, and in a document whose
    /// host places its windows, the host said it is that window (`WindowReport::Focused`), not
    /// another or none yet. Another window of the document taking the keyboard (a dialog of the
    /// same app) is not this one's.
    pub fn window_has_keyboard(&self, window: WindowId) -> bool {
        if !self.input.keyboard.get_untracked() {
            return false;
        }
        match self.windows.host_focused {
            Some(focused) => focused == window,
            None => !self.windows.placed.get_untracked(),
        }
    }

    /// The node within `root` that `root`'s window holds the focus at, as an OS window remembers
    /// its own: the focused node while the keyboard is in that window, else the one it kept when
    /// the keyboard went to another window (`Focused { focused: false }`), which it gets back
    /// once the keyboard returns. Giving the keyboard to one window leaves another's kept. None
    /// when that is not within `root`.
    pub fn kept_focus_within(&self, root: NodeId) -> Option<NodeId> {
        let window = self.window_of(root);
        let focused = self
            .input
            .focused
            .filter(|focused| self.window_of(*focused) == window);
        let held = match focused {
            Some(focused) => Some(focused),
            None => self
                .windows
                .kept_focus
                .get(&window)
                .map(|(node, _)| *node)
                .filter(|node| self.contains(*node)),
        };
        held.filter(|held| self.is_within(*held, root))
    }

    /// Keeps `node` as what `window` had focused, and where it was among the window's
    /// focusables in order. A window whose content is built again each time it shows (a dock
    /// tab's body) has new nodes by the time the keyboard comes back, but the same controls in
    /// the same order, since the same view built them from the same state: the focusable at the
    /// same place is the one that had the keyboard, where its first (a scroll view around the
    /// text that had it) is not. Where it now has fewer, its first gets the keyboard, as a
    /// window with nothing kept does.
    fn keep_focus(&mut self, window: WindowId, node: NodeId) {
        let at = self.window_node(window).and_then(|root| {
            let mut focusables = Vec::new();
            let blocked = self.blocked_roots(&self.layers());
            self.collect_focusables(root.id(), &mut focusables, &blocked);
            focusables.iter().position(|held| *held == node)
        });
        self.windows.kept_focus.insert(window, (node, at));
    }

    /// The focused `node` goes, by any removal of what holds it, in a window the platform
    /// placed: a dock tab's body as its tab is hidden, before the window hears it lost the
    /// keyboard, and the window itself as it closes. It is kept for the window as if the
    /// keyboard had left (`keep_focus`), while its place among the window's focusables can still
    /// be read, so the window gives it back once its content is built again and the keyboard
    /// returns. A window closed for good forgets it (`forget_window`).
    pub(crate) fn keep_removed_focus(&mut self, node: NodeId) {
        if !self.windows.placed.get_untracked() {
            return;
        }
        let window = self.window_of(node);
        if window.is_main() {
            return;
        }
        // Kept already as the keyboard left (its place read then), it stays as it was: what goes
        // may no longer count among the window's focusables.
        let kept = self.windows.kept_focus.get(&window);
        if kept.is_some_and(|(held, at)| *held == node && at.is_some()) {
            return;
        }
        self.keep_focus(window, node);
    }

    /// Gives `window` back what it had focused when the keyboard left it (`keep_focus`): the
    /// node, or, where what it showed was built again with new nodes (a dock tab's body shown
    /// again), the focusable in the same place among its focusables, once a layout has built
    /// them if it has none yet (`Document::focus_into_nth`). Whether it had anything to give.
    fn give_back_focus(&mut self, window: WindowId) -> bool {
        let Some((node, at)) = self.windows.kept_focus.remove(&window) else {
            return false;
        };
        if self.contains(node) {
            crate::current::run_in(self, |document| document.update_focus(Some(node)));
            return true;
        }
        let (Some(at), Some(root)) = (at, self.window_node(window)) else {
            return false;
        };
        let root = root.id();
        crate::current::run_in(self, |document| document.focus_into_nth(root, at));
        true
    }

    pub(crate) fn ask_for_windows(&mut self, ctx: &Context) {
        let open = self.open_windows();
        let hosted: HashSet<WindowId> = self
            .open_overlays()
            .into_iter()
            .filter_map(|overlay| self.real_window(overlay))
            .collect();
        self.windows
            .closed_by_host
            .retain(|window| hosted.contains(window));
        for window in std::mem::take(&mut self.windows.asked) {
            match open.contains(&window) {
                true => self.windows.asked.push(window),
                false => {
                    if !self.windows.closed_by_host.contains(&window) {
                        ctx.windows().request(WindowRequest::Close(window));
                    }
                }
            }
        }
        let asked = self.windows.asked.clone();
        let (earlier, later): (Vec<WindowRequest>, Vec<WindowRequest>) =
            std::mem::take(&mut self.windows.requests)
                .into_iter()
                .partition(|request| asked.contains(&request.window()));
        for request in earlier {
            ctx.windows().request(request);
        }
        self.windows.requests = later;
        self.windows
            .wanted
            .retain(|window, _| asked.contains(window));
        self.windows.hung.retain(|window, _| asked.contains(window));
        self.windows
            .casts
            .retain(|window, _| asked.contains(window));
        for window in &open {
            let Some((size, placement, role, level)) = self
                .window_node(*window)
                .and_then(|node| self.overlay_window(node))
                .map(|spec| (spec.size, spec.placement.clone(), spec.role, spec.level))
            else {
                continue;
            };
            // A window that fits its content asks for the size it measured, once it has.
            let size = self.fitted_window_size(*window).unwrap_or(size);
            if !self.windows.asked.contains(window) {
                ctx.windows().request(WindowRequest::Open {
                    window: *window,
                    placement: placement.clone(),
                    size,
                    role,
                    level,
                });
                self.windows.asked.push(*window);
                self.windows.wanted.insert(*window, size);
                self.windows.casts.insert(*window, (role, level));
                if role == beui_types::WindowRole::Popup {
                    self.windows.hung.insert(*window, placement);
                }
                continue;
            }
            let recast = self.windows.casts.get(window) != Some(&(role, level));
            if recast
                || (role == beui_types::WindowRole::Popup
                    && self.windows.hung.get(window) != Some(&placement))
            {
                self.windows.casts.insert(*window, (role, level));
                match role {
                    beui_types::WindowRole::Popup => {
                        self.windows.hung.insert(*window, placement.clone());
                    }
                    _ => {
                        self.windows.hung.remove(window);
                    }
                }
                self.windows.wanted.insert(*window, size);
                ctx.windows().request(WindowRequest::Open {
                    window: *window,
                    placement,
                    size,
                    role,
                    level,
                });
                continue;
            }
            let wanted = self.windows.wanted.insert(*window, size);
            if wanted != Some(size) && ctx.windows().size(*window) != Some(size) {
                ctx.windows().request(WindowRequest::Resize {
                    window: *window,
                    size,
                });
            }
        }
        for request in std::mem::take(&mut self.windows.requests) {
            if self.windows.asked.contains(&request.window()) {
                ctx.windows().request(request);
            }
        }
    }

    pub(crate) fn show_windows(&mut self, ctx: &Context, damage: Option<&Taken>, moves: &Moves) {
        let open = self.open_windows();
        self.windows.shown.retain(|window, _| open.contains(window));
        for window in open {
            let Some(rect) = self.window_rect(window) else {
                continue;
            };
            let resized = self.windows.shown.insert(window, rect.size()) != Some(rect.size());
            let (damage, moved) = match resized {
                true => (Region::from(rect), None),
                false => (
                    damage.map_or(Region::NOTHING, |damage| damage.of(window, rect)),
                    moves.of(window),
                ),
            };
            let painting = self
                .windows
                .paintings
                .iter()
                .find(|(id, _)| *id == window)
                .map(|(_, painting)| painting.clone())
                .unwrap_or_default();
            let spec = self
                .window_node(window)
                .and_then(|node| self.overlay_window(node));
            let appearance = self.windows.appearances.get(&window);
            ctx.windows().show(
                window,
                rect.size(),
                &painting,
                damage,
                moved,
                spec,
                appearance,
            );
        }
    }
}

fn finite_or(length: f32, otherwise: f32) -> f32 {
    match length.is_finite() {
        true => length,
        false => otherwise,
    }
}

#[cfg(test)]
mod tests;
