use std::error::Error;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use be_lib_stable_hash::HashMap;

use crate::renderer::{Capture, Load, Loaded, Renderer, Rendering};
use be_lib_window_system::app::{
    AccessibilityRequest, App, AppWindow, Frame, Lifecycle, MainWindow, SafeArea, Setup, Waker,
};
use be_lib_window_system::clipboard::{ClipboardRead, PasteAnswer, PasteRequest};
use be_lib_window_system::display::Displays;
use be_lib_window_system::file_picker::{FilePickAnswer, FilePickId};
use be_lib_window_system::file_saver::{FileSaveAnswer, FileSaveId};
use be_lib_window_system::links;
use be_lib_window_system::platform::{PlatformHandle, Surface};
use be_lib_window_system::top_level::TopLevels;
use be_lib_window_system::window::{Readiness, WindowState};
use beui_core::context::Context;
use beui_core::frame_output::{FrameOutput, WindowOutput};
use beui_core::program::{FrameTiming, Program, next_batch};
use beui_types::ClipItem;
use beui_types::Color32;
use beui_types::Event;
use beui_types::FilePick;
use beui_types::FileSave;
use beui_types::Input;
use beui_types::clipboard::formats;
use beui_types::{Pos2, Rect, Sides, Vec2};
use beui_types::{WindowId, WindowPlacement, WindowReport, WindowRequest};

pub mod environment;
mod frame_threads;
mod intake;
mod layer;
mod missed;
pub mod renderer;
mod tasks;

use intake::{Drain, Intake};
pub use intake::{Incoming, Place, Units};
pub use layer::{Above, Below, Layer, LayerFrame, LayerView, Shown};

type Answered = (FilePickId, FilePick);
type Saved = (FileSaveId, FileSave);

/// How a window the program opened beside the main one is drawn.
struct Beside {
    window: WindowId,
    /// The scale it was last reported at.
    scale: Option<f32>,
    /// What draws it, on the main window's device (`Renderer::beside`), once the platform has
    /// its surface.
    renderer: Option<Box<dyn Renderer>>,
    background: Color32,
    unpresented: bool,
    /// How often its display refreshes, once reported.
    refresh: Option<Duration>,
    /// How often its keyboard was asked for or sent away (`WindowRequests::keyboard_toggles`).
    keyboard_toggles: u32,
}

struct Exited;

impl Program for Exited {
    fn update(&mut self, _context: &Context, _rect: beui_types::Rect) {}
}

pub struct Runner {
    /// What loads the renderer once the platform has a window (`Runner::load`).
    load: Option<Load>,
    /// The renderer while it loads, after `resumed`.
    loading: Option<Loading>,
    /// Names the lease of the surface a leased renderer attaches to next.
    attaching: Option<renderer::Attaching>,
    /// What the main window draws into, from `resumed` until `suspended`.
    surface: Option<Surface>,
    /// Whether what it drew into went away and nothing came in its place yet.
    suspended: bool,
    /// The id the system knows the program by, if it has one.
    app_id: Option<String>,
    /// How each window beside the main one is drawn, in `windows`' order.
    beside: Vec<Beside>,
    /// The windows the platform shows: the main window first, then each the program opened at a
    /// placement the platform gave it (`Displays` and `TopLevels` in its `Setup`).
    windows: Vec<AppWindow>,
    /// How often the program's keyboard was asked for or sent away, and the main window's.
    keyboard_toggles: (u32, u32),
    /// How far the main window's edges are covered, in pixels.
    covered: SafeArea,
    program: Box<dyn Program>,
    layers: Vec<Box<dyn Layer>>,
    shown: Option<Shown>,
    context: Context,
    rendering: Option<Rendering>,
    waker: Option<Waker>,
    tasks: std::rc::Rc<tasks::Tasks>,
    events: Vec<Event>,
    /// Input that ends something, kept from frames that could not run for want
    /// of a surface, for the next frame that can. Not counted by `has_events`, so
    /// a platform does not spin while it waits for the surface.
    held: Vec<Incoming>,
    held_events: Vec<Event>,
    intake: Intake,
    picks: (Sender<Answered>, Receiver<Answered>),
    saves: (Sender<Saved>, Receiver<Saved>),
    pastes: (Sender<ClipItem>, Receiver<ClipItem>),
    typed_pastes: (Sender<ClipItem>, Receiver<ClipItem>),
    clipboard_reads: Vec<(Receiver<ClipItem>, ClipboardRead)>,
    /// The program's clipboard reads a driver holds (`drive pastes hold`), asked of the
    /// platform once it lets them go.
    held_reads: Vec<ClipboardRead>,
    keyboard_chosen: bool,
    /// The windows whose accessibility tree an assistive technology listens to.
    publishing_accessibility: Vec<WindowId>,
    unpresented: bool,
    occluded: bool,
    /// Whether the window was ever anything to see (`Readiness`): from then on it is presented.
    revealed: bool,
    closing: bool,
    background: Color32,
    native: f32,
    /// How often the main window's display refreshes, once reported.
    refresh: Option<Duration>,
    /// The time its last frame showed, which no later one shows a time before.
    last: Option<Instant>,
    missed: missed::Missed,
    /// How its last frame went, which the program hears as the next begins (`Program::framed`).
    timed: Option<FrameTiming>,
    /// How the last one that presented went, until the platform is told of it.
    worked: Option<FrameTiming>,
    threads: frame_threads::FrameThreads,
    last_physical: Option<Vec2>,
    platform_keyboard: Option<bool>,
    keyboard_attached: Option<bool>,
    output: Option<FrameOutput>,
    exited: bool,
    /// When it exits whatever the program does, once the system stopped it.
    stops_at: Option<Instant>,
    failure: Option<String>,
}

fn type_pastes(
    pastes: &Receiver<ClipItem>,
    held: beui_types::Modifiers,
    incoming: &mut Vec<Incoming>,
) {
    while let Ok(pasted) = pastes.try_recv() {
        if let Some(text) = pasted.as_text() {
            let mut typed = Vec::new();
            beui_types::input::typing::typed(&text, held, &mut typed);
            incoming.extend(typed.into_iter().map(Incoming::from));
        }
    }
}

/// The main window as it opens, with nothing to show before the program's first frame says
/// otherwise (`Readiness`).
fn unseen_window(size: Vec2) -> AppWindow {
    let mut window = AppWindow::new(WindowId::MAIN, WindowPlacement::AtPointer, size);
    window.state.appearance.readiness = Readiness::Nothing;
    window
}

impl Runner {
    /// The `App` a platform runs `program` as, its main window as `MainWindow::default()` asks.
    pub fn new(context: Context, program: Box<dyn Program>) -> Self {
        context
            .windows()
            .set_window_hosting(beui_core::window::WindowHosting::None);
        let main_window = MainWindow::default();
        Self {
            program,
            layers: Vec::new(),
            shown: None,
            context,
            rendering: None,
            load: None,
            loading: None,
            attaching: None,
            surface: None,
            suspended: false,
            app_id: main_window.app_id,
            windows: vec![unseen_window(main_window.size)],
            beside: Vec::new(),
            keyboard_toggles: (0, 0),
            covered: SafeArea::default(),
            waker: None,
            tasks: tasks::Tasks::install(),
            events: Vec::new(),
            held: Vec::new(),
            held_events: Vec::new(),
            intake: Intake::default(),
            picks: mpsc::channel(),
            saves: mpsc::channel(),
            pastes: mpsc::channel(),
            typed_pastes: mpsc::channel(),
            clipboard_reads: Vec::new(),
            held_reads: Vec::new(),
            keyboard_chosen: false,
            publishing_accessibility: Vec::new(),
            unpresented: false,
            occluded: false,
            revealed: false,
            closing: false,
            background: Color32::BLACK,
            native: 1.0,
            refresh: None,
            last: None,
            missed: missed::Missed::default(),
            timed: None,
            worked: None,
            threads: frame_threads::FrameThreads::default(),
            last_physical: None,
            platform_keyboard: None,
            keyboard_attached: None,
            output: None,
            exited: false,
            stops_at: None,
            failure: None,
        }
    }

    /// How the platform opens the program's main window.
    pub fn main_window(mut self, main_window: MainWindow) -> Self {
        self.app_id = main_window.app_id;
        self.windows[0] = unseen_window(main_window.size);
        self
    }

    /// The layers between the program and its platform, the platform's side first.
    pub fn layers(mut self, layers: Vec<Box<dyn Layer>>) -> Self {
        self.layers = layers;
        for layer in &mut self.layers {
            layer.attach(&self.context);
        }
        self
    }

    /// What loads its renderer on the window the platform hands it (`App::resumed`).
    pub fn load(mut self, load: Load) -> Self {
        self.load = Some(load);
        self
    }

    pub fn context(&self) -> &Context {
        &self.context
    }

    pub fn program(&self) -> &dyn Program {
        &*self.program
    }

    pub fn program_mut(&mut self) -> &mut dyn Program {
        &mut *self.program
    }

    pub fn start(&mut self, loaded: Loaded, mut setup: Setup) -> Result<(), Box<dyn Error>> {
        let rendering = Rendering::new(&self.context, loaded);
        rendering.provide(&mut setup);
        setup.provide(self.context.clone());
        // A platform with displays opens a window of its own for each the program places on
        // one, as DRM does, and one that opens top-level windows each placed as one, as Android
        // does: any other is an overlay in its window.
        let top_level = setup.get::<TopLevels>();
        let windows = self.context.windows();
        if (setup.get::<Displays>().is_some() || top_level.is_some()) && !windows.opens_windows() {
            windows.set_window_hosting(beui_core::window::WindowHosting::Placed);
        }
        if top_level.is_some() {
            windows.set_top_level(TopLevels::placement());
        }
        self.rendering = Some(rendering);
        self.waker = Some(setup.waker.clone());
        self.context.set_waker(setup.waker.clone());
        self.tasks.wake_with(setup.waker.clone());
        self.program.setup(&setup);
        for layer in &mut self.layers {
            layer.setup(&setup);
        }
        Ok(())
    }

    pub fn started(&self) -> bool {
        self.rendering.is_some()
    }

    pub fn rendering(&mut self) -> Option<&mut Rendering> {
        self.rendering.as_mut()
    }

    pub fn push(&mut self, input: impl Into<Incoming>) {
        self.intake.incoming.push(input.into());
    }

    pub fn modifiers(&self) -> beui_types::Modifiers {
        self.intake.modifiers()
    }

    pub fn has_events(&self) -> bool {
        !self.events.is_empty()
            || !self.intake.incoming.is_empty()
            || self.windows.iter().any(|window| window.reports.pending())
    }

    /// An occluded window still runs every frame (layout, paint, accessibility, a
    /// driver), but each frame's output goes to `Renderer::note` instead of
    /// `prepare`, and nothing is presented. The headless platform is always occluded.
    pub fn set_occluded(&mut self, occluded: bool) {
        self.occluded = occluded;
    }

    /// The windows the platform shows: the main window first (`App::windows`).
    pub fn windows(&self) -> &[AppWindow] {
        &self.windows
    }

    pub fn shown_window(&self, window: WindowId) -> Option<&WindowOutput> {
        match &self.shown {
            Some(shown) => shown.window(window),
            None => self.output.as_ref()?.window(window),
        }
    }

    pub fn take_output(&mut self) -> Option<FrameOutput> {
        self.output.take()
    }

    /// The platform's adapter asks for `window`'s tree, as a program starts to read it: the next
    /// frame answers with all of it, and each after with what changed, until
    /// `accessibility_deactivated`. An adapter takes no changes to a tree it has yet to be given.
    pub fn accessibility_requested(&mut self, window: WindowId) {
        self.accessibility_deactivated(window);
        self.publishing_accessibility.push(window);
        match window.is_main() {
            true => self.context.accessibility().reset(),
            false => self.context.accessibility().describe_whole(window),
        }
        self.context.request_repaint();
    }

    pub fn accessibility_deactivated(&mut self, window: WindowId) {
        self.publishing_accessibility
            .retain(|listened| *listened != window);
    }

    pub fn accessibility_action(&mut self, request: accesskit::ActionRequest) {
        self.context.accessibility().action(request);
    }

    pub fn output(&self) -> Option<&FrameOutput> {
        self.output.as_ref()
    }

    /// For a window closed from outside: asks the program's `close_requested`, and
    /// exits only if it agrees.
    pub fn os_close(&mut self) -> bool {
        let accepted = self
            .contain(|runner| runner.program.close_requested())
            .unwrap_or(true);
        if accepted {
            self.exit();
        }
        accepted
    }

    /// The system stops the program: it exits at once, or within `left` where the program closes
    /// itself (`Program::stopped`).
    pub fn stopped(&mut self, left: Duration) {
        if self.exited || self.stops_at.is_some() {
            return;
        }
        let closes_itself = self.contain(|runner| runner.program.stopped(left));
        match closes_itself {
            Some(true) => {
                self.stops_at = Some(self.context.clock().frame_time() + left);
                self.context.request_repaint();
            }
            _ => self.exit(),
        }
    }

    pub fn lifecycle(&mut self, change: be_lib_window_system::app::Lifecycle) {
        if !self.exited {
            for window in self.windows.iter().map(|window| window.id) {
                for input in change.lets_go() {
                    let let_go = Incoming::from(input).in_window(window);
                    self.intake.incoming.push(let_go);
                }
            }
            if matches!(change, Lifecycle::Background { .. }) {
                self.worked = None;
                self.threads.rest(&self.context);
            }
            self.contain(|runner| runner.program.lifecycle(change));
        }
    }

    /// Runs `Program::exiting` and drops the program while the GPU and displays still
    /// exist. A panic in the program (here or in `update`) is caught and kept as
    /// `failure` rather than unwinding through the platform's event loop.
    pub fn exit(&mut self) {
        if !self.exited {
            self.exited = true;
            let (program, failed) = (&mut self.program, self.failure.is_some());
            if let Err(payload) = catch_unwind(AssertUnwindSafe(|| program.exiting(failed))) {
                self.failure.get_or_insert_with(|| {
                    format!("while exiting: {}", be_wasm_panic::message(&*payload))
                });
            }
            self.program = Box::new(Exited);
        }
    }

    pub fn exited(&self) -> bool {
        self.exited
    }

    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    pub fn outcome(&mut self) -> Result<(), String> {
        self.exit();
        match self.failure.take() {
            Some(failure) => Err(format!("the program stopped after a panic: {failure}")),
            None => Ok(()),
        }
    }

    pub fn frame(&mut self, platform: &mut dyn PlatformHandle) -> Option<Frame> {
        if self.exited {
            return None;
        }
        self.contain(|runner| runner.run_frame(platform)).flatten()
    }

    fn contain<R>(&mut self, act: impl FnOnce(&mut Self) -> R) -> Option<R> {
        match catch_unwind(AssertUnwindSafe(|| act(self))) {
            Ok(done) => Some(done),
            Err(payload) => {
                self.failure
                    .get_or_insert_with(|| be_wasm_panic::message(&*payload));
                self.exit();
                None
            }
        }
    }

    /// `contain`, for what the platform calls that fails with an error: a panic is one too.
    fn contain_error(
        &mut self,
        act: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        self.contain(act)
            .unwrap_or_else(|| Err(self.failure.clone().unwrap_or_default()))
    }

    fn run_frame(&mut self, platform: &mut dyn PlatformHandle) -> Option<Frame> {
        if self.layers.iter().any(|layer| layer.holds_frames()) {
            return None;
        }
        if let Some(timed) = self.timed.take() {
            self.program.framed(&timed);
        }
        let mut below = services(&mut self.layers, platform);
        self.threads
            .framed(&self.context, self.worked.take(), &mut below);
        let started = std::time::Instant::now();
        self.tasks.poll_woken();
        let rendering = self.rendering.as_mut()?;
        if self
            .layers
            .iter_mut()
            .fold(false, |asked, layer| layer.take_device_loss() || asked)
        {
            let lost = rendering.lose_device();
            for layer in &mut self.layers {
                layer.device_lost(lost);
            }
        }
        match rendering.recover() {
            Ok(false) => {}
            Ok(true) => {
                // The others drew on the device that was lost.
                for beside in &mut self.beside {
                    beside.renderer = None;
                }
                if let Some(waker) = &self.waker {
                    let mut setup = Setup::new(waker.clone());
                    rendering.provide(&mut setup);
                    setup.provide(self.context.clone());
                    self.program.renderer_replaced(&setup);
                    for layer in &mut self.layers {
                        layer.setup(&setup);
                    }
                }
            }
            Err(error) => panic!("beui: the GPU was lost and could not be reopened: {error}"),
        }
        while let Ok(pasted) = self.pastes.1.try_recv() {
            self.intake.incoming.push(Input::Paste(pasted).into());
        }
        let held = self.intake.modifiers();
        type_pastes(&self.typed_pastes.1, held, &mut self.intake.incoming);
        for (pasted, read) in std::mem::take(&mut self.clipboard_reads) {
            match pasted.try_recv() {
                Ok(item) => read.answer(Some(item).filter(|item| !item.data.is_empty())),
                Err(mpsc::TryRecvError::Disconnected) => read.answer(None),
                Err(mpsc::TryRecvError::Empty) => self.clipboard_reads.push((pasted, read)),
            }
        }
        if !std::mem::replace(&mut self.keyboard_chosen, true)
            && !services(&mut self.layers, platform).shows_keyboard()
        {
            self.context.software_keyboard().enable();
        }
        let share_sheet = services(&mut self.layers, platform).has_share_sheet();
        self.context.requests().set_share_sheet(share_sheet);
        take_window_reports(
            &self.windows,
            &mut self.beside,
            self.native,
            &mut self.intake.incoming,
        );
        if let Some(fullscreen) = self.windows[0].reports.take_fullscreen() {
            self.context.windows().fullscreen_changed(fullscreen);
        }
        if let Some((width, height)) = self.windows[0].reports.take_size() {
            rendering.resize(width, height);
        }
        if let Some(scale) = self.windows[0].reports.take_scale() {
            self.native = scale;
        }
        if let Some(covered) = self.windows[0].reports.take_covered() {
            self.covered = covered;
        }
        if let Some(interval) = self.windows[0].reports.take_refresh() {
            self.refresh = Some(interval);
        }
        // One frame draws every window, so the fastest display paces them all.
        let refreshes = self.beside.iter().map(|beside| beside.refresh);
        if let Some(interval) = refreshes.chain([self.refresh]).flatten().min() {
            self.context.pacing().set_refresh_interval(Some(interval));
        }
        if let Some(attached) = self.windows[0].reports.take_keyboard() {
            self.platform_keyboard = Some(attached);
        }
        if let Some(attached) = self.windows[0].reports.take_touchscreen() {
            self.context.set_touchscreen_attached(attached);
        }
        if let Some(preferences) = self.windows[0].reports.take_system_preferences() {
            self.context.preferences().set_layer(
                beui_types::preferences::PreferenceSource::System,
                preferences,
            );
        }
        if let Some(seconds) = self.windows[0].reports.take_utc_offset() {
            beui_core::timer::set_utc_offset(seconds);
        }
        let refreshed = self.windows[0].reports.take_refreshed();
        if let Some(at) = self.windows[0].reports.take_shown() {
            self.context.pacing().note_shown(at);
        }
        let pixels_per_point = self.native;
        let visible = rendering.physical().filter(|_| !self.suspended);
        // The main window's frame goes on unseen for the others, in the size it last had.
        let others = self.windows.iter().skip(1);
        let others = others.filter(|window| platform.surface(window.id).is_some());
        let others = others.count() > 0;
        let paced = match (visible, self.last_physical) {
            (Some(_), _) | (None, Some(_)) => self
                .layers
                .iter_mut()
                .fold(None, |paced, layer| paced.or(layer.pace())),
            (None, None) => None,
        };
        let Some(physical) = visible.or(self.last_physical.filter(|_| others || paced.is_some()))
        else {
            self.events.retain(intake::event_ends_something);
            self.held_events.append(&mut self.events);
            self.intake.incoming.retain(intake::ends_something);
            self.held.append(&mut self.intake.incoming);
            return None;
        };
        self.last_physical = Some(physical);
        if !self.held.is_empty() {
            self.intake
                .incoming
                .splice(0..0, std::mem::take(&mut self.held));
        }
        if !self.held_events.is_empty() {
            self.events
                .splice(0..0, std::mem::take(&mut self.held_events));
        }
        self.context.set_pixels_per_point(pixels_per_point);
        let scale = self.context.pixels_per_point();
        rendering.set_vsync(paced.is_none());
        let refresh_at = refreshed.map(|refreshed| refreshed.at);
        let began = refresh_at.unwrap_or(started);
        self.context.pacing().set_next_present(paced.or_else(|| {
            self.context
                .pacing()
                .refresh_interval()
                .map(|interval| began + interval)
        }));
        let mut now = match paced.or(refresh_at) {
            Some(at) if !self.context.clock().stopped() => {
                self.last.map_or(at, |last| at.max(last))
            }
            _ => self.context.clock().frame_time(),
        };
        self.last = (!self.context.clock().stopped()).then_some(now);
        for layer in &mut self.layers {
            now = layer.now(now);
        }
        let view = LayerView {
            platform: physical,
            pixels_per_point: scale,
            now,
        };
        let mut incoming = std::mem::take(&mut self.intake.incoming);
        Visit {
            layers: &mut self.layers,
            platform: &mut *platform,
            context: &self.context,
            program: &mut *self.program,
            view,
            started,
            closing: &mut self.closing,
        }
        .upward(|layer, frame| layer.input(&mut incoming, frame));
        self.intake.incoming = incoming;
        while let Ok((id, pick)) = self.picks.1.try_recv() {
            self.context.requests().file_picked(id, pick);
        }
        while let Ok((id, save)) = self.saves.1.try_recv() {
            self.context.requests().file_saved(id, save);
        }
        let attached = self
            .layers
            .iter()
            .rev()
            .find_map(|layer| layer.keyboard_attached())
            .or(self.platform_keyboard);
        if attached != self.keyboard_attached {
            self.keyboard_attached = attached;
            self.context
                .software_keyboard()
                .set_attached(attached.unwrap_or(true));
        }
        self.missed.takes(&self.intake.incoming);
        self.intake.drain(
            &mut Drain {
                pixels_per_point: scale,
                native_pixels_per_point: self.native,
                touch_emulation: self.context.simulation().touch_emulation(),
                window_size: &|window| {
                    self.context
                        .windows()
                        .size(window)
                        .or((window == WindowId::MAIN).then_some(physical / scale))
                },
                layer_target: &|layer| self.context.windows().layer_target(layer),
                route: &|window, input| self.context.software_keyboard().route(window, input),
                take: &mut |taken| match taken {
                    intake::Taken::Input(window, input, scale, time) => {
                        self.program.input(window, input, scale, time)
                    }
                    intake::Taken::Files(window, drag) => self.program.file_drag(window, drag),
                    intake::Taken::Opened(opened) => self.program.opened(opened),
                },
            },
            &mut self.events,
        );
        for report in self.intake.reports.drain(..) {
            if let WindowReport::Closed(closed) = report {
                self.windows
                    .retain(|window| window.id.is_main() || window.id != closed);
                self.beside.retain(|beside| beside.window != closed);
                self.publishing_accessibility
                    .retain(|window| *window != closed);
            }
            self.context.windows().report(report);
        }
        let (screen, safe_area) = match self.context.windows().opens_windows() {
            true => (
                self.context
                    .windows()
                    .size(WindowId::MAIN)
                    .unwrap_or(physical / scale),
                SafeArea::default(),
            ),
            false => {
                let screen = physical / scale;
                self.context.windows().report(WindowReport::Resized {
                    window: WindowId::MAIN,
                    size: screen,
                });
                (screen, self.covered)
            }
        };
        let events = next_batch(&mut self.events);
        let sought = self.layers.iter().any(|layer| layer.wants_sight());
        let seen = (!self.occluded && visible.is_some()) || sought;
        let others_seen = (!self.occluded && others) || sought;
        self.context.pacing().set_seen(seen || others_seen);
        self.context.windows().set_safe_area(Sides::new(
            safe_area.left / scale,
            safe_area.top / scale,
            safe_area.right / scale,
            safe_area.bottom / scale,
        ));
        (self.context.windows()).set_keyboard_takes(safe_area.keyboard / scale);
        let program = &mut self.program;
        let mut output = self.context.run_with(events, view.now, |context| {
            program.update(context, Rect::from_min_size(Pos2::ZERO, screen));
        });
        // Where the platform has no cursors of its own, each window shows its icon as beui draws
        // it, at the window's scale.
        if !services(&mut self.layers, platform).has_system_cursors() {
            for window in &mut output.windows {
                if window.window.cursor_image.is_none() {
                    window.window.cursor_image =
                        rendering.cursor(window.window.requests.cursor, window.pixels_per_point);
                }
            }
        }
        self.intake.every_sample = output
            .windows
            .iter()
            .filter(|window| window.window.requests.every_sample)
            .map(|window| window.id)
            .collect();
        // Where the platform shows no window beside the main one, its tree is all there is: what a
        // layer shows the program's windows in, as Space does, is in it.
        let placed =
            self.context.windows().window_hosting() == beui_core::window::WindowHosting::Placed;
        for window in &self.publishing_accessibility {
            let Some(shown) = output.window(*window) else {
                continue;
            };
            let title = shown.window.appearance.title.as_deref().unwrap_or_default();
            services(&mut self.layers, platform).publish_accessibility(
                *window,
                &mut || match placed {
                    true => output.window_accessibility_tree(*window, title, shown.size),
                    false => output.accessibility_tree(title, screen),
                },
            );
        }

        let mut below = services(&mut self.layers, platform);
        if let Some(clip) = &output.copied {
            below.copy(clip.clone());
        }
        if let Some(clip) = output.shared.take()
            && below.has_share_sheet()
        {
            below.share(clip);
        }
        for link in std::mem::take(&mut output.links) {
            let opened = links::check(&link.url).and_then(|()| below.open_link(&link.url));
            link.answer(opened);
        }
        // Asked of the platform once a driver no longer holds them (`drive pastes hold`).
        self.held_reads.append(&mut output.clipboard_reads);
        if !self.context.drive().pastes_held() {
            for read in std::mem::take(&mut self.held_reads) {
                let (sender, pasted) = mpsc::channel();
                below.paste(&read.formats, PasteAnswer::new(sender, self.waker.clone()));
                self.clipboard_reads.push((pasted, read));
            }
        }
        for request in std::mem::take(&mut output.file_picks) {
            let answer = FilePickAnswer::new(request.id, self.picks.0.clone(), self.waker.clone());
            below.pick_file(request, answer);
        }
        for request in std::mem::take(&mut output.file_saves) {
            let answer = FileSaveAnswer::new(request.id, self.saves.0.clone(), self.waker.clone());
            below.save_file(request, answer);
        }
        self.intake
            .incoming
            .extend(output.typed.drain(..).map(Incoming::from));
        if output.paste == Some(PasteRequest::Typed) {
            let answer = PasteAnswer::new(self.typed_pastes.0.clone(), self.waker.clone());
            below.paste(&[formats::TEXT.to_owned()], answer);
            let held = self.intake.modifiers();
            type_pastes(&self.typed_pastes.1, held, &mut self.intake.incoming);
        }
        let delivered = matches!(output.paste, Some(PasteRequest::Shortcut { .. }))
            && below.delivers_paste_shortcut();
        let wanted = match output.paste {
            Some(PasteRequest::Shortcut { plain: true }) => output
                .main()
                .window
                .requests
                .pastes
                .iter()
                .filter(|format| *format == formats::TEXT)
                .cloned()
                .collect(),
            Some(PasteRequest::Asked | PasteRequest::Shortcut { .. }) => {
                output.main().window.requests.pastes.clone()
            }
            Some(PasteRequest::Typed) | None => Vec::new(),
        };
        if !delivered && !wanted.is_empty() {
            let answer = PasteAnswer::new(self.pastes.0.clone(), self.waker.clone());
            below.paste(&wanted, answer);
            while let Ok(pasted) = self.pastes.1.try_recv() {
                self.intake.incoming.push(Input::Paste(pasted).into());
            }
        }
        let layered = (!self.layers.is_empty()).then(|| {
            let mut layered = Shown::of(&output);
            Visit {
                layers: &mut self.layers,
                platform: &mut *platform,
                context: &self.context,
                program: &mut *self.program,
                view,
                started,
                closing: &mut self.closing,
            }
            .downward(|layer, frame| layer.output(&mut layered, &output, frame));
            layered
        });
        let shown = layered
            .as_ref()
            .and_then(Shown::main)
            .unwrap_or_else(|| output.main());
        track_windows(&mut self.windows, &mut self.beside, placed, &output);
        // The window the person is in, of the main one and those it opened as top-level ones.
        let mut front = self.context.windows().front();
        if !placed
            || self.context.windows().top_level().is_none()
            || !self.beside.iter().any(|beside| beside.window == front)
        {
            front = WindowId::MAIN;
        }
        let mut states = window_states(
            front,
            &mut self.keyboard_toggles,
            &mut self.beside,
            (shown, scale / self.context.native_pixels_per_point()),
            |beside| {
                let (window, native) = (beside.window, beside.scale.unwrap_or(self.native));
                let shown = match &layered {
                    Some(layered) => layered.window(window),
                    None => output.window(window),
                };
                shown.map(|shown| (shown, shown.pixels_per_point / native))
            },
        );
        for window in &mut self.windows {
            let changed = states.remove(&window.id);
            if let Some(state) = changed.filter(|state| *state != window.state) {
                services(&mut self.layers, platform).show_window(window.id, &state, &window.state);
                window.state = state;
            }
        }
        self.background = shown.window.appearance.clear_color.into();
        if let Some(fullscreen) = output.fullscreen
            && fullscreen != self.context.windows().fullscreen()
        {
            services(&mut self.layers, platform).set_fullscreen(fullscreen);
        }
        if output.raise_requested {
            services(&mut self.layers, platform).raise_window(WindowId::MAIN);
        }
        for request in &output.window_requests {
            if let WindowRequest::Raise(raised) = request
                && self.beside.iter().any(|beside| beside.window == *raised)
            {
                services(&mut self.layers, platform).raise_window(*raised);
            }
        }

        let updated = started.elapsed();
        let background = self.background;
        // A window that shows nothing yet runs its frames, and none of them is presented: the first
        // that is draws all of it.
        self.revealed |= self.windows[0].state.appearance.readiness != Readiness::Nothing;
        let mut pending = match seen && self.revealed {
            true => rendering.prepare(shown, scale, background),
            false => {
                rendering.note(shown, scale, background);
                false
            }
        };
        self.unpresented |= pending;
        for beside in &mut self.beside {
            let shown = match &layered {
                Some(layered) => layered.window(beside.window),
                None => output.window(beside.window),
            };
            if let Some(shown) = shown {
                pending |= beside.draw(rendering, platform, shown, others_seen);
            }
        }
        let prepared = started.elapsed().saturating_sub(updated);
        self.context
            .pacing()
            .note_prepared(std::time::Instant::now());
        let mut frame = Frame {
            pending,
            deferred: !self.events.is_empty()
                || !self.intake.incoming.is_empty()
                || self.windows.iter().any(|window| window.reports.pending()),
            repaint: output.repaint,
            repaint_after: output.repaint_after,
            animating: output.animating,
            unpaced: false,
        };
        Visit {
            layers: &mut self.layers,
            platform: &mut *platform,
            context: &self.context,
            program: &mut *self.program,
            view,
            started,
            closing: &mut self.closing,
        }
        .downward(|layer, layer_frame| layer.framed(&mut frame, &output, layer_frame));
        if !self.unpresented {
            capture_for(&mut self.layers, (WindowId::MAIN, false), || {
                rendering.capture()
            });
            capture_program(&mut *self.program, || rendering.capture());
        }
        for beside in self.beside.iter_mut().filter(|beside| !beside.unpresented) {
            beside.capture(&mut self.layers, false);
        }
        let running = !self.context.clock().stopped();
        let refresh = self.context.pacing().refresh_interval();
        let moves = refresh.is_some_and(|refresh| frame.holds_wakes(false, refresh));
        let missed = match refresh {
            Some(refresh) if (seen || others_seen) && running => {
                let took = started.elapsed();
                let (missed, line) = self.missed.frame(began, took, refresh, moves);
                if let Some(line) = line {
                    eprintln!("{line}");
                }
                missed
            }
            _ => {
                self.missed.hidden();
                0
            }
        };
        self.timed = running.then_some(FrameTiming {
            refreshed,
            started,
            updated,
            prepared,
            presented: Duration::ZERO,
            missed,
            moves,
        });
        let stops_in = self.stops_at.map(|at| at.saturating_duration_since(now));
        frame.repaint_after = frame.repaint_after.min(stops_in.unwrap_or(Duration::MAX));
        let closing =
            output.close_requested || self.closing || stops_in.is_some_and(|left| left.is_zero());
        self.shown = layered;
        self.output = Some(output);
        if closing {
            self.exit();
            return None;
        }
        Some(frame)
    }

    pub fn present(&mut self) -> bool {
        if self.exited {
            return false;
        }
        self.contain(|runner| {
            let began = Instant::now();
            let again = runner.run_present();
            if let Some(timed) = &mut runner.timed {
                timed.presented += began.elapsed();
            }
            if !again && let Some(timed) = runner.timed.take() {
                runner.program.framed(&timed);
                runner.worked = Some(timed);
            }
            again
        })
        .unwrap_or(false)
    }

    fn run_present(&mut self) -> bool {
        let mut again = false;
        let mut others = false;
        for beside in self.beside.iter_mut().filter(|beside| beside.unpresented) {
            others = true;
            again |= beside.present();
            if !beside.unpresented {
                beside.capture(&mut self.layers, true);
            }
        }
        // Main presents whenever it is asked, as for a window uncovered, unless only another
        // window has something new.
        if !self.revealed || !self.unpresented && (self.occluded || others) {
            return again;
        }
        let background = self.background;
        let Some(rendering) = self.rendering.as_mut() else {
            return false;
        };
        let main_again = rendering.present(background);
        if !main_again {
            self.unpresented = false;
            capture_for(&mut self.layers, (WindowId::MAIN, true), || {
                rendering.capture()
            });
            capture_program(&mut *self.program, || rendering.capture());
        }
        again | main_again
    }
}

impl Beside {
    fn new(window: WindowId) -> Self {
        Self {
            window,
            scale: None,
            renderer: None,
            background: Color32::BLACK,
            unpresented: false,
            refresh: None,
            keyboard_toggles: 0,
        }
    }

    /// Draws `shown` into the window's own surface, or notes it where no one sees it, once the
    /// platform has opened the window. Whether it has something to present.
    fn draw(
        &mut self,
        main: &Rendering,
        platform: &dyn PlatformHandle,
        shown: &WindowOutput,
        seen: bool,
    ) -> bool {
        if self.renderer.is_none()
            && let Some(surface) = platform.surface(self.window)
            && let Some((width, height)) = platform.window_size(self.window)
        {
            let opened = match surface {
                Surface::Leased {
                    window,
                    lease,
                    handed,
                } => match lease.hold(handed) {
                    Some(_held) => main.beside(Surface::Native(window), width, height).map(
                        |inner| -> Box<dyn Renderer> {
                            Box::new(renderer::Leased::over(inner, Arc::clone(&lease), handed))
                        },
                    ),
                    // Taken back already: the next one it is handed is drawn to.
                    None => return false,
                },
                surface => main.beside(surface, width, height),
            };
            self.renderer = Some(
                opened.unwrap_or_else(|error| panic!("beui: a window cannot be drawn: {error}")),
            );
        }
        let Some(renderer) = &mut self.renderer else {
            return false;
        };
        self.background = shown.window.appearance.clear_color.into();
        let scale = shown.pixels_per_point;
        match seen {
            true => self.unpresented |= renderer.prepare(shown, scale, self.background),
            false => renderer.note(shown, scale, self.background),
        }
        self.unpresented
    }

    fn present(&mut self) -> bool {
        self.unpresented = self
            .renderer
            .as_mut()
            .is_some_and(|renderer| renderer.present(self.background));
        self.unpresented
    }

    /// Hands the layers that want it what the window shows, once it is drawn.
    fn capture(&mut self, layers: &mut [Box<dyn Layer>], drawn: bool) {
        if let Some(renderer) = &mut self.renderer {
            capture_for(layers, (self.window, drawn), || renderer.capture());
        }
    }
}

fn services<'a>(
    layers: &'a mut [Box<dyn Layer>],
    platform: &'a mut dyn PlatformHandle,
) -> Below<'a> {
    Below { layers, platform }
}

/// Hands the layers that want what `window` shows, `drawn` anew or not, its `capture`, taken only
/// for them.
fn capture_for(
    layers: &mut [Box<dyn Layer>],
    (window, drawn): (WindowId, bool),
    capture: impl FnOnce() -> Option<Capture>,
) {
    let wanting = layers
        .iter_mut()
        .filter(|layer| layer.wants_capture(window, drawn));
    let mut wanting = wanting.peekable();
    if wanting.peek().is_none() {
        return;
    }
    let capture = capture();
    for layer in wanting {
        layer.captured(window, capture.clone());
    }
}

fn capture_program(program: &mut dyn Program, capture: impl FnOnce() -> Option<Capture>) {
    if program.wants_capture() {
        program.captured(capture());
    }
}

struct Visit<'a> {
    layers: &'a mut [Box<dyn Layer>],
    platform: &'a mut dyn PlatformHandle,
    context: &'a Context,
    program: &'a mut dyn Program,
    view: LayerView,
    started: Instant,
    closing: &'a mut bool,
}

impl Visit<'_> {
    fn upward(self, act: impl FnMut(&mut dyn Layer, &mut LayerFrame<'_>)) {
        let order = 0..self.layers.len();
        self.each(order, act);
    }

    fn downward(self, act: impl FnMut(&mut dyn Layer, &mut LayerFrame<'_>)) {
        let order = (0..self.layers.len()).rev();
        self.each(order, act);
    }

    fn each(
        self,
        order: impl Iterator<Item = usize>,
        mut act: impl FnMut(&mut dyn Layer, &mut LayerFrame<'_>),
    ) {
        for index in order {
            let (below, rest) = self.layers.split_at_mut(index);
            let Some((layer, above)) = rest.split_first_mut() else {
                continue;
            };
            let mut frame = LayerFrame {
                view: self.view,
                context: self.context,
                program: &mut *self.program,
                below: Below {
                    layers: below,
                    platform: &mut *self.platform,
                },
                above: Above { layers: above },
                started: self.started,
                closing: &mut *self.closing,
            };
            act(&mut **layer, &mut frame);
        }
    }
}

/// beui's runner as the `App` a platform runs.
impl App for Runner {
    fn app_id(&self) -> Option<String> {
        self.app_id.clone()
    }

    fn windows(&self) -> &[AppWindow] {
        Runner::windows(self)
    }

    fn resumed(&mut self, platform: &mut dyn PlatformHandle) -> Result<(), String> {
        if self.exited {
            return Ok(());
        }
        self.contain_error(|runner| runner.resume(platform))
    }

    fn suspended(&mut self, window: WindowId) {
        self.contain(|runner| runner.suspend(window));
    }

    fn event(&mut self, event: be_lib_window_system::event::Event) {
        self.push(event);
    }

    fn has_events(&self) -> bool {
        Runner::has_events(self)
    }

    fn frame(&mut self, platform: &mut dyn PlatformHandle) -> Option<Frame> {
        if self.loading.is_some() {
            let loaded = self.contain_error(|runner| {
                runner.poll_loading(platform)?;
                runner.attach_surface(platform)
            });
            if let Err(error) = loaded {
                self.failure.get_or_insert(error);
                self.exit();
                return None;
            }
        }
        Runner::frame(self, platform)
    }

    fn present(&mut self) -> bool {
        Runner::present(self)
    }

    fn lifecycle(&mut self, change: Lifecycle) {
        Runner::lifecycle(self, change);
    }

    fn close_requested(&mut self) -> bool {
        self.os_close()
    }

    fn stopped(&mut self, left: Duration) {
        Runner::stopped(self, left);
    }

    fn accessibility(&mut self, window: WindowId, request: AccessibilityRequest) {
        match request {
            AccessibilityRequest::InitialTree => self.accessibility_requested(window),
            AccessibilityRequest::Action(action) => self.accessibility_action(action),
            AccessibilityRequest::Deactivated => self.accessibility_deactivated(window),
        }
    }

    fn refresh_interval(&self) -> Option<Duration> {
        self.context.pacing().refresh_interval()
    }

    fn exit(&mut self) {
        Runner::exit(self);
    }

    fn exited(&self) -> bool {
        Runner::exited(self)
    }

    fn outcome(&mut self) -> Result<(), String> {
        Runner::outcome(self)
    }
}

/// A renderer still loading (`App::resumed`), polled again only as its waker fires.
struct Loading {
    loading: renderer::Loading,
    woken: Arc<LoadWoken>,
}

/// The waker a loading renderer is polled with: it marks the load as woken and wakes the app,
/// whose next frame polls it again.
struct LoadWoken {
    woken: AtomicBool,
    app: Waker,
}

impl std::task::Wake for LoadWoken {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.woken.store(true, Ordering::Release);
        self.app.wake();
    }
}

impl Runner {
    /// Polls the renderer loading, if its waker fired since it was last polled, and starts the
    /// program once it loaded.
    fn poll_loading(&mut self, platform: &mut dyn PlatformHandle) -> Result<(), String> {
        let Some(loading) = &mut self.loading else {
            return Ok(());
        };
        if !loading.woken.woken.swap(false, Ordering::AcqRel) {
            return Ok(());
        }
        let waker = std::task::Waker::from(Arc::clone(&loading.woken));
        let polled = loading
            .loading
            .as_mut()
            .poll(&mut std::task::Context::from_waker(&waker));
        let std::task::Poll::Ready(loaded) = polled else {
            return Ok(());
        };
        let app = loading.woken.app.clone();
        self.loading = None;
        let mut loaded = loaded.map_err(|error| error.to_string())?;
        // A renderer on a surface the OS may take back draws only while its lease lasts.
        if let Some(Surface::Leased { lease, .. }) = &self.surface {
            let (leased, attaching) = renderer::Leased::new(loaded.renderer, Arc::clone(lease));
            loaded.renderer = Box::new(leased);
            self.attaching = Some(attaching);
        }
        let mut setup = Setup::new(app);
        platform.provide(&mut setup);
        self.start(loaded, setup).map_err(|error| error.to_string())
    }

    fn resume(&mut self, platform: &mut dyn PlatformHandle) -> Result<(), String> {
        let surface = platform
            .surface(WindowId::MAIN)
            .ok_or("the platform has no window to draw into")?;
        self.surface = Some(surface.clone());
        self.suspended = false;
        // A window no one sees runs every frame without presenting it (`set_occluded`).
        if let Surface::Offscreen { .. } = surface {
            self.occluded = true;
        }
        // A surface the OS may take back is held while the renderer loads and probes it; one
        // taken back already waits for the next.
        let held = match &surface {
            Surface::Leased { lease, handed, .. } => match lease.hold(*handed) {
                Some(held) => Some(held),
                None => return Ok(()),
            },
            _ => None,
        };
        if self.rendering.is_none() && self.loading.is_none() {
            let load = self
                .load
                .take()
                .ok_or("the runner has no renderer to load")?;
            let app = platform.waker().ok_or("the platform cannot wake the app")?;
            let loading = match &surface {
                Surface::Leased { window, .. } => load(Surface::Native(window.clone())),
                _ => load(surface.clone()),
            };
            self.loading = Some(Loading {
                loading,
                woken: Arc::new(LoadWoken {
                    woken: AtomicBool::new(true),
                    app,
                }),
            });
        }
        self.poll_loading(platform)?;
        drop(held);
        self.attach_surface(platform)
    }

    /// Lets go of drawing `window`, and of no other: each is drawn into its own surface.
    fn suspend(&mut self, window: WindowId) {
        if !window.is_main() {
            let mut beside = self.beside.iter_mut();
            if let Some(beside) = beside.find(|beside| beside.window == window) {
                beside.renderer = None;
                beside.unpresented = false;
            }
            return;
        }
        self.surface = None;
        self.suspended = true;
        if let Some(rendering) = self.rendering.as_mut() {
            rendering.detach();
        }
    }

    /// Attaches the renderer to the native window the platform handed `resumed`, once both
    /// exist; a canvas's renderer opened it as it loaded.
    fn attach_surface(&mut self, platform: &mut dyn PlatformHandle) -> Result<(), String> {
        let Some(rendering) = self.rendering.as_mut() else {
            return Ok(());
        };
        if rendering.attached() {
            return Ok(());
        }
        let window = match self.surface.clone() {
            Some(Surface::Native(window)) => window,
            Some(Surface::Leased { window, handed, .. }) => {
                if let Some(attaching) = &self.attaching {
                    attaching.set(handed);
                }
                window
            }
            _ => return Ok(()),
        };
        let (width, height) = platform.window_size(WindowId::MAIN).unwrap_or((1, 1));
        rendering
            .attach(window, width, height)
            .map_err(|error| error.to_string())
    }
}

/// Keeps the windows the platform shows in step with what the program opened: under placed
/// hosting, each window it opened at a display's placement, and what it wants of each now.
fn track_windows(
    windows: &mut Vec<AppWindow>,
    beside: &mut Vec<Beside>,
    placed: bool,
    output: &FrameOutput,
) {
    for request in &output.window_requests {
        match request {
            WindowRequest::Open {
                window,
                placement: placement @ WindowPlacement::Host(_),
                size,
                ..
            } if placed && !window.is_main() => {
                windows.retain(|shown| shown.id != *window);
                windows.push(AppWindow::new(*window, placement.clone(), *size));
                beside.retain(|shown| shown.window != *window);
                beside.push(Beside::new(*window));
            }
            WindowRequest::Close(window) if !window.is_main() => {
                windows.retain(|shown| shown.id != *window);
                beside.retain(|shown| shown.window != *window);
            }
            _ => {}
        }
    }
}

/// What each window shows its platform, in its own units. What the program asks for as one,
/// wherever its keyboard is, is in the main window's `requests`: it is asked of `front` alone.
fn window_states<'a>(
    front: WindowId,
    (counted, main_toggles): &mut (u32, u32),
    beside: &mut [Beside],
    (main, units): (&WindowOutput, f32),
    shown: impl Fn(&Beside) -> Option<(&'a WindowOutput, f32)>,
) -> HashMap<WindowId, WindowState> {
    let mut main = main.window.clone().scaled(units);
    let asked = main.requests.keyboard_toggles;
    let toggled = asked.wrapping_sub(std::mem::replace(counted, asked));
    let mut states = HashMap::default();
    for beside in beside {
        let Some((window, units)) = shown(beside) else {
            continue;
        };
        let mut state = window.window.clone().scaled(units);
        let (program, own) = (&mut main.requests, &mut state.requests);
        own.masked = program.masked;
        if beside.window == front {
            own.handles_back = std::mem::take(&mut program.handles_back);
            own.wants_keyboard = std::mem::take(&mut program.wants_keyboard);
            own.pastes = std::mem::take(&mut program.pastes);
            beside.keyboard_toggles = beside.keyboard_toggles.wrapping_add(toggled);
        }
        own.keyboard_toggles = beside.keyboard_toggles;
        states.insert(beside.window, state);
    }
    if front.is_main() {
        *main_toggles = main_toggles.wrapping_add(toggled);
    }
    main.requests.keyboard_toggles = *main_toggles;
    states.insert(WindowId::MAIN, main);
    states
}

/// What the platform reported of the windows the program opened beside the main one, as
/// the program's window reports, in logical pixels by each window's own scale.
fn take_window_reports(
    windows: &[AppWindow],
    beside: &mut [Beside],
    native: f32,
    incoming: &mut Vec<Incoming>,
) {
    let mut report = |report| incoming.push(Incoming::Window(report));
    for (shown, beside) in windows.iter().skip(1).zip(beside) {
        let window = shown.id;
        if let Some(scale) = shown.reports.take_scale() {
            beside.scale = Some(scale);
            report(WindowReport::Scaled {
                window,
                pixels_per_point: scale,
            });
        }
        if let Some(refresh) = shown.reports.take_refresh() {
            beside.refresh = Some(refresh);
        }
        let scale = beside.scale.unwrap_or(native);
        if let Some((width, height)) = shown.reports.take_size() {
            if let Some(renderer) = &mut beside.renderer {
                renderer.resize(width, height);
            }
            report(WindowReport::Resized {
                window,
                size: Vec2::new(width as f32 / scale, height as f32 / scale),
            });
        }
        if let Some(origin) = shown.reports.take_origin() {
            report(WindowReport::Moved { window, origin });
        }
        if let Some(covered) = shown.reports.take_covered() {
            report(WindowReport::Covered {
                window,
                left: covered.left / scale,
                top: covered.top / scale,
                right: covered.right / scale,
                bottom: covered.bottom / scale,
            });
        }
    }
}
