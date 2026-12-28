use be_lib_stable_hash::{HashMap, HashSet};
use beui_reactive::Get;
use beui_reactive::Set;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Instant;

use accesskit::Node;

use crate::accessibility::{self, AccessibilityTree, Mark};
use crate::child_list::{ChildHost, NodeChildren};
use crate::context::Context;
use crate::damage::Damage;
use crate::frame_output::Moved;
use crate::window::hosted::Painting;
use be_lib_window_system::window::Appearance;
use beui_text_layout::Galley;
use beui_tree::child_list::SlotId;
use beui_types::WindowId;
use beui_types::geometry::Region;
use beui_types::{FontId, TextLayout};
use beui_types::{Pos2, Rect, Vec2, pos2};

use crate::base::canvas::CanvasNode;
use crate::base::list::ListNode;
use crate::base::offset::OffsetNode;
use crate::base::overlay::OverlayNode;
use crate::base::text::{HungHandle, TextNode, handles_in_sight};
use crate::display::Display;
use crate::interact;
use crate::layout;
use crate::node::{ANCESTOR_LIMIT, Arena, Element, NodeMap, NodeOf, Placed, Rects, SpaceId};
use crate::paint::{self, PaintCache};
use crate::painter::{Painter, PainterState, Zoom};
use crate::performance::{FrameMeasurement, FrameWork, PerformanceTracker};
use crate::screen_simulation::{self, Placement};
use crate::sight::Sight;
use beui_types::NodeId;
use beui_types::PixelGrid;
use beui_types::layout::{Direction, Sides};

mod arena;
mod frame;
mod insets;
mod layout_loop;
mod measure;
mod paint_check;
mod rows;
pub(crate) use rows::ROWS_READY;

pub use layout_loop::{delay_measurement, fail_unsettled_layout};

pub use crate::actions::{ActionsHook, DocumentActions, PublishedActions};

pub trait Tools: Any {
    fn show(&mut self, document: &mut Document, ctx: &Context, rect: Rect);

    fn as_any(&self) -> &dyn Any;

    fn as_any_mut(&mut self) -> &mut dyn Any;
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Acted {
    #[default]
    Nothing,
    Pointer(Pos2),
    Keys,
}

pub struct Document {
    pub arena: Arena,
    pub(crate) input: crate::document_input::DocumentInput,
    pub root: Option<NodeId>,
    appearance: Option<Appearance>,
    pub rects: Rc<Rects>,
    tools: Option<Box<dyn Tools>>,
    keyboard_host: Option<Box<dyn crate::software_keyboard::KeyboardHost>>,
    inspector_requested: bool,
    placement: Option<(Rect, Option<Placement>)>,
    pub portal_holders:
        be_lib_stable_hash::HashMap<NodeId, NodeOf<crate::base::portal::PortalNode>>,
    pub(crate) layer_state: crate::layer::OpenLayers,
    pub(crate) focus_scopes: crate::focus_scope::FocusScopes,
    /// Hears back, and Escape with the focus in no layer (`set_layer_listener`).
    pub(crate) layer_listener: beui_tree::callback::Callback<beui_types::LayerReport, bool>,
    /// Whether the layer listener takes back now (`set_wants_back`).
    pub(crate) wants_back: bool,
    /// The end Tab went past since the frame began, which the window's requests carry.
    pub(crate) tabbed_past: Option<beui_types::window::TabEnd>,
    pub(crate) timers: crate::timer::FrameTimers,
    insets: insets::Insets,
    scale: ::beui_reactive::OwnedSignal<f32>,
    attached: ::beui_reactive::OwnedTrigger,
    /// Bumped each time the layers change (`watch_layers`).
    layers_watched: ::beui_reactive::OwnedSignal<u64>,
    viewport_size: ::beui_reactive::OwnedSignal<Vec2>,
    reattached: Cell<bool>,
    pub(crate) pointer_lockers: RefCell<Vec<NodeOf<crate::base::interactive::InteractiveNode>>>,
    pub(crate) pointer_locked: Cell<bool>,
    pub(crate) keys: crate::keys::KeyListeners,
    pub(crate) pastes: crate::paste::PasteListeners,
    pub(crate) masked_fields: Rc<Cell<usize>>,
    actions: crate::actions::DocumentActions,
    pub(crate) press_claimants: HashSet<NodeId>,
    pub(crate) press_focus: RefCell<crate::base::interactive::PressFocus>,
    raised: HashSet<NodeId>,
    /// The texts that show a selection's or a caret's handles.
    handled_texts: HashSet<NodeId>,
    /// What those handles raise, and how far (`raise_handled`).
    handled: HashMap<NodeId, u8>,
    /// The handles each scroller draws for the texts it scrolls (`hang_handles`), in the
    /// coordinates it is laid out in.
    hung: HashMap<NodeId, Vec<HungHandle>>,
    pub(crate) drawing_surfaces: HashSet<NodeId>,
    pub(crate) every_sample_surfaces: HashSet<NodeId>,
    pub(crate) outside_watchers: HashSet<NodeId>,
    pub(crate) clear_of: HashMap<NodeId, Vec<Rect>>,
    pub(crate) above_embeds: HashMap<NodeId, beui_types::AboveEmbeds>,
    /// The frames that are panes of an effect where the window's host draws it.
    pub(crate) effect_panes: HashSet<NodeId>,
    pub forward: crate::interact::forward::Routing,
    pub pointers: crate::interact::pointer::Pointers,
    pub drags: Option<Rc<dyn beui_types::drag::Driver>>,
    requests: crate::requests::DocumentRequests,
    test_ids: crate::test_ids::NodeTestIds,
    layout_revision: u64,
    paint_revision: u64,
    painted_scrims: Option<bool>,
    /// The effect its window's host draws, as it last painted for.
    pub(crate) painted_effect: Option<&'static str>,
    reports: Vec<Box<dyn FnOnce()>>,
    invalidated: Vec<NodeId>,
    interaction_done: Option<Rc<dyn Fn()>>,
    laid_out: Option<Rc<dyn Fn()>>,
    laid_out_again: bool,
    measurements: crate::measurements::Measurements,
    layout_parent: Option<NodeId>,
    /// Each node's rect grown over its descendants', as of the version of `Rects` beside them.
    pub interact_bounds: RefCell<(Option<u64>, NodeMap<Rect>)>,
    pub placed_pass: NodeMap<u64>,
    pub reached_pass: NodeMap<u64>,
    layout_pass: u64,
    layout_frame: u64,
    culling: crate::culling::Culling,
    anchor_shift: f32,
    /// Whether a list has ever stood something where rows are missing, so that scrolls look for it.
    rows_missing: bool,
    /// The lists with rows left to make ready (`Document::ready_rows`).
    rows_to_ready: Vec<NodeId>,
    /// What keeps the row it is in its item's (`Document::keep_row`).
    keeps_row: Vec<NodeId>,
    /// Whether the last frame asked for this one to make a row ready in.
    readies_row: bool,
    pinned_to_end: Option<beui_types::Direction>,
    /// Each viewer's node to reveal, and the part of it (fractions of its size), if not the
    /// whole.
    pub(crate) reveals: HashMap<NodeId, (NodeId, Option<Rect>)>,
    pub(crate) viewport: Option<(Context, Rect, f32)>,
    pub(crate) hidden: bool,
    pub(crate) embeds: Vec<std::rc::Weak<crate::base::embed::EmbedState>>,
    fonts_generation: u64,
    painting: Vec<(Rc<Display>, Vec2)>,
    pub paint_cache: RefCell<PaintCache>,
    /// The lent node a `Replica` is painting now, which `paint::paint` lets through.
    pub(crate) replicating: std::cell::Cell<Option<NodeId>>,
    pub(crate) canvas_moves: Vec<NodeId>,
    pub(crate) canvas_moves_from: u64,
    next_paint: Option<Instant>,
    now: Instant,
    /// When the input being dispatched happened (`input_time`).
    pub(crate) input_at: Option<Instant>,
    reactive_scope: ::beui_reactive::Scope,
    zone: u64,
    extensions: HashMap<std::any::TypeId, Box<dyn Any>>,
    node_refs: HashMap<NodeId, Vec<Weak<Cell<Option<NodeId>>>>>,
    measures: measure::Measures,
    measure_pending: bool,
    components: crate::component_records::NodeComponents,
    pub accessibility_id: u32,
    pub accessibility: NodeMap<Node>,
    accessibility_ranks: NodeMap<u64>,
    descriptions: NodeMap<String>,
    /// For each node `set_description` was called on, the node it described.
    described_for: NodeMap<NodeId>,
    pub accessibility_tree: RefCell<AccessibilityTree>,
    performance: PerformanceTracker,
    pub work: WorkCounters,
    flashes: Option<Rc<dyn crate::paint_tools::PaintFlashes>>,
    damage: Damage,
    placements: crate::placements::Placements,
    pub(crate) preferences: crate::preferences::DocumentPreferences,
    out_of_bounds: Option<Vec<(WindowId, String)>>,
    animations: Rc<Cell<usize>>,
    pub(crate) windows: crate::window::hosted::DocumentWindows,
    pub(crate) escapes: crate::escape::Escapes,
}

#[derive(Default)]
pub struct WorkCounters {
    measured: Cell<usize>,
    reused_measurements: Cell<usize>,
    least_lengths: Cell<usize>,
    reused_least_lengths: Cell<usize>,
    placed: Cell<usize>,
    reused_placements: Cell<usize>,
    painted_nodes: Cell<usize>,
    replayed_nodes: Cell<usize>,
    described_nodes: Cell<usize>,
    walked_nodes: Cell<usize>,
    told_nodes: Cell<usize>,
    /// `beui_reactive::computations_run` as the last frame was gathered.
    computed_before: Cell<u64>,
    /// `beui_reactive::computations_woken`, likewise.
    woken_before: Cell<u64>,
}

impl WorkCounters {
    fn reset(&self) {
        self.measured.set(0);
        self.reused_measurements.set(0);
        self.least_lengths.set(0);
        self.reused_least_lengths.set(0);
        self.placed.set(0);
        self.reused_placements.set(0);
        self.painted_nodes.set(0);
        self.replayed_nodes.set(0);
        self.described_nodes.set(0);
        self.walked_nodes.set(0);
        self.told_nodes.set(0);
    }

    fn note_told(&self, nodes: usize) {
        self.told_nodes.set(self.told_nodes.get() + nodes);
    }

    pub(crate) fn note_described(&self, nodes: usize, walked: usize) {
        self.described_nodes.set(self.described_nodes.get() + nodes);
        self.walked_nodes.set(self.walked_nodes.get() + walked);
    }

    fn gathered(&self) -> FrameWork {
        let computed = ::beui_reactive::computations_run();
        let before = self.computed_before.replace(computed);
        let woken = ::beui_reactive::computations_woken();
        let woken_before = self.woken_before.replace(woken);
        FrameWork {
            measured: self.measured.get(),
            reused_measurements: self.reused_measurements.get(),
            least_lengths: self.least_lengths.get(),
            reused_least_lengths: self.reused_least_lengths.get(),
            placed: self.placed.get(),
            reused_placements: self.reused_placements.get(),
            painted_nodes: self.painted_nodes.get(),
            replayed_nodes: self.replayed_nodes.get(),
            described_nodes: self.described_nodes.get(),
            walked_nodes: self.walked_nodes.get(),
            told_nodes: self.told_nodes.get(),
            computed: (computed - before) as usize,
            woken: (woken - woken_before) as usize,
        }
    }
}

pub struct LayoutFrame {
    parent: Option<NodeId>,
    base: usize,
}

impl LayoutFrame {
    pub fn base(&self) -> usize {
        self.base
    }
}

const LAYOUTS_PER_FRAME: usize = 8;
const LATE_TIMER_ROUNDS: usize = 4;
const HOOK_RUNS_PER_FRAME: usize = 64;

static NEXT_ZONE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Document {
    pub fn new() -> Self {
        crate::tree::install_hooks();
        let rects = Rc::new(Rects::default());
        let zone = NEXT_ZONE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self {
            arena: Arena::default(),
            input: crate::document_input::DocumentInput::new(),
            root: None,
            appearance: None,
            drags: None,
            rects,
            tools: None,
            keyboard_host: None,
            inspector_requested: false,
            placement: None,
            portal_holders: be_lib_stable_hash::HashMap::default(),
            layer_state: Default::default(),
            focus_scopes: Default::default(),
            layer_listener: beui_tree::callback::Callback::empty(),
            wants_back: false,
            tabbed_past: None,
            insets: insets::Insets::default(),
            timers: crate::timer::FrameTimers::default(),
            scale: ::beui_reactive::OwnedSignal::new(1.0),
            attached: ::beui_reactive::OwnedTrigger::new(),
            layers_watched: ::beui_reactive::OwnedSignal::new(0),
            viewport_size: ::beui_reactive::OwnedSignal::new(Vec2::ZERO),
            reattached: Cell::new(false),
            pointer_lockers: RefCell::default(),
            pointer_locked: Cell::new(false),
            keys: Default::default(),
            pastes: Default::default(),
            masked_fields: Rc::default(),
            actions: crate::actions::DocumentActions::new(),
            press_claimants: HashSet::default(),
            press_focus: RefCell::default(),
            raised: HashSet::default(),
            handled_texts: HashSet::default(),
            handled: HashMap::default(),
            hung: HashMap::default(),
            drawing_surfaces: HashSet::default(),
            every_sample_surfaces: HashSet::default(),
            outside_watchers: HashSet::default(),
            clear_of: HashMap::default(),
            above_embeds: HashMap::default(),
            effect_panes: HashSet::default(),
            forward: Default::default(),
            pointers: Default::default(),
            requests: crate::requests::DocumentRequests::new(),
            test_ids: crate::test_ids::NodeTestIds::default(),
            layout_revision: 0,
            paint_revision: 0,
            painted_scrims: None,
            painted_effect: None,
            reports: Vec::new(),
            invalidated: Vec::new(),
            interaction_done: None,
            laid_out: None,
            laid_out_again: false,
            measurements: Default::default(),
            layout_parent: None,
            interact_bounds: RefCell::default(),
            placed_pass: NodeMap::default(),
            reached_pass: NodeMap::default(),
            layout_pass: 0,
            layout_frame: 0,
            culling: Default::default(),
            anchor_shift: 0.0,
            rows_missing: false,
            rows_to_ready: Vec::new(),
            keeps_row: Vec::new(),
            readies_row: false,
            pinned_to_end: None,
            reveals: HashMap::default(),
            viewport: None,
            hidden: false,
            embeds: Vec::new(),
            fonts_generation: 0,
            painting: Vec::new(),
            paint_cache: RefCell::new(PaintCache::default()),
            replicating: std::cell::Cell::new(None),
            canvas_moves: Vec::new(),
            canvas_moves_from: 0,
            next_paint: None,
            now: crate::timer::frame_clock(),
            input_at: None,
            reactive_scope: ::beui_reactive::Scope::new(),
            zone,
            extensions: HashMap::default(),
            node_refs: HashMap::default(),
            measures: measure::Measures::default(),
            measure_pending: false,
            components: crate::component_records::NodeComponents::default(),
            accessibility_id: accessibility::next_document_id(),
            accessibility: NodeMap::default(),
            accessibility_ranks: NodeMap::default(),
            descriptions: NodeMap::default(),
            described_for: NodeMap::default(),
            accessibility_tree: RefCell::default(),
            performance: PerformanceTracker::default(),
            work: WorkCounters::default(),
            flashes: None,
            damage: Damage::default(),
            placements: Default::default(),
            preferences: crate::preferences::DocumentPreferences::new(),
            out_of_bounds: None,
            animations: Rc::default(),
            windows: Default::default(),
            escapes: Default::default(),
        }
    }

    pub fn set_root(&mut self, id: NodeId) {
        if self.root != Some(id) {
            if let Some(previous) = self.root {
                self.forget_placement(previous);
            }
            self.arena.invalidate();
            self.root = Some(id);
            self.arena.changed_above(id, self.root);
        }
    }

    pub fn root(&self) -> Option<NodeId> {
        self.root
    }

    /// Clears `window` (the main one when `None`) to `color` from now on.
    pub fn set_clear_color(&mut self, window: Option<WindowId>, color: beui_types::Color32) {
        let color = color.into();
        self.update_appearance(window, |appearance| appearance.clear_color = color);
    }

    pub fn update_appearance(
        &mut self,
        window: Option<WindowId>,
        change: impl FnOnce(&mut Appearance),
    ) {
        match window {
            Some(window) => change(self.windows.appearances.entry(window).or_default()),
            None => change(self.appearance.get_or_insert_default()),
        }
        if let Some((ctx, _, _)) = &self.viewport {
            ctx.request_repaint();
        }
    }

    fn relay_for_viewport(&mut self) {
        let Some(root) = self.root else {
            return;
        };
        self.arena.invalidate_node(root);
        for overlay in self.open_overlays() {
            self.arena.invalidate_node(overlay);
        }
    }

    pub fn reactive_scope(&self) -> &::beui_reactive::Scope {
        &self.reactive_scope
    }

    pub fn zone(&self) -> u64 {
        self.zone
    }

    pub fn dragging(&self) -> bool {
        self.drags.as_ref().is_some_and(|drags| drags.carrying())
    }

    pub fn extension<T: Clone + 'static>(&self) -> Option<T> {
        self.extensions
            .get(&std::any::TypeId::of::<T>())
            .and_then(|held| held.downcast_ref::<T>())
            .cloned()
    }

    pub fn insert_extension<T: Clone + 'static>(&mut self, value: T) {
        self.extensions
            .insert(std::any::TypeId::of::<T>(), Box::new(value));
    }

    pub fn open_inspector(&mut self) {
        self.inspector_requested = true;
    }

    pub fn take_inspector_request(&mut self) -> bool {
        std::mem::take(&mut self.inspector_requested)
    }

    /// The context the document is shown in: none while it is shown nowhere.
    pub fn context(&self) -> Option<&Context> {
        self.viewport.as_ref().map(|(context, _, _)| context)
    }

    /// Asks for a frame once `delay` has passed for a timer started now, armed in `armed`,
    /// unless it is this document's and this frame will still fire it or ask for it. A timer
    /// of another document on the thread (an inspector's, a keyboard host's) asks as before.
    pub(crate) fn timer_started(
        &self,
        armed: &Rc<RefCell<crate::timer::Timers>>,
        delay: std::time::Duration,
    ) {
        if self.timers.asks_for_repaint(armed) {
            self.request_repaint_after(delay);
        }
    }

    /// Asks the context showing the document for a frame after `delay`: what an editor or view
    /// that holds a document and no context (be-sdk-beui's editors) asks through, and nothing
    /// while the document is shown nowhere.
    pub fn request_repaint_after(&self, delay: std::time::Duration) {
        if let Some((ctx, _, _)) = &self.viewport {
            ctx.request_repaint_after(delay);
        }
    }

    /// Notified when the document is attached to a context again, as when its fonts change.
    pub fn watch_context(&self) -> ::beui_reactive::Trigger {
        self.attached.handle()
    }

    pub fn watch_pixels_per_point(&self) -> ::beui_reactive::ReadSignal<f32> {
        self.scale.read_only()
    }

    pub fn watch_viewport_size(&self) -> ::beui_reactive::ReadSignal<Vec2> {
        self.viewport_size.read_only()
    }

    /// Changes each time a layer opens, closes, is raised or changes how it stacks or blocks:
    /// what a listener deciding over the layers follows, so it never polls.
    pub fn watch_layers(&self) -> ::beui_reactive::ReadSignal<u64> {
        self.layers_watched.read_only()
    }

    /// Runs `f`, which may ask for the document again (`with_document`), as anything a caller
    /// gave does: a handler, a timer, a signal's effects.
    pub(crate) fn lend<R>(&mut self, f: impl FnOnce() -> R) -> R {
        let _lent = crate::current::install(self);
        f()
    }

    pub(crate) fn publish_layers(&mut self) {
        let watched = self.layers_watched.handle();
        self.lend(|| watched.update(|revision| *revision += 1));
    }

    pub(crate) fn set_focused(&mut self, focused: Option<NodeId>) {
        let entered = focused.filter(|node| self.input.focused != Some(*node));
        self.input.focused = focused;
        let watched = self.input.focus_watched.handle();
        self.lend(|| watched.set(focused));
        if let Some(node) = entered
            && self.focus_takes_text()
        {
            self.reveal_in_canvases(node);
        }
    }

    pub(crate) fn set_focus_visible(&mut self, visible: bool) {
        let shown = self.input.focus_visible.handle();
        self.lend(|| shown.set(visible));
    }

    pub(crate) fn set_touched(&mut self, touched: bool) {
        if self.input().touched() != touched {
            let last = self.input.touched.handle();
            self.lend(|| last.set(touched));
        }
    }

    pub(crate) fn set_keyboard(&mut self, keyboard: bool) {
        if self.input().has_keyboard() != keyboard {
            let held = self.input.keyboard.handle();
            self.lend(|| held.set(keyboard));
        }
    }

    /// The focused node and what it lies in, innermost first.
    pub fn focus_ancestry(&self) -> Vec<NodeId> {
        let mut path = Vec::new();
        let mut next = self.input.focused;
        while let Some(id) = next {
            path.push(id);
            next = self.arena.parent(id);
        }
        path
    }

    /// What the document does with actions: the hooks that run those asked for, the groups it
    /// publishes, and which window hosts which.
    pub fn actions(&self) -> &crate::actions::DocumentActions {
        &self.actions
    }

    fn run_requested_actions(&mut self, ctx: &Context) {
        let live = self.actions.live_hooks();
        let path = self.focus_ancestry();
        self.lend(|| {
            for hook in live {
                hook(ctx, &path);
            }
        });
    }

    fn hand_over_actions(&mut self, ctx: &Context) {
        self.actions.attach(self.accessibility_id, ctx);
        // Windows are layers, so which window hosts which can change only when the layers do.
        let generation = self.layer_state.generation();
        if self.actions.hosts_moved_since(generation) {
            self.actions.set_hosts(self.window_hosts());
        }
        if !ctx.actions().pending().is_empty() {
            crate::current::run_in(self, |document| document.run_requested_actions(ctx));
        }
        self.actions.hand_changed_to(self.accessibility_id, ctx);
    }

    /// Tells the frame's views what it is shown on, and has its timers fire at most once from here.
    fn open_frame(&mut self) {
        let scale = self.pixels_per_point();
        let fullscreen = self
            .viewport
            .as_ref()
            .is_some_and(|(ctx, _, _)| ctx.windows().fullscreen());
        let share_sheet = self
            .viewport
            .as_ref()
            .is_some_and(|(ctx, _, _)| ctx.requests().has_share_sheet());
        let size = self
            .viewport
            .as_ref()
            .map_or(Vec2::ZERO, |(_, rect, _)| rect.size());
        let reattached = self.reattached.replace(false);
        let (shown_scale, shown_fullscreen) =
            (self.scale.handle(), self.windows.fullscreen.handle());
        let shown_size = self.viewport_size.handle();
        let sheet = self.requests.share_sheet_writer();
        let attached = self.attached.handle();
        self.lend(|| {
            shown_scale.set(scale);
            shown_fullscreen.set(fullscreen);
            sheet.set(share_sheet);
            shown_size.set(size);
            if reattached {
                attached.notify();
            }
        });
        self.publish_pointer_lock(reattached);
        self.timers.open_frame();
    }

    /// Fires the timers due by `at` that the frame's input did not start and that have not fired in
    /// this frame.
    fn fire_due_timers(&mut self, at: Instant) {
        let (due, frame, now) = (self.timers.due(at), self.timers.frame(), self.now);
        self.lend(|| crate::timer::fire(&due, now, frame));
    }

    /// Fires every timer due that has not fired in this frame, and says whether any did.
    fn fire_left_timers(&mut self) -> bool {
        let (due, frame, now) = (self.timers.left(self.now), self.timers.frame(), self.now);
        self.lend(|| crate::timer::fire(&due, now, frame));
        !due.is_empty()
    }

    pub(crate) fn register_node_ref(&mut self, node: NodeId, cell: Weak<Cell<Option<NodeId>>>) {
        let refs = self.node_refs.entry(node).or_default();
        refs.retain(|cell| cell.strong_count() > 0);
        refs.push(cell);
    }

    pub fn children(&self, id: NodeId) -> Vec<NodeId> {
        self.arena.get(id).children()
    }

    /// Sorts `nodes` into document order, each before what it holds and after what comes
    /// before it among its ancestors' children; nodes not under the root go last, in the
    /// order given. Each parent's children are indexed once per call, so sorting costs the
    /// nodes' depths plus the children of their ancestors, never the square of a long list.
    pub fn sort_in_document_order(&self, nodes: &mut [NodeId]) {
        let mut indices = HashMap::default();
        nodes.sort_by_cached_key(|node| self.document_path(*node, &mut indices));
    }

    /// Whether `node` is missing from the document, built but not under the root (so it
    /// sorts last), then the index of each node among its parent's children from the root
    /// down to it. `indices` keeps each parent's children by node, built on first need.
    fn document_path(
        &self,
        node: NodeId,
        indices: &mut HashMap<NodeId, HashMap<NodeId, usize>>,
    ) -> (bool, Vec<usize>) {
        if !self.arena.contains(node) {
            return (true, Vec::new());
        }
        let mut path = Vec::new();
        let mut at = node;
        while let Some(parent) = self.arena.parent(at) {
            let children = indices.entry(parent).or_insert_with(|| {
                let children = self.arena.get(parent).children();
                children
                    .into_iter()
                    .enumerate()
                    .map(|(index, child)| (child, index))
                    .collect()
            });
            path.push(children.get(&at).copied().unwrap_or(usize::MAX));
            at = parent;
        }
        if Some(at) != self.root {
            return (true, Vec::new());
        }
        path.reverse();
        (false, path)
    }

    pub fn open_child_slot<H: ChildHost>(&mut self, node: NodeOf<H>) -> SlotId {
        self.arena.get_mut_as::<H>(node).children().open()
    }

    pub fn fill_child_slot<H: ChildHost>(
        &mut self,
        node: NodeOf<H>,
        slot: SlotId,
        items: Vec<H::Stored>,
    ) {
        let host = self.arena.get_mut_as::<H>(node);
        host.children().fill_children(slot, items);
        host.children_changed();
    }

    pub fn append_child_item<H: ChildHost>(&mut self, node: NodeOf<H>, item: H::Stored) {
        let host = self.arena.get_mut_as::<H>(node);
        host.children().push(item);
        host.children_changed();
    }

    pub fn node_kind(&self, id: NodeId) -> &'static str {
        self.arena.get(id).kind()
    }

    pub fn node_detail(&self, id: NodeId) -> Option<String> {
        self.arena.get(id).detail()
    }

    pub fn node_properties(&self, id: NodeId) -> Vec<(&'static str, String)> {
        self.arena.get(id).properties()
    }

    pub fn node_test_ids(&self, id: NodeId) -> &[String] {
        self.test_ids.of(id)
    }

    pub fn node_rect(&self, id: impl Into<NodeId>) -> Option<Rect> {
        let id = id.into();
        self.rects.get(&id)
    }

    pub fn set_test_id(&mut self, id: NodeId, test_id: impl Into<String>) {
        let test_id = test_id.into();
        if test_id.is_empty() {
            return;
        }
        if self.test_ids.set(id, test_id) {
            self.arena.describe_again(id);
        }
    }

    pub fn clear_test_id(&mut self, id: NodeId, test_id: &str) {
        self.test_ids.clear(id, test_id);
        if self.arena.contains(id) {
            self.arena.describe_again(id);
        }
    }

    fn live_nodes(&self) -> HashSet<NodeId> {
        let mut live = HashSet::default();
        let mut pending: Vec<NodeId> = self.root.into_iter().collect();
        while let Some(id) = pending.pop() {
            if self.arena.contains(id) && live.insert(id) {
                pending.extend(self.arena.get(id).live_children());
            }
        }
        live
    }

    pub fn find_test_ids(&self, test_id: &str) -> Vec<NodeId> {
        self.test_ids.named_in(test_id, &self.live_nodes())
    }

    pub fn find_test_id(&self, test_id: &str) -> Option<NodeId> {
        let named = self.find_test_ids(test_id);
        if named.len() > 1 {
            panic!(
                "test id {test_id:?} names {} nodes in the tree; give each its own id",
                named.len()
            );
        }
        named.first().copied()
    }

    pub fn contains(&self, id: impl Into<NodeId>) -> bool {
        let id = id.into();
        self.arena.contains(id)
    }

    /// What the document measured of its recent frames.
    pub fn performance(&self) -> &PerformanceTracker {
        &self.performance
    }

    pub fn performance_mut(&mut self) -> &mut PerformanceTracker {
        &mut self.performance
    }

    /// Tells `flashes` what the document's nodes change and what it paints again, or no one.
    pub fn set_paint_flashes(&mut self, flashes: Option<Rc<dyn crate::paint_tools::PaintFlashes>>) {
        self.flashes = flashes;
    }

    /// The document's input as views read it: where the focus is, whether the keyboard and a
    /// touch are in play, the modifiers held and the keys intercepted.
    pub fn input(&self) -> &crate::document_input::DocumentInput {
        &self.input
    }

    /// Its windows as its host shows them: whether the host opens or places them, whether the
    /// main one fills its screen, and the part of each its windows should stay in. What needs
    /// the tree (`window_of`, `window_rect`, ...) is the document's own.
    pub fn windows(&self) -> &crate::window::hosted::DocumentWindows {
        &self.windows
    }

    /// The document's preferences as they are now (`current`, `motion`, colours as they resolve)
    /// and as they change (`watch_theme`, `watch_motion`, ...). A component that animates follows
    /// the motion; one that reads it as it starts something reads it once.
    pub fn preferences(&self) -> &crate::preferences::DocumentPreferences {
        &self.preferences
    }

    /// What the document asks of its platform: the clipboard, the share sheet, a paste and file
    /// dialogs, sent at the end of the frame.
    pub fn requests(&mut self) -> &mut crate::requests::DocumentRequests {
        &mut self.requests
    }

    /// Who hears keys, by where they listen.
    pub fn keys(&self) -> &crate::keys::KeyListeners {
        &self.keys
    }

    /// Who hears pastes, by the node they listen at.
    pub fn pastes(&self) -> &crate::paste::PasteListeners {
        &self.pastes
    }

    /// How many fields it holds that a secret is typed in, which each counts itself in while it stands.
    pub fn masked_fields(&self) -> Rc<Cell<usize>> {
        Rc::clone(&self.masked_fields)
    }

    pub fn animations(&self) -> Rc<Cell<usize>> {
        Rc::clone(&self.animations)
    }

    pub fn set_color_definitions(&mut self, colors: beui_types::ColorDefinitions) {
        if self.preferences.set_colors(colors) {
            self.arena.invalidate();
        }
    }

    fn follow_preferences(&mut self, layers: beui_types::PreferenceLayers) {
        if self.preferences.holds(&layers) {
            return;
        }
        crate::current::run_in(self, |document| {
            if crate::preferences::DocumentPreferences::apply(document, layers) {
                document.arena.invalidate();
            }
        });
    }

    pub(crate) fn set_accessibility(&mut self, id: NodeId, node: Node, rank: u64) {
        if self
            .accessibility_ranks
            .get(&id)
            .is_some_and(|held| *held > rank)
        {
            return;
        }
        self.accessibility_ranks.insert(id, rank);
        if self.accessibility.get(&id) != Some(&node) {
            self.accessibility.insert(id, node);
            self.arena.describe_again(id);
        }
    }

    /// Describes the first node at or within `id` that has accessibility of its own with
    /// `description`, where that gives no description and another label, as a tooltip describes
    /// the control it wraps; `None` takes it away.
    /// The node is found when this is called: one that appears within later is not described.
    pub fn set_description(&mut self, bound: NodeId, description: Option<String>) {
        let id = self.described_within(bound).unwrap_or(bound);
        if let Some(previous) = self.described_for.insert(bound, id)
            && previous != id
            && self.descriptions.remove(&previous).is_some()
        {
            self.arena.describe_again(previous);
        }
        if self.descriptions.get(&id) == description.as_ref() {
            return;
        }
        match description {
            Some(description) => self.descriptions.insert(id, description),
            None => self.descriptions.remove(&id),
        };
        self.arena.describe_again(id);
    }

    /// The description `set_description` gave `id`.
    pub(crate) fn description(&self, id: NodeId) -> Option<&str> {
        self.descriptions.get(&id).map(String::as_str)
    }

    fn deliver_file_dialogs(&mut self, ctx: &Context) {
        let delivered = self.requests.answered_file_dialogs(ctx);
        if delivered.is_empty() {
            return;
        }
        let context = self.reactive_scope().context();
        let _guard = crate::current::install(self);
        context.run(|| {
            for deliver in delivered {
                deliver();
            }
        });
    }

    pub(crate) fn drain_removals(&mut self) {
        while self.arena.removals_pending() {
            let context = self.reactive_scope().context();
            let removals = self.arena.take_removals();
            let guard = crate::current::install(self);
            let installed = guard.installed();
            match installed {
                true => {
                    context.run(|| {
                        crate::current::with_document(|document| document.remove_nodes(&removals))
                    });
                    drop(guard);
                }
                false => {
                    drop(guard);
                    self.remove_nodes(&removals);
                }
            }
            self.arena.give_back_removals(removals);
        }
    }

    /// Shows the document in its window `rect`: clear of what the window keeps clear
    /// (`Windows::set_safe_area`), which its root is offered as insets.
    pub fn show(&mut self, ctx: &Context, rect: Rect) {
        self.show_with_tools(ctx, ctx.windows().show_in(rect));
        if let Some(appearance) = &self.appearance {
            ctx.set_appearance(appearance);
        }
    }

    fn show_with_tools(&mut self, ctx: &Context, rect: Rect) {
        if let Some(mut tools) = self.tools.take() {
            tools.show(self, ctx, rect);
            if self.tools.is_none() {
                self.tools = Some(tools);
            }
            return;
        }
        self.flashes = None;
        let content = trim_bottom(rect, ctx.simulation().measure_mouse(rect)).0;
        crate::software_keyboard::show_with_keyboard(self, ctx, content, |document, content| {
            document.show_screen(ctx, content)
        });
        ctx.simulation().show_mouse(rect);
    }

    /// Runs once the frame's input has been dispatched and before anything is laid
    /// out, to start work that input caused while the document lays out.
    pub fn on_interacted(&mut self, interacted: impl Fn() + 'static) {
        self.interaction_done = Some(Rc::new(interacted));
    }

    pub fn on_laid_out(&mut self, laid_out: impl Fn() + 'static) {
        self.laid_out = Some(Rc::new(laid_out));
    }

    pub fn run_laid_out_again(&mut self) {
        self.laid_out_again = true;
    }

    pub fn set_keyboard_host(&mut self, host: Box<dyn crate::software_keyboard::KeyboardHost>) {
        self.keyboard_host = Some(host);
    }

    pub(crate) fn has_keyboard_host(&self) -> bool {
        self.keyboard_host.is_some()
    }

    pub(crate) fn take_keyboard_host(
        &mut self,
    ) -> Option<Box<dyn crate::software_keyboard::KeyboardHost>> {
        self.keyboard_host.take()
    }

    pub fn set_tools(&mut self, tools: Box<dyn Tools>) {
        self.tools = Some(tools);
    }

    pub fn tools<T: 'static>(&self) -> Option<&T> {
        self.tools.as_ref()?.as_any().downcast_ref::<T>()
    }

    pub fn tools_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.tools.as_mut()?.as_any_mut().downcast_mut::<T>()
    }

    pub fn hide(&mut self) {
        if !std::mem::replace(&mut self.hidden, true) {
            self.conceal_embeds(true);
        }
    }

    fn conceal_embeds(&mut self, concealed: bool) {
        self.embeds.retain(|embed| match embed.upgrade() {
            Some(embed) => {
                embed.conceal(concealed);
                true
            }
            None => false,
        });
    }

    pub fn show_screen(&mut self, ctx: &Context, rect: Rect) {
        if let Some(pos) = ctx
            .input(|input| input.pointer.pos)
            .filter(|pos| rect.contains(*pos))
        {
            self.input.screen_pointer = Some(pos);
        }
        let placement = ctx.simulation().screen().and_then(|simulation| {
            simulation.place(rect, self.input.screen_pointer, ctx.pixels_per_point())
        });
        // A window simulated inside this one keeps nothing clear.
        self.offer_insets(match placement {
            Some(_) => Sides::ZERO,
            None => ctx.windows().insets_beside(rect),
        });
        let reach = self.with_insets(rect);
        let previous = self.placement.replace((rect, placement));
        if previous != Some((rect, placement)) {
            ctx.report_damage(reach);
        }
        if previous.and_then(|(_, previous)| previous) != placement {
            ctx.request_repaint();
        }
        ctx.simulation()
            .set_screen_scale(placement.map_or(1.0, |placement| placement.scale));
        match placement {
            Some(placement) => {
                let shown = placement.shown();
                let painter = ctx.painter();
                for backdrop in screen_simulation::around(rect, shown)
                    .into_iter()
                    .filter(Rect::is_positive)
                {
                    painter.rect_filled(backdrop, 0.0, screen_simulation::BACKDROP);
                }
                ctx.clipped(shown.intersect(rect), || {
                    ctx.scaled(placement.scale, || {
                        self.show_content(ctx, placement.screen);
                    });
                });
            }
            None => self.show_content(ctx, rect),
        }
    }

    /// The scale of the simulated screen the document is shown on, 1 on none: what views read.
    /// The platform's and the inspector's side, which sets it, is
    /// `Context::simulation().screen_scale()`.
    pub fn screen_scale(&self) -> f32 {
        self.shown_screen().map_or(1.0, |placement| placement.scale)
    }

    pub fn shown_screen(&self) -> Option<Placement> {
        self.placement.and_then(|(_, placement)| placement)
    }

    /// The frame's time as the document sees it. Outside beui-core, views read it with
    /// `timer::now` and platforms with `Context::clock`.
    pub(crate) fn now(&self) -> Instant {
        self.context()
            .map_or(self.now, |context| context.clock().now().max(self.now))
    }

    pub(crate) fn name_component(
        &mut self,
        id: NodeId,
        name: beui_tree::component::ComponentRecord,
    ) {
        self.components.name(id, name);
    }

    pub fn component_names(&self, id: NodeId) -> Vec<&'static str> {
        self.components(id)
            .iter()
            .map(|component| component.info.name)
            .collect()
    }

    pub fn components(&self, id: NodeId) -> &[beui_tree::component::ComponentRecord] {
        self.components.records(id)
    }

    pub(crate) fn set_component_state_dyn(&mut self, id: NodeId, state: Box<dyn Any>) {
        self.components.set_state(id, state);
    }

    pub fn api<A: Clone + 'static>(&self, id: NodeId) -> A {
        self.component_state::<A>(id).clone()
    }

    pub(crate) fn component_state<T: 'static>(&self, id: NodeId) -> &T {
        self.components
            .state::<T>(id)
            .unwrap_or_else(|| panic!("component has no {} state", std::any::type_name::<T>()))
    }

    pub fn set_raised(&mut self, node: NodeId, raised: bool) {
        let changed = match raised {
            true => self.raised.insert(node),
            false => self.raised.remove(&node),
        };
        if !changed || !self.arena.contains(node) {
            return;
        }
        if let Some(parent) = self.arena.parent(node) {
            self.arena.repaint_node(parent);
        }
    }

    /// `children` in the order a list, a grid or a virtual list draws them: those raised, by the
    /// component or by the handles of a text in them, last, over the others.
    pub(crate) fn raised_last(&self, mut children: Vec<NodeId>) -> Vec<NodeId> {
        if !self.raised.is_empty() || !self.handled.is_empty() {
            children.sort_by_key(|child| self.rise(*child));
        }
        children
    }

    /// `children` in the order layers draw them: those raised by the component last. The handles of
    /// a text in one raise it over none of what is laid over it.
    pub(crate) fn raised_layers_last(&self, mut children: Vec<NodeId>) -> Vec<NodeId> {
        if !self.raised.is_empty() {
            children.sort_by_key(|child| self.raised.contains(child));
        }
        children
    }

    /// How far `node` is raised over its siblings: 0 is not at all.
    fn rise(&self, node: NodeId) -> u8 {
        let raised = !self.raised.is_empty() && self.raised.contains(&node);
        let handled = match self.handled.is_empty() {
            true => 0,
            false => self.handled.get(&node).copied().unwrap_or(0),
        };
        handled.max(u8::from(raised))
    }

    pub(crate) fn handled_texts(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.handled_texts.iter().copied()
    }

    pub(crate) fn note_text_handles(&mut self, text: NodeId, shown: bool) {
        match shown {
            true => self.handled_texts.insert(text),
            false => self.handled_texts.remove(&text),
        };
    }

    /// The node that holds `node` in the same layer.
    fn holder(&self, node: NodeId) -> Option<NodeId> {
        self.arena
            .parent(node)
            .filter(|parent| !self.arena.get(*parent).as_any().is::<OverlayNode>())
    }

    /// What scrolls `node`: the nearest `Offset` around it, or with none the outermost canvas that
    /// scrolls across, as a line of text does in its field. A canvas that pans is no scroller: its
    /// items keep their order.
    fn scrolled_by(&self, node: NodeId) -> Option<NodeId> {
        let mut scroller = None;
        let mut around = self.holder(node);
        while let Some(id) = around {
            let element = self.arena.get(id).as_any();
            if element.is::<OffsetNode>() {
                return Some(id);
            }
            if let Some(canvas) = element.downcast_ref::<CanvasNode>() {
                if canvas.scrolls_across() {
                    scroller = Some(id);
                } else if canvas.pans() {
                    return scroller;
                }
            }
            around = self.holder(id);
        }
        scroller
    }

    /// Whether something that sticks in a list around `node` lies over it at `pos`.
    pub(crate) fn stuck_over(&self, node: NodeId, pos: Pos2) -> bool {
        let mut child = node;
        while let Some(parent) = self.holder(child) {
            if let Some(list) = self.arena.get(parent).as_any().downcast_ref::<ListNode>() {
                let mut stuck = list.sticking().filter(|stuck| *stuck != child);
                if stuck.any(|stuck| self.rects.get(&stuck).is_some_and(|at| at.contains(pos))) {
                    return true;
                }
            }
            child = parent;
        }
        false
    }

    /// Draws the handles `scroller` was handed, over what it scrolls and past its edges.
    pub(crate) fn paint_hung_handles(&self, scroller: NodeId, painter: &Painter) {
        for handle in self.hung.get(&scroller).into_iter().flatten() {
            // Each in a group of its own, so one that moves has none of what lies between them
            // drawn again.
            handle.paint(self, &painter.transformed(Vec2::ZERO, 1.0));
        }
    }

    /// Hands the handles of each text that scrolls to what scrolls it to draw: a handle hangs below its line
    /// and to its sides, so at the edge of what scrolls the text it would be cut off there.
    pub(super) fn hang_handles(&mut self) {
        if self.handled_texts.is_empty() && self.hung.is_empty() {
            return;
        }
        let mut hung: HashMap<NodeId, Vec<HungHandle>> = HashMap::default();
        let texts: Vec<NodeId> = self.handled_texts().collect();
        for text in texts {
            let scroller = self.scrolled_by(text);
            let node = NodeOf::<TextNode>::assumed(text);
            if self.arena.get_as::<TextNode>(node).hung != scroller.is_some() {
                self.arena.paint_mut_as::<TextNode>(node).hung = scroller.is_some();
            }
            let Some(scroller) = scroller else {
                continue;
            };
            let around = self.rects.placed(&scroller).and_then(|placed| placed.space);
            let around = self.rects.transform(around);
            let handles = handles_in_sight(self, &self.rects, text);
            let handles = handles.into_iter().map(|handle| HungHandle {
                caret: around.local_rect(handle.caret),
                scale: handle.scale / around.scale,
                ..handle
            });
            hung.entry(scroller).or_default().extend(handles);
        }
        for handles in hung.values_mut() {
            handles.sort_by_key(|hung| beui_types::text::handles_rise([hung.handle]));
        }
        let before = std::mem::replace(&mut self.hung, hung);
        let changed = (self.hung.iter())
            .filter(|(id, handles)| before.get(id) != Some(handles))
            .chain((before.iter()).filter(|(id, _)| !self.hung.contains_key(id)));
        for (id, _) in changed {
            if self.arena.contains(*id) {
                self.arena.repaint_node(*id);
            }
        }
    }

    /// Raises each text that shows handles, and all that holds it in its layer, since a handle hangs below its
    /// line: the text that follows, its selection too, would be drawn over it, as would what is
    /// below a field with its handle under it. The one with a selection's start goes over the one
    /// with its end, which may follow it.
    fn raise_handled(&mut self) {
        if self.handled_texts.is_empty() && self.handled.is_empty() {
            return;
        }
        let mut handled: HashMap<NodeId, u8> = HashMap::default();
        for text in &self.handled_texts {
            let rise = self.arena.get_as::<TextNode>(NodeOf::assumed(*text)).rise();
            let mut above = Some(*text);
            while let Some(id) = above {
                let raised = handled.entry(id).or_default();
                *raised = rise.max(*raised);
                above = self.holder(id);
            }
        }
        let before = std::mem::replace(&mut self.handled, handled);
        let moved = (self.handled.iter())
            .filter(|(id, rise)| before.get(id) != Some(rise))
            .chain((before.iter()).filter(|(id, _)| !self.handled.contains_key(id)));
        for (id, _) in moved {
            if self.arena.contains(*id)
                && let Some(parent) = self.arena.parent(*id)
            {
                self.arena.repaint_node(parent);
            }
        }
    }

    /// Runs `report` after the layout walk. Reports run together, and whatever they
    /// change is laid out again (only the changed nodes and their ancestors) until
    /// nothing changes, at most eight layouts a frame. Prefer reporting what drives
    /// paint rather than layout: each extra layout costs the frame.
    pub fn report_after_layout(&mut self, report: impl FnOnce() + 'static) {
        self.reports.push(Box::new(report));
    }

    /// Builds `node`'s own subtree while it is being laid out: lends this
    /// `&mut Document` to `with_document` calls inside `build`, and keeps what the
    /// build invalidates from marking `node` or its ancestors, which are mid-layout.
    /// Flush the build with `ScopeContext::flush_owned`; writes to signals outside the
    /// subtree wake their effects once the walk ends.
    pub(crate) fn build_within<R>(&mut self, node: NodeId, build: impl FnOnce() -> R) -> R {
        let outer = self.arena.fence(Some(node));
        let built = self.lend(build);
        self.arena.fence(outer);
        built
    }

    /// For a node whose own size changed while it was laid out (a `VirtualList` whose
    /// rows measured differently): it is measured again in the next layout of this
    /// frame.
    pub(crate) fn invalidate_after_layout(&mut self, id: NodeId) {
        self.invalidated.push(id);
    }

    pub(crate) fn invalidated_after_layout(&self) -> usize {
        self.invalidated.len()
    }

    pub fn measured(&mut self, id: NodeId, available: Vec2) -> Option<Vec2> {
        if self.arena.stale(id) {
            self.measurements.forget(id);
            return None;
        }
        let scale = self.laid_out_at();
        self.measurements.size(id, scale, available)
    }

    pub(crate) fn note_offer_dependent(&mut self) {
        self.measurements.note_offer_dependent();
    }

    pub(crate) fn enter_offer(&mut self) -> bool {
        self.measurements.enter_offer()
    }

    pub(crate) fn leave_offer(&mut self, outer: bool) -> bool {
        self.measurements.leave_offer(outer)
    }

    pub(crate) fn remember_measurement(
        &mut self,
        id: NodeId,
        available: Vec2,
        size: Vec2,
        offer_dependent: bool,
        watermark: u64,
    ) {
        if self.arena.layout_revision != watermark {
            return;
        }
        self.arena.clear_stale(id);
        let scale = self.laid_out_at();
        self.measurements
            .keep_size(id, scale, available, size, offer_dependent);
    }

    pub(crate) fn measured_baseline(&self, id: NodeId, available: Vec2) -> Option<Option<f32>> {
        if self.arena.stale(id) {
            return None;
        }
        self.measurements
            .baseline(id, self.laid_out_at(), available)
    }

    pub(crate) fn remember_baseline(
        &mut self,
        id: NodeId,
        available: Vec2,
        baseline: Option<f32>,
        watermark: u64,
    ) {
        if self.arena.layout_revision != watermark || self.arena.stale(id) {
            return;
        }
        let scale = self.laid_out_at();
        self.measurements
            .keep_baseline(id, scale, available, baseline);
    }

    pub(crate) fn measured_min_width(&self, id: NodeId) -> Option<f32> {
        if self.arena.stale(id) {
            return None;
        }
        self.measurements.min_width(id, self.laid_out_at())
    }

    pub(crate) fn remember_min_width(&mut self, id: NodeId, width: f32, watermark: u64) {
        if self.arena.layout_revision != watermark || self.arena.stale(id) {
            return;
        }
        let scale = self.laid_out_at();
        self.measurements.keep_min_width(id, scale, width);
    }

    pub(crate) fn measured_least_length(
        &self,
        id: NodeId,
        direction: Direction,
        cross: f32,
    ) -> Option<f32> {
        if self.arena.stale(id) {
            return None;
        }
        self.measurements
            .least_length(id, self.laid_out_at(), direction, cross)
    }

    pub(crate) fn remember_least_length(
        &mut self,
        id: NodeId,
        direction: Direction,
        cross: f32,
        least: f32,
        watermark: u64,
    ) {
        if self.arena.layout_revision != watermark || self.arena.stale(id) {
            return;
        }
        let scale = self.laid_out_at();
        self.measurements
            .keep_least_length(id, scale, direction, cross, least);
    }

    pub(crate) fn note_least_length(&self, reused: bool) {
        let counter = match reused {
            true => &self.work.reused_least_lengths,
            false => &self.work.least_lengths,
        };
        counter.set(counter.get() + 1);
    }

    pub(crate) fn note_measured(&self, reused: bool) {
        let counter = match reused {
            true => &self.work.reused_measurements,
            false => &self.work.measured,
        };
        counter.set(counter.get() + 1);
    }

    pub(crate) fn note_placed_work(&self, reused: bool) {
        let counter = match reused {
            true => &self.work.reused_placements,
            false => &self.work.placed,
        };
        counter.set(counter.get() + 1);
    }

    pub(crate) fn note_painted(&self, reused: bool) {
        let counter = match reused {
            true => &self.work.replayed_nodes,
            false => &self.work.painted_nodes,
        };
        counter.set(counter.get() + 1);
    }

    pub(crate) fn enter_measure(&mut self, id: NodeId) -> Option<NodeId> {
        self.layout_parent.replace(id)
    }

    pub(crate) fn leave_measure(&mut self, parent: Option<NodeId>) {
        self.layout_parent = parent;
    }

    pub(crate) fn enter_layout(&mut self, id: NodeId) -> LayoutFrame {
        let frame = LayoutFrame {
            parent: self.layout_parent,
            base: self.placements.base(),
        };
        self.layout_parent = Some(id);
        frame
    }

    pub(crate) fn leave_layout(&mut self, id: NodeId, frame: LayoutFrame, out: &Rects) {
        self.layout_parent = frame.parent;
        let mut dropped = Vec::new();
        for child in self.placements.dropped_children(id, frame.base) {
            self.drop_placement(child, out, &mut dropped);
        }
        for node in dropped {
            self.release_placement(node);
        }
        self.placements.end(frame.base);
    }

    fn release_placement(&mut self, id: NodeId) {
        if !self.arena.contains(id) {
            return;
        }
        let mut element = self.arena.take(id);
        element.unplaced(self);
        self.arena.put_back(id, element);
    }

    fn drop_placement(&mut self, id: NodeId, out: &Rects, dropped: &mut Vec<NodeId>) {
        if self.reached_pass.get(&id) == Some(&self.layout_pass) {
            return;
        }
        let children = self.placements.drop(id);
        if out.remove(&id).is_some() {
            self.accessibility_tree.get_mut().forget(id, &self.arena);
            self.tell_anew(id);
        }
        dropped.push(id);
        for child in children {
            self.drop_placement(child, out, dropped);
        }
    }

    fn release_forgotten(&mut self, id: NodeId) {
        let rects = Rc::clone(&self.rects);
        let mut dropped = Vec::new();
        self.drop_placement(id, &rects, &mut dropped);
        for node in dropped {
            self.release_placement(node);
        }
    }

    fn forget_placement(&mut self, id: NodeId) {
        let rects = Rc::clone(&self.rects);
        self.drop_placement(id, &rects, &mut Vec::new());
    }

    pub fn layout_pass(&self) -> u64 {
        self.layout_pass
    }

    pub fn laying_out(&self) -> Option<NodeId> {
        self.layout_parent
    }

    /// Called during layout by content that moved what lies above the scroll's anchor
    /// (a `VirtualList` whose rows above the view measured other than their estimate).
    /// The nearest enclosing `Offset` adds it to the anchor's drift and any reveal,
    /// and moves by the sum in the frame's next layout.
    pub fn report_anchor_shift(&mut self, shift: f32) {
        self.anchor_shift += shift;
    }

    pub(crate) fn note_rows_missing(&mut self) {
        self.rows_missing = true;
    }

    pub(crate) fn has_rows_missing(&self) -> bool {
        self.rows_missing
    }

    pub(crate) fn replace_pinned_to_end(
        &mut self,
        pinned: Option<beui_types::Direction>,
    ) -> Option<beui_types::Direction> {
        std::mem::replace(&mut self.pinned_to_end, pinned)
    }

    pub(crate) fn pinned_to_end(&self) -> Option<beui_types::Direction> {
        self.pinned_to_end
    }

    pub(crate) fn take_anchor_shift(&mut self) -> f32 {
        std::mem::take(&mut self.anchor_shift)
    }

    pub(crate) fn forget_placing(&mut self) {
        self.placements.clear();
    }

    pub(crate) fn note_placed(&mut self, id: NodeId) {
        self.placements.note_placed(id);
        self.reached_pass.insert(id, self.layout_pass);
    }

    pub(crate) fn reuse_placement(
        &mut self,
        id: NodeId,
        rect: Rect,
        given: PainterState,
        own: PainterState,
        out: &Rects,
    ) -> bool {
        let reusable = !self.arena.unplaced(id)
            && out.placed(&id).is_some_and(|placed| {
                placed.space == given.space && placed.rect.size() == rect.size()
            })
            && self
                .placements
                .get(id)
                .is_some_and(|held| held.own.settles(own) && held.sight.holds(held.own, own))
            && self.placements.placed_children(id);
        if !reusable {
            return false;
        }
        if let Some(held) = self.placements.get_mut(id) {
            held.given = given;
            held.own = own;
        }
        let placed = Placed {
            rect,
            space: given.space,
        };
        let previous = out.insert(id, placed);
        let moved = previous != Some(placed);
        out.set_space(SpaceId::of(id), given.space, rect.min.to_vec2(), given.clip);
        if moved {
            let accessibility = self.accessibility_tree.get_mut();
            accessibility.mark(id, Mark::MOVED, &self.arena);
            self.repaint_painter_of(id);
        }
        self.tell_placed(id, previous, placed);
        true
    }

    fn repaint_painter_of(&mut self, id: NodeId) {
        if let Some(parent) = self.arena.parent(id) {
            self.arena.note_relaid(parent);
        }
    }

    pub(crate) fn record_placement(
        &mut self,
        id: NodeId,
        rect: Rect,
        given: PainterState,
        own: PainterState,
        out: &Rects,
        culled: bool,
    ) {
        let placed = Placed {
            rect,
            space: given.space,
        };
        let previous = out.insert(id, placed);
        out.set_space(SpaceId::of(id), given.space, rect.min.to_vec2(), given.clip);
        self.tell_placed(id, previous, placed);
        self.arena.clear_unplaced(id);
        if self.arena.get(id).paints_from_layout() {
            self.arena.note_relaid(id);
        }
        self.placed_pass.insert(id, self.layout_pass);
        let held = crate::placements::Placing {
            given,
            own,
            sight: match culled {
                true => Sight::hidden(rect.size(), own),
                false => Sight::shown(rect.size()),
            },
            culled,
        };
        let previous_held = self
            .placements
            .insert(id, held)
            .map(|held| (held.given.clip, held.culled));
        if previous != Some(placed) {
            let parent = self.layout_parent;
            self.accessibility_tree
                .get_mut()
                .mark_placed(id, parent, &self.arena);
        }
        if previous.map(|previous| previous.rect.min) != Some(rect.min)
            || previous_held.map(|(_, was)| was) != Some(culled)
        {
            self.repaint_painter_of(id);
        }
        if previous.is_some_and(|previous| previous.rect.size() != rect.size()) {
            self.arena.note_relaid(id);
        }
        if culled {
            let mut dropped = Vec::new();
            for child in self.placements.replace_children(id, Vec::new()) {
                self.drop_placement(child, out, &mut dropped);
            }
            if previous_held.is_none_or(|(_, was)| !was) {
                dropped.push(id);
            }
            for node in dropped {
                self.release_placement(node);
            }
        }
    }

    pub fn is_culled(&self, id: NodeId) -> bool {
        self.placements.get(id).is_some_and(|held| held.culled)
    }

    pub(crate) fn culls(&mut self, id: NodeId, size: Vec2, own: PainterState) -> bool {
        !Sight::shows(size, own)
            && !self.is_overlay_open(id)
            && !self.holds_kept(id)
            && !self.holds_focus(id)
    }

    /// Whether an open overlay or what is to be revealed lies within `id`: an overlay shows
    /// wherever what holds it was scrolled, and where a scroll goes to reveal something is known
    /// once that is laid out, so what holds either is never culled.
    fn holds_kept(&mut self, id: NodeId) -> bool {
        let pass = self.layout_pass;
        if !self.culling.walked_kept(pass) {
            let overlays = self.open_overlays();
            let overlays = overlays.iter().map(|overlay| overlay.id());
            let revealed = self.reveals.values().map(|(target, _)| *target);
            let kept = overlays.chain(revealed).collect();
            self.culling.walk_kept(&self.arena, pass, kept);
        }
        self.culling.holds_kept(pass, id)
    }

    fn holds_focus(&mut self, id: NodeId) -> bool {
        let Some(focused) = self.input.focused else {
            return false;
        };
        self.culling
            .holds_focus(&self.arena, self.layout_pass, focused, id)
    }

    /// The child of `list` that a node to be revealed whole is or is in.
    pub(crate) fn revealed_in(&self, list: NodeId) -> Option<NodeId> {
        let whole = self.reveals.values().filter(|(_, part)| part.is_none());
        whole.into_iter().find_map(|(target, _)| {
            let mut node = *target;
            for _ in 0..ANCESTOR_LIMIT {
                match self.arena.parent(node)? {
                    above if above == list => return Some(node),
                    above => node = above,
                }
            }
            None
        })
    }

    pub(crate) fn culled_ancestor(&self, id: NodeId) -> Option<NodeId> {
        let mut current = Some(id);
        for _ in 0..ANCESTOR_LIMIT {
            let node = current?;
            if self.is_culled(node) {
                return Some(node);
            }
            current = self.arena.parent(node);
        }
        None
    }

    /// The layout of `id`, which is running, holds as long as `sight` does too.
    pub(crate) fn limit_sight(&mut self, id: NodeId, sight: Sight) {
        if let Some(held) = self.placements.get_mut(id) {
            held.sight = held.sight.and(sight);
        }
    }

    pub(crate) fn note_space_reads(&mut self, id: NodeId, reads: bool, base: usize) {
        let Some(held) = self.placements.get(id) else {
            return;
        };
        let own = held.own;
        let mut sight = held.sight.exact(reads);
        for child in self.placements.placed_since(base) {
            if let Some(held) = self.placements.get(*child) {
                sight = sight.and(held.sight.beneath(held.own, own));
            }
        }
        if let Some(held) = self.placements.get_mut(id) {
            held.sight = sight;
        }
    }

    pub(crate) fn enter_space(
        &mut self,
        host: NodeId,
        slot: u8,
        painter: &Painter,
        translation: Vec2,
        clip: Rect,
        out: &Rects,
    ) -> Painter {
        self.enter_zoomed_space(host, slot, painter, translation, Zoom::NONE, clip, out)
    }

    pub(crate) fn enter_zoomed_space(
        &mut self,
        host: NodeId,
        slot: u8,
        painter: &Painter,
        translation: Vec2,
        zoom: Zoom,
        clip: Rect,
        out: &Rects,
    ) -> Painter {
        let space = SpaceId::inside(host, slot);
        let entered = painter.zoomed(space, translation, zoom, clip);
        let state = painter.state();
        let kept = state.clip.intersect(clip);
        if out.set_scaled_space(space, state.space, translation, zoom.scale, kept) {
            self.accessibility_tree.get_mut().move_space(space);
            self.tell_carried(host);
        }
        entered
    }

    pub fn viewport_rect(&self) -> Rect {
        self.windows
            .viewport
            .map(|(_, rect)| rect)
            .unwrap_or_else(|| {
                self.viewport
                    .as_ref()
                    .map_or(Rect::NOTHING, |(_, rect, _)| *rect)
            })
    }

    /// The pixels per point the document was last shown at: what views read. The platform's
    /// side, with its setter, is `Context::pixels_per_point`.
    pub fn pixels_per_point(&self) -> f32 {
        self.viewport.as_ref().map_or(1.0, |(_, _, scale)| *scale)
    }

    /// Lays `text` out for a window laid out at `scale` pixels per point.
    pub fn layout_text(
        &self,
        text: &str,
        font: FontId,
        layout: TextLayout,
        scale: f32,
    ) -> Option<Galley> {
        Some(self.context()?.layout_at(text, font, layout, scale))
    }

    /// The pixels per point of the window being laid out or drawn, else the document's.
    fn laid_out_at(&self) -> f32 {
        self.context().map_or(1.0, Context::pixels_per_point)
    }

    pub(crate) fn pixel_grid(&self) -> PixelGrid {
        PixelGrid::new(self.laid_out_at())
    }

    /// The pixel grid `window` is laid out on, whether or not it is being laid out now.
    pub(crate) fn pixel_grid_in(&self, window: WindowId) -> PixelGrid {
        PixelGrid::new(
            self.context()
                .map_or(1.0, |context| context.layout_scale(window)),
        )
    }

    pub fn measure_node(&mut self, ctx: &Context, node: NodeId, available: Vec2) -> Option<Vec2> {
        if !self.arena.contains(node) {
            return None;
        }
        let root = node;
        let painter = ctx.window_painter(self.window_of(node));
        let context = self.reactive_scope().context();
        let mut measured = None;
        {
            let _guard = crate::current::install(self);
            context.run(|| {
                crate::current::with_document(|document| {
                    measured = Some(layout::measure(document, &painter, root, available));
                });
            });
        }
        measured
    }

    pub(crate) fn needs_layout(&self) -> bool {
        self.layout_revision != self.arena.layout_revision
            || self.root.is_some_and(|root| self.arena.unplaced(root))
    }

    pub(crate) fn layout_frame(&self) -> u64 {
        self.layout_frame
    }
}

pub fn trim_bottom(rect: Rect, height: f32) -> (Rect, Rect) {
    let height = height.clamp(0.0, rect.height().max(0.0));
    let edge = rect.bottom() - height;
    (
        Rect::from_min_max(rect.min, pos2(rect.right(), edge)),
        Rect::from_min_max(pos2(rect.left(), edge), rect.max),
    )
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

/// What it left outside itself goes with it: the actions its context lists, and what the
/// reactive runtime holds for its zone once nothing in its scope is left to run.
impl Drop for Document {
    fn drop(&mut self) {
        self.actions.detach(self.accessibility_id);
        if let Some(drags) = self.drags.take() {
            drags.forget();
        }
        self.reactive_scope.dispose();
        ::beui_reactive::forget_zone(self.zone);
    }
}

impl crate::program::Program for Document {
    fn update(&mut self, context: &Context, rect: Rect) {
        self.show(context, rect);
    }
}

#[cfg(test)]
mod tests;

/// One window of a frame whose painting the installed paint tools check.
struct Check {
    window: WindowId,
    viewport: Rect,
    previous: Vec<(Rc<Display>, Vec2)>,
    region: Region,
    moved: Option<Moved>,
}
