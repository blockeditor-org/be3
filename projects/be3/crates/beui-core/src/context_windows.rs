//! A context's windows: the main one's state and requests, the others it knows and shows, the
//! one it draws into, which takes the keyboard, its layers' spaces and escaped layers, and what
//! the person asked of a window (fullscreen, close, raise).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

use beui_types::geometry::Region;
use beui_types::layer::{HostTransform, LayerSpace};
use beui_types::{
    CursorIcon, Event, HostPlacement, Pos2, Rect, Sides, Vec2, WindowId, WindowPlacement,
    WindowReport, WindowRequest,
};

use crate::display::Layer;
use crate::frame_output::{EscapedOutput, Moved};
use crate::window::WindowHosting;
use be_lib_window_system::window::{Appearance, Icon, WindowState};

#[derive(Clone, Default)]
pub(crate) struct KnownWindow {
    pub(crate) size: Option<Vec2>,
    pub(crate) placement: Option<HostPlacement>,
    pub(crate) scale: Option<f32>,
    pub(crate) raster: Option<f32>,
    pub(crate) origin: Option<Pos2>,
    /// How far in from each side its platform keeps it clear: what a window of the program's other
    /// than the main one is laid out within (`WindowReport::Covered`).
    pub(crate) covered: Sides,
    /// The effect its host draws under it, by name.
    pub(crate) effect: Option<&'static str>,
}

/// What a window opens with (`Windows::expect`).
#[derive(Clone, Copy, Debug)]
pub struct WindowOpening {
    pub size: Vec2,
    pub pixels_per_point: f32,
    /// The effect its host draws under it (`Windows::set_hosted_effect`).
    pub effect: Option<&'static str>,
    /// The space of its layers (`Windows::set_layer_space`).
    pub layer_space: Option<LayerSpace>,
}

pub(crate) struct ShownWindow {
    pub(crate) id: WindowId,
    pub(crate) size: Vec2,
    pub(crate) layers: Vec<Layer>,
    pub(crate) damage: Region,
    pub(crate) moved: Option<Moved>,
    pub(crate) title: Option<String>,
    pub(crate) icon: Option<Icon>,
    pub(crate) notice: Option<String>,
    pub(crate) appearance: Option<Appearance>,
}

/// A context's windows (`Context::windows`): how its host and platform configure them, and
/// what they report of each.
pub(crate) struct WindowsState {
    pub(crate) window: RefCell<WindowState>,
    pub(crate) window_requests: RefCell<Vec<WindowRequest>>,
    pub(crate) known: RefCell<be_lib_stable_hash::HashMap<WindowId, KnownWindow>>,
    pub(crate) window_reports: RefCell<Vec<WindowReport>>,
    /// The frame's `Event::WindowFocused` no document came to yet, oldest first.
    pub(crate) unheard_focus: RefCell<VecDeque<(WindowId, bool)>>,
    pub(crate) shown_windows: RefCell<Vec<ShownWindow>>,
    pub(crate) drawing_into: Cell<WindowId>,
    pub(crate) keyboard_window: Cell<WindowId>,
    /// The window the pointer is in, as a program that takes its input says (`Windows::direct`).
    pub(crate) pointer_window: Cell<Option<WindowId>>,
    pub(crate) every_sample: RefCell<Vec<WindowId>>,
    /// The shape of each icon a window has had.
    pub(crate) icons: RefCell<be_lib_stable_hash::HashMap<beui_lucide::Glyph, Option<Icon>>>,
    /// The windows a drag that keeps its finger is under way in (`FingerClaim::keeps`).
    pub(crate) finger_kept: RefCell<Vec<WindowId>>,
    pub(crate) window_hosting: Cell<WindowHosting>,
    /// Where a top-level window opens under `WindowHosting::Placed`, if the platform opens them.
    pub(crate) top_level: RefCell<Option<WindowPlacement>>,
    /// The window the host last said the keyboard went to (`Windows::front`).
    pub(crate) front: Cell<WindowId>,
    pub(crate) shows_main: Cell<bool>,
    pub(crate) layer_spaces: RefCell<be_lib_stable_hash::HashMap<WindowId, LayerSpace>>,
    pub(crate) layer_dismissals: RefCell<Vec<u64>>,
    pub(crate) escaped: RefCell<Vec<EscapedOutput>>,
    pub(crate) escaped_targets: RefCell<Vec<(u64, WindowId, HostTransform)>>,
    pub(crate) keyboard_in_a_window: Cell<bool>,
    /// How far in from each side the program's own window is kept clear, and the window and what
    /// is clear of it as its document was last shown there (`Windows::show_in`).
    pub(crate) safe_area: Cell<Sides>,
    pub(crate) keyboard_takes: Cell<f32>,
    pub(crate) cleared: Cell<(Rect, Rect)>,
    pub(crate) fullscreen: Cell<Option<bool>>,
    pub(crate) fullscreen_shown: Cell<bool>,
    pub(crate) close_requested: Cell<bool>,
    pub(crate) raise_requested: Cell<bool>,
}

impl WindowsState {
    pub(crate) fn opens_windows(&self) -> bool {
        self.window_hosting.get() == WindowHosting::Any
    }

    pub(crate) fn window_hosting(&self) -> WindowHosting {
        self.window_hosting.get()
    }

    pub(crate) fn set_window_hosting(&self, hosting: WindowHosting) {
        self.window_hosting.set(hosting);
    }

    /// Where a window opens to be a top-level one, beside the main one: none where the platform
    /// opens none.
    pub(crate) fn top_level(&self) -> Option<WindowPlacement> {
        match self.window_hosting.get() {
            WindowHosting::Any => Some(WindowPlacement::AtPointer),
            WindowHosting::Placed => self.top_level.borrow().clone(),
            WindowHosting::None => None,
        }
    }

    pub(crate) fn shows_main(&self) -> bool {
        self.shows_main.get()
    }

    pub(crate) fn set_shows_main(&self, shows: bool) {
        self.shows_main.set(shows);
    }

    pub(crate) fn set_keyboard_in_a_window(&self, own: bool) {
        self.keyboard_in_a_window.set(own);
    }

    pub(crate) fn layer_space(&self, window: WindowId) -> Option<LayerSpace> {
        self.layer_spaces.borrow().get(&window).copied()
    }

    pub(crate) fn keyboard_window(&self) -> WindowId {
        self.keyboard_window.get()
    }

    pub(crate) fn new() -> Self {
        Self {
            window: RefCell::new(WindowState::default()),
            window_requests: RefCell::new(Vec::new()),
            known: RefCell::new(be_lib_stable_hash::HashMap::default()),
            window_reports: RefCell::new(Vec::new()),
            unheard_focus: RefCell::new(VecDeque::new()),
            shown_windows: RefCell::new(Vec::new()),
            drawing_into: Cell::new(WindowId::MAIN),
            keyboard_window: Cell::new(WindowId::MAIN),
            pointer_window: Cell::new(None),
            every_sample: RefCell::new(Vec::new()),
            icons: RefCell::default(),
            finger_kept: RefCell::new(Vec::new()),
            window_hosting: Cell::new(WindowHosting::None),
            top_level: RefCell::new(None),
            front: Cell::new(WindowId::MAIN),
            shows_main: Cell::new(true),
            layer_spaces: RefCell::new(be_lib_stable_hash::HashMap::default()),
            layer_dismissals: RefCell::new(Vec::new()),
            escaped: RefCell::new(Vec::new()),
            escaped_targets: RefCell::new(Vec::new()),
            keyboard_in_a_window: Cell::new(false),
            safe_area: Cell::default(),
            keyboard_takes: Cell::default(),
            cleared: Cell::new((Rect::NOTHING, Rect::NOTHING)),
            fullscreen: Cell::new(None),
            fullscreen_shown: Cell::new(false),
            close_requested: Cell::new(false),
            raise_requested: Cell::new(false),
        }
    }

    pub(crate) fn states(
        &self,
        mut main: WindowState,
        heard: WindowId,
    ) -> (WindowState, Vec<WindowState>) {
        let keyboard = self.keyboard_window.get();
        let pointer = self.pointer_window.get().unwrap_or(heard);
        let shown = self.shown_windows.borrow();
        let mut others = Vec::with_capacity(shown.len());
        for window in shown.iter() {
            let mut state = WindowState {
                typed: main.typed,
                ..WindowState::default()
            };
            let own = window.appearance.as_ref().unwrap_or(&main.appearance);
            state.appearance.clear_color = own.clear_color;
            state.appearance.system_bars = own.system_bars;
            state.appearance.title.clone_from(&window.title);
            state.appearance.icon.clone_from(&window.icon);
            state.appearance.notice.clone_from(&window.notice);
            if pointer == window.id {
                state.requests.cursor = main.requests.cursor;
                state.cursor_image.clone_from(&main.cursor_image);
                state.requests.pointer_locked = main.requests.pointer_locked;
            }
            if keyboard == window.id {
                state.requests.ime = main.requests.ime.take();
            }
            state.requests.every_sample = self.every_sample.borrow().contains(&window.id);
            state.requests.keeps_finger = self.finger_kept.borrow().contains(&window.id);
            others.push(state);
        }
        if shown.iter().any(|window| window.id == pointer) {
            main.requests.cursor = CursorIcon::default();
            main.cursor_image = None;
            main.requests.pointer_locked = false;
        }
        (main, others)
    }

    pub(crate) fn main_state(&self, keyboard_toggles: u32, touch_emulation: bool) -> WindowState {
        let mut window = self.window.borrow().clone();
        window.requests.every_sample = self.every_sample.borrow().contains(&WindowId::MAIN);
        window.requests.keeps_finger = self.finger_kept.borrow().contains(&WindowId::MAIN);
        window.requests.keyboard_toggles = keyboard_toggles;
        if touch_emulation {
            window.requests.cursor = CursorIcon::Touch;
            window.cursor_image = None;
        }
        window
    }

    pub(crate) fn with_shown(&self, window: WindowId, change: impl FnOnce(&mut ShownWindow)) {
        if let Some(shown) = self
            .shown_windows
            .borrow_mut()
            .iter_mut()
            .find(|shown| shown.id == window)
        {
            change(shown);
        }
    }

    /// Notes what the platform reports of a window, and queues the report when it changed
    /// what is known.
    pub(crate) fn report(&self, report: WindowReport) {
        let mut windows = self.known.borrow_mut();
        let changed = match &report {
            WindowReport::Resized { window, size } => {
                let known = &mut windows.entry(*window).or_default().size;
                known.replace(*size) != Some(*size)
            }
            WindowReport::Placed { window, placement } => {
                let known = &mut windows.entry(*window).or_default().placement;
                known.replace(placement.clone()).as_ref() != Some(placement)
            }
            WindowReport::Scaled {
                window,
                pixels_per_point,
            } => {
                let known = &mut windows.entry(*window).or_default().scale;
                known.replace(*pixels_per_point) != Some(*pixels_per_point)
            }
            WindowReport::Rastered {
                window,
                pixels_per_point,
            } => {
                let known = windows.entry(*window).or_default();
                let drawn = known.raster.or(known.scale);
                known.raster = Some(*pixels_per_point);
                drawn != Some(*pixels_per_point)
            }
            WindowReport::Moved { window, origin } => {
                let known = &mut windows.entry(*window).or_default().origin;
                known.replace(*origin) != Some(*origin)
            }
            WindowReport::Covered {
                window,
                left,
                top,
                right,
                bottom,
            } => {
                let covered = Sides::new(*left, *top, *right, *bottom);
                let known = &mut windows.entry(*window).or_default().covered;
                std::mem::replace(known, covered) != covered
            }
            WindowReport::Closed(window) => {
                if self.front.get() == *window {
                    self.front.set(WindowId::MAIN);
                }
                windows.remove(window);
                self.set_layer_space(*window, None);
                true
            }
            WindowReport::Focused { window, focused } => {
                if *focused {
                    self.front.set(*window);
                }
                true
            }
        };
        if changed {
            self.window_reports.borrow_mut().push(report);
        }
    }

    /// Reports which windows the frame's `events` give the keyboard or take it from. What comes
    /// before anything typed or pressed is reported at once, as the platform's other reports, and
    /// taken out of `events`. The rest is left in as a document comes to it (`hear_focus`), since
    /// what was typed was for the window that had the keyboard until then.
    pub(crate) fn begin_focus(&self, events: &mut Vec<Event>) {
        let mut acted = false;
        events.retain(|event| {
            match event {
                Event::WindowFocused(window, focused) if acted => {
                    let mut unheard = self.unheard_focus.borrow_mut();
                    unheard.push_back((*window, *focused));
                }
                Event::WindowFocused(window, focused) => {
                    self.report(WindowReport::Focused {
                        window: *window,
                        focused: *focused,
                    });
                    return false;
                }
                Event::Key { .. }
                | Event::Text(_)
                | Event::Paste(_)
                | Event::Ime(_)
                | Event::PointerButton { .. }
                | Event::Touch { .. }
                | Event::Pen { .. } => acted = true,
                _ => {}
            }
            true
        });
    }

    /// Reports `Event::WindowFocused(window, focused)` as a document comes to it among its input,
    /// unless another document did before. Each document that takes input goes through all of the
    /// frame's events, so the first of them comes to every change, in order.
    pub(crate) fn hear_focus(&self, window: WindowId, focused: bool) {
        let next = self
            .unheard_focus
            .borrow_mut()
            .pop_front_if(|next| *next == (window, focused));
        if next.is_some() {
            self.report(WindowReport::Focused { window, focused });
        }
    }

    /// Reports what no document came to in the frame, for the next that shows.
    pub(crate) fn end_focus(&self) {
        let unheard = std::mem::take(&mut *self.unheard_focus.borrow_mut());
        for (window, focused) in unheard {
            self.report(WindowReport::Focused { window, focused });
        }
    }

    pub(crate) fn expect(&self, window: WindowId, opening: WindowOpening) {
        let mut windows = self.known.borrow_mut();
        let known = windows.entry(window).or_default();
        known.size = Some(opening.size);
        known.scale = Some(opening.pixels_per_point);
        known.effect = opening.effect;
        drop(windows);
        self.set_layer_space(window, opening.layer_space);
    }

    pub(crate) fn forget(&self, window: WindowId) {
        self.known.borrow_mut().remove(&window);
        self.set_layer_space(window, None);
    }

    /// Whether that changed it.
    pub(crate) fn set_layer_space(&self, window: WindowId, space: Option<LayerSpace>) -> bool {
        let mut spaces = self.layer_spaces.borrow_mut();
        let held = match space {
            Some(space) => spaces.insert(window, space),
            None => spaces.remove(&window),
        };
        held != space
    }

    /// Whether that changed it.
    pub(crate) fn set_effect(&self, window: WindowId, effect: Option<&'static str>) -> bool {
        let mut windows = self.known.borrow_mut();
        let known = &mut windows.entry(window).or_default().effect;
        std::mem::replace(known, effect) != effect
    }

    pub(crate) fn effect(&self, window: WindowId) -> Option<&'static str> {
        self.known.borrow().get(&window)?.effect
    }

    pub(crate) fn effects(&self) -> be_lib_stable_hash::HashMap<WindowId, &'static str> {
        let known = self.known.borrow();
        let effects = known.iter();
        effects
            .filter_map(|(window, known)| Some((*window, known.effect?)))
            .collect()
    }

    pub(crate) fn take_reports(&self, of: impl Fn(WindowId) -> bool) -> Vec<WindowReport> {
        let mut reports = self.window_reports.borrow_mut();
        let (taken, left) = std::mem::take(&mut *reports)
            .into_iter()
            .partition(|report: &WindowReport| of(report.window()));
        *reports = left;
        taken
    }

    pub(crate) fn size(&self, window: WindowId) -> Option<Vec2> {
        self.known
            .borrow()
            .get(&window)
            .and_then(|known| known.size)
    }

    pub(crate) fn placement(&self, window: WindowId) -> Option<HostPlacement> {
        self.known
            .borrow()
            .get(&window)
            .and_then(|known| known.placement.clone())
    }

    pub(crate) fn origin(&self, window: WindowId) -> Option<Pos2> {
        self.known
            .borrow()
            .get(&window)
            .and_then(|known| known.origin)
    }

    pub(crate) fn covered(&self, window: WindowId) -> Sides {
        let known = self.known.borrow();
        known
            .get(&window)
            .map_or(Sides::ZERO, |known| known.covered)
    }

    /// The pixels per point the platform reports `window` to be laid out at, when it reported
    /// usable ones.
    pub(crate) fn known_scale(&self, window: WindowId) -> Option<f32> {
        self.known_density(window, |known| known.scale)
    }

    /// The pixels per point the platform reports `window` drawn at where it is not what it is
    /// laid out at, when it reported usable ones.
    pub(crate) fn known_raster(&self, window: WindowId) -> Option<f32> {
        self.known_density(window, |known| known.raster)
    }

    fn known_density(
        &self,
        window: WindowId,
        of: impl Fn(&KnownWindow) -> Option<f32>,
    ) -> Option<f32> {
        let known = self.known.borrow();
        of(known.get(&window)?).filter(|density| *density > 0.0 && density.is_finite())
    }

    pub(crate) fn dismiss(&self, id: u64) {
        self.layer_dismissals.borrow_mut().push(id);
    }

    pub(crate) fn take_dismissals(&self) -> Vec<u64> {
        std::mem::take(&mut *self.layer_dismissals.borrow_mut())
    }

    /// The window an escaped layer is shown in, and how its points map to that window's host.
    pub(crate) fn layer_target(&self, id: u64) -> Option<(WindowId, HostTransform)> {
        self.escaped_targets
            .borrow()
            .iter()
            .find(|(held, _, _)| *held == id)
            .map(|(_, window, to_host)| (*window, *to_host))
    }

    pub(crate) fn set_escaped(
        &self,
        escaped: Vec<EscapedOutput>,
        targets: Vec<(u64, WindowId, HostTransform)>,
    ) {
        *self.escaped_targets.borrow_mut() = targets;
        *self.escaped.borrow_mut() = escaped;
    }
}
