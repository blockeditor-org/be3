use std::cell::{Cell, RefCell};
use std::error::Error;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::time::{Duration, Instant};

use be_lib_dmabuf::{DEVICE_EXTENSIONS, adapter_for};
use be_lib_geometry::{Pos2, Rect, Vec2, pos2, vec2};
use be_lib_ui_types::input::TouchpadGesture;
use be_lib_ui_types::window::{WindowPlacement, WindowReport};
use be_lib_ui_types::{
    Input, Keystroke, Pen, PenPhase, PointerButton, PreferenceLayer, ScrollDelta, TouchId,
    TouchPhase, WindowId,
};
use be_lib_window_services::stopping::Stopping;
use be_lib_window_system::app::{App, Setup, Waker};
use be_lib_window_system::clip::Clip;
use be_lib_window_system::clipboard::PasteAnswer;
use be_lib_window_system::display::{Display, Displays};
use be_lib_window_system::epaper::Epaper;
use be_lib_window_system::event::Event;
use be_lib_window_system::links::Unopened;
use be_lib_window_system::opened::Openings;
use be_lib_window_system::platform::{Lost, PlatformHandle, Surface};
use be_lib_window_system::window::WindowState;
use smithay::backend::drm::{DrmDevice, DrmDeviceFd, DrmEvent, DrmEventMetadata, DrmEventTime};
use smithay::backend::input::Event as _;
use smithay::backend::input::{
    AbsolutePositionEvent, Axis, AxisSource, ButtonState, GestureBeginEvent, GestureEndEvent,
    GesturePinchUpdateEvent, GestureSwipeUpdateEvent, InputEvent, KeyState, KeyboardKeyEvent,
    PointerAxisEvent, PointerButtonEvent, PointerMotionEvent, ProximityState,
    TabletToolButtonEvent, TabletToolEvent, TabletToolProximityEvent, TabletToolTipEvent,
    TabletToolTipState, TabletToolType, TouchEvent,
};
use smithay::backend::libinput::{LibinputInputBackend, LibinputSessionInterface};
use smithay::backend::session::libseat::LibSeatSession;
use smithay::backend::session::{Event as SessionEvent, Session as _};
use smithay::backend::udev::{UdevBackend, UdevEvent};
use smithay::reexports::calloop::generic::Generic;
use smithay::reexports::calloop::ping::make_ping;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::reexports::calloop::{
    EventLoop, Interest, LoopHandle, LoopSignal, Mode, PostAction, RegistrationToken,
};
use smithay::reexports::drm::control::{connector, crtc};
use smithay::reexports::input::event::{DeviceEvent, EventTrait as _};
use smithay::reexports::input::{Device as Libdevice, DeviceCapability, Libinput};
use smithay::utils::{Clock, DeviceFd, Monotonic};

use crate::cursors::Handed;
use crate::display::{
    DisplayConfig, DisplayControl, DisplayUse, chosen_place, chosen_scale, same_arrangement,
};
use crate::epaper::{Change, Panel};
use crate::escape::{Escape, FINGERS as ESCAPE_FINGERS, HOLD as ESCAPE_HOLD};
use crate::flips::Flip;
use crate::gpu::{Gpu, SoftwareCursor};
use crate::hardware::{Card, Hardware, open_display};
use crate::input::{
    InputConfig, InputControl, InputDevice, KeyboardConfig, PointerDevice, PointerSettings,
    PointerSpeed, Pointing, RawInput, SharedFilter,
};
use crate::keyboard::{Keyboard, seat_edge};
use crate::layout::{arrange, clamp, mirrored_scale};
use crate::output::{Output, wait_for};
use crate::outputs::{Outputs, Pictures};
use crate::pacing::{Lane, Pacer, Wait};
use crate::plan::plan;
use crate::pointing::{self, Kind, Pointer, Points, Target};
use crate::problems::Problems;
use crate::rotation::Turn;
use crate::screen::FORMAT;
use crate::screen_input::ScreenInput;
use crate::screenshot::Screenshots;
use crate::wake::{self, Held, WakeGate};

mod recovery;

use recovery::Failing;

const KEY_A: u32 = 30;
const LONGEST_WAIT: Duration = Duration::from_secs(3600);
const BLANKED_FRAME: Duration = Duration::from_secs(1);
const DARKEN_RETRY: Duration = Duration::from_secs(1);

pub struct Loop(pub LoopHandle<'static, Session>);

/// The program on the displays and input devices. Its fields drop in this order: the program
/// while everything it drew with is there, and the hardware once nothing shows on it.
pub struct Session {
    app: Box<dyn App>,
    seat: Seat,
    outputs: Rc<RefCell<Outputs>>,
    pointing: Vec<Pointed>,
    devices: Vec<Libdevice>,
    panel: Option<Panel>,
    hardware: Box<dyn Hardware>,
    /// Whether the seat is the session's: another terminal has the displays while it is not.
    active: bool,
    /// The displays that failed to show a frame since one last did (`recovery.rs`).
    failing: Vec<(connector::Handle, Failing)>,
    built: u64,
    handle: LoopHandle<'static, Session>,
    signal: LoopSignal,
    escape: Escape,
    escape_timer: Option<RegistrationToken>,
    input: InputConfig,
    /// The layout of the keymap typed with (`InputControl::set_layout`).
    layout: u32,
    display_config: DisplayConfig,
    /// How many times its own scale every display has (`DisplayControl::set_zoom`).
    zoom: f32,
    config_pending: bool,
    rearranged: bool,
    blanked: bool,
    gate: WakeGate,
    /// The window with the keyboard, once a display shows.
    focused: Option<WindowId>,
    /// Whether the program's last frame has something to draw.
    unpresented: bool,
    pacer: Pacer,
    clock: Clock<Monotonic>,
    sampled: Option<Instant>,
    keyboard: Keyboard,
    repeat: Option<(u32, RegistrationToken)>,
    filter_timer: Option<(Duration, RegistrationToken)>,
    wakeup: Option<(Duration, RegistrationToken)>,
    darken_retry: Option<RegistrationToken>,
    lost: Lost,
    /// Whether the session already began ending for the GPU's loss.
    ending: bool,
    /// Fingers are on a trackpad, scrolling: libinput has sent a finger
    /// scroll and not yet the zero that ends it.
    fingers_scrolling: bool,
    /// How far apart the fingers pinching on a trackpad are, against when they began.
    pinch: f32,
}

struct Pointed {
    device: Libdevice,
    id: InputDevice,
    pointer: Pointer,
    target: Target,
}

/// What the program asks of its session, and what the session offers it (`provide`).
struct Seat {
    outputs: Rc<RefCell<Outputs>>,
    clipboard: Option<Clip>,
    locked: bool,
    waker: Waker,
    handle: LoopHandle<'static, Session>,
    displays: Displays,
    screenshots: Screenshots,
    cursor: SoftwareCursor,
    screen_input: ScreenInput,
    input: InputControl,
    display: DisplayControl,
    problems: Problems,
    epaper: Option<Epaper>,
    /// The program asked for the e-paper display to be redrawn in full (`Epaper::refresh`).
    refresh: Rc<Cell<bool>>,
}

impl PlatformHandle for Seat {
    fn copy(&mut self, clip: Clip) {
        self.clipboard = Some(clip);
    }

    fn paste(&mut self, formats: &[String], answer: PasteAnswer) {
        match &self.clipboard {
            Some(clip) => clip.resolve(formats, move |item| answer.send(item)),
            None => answer.send(None),
        }
    }

    fn open_link(&mut self, url: &str) -> Result<(), Unopened> {
        be_lib_window_services::links::open(url)
    }

    fn has_system_cursors(&self) -> bool {
        false
    }

    fn waker(&self) -> Option<Waker> {
        Some(self.waker.clone())
    }

    fn surface(&self, window: WindowId) -> Option<Surface> {
        let (width, height) = match window.is_main() {
            // It has a size once a display shows it.
            true => self.window_size(window).unwrap_or_default(),
            false => self.window_size(window)?,
        };
        Some(Surface::Pictured {
            window,
            width,
            height,
        })
    }

    fn window_size(&self, window: WindowId) -> Option<(u32, u32)> {
        let outputs = self.outputs.borrow();
        Some(outputs.showing(window)?.screen.picture())
    }

    fn show_window(&mut self, window: WindowId, state: &WindowState, _shown: &WindowState) {
        if window.is_main() {
            self.locked = state.requests.pointer_locked;
        }
    }

    fn provide(&self, setup: &mut Setup) {
        setup.provide(self.displays.clone());
        setup.provide(self.screenshots.clone());
        setup.provide(self.cursor.clone());
        setup.provide(self.screen_input.clone());
        setup.provide(Loop(self.handle.clone()));
        setup.provide(self.input.clone());
        setup.provide(self.display.clone());
        setup.provide(self.problems.clone());
        setup.provide(self.outputs.borrow().flips.clone());
        if let Some(epaper) = &self.epaper {
            setup.provide(epaper.clone());
        }
    }
}

pub fn run(app: Box<dyn App>, opens: &dyn crate::OpensDevice) -> Result<(), Box<dyn Error>> {
    let event_loop: EventLoop<'static, Session> = EventLoop::try_new()?;
    let handle = event_loop.handle();
    let (mut seat, notifier) =
        LibSeatSession::new().map_err(|error| format!("no seat could be opened: {error:?}"))?;
    handle.insert_source(notifier, |event, _, session| session.seat_event(event))?;
    let name = seat.seat();
    let fd = open_display(&mut seat, &name)?;
    let fd = DrmDeviceFd::new(DeviceFd::from(fd));
    let (drm, drm_events) = DrmDevice::new(fd.clone(), true)?;
    let node = drm.device_id();
    let panel = Panel::find(&fd);
    handle.insert_source(drm_events, |event, metadata, session| match event {
        DrmEvent::VBlank(crtc) => session.flipped(crtc, metadata.as_ref()),
        DrmEvent::Error(error) => session
            .seat
            .problems
            .report(format!("The display device failed: {error}")),
    })?;
    let udev = UdevBackend::new(&name)?;
    let (stop, stopped) = make_ping()?;
    let waker = Waker::new(move || stop.ping());
    let openings = Openings::listen(waker.clone());
    let stopping = Stopping::listen(waker);
    handle.insert_source(stopped, move |_, _, session| {
        for opened in openings.take() {
            session.app.event(Event::Opened(opened));
            session.pacer.ask();
        }
        if let Some(left) = stopping.take() {
            session.app.stopped(left);
            session.pacer.ask();
        }
    })?;
    handle.insert_source(udev, move |event, _, session| {
        if let UdevEvent::Changed { device_id } = event
            && device_id == node
        {
            session.replugged();
        }
    })?;
    let mut libinput = Libinput::new_with_udev(LibinputSessionInterface::from(seat.clone()));
    libinput
        .udev_assign_seat(&name)
        .map_err(|()| "the seat's input devices could not be opened")?;
    handle.insert_source(
        LibinputInputBackend::new(libinput.clone()),
        |event, _, session| session.input(event),
    )?;
    let adapter = adapter_for(node).ok_or("no Vulkan device was found")?;
    let pictures = Rc::<RefCell<Pictures>>::default();
    let drew = Rc::clone(&pictures);
    let drew = Box::new(move |window, texture: &wgpu::Texture, changed| {
        drew.borrow_mut().drew(window, texture, changed);
    });
    let opened = opens.open(adapter, &DEVICE_EXTENSIONS, FORMAT, drew)?;
    let gpu = Gpu::new(opened.device, opened.queue, FORMAT);
    let hardware = Box::new(Card::new(seat, drm, libinput.clone(), &gpu)?);
    let mut session = Session::new(
        &event_loop,
        app,
        hardware,
        panel,
        gpu,
        opened.lost,
        pictures,
    )?;
    session.meet_devices(libinput)?;
    run_out(event_loop, session)
}

/// Runs `session` until its program exits or panics, and lets go of the displays either way.
fn run_out(
    mut event_loop: EventLoop<'static, Session>,
    mut session: Session,
) -> Result<(), Box<dyn Error>> {
    let ran = catch_unwind(AssertUnwindSafe(|| {
        event_loop.run(None, &mut session, Session::idle)
    }));
    let finished = session.app.outcome();
    drop(session);
    drop(event_loop);
    match ran {
        Ok(ran) => ran?,
        Err(payload) => {
            return Err(format!(
                "the session ended after a panic: {}",
                be_wasm_panic::message(&*payload)
            )
            .into());
        }
    }
    Ok(finished?)
}

impl Session {
    /// Starts `app` on the displays `hardware` has plugged in, drawn with `gpu`, which `lost`
    /// says the loss of, from the pictures of its windows `pictures` holds.
    fn new(
        event_loop: &EventLoop<'static, Self>,
        mut app: Box<dyn App>,
        hardware: Box<dyn Hardware>,
        mut panel: Option<Panel>,
        gpu: Gpu,
        lost: Lost,
        pictures: Rc<RefCell<Pictures>>,
    ) -> Result<Self, Box<dyn Error>> {
        let handle = event_loop.handle();
        let (ping, pinged) = make_ping()?;
        handle.insert_source(pinged, |_, _, session| session.pacer.ask())?;
        let waker = Waker::new(move || ping.ping());
        let cursor = SoftwareCursor::default();
        let outputs = Outputs::new(Rc::new(gpu), cursor.clone(), pictures);
        let outputs = Rc::new(RefCell::new(outputs));
        let screenshots = Screenshots::default();
        let pictured = Rc::downgrade(&outputs);
        screenshots.take_with(move || pictured.upgrade()?.try_borrow().ok()?.screenshot());
        if let Some(panel) = &mut panel {
            panel.take_over();
        }
        let refresh = Rc::<Cell<bool>>::default();
        let epaper = {
            let (refresh, waker) = (Rc::clone(&refresh), waker.clone());
            Epaper::new(move || {
                refresh.set(true);
                waker.wake();
            })
        };
        let mut seat = Seat {
            outputs: Rc::clone(&outputs),
            clipboard: None,
            locked: false,
            handle: handle.clone(),
            displays: Displays::default(),
            screenshots,
            cursor,
            screen_input: ScreenInput::default(),
            input: InputControl::new(waker.clone()),
            display: DisplayControl::new(waker.clone()),
            problems: Problems::default(),
            epaper: panel.is_some().then_some(epaper),
            refresh,
            waker,
        };
        app.resumed(&mut seat)?;
        let reports = &app.windows()[0].reports;
        reports.fullscreen(true);
        if panel.is_some() {
            reports.system_preferences(Epaper::preferences());
        }
        let input = InputConfig::default();
        let mut session = Self {
            app,
            outputs,
            pointing: Vec::new(),
            devices: Vec::new(),
            panel,
            hardware,
            active: true,
            failing: Vec::new(),
            built: 0,
            handle,
            signal: event_loop.get_signal(),
            escape: Escape::default(),
            escape_timer: None,
            keyboard: Keyboard::new(&input.keyboard).ok_or("the keymap could not be compiled")?,
            input,
            layout: 0,
            display_config: seat.display.take().unwrap_or_default(),
            zoom: seat.display.zoom(),
            seat,
            config_pending: false,
            rearranged: false,
            blanked: false,
            gate: WakeGate::default(),
            focused: None,
            unpresented: false,
            pacer: Pacer::default(),
            clock: Clock::new(),
            sampled: None,
            repeat: None,
            filter_timer: None,
            wakeup: None,
            darken_retry: None,
            lost,
            ending: false,
            fingers_scrolling: false,
            pinch: 1.0,
        };
        session.scan();
        {
            let mut outputs = session.outputs.borrow_mut();
            let first = outputs.outputs.first().ok_or("no display is connected")?;
            let center = first.screen.rect.center();
            outputs.place_pointer(center);
            if session.panel.is_some() {
                outputs.hide_pointer();
            }
        }
        Ok(session)
    }

    fn idle(&mut self) {
        if self.lost.is_lost() && !self.ending {
            self.ending = true;
            eprintln!("beui: the GPU was lost, so the session ends");
            self.signal.stop();
        }
        if let Some(config) = self.seat.input.take() {
            self.configure(config);
        }
        if let Some(layout) = self.seat.input.take_layout()
            && layout != self.layout
        {
            self.layout = layout;
            self.stop_repeat();
            self.keyboard.set_layout(layout);
        }
        self.drain_filter();
        if let Some(config) = self.seat.display.take() {
            self.rearranged |= !same_arrangement(&config, &self.display_config);
            self.display_config = config;
            self.config_pending = true;
        }
        let zoom = self.seat.display.zoom();
        self.config_pending |= std::mem::replace(&mut self.zoom, zoom) != zoom;
        let refresh = self.seat.refresh.take();
        if self.active {
            if refresh && let Some(panel) = &self.panel {
                panel.refresh();
            }
            if self.config_pending {
                self.apply_config();
            }
        }
        if self.app.has_events() {
            self.pacer.ask();
        }
        self.pace_epaper();
        if self.pacer.wait(self.now(), &self.lanes()) == Wait::Now {
            self.update();
            self.pace_epaper();
        }
        if let Some(blanked) = self.seat.display.take_blanked() {
            self.set_blanked(blanked);
        }
        if self.active {
            self.present();
            self.darken();
            self.watch_fences();
            self.check_failures();
        }
        self.schedule();
    }

    /// Whether no display shows the program: the screens are off, none is plugged in, or another
    /// terminal has them. It runs on, once a second, so that the session can lock, and what it
    /// last drew is drawn before a display shows it again.
    fn unseen(&self) -> bool {
        self.blanked || !self.active || self.outputs.borrow().desktops().next().is_none()
    }

    /// Draws what the program's last frame changed of its windows, unless none is seen, and shows
    /// their pictures on the displays free to show one.
    fn present(&mut self) {
        if !self.unseen() && std::mem::take(&mut self.unpresented) {
            self.app.present();
        }
        let mut outputs = self.outputs.borrow_mut();
        outputs.show();
        outputs.present();
    }

    fn now(&self) -> Duration {
        self.clock.now().into()
    }

    fn pace_epaper(&mut self) {
        let now = self.now();
        let Some(panel) = self.panel.as_mut().filter(|_| self.active) else {
            return;
        };
        let Some(change) = panel.pace.step(now) else {
            return;
        };
        panel.change(change);
        for output in &mut self.outputs.borrow_mut().outputs {
            match change {
                Change::Hurry => output.screen.hurry(),
                Change::Settle => output.screen.settle(),
            }
        }
        if change == Change::Settle {
            self.pacer.ask();
        }
    }

    fn lanes(&self) -> Vec<Lane> {
        self.outputs
            .borrow()
            .outputs
            .iter()
            .filter_map(Output::lane)
            .collect()
    }

    fn apply_config(&mut self) {
        let mut changed = false;
        let mut waiting = false;
        {
            let mut outputs = self.outputs.borrow_mut();
            let outputs = &mut *outputs;
            for output in &mut outputs.outputs {
                if output.drawing() {
                    waiting = true;
                    continue;
                }
                let setup = self.display_config.display(output.id());
                changed |=
                    output.configure(setup.mode, setup.rotation, chosen_scale(&setup), self.zoom);
            }
        }
        self.config_pending = waiting;
        if changed || (!waiting && std::mem::take(&mut self.rearranged)) {
            self.relayout();
        }
    }

    fn set_blanked(&mut self, blanked: bool) {
        if blanked == self.blanked {
            return;
        }
        self.blanked = blanked;
        self.gate.set_blanked(blanked);
        // Another terminal has the displays: they are set up again once it gives them back.
        if self.active {
            for output in &mut self.outputs.borrow_mut().outputs {
                output.set_blanked(blanked);
            }
        }
        self.pacer.ask();
    }

    fn darken(&mut self) {
        let lit = {
            let mut displays = self.outputs.borrow_mut();
            for output in &mut displays.outputs {
                output.darken();
            }
            displays.outputs.iter().any(Output::lit_while_blanked)
        };
        if lit && self.darken_retry.is_none() {
            self.darken_retry = self
                .handle
                .insert_source(Timer::from_duration(DARKEN_RETRY), |_, _, session| {
                    session.darken_retry = None;
                    session.pacer.ask();
                    TimeoutAction::Drop
                })
                .ok();
        }
    }

    fn watch_fences(&mut self) {
        let fences: Vec<_> = self
            .outputs
            .borrow_mut()
            .outputs
            .iter_mut()
            .filter_map(|output| {
                let (generation, frame, fence) = output.take_fence()?;
                Some((output.crtc(), generation, frame, fence))
            })
            .collect();
        for (crtc, generation, frame, fence) in fences {
            let spare = fence.try_clone();
            let watched = self.handle.insert_source(
                Generic::new(fence, Interest::READ, Mode::OneShot),
                move |_, _, session| {
                    session.drawn(crtc, generation, frame);
                    session.check_failures();
                    Ok(PostAction::Remove)
                },
            );
            if let Err(error) = watched {
                eprintln!(
                    "beui: a frame's fence could not be watched, so it is waited for: {error}"
                );
                if let Ok(spare) = spare {
                    let _ = wait_for(&spare);
                }
                self.drawn(crtc, generation, frame);
            }
        }
    }

    fn drawn(&mut self, crtc: crtc::Handle, generation: u64, frame: u64) {
        let mut displays = self.outputs.borrow_mut();
        if let Some(output) = displays
            .outputs
            .iter_mut()
            .find(|output| output.crtc() == crtc)
        {
            output.drawn(generation, frame);
        }
    }

    fn report_monitors(&self) {
        let monitors = self
            .outputs
            .borrow()
            .outputs
            .iter()
            .map(Output::monitor)
            .collect();
        self.seat.display.set_monitors(monitors);
    }

    fn rects(&self) -> Vec<Rect> {
        self.outputs.borrow().rects()
    }

    fn update(&mut self) {
        let now = self.now();
        for output in &mut self.outputs.borrow_mut().outputs {
            output.framed();
        }
        self.app.windows()[0]
            .reports
            .utc_offset(be_lib_window_services::time_zone::utc_offset());
        let Some(frame) = self.app.frame(&mut self.seat) else {
            self.pacer.ran(now, false, None);
            if self.app.exited() {
                self.signal.stop();
            }
            return;
        };
        self.match_windows();
        self.unpresented |= frame.pending;
        let pending = self.follow_cursor() || frame.pending;
        if let Some(panel) = &mut self.panel {
            panel.pace.animating(frame.animating);
            if pending {
                panel.pace.drew(now);
            }
        }
        let wait = |after: Duration| (after != Duration::MAX).then(|| after.min(LONGEST_WAIT));
        match self.unseen() {
            false => self.pacer.ran(
                now,
                frame.deferred || frame.repaint,
                wait(frame.repaint_after),
            ),
            true => self.pacer.ran(
                now,
                frame.deferred,
                wait(frame.repaint_after.max(BLANKED_FRAME)),
            ),
        }
    }

    fn schedule(&mut self) {
        let now = self.now();
        let paced = match self.pacer.wait(now, &self.lanes()) {
            Wait::Idle => None,
            Wait::Now => Some(now),
            Wait::Until(at) => Some(at),
        };
        // Away, the panel is paced again only once it is taken back.
        let settles = self
            .panel
            .as_ref()
            .filter(|_| self.active)
            .and_then(|panel| panel.pace.settles_at())
            .map(|at| at.max(now));
        let at = paced.into_iter().chain(settles).min();
        if self.wakeup.as_ref().map(|(held, _)| *held) == at && at != Some(now) {
            return;
        }
        if let Some((_, token)) = self.wakeup.take() {
            self.handle.remove(token);
        }
        let Some(at) = at else {
            return;
        };
        self.wakeup = self
            .handle
            .insert_source(
                Timer::from_duration(at.saturating_sub(now)),
                |_, _, session| {
                    session.wakeup = None;
                    TimeoutAction::Drop
                },
            )
            .ok()
            .map(|token| (at, token));
    }

    fn flipped(&mut self, crtc: crtc::Handle, metadata: Option<&DrmEventMetadata>) {
        let shown = self
            .outputs
            .borrow_mut()
            .outputs
            .iter_mut()
            .find(|output| output.crtc() == crtc)
            .and_then(|output| {
                output.flipped().then(|| {
                    (
                        output.plugged.connector,
                        output.id().to_owned(),
                        output.refresh(),
                    )
                })
            });
        if let Some((connector, screen, refresh)) = shown {
            self.failing.retain(|(known, _)| *known != connector);
            let (time, hardware_clock) = match metadata.map(|metadata| metadata.time) {
                Some(DrmEventTime::Monotonic(time)) => (time, true),
                _ => (self.now(), false),
            };
            let flip = Flip {
                screen,
                time,
                refresh,
                sequence: metadata.map_or(0, |metadata| u64::from(metadata.sequence)),
                hardware_clock,
            };
            let main = self
                .outputs
                .borrow()
                .showing(WindowId::MAIN)
                .map(Output::crtc);
            if main == Some(crtc)
                && let Some(at) = Instant::now().checked_sub(self.now().saturating_sub(time))
            {
                self.app.windows()[0].reports.shown(at);
            }
            if self.outputs.borrow().flips.shown(flip) {
                self.pacer.ask();
            }
        }
        self.check_failures();
    }

    fn scan(&mut self) {
        let plugged = self.hardware.plugged();
        let mut guard = self.outputs.borrow_mut();
        let displays = &mut *guard;
        displays.outputs.retain(|output| {
            plugged
                .iter()
                .any(|plugged| plugged.connector == output.plugged.connector)
        });
        for plugged in plugged {
            if displays
                .outputs
                .iter()
                .any(|output| output.plugged.connector == plugged.connector)
            {
                continue;
            }
            self.built += 1;
            match Output::new(
                &mut *self.hardware,
                &displays.gpu,
                plugged,
                &displays.outputs,
                &self.display_config,
                self.zoom,
                self.built,
            ) {
                Ok(mut output) => {
                    output.set_blanked(self.blanked);
                    displays.outputs.push(output);
                }
                Err(error) => self
                    .seat
                    .problems
                    .report(format!("A display could not be used: {error}")),
            }
        }
        drop(guard);
        self.relayout();
    }

    fn relayout(&mut self) {
        let mut guard = self.outputs.borrow_mut();
        let outputs = &mut *guard;
        let ids: Vec<&str> = outputs.outputs.iter().map(Output::id).collect();
        let planned = plan(&ids, &self.display_config);
        let mut taken: Vec<Option<Output>> = outputs.outputs.drain(..).map(Some).collect();
        for (index, used) in planned {
            if let Some(mut output) = taken[index].take() {
                output.set_used(used);
                outputs.outputs.push(output);
            }
        }
        let desktop: Vec<_> = outputs
            .desktops()
            .map(|output| {
                (
                    output.screen.picture(),
                    output.screen.scale,
                    chosen_place(&self.display_config.display(output.id())),
                )
            })
            .collect();
        let rects = arrange(&desktop);
        for (output, rect) in outputs
            .outputs
            .iter_mut()
            .filter(|output| output.on_desktop())
            .zip(rects)
        {
            output.screen.rect = rect;
            output.screen.invalidate();
        }
        let shown: Vec<(String, Rect)> = outputs
            .desktops()
            .map(|output| (output.id().to_owned(), output.screen.rect))
            .collect();
        for output in &mut outputs.outputs {
            let DisplayUse::Mirror(source) = &output.used else {
                continue;
            };
            let Some((_, rect)) = shown.iter().find(|(id, _)| id == source) else {
                continue;
            };
            output.screen.rect = *rect;
            output.screen.scale = mirrored_scale(output.screen.picture(), rect.size());
            output.screen.invalidate();
        }
        outputs.pointer = clamp(outputs.pointer, &outputs.rects());
        let shown: Vec<Display> = outputs
            .desktops()
            .map(|output| Display {
                id: output.id().to_owned(),
                name: output.name().to_owned(),
                position: output.screen.rect.min,
                size: output.screen.rect.size(),
                scale: output.screen.scale,
            })
            .collect();
        drop(guard);
        self.seat.displays.set(shown);
        self.match_windows();
        self.report_places();
        self.pacer.ask();
        self.report_monitors();
        self.retarget();
        self.report_devices();
    }

    /// Tells each window how big the display it is on is, its scale, how often it refreshes and
    /// where it is.
    fn report_places(&self) {
        let outputs = self.outputs.borrow();
        for window in self.app.windows() {
            let main = window.id.is_main();
            // With no display plugged in, it stays as it was on the last (`unseen`).
            let Some(output) = outputs.showing(window.id) else {
                continue;
            };
            let (width, height) = output.screen.picture();
            window.reports.scaled(output.screen.scale);
            window.reports.resized(width, height);
            window.reports.refreshes_every(output.refresh());
            if !main {
                window.reports.moved(output.screen.rect.min);
            }
        }
    }

    /// Shows each window the program has open at a display's place on that display.
    fn match_windows(&mut self) {
        let placed = self.app.windows().iter().skip(1).filter_map(|window| {
            let WindowPlacement::Host(placement) = &window.placement else {
                return None;
            };
            Some((self.seat.displays.placed(placement)?, window.id))
        });
        let windows = placed.collect();
        let mut outputs = self.outputs.borrow_mut();
        let changed = outputs.windows != windows;
        outputs.windows = windows;
        outputs.pictures.borrow_mut().keep(self.app.windows());
        let focused = self
            .focused
            .filter(|window| outputs.showing(*window).is_some());
        drop(outputs);
        self.focus_window(focused.unwrap_or(WindowId::MAIN));
        if changed {
            self.report_places();
            self.pacer.ask();
        }
    }

    fn focus_window(&mut self, window: WindowId) {
        if self.focused == Some(window) {
            return;
        }
        let old = self.focused.replace(window).map(|old| (old, false));
        for (window, focused) in old.into_iter().chain([(window, true)]) {
            let report = WindowReport::Focused { window, focused };
            self.app.event(Event::Window(report));
        }
    }

    /// Shows the cursor of the window the pointer is over, and says whether a display has
    /// something to show.
    fn follow_cursor(&mut self) -> bool {
        let mut outputs = self.outputs.borrow_mut();
        let pointed = outputs.under(outputs.pointer).and_then(|under| {
            let window = outputs.window_on(under.id())?;
            Some((window, under.screen.scale))
        });
        let windows = self.app.windows();
        if let Some((window, scale)) = pointed
            && let Some(window) = windows.iter().find(|shown| shown.id == window)
        {
            let image = window.state.cursor_image.clone();
            outputs.image = image.map(|pixels| Handed { pixels, scale });
        }
        outputs.follow_cursor();
        outputs.wants_frame()
    }

    /// The window at `position` on the desktop, where that is in it, in its points, and its scale.
    fn at(&self, position: Pos2) -> (WindowId, Pos2, f32) {
        let outputs = self.outputs.borrow();
        let on = |output: &Output, window: WindowId| {
            let local = position - output.screen.rect.min;
            (window, pos2(local.x, local.y), output.screen.scale)
        };
        // Over a display with no window yet, it is the main window's, beyond its edge.
        outputs
            .under(position)
            .and_then(|output| Some(on(output, outputs.window_on(output.id())?)))
            .or_else(|| Some(on(outputs.desktops().next()?, WindowId::MAIN)))
            .unwrap_or((WindowId::MAIN, position, 1.0))
    }

    /// Hands the program what happened at `position`: `input`, given where that is in its window,
    /// in the window's points.
    fn pointed(&mut self, position: Pos2, input: impl FnOnce(Pos2) -> Input) {
        let (window, local, scale) = self.at(position);
        self.send(window, input(local), scale);
    }

    /// Hands the program what happened where the pointer is.
    fn at_pointer(&mut self, input: Input) {
        self.pointed(self.pointer(), |_| input);
    }

    fn pressed_at(&mut self, position: Pos2) {
        let (window, _, _) = self.at(position);
        self.focus_window(window);
    }

    /// Hands the program `input` in `window`, in points, which are `scale` pixels each, as it was
    /// sampled, or now.
    fn send(&mut self, window: WindowId, input: Input, scale: f32) {
        self.app.event(Event::Input {
            window,
            input: input.scaled(scale),
            at: self.sampled.unwrap_or_else(Instant::now),
            scale,
        });
        self.pacer.ask();
    }

    /// Hands the window with the keyboard `input` from it.
    fn typed(&mut self, input: Input) {
        self.send(self.focused.unwrap_or(WindowId::MAIN), input, 1.0);
    }

    fn point(&mut self, pointer: Pos2) {
        self.place_pointer(pointer);
        self.pointed(pointer, Input::PointerMoved);
    }

    fn place_pointer(&mut self, pointer: Pos2) {
        self.seat.screen_input.change(|input| input.placed(pointer));
        self.outputs.borrow_mut().place_pointer(pointer);
    }

    /// Moves the pointer to the pen at `pen`, except on e-paper, where the pen is the pointer: each
    /// move of a drawn one would be an update of the panel.
    fn place_pen(&mut self, pen: Pos2) {
        if self.panel.is_none() {
            self.place_pointer(pen);
        }
    }

    /// A pen or a finger pressed at `position`.
    fn touched_at(&mut self, position: Pos2) {
        if self.panel.is_some() {
            self.outputs.borrow_mut().hide_pointer();
        }
        self.pressed_at(position);
    }

    /// Where relative motion takes the pointer, stopped by the screen input's walls.
    fn walled(&mut self, delta: Vec2) -> Pos2 {
        let (pointer, rects) = (self.pointer(), self.rects());
        self.seat
            .screen_input
            .change(|input| input.moved(pointer, delta, &rects))
    }

    fn gated(&mut self, event: &InputEvent<LibinputInputBackend>) -> bool {
        let Some((input, time)) = gate_input(event) else {
            return true;
        };
        let pass = self.gate.pass(input, time);
        if pass.woke {
            self.set_blanked(false);
            self.seat.display.woke();
            self.pacer.ask();
        }
        if !pass.deliver {
            match event {
                InputEvent::PointerMotion { event } if !self.seat.locked => {
                    let delta = vec2(event.delta_x() as f32, event.delta_y() as f32);
                    let pointer = self.walled(delta);
                    self.place_pointer(pointer);
                }
                InputEvent::PointerMotionAbsolute { event } => {
                    let position = self.absolute_position(event);
                    self.place_pointer(position);
                }
                InputEvent::TabletToolAxis { event } => {
                    let position = self.absolute_position(event);
                    self.place_pen(position);
                }
                InputEvent::TabletToolProximity { event } => {
                    let position = self.absolute_position(event);
                    self.place_pen(position);
                }
                _ => {}
            }
        }
        pass.deliver
    }

    fn absolute_position<E: AbsolutePositionEvent<LibinputInputBackend>>(&self, event: &E) -> Pos2 {
        let target = self.target(&event.device());
        let areas = self.outputs.borrow().areas();
        clamp(
            pointing::place(normalized(event), target, &areas),
            &self.rects(),
        )
    }

    fn target(&self, device: &Libdevice) -> Target {
        match self.pointing.iter().find(|known| known.device == *device) {
            Some(known) => known.target,
            None => pointing::automatic(&Pointer::pen(), &self.outputs.borrow().pointed()),
        }
    }

    fn retarget(&mut self) {
        let screens = self.outputs.borrow().pointed();
        for known in &mut self.pointing {
            known.target =
                pointing::target(&known.pointer, &screens, self.input.display(&known.id));
        }
    }

    fn pointer(&self) -> Pos2 {
        self.outputs.borrow().pointer
    }

    fn configure(&mut self, mut config: InputConfig) {
        if config == self.input {
            return;
        }
        if !config.keyboard.same_keymap(&self.input.keyboard) {
            match Keyboard::new(&config.keyboard) {
                Some(mut keyboard) => {
                    keyboard.set_layout(self.layout);
                    let changed = keyboard.carry(&self.keyboard);
                    self.keyboard = keyboard;
                    if let Some(input) = changed {
                        self.typed(input);
                    }
                }
                None => {
                    self.seat.problems.report(format!(
                        "The keyboard layout {:?} ({:?}, {:?}) could not be compiled, so the last one stays.",
                        config.keyboard.layout, config.keyboard.variant, config.keyboard.options
                    ));
                    config.keyboard = KeyboardConfig {
                        repeat_delay: config.keyboard.repeat_delay,
                        repeat_rate: config.keyboard.repeat_rate,
                        ..self.input.keyboard.clone()
                    };
                }
            }
        }
        self.stop_repeat();
        self.input = config;
        for device in &mut self.devices {
            configure_device(device, &self.input);
        }
        self.retarget();
    }

    fn report_devices(&self) {
        let screens = self.outputs.borrow().pointed();
        let mut pointers: Vec<PointerDevice> = Vec::new();
        for device in &self.devices {
            let defaults = pointer_defaults(device);
            let pointing = self
                .pointing
                .iter()
                .find(|known| known.device == *device)
                .map(|known| Pointing {
                    automatic: pointing::shown(
                        pointing::automatic(&known.pointer, &screens),
                        &screens,
                    ),
                });
            if defaults == PointerSettings::default() && pointing.is_none() {
                continue;
            }
            let device_id = device_id(device);
            if pointers.iter().any(|pointer| pointer.device == device_id) {
                continue;
            }
            pointers.push(PointerDevice {
                device: device_id,
                defaults,
                pointing,
            });
        }
        pointers.sort_by(|left, right| left.device.cmp(&right.device));
        self.seat.input.set_devices(pointers);
        let typing = self.devices.iter().any(|device| {
            device.has_capability(DeviceCapability::Keyboard)
                && device.keyboard_has_key(KEY_A) == Ok(true)
        });
        self.app.windows()[0].reports.keyboard_attached(typing);
        let has = |capability| {
            self.devices
                .iter()
                .any(|device| device.has_capability(capability))
        };
        let pointing = self.devices.iter().map(|device| Points {
            touch: device.has_capability(DeviceCapability::Touch),
            pointer: device.has_capability(DeviceCapability::Pointer),
        });
        let main_pointer = pointing::main_pointer(pointing);
        let reports = &self.app.windows()[0].reports;
        reports.touchscreen_attached(has(DeviceCapability::Touch));
        reports.system_preferences(PreferenceLayer {
            pointer: Some(main_pointer),
            ..self
                .panel
                .as_ref()
                .map_or(PreferenceLayer::EMPTY, |_| Epaper::preferences())
        });
    }

    /// Takes in the devices the seat has, so that its first frame is laid out for what points at it.
    /// libinput queues them as it takes the seat, which need not wake the event loop.
    fn meet_devices(&mut self, mut libinput: Libinput) -> Result<(), Box<dyn Error>> {
        libinput.dispatch()?;
        for event in &mut libinput {
            if let smithay::reexports::input::Event::Device(DeviceEvent::Added(added)) = event {
                self.event(InputEvent::DeviceAdded {
                    device: added.device(),
                });
            }
        }
        Ok(())
    }

    fn input(&mut self, event: InputEvent<LibinputInputBackend>) {
        if !self.gated(&event) {
            return;
        }
        let now = self.now();
        let gated = gate_input(&event);
        if let Some(panel) = &mut self.panel
            && let Some((input, _)) = gated
        {
            panel.pace.input(input, now);
        }
        self.sampled = gated.map(|(_, micros)| {
            let ago = now.saturating_sub(Duration::from_micros(micros));
            let instant = Instant::now();
            instant.checked_sub(ago).unwrap_or(instant)
        });
        self.event(event);
        self.sampled = None;
    }

    fn event(&mut self, event: InputEvent<LibinputInputBackend>) {
        match event {
            InputEvent::DeviceAdded { mut device } => {
                configure_device(&mut device, &self.input);
                if let Some(pointer) = pointer_of(&device) {
                    self.pointing.push(Pointed {
                        device: device.clone(),
                        id: device_id(&device),
                        pointer,
                        target: Target::All,
                    });
                    self.retarget();
                }
                self.devices.push(device);
                self.report_devices();
            }
            InputEvent::DeviceRemoved { device } => {
                self.pointing.retain(|known| known.device != device);
                self.devices.retain(|known| *known != device);
                self.report_devices();
            }
            InputEvent::Keyboard { event } => {
                let code = event.key_code().raw().saturating_sub(8);
                let pressed = event.state() == KeyState::Pressed;
                if seat_edge(pressed, event.count()) {
                    self.filtered(RawInput::Key { code, pressed });
                }
            }
            InputEvent::PointerMotion { event } => {
                if self.seat.locked {
                    let raw = vec2(
                        event.delta_x_unaccel() as f32,
                        event.delta_y_unaccel() as f32,
                    );
                    self.at_pointer(Input::PointerMotion(raw));
                    return;
                }
                let delta = vec2(event.delta_x() as f32, event.delta_y() as f32);
                let pointer = self.walled(delta);
                self.point(pointer);
            }
            InputEvent::GestureSwipeBegin { event } => {
                self.at_pointer(Input::Touchpad(TouchpadGesture::SwipeBegan(
                    event.fingers(),
                )));
            }
            InputEvent::GestureSwipeUpdate { event } => {
                let delta = vec2(
                    GestureSwipeUpdateEvent::delta_x(&event) as f32,
                    GestureSwipeUpdateEvent::delta_y(&event) as f32,
                );
                self.at_pointer(Input::Touchpad(TouchpadGesture::Swiped(delta)));
            }
            InputEvent::GestureSwipeEnd { event } => {
                self.at_pointer(Input::Touchpad(TouchpadGesture::SwipeEnded(
                    event.cancelled(),
                )));
            }
            InputEvent::GesturePinchBegin { event } => {
                self.pinch = 1.0;
                self.at_pointer(Input::Touchpad(TouchpadGesture::PinchBegan(
                    event.fingers(),
                )));
            }
            InputEvent::GesturePinchUpdate { event } => {
                let scale = event.scale() as f32;
                self.at_pointer(Input::Touchpad(TouchpadGesture::Pinched {
                    delta: vec2(
                        GesturePinchUpdateEvent::delta_x(&event) as f32,
                        GesturePinchUpdateEvent::delta_y(&event) as f32,
                    ),
                    scale,
                    rotation: event.rotation() as f32,
                }));
                let zoomed = pointing::zoomed(std::mem::replace(&mut self.pinch, scale), scale);
                if let Some(factor) = zoomed {
                    self.at_pointer(Input::Zoom(factor));
                }
            }
            InputEvent::GesturePinchEnd { event } => {
                self.at_pointer(Input::Touchpad(TouchpadGesture::PinchEnded(
                    event.cancelled(),
                )));
            }
            InputEvent::GestureHoldBegin { event } => {
                self.at_pointer(Input::Touchpad(TouchpadGesture::HoldBegan(event.fingers())));
            }
            InputEvent::GestureHoldEnd { event } => {
                self.at_pointer(Input::Touchpad(TouchpadGesture::HoldEnded(
                    event.cancelled(),
                )));
            }
            InputEvent::PointerMotionAbsolute { event } => {
                let position = self.absolute_position(&event);
                self.point(position);
            }
            InputEvent::PointerButton { event } => {
                self.filtered(RawInput::Button {
                    code: event.button_code(),
                    pressed: event.state() == ButtonState::Pressed,
                });
            }
            InputEvent::PointerAxis { event } => {
                let notch = |axis| event.amount_v120(axis).map(|v120| v120.round() as i32);
                let (x, y) = (notch(Axis::Horizontal), notch(Axis::Vertical));
                if x.is_some() || y.is_some() {
                    self.filtered(RawInput::Wheel {
                        x: x.unwrap_or(0),
                        y: y.unwrap_or(0),
                    });
                    return;
                }
                let amount = |axis| -event.amount(axis).unwrap_or(0.0) as f32;
                let delta = vec2(amount(Axis::Horizontal), amount(Axis::Vertical));
                if event.source() != AxisSource::Finger {
                    self.at_pointer(Input::Scroll(ScrollDelta::Pixels(delta)));
                    return;
                }
                // libinput ends a finger scroll with an event whose values are
                // zero, once the fingers lift.
                if delta == Vec2::ZERO {
                    if std::mem::take(&mut self.fingers_scrolling) {
                        self.at_pointer(Input::ScrollEnded);
                    }
                    return;
                }
                if !std::mem::replace(&mut self.fingers_scrolling, true) {
                    self.at_pointer(Input::ScrollStarted);
                }
                self.at_pointer(Input::Scroll(ScrollDelta::Pixels(delta)));
            }
            InputEvent::TouchDown { event } => {
                self.escape_touch(event.slot(), true);
                let position = self.touch_position(&event);
                let finger: i32 = event.slot().into();
                if self
                    .seat
                    .screen_input
                    .change(|input| input.touch_down(finger, position))
                {
                    return;
                }
                self.touch(event.slot(), TouchPhase::Start, position);
            }
            InputEvent::TouchMotion { event } => {
                let position = self.touch_position(&event);
                let finger: i32 = event.slot().into();
                if self
                    .seat
                    .screen_input
                    .change(|input| input.touch_moved(finger, position))
                {
                    return;
                }
                self.touch(event.slot(), TouchPhase::Move, position);
            }
            InputEvent::TouchUp { event } => {
                self.escape_touch(event.slot(), false);
                let finger: i32 = event.slot().into();
                if self
                    .seat
                    .screen_input
                    .change(|input| input.touch_up(finger, false))
                {
                    return;
                }
                self.touch(event.slot(), TouchPhase::End, self.pointer());
            }
            InputEvent::TouchCancel { event } => {
                self.escape_touch(event.slot(), false);
                let finger: i32 = event.slot().into();
                if self
                    .seat
                    .screen_input
                    .change(|input| input.touch_up(finger, true))
                {
                    return;
                }
                self.touch(event.slot(), TouchPhase::Cancel, self.pointer());
            }
            InputEvent::TabletToolProximity { event } => {
                let phase = match event.state() {
                    ProximityState::In => PenPhase::Move,
                    ProximityState::Out => PenPhase::Gone,
                };
                self.pen(phase, &event);
            }
            InputEvent::TabletToolAxis { event } => self.pen(PenPhase::Move, &event),
            InputEvent::TabletToolTip { event } => {
                let phase = match TabletToolTipEvent::tip_state(&event) {
                    TabletToolTipState::Down => PenPhase::Down(PointerButton::Primary),
                    TabletToolTipState::Up => PenPhase::Up(PointerButton::Primary),
                };
                self.pen(phase, &event);
            }
            InputEvent::TabletToolButton { event } => {
                let button = stylus_button(TabletToolButtonEvent::button(&event));
                let phase = match TabletToolButtonEvent::button_state(&event) {
                    ButtonState::Pressed => PenPhase::Down(button),
                    ButtonState::Released => PenPhase::Up(button),
                };
                self.pen(phase, &event);
            }
            _ => {}
        }
    }

    fn escape_touch(&mut self, slot: smithay::backend::input::TouchSlot, down: bool) {
        match self.escape.touch(slot.into(), down) {
            Some(true) => {
                self.escape_timer = self
                    .handle
                    .insert_source(Timer::from_duration(ESCAPE_HOLD), |_, _, session| {
                        eprintln!(
                            "beui: {ESCAPE_FINGERS} fingers were held on the screen, so the session ends"
                        );
                        session.escape_timer = None;
                        session.signal.stop();
                        TimeoutAction::Drop
                    })
                    .ok();
            }
            Some(false) => {
                if let Some(token) = self.escape_timer.take() {
                    self.handle.remove(token);
                }
            }
            None => {}
        }
    }

    fn pen<E: TabletToolEvent<LibinputInputBackend>>(&mut self, phase: PenPhase, event: &E) {
        let position = self.absolute_position(event);
        let tool = event.tool();
        let target = self.target(&event.device());
        let (_, rotation) = pointing::area(target, &self.outputs.borrow().areas());
        let tilt =
            rotation.direction_to_picture(vec2(event.tilt_x() as f32, event.tilt_y() as f32));
        let pen = Pen {
            pressure: event.pressure() as f32,
            tilt,
            eraser: tool.tool_type == TabletToolType::Eraser,
        };
        self.pen_at(position, phase, pen);
    }

    fn pen_at(&mut self, position: Pos2, phase: PenPhase, pen: Pen) {
        self.place_pen(position);
        if matches!(phase, PenPhase::Down(_)) {
            self.touched_at(position);
        }
        self.pointed(position, |pos| Input::Pen { phase, pos, pen });
    }

    fn touch_position<E: AbsolutePositionEvent<LibinputInputBackend>>(&self, event: &E) -> Pos2 {
        let target = self.target(&event.device());
        pointing::place(normalized(event), target, &self.outputs.borrow().areas())
    }

    fn touch(
        &mut self,
        slot: smithay::backend::input::TouchSlot,
        phase: TouchPhase,
        position: Pos2,
    ) {
        let finger: i32 = slot.into();
        if phase == TouchPhase::Start {
            self.touched_at(position);
        }
        let id = TouchId {
            device: 0,
            finger: u64::from(finger.max(0).unsigned_abs()),
        };
        self.pointed(position, |pos| Input::Touch {
            id,
            phase,
            pos,
            force: None,
        });
    }

    fn filtered(&mut self, input: RawInput) {
        let Some(filter) = self.seat.input.filter() else {
            self.deliver(input);
            return;
        };
        let outputs = filter.borrow_mut().input(input, self.now());
        for output in outputs {
            self.deliver(output);
        }
        self.schedule_filter(&filter);
    }

    fn drain_filter(&mut self) {
        for input in self.seat.input.take_injected() {
            self.deliver(input);
        }
        match self.seat.input.filter() {
            Some(filter) => self.schedule_filter(&filter),
            None => self.stop_filter_timer(),
        }
    }

    fn fire_filter(&mut self) {
        self.filter_timer = None;
        let Some(filter) = self.seat.input.filter() else {
            return;
        };
        let outputs = filter.borrow_mut().timer(self.now());
        for output in outputs {
            self.deliver(output);
        }
        self.schedule_filter(&filter);
    }

    fn schedule_filter(&mut self, filter: &SharedFilter) {
        let deadline = filter.borrow().deadline();
        if self.filter_timer.as_ref().map(|(at, _)| *at) == deadline {
            return;
        }
        self.stop_filter_timer();
        let Some(at) = deadline else {
            return;
        };
        let wait = at.saturating_sub(self.now());
        let token = self
            .handle
            .insert_source(Timer::from_duration(wait), |_, _, session| {
                session.fire_filter();
                TimeoutAction::Drop
            });
        if let Ok(token) = token {
            self.filter_timer = Some((at, token));
        }
    }

    fn stop_filter_timer(&mut self) {
        if let Some((_, token)) = self.filter_timer.take() {
            self.handle.remove(token);
        }
    }

    fn deliver(&mut self, input: RawInput) {
        match input {
            RawInput::Key { code, pressed } => self.key(code, pressed),
            RawInput::Button { code, pressed } => {
                let Some(button) = pointer_button(code) else {
                    return;
                };
                let position = self.pointer();
                if pressed {
                    self.pressed_at(position);
                }
                self.pointed(position, |pos| Input::PointerButton {
                    pos,
                    button,
                    pressed,
                });
            }
            RawInput::Wheel { x, y } => {
                let notches = |v120: i32| -v120 as f32 / 120.0;
                let lines = vec2(notches(x), notches(y));
                self.at_pointer(Input::Scroll(ScrollDelta::Lines(lines)));
            }
        }
    }

    fn key(&mut self, code: u32, pressed: bool) {
        let translated = self.keyboard.key(code, pressed);
        if translated.quit {
            self.signal.stop();
            return;
        }
        if let Some(terminal) = translated.terminal {
            if let Err(error) = self.hardware.change_terminal(terminal) {
                self.seat
                    .problems
                    .report(format!("Could not switch to terminal {terminal}: {error}"));
            }
            return;
        }
        for input in translated.inputs {
            self.typed(input);
        }
        match (pressed, translated.repeat) {
            (true, Some(repeated)) => self.start_repeat(code, repeated),
            (false, _) if self.repeat.as_ref().is_some_and(|(held, _)| *held == code) => {
                self.stop_repeat();
            }
            _ => {}
        }
    }

    fn start_repeat(&mut self, code: u32, repeated: Keystroke) {
        self.stop_repeat();
        let KeyboardConfig {
            repeat_delay,
            repeat_rate,
            ..
        } = self.input.keyboard;
        let interval = Duration::from_millis((1000 / repeat_rate.max(1)).into());
        let token = self.handle.insert_source(
            Timer::from_duration(Duration::from_millis(repeat_delay.into())),
            move |_, _, session| {
                session.typed(Input::Key(repeated.clone()));
                TimeoutAction::ToDuration(interval)
            },
        );
        if let Ok(token) = token {
            self.repeat = Some((code, token));
        }
    }

    fn stop_repeat(&mut self) {
        if let Some((_, token)) = self.repeat.take() {
            self.handle.remove(token);
        }
    }
}

fn gate_input(event: &InputEvent<LibinputInputBackend>) -> Option<(wake::Input, u64)> {
    let pressed = |held, pressed| match pressed {
        true => wake::Input::Press(held),
        false => wake::Input::Release(held),
    };
    Some(match event {
        InputEvent::Keyboard { event } => (
            pressed(
                Held::Key(event.key_code().raw()),
                event.state() == KeyState::Pressed,
            ),
            event.time(),
        ),
        InputEvent::PointerButton { event } => (
            pressed(
                Held::Button(event.button_code()),
                event.state() == ButtonState::Pressed,
            ),
            event.time(),
        ),
        InputEvent::PointerMotion { event } => (wake::Input::Other, event.time()),
        InputEvent::PointerMotionAbsolute { event } => (wake::Input::Other, event.time()),
        InputEvent::PointerAxis { event } => (wake::Input::Scroll, event.time()),
        InputEvent::GestureSwipeBegin { event } => (wake::Input::Other, event.time()),
        InputEvent::GestureSwipeUpdate { event } => (wake::Input::Other, event.time()),
        InputEvent::GestureSwipeEnd { event } => (wake::Input::Other, event.time()),
        InputEvent::GesturePinchBegin { event } => (wake::Input::Other, event.time()),
        InputEvent::GesturePinchUpdate { event } => (wake::Input::Other, event.time()),
        InputEvent::GesturePinchEnd { event } => (wake::Input::Other, event.time()),
        InputEvent::GestureHoldBegin { event } => (wake::Input::Other, event.time()),
        InputEvent::GestureHoldEnd { event } => (wake::Input::Other, event.time()),
        InputEvent::TouchDown { event } => {
            (wake::Input::Press(touch_held(event.slot())), event.time())
        }
        InputEvent::TouchMotion { event } => (
            wake::Input::Continue(touch_held(event.slot())),
            event.time(),
        ),
        InputEvent::TouchUp { event } => {
            (wake::Input::Release(touch_held(event.slot())), event.time())
        }
        InputEvent::TouchCancel { event } => {
            (wake::Input::Release(touch_held(event.slot())), event.time())
        }
        InputEvent::TabletToolTip { event } => (
            pressed(
                Held::Button(BTN_TOUCH),
                TabletToolTipEvent::tip_state(event) == TabletToolTipState::Down,
            ),
            event.time(),
        ),
        InputEvent::TabletToolButton { event } => (
            pressed(
                Held::Button(TabletToolButtonEvent::button(event)),
                TabletToolButtonEvent::button_state(event) == ButtonState::Pressed,
            ),
            event.time(),
        ),
        InputEvent::TabletToolAxis { event } => (wake::Input::Other, event.time()),
        InputEvent::TabletToolProximity { event } => (wake::Input::Other, event.time()),
        _ => return None,
    })
}

fn normalized<E: AbsolutePositionEvent<LibinputInputBackend>>(event: &E) -> Pos2 {
    pos2(event.x_transformed(1) as f32, event.y_transformed(1) as f32)
}

fn pointer_of(device: &Libdevice) -> Option<Pointer> {
    let kind = if device.has_capability(DeviceCapability::Touch) {
        Kind::Touch
    } else if device.has_capability(DeviceCapability::TabletTool) {
        Kind::Pen
    } else {
        return None;
    };
    let output = smithay::reexports::udev::Device::from_subsystem_sysname(
        "input".to_owned(),
        device.sysname().to_owned(),
    )
    .ok()
    .and_then(|udev| {
        udev.property_value("WL_OUTPUT")
            .map(|value| value.to_string_lossy().into_owned())
    })
    .filter(|output| !output.is_empty());
    Some(Pointer {
        kind,
        size: device.size(),
        output,
    })
}

fn touch_held(slot: smithay::backend::input::TouchSlot) -> Held {
    Held::Touch(slot.into())
}

fn device_id(device: &Libdevice) -> InputDevice {
    InputDevice {
        name: device.name().to_owned(),
        vendor: device.id_vendor(),
        product: device.id_product(),
    }
}

fn pointer_defaults(device: &Libdevice) -> PointerSettings {
    PointerSettings {
        speed: device
            .config_accel_is_available()
            .then(|| PointerSpeed::new(device.config_accel_default_speed() as f32)),
        tap_to_click: (device.config_tap_finger_count() > 0)
            .then(|| device.config_tap_default_enabled()),
        natural_scroll: device
            .config_scroll_has_natural_scroll()
            .then(|| device.config_scroll_default_natural_scroll_enabled()),
    }
}

fn configure_device(device: &mut Libdevice, config: &InputConfig) {
    let defaults = pointer_defaults(device);
    let wanted = config.pointer(&device_id(device));
    if let Some(default) = defaults.speed {
        let speed = wanted.speed.unwrap_or(default);
        let _ = device.config_accel_set_speed(speed.get().into());
    }
    if let Some(default) = defaults.tap_to_click {
        let _ = device.config_tap_set_enabled(wanted.tap_to_click.unwrap_or(default));
    }
    if let Some(default) = defaults.natural_scroll {
        let _ = device
            .config_scroll_set_natural_scroll_enabled(wanted.natural_scroll.unwrap_or(default));
    }
}

const BTN_TOUCH: u32 = 0x14a;

fn stylus_button(code: u32) -> PointerButton {
    match code {
        0x14b => PointerButton::Secondary,
        0x14c => PointerButton::Middle,
        code => pointer_button(code).unwrap_or(PointerButton::Other(0)),
    }
}

fn pointer_button(code: u32) -> Option<PointerButton> {
    match code {
        0x110 => Some(PointerButton::Primary),
        0x111 => Some(PointerButton::Secondary),
        0x112 => Some(PointerButton::Middle),
        0x113 => Some(PointerButton::Back),
        0x114 => Some(PointerButton::Forward),
        code => u16::try_from(code).ok().map(PointerButton::Other),
    }
}

#[cfg(test)]
mod tests;
