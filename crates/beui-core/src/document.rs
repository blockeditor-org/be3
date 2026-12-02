use be_lib_stable_hash::{HashMap, HashSet};
use beui_reactive::Get;
use beui_reactive::Set;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Instant;

use accesskit::Node;

use crate::accessibility::{self, AccessibilityTree};
use crate::child_list::{ChildHost, NodeChildren};
use crate::context::{Context, Moved};
use crate::damage::Damage;
use crate::file_picker::FilePickId;
use crate::file_saver::FileSaveId;
use crate::flash::FlashLog;
use crate::font::Galley;
use crate::window::Appearance;
use crate::window::hosted::Painting;
use beui_tree::child_list::SlotId;
use beui_types::WindowId;
use beui_types::geometry::Region;
use beui_types::{FileFilter, FilePick};
use beui_types::{FileSave, SavedFile};
use beui_types::{FontId, TextLayout};
use beui_types::{Key, KeyChord, Modifiers};
use beui_types::{Pos2, Rect, Vec2, pos2};

use crate::display::Display;
use crate::interact;
use crate::layout;
use crate::node::{ANCESTOR_LIMIT, Arena, Element, NodeMap, NodeOf, Placed, Rects, SpaceId};
use crate::paint::{self, PaintCache, verify};
use crate::painter::{Painter, PainterState, Zoom};
use crate::performance::{
    FrameMeasurement, FramePerformance, FrameWork, PerformanceSnapshot, PerformanceTracker,
};
use crate::screen_simulation::{self, Placement};
use crate::sight::Sight;
use beui_types::NodeId;
use beui_types::PixelGrid;
use beui_types::layout::Direction;

type PickedCallback = Box<dyn FnOnce(FilePick)>;
type SavedCallback = Box<dyn FnOnce(FileSave)>;
pub type FingerTap = dyn Fn(usize) -> bool;

/// Runs the actions the frame's `Context::action_requests` ask for, given the focus path and
/// which window hosts which.
pub type ActionsHook = dyn Fn(&Context, &[NodeId], &[(WindowId, WindowId)]);

/// The actions a document describes outside itself, as its action registry last published them
/// (from a reactive effect, whenever the list or a field of it changes), handed to the
/// document's context (`Context::document_actions`).
#[derive(Default)]
pub struct PublishedActions {
    document: Cell<u32>,
    groups: RefCell<Vec<beui_types::ActionGroup>>,
    changed: Cell<bool>,
    context: RefCell<Option<Context>>,
}

impl PublishedActions {
    /// Hands the groups to the document's context at once, so a frame whose effects change
    /// them carries them; before the document's first frame, that frame does.
    pub fn publish(&self, groups: Vec<beui_types::ActionGroup>) {
        match self.context.borrow().as_ref() {
            Some(context) => {
                context.document_actions(self.document.get(), &groups);
                context.request_repaint();
            }
            None => self.changed.set(true),
        }
        *self.groups.borrow_mut() = groups;
    }
}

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
    pub root: Option<NodeId>,
    appearance: Option<Appearance>,
    pub focused: Option<NodeId>,
    pub(crate) focus_before: Option<NodeId>,
    pub composed: String,
    pub(crate) keyboard_held: bool,
    touched: ::beui_reactive::OwnedSignal<bool>,
    pub(crate) finger_pressed: bool,
    pub(crate) keyboard_asks: u32,
    pub activated: Option<NodeId>,
    pub activation_key: Option<Key>,
    pub rects: Rc<Rects>,
    tools: Option<Box<dyn Tools>>,
    keyboard_host: Option<Box<dyn crate::software_keyboard::KeyboardHost>>,
    inspector_requested: bool,
    screen_pointer: Option<Pos2>,
    pub last_pointer: Option<beui_types::PointerSample>,
    work_areas: HashMap<WindowId, Rect>,
    pub acted: Acted,
    placement: Option<(Rect, Option<Placement>)>,
    pub portal_holders:
        be_lib_stable_hash::HashMap<NodeId, NodeOf<crate::base::portal::PortalNode>>,
    pub(crate) layer_state: crate::layer::OpenLayers,
    pub(crate) focus_scopes: crate::focus_scope::FocusScopes,
    pub(crate) focus_dirty: bool,
    pub(crate) focus_wanted: Option<NodeId>,
    /// A root to move the focus into once it has focusables, as of a layout pass, and which of
    /// them in order (`Document::focus_into_nth`).
    pub(crate) focus_into: Option<(NodeId, u64, usize)>,
    /// Hears back, and Escape with the focus in no layer (`set_layer_listener`).
    pub(crate) layer_listener: beui_tree::callback::Callback<beui_types::LayerReport, bool>,
    /// Whether the layer listener takes back now (`set_wants_back`).
    pub(crate) wants_back: bool,
    timers: Rc<RefCell<crate::timer::Timers>>,
    /// Counts the frames that ran timers, so a frame fires each timer at most once.
    timer_frame: Cell<u64>,
    /// From the frame's timers until it asks for a frame for the next one due: a timer started
    /// meanwhile is fired late in the frame or asked for then, so it asks for nothing itself.
    timers_open: Cell<bool>,
    scale: ::beui_reactive::OwnedSignal<f32>,
    attached: ::beui_reactive::OwnedTrigger,
    focus_visible: ::beui_reactive::OwnedSignal<bool>,
    focus_watched: ::beui_reactive::OwnedSignal<Option<NodeId>>,
    locked_watched: ::beui_reactive::OwnedSignal<bool>,
    /// Bumped each time the layers change (`watch_layers`).
    layers_watched: ::beui_reactive::OwnedSignal<u64>,
    fullscreen: ::beui_reactive::OwnedSignal<bool>,
    share_sheet: ::beui_reactive::OwnedSignal<bool>,
    viewport_size: ::beui_reactive::OwnedSignal<Vec2>,
    reattached: Cell<bool>,
    pub(crate) pointer_lockers: RefCell<Vec<NodeOf<crate::base::interactive::InteractiveNode>>>,
    pub(crate) pointer_locked: Cell<bool>,
    finger_taps: RefCell<Vec<Weak<FingerTap>>>,
    pub keys: crate::keys::KeyListeners,
    pub pastes: crate::paste::PasteListeners,
    actions_hooks: RefCell<Vec<Weak<ActionsHook>>>,
    published_actions: Rc<PublishedActions>,
    hosts_watched: ::beui_reactive::OwnedSignal<Vec<(WindowId, WindowId)>>,
    hosts_generation: Cell<Option<u64>>,
    pub(crate) tapping: Option<Key>,
    keyboard: ::beui_reactive::OwnedSignal<bool>,
    input_frames: u64,
    modifiers: ::beui_reactive::OwnedSignal<Modifiers>,
    intercepted_keys: ::beui_reactive::OwnedSignal<Vec<KeyChord>>,
    pub(crate) press_claimants: HashSet<NodeId>,
    raised: HashSet<NodeId>,
    pub(crate) drawing_surfaces: HashSet<NodeId>,
    pub(crate) every_sample_surfaces: HashSet<NodeId>,
    pub(crate) outside_watchers: HashSet<NodeId>,
    pub(crate) clear_of: HashMap<NodeId, Vec<Rect>>,
    pub(crate) above_embeds: HashMap<NodeId, beui_types::AboveEmbeds>,
    pub forward: crate::interact::forward::Routing,
    pub pointers: crate::interact::pointer::Pointers,
    pub drags: Option<Rc<dyn beui_types::drag::Driver>>,
    paste_requested: bool,
    unsent_file_picks: Vec<(FileFilter, PickedCallback)>,
    waiting_file_picks: Vec<(FilePickId, PickedCallback)>,
    unsent_file_saves: Vec<(SavedFile, SavedCallback)>,
    waiting_file_saves: Vec<(FileSaveId, SavedCallback)>,
    test_ids: HashMap<String, Vec<NodeId>>,
    node_test_ids: HashMap<NodeId, Vec<String>>,
    layout_revision: u64,
    paint_revision: u64,
    painted_scrims: Option<bool>,
    reports: Vec<Box<dyn FnOnce()>>,
    invalidated: Vec<NodeId>,
    interaction_done: Option<Rc<dyn Fn()>>,
    laid_out: Option<Rc<dyn Fn()>>,
    laid_out_again: bool,
    measurements: NodeMap<Vec<Measurement>>,
    offer_dependent: bool,
    baselines: NodeMap<Vec<(Vec2, Option<f32>)>>,
    min_widths: NodeMap<f32>,
    least_lengths: NodeMap<Vec<(Direction, f32, f32)>>,
    layout_parent: Option<NodeId>,
    placed_children: NodeMap<Vec<NodeId>>,
    placing: Vec<NodeId>,
    pub interact_bounds: NodeMap<Rect>,
    pub interact_bounds_version: Option<u64>,
    pub placed_pass: NodeMap<u64>,
    pub reached_pass: NodeMap<u64>,
    layout_pass: u64,
    layout_frame: u64,
    focus_line: FocusLine,
    overlay_line: OverlayLine,
    anchor_shift: f32,
    pinned_to_end: Option<beui_types::Direction>,
    /// Each viewer's node to reveal, and the part of it (fractions of its size), if not the
    /// whole.
    pub(crate) reveals: NodeMap<(NodeId, Option<Rect>)>,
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
    pub copied: Option<crate::clipboard::Clip>,
    shared: Option<crate::clipboard::Clip>,
    next_paint: Option<Instant>,
    now: Instant,
    reactive_scope: ::beui_reactive::Scope,
    zone: u64,
    extensions: HashMap<std::any::TypeId, Box<dyn Any>>,
    node_refs: HashMap<NodeId, Vec<Weak<Cell<Option<NodeId>>>>>,
    measured: NodeMap<::beui_reactive::OwnedSignal<Option<beui_types::Measured>>>,
    measured_text: NodeMap<::beui_reactive::OwnedSignal<Option<crate::base::text::TextGeometry>>>,
    measure_pending: bool,
    component_states: HashMap<NodeId, Vec<Box<dyn Any>>>,
    component_names: HashMap<NodeId, ComponentNames>,
    pub accessibility_id: u32,
    pub accessibility: NodeMap<Node>,
    accessibility_ranks: NodeMap<u64>,
    descriptions: NodeMap<String>,
    /// For each node `set_description` was called on, the node it described.
    described_for: NodeMap<NodeId>,
    pub accessibility_tree: RefCell<AccessibilityTree>,
    performance: PerformanceTracker,
    pub work: WorkCounters,
    changes: FlashLog<NodeId>,
    damage: Damage,
    damage_flashes: FlashLog<Rect>,
    painters: NodeMap<Placing>,
    motion: ::beui_reactive::OwnedSignal<beui_types::Motion>,
    theme: ::beui_reactive::OwnedSignal<beui_types::ThemeKind>,
    colors: std::rc::Rc<beui_types::ColorDefinitions>,
    canvas_touch: ::beui_reactive::OwnedSignal<beui_types::CanvasTouch>,
    preference_layers: ::beui_reactive::OwnedSignal<beui_types::PreferenceLayers>,
    out_of_bounds: Option<Vec<(WindowId, String)>>,
    animations: Rc<Cell<usize>>,
    pub(crate) windows: crate::window::hosted::Windows,
    pub(crate) escapes: crate::escape::Escapes,
}

#[derive(Clone, Copy)]
struct Placing {
    given: PainterState,
    own: PainterState,
    sight: Sight,
    culled: bool,
}

const REMEMBERED_MEASUREMENTS: usize = 4;

/// The nodes an open overlay lies within, as of a layout pass.
#[derive(Default)]
struct OverlayLine {
    pass: Option<u64>,
    ancestors: NodeMap<u64>,
}

#[derive(Default)]
struct FocusLine {
    key: Option<(u64, NodeId)>,
    epoch: u64,
    ancestors: NodeMap<u64>,
    within: NodeMap<(u64, bool)>,
}

#[derive(Clone, Copy)]
struct Measurement {
    offered: Vec2,
    size: Vec2,
    offer_dependent: bool,
}

fn same_size(left: Vec2, right: Vec2) -> bool {
    left.x.to_bits() == right.x.to_bits() && left.y.to_bits() == right.y.to_bits()
}

fn still_fits(offered: Vec2, size: Vec2, available: Vec2) -> bool {
    axis_still_fits(offered.x, size.x, available.x)
        && axis_still_fits(offered.y, size.y, available.y)
}

fn axis_still_fits(offered: f32, size: f32, available: f32) -> bool {
    if offered.to_bits() == available.to_bits() {
        return true;
    }
    match offered.is_finite() {
        true => available.is_finite() && size <= available && available <= offered,
        false => available.to_bits() == size.to_bits(),
    }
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
    }

    pub fn note_described(&self, nodes: usize, walked: usize) {
        self.described_nodes.set(self.described_nodes.get() + nodes);
        self.walked_nodes.set(self.walked_nodes.get() + walked);
    }

    fn gathered(&self) -> FrameWork {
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

static NEXT_ZONE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Document {
    pub fn new() -> Self {
        crate::tree::install_hooks();
        let rects = Rc::new(Rects::default());
        let zone = NEXT_ZONE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self {
            arena: Arena::default(),
            root: None,
            appearance: None,
            focused: None,
            focus_before: None,
            composed: String::new(),
            keyboard_held: false,
            touched: ::beui_reactive::OwnedSignal::new(false),
            finger_pressed: false,
            keyboard_asks: 0,
            activated: None,
            activation_key: None,
            drags: None,
            rects,
            tools: None,
            keyboard_host: None,
            inspector_requested: false,
            screen_pointer: None,
            last_pointer: None,
            work_areas: HashMap::default(),
            acted: Acted::Nothing,
            placement: None,
            portal_holders: be_lib_stable_hash::HashMap::default(),
            layer_state: Default::default(),
            focus_scopes: Default::default(),
            focus_dirty: false,
            focus_wanted: None,
            focus_into: None,
            layer_listener: beui_tree::callback::Callback::empty(),
            wants_back: false,
            timers: Rc::default(),
            timer_frame: Cell::new(0),
            timers_open: Cell::new(false),
            scale: ::beui_reactive::OwnedSignal::new(1.0),
            attached: ::beui_reactive::OwnedTrigger::new(),
            focus_visible: ::beui_reactive::OwnedSignal::new(false),
            focus_watched: ::beui_reactive::OwnedSignal::new(None),
            locked_watched: ::beui_reactive::OwnedSignal::new(false),
            layers_watched: ::beui_reactive::OwnedSignal::new(0),
            fullscreen: ::beui_reactive::OwnedSignal::new(false),
            share_sheet: ::beui_reactive::OwnedSignal::new(false),
            viewport_size: ::beui_reactive::OwnedSignal::new(Vec2::ZERO),
            reattached: Cell::new(false),
            pointer_lockers: RefCell::default(),
            pointer_locked: Cell::new(false),
            finger_taps: RefCell::new(Vec::new()),
            keys: Default::default(),
            pastes: Default::default(),
            actions_hooks: RefCell::new(Vec::new()),
            published_actions: Rc::default(),
            hosts_watched: ::beui_reactive::OwnedSignal::new(Vec::new()),
            hosts_generation: Cell::new(None),
            tapping: None,
            keyboard: ::beui_reactive::OwnedSignal::new(true),
            input_frames: 0,
            modifiers: ::beui_reactive::OwnedSignal::new(Modifiers::NONE),
            intercepted_keys: ::beui_reactive::OwnedSignal::new(Vec::new()),
            press_claimants: HashSet::default(),
            raised: HashSet::default(),
            drawing_surfaces: HashSet::default(),
            every_sample_surfaces: HashSet::default(),
            outside_watchers: HashSet::default(),
            clear_of: HashMap::default(),
            above_embeds: HashMap::default(),
            forward: Default::default(),
            pointers: Default::default(),
            paste_requested: false,
            unsent_file_picks: Vec::new(),
            waiting_file_picks: Vec::new(),
            unsent_file_saves: Vec::new(),
            waiting_file_saves: Vec::new(),
            test_ids: HashMap::default(),
            node_test_ids: HashMap::default(),
            layout_revision: 0,
            paint_revision: 0,
            painted_scrims: None,
            reports: Vec::new(),
            invalidated: Vec::new(),
            interaction_done: None,
            laid_out: None,
            laid_out_again: false,
            measurements: NodeMap::default(),
            offer_dependent: false,
            baselines: NodeMap::default(),
            min_widths: NodeMap::default(),
            least_lengths: NodeMap::default(),
            layout_parent: None,
            placed_children: NodeMap::default(),
            placing: Vec::new(),
            interact_bounds: NodeMap::default(),
            interact_bounds_version: None,
            placed_pass: NodeMap::default(),
            reached_pass: NodeMap::default(),
            layout_pass: 0,
            layout_frame: 0,
            focus_line: FocusLine::default(),
            overlay_line: OverlayLine::default(),
            anchor_shift: 0.0,
            pinned_to_end: None,
            reveals: NodeMap::default(),
            viewport: None,
            hidden: false,
            embeds: Vec::new(),
            fonts_generation: 0,
            painting: Vec::new(),
            paint_cache: RefCell::new(PaintCache::default()),
            replicating: std::cell::Cell::new(None),
            canvas_moves: Vec::new(),
            canvas_moves_from: 0,
            copied: None,
            shared: None,
            next_paint: None,
            now: crate::timer::frame_clock(),
            reactive_scope: ::beui_reactive::Scope::new(),
            zone,
            extensions: HashMap::default(),
            node_refs: HashMap::default(),
            measured: NodeMap::default(),
            measured_text: NodeMap::default(),
            measure_pending: false,
            component_states: HashMap::default(),
            component_names: HashMap::default(),
            accessibility_id: accessibility::next_document_id(),
            accessibility: NodeMap::default(),
            accessibility_ranks: NodeMap::default(),
            descriptions: NodeMap::default(),
            described_for: NodeMap::default(),
            accessibility_tree: RefCell::default(),
            performance: PerformanceTracker::default(),
            work: WorkCounters::default(),
            changes: FlashLog::default(),
            damage: Damage::default(),
            damage_flashes: FlashLog::default(),
            painters: NodeMap::default(),
            motion: ::beui_reactive::OwnedSignal::new(beui_types::Motion::default()),
            theme: ::beui_reactive::OwnedSignal::new(beui_types::ThemeKind::default()),
            colors: std::rc::Rc::default(),
            canvas_touch: ::beui_reactive::OwnedSignal::new(Default::default()),
            preference_layers: ::beui_reactive::OwnedSignal::new(Default::default()),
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
        }
    }

    pub fn root(&self) -> Option<NodeId> {
        self.root
    }

    pub fn appearance(&self) -> Option<&Appearance> {
        self.appearance.as_ref()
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

    pub fn dispose(&mut self) {
        if let Some(ctx) = self.context() {
            ctx.forget_document_actions(self.accessibility_id);
        }
        self.published_actions.context.replace(None);
        let scope = std::mem::replace(&mut self.reactive_scope, ::beui_reactive::Scope::detached());
        crate::current::with_reactive_scope(self, || scope.dispose());
        ::beui_reactive::forget_zone(self.zone);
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
        if !(self.timers_open.get() && Rc::ptr_eq(armed, &self.timers)) {
            self.request_repaint_after(delay);
        }
    }

    pub fn request_repaint_after(&self, delay: std::time::Duration) {
        if let Some((ctx, _, _)) = &self.viewport {
            ctx.request_repaint_after(delay);
        }
    }

    pub fn timers(&self) -> Rc<RefCell<crate::timer::Timers>> {
        Rc::clone(&self.timers)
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

    pub fn watch_fullscreen(&self) -> ::beui_reactive::ReadSignal<bool> {
        self.fullscreen.read_only()
    }

    /// Whether the platform has a share sheet for `share`.
    pub fn watch_share_sheet(&self) -> ::beui_reactive::ReadSignal<bool> {
        self.share_sheet.read_only()
    }

    /// Whether a lock layer is open, as `locked`, published as soon as one opens or closes: a
    /// window of its own, which the lock layer does not paint over, closes while it is.
    pub fn watch_locked(&self) -> ::beui_reactive::ReadSignal<bool> {
        self.locked_watched.read_only()
    }

    /// Changes each time a layer opens, closes, is raised or changes how it stacks or blocks:
    /// what a listener deciding over the layers follows, so it never polls.
    pub fn watch_layers(&self) -> ::beui_reactive::ReadSignal<u64> {
        self.layers_watched.read_only()
    }

    pub(crate) fn publish_layers(&self) {
        self.layers_watched.update(|revision| *revision += 1);
    }

    pub(crate) fn publish_locked(&self, locked: bool) {
        if self.locked_watched.get_untracked() != locked {
            self.locked_watched.set(locked);
        }
    }

    pub fn watch_focused(&self) -> ::beui_reactive::ReadSignal<Option<NodeId>> {
        self.focus_watched.read_only()
    }

    pub(crate) fn set_focused(&mut self, focused: Option<NodeId>) {
        let entered = focused.filter(|node| self.focused != Some(*node));
        self.focused = focused;
        self.focus_watched.set(focused);
        if let Some(node) = entered
            && self.focus_takes_text()
        {
            self.reveal_in_canvases(node);
        }
    }

    pub fn watch_focus_visible(&self) -> ::beui_reactive::ReadSignal<bool> {
        self.focus_visible.read_only()
    }

    pub fn set_focus_visible(&self, visible: bool) {
        self.focus_visible.set(visible);
    }

    pub fn has_keyboard(&self) -> bool {
        self.keyboard.get_untracked()
    }

    pub fn watch_keyboard(&self) -> ::beui_reactive::ReadSignal<bool> {
        self.keyboard.read_only()
    }

    pub fn touched(&self) -> bool {
        self.touched.get_untracked()
    }

    pub fn touched_by_finger(&self) -> bool {
        self.finger_pressed && self.touched()
    }

    pub(crate) fn set_touched(&self, touched: bool) {
        if self.touched() != touched {
            self.touched.set(touched);
        }
    }

    pub(crate) fn set_keyboard(&self, keyboard: bool) {
        if self.has_keyboard() != keyboard {
            self.keyboard.set(keyboard);
        }
    }

    pub fn register_finger_tap(&self, tap: Weak<FingerTap>) {
        self.finger_taps.borrow_mut().push(tap);
    }

    pub fn finger_tap(&self, fingers: usize) -> bool {
        let mut taps = self.finger_taps.borrow_mut();
        taps.retain(|tap| tap.strong_count() > 0);
        let live: Vec<Rc<FingerTap>> = taps.iter().filter_map(Weak::upgrade).collect();
        drop(taps);
        live.into_iter().any(|tap| tap(fingers))
    }

    pub fn focus_ancestry(&self) -> Vec<NodeId> {
        let mut path = Vec::new();
        let mut next = self.focused_node();
        while let Some(id) = next {
            path.push(id);
            next = self.arena.parent(id);
        }
        path
    }

    pub fn register_actions(&self, hook: Weak<ActionsHook>) {
        self.actions_hooks.borrow_mut().push(hook);
    }

    pub fn published_actions(&self) -> Rc<PublishedActions> {
        Rc::clone(&self.published_actions)
    }

    /// Keeps `watch_window_hosts` up to date: windows are layers, so which window hosts which
    /// can change only when the layers do.
    fn follow_window_hosts(&mut self) {
        let generation = self.layer_state.generation();
        if self.hosts_generation.replace(Some(generation)) == Some(generation) {
            return;
        }
        let hosts = self.window_hosts();
        if self
            .hosts_watched
            .read_only()
            .with_untracked(|held| *held != hosts)
        {
            self.hosts_watched.set(hosts);
        }
    }

    /// Which window hosts which (`window_hosts`), as a signal that moves when that changes.
    pub fn watch_window_hosts(&self) -> ::beui_reactive::ReadSignal<Vec<(WindowId, WindowId)>> {
        self.hosts_watched.read_only()
    }

    fn run_requested_actions(&self, ctx: &Context) {
        let mut hooks = self.actions_hooks.borrow_mut();
        hooks.retain(|hook| hook.strong_count() > 0);
        let live: Vec<Rc<ActionsHook>> = hooks.iter().filter_map(Weak::upgrade).collect();
        drop(hooks);
        let path = self.focus_ancestry();
        let hosts = self.window_hosts();
        for hook in live {
            hook(ctx, &path, &hosts);
        }
    }

    fn hand_over_actions(&mut self, ctx: &Context) {
        if self.published_actions.context.borrow().is_none() {
            self.published_actions.document.set(self.accessibility_id);
            self.published_actions.context.replace(Some(ctx.clone()));
        }
        self.follow_window_hosts();
        if !ctx.action_requests().is_empty() {
            crate::current::run_in(self, |document| document.run_requested_actions(ctx));
        }
        let published = &self.published_actions;
        if published.changed.take() {
            ctx.document_actions(self.accessibility_id, &published.groups.borrow());
        }
    }

    pub fn listen_keys(
        &self,
        at: beui_types::KeyAt,
        phase: beui_types::KeyPhase,
        reveal: bool,
        handler: Weak<beui_types::keys::KeyHandler>,
        window: Option<WindowId>,
    ) {
        self.keys.listen(at, phase, reveal, handler, window);
    }

    pub fn input_frames(&self) -> u64 {
        self.input_frames
    }

    /// Counts a frame that carried the person's input (`input_frames`). The document counts what
    /// it hears itself; a program that takes the platform's input before the document hears it
    /// (`Program::input`) notes the frames it took some in.
    pub fn note_input(&mut self) {
        self.input_frames += 1;
    }

    pub fn watch_modifiers(&self) -> ::beui_reactive::ReadSignal<Modifiers> {
        self.modifiers.read_only()
    }

    pub fn intercepted_keys_writer(&self) -> ::beui_reactive::Signal<Vec<KeyChord>> {
        self.intercepted_keys.handle()
    }

    pub fn intercepted_keys(&self) -> Vec<KeyChord> {
        self.intercepted_keys.get_untracked()
    }

    pub fn set_modifiers(&self, modifiers: Modifiers) {
        self.modifiers.set(modifiers);
    }

    fn run_timers(&self) {
        let scale = self.pixels_per_point();
        self.scale.set(scale);
        let fullscreen = self
            .viewport
            .as_ref()
            .is_some_and(|(ctx, _, _)| ctx.fullscreen());
        self.fullscreen.set(fullscreen);
        let share_sheet = self
            .viewport
            .as_ref()
            .is_some_and(|(ctx, _, _)| ctx.has_share_sheet());
        self.share_sheet.set(share_sheet);
        let size = self
            .viewport
            .as_ref()
            .map_or(Vec2::ZERO, |(_, rect, _)| rect.size());
        self.viewport_size.set(size);
        let reattached = self.reattached.replace(false);
        if reattached {
            self.attached.notify();
        }
        self.publish_pointer_lock(reattached);
        self.timer_frame.set(self.timer_frame.get() + 1);
        self.timers_open.set(true);
        self.fire_due_timers();
    }

    /// Fires the timers due by the frame's time that have not fired in this frame, and says
    /// whether any did.
    fn fire_due_timers(&self) -> bool {
        let now = self.now;
        let frame = self.timer_frame.get();
        let mut timers = self.timers.borrow_mut();
        timers.retain(|timer| {
            timer
                .upgrade()
                .is_some_and(|timer| timer.due().is_some() || timer.unlist())
        });
        let due: Vec<_> = timers
            .iter()
            .filter_map(Weak::upgrade)
            .filter(|timer| timer.due().is_some_and(|due| due <= now) && timer.fired_in() != frame)
            .collect();
        drop(timers);
        for timer in &due {
            timer.fire(now, frame);
        }
        !due.is_empty()
    }

    fn next_timer(&self) -> Option<Instant> {
        self.timers
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .filter_map(|timer| timer.due())
            .min()
    }

    pub fn register_node_ref(&mut self, node: NodeId, cell: Weak<Cell<Option<NodeId>>>) {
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

    pub fn node_parent(&self, id: NodeId) -> Option<NodeId> {
        self.arena.parent(id)
    }

    pub fn node_test_ids(&self, id: NodeId) -> &[String] {
        self.node_test_ids.get(&id).map_or(&[], Vec::as_slice)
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
        let named = self.test_ids.entry(test_id.clone()).or_default();
        if !named.contains(&id) {
            named.push(id);
        }
        let owned = self.node_test_ids.entry(id).or_default();
        if !owned.iter().any(|existing| existing == &test_id) {
            owned.push(test_id);
            self.arena.touch(id);
        }
    }

    pub fn clear_test_id(&mut self, id: NodeId, test_id: &str) {
        self.forget_test_id(id, test_id);
        self.drop_test_id(id, test_id);
        if self.arena.contains(id) {
            self.arena.touch(id);
        }
    }

    fn drop_test_id(&mut self, id: NodeId, test_id: &str) {
        if let Some(named) = self.test_ids.get_mut(test_id) {
            named.retain(|node| *node != id);
            if named.is_empty() {
                self.test_ids.remove(test_id);
            }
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

    fn named_live(&self, test_id: &str, live: &HashSet<NodeId>) -> Vec<NodeId> {
        self.test_ids
            .get(test_id)
            .into_iter()
            .flatten()
            .copied()
            .filter(|node| live.contains(node))
            .collect()
    }

    fn forget_test_id(&mut self, id: NodeId, test_id: &str) {
        if let Some(owned) = self.node_test_ids.get_mut(&id) {
            owned.retain(|existing| existing != test_id);
            if owned.is_empty() {
                self.node_test_ids.remove(&id);
            }
        }
    }

    pub fn find_test_ids(&self, test_id: &str) -> Vec<NodeId> {
        self.named_live(test_id, &self.live_nodes())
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

    pub fn performance(&self) -> PerformanceSnapshot {
        self.performance.snapshot()
    }

    /// The newest frame measured: what a caller wanting only it reads, rather than copying every
    /// frame kept with `performance`.
    pub fn latest_performance(&self) -> FramePerformance {
        self.performance.latest()
    }

    pub fn reset_performance(&mut self) {
        self.performance.clear();
    }

    pub fn track_changes(&mut self, enabled: bool) {
        self.changes.set_enabled(enabled);
    }

    pub fn motion(&self) -> beui_types::Motion {
        self.motion.get_untracked()
    }

    pub fn animations(&self) -> Rc<Cell<usize>> {
        Rc::clone(&self.animations)
    }

    pub fn watch_motion(&self) -> ::beui_reactive::ReadSignal<beui_types::Motion> {
        self.motion.read_only()
    }

    pub fn preferences(&self) -> beui_types::Preferences {
        beui_types::Preferences {
            theme: self.theme.get_untracked(),
            motion: self.motion.get_untracked(),
            canvas_touch: self.canvas_touch.get_untracked(),
        }
    }

    pub fn watch_canvas_touch(&self) -> ::beui_reactive::ReadSignal<beui_types::CanvasTouch> {
        self.canvas_touch.read_only()
    }

    pub fn color_scheme(&self) -> beui_types::ColorScheme {
        self.theme.get_untracked().into()
    }

    pub fn resolve_color(&self, color: beui_types::Color) -> beui_types::Color32 {
        color.resolve_in(&self.colors, self.color_scheme())
    }

    pub fn color_definitions(&self) -> std::rc::Rc<beui_types::ColorDefinitions> {
        self.colors.clone()
    }

    pub fn set_color_definitions(&mut self, colors: beui_types::ColorDefinitions) {
        if *self.colors == colors {
            return;
        }
        let repaints = self
            .colors
            .iter()
            .any(|(var, held)| colors.get(var) != Some(held));
        self.colors = std::rc::Rc::new(colors);
        if repaints {
            self.arena.invalidate();
        }
    }

    pub fn watch_theme(&self) -> ::beui_reactive::ReadSignal<beui_types::ThemeKind> {
        self.theme.read_only()
    }

    pub fn watch_preference_layers(
        &self,
    ) -> ::beui_reactive::ReadSignal<beui_types::PreferenceLayers> {
        self.preference_layers.read_only()
    }

    fn follow_preferences(&mut self, layers: beui_types::PreferenceLayers) {
        if self.preference_layers.get_untracked() == layers {
            return;
        }
        let preferences = layers.resolve();
        crate::current::run_in(self, |document| {
            document.preference_layers.set(layers);
            if document.motion() != preferences.motion {
                document.arena.invalidate();
                document.motion.set(preferences.motion);
            }
            if document.theme.get_untracked() != preferences.theme {
                if beui_types::color::ColorScheme::from(document.theme.get_untracked())
                    != beui_types::color::ColorScheme::from(preferences.theme)
                {
                    document.arena.invalidate();
                }
                document.theme.set(preferences.theme);
            }
            document.canvas_touch.set(preferences.canvas_touch);
        });
    }

    pub fn track_damage(&mut self, enabled: bool) {
        self.damage_flashes.set_enabled(enabled);
    }

    pub fn change_flashes(&self) -> impl Iterator<Item = (NodeId, Instant)> {
        self.changes.entries().map(|(id, at)| (*id, at))
    }

    pub fn damage_flashes(&self) -> impl Iterator<Item = (Rect, Instant)> {
        self.damage_flashes.entries().map(|(rect, at)| (*rect, at))
    }

    pub fn flashing(&self) -> bool {
        !self.changes.is_empty() || !self.damage_flashes.is_empty()
    }

    pub fn set_accessibility(&mut self, id: NodeId, node: Node, rank: u64) {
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
            self.arena.touch(id);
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
            self.arena.touch(previous);
        }
        if self.descriptions.get(&id) == description.as_ref() {
            return;
        }
        match description {
            Some(description) => self.descriptions.insert(id, description),
            None => self.descriptions.remove(&id),
        };
        self.arena.touch(id);
    }

    /// The description `set_description` gave `id`.
    pub(crate) fn description(&self, id: NodeId) -> Option<&str> {
        self.descriptions.get(&id).map(String::as_str)
    }

    pub fn copy(&mut self, clip: crate::clipboard::Clip) {
        self.copied = Some(clip);
    }

    /// Hands `clip` to the platform's share sheet at the end of the frame.
    pub fn share(&mut self, clip: crate::clipboard::Clip) {
        self.shared = Some(clip);
    }

    pub fn request_paste(&mut self) {
        self.paste_requested = true;
    }

    pub(crate) fn paste_requested(&self) -> bool {
        self.paste_requested
    }

    pub fn pick_file(&mut self, filter: FileFilter, picked: impl FnOnce(FilePick) + 'static) {
        self.unsent_file_picks.push((filter, Box::new(picked)));
    }

    pub fn save_file(&mut self, file: SavedFile, saved: impl FnOnce(FileSave) + 'static) {
        self.unsent_file_saves.push((file, Box::new(saved)));
    }

    fn send_file_dialogs(&mut self, ctx: &Context) {
        for (filter, picked) in std::mem::take(&mut self.unsent_file_picks) {
            let id = ctx.pick_file(filter);
            self.waiting_file_picks.push((id, picked));
        }
        for (file, saved) in std::mem::take(&mut self.unsent_file_saves) {
            let id = ctx.save_file(file);
            self.waiting_file_saves.push((id, saved));
        }
    }

    fn deliver_file_dialogs(&mut self, ctx: &Context) {
        if self.waiting_file_picks.is_empty() && self.waiting_file_saves.is_empty() {
            return;
        }
        let mut delivered: Vec<Box<dyn FnOnce()>> = Vec::new();
        for (id, picked) in std::mem::take(&mut self.waiting_file_picks) {
            match ctx.take_file_pick(id) {
                Some(pick) => delivered.push(Box::new(move || picked(pick))),
                None => self.waiting_file_picks.push((id, picked)),
            }
        }
        for (id, saved) in std::mem::take(&mut self.waiting_file_saves) {
            match ctx.take_file_save(id) {
                Some(save) => delivered.push(Box::new(move || saved(save))),
                None => self.waiting_file_saves.push((id, saved)),
            }
        }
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
            let installed = matches!(guard, crate::current::DocumentGuard::Installed(..));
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

    pub fn remove_node(&mut self, id: NodeId) {
        self.remove_nodes(&[id]);
    }

    fn remove_nodes(&mut self, ids: &[NodeId]) {
        let leaving: HashSet<NodeId> = ids.iter().copied().collect();
        let mut parents: HashMap<NodeId, Vec<NodeId>> = HashMap::default();
        for &id in ids {
            if let Some(parent) = self
                .arena
                .parent(id)
                .filter(|parent| !leaving.contains(parent))
            {
                parents.entry(parent).or_default().push(id);
            }
        }
        for &id in ids {
            self.remove_subtree(id);
        }
        for (parent, children) in parents {
            self.unlink_children(parent, &children);
        }
    }

    fn unlink_children(&mut self, parent: NodeId, children: &[NodeId]) {
        if !self.arena.contains(parent) {
            return;
        }
        let held: HashSet<NodeId> = self.arena.get(parent).children().into_iter().collect();
        let children: Vec<NodeId> = children
            .iter()
            .copied()
            .filter(|child| held.contains(child))
            .collect();
        if children.is_empty() {
            return;
        }
        let element = self.arena.get_mut(parent);
        for child in children {
            element.remove_child(child);
        }
    }

    fn remove_subtree(&mut self, id: NodeId) {
        if !self.arena.contains(id) {
            return;
        }
        let mut dropped = Vec::new();
        let rects = Rc::clone(&self.rects);
        self.drop_placement(id, &rects, &mut dropped);
        let returning = self.returns_on_removal(id);
        let unfocused = self.focused.filter(|focused| self.is_within(*focused, id));
        if let Some(focused) = unfocused {
            self.keep_removed_focus(focused);
            self.set_focused(None);
        }
        let mut removed = Vec::new();
        self.detach_subtree(id, &mut removed);
        for node in dropped {
            self.release_placement(node);
        }
        if let Some(survivor) = unfocused.filter(|node| self.arena.contains(*node)) {
            self.set_focusable_focused(survivor, false);
        }
        if let Some(returning) = returning {
            self.return_removed_focus(returning);
        }
        drop(removed);
    }

    fn detach_subtree(&mut self, id: NodeId, removed: &mut Vec<Box<dyn Element>>) {
        if !self.arena.contains(id) {
            return;
        }
        let element = self.arena.get(id);
        let borrowed = element.borrowed();
        let children = element.children();
        let held: Vec<NodeId> = borrowed
            .iter()
            .copied()
            .filter(|child| self.portal_holders.get(child).map(|portal| portal.id()) == Some(id))
            .collect();
        self.release_portal(id, &borrowed);
        for child in held {
            self.release_forgotten(child);
        }
        for child in children {
            if borrowed.contains(&child) || self.arena.owned(child) {
                continue;
            }
            self.detach_subtree(child, removed);
        }
        let mut element = self.arena.take(id);
        element.detached();
        self.arena.put_back(id, element);
        removed.extend(self.arena.remove(id));
        self.forget_layer(id);
        self.forget_focus_scope(id);
        self.paint_cache.borrow_mut().forget(id);
        self.measured.remove(&id);
        self.measured_text.remove(&id);
        self.measurements.remove(&id);
        self.baselines.remove(&id);
        self.min_widths.remove(&id);
        self.least_lengths.remove(&id);
        self.component_states.remove(&id);
        self.component_names.remove(&id);
        self.placed_children.remove(&id);
        self.placed_pass.remove(&id);
        self.press_claimants.remove(&id);
        self.raised.remove(&id);
        self.drawing_surfaces.remove(&id);
        self.every_sample_surfaces.remove(&id);
        self.outside_watchers.remove(&id);
        self.reached_pass.remove(&id);
        self.reveals.remove(&id);
        self.accessibility.remove(&id);
        self.accessibility_ranks.remove(&id);
        self.descriptions.remove(&id);
        self.described_for.remove(&id);
        self.accessibility_tree.get_mut().forget(id, &self.arena);
        for test_id in self.node_test_ids.remove(&id).unwrap_or_default() {
            self.drop_test_id(id, &test_id);
        }
        for cell in self.node_refs.remove(&id).unwrap_or_default() {
            if let Some(cell) = cell.upgrade()
                && cell.get() == Some(id)
            {
                cell.set(None);
            }
        }
        if self.root == Some(id) {
            self.root = None;
        }
        if self.focused == Some(id) {
            self.set_focused(None);
        }
        if self.focus_before == Some(id) {
            self.focus_before = None;
        }
        if self.focus_wanted == Some(id) {
            self.focus_wanted = None;
        }
        if self.activated == Some(id) {
            self.activated = None;
        }
    }

    pub fn show(&mut self, ctx: &Context, rect: Rect) {
        self.show_with_tools(ctx, rect);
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
        self.track_changes(false);
        self.track_damage(false);
        let content = trim_bottom(rect, ctx.measure_mouse_simulation(rect)).0;
        crate::software_keyboard::show_with_keyboard(self, ctx, content, |document, content| {
            document.show_screen(ctx, content)
        });
        ctx.show_mouse_simulation(rect);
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
            self.screen_pointer = Some(pos);
        }
        let placement = ctx.screen_simulation().and_then(|simulation| {
            simulation.place(rect, self.screen_pointer, ctx.pixels_per_point())
        });
        let previous = self.placement.replace((rect, placement));
        if previous != Some((rect, placement)) {
            ctx.report_damage(rect);
        }
        if previous.and_then(|(_, previous)| previous) != placement {
            ctx.request_repaint();
        }
        ctx.set_screen_scale(placement.map_or(1.0, |placement| placement.scale));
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

    pub fn screen_scale(&self) -> f32 {
        self.shown_screen().map_or(1.0, |placement| placement.scale)
    }

    pub fn shown_screen(&self) -> Option<Placement> {
        self.placement.and_then(|(_, placement)| placement)
    }

    pub fn now(&self) -> Instant {
        self.context()
            .map_or(self.now, |context| context.now().max(self.now))
    }

    pub fn show_content(&mut self, ctx: &Context, rect: Rect) {
        self.now = ctx.now();
        self.follow_preferences(ctx.preference_layers());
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
        self.follow_windows(ctx);
        self.follow_layer_spaces(ctx);
        self.begin_escapes();
        FrameMeasurement::measure(&mut measurement.timings.accessibility, || {
            let actions = ctx.take_accessibility_actions(self.accessibility_id);
            if !actions.is_empty() {
                crate::current::run_in(self, |document| {
                    for request in actions {
                        document.handle_accessibility_action(request);
                    }
                });
            }
        });

        crate::current::run_in(self, |document| document.run_timers());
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
        if let Some(interacted) = self.interaction_done.clone() {
            crate::current::enter(self, || interacted());
        }
        self.dismiss_layers(ctx);
        if self.wants_back {
            ctx.handle_back();
        }
        let layers = self.layers();
        let focused_modal = self
            .focused
            .and_then(|focused| self.layer_of(&layers, focused))
            .is_some_and(|layer| layer > 0 && layers[layer].kind != crate::layer::LayerKind::Pass);
        if layers.takes_keyboard() || focused_modal {
            ctx.want_keyboard();
        }
        self.intercepted_keys
            .read_only()
            .with_untracked(|chords| ctx.intercept_keys(chords));

        if let Some(clip) = self.copied.take() {
            ctx.copy(clip);
        }
        if let Some(clip) = self.shared.take() {
            ctx.share(clip);
        }
        if std::mem::take(&mut self.paste_requested) {
            ctx.request_paste();
        }
        ctx.accept_pastes(&self.paste_formats());
        ctx.take_clipboard_keys(self.clipboard_keys());
        let window_resized = std::mem::take(&mut self.windows.focus_resized);
        if (resized || window_resized) && self.focus_takes_text() {
            self.reveal_focus();
        }
        measurement.layout_passes =
            FrameMeasurement::measure(&mut measurement.timings.layout, || {
                let mut passes = self.update_layout(ctx, rect);
                // A timer started during the frame and due already (a zero-delay one, started
                // by what the frame's input, effects or layout changed) is work due now: the
                // frame fires it once laid out and lays out what it changed, rather than
                // leaving it to a frame that asks for no time and so, with the clock stopped,
                // to whatever else draws one.
                for _ in 0..LATE_TIMER_ROUNDS {
                    if !crate::current::run_in(self, |document| document.fire_due_timers()) {
                        break;
                    }
                    passes += self.update_layout(ctx, rect);
                }
                passes
            });
        for embed in embeds {
            embed.release();
        }
        self.sync_escapes();
        crate::current::run_in(self, Document::refresh_inert_embeds);
        self.ask_for_windows(ctx);
        let layers = self.layers();
        let keyboard_window = match self.focused {
            Some(focused) => self.window_of(focused),
            None if layers.takes_keyboard() => layers[layers.keyboard()].window,
            None => WindowId::MAIN,
        };
        ctx.set_keyboard_window(keyboard_window);
        if self.has_keyboard()
            && let Some(area) = self.focused_ime_area()
        {
            ctx.set_ime_area(Some(area));
        }
        for window in self.every_sample_windows() {
            ctx.want_every_sample(window);
        }
        let now = self.now;
        self.changes.prune(now);
        self.damage_flashes.prune(now);
        if self.arena.take_everything() {
            self.damage.everything();
            self.paint_cache.get_mut().clear();
        }
        let released = self.arena.take_released();
        for id in self.arena.take_changed() {
            self.accessibility_tree.get_mut().mark(id, &self.arena);
            self.changes.record(id, now);
        }
        let mut repaints = self.arena.take_repaints();
        let cache = self.paint_cache.get_mut();
        repaints.extend(cache.take_due(now));
        cache.mark(&repaints, &self.arena);
        self.arena.recycle(released);
        let mut window_damage = None;
        let mut window_moves = Vec::new();
        let scrims = !ctx.hosts_scrims();
        let rescrimmed = self.painted_scrims.replace(scrims) != Some(scrims);
        if !repaints.is_empty() || self.paint_revision != self.arena.revision || rescrimmed {
            measurement.painted = true;
            let verifying = verifying_paint();
            let previous = verifying.then(|| {
                (
                    self.painting.clone(),
                    self.windows.paintings.clone(),
                    self.escapes.paintings.clone(),
                )
            });
            FrameMeasurement::measure(&mut measurement.timings.paint, || self.paint(ctx));
            self.paint_revision = self.arena.revision;
            let cache = self.paint_cache.get_mut();
            let moves = cache.take_moves();
            let stale = cache.take_stale();
            let mut taken = self.damage.take();
            let everything = taken.is_everything();
            let region = taken.of(WindowId::MAIN, rect);
            let (region, moved) = match everything {
                true => (region, None),
                false => self.settle_moves(WindowId::MAIN, &moves, &stale, region, rect),
            };
            if !everything {
                let escaped = stale
                    .iter()
                    .map(|stale| (stale.window, stale.rect))
                    .chain(moves.iter().map(|moved| (moved.window, moved.viewport)))
                    .filter(|(window, _)| self.escapes.paints_into(*window));
                for (window, rect) in escaped {
                    taken.add(window, rect);
                }
                for window in self.open_windows() {
                    let Some(viewport) = self.window_rect(window) else {
                        continue;
                    };
                    let held = taken.of(window, viewport);
                    let (settled, moved) =
                        self.settle_moves(window, &moves, &stale, held, viewport);
                    taken.set(window, settled);
                    if let Some(moved) = moved {
                        window_moves.push((window, moved));
                    }
                }
            }
            if let Some((painting, windows, escaped)) = previous {
                let mut checks = vec![verify::Check {
                    window: WindowId::MAIN,
                    viewport: rect,
                    previous: painting,
                    region,
                    moved,
                }];
                let open = self.open_windows();
                for (window, painting) in windows {
                    if !open.contains(&window) {
                        continue;
                    }
                    let Some(viewport) = self.window_rect(window) else {
                        continue;
                    };
                    checks.push(verify::Check {
                        window,
                        viewport,
                        previous: painting,
                        region: taken.of(window, viewport),
                        moved: window_moves
                            .iter()
                            .find(|(held, _)| *held == window)
                            .map(|(_, moved)| *moved),
                    });
                }
                for (window, painting) in escaped {
                    if self.escapes.paints_into(window) {
                        checks.push(verify::Check {
                            window,
                            viewport: Rect::EVERYTHING,
                            previous: painting,
                            region: taken.of(window, Rect::EVERYTHING),
                            moved: None,
                        });
                    }
                }
                self.verify_paint(ctx, &checks, everything);
            }
            window_damage = Some(taken);
            for damaged in region.rects() {
                self.damage_flashes.record(*damaged, now);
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
        if let Some(deadline) = self.next_paint {
            ctx.request_repaint_after(deadline.saturating_duration_since(self.now));
        }
        self.timers_open.set(false);
        if let Some(deadline) = self.next_timer() {
            ctx.request_repaint_after(deadline.saturating_duration_since(self.now));
        }
        if self.animations.get() > 0 {
            ctx.note_animating();
        }
        ctx.show_painting(&self.painting, rect);
        self.show_windows(ctx, window_damage.as_ref(), &window_moves);
        self.publish_escapes(ctx, &|paint| {
            window_damage.as_ref().is_some_and(|taken| {
                taken.is_everything() || !taken.of(paint, Rect::EVERYTHING).is_empty()
            })
        });
        if !ctx.wants_overflows() {
            self.out_of_bounds = None;
        } else {
            if measurement.painted || measurement.layout_passes > 0 || self.out_of_bounds.is_none()
            {
                self.out_of_bounds = Some(self.window_overflows());
            }
            ctx.report_overflows(self.out_of_bounds.as_deref().unwrap_or_default());
        }
        self.send_file_dialogs(ctx);
        let regrouped = self.escapes.take_regrouped();
        FrameMeasurement::measure(&mut measurement.timings.accessibility, || {
            if !ctx.accessibility_active() {
                let mut tree = self.accessibility_tree.borrow_mut();
                match tree.take_inspected() {
                    true => tree.discard_changes(),
                    false => tree.reset(),
                }
                return;
            }
            let full = !ctx.accessibility_known(self.accessibility_id) || regrouped;
            if let Some(fragment) = self.accessibility_update(full) {
                ctx.publish_accessibility(self.accessibility_id, fragment);
            }
        });
        measurement.work = self.work.gathered();
        let shapes = self.painting.iter().map(|(display, _)| display.count).sum();
        let frame = measurement.finish(self.arena.len(), shapes);
        self.performance.record(frame);
    }

    fn paint(&mut self, ctx: &Context) {
        let mut roots = Vec::new();
        if let Some(root) = self.root.filter(|_| ctx.shows_window(ctx.drawing_window())) {
            self.paint_cache.get_mut().paint_into(WindowId::MAIN);
            paint::paint(
                self,
                &ctx.window_painter(ctx.drawing_window()),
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
                true => ctx.shows_main(),
                false => open.contains(&layer.window),
            };
            if !shown {
                continue;
            }
            let scrim = (!ctx.hosts_scrims()).then(|| self.overlay_scrim(overlay));
            let content = self.overlay_content(overlay);
            let beak = self.overlay_beak(overlay);
            let painter = ctx.window_painter(layer.window);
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
                    let painter = match (&zoomed, Some(root) == scrim) {
                        (Some(zoomed), false) => zoomed,
                        _ => &painter,
                    };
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

    fn settle_moves(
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

    fn verify_paint(&mut self, ctx: &Context, checks: &[verify::Check], everything: bool) {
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
            self.verify_window(ctx, check, &fresh, &retained, everything);
        }
    }

    fn verify_window(
        &self,
        ctx: &Context,
        check: &verify::Check,
        fresh: &[(Rc<Display>, Vec2)],
        retained: &[(Rc<Display>, Vec2)],
        everything: bool,
    ) {
        let verify::Check {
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
        let old = verify::Seen::of(previous, moved.map(|moved| moved.from));
        let new = verify::Seen::of(retained, moved.map(|moved| moved.to()));
        let changes = verify::changes(&old, &new, moved);
        if self.escapes.paints_into(window) {
            assert!(
                everything || changes.needed.is_empty() || !region.is_empty(),
                "the painting of the escaped layer {window:?} changed with nothing damaged, so its host keeps showing the old one: {:?}",
                changes.needed,
            );
            return;
        }
        if !everything && moved.is_none() && detecting_over_repaint() {
            let area = |region: &Region| {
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
                OVER_REPAINTS.with_borrow_mut(|reports| reports.push(report));
            }
        }
        let scale = ctx.window_pixels_per_point(window);
        for (rect, why) in changes.needed {
            let rect = rect.intersect(viewport);
            assert!(
                verify::covered(rect, region, scale),
                "the painting of {window:?} changed outside the damaged region: {rect:?} ({why:?}, {}) is not within {:?}{}",
                self.node_chain(why.node()),
                region.rects(),
                match moved {
                    Some(moved) => format!(" (with {moved:?} copied)"),
                    None => String::new(),
                },
            );
        }
    }

    /// `id` and the nodes it is in, nearest first, by kind and detail (`text "Save" in button in
    /// list …`), for a check's panic to say which node it means.
    fn node_chain(&self, id: NodeId) -> String {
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

    pub fn name_component(&mut self, id: NodeId, name: beui_tree::component::ComponentRecord) {
        let names = match self.component_names.remove(&id) {
            None => ComponentNames::One(name),
            Some(ComponentNames::One(first)) => ComponentNames::Many(vec![first, name]),
            Some(ComponentNames::Many(mut names)) => {
                names.push(name);
                ComponentNames::Many(names)
            }
        };
        self.component_names.insert(id, names);
    }

    pub fn component_names(&self, id: NodeId) -> Vec<&'static str> {
        self.components(id)
            .iter()
            .map(|component| component.info.name)
            .collect()
    }

    pub fn components(&self, id: NodeId) -> &[beui_tree::component::ComponentRecord] {
        match self.component_names.get(&id) {
            None => &[],
            Some(ComponentNames::One(name)) => std::slice::from_ref(name),
            Some(ComponentNames::Many(names)) => names,
        }
    }

    pub fn set_component_state_dyn(&mut self, id: NodeId, state: Box<dyn Any>) {
        self.component_states.entry(id).or_default().push(state);
    }

    pub fn api<A: Clone + 'static>(&self, id: NodeId) -> A {
        self.component_state::<A>(id).clone()
    }

    pub fn component_state<T: 'static>(&self, id: NodeId) -> &T {
        self.component_states
            .get(&id)
            .into_iter()
            .flatten()
            .rev()
            .find_map(|state| state.downcast_ref::<T>())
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

    pub fn is_raised(&self, node: NodeId) -> bool {
        !self.raised.is_empty() && self.raised.contains(&node)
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
    pub fn build_within<R>(&mut self, node: NodeId, build: impl FnOnce() -> R) -> R {
        let outer = self.arena.fence(Some(node));
        let built = crate::current::lend(self, build);
        self.arena.fence(outer);
        built
    }

    /// For a node whose own size changed while it was laid out (a `VirtualList` whose
    /// rows measured differently): it is measured again in the next layout of this
    /// frame.
    pub fn invalidate_after_layout(&mut self, id: NodeId) {
        self.invalidated.push(id);
    }

    pub(crate) fn invalidated_after_layout(&self) -> usize {
        self.invalidated.len()
    }

    pub fn measured(&mut self, id: NodeId, available: Vec2) -> Option<Vec2> {
        if self.arena.stale(id) {
            self.measurements.remove(&id);
            self.baselines.remove(&id);
            self.min_widths.remove(&id);
            self.least_lengths.remove(&id);
            return None;
        }
        let held = self.measurements.get(&id)?;
        let found = held
            .iter()
            .find(|held| same_size(held.offered, available))
            .or_else(|| {
                held.iter().find(|held| {
                    !held.offer_dependent && still_fits(held.offered, held.size, available)
                })
            })
            .copied()?;
        self.offer_dependent |= found.offer_dependent;
        Some(found.size)
    }

    pub fn note_offer_dependent(&mut self) {
        self.offer_dependent = true;
    }

    pub(crate) fn enter_offer(&mut self) -> bool {
        std::mem::take(&mut self.offer_dependent)
    }

    pub(crate) fn leave_offer(&mut self, outer: bool) -> bool {
        let dependent = self.offer_dependent;
        self.offer_dependent |= outer;
        dependent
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
        let held = self.measurements.get_or_default(id);
        held.retain(|held| !same_size(held.offered, available));
        if held.len() >= REMEMBERED_MEASUREMENTS {
            held.remove(0);
        }
        held.push(Measurement {
            offered: available,
            size,
            offer_dependent,
        });
    }

    pub fn measured_baseline(&self, id: NodeId, available: Vec2) -> Option<Option<f32>> {
        if self.arena.stale(id) {
            return None;
        }
        self.baselines
            .get(&id)?
            .iter()
            .find(|(offered, _)| same_size(*offered, available))
            .map(|(_, baseline)| *baseline)
    }

    pub fn remember_baseline(
        &mut self,
        id: NodeId,
        available: Vec2,
        baseline: Option<f32>,
        watermark: u64,
    ) {
        if self.arena.layout_revision != watermark || self.arena.stale(id) {
            return;
        }
        let held = self.baselines.get_or_default(id);
        held.retain(|(offered, _)| !same_size(*offered, available));
        if held.len() >= REMEMBERED_MEASUREMENTS {
            held.remove(0);
        }
        held.push((available, baseline));
    }

    pub fn measured_min_width(&self, id: NodeId) -> Option<f32> {
        if self.arena.stale(id) {
            return None;
        }
        self.min_widths.get(&id).copied()
    }

    pub fn remember_min_width(&mut self, id: NodeId, width: f32, watermark: u64) {
        if self.arena.layout_revision != watermark || self.arena.stale(id) {
            return;
        }
        self.min_widths.insert(id, width);
    }

    pub fn measured_least_length(
        &self,
        id: NodeId,
        direction: Direction,
        cross: f32,
    ) -> Option<f32> {
        if self.arena.stale(id) {
            return None;
        }
        self.least_lengths
            .get(&id)?
            .iter()
            .find(|(held, offered, _)| *held == direction && offered.to_bits() == cross.to_bits())
            .map(|(_, _, least)| *least)
    }

    pub fn remember_least_length(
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
        let held = self.least_lengths.get_or_default(id);
        held.retain(|(held, offered, _)| {
            *held != direction || offered.to_bits() != cross.to_bits()
        });
        if held.len() >= REMEMBERED_MEASUREMENTS {
            held.remove(0);
        }
        held.push((direction, cross, least));
    }

    pub fn note_least_length(&self, reused: bool) {
        let counter = match reused {
            true => &self.work.reused_least_lengths,
            false => &self.work.least_lengths,
        };
        counter.set(counter.get() + 1);
    }

    pub fn note_measured(&self, reused: bool) {
        let counter = match reused {
            true => &self.work.reused_measurements,
            false => &self.work.measured,
        };
        counter.set(counter.get() + 1);
    }

    pub fn note_placed_work(&self, reused: bool) {
        let counter = match reused {
            true => &self.work.reused_placements,
            false => &self.work.placed,
        };
        counter.set(counter.get() + 1);
    }

    pub fn note_painted(&self, reused: bool) {
        let counter = match reused {
            true => &self.work.replayed_nodes,
            false => &self.work.painted_nodes,
        };
        counter.set(counter.get() + 1);
    }

    pub fn enter_measure(&mut self, id: NodeId) -> Option<NodeId> {
        self.layout_parent.replace(id)
    }

    pub fn leave_measure(&mut self, parent: Option<NodeId>) {
        self.layout_parent = parent;
    }

    pub fn enter_layout(&mut self, id: NodeId) -> LayoutFrame {
        let frame = LayoutFrame {
            parent: self.layout_parent,
            base: self.placing.len(),
        };
        self.layout_parent = Some(id);
        frame
    }

    pub fn leave_layout(&mut self, id: NodeId, frame: LayoutFrame, out: &Rects) {
        self.layout_parent = frame.parent;
        let mut dropped = Vec::new();
        for child in self.dropped_children(id, frame.base) {
            self.drop_placement(child, out, &mut dropped);
        }
        for node in dropped {
            self.release_placement(node);
        }
        self.placing.truncate(frame.base);
    }

    fn release_placement(&mut self, id: NodeId) {
        if !self.arena.contains(id) {
            return;
        }
        let mut element = self.arena.take(id);
        element.unplaced(self);
        self.arena.put_back(id, element);
    }

    fn dropped_children(&mut self, id: NodeId, base: usize) -> Vec<NodeId> {
        let placed = &self.placing[base..];
        let dropped: Vec<NodeId> = match self.placed_children.get(&id) {
            Some(held) if held.as_slice() == placed => return Vec::new(),
            Some(held) => {
                let kept: HashSet<NodeId> = placed.iter().copied().collect();
                held.iter()
                    .copied()
                    .filter(|child| !kept.contains(child))
                    .collect()
            }
            None => Vec::new(),
        };
        let replacement = self.placing[base..].to_vec();
        self.placed_children.insert(id, replacement);
        dropped
    }

    fn drop_placement(&mut self, id: NodeId, out: &Rects, dropped: &mut Vec<NodeId>) {
        if self.reached_pass.get(&id) == Some(&self.layout_pass) {
            return;
        }
        self.painters.remove(&id);
        if out.remove(&id).is_some() {
            self.accessibility_tree.get_mut().mark(id, &self.arena);
        }
        dropped.push(id);
        for child in self.placed_children.remove(&id).unwrap_or_default() {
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

    pub(crate) fn replace_pinned_to_end(
        &mut self,
        pinned: Option<beui_types::Direction>,
    ) -> Option<beui_types::Direction> {
        std::mem::replace(&mut self.pinned_to_end, pinned)
    }

    pub fn pinned_to_end(&self) -> Option<beui_types::Direction> {
        self.pinned_to_end
    }

    pub(crate) fn take_anchor_shift(&mut self) -> f32 {
        std::mem::take(&mut self.anchor_shift)
    }

    pub(crate) fn forget_placing(&mut self) {
        self.placing.clear();
    }

    pub fn note_placed(&mut self, id: NodeId) {
        self.placing.push(id);
        self.reached_pass.insert(id, self.layout_pass);
    }

    pub fn watch_measure(
        &mut self,
        id: NodeId,
    ) -> ::beui_reactive::ReadSignal<Option<beui_types::Measured>> {
        if let Some(watched) = self.measured.get(&id) {
            return watched.read_only();
        }
        // The first ask is answered at once, as the HTML core answers it: only what changes
        // after comes a frame late under `delay_measurement`.
        let initial = self.measure_now(id);
        let watched = ::beui_reactive::OwnedSignal::new(initial);
        let read = watched.read_only();
        self.measured.insert(id, watched);
        read
    }

    pub fn watch_measure_text(
        &mut self,
        id: NodeId,
    ) -> ::beui_reactive::ReadSignal<Option<crate::base::text::TextGeometry>> {
        if let Some(watched) = self.measured_text.get(&id) {
            return watched.read_only();
        }
        // The first ask is answered at once, as the HTML core answers it: only what changes
        // after comes a frame late under `delay_measurement`.
        let initial = self.measure_text_now(id);
        let watched = ::beui_reactive::OwnedSignal::new(initial);
        let read = watched.read_only();
        self.measured_text.insert(id, watched);
        read
    }

    fn measure_now(&self, id: NodeId) -> Option<beui_types::Measured> {
        let placed = self.rects.placed(&id)?;
        Some(beui_types::Measured {
            rect: self.rects.transform(placed.space).rect(placed.rect),
            size: placed.rect.size(),
        })
    }

    fn measure_text_now(&self, id: NodeId) -> Option<crate::base::text::TextGeometry> {
        let text = self.arena.kind_of::<crate::base::text::TextNode>(id)?;
        self.text_geometry(text)
    }

    fn publish_measurements(&mut self) -> bool {
        type Boxes = Vec<(
            ::beui_reactive::Signal<Option<beui_types::Measured>>,
            Option<beui_types::Measured>,
        )>;
        let moved: Boxes = self
            .measured
            .iter()
            .map(|(id, watched)| (self.measure_now(id), watched))
            .filter(|(rect, watched)| watched.get_untracked() != *rect)
            .map(|(rect, watched)| (watched.handle(), rect))
            .collect();
        type Texts = Vec<(
            ::beui_reactive::Signal<Option<crate::base::text::TextGeometry>>,
            Option<crate::base::text::TextGeometry>,
        )>;
        let texts: Texts = self
            .measured_text
            .iter()
            .map(|(id, watched)| (self.measure_text_now(id), watched))
            .filter(|(geometry, watched)| watched.with_untracked(|held| held != geometry))
            .map(|(geometry, watched)| (watched.handle(), geometry))
            .collect();
        if moved.is_empty() && texts.is_empty() {
            return false;
        }
        crate::current::enter(self, || {
            for (write, rect) in moved {
                write.set(rect);
            }
            for (write, geometry) in texts {
                write.set(geometry);
            }
        });
        true
    }

    fn measurements_differ(&self) -> bool {
        self.measured
            .iter()
            .any(|(id, watched)| watched.get_untracked() != self.measure_now(id))
            || self.measured_text.iter().any(|(id, watched)| {
                watched.with_untracked(|held| *held != self.measure_text_now(id))
            })
    }

    pub fn reuse_placement(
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
                .painters
                .get(&id)
                .is_some_and(|held| held.own.settles(own) && held.sight.holds(held.own, own))
            && self.placed_children.contains_key(&id);
        if !reusable {
            return false;
        }
        if let Some(held) = self.painters.get_mut(&id) {
            held.given = given;
            held.own = own;
        }
        let placed = Placed {
            rect,
            space: given.space,
        };
        let moved = out.insert(id, placed) != Some(placed);
        out.set_space(SpaceId::of(id), given.space, rect.min.to_vec2(), given.clip);
        if moved {
            self.accessibility_tree.get_mut().mark(id, &self.arena);
        }
        if moved {
            self.repaint_painter_of(id);
        }
        true
    }

    fn repaint_painter_of(&mut self, id: NodeId) {
        if let Some(parent) = self.arena.parent(id) {
            self.arena.note_relaid(parent);
        }
    }

    pub fn record_placement(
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
        self.arena.clear_unplaced(id);
        if self.arena.get(id).paints_from_layout() {
            self.arena.note_relaid(id);
        }
        self.placed_pass.insert(id, self.layout_pass);
        let held = Placing {
            given,
            own,
            sight: match culled {
                true => Sight::hidden(rect.size(), own),
                false => Sight::shown(rect.size()),
            },
            culled,
        };
        let previous_held = self
            .painters
            .insert(id, held)
            .map(|held| (held.given.clip, held.culled));
        if previous != Some(placed) || previous_held.map(|(_, was)| was) != Some(culled) {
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
            for child in self
                .placed_children
                .insert(id, Vec::new())
                .unwrap_or_default()
            {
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
        self.painters.get(&id).is_some_and(|held| held.culled)
    }

    pub fn culls(&mut self, id: NodeId, size: Vec2, own: PainterState) -> bool {
        !Sight::shows(size, own)
            && !self.is_overlay_open(id)
            && !self.holds_open_overlay(id)
            && !self.holds_focus(id)
    }

    /// Whether an open overlay lies within `id`: an overlay shows wherever
    /// what holds it was scrolled, so what holds it is never culled.
    fn holds_open_overlay(&mut self, id: NodeId) -> bool {
        let pass = self.layout_pass;
        if self.overlay_line.pass != Some(pass) {
            self.overlay_line.pass = Some(pass);
            self.overlay_line.ancestors.clear();
            for overlay in self.open_overlays() {
                let mut current = Some(overlay.id());
                for _ in 0..ANCESTOR_LIMIT {
                    let Some(node) = current else { break };
                    if self.overlay_line.ancestors.insert(node, pass) == Some(pass) {
                        break;
                    }
                    current = self.arena.parent(node);
                }
            }
        }
        self.overlay_line.ancestors.get(&id) == Some(&pass)
    }

    fn holds_focus(&mut self, id: NodeId) -> bool {
        let Some(focused) = self.focused else {
            return false;
        };
        let key = (self.layout_pass, focused);
        let line = &mut self.focus_line;
        if line.key != Some(key) {
            line.key = Some(key);
            line.epoch += 1;
            let mut current = Some(focused);
            for _ in 0..ANCESTOR_LIMIT {
                let Some(node) = current else { break };
                line.ancestors.insert(node, line.epoch);
                current = self.arena.parent(node);
            }
        }
        let epoch = line.epoch;
        if line.ancestors.get(&id) == Some(&epoch) {
            return true;
        }
        let mut walked = Vec::new();
        let mut current = Some(id);
        let mut within = false;
        for _ in 0..ANCESTOR_LIMIT {
            let Some(node) = current else { break };
            if let Some(&(stamp, known)) = line.within.get(&node)
                && stamp == epoch
            {
                within = known;
                break;
            }
            if node == focused {
                within = true;
                break;
            }
            walked.push(node);
            current = self.arena.parent(node);
        }
        for node in walked {
            line.within.insert(node, (epoch, within));
        }
        within
    }

    pub fn culled_ancestor(&self, id: NodeId) -> Option<NodeId> {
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

    pub fn note_space_reads(&mut self, id: NodeId, reads: bool, base: usize) {
        let Some(own) = self.painters.get(&id).map(|held| held.own) else {
            return;
        };
        let mut sight = self.painters[&id].sight.exact(reads);
        for child in self.placing.get(base..).unwrap_or_default() {
            if let Some(held) = self.painters.get(child) {
                sight = sight.and(held.sight.beneath(held.own, own));
            }
        }
        if let Some(held) = self.painters.get_mut(&id) {
            held.sight = sight;
        }
    }

    pub fn enter_space(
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

    pub fn enter_zoomed_space(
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
        }
        entered
    }

    fn report_laid_out(&mut self) {
        for id in std::mem::take(&mut self.invalidated) {
            if self.arena.contains(id) {
                self.arena.invalidate_node(id);
            }
        }
        self.relay_moved_overlays();
        let reports = std::mem::take(&mut self.reports);
        match delaying_measurement() {
            true => self.measure_pending |= self.measurements_differ(),
            false => {
                self.publish_measurements();
            }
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

    fn log_unsettled(&self, watermark: usize) {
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

    fn run_laid_out(&mut self) {
        if let Some(laid_out) = self.laid_out.clone() {
            crate::current::enter(self, || laid_out());
        }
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

    pub fn pixels_per_point(&self) -> f32 {
        self.viewport.as_ref().map_or(1.0, |(_, _, scale)| *scale)
    }

    pub fn layout_text(&self, text: &str, font: FontId, layout: TextLayout) -> Option<Galley> {
        let (ctx, _, _) = self.viewport.as_ref()?;
        Some(ctx.painter().layout_text(text, font, layout))
    }

    pub fn rich_layout(
        &self,
        pieces: &[beui_types::Piece],
        options: beui_types::RichOptions,
    ) -> Option<crate::rich::RichLayout> {
        let (ctx, _, _) = self.viewport.as_ref()?;
        Some(ctx.painter().rich_layout(pieces, options))
    }

    pub fn pixel_grid(&self) -> PixelGrid {
        PixelGrid::new(self.pixels_per_point())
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

    pub fn needs_layout(&self) -> bool {
        self.layout_revision != self.arena.layout_revision
            || self.root.is_some_and(|root| self.arena.unplaced(root))
    }

    pub(crate) fn layout_frame(&self) -> u64 {
        self.layout_frame
    }

    fn update_layout(&mut self, ctx: &Context, rect: Rect) -> usize {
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

    fn lay_out_until_settled(&mut self, ctx: &Context, rect: Rect) -> usize {
        let mut passes = 0;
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

    fn point_again(&mut self, ctx: &Context) {
        let rects = Rc::clone(&self.rects);
        crate::current::run_in(self, |document| {
            crate::interact::pointer::rehover(document, ctx, &rects);
            crate::interact::forward::reforward(document, ctx, &rects);
        });
    }

    fn lay_out_tree(&mut self, ctx: &Context, rect: Rect) {
        self.layout_pass = self.layout_pass.wrapping_add(1);
        let rects = Rc::clone(&self.rects);
        self.placing.clear();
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
        self.placing.clear();
        self.canvas_moves_from += self.canvas_moves.len() as u64;
        self.canvas_moves.clear();
        self.anchor_shift = 0.0;
        self.layout_revision = self.arena.layout_revision;
        if removing {
            self.drain_removals();
        }
        self.layout_pass = self.layout_pass.wrapping_add(1);
    }
}

const OVER_REPAINT_FACTOR: f32 = 4.0;
const OVER_REPAINT_SLACK: f32 = 64.0 * 64.0;

#[derive(Clone, Debug, PartialEq)]
pub struct OverRepaint {
    pub damaged: Vec<Rect>,
    pub changed: Vec<Rect>,
}

thread_local! {
    static OVER_REPAINTS: RefCell<Vec<OverRepaint>> = const { RefCell::new(Vec::new()) };
    static DETECT_OVER_REPAINT: Cell<bool> =
        Cell::new(std::env::var_os("BEUI_OVER_REPAINT").is_some());
}

/// On the painting thread (or `BEUI_OVER_REPAINT=1`): reports every frame whose
/// damage is over four times the area of the shapes that changed, to stderr and
/// `take_over_repaints`.
pub fn detect_over_repaint(enabled: bool) {
    DETECT_OVER_REPAINT.set(enabled);
}

fn detecting_over_repaint() -> bool {
    DETECT_OVER_REPAINT.get()
}

pub fn take_over_repaints() -> Vec<OverRepaint> {
    OVER_REPAINTS.with_borrow_mut(std::mem::take)
}

static VERIFY_PAINT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Paints every frame again from scratch and panics when the retained painting
/// differs, or changed outside the damage (`paint/verify.rs`, matched node by node,
/// whole pixels). Only windows still open are checked. Paints made while
/// `Context::is_verifying_paint` is set are this check's; a test counting paints
/// skips them. Always on in beui-core's tests; be-sdk-test turns it on.
pub fn verify_paint(enabled: bool) {
    VERIFY_PAINT.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

fn verifying_paint() -> bool {
    cfg!(test) || VERIFY_PAINT.load(std::sync::atomic::Ordering::Relaxed)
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

const LAYOUTS_PER_FRAME: usize = 8;
const LATE_TIMER_ROUNDS: usize = 4;
const HOOK_RUNS_PER_FRAME: usize = 64;

impl Document {
    /// The part of `window` its windows should stay in. A root `Docking` whose windows the
    /// host opens sets it to its area inside its dock-level bands; the app platform reports
    /// it to the host as the view's `work-area`.
    pub fn set_work_area(&mut self, window: WindowId, area: Option<Rect>) {
        match area {
            Some(area) => self.work_areas.insert(window, area),
            None => self.work_areas.remove(&window),
        };
    }

    pub fn work_area(&self, window: WindowId) -> Option<Rect> {
        self.work_areas.get(&window).copied()
    }

    fn lay_out_boundaries(&mut self, ctx: &Context, rects: &Rects) {
        for boundary in self.arena.take_boundaries() {
            if !self.arena.contains(boundary)
                || !self.arena.unplaced(boundary)
                || self.reached_pass.get(&boundary) == Some(&self.layout_pass)
            {
                continue;
            }
            let (Some(placed), Some(held)) =
                (rects.placed(&boundary), self.painters.get(&boundary))
            else {
                continue;
            };
            let transform = rects.transform(held.given.space);
            let state = PainterState {
                origin: transform.offset,
                scale: transform.scale,
                space_clip: rects.space_clip(held.given.space),
                ..held.given
            };
            let painter = Painter::resumed(ctx.clone(), state);
            self.layout_parent = self.arena.parent(boundary);
            let viewport = self.window_viewport(self.window_of(boundary));
            let held = self.swap_window_viewport(viewport);
            layout::layout(self, &painter, boundary, placed.rect, rects);
            self.swap_window_viewport(held);
            self.layout_parent = None;
            self.placing.clear();
        }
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

impl crate::program::Program for Document {
    fn update(&mut self, context: &Context, rect: Rect) {
        self.show(context, rect);
    }
}

enum ComponentNames {
    One(beui_tree::component::ComponentRecord),
    Many(Vec<beui_tree::component::ComponentRecord>),
}

#[cfg(test)]
mod tests;
