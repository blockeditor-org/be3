use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use accesskit::ActionRequest;

use crate::context_windows::ShownWindow;
use crate::damage::with_edge;
use crate::display::{Display, Group, Layer};
use crate::filter::Filter;
use crate::font::{FontBackend, Fonts};
use crate::frame_output::{EscapedOutput, FrameOutput, Moved, WindowOutput};
use crate::input::InputState;
use crate::paint::Recorded;
use crate::painter::{Painter, PainterState, Scope, Shape, WindowPainter};
use be_lib_window_system::app::Waker;
use be_lib_window_system::window::Appearance;
use beui_text_layout::Galley;
use beui_types::Event;
use beui_types::NodeId;
use beui_types::PreferenceLayers;
use beui_types::Vec2;
use beui_types::geometry::Region;
use beui_types::layer::{HostTransform, LayerSpace};
use beui_types::{CursorIcon, ImeArea, KeyChord};
use beui_types::{FontId, TextLayout, TextRun};
use beui_types::{Pos2, Rect, pos2};
use beui_types::{WindowId, WindowReport, WindowRequest};

#[derive(Clone)]
pub struct Context {
    inner: Rc<Inner>,
}

struct Inner {
    fonts: Rc<RefCell<Fonts>>,
    paint: crate::paint_recorder::PaintRecorder,
    pacing: crate::pacing::PacingState,
    input: RefCell<InputState>,
    touchscreen: Cell<bool>,
    preferences: Rc<Cell<PreferenceLayers>>,
    keyboard: RefCell<crate::software_keyboard::KeyboardState>,
    scale: crate::scale::Scale,
    repaint: Cell<bool>,
    repaint_after: Cell<Duration>,
    animating: Cell<bool>,
    waker: RefCell<Option<Waker>>,
    in_frame: Cell<bool>,
    woken: Cell<bool>,
    zones_woken_in_frame: RefCell<Vec<u64>>,
    renderer_info: RefCell<Option<RendererInfo>>,
    /// The time the clock stopped at, while it is stopped.
    clock: Cell<Option<Instant>>,
    /// While set, a running clock moves on this much each frame rather than reading the
    /// system's (`Clock::run_in_steps`).
    running_step: Cell<Option<Duration>>,
    now: Cell<Instant>,
    simulation: crate::simulation::SimulationState,
    services: crate::platform_requests::RequestsState,
    windows: crate::context_windows::WindowsState,
    drive: crate::context_drive::DriveState,
    actions: crate::context_actions::ActionsState,
    accessibility: crate::context_accessibility::AccessibilityState,
}

mod handles;

pub use crate::context_windows::WindowOpening;
pub use crate::simulation::InputSimulation;
pub use handles::{
    Accessibility, Actions, Clock, ContextPreferences, Cursor, Drive, Pacing, Requests, Simulation,
    TextInput, Windows,
};

impl Inner {
    fn wake(&self) {
        if self.woken.replace(true) {
            return;
        }
        let waker = self.waker.borrow().clone();
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct RendererInfo {
    pub rows: Vec<(&'static str, String)>,
}

impl Context {
    pub fn new(fonts: impl FontBackend + 'static) -> Self {
        Self::with_fonts(Box::new(fonts))
    }

    pub fn with_fonts(fonts: Box<dyn FontBackend>) -> Self {
        Self::over(
            Rc::new(RefCell::new(Fonts::boxed(fonts))),
            Rc::new(Cell::new(PreferenceLayers::default())),
        )
    }

    /// Another context, for documents drawn beside this one's rather than in its frames, with
    /// the same fonts and preferences as they change.
    pub fn beside(&self) -> Self {
        Self::over(
            Rc::clone(&self.inner.fonts),
            Rc::clone(&self.inner.preferences),
        )
    }

    fn over(fonts: Rc<RefCell<Fonts>>, preferences: Rc<Cell<PreferenceLayers>>) -> Self {
        Self {
            inner: Rc::new(Inner {
                fonts,
                paint: Default::default(),
                pacing: Default::default(),
                input: RefCell::new(InputState::default()),
                touchscreen: Cell::new(false),
                preferences,
                keyboard: RefCell::new(Default::default()),
                scale: Default::default(),
                repaint: Cell::new(false),
                repaint_after: Cell::new(Duration::MAX),
                animating: Cell::new(false),
                waker: RefCell::new(None),
                in_frame: Cell::new(false),
                woken: Cell::new(false),
                zones_woken_in_frame: RefCell::new(Vec::new()),
                renderer_info: RefCell::new(None),
                clock: Cell::new(None),
                running_step: Cell::new(None),
                now: Cell::new(crate::timer::frame_clock()),
                simulation: crate::simulation::SimulationState::new(),
                services: crate::platform_requests::RequestsState::new(),
                windows: crate::context_windows::WindowsState::new(),
                accessibility: crate::context_accessibility::AccessibilityState::new(),
                drive: crate::context_drive::DriveState::new(),
                actions: Default::default(),
            }),
        }
    }

    pub fn set_renderer_info(&self, info: RendererInfo) {
        *self.inner.renderer_info.borrow_mut() = Some(info);
    }

    pub fn renderer_info(&self) -> Option<RendererInfo> {
        self.inner.renderer_info.borrow().clone()
    }

    pub fn replace_fonts(&self, fonts: Box<dyn FontBackend>) -> Box<dyn FontBackend> {
        self.inner.fonts.borrow_mut().replace(fonts)
    }

    /// The accessibility trees its documents publish, the actions assistive technology asks of
    /// them, and whether they are wanted and kept for a driver.
    pub fn accessibility(&self) -> Accessibility<'_> {
        Accessibility { context: self }
    }

    /// What a driver asks of the program: whether its input is automated, whether overflows
    /// are kept, how its frames and its own programs' messages are held, and where a point
    /// hits.
    pub fn drive(&self) -> Drive<'_> {
        Drive { context: self }
    }

    /// How the context's frames are paced: whether its window is seen, the display's refresh
    /// interval, and when the next present and the last prepared frame are.
    pub fn pacing(&self) -> Pacing<'_> {
        Pacing { context: self }
    }

    /// The actions published to its host and asked of it: each frame's groups, each
    /// document's, and the requests to run one.
    pub fn actions(&self) -> Actions<'_> {
        Actions { context: self }
    }

    pub(crate) fn comps_query(&self) -> Option<bool> {
        self.inner.drive.comps_query.get()
    }

    pub(crate) fn answer_comps(&self, answer: String) {
        self.inner.drive.comps_answers.borrow_mut().push(answer);
    }

    pub(crate) fn report_overflows(&self, found: &[(WindowId, String)]) {
        self.inner
            .drive
            .overflows
            .borrow_mut()
            .extend_from_slice(found);
    }

    pub(crate) fn hit_query(&self) -> Option<Pos2> {
        self.inner.drive.hit_query.get()
    }

    pub(crate) fn answer_hit(&self, answer: String) {
        self.inner.drive.hit_answers.borrow_mut().push(answer);
    }

    /// The time its frames are at: read, stopped and moved on by hand.
    pub fn clock(&self) -> Clock<'_> {
        Clock { context: self }
    }

    fn begin_frame(&self, events: Vec<Event>, now: Instant) {
        self.inner.in_frame.set(true);
        self.inner.woken.set(false);
        self.inner.now.set(now);
        crate::timer::set_frame_clock(now);
        self.apply_pixels_per_point();
        self.inner.repaint.set(false);
        self.inner.repaint_after.set(Duration::MAX);
        self.inner.animating.set(false);
        self.inner.simulation.mouse_viewport.set(None);
        self.inner.paint.shown.set(None);
        let keyboard = self.software_keyboard().rect();
        let (mut events, wake, toggled) =
            match self.inner.simulation.input_simulation.borrow_mut().as_mut() {
                Some(simulation) => {
                    simulation.keyboard(keyboard);
                    let (events, wake) = simulation.translate(events, now);
                    (events, wake, simulation.take_keyboard_toggle())
                }
                None => (events, None, false),
            };
        if toggled {
            self.software_keyboard().toggle();
        }
        if let Some(delay) = wake {
            self.request_repaint_after(delay);
        }
        let typed = events
            .iter()
            .any(|event| matches!(event, Event::Ime(_) | Event::Text(_)));
        self.inner.windows.window.borrow_mut().begin_frame(typed);
        self.inner.windows.every_sample.borrow_mut().clear();
        self.inner.windows.finger_kept.borrow_mut().clear();
        self.inner.windows.begin_focus(&mut events);
        self.inner.input.borrow_mut().begin_frame(events, now);
        self.inner.paint.begin_frame();
        self.inner.services.copied.borrow_mut().take();
        self.inner.services.shared.borrow_mut().take();
        self.inner.services.paste.set(None);
        self.inner.windows.fullscreen.set(None);
        self.inner.windows.window_requests.borrow_mut().clear();
        self.inner.windows.shown_windows.borrow_mut().clear();
        self.inner.windows.escaped.borrow_mut().clear();
        self.inner.windows.keyboard_window.set(WindowId::MAIN);
        self.inner.windows.pointer_window.set(None);
        self.inner.windows.close_requested.set(false);
        self.inner.windows.raise_requested.set(false);
        self.inner.accessibility.fragments.borrow_mut().clear();
        self.inner.actions.published.borrow_mut().clear();
        self.inner.drive.overflows.borrow_mut().clear();
        let published = std::mem::take(&mut *self.inner.accessibility.published.borrow_mut());
        *self.inner.accessibility.known.borrow_mut() = published;
        ::beui_reactive::flush();
    }

    fn end_frame(&self) -> FrameOutput {
        ::beui_reactive::flush();
        self.inner.in_frame.set(false);
        self.inner.windows.end_focus();
        let woken = std::mem::take(&mut *self.inner.zones_woken_in_frame.borrow_mut());
        if woken.into_iter().any(::beui_reactive::zone_pending) {
            self.request_repaint();
        }
        if let Some(viewport) = self.inner.simulation.mouse_viewport.take() {
            self.paint_mouse_simulation(viewport);
        }
        let layers = Rc::new(std::mem::take(&mut *self.inner.paint.layers.borrow_mut()));
        let scale = self.pixels_per_point();
        let filters = crate::display::filters(&layers);
        self.inner.windows.window_reports.borrow_mut().clear();
        let shown_ids: Vec<WindowId> = self
            .inner
            .windows
            .shown_windows
            .borrow()
            .iter()
            .map(|shown| shown.id)
            .collect();
        let window_scales: Vec<(WindowId, f32)> = std::iter::once(WindowId::MAIN)
            .chain(shown_ids)
            .map(|window| (window, self.window_pixels_per_point(window)))
            .collect();
        let previous = self
            .inner
            .paint
            .previous
            .replace(Some(crate::paint_recorder::Previous {
                pixels_per_point: scale,
                windows: window_scales.clone(),
                filters: filters.clone(),
            }));
        let rescaled = |window: WindowId, now: f32| {
            previous.as_ref().is_none_or(|old| {
                old.pixels_per_point != scale
                    || old
                        .windows
                        .iter()
                        .find(|(held, _)| *held == window)
                        .is_some_and(|(_, was)| *was != now)
            })
        };
        let main_scale = window_scales[0].1;
        let main_rescaled = rescaled(WindowId::MAIN, main_scale);
        let main_resampled = main_rescaled
            && previous
                .as_ref()
                .is_some_and(|old| old.pixels_per_point == scale);
        // A filter that changed (a blur) damages its region before the move settles, so the
        // copy carries none of what it drew before.
        if let Some(old) = &previous {
            for index in 0..old.filters.len().max(filters.len()) {
                let (was, now) = (old.filters.get(index), filters.get(index));
                if was != now {
                    for filter in [was, now].into_iter().flatten() {
                        self.report_damage(filter.region);
                    }
                }
            }
        }
        // A window painted again at a new scale is painted whole, and so is where a move landed.
        let moved = match self.settle_moves(&layers, main_scale) {
            Some(moved) if main_resampled => {
                self.report_damage(moved.to());
                None
            }
            moved => moved,
        };
        let reported = std::mem::take(&mut *self.inner.paint.damage.borrow_mut());
        let damage = reported
            .iter()
            .fold(Region::NOTHING, |region, rect| region.union((*rect).into()));
        let changed = main_rescaled || !damage.is_empty() || moved.is_some();
        let copied = self.inner.services.copied.borrow_mut().take();
        if let Some(clip) = &copied {
            let watchers = self.inner.services.copy_watchers.borrow().clone();
            for watcher in watchers {
                watcher(clip);
            }
        }
        let accessibility = std::mem::take(&mut *self.inner.accessibility.fragments.borrow_mut());
        self.inner.accessibility.asked.borrow_mut().clear();
        let (main, others) = self.inner.windows.states(
            self.inner.windows.main_state(
                self.inner.keyboard.borrow().toggles(),
                self.inner.simulation.touch_emulation(),
            ),
            self.inner.input.borrow().pointer.window,
        );
        let main_size = self
            .inner
            .windows
            .size(WindowId::MAIN)
            .unwrap_or(Vec2::ZERO);
        let mut windows = vec![WindowOutput {
            id: WindowId::MAIN,
            size: main_size,
            layers,
            window: main,
            changed,
            damage: match main_resampled {
                true => Region::from(Rect::from_min_size(Pos2::ZERO, main_size)),
                false => damage,
            },
            moved,
            pixels_per_point: main_scale,
        }];
        let shown = std::mem::take(&mut *self.inner.windows.shown_windows.borrow_mut());
        for ((shown, window), (_, window_scale)) in shown
            .into_iter()
            .zip(others)
            .zip(window_scales.into_iter().skip(1))
        {
            let (damage, moved) = match rescaled(shown.id, window_scale) {
                true => (
                    Region::from(Rect::from_min_size(Pos2::ZERO, shown.size)),
                    None,
                ),
                false => match shown.moved {
                    Some(moved) if moved.whole_pixels(window_scale) => (shown.damage, Some(moved)),
                    Some(moved) => (shown.damage.union(moved.to().into()), None),
                    None => (shown.damage, None),
                },
            };
            windows.push(WindowOutput {
                id: shown.id,
                size: shown.size,
                layers: Rc::new(shown.layers),
                window,
                changed: !damage.is_empty() || moved.is_some(),
                damage,
                moved,
                pixels_per_point: window_scale,
            });
        }
        let window_overflows = std::mem::take(&mut *self.inner.drive.overflows.borrow_mut());
        FrameOutput {
            windows,
            escaped: std::mem::take(&mut *self.inner.windows.escaped.borrow_mut()),
            window_requests: std::mem::take(&mut *self.inner.windows.window_requests.borrow_mut()),
            copied,
            shared: self.inner.services.shared.borrow_mut().take(),
            paste: self.inner.services.paste.take(),
            clipboard_reads: std::mem::take(&mut *self.inner.services.clipboard_reads.borrow_mut()),
            links: self.inner.services.links.take(),
            file_picks: std::mem::take(&mut *self.inner.services.file_pick_requests.borrow_mut()),
            file_saves: std::mem::take(&mut *self.inner.services.file_save_requests.borrow_mut()),
            repaint_after: self.inner.repaint_after.get(),
            animating: self.inner.animating.get(),
            fullscreen: self.inner.windows.fullscreen.get(),
            close_requested: self.inner.windows.close_requested.get(),
            raise_requested: self.inner.windows.raise_requested.get(),
            repaint: self.inner.repaint.get(),
            accessibility,
            actions: {
                let published = std::mem::take(&mut *self.inner.actions.published.borrow_mut());
                match self.drive().automated() {
                    true => self
                        .actions()
                        .every_document_action()
                        .into_iter()
                        .chain(published)
                        .collect(),
                    false => published,
                }
            },
            unran_actions: std::mem::take(&mut *self.inner.actions.requests.borrow_mut())
                .into_iter()
                .map(|(_, id)| id)
                .collect(),
            hits: self
                .inner
                .drive
                .hit_query
                .take()
                .map(|_| std::mem::take(&mut *self.inner.drive.hit_answers.borrow_mut())),
            comps: self
                .inner
                .drive
                .comps_query
                .take()
                .map(|_| std::mem::take(&mut *self.inner.drive.comps_answers.borrow_mut())),
            overflows: window_overflows
                .iter()
                .map(|(_, found)| found.clone())
                .collect(),
            window_overflows,
            typed: self.inner.keyboard.borrow_mut().take_typed(),
            pixels_per_point: scale,
        }
    }

    pub fn run(&self, frame: impl FnOnce(&Self)) -> FrameOutput {
        self.run_with(Vec::new(), self.clock().frame_time(), frame)
    }

    pub fn run_with(
        &self,
        events: Vec<Event>,
        now: Instant,
        frame: impl FnOnce(&Self),
    ) -> FrameOutput {
        self.begin_frame(events, now);
        frame(self);
        self.end_frame()
    }

    pub fn input<R>(&self, reader: impl FnOnce(&InputState) -> R) -> R {
        reader(&self.inner.input.borrow())
    }

    pub(crate) fn tabbed_past(&self, end: beui_types::window::TabEnd) {
        self.inner.windows.window.borrow_mut().requests.tabbed_past = Some(end);
    }

    pub(crate) fn unheard_key(&self, chord: KeyChord) {
        let mut window = self.inner.windows.window.borrow_mut();
        window.requests.unheard_keys.push(chord);
    }

    pub(crate) fn intercept_keys(&self, chords: &[KeyChord]) {
        let mut window = self.inner.windows.window.borrow_mut();
        for chord in chords {
            if !window.requests.intercepted_keys.contains(chord) {
                window.requests.intercepted_keys.push(*chord);
            }
        }
    }

    pub fn painter(&self) -> Painter {
        Painter::new(self.clone(), Rect::EVERYTHING)
    }

    /// Says what has the keyboard keeps of the keys: the clipboard's, and those that move a caret.
    pub(crate) fn keep_keys(&self, clipboard: bool, caret: bool) {
        let requests = &mut self.inner.windows.window.borrow_mut().requests;
        requests.clipboard_keys = clipboard;
        requests.caret = caret;
    }

    /// What the program asks of the platform's clipboard, share sheet and file dialogs, and
    /// what the platform answers: the platform's side (a runner, or a host serving its apps).
    /// Views ask through their document (`Document::requests`).
    pub fn requests(&self) -> Requests<'_> {
        Requests { context: self }
    }

    pub(crate) fn set_appearance(&self, appearance: &Appearance) {
        let mut window = self.inner.windows.window.borrow_mut();
        if window.appearance != *appearance {
            window.appearance.clone_from(appearance);
        }
    }

    /// The windows the context knows and shows, as its host and platform configure and report
    /// them: which windows it may open and whether it shows the main one, the layer spaces of
    /// the host's layers, and each window's size, placement and origin; and what is asked of
    /// them: fullscreen, closing, raising, and requests of one window. Views use
    /// `Document::windows()`, whose answers they can follow.
    pub fn windows(&self) -> Windows<'_> {
        Windows { context: self }
    }

    /// The cursor of the window the pointer is in, and whether the pointer is locked to it.
    pub fn cursor(&self) -> Cursor<'_> {
        Cursor { context: self }
    }

    /// The typing the window with the keyboard takes: where an input method composes, and whether a
    /// keyboard is wanted.
    pub fn text_input(&self) -> TextInput<'_> {
        TextInput { context: self }
    }

    pub(crate) fn layer_spaces(&self) -> be_lib_stable_hash::HashMap<WindowId, LayerSpace> {
        self.inner.windows.layer_spaces.borrow().clone()
    }

    pub(crate) fn take_layer_dismissals(&self) -> Vec<u64> {
        self.inner.windows.take_dismissals()
    }

    pub(crate) fn show_escaped(
        &self,
        escaped: Vec<EscapedOutput>,
        targets: Vec<(u64, WindowId, HostTransform)>,
    ) {
        self.inner.windows.set_escaped(escaped, targets);
    }

    /// The pixels per point `window` is drawn at.
    pub(crate) fn window_pixels_per_point(&self, window: WindowId) -> f32 {
        self.inner.windows.known_raster(window).unwrap_or_else(|| {
            let own = self.inner.windows.known_scale(window);
            own.unwrap_or_else(|| self.inner.scale.shared())
        })
    }

    /// The pixels per point `window` is laid out at, which apply already while a window with its
    /// own is laid out.
    pub(crate) fn layout_scale(&self, window: WindowId) -> f32 {
        let scale = &self.inner.scale;
        scale.window().unwrap_or_else(|| {
            let own = self.inner.windows.known_scale(window);
            own.unwrap_or_else(|| scale.shared())
        })
    }

    /// What lays out and paints `window`. Its own pixels per point apply while this is held.
    pub(crate) fn window_painter(&self, window: WindowId) -> WindowPainter {
        let own = self.inner.windows.known_scale(window);
        let outer = self.inner.scale.enter_window(own);
        let raster = self.window_pixels_per_point(window) / self.inner.scale.applied();
        let painter = self.painter();
        let state = PainterState {
            raster,
            ..painter.state()
        };
        WindowPainter {
            painter: Painter::resumed(self.clone(), state),
            outer,
        }
    }

    pub(crate) fn leave_window(&self, outer: Option<f32>) {
        self.inner.scale.enter_window(outer);
    }

    pub(crate) fn take_window_reports(&self, of: impl Fn(WindowId) -> bool) -> Vec<WindowReport> {
        self.inner.windows.take_reports(of)
    }

    pub(crate) fn windows_heard_focus(&self, window: WindowId, focused: bool) {
        self.inner.windows.hear_focus(window, focused);
    }

    pub(crate) fn set_keyboard_window(&self, window: WindowId) {
        self.inner.windows.keyboard_window.set(window);
    }

    /// The preferences the platform gives every document it shows, and the layers they come
    /// from. A view reads its own document's, which a document's own layers may change.
    pub fn preferences(&self) -> ContextPreferences<'_> {
        ContextPreferences { context: self }
    }

    pub fn touchscreen_attached(&self) -> bool {
        self.inner.touchscreen.get()
    }

    pub fn set_touchscreen_attached(&self, attached: bool) {
        self.inner.touchscreen.set(attached);
    }

    pub(crate) fn keyboard_trimmed(&self, window: WindowId, rect: Rect) -> Rect {
        self.inner.keyboard.borrow().trimmed(window, rect)
    }

    /// The software keyboard the context shows: whether it is enabled and attached, its share
    /// of the window and where it is, and what it types.
    pub fn software_keyboard(&self) -> SoftwareKeyboard<'_> {
        SoftwareKeyboard { context: self }
    }

    pub(crate) fn keyboard<R>(
        &self,
        change: impl FnOnce(&mut crate::software_keyboard::KeyboardState) -> R,
    ) -> R {
        change(&mut self.inner.keyboard.borrow_mut())
    }

    /// What the context simulates for development and tests: touch with the mouse, the
    /// inspector's input simulation, and another screen's size and density.
    pub fn simulation(&self) -> Simulation<'_> {
        Simulation { context: self }
    }

    fn paint_mouse_simulation(&self, viewport: Rect) {
        let scale = self.native_pixels_per_point() / self.pixels_per_point();
        let Some(mut simulation) = self.inner.simulation.input_simulation.borrow_mut().take()
        else {
            return;
        };
        if simulation.painting() {
            let icon = self.cursor().icon();
            self.scaled(scale, || {
                let painter = self
                    .painter()
                    .with_clip_rect(viewport.scaled(scale.recip()));
                let damage = simulation.paint(&painter, icon);
                self.report_damage(damage);
            });
        }
        *self.inner.simulation.input_simulation.borrow_mut() = Some(simulation);
    }

    pub fn set_waker(&self, waker: Waker) {
        *self.inner.waker.borrow_mut() = Some(waker);
        let inner = Rc::downgrade(&self.inner);
        ::beui_reactive::wake_with(move || {
            if let Some(inner) = inner.upgrade()
                && !inner.in_frame.get()
            {
                inner.wake();
            }
        });
    }

    /// Hands the frame about to be drawn what it shows: what `hand` writes wakes the program for
    /// no other frame, as a write within a frame does not, but where a document that frame does
    /// not draw reads it.
    pub fn prepare<R>(&self, hand: impl FnOnce() -> R) -> R {
        let framing = self.inner.in_frame.replace(true);
        let handed = hand();
        self.inner.in_frame.set(framing);
        handed
    }

    pub(crate) fn zone_waker(&self, zone: u64) -> impl Fn() + 'static {
        let inner = Rc::downgrade(&self.inner);
        move || {
            let Some(inner) = inner.upgrade() else {
                return;
            };
            if inner.in_frame.get() {
                inner.zones_woken_in_frame.borrow_mut().push(zone);
                return;
            }
            inner.wake();
        }
    }

    pub fn request_repaint(&self) {
        self.inner.repaint.set(true);
        self.request_repaint_after(Duration::ZERO);
    }

    pub fn request_repaint_after(&self, delay: Duration) {
        self.inner
            .repaint_after
            .set(self.inner.repaint_after.get().min(delay));
        self.inner.paint.note_delay(delay);
    }

    pub(crate) fn note_animating(&self) {
        self.inner.animating.set(true);
    }

    pub(crate) fn same(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.inner, &other.inner)
    }

    pub fn measure_paint(&self, paint: impl FnOnce()) -> Rect {
        self.push_paint_frame(None);
        paint();
        self.pop_paint_frame().bounds
    }

    pub(crate) fn verifying_paint(&self, verifying: bool) {
        self.inner.paint.verifying.set(verifying);
    }

    /// Whether what is painted now is painted only for the core to check it against what a frame
    /// kept, so a test counting paints leaves it out. Only the core knows, as it paints the check
    /// inside the frame.
    pub fn is_verifying_paint(&self) -> bool {
        self.inner.paint.verifying.get()
    }

    pub(crate) fn note_space_read(&self) {
        self.inner.paint.space_read.set(true);
    }

    pub(crate) fn swap_space_read(&self, read: bool) -> bool {
        self.inner.paint.space_read.replace(read)
    }

    pub(crate) fn enter_paint(&self, id: NodeId) {
        self.push_paint_frame(Some(id));
    }

    fn push_paint_frame(&self, id: Option<NodeId>) {
        let outer_delay = self.inner.repaint_after.replace(Duration::MAX);
        self.inner.paint.push_frame(id, outer_delay);
    }

    fn pop_paint_frame(&self) -> crate::paint_recorder::PaintFrame {
        let frame = self.inner.paint.pop_frame();
        let delay = self.inner.repaint_after.get();
        self.inner.repaint_after.set(frame.outer_delay.min(delay));
        frame
    }

    pub(crate) fn exit_paint(&self) -> Recorded {
        let frame = self.pop_paint_frame();
        Recorded {
            items: frame.items,
            deadline: (frame.delay < Duration::MAX).then(|| self.clock().now() + frame.delay),
            reads: false,
        }
    }

    pub(crate) fn paint_picture(&self, scope: &Option<Rc<Scope>>, display: &Rc<Display>, at: Vec2) {
        self.inner.paint.paint_picture(scope, display, at);
    }

    pub(crate) fn paint_child(&self, scope: &Option<Rc<Scope>>, id: NodeId, at: Vec2) {
        self.inner.paint.paint_child(scope, id, at);
    }

    /// Reports that the document painting `roots` moved what it showed in `moved.from` by
    /// `moved.by`, to be copied rather than painted again, and painted `damage` around it: what
    /// else is painted or damaged where it moved is painted again around the copy
    /// (`settle_moves`).
    pub(crate) fn report_move(&self, moved: Moved, roots: Vec<Rc<Display>>, damage: Region) {
        let reported = self.inner.paint.mark();
        for rect in damage.rects() {
            self.report_damage(*rect);
        }
        match self.drawing_window().is_main() {
            true => self.inner.paint.record_move(moved, roots, reported),
            false => self.report_damage(moved.to()),
        }
    }

    pub fn draw_into<R>(&self, window: WindowId, draw: impl FnOnce() -> R) -> R {
        let outer = self.inner.windows.drawing_into.replace(window);
        let drawn = draw();
        self.inner.windows.drawing_into.set(outer);
        drawn
    }

    pub(crate) fn drawing_window(&self) -> WindowId {
        self.inner.windows.drawing_into.get()
    }

    pub(crate) fn shows_window(&self, window: WindowId) -> bool {
        !window.is_main() || self.inner.windows.shows_main()
    }

    /// Settles the frame's moves (`PaintRecorder::settle`), reporting the damage of what is
    /// painted again: the one move copied, if any.
    fn settle_moves(&self, layers: &[Layer], pixels_per_point: f32) -> Option<Moved> {
        let settled = self.inner.paint.settle(layers, pixels_per_point);
        for rect in settled.damage {
            self.report_damage(rect);
        }
        settled.moved
    }

    fn unmove(&self, moves: usize) {
        for landed in self.inner.paint.unmove(moves) {
            self.report_damage(landed);
        }
    }

    pub fn report_damage(&self, rect: Rect) {
        if !rect.is_positive() {
            return;
        }
        match self.drawing_window().is_main() {
            true => self.inner.paint.damage.borrow_mut().push(rect),
            false => self
                .inner
                .windows
                .with_shown(self.drawing_window(), |shown| {
                    shown.damage = shown.damage.union(rect.into())
                }),
        }
    }

    pub(crate) fn show_painting(&self, painting: &[(Rc<Display>, Vec2)], within: Rect) {
        if !self.drawing_window().is_main() {
            self.inner
                .windows
                .with_shown(self.drawing_window(), |shown| {
                    shown.layers.extend(
                        painting
                            .iter()
                            .map(|(display, at)| Layer::Display(*at, Rc::clone(display))),
                    );
                });
            return;
        }
        self.inner.paint.show(painting, within);
    }

    pub fn set_aside<R>(&self, content: impl FnOnce() -> R) -> (R, Vec<Layer>) {
        let layers = self.inner.paint.layers.borrow().len();
        let result = content();
        let aside = self
            .inner
            .paint
            .layers
            .borrow_mut()
            .drain(layers..)
            .collect();
        (result, aside)
    }

    pub fn put_back(&self, layers: Vec<Layer>) {
        self.inner.paint.layers.borrow_mut().extend(layers);
    }

    /// The pixels per point that apply now, as the platform and what draws read them; views
    /// read the ones their document was shown at, `Document::pixels_per_point`.
    pub fn pixels_per_point(&self) -> f32 {
        self.inner.scale.applied()
    }

    pub fn set_pixels_per_point(&self, pixels_per_point: f32) {
        self.inner.scale.set_native(pixels_per_point);
        self.apply_pixels_per_point();
    }

    pub fn native_pixels_per_point(&self) -> f32 {
        self.inner.scale.native()
    }

    pub fn clipped<R>(&self, clip: Rect, content: impl FnOnce() -> R) -> R {
        let mark = self.inner.paint.mark();
        let result = self.inner.paint.grouping(mark.layers, content);
        self.unmove(mark.moves);
        self.inner.paint.group_since(mark.layers, Group::Clip(clip));
        self.inner
            .paint
            .change_damage_since(mark, |rect| rect.intersect(clip));
        result
    }

    /// Draws the window `zoom` times the size its display draws it at, so it holds as many fewer
    /// points. For a platform of one window: one with displays of its own scales those
    /// (beui-platform-drm's `DisplayControl::set_zoom`), and a window on another display with them.
    pub fn set_zoom_factor(&self, zoom: f32) {
        if self.inner.scale.set_zoom(zoom) {
            self.request_repaint();
        }
    }

    fn apply_pixels_per_point(&self) {
        let window = self.inner.input.borrow().pointer.window;
        let before = self.window_pixels_per_point(window);
        self.inner
            .scale
            .apply(self.inner.simulation.pixels_per_point());
        let after = self.window_pixels_per_point(window);
        if before != after {
            let rescaled = self.inner.input.borrow().scaled(before / after);
            *self.inner.input.borrow_mut() = rescaled;
        }
    }

    pub fn with_input<R>(
        &self,
        input: impl FnOnce(&InputState) -> InputState,
        content: impl FnOnce() -> R,
    ) -> R {
        let given = input(&self.inner.input.borrow());
        let held = self.inner.input.replace(given);
        let result = content();
        self.inner.input.replace(held);
        result
    }

    pub fn scaled<R>(&self, scale: f32, content: impl FnOnce() -> R) -> R {
        if scale == 1.0 {
            return content();
        }
        let pixels_per_point = self.inner.scale.scale_by(scale);
        let input = self
            .inner
            .input
            .replace_with(|input| input.scaled(scale.recip()));
        let mark = self.inner.paint.mark();
        let fragments = self.inner.accessibility.fragments.borrow().len();
        let ime = self.inner.windows.window.borrow_mut().requests.ime.take();
        let result = self.inner.paint.grouping(mark.layers, content);
        self.unmove(mark.moves);
        let scaled_ime = std::mem::replace(
            &mut self.inner.windows.window.borrow_mut().requests.ime,
            ime,
        );
        if let Some(area) = scaled_ime {
            self.inner.windows.window.borrow_mut().requests.ime = Some(ImeArea {
                rect: area.rect.scaled(scale),
                cursor: area.cursor.scaled(scale),
                ..area
            });
        }
        self.inner.input.replace(input);
        self.inner.scale.restore(pixels_per_point);
        self.inner.paint.group_since(
            mark.layers,
            Group::Transform {
                offset: Vec2::ZERO,
                scale,
            },
        );
        self.inner
            .paint
            .change_damage_since(mark, |rect| with_edge(rect.scaled(scale), scale));
        for fragment in self
            .inner
            .accessibility
            .fragments
            .borrow_mut()
            .iter_mut()
            .skip(fragments)
        {
            fragment.scale(scale);
        }
        result
    }

    /// Counts the times its fonts changed: what was laid out with others is laid out again.
    pub fn fonts_generation(&self) -> u64 {
        self.inner.fonts.borrow_mut().generation()
    }

    pub fn layout(&self, text: &str, font: FontId, layout: TextLayout) -> Galley {
        self.layout_runs(&[TextRun::new(text, font)], layout, self.pixels_per_point())
    }

    pub(crate) fn layout_runs(&self, runs: &[TextRun], layout: TextLayout, scale: f32) -> Galley {
        self.inner
            .fonts
            .borrow_mut()
            .layout_runs(runs, layout, scale)
    }

    pub fn rastered(&self, galley: &Galley, raster: f32) -> Galley {
        self.inner.fonts.borrow_mut().rastered(galley, raster)
    }

    pub fn push(&self, shape: Shape) {
        self.push_in(&None, shape);
    }

    pub(crate) fn push_in(&self, scope: &Option<Rc<Scope>>, shape: Shape) {
        self.inner.paint.push_in(scope, shape);
    }

    pub fn apply_filter(&self, filter: Filter) {
        if filter.changes_nothing() || !filter.region.is_positive() {
            return;
        }
        self.inner.paint.apply_filter(filter);
    }
}

pub fn shape_clip(shape: &mut Shape) -> &mut Rect {
    match shape {
        Shape::Rect { clip, .. }
        | Shape::Text { clip, .. }
        | Shape::Line { clip, .. }
        | Shape::Image { clip, .. }
        | Shape::Punch { clip, .. }
        | Shape::Drawing { clip, .. }
        | Shape::Path { clip, .. } => clip,
    }
}

pub fn scale_shape(shape: &mut Shape, scale: f32) {
    match shape {
        Shape::Rect {
            rect,
            corner_radius,
            stroke_width,
            rotation,
            clip,
            ..
        } => {
            *rect = rect.scaled(scale);
            *corner_radius = corner_radius.scaled(scale);
            *stroke_width *= scale;
            *rotation = rotation.scaled(scale);
            *clip = clip.scaled(scale);
        }
        Shape::Text {
            origin,
            scale: held,
            rotation,
            clip,
            ..
        } => {
            *origin = pos2(origin.x * scale, origin.y * scale);
            *held *= scale;
            *rotation = rotation.scaled(scale);
            *clip = clip.scaled(scale);
        }
        Shape::Line {
            from,
            to,
            width,
            clip,
            ..
        } => {
            *from = pos2(from.x * scale, from.y * scale);
            *to = pos2(to.x * scale, to.y * scale);
            *width *= scale;
            *clip = clip.scaled(scale);
        }
        Shape::Image {
            rect,
            corner_radius,
            rotation,
            clip,
            ..
        }
        | Shape::Punch {
            rect,
            corner_radius,
            rotation,
            clip,
        } => {
            *rect = rect.scaled(scale);
            *corner_radius *= scale;
            *rotation = rotation.scaled(scale);
            *clip = clip.scaled(scale);
        }
        Shape::Drawing { rect, clip, .. } => {
            *rect = rect.scaled(scale);
            *clip = clip.scaled(scale);
        }
        Shape::Path {
            scale: held,
            offset,
            rotation,
            clip,
            ..
        } => {
            *held *= scale;
            *offset *= scale;
            *rotation = rotation.scaled(scale);
            *clip = clip.scaled(scale);
        }
    }
}

/// The software keyboard a context shows (`Context::software_keyboard`).
pub struct SoftwareKeyboard<'a> {
    context: &'a Context,
}

impl SoftwareKeyboard<'_> {
    /// Lets the context show beui's software keyboard where the platform has none of its own.
    pub fn enable(&self) {
        self.context.inner.keyboard.borrow_mut().enable();
    }

    /// Whether beui's software keyboard may show.
    pub fn enabled(&self) -> bool {
        self.context.inner.keyboard.borrow().enabled()
    }

    /// Whether a hardware keyboard is attached, so the software one stays closed.
    pub fn attached(&self) -> bool {
        self.context.inner.keyboard.borrow().attached()
    }

    /// Says whether a hardware keyboard is attached.
    pub fn set_attached(&self, attached: bool) {
        self.context
            .inner
            .keyboard
            .borrow_mut()
            .set_attached(attached);
    }

    /// The share of the window's height the keyboard covers when open.
    pub fn share(&self) -> f32 {
        self.context.inner.keyboard.borrow().share()
    }

    /// Sets the share of the window's height the keyboard covers, asking for a frame when it
    /// changes.
    pub fn set_share(&self, share: f32) {
        if self.context.inner.keyboard.borrow_mut().set_share(share) {
            self.context.request_repaint();
        }
    }

    /// Opens the keyboard, or closes it if open, asking for a frame.
    pub fn toggle(&self) {
        self.context.inner.keyboard.borrow_mut().toggle();
        self.context.request_repaint();
    }

    /// Closes the keyboard, asking for a frame.
    pub fn close(&self) {
        self.context.inner.keyboard.borrow_mut().close();
        self.context.request_repaint();
    }

    /// Where the keyboard shows, while it is open.
    pub fn rect(&self) -> Option<Rect> {
        self.context.inner.keyboard.borrow().rect()
    }

    /// Opens or closes the keyboard for what the frame edits (`TextInput::set_ime_area`), as the
    /// document shown next does: for a program that lays its windows out before it shows the
    /// document the keyboard is in, and gives them the `room` it leaves in the same frame.
    pub fn follow(&self) {
        let area = self.context.text_input().ime_area();
        let stays = self.context.windows().keyboard_stays();
        self.context.keyboard(|state| state.follow(area, stays));
    }

    /// What the keyboard, showing in `document`'s windows, leaves of `window`, whose content
    /// fills `rect`.
    pub fn room(&self, document: &crate::document::Document, window: WindowId, rect: Rect) -> Rect {
        self.context
            .keyboard(|state| state.room(document, self.context, window, rect))
    }

    /// Who hears `input`, one of the platform's in `window`'s points, by where the keyboard shows:
    /// asked once of each, in order, before a program may take it (`Program::input`).
    pub fn route(
        &self,
        window: WindowId,
        input: &beui_types::Input,
    ) -> crate::software_keyboard::Route {
        self.context
            .inner
            .keyboard
            .borrow_mut()
            .route(window, input)
    }

    /// Types `events` as the keyboard's keys do, asking for a frame.
    pub fn type_events(&self, events: impl IntoIterator<Item = beui_types::Input>) {
        self.context.inner.keyboard.borrow_mut().type_events(events);
        self.context.request_repaint();
    }
}
