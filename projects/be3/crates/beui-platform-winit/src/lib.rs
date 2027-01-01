#![cfg(not(any(target_os = "android", target_arch = "wasm32")))]

mod accessibility;
#[cfg(all(
    unix,
    not(any(target_os = "android", target_os = "macos", target_os = "ios"))
))]
mod backdrop;
mod clipboard;
mod file_picker;
mod file_saver;
mod preferences;
mod presents;
#[cfg(test)]
mod tests;
#[cfg(windows)]
mod timer_resolution;
mod touchpad;
mod wheel;
#[cfg(all(
    unix,
    not(any(target_os = "android", target_os = "macos", target_os = "ios"))
))]
mod x_server;
#[cfg(all(
    test,
    unix,
    not(any(target_os = "android", target_os = "macos", target_os = "ios"))
))]
mod xvfb;

pub use winit;

use std::cell::RefCell;
use std::error::Error;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::cursor::{CustomCursor, CustomCursorSource};
use winit::data_transfer::TypeHint;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use winit::event::{
    ButtonSource, DeviceEvent, DeviceId, ElementState, FingerId, Force, Ime, MouseButton,
    MouseScrollDelta, PointerKind, PointerSource, TabletToolButton, TabletToolData, TabletToolKind,
    WindowEvent,
};
use winit::event_loop::{
    ActiveEventLoop, AsyncRequestSerial, ControlFlow, DeviceEvents, DndAction, EventLoop,
    EventLoopBuilder, EventLoopProxy,
};
use winit::keyboard::{NativeKeyCode, PhysicalKey};
use winit::monitor::Fullscreen;
use winit::raw_window_handle::HasWindowHandle as _;
use winit::window::{
    CursorGrabMode, ImeCapabilities, ImeEnableRequest, ImeRequest, ImeRequestData, Window,
    WindowAttributes, WindowId,
};

use accessibility::{Accessibility, Request};
use accesskit::TreeUpdate;
use be_lib_geometry::{Pos2, Vec2, pos2, vec2};
use be_lib_ui_types::{
    CursorIcon, ImeArea, ImeEvent, Input, Key, Keystroke, Modifiers, Pen, PenPhase, PointerButton,
    ScrollDelta, TouchId, TouchPhase,
};
use be_lib_ui_types::{DroppedFile, FileSource};
use be_lib_window_services::stopping::Stopping;
use be_lib_window_system::app::{AccessibilityRequest, App, Lifecycle, Setup, Waker};
use be_lib_window_system::clip::Clip;
use be_lib_window_system::clipboard::PasteAnswer;
use be_lib_window_system::event::{Event, FileDrag};
use be_lib_window_system::file_picker::{FilePickAnswer, FilePickRequest};
use be_lib_window_system::file_saver::{FileSaveAnswer, FileSaveRequest};
use be_lib_window_system::links::Unopened;
use be_lib_window_system::opened::Openings;
use be_lib_window_system::platform::NativeWindow;
use be_lib_window_system::platform::{Platform, PlatformHandle, Running, WindowHandle};
use be_lib_window_system::window::{Readiness, WindowState};
use clipboard::Clipboard;
use preferences::SystemPreferences;
use touchpad::{Gesture, Touchpad};
use wheel::{Wheel, Wheeled};

/// Of a display that does not say how often it refreshes.
const UNKNOWN_REFRESH: Duration = Duration::from_micros(16_667);
const BUTTON_EVDEV_FIRST: u16 = 0x110;
const XKB_AUDIO_MIC_MUTE: u32 = 0x1008_ffb2;

type Outcome = Rc<RefCell<Option<Result<(), String>>>>;

/// The desktop's window system, through winit: one window, on Windows, macOS, X11 and Wayland.
#[derive(Default)]
pub struct Winit;

impl Platform for Winit {
    fn name(&self) -> &'static str {
        "winit"
    }

    fn run(self: Box<Self>, app: Box<dyn App>) -> Running {
        Box::pin(async move { run(app) })
    }
}

fn run(app: Box<dyn App>) -> Result<(), Box<dyn Error>> {
    run_on(EventLoop::builder(), app)
}

/// Runs `app` on the event loop `builder` makes. On X11 and Wayland it may be any thread, as a
/// test's is: nothing there ties the loop to the first.
fn run_on(mut builder: EventLoopBuilder, app: Box<dyn App>) -> Result<(), Box<dyn Error>> {
    #[cfg(windows)]
    let _fine_timer = timer_resolution::FineTimer::hold();
    #[cfg(all(
        unix,
        not(any(target_os = "android", target_os = "macos", target_os = "ios"))
    ))]
    winit::platform::x11::EventLoopBuilderExtX11::with_any_thread(&mut builder, true);
    let event_loop = builder.build()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    // Raw device events only while the pointer is locked, the one use of them (`device_event`):
    // on Windows each is a WM_INPUT posted for every report of every mouse, a thousand a second
    // for some, which keeps the queue from emptying and the redraw (WM_PAINT) from coming.
    event_loop.listen_device_events(DeviceEvents::Never);
    // The one window it opens is the main window, which the app lists first.
    let size = app.windows()[0].size;
    #[cfg(all(unix, not(target_os = "macos")))]
    let program_id = app.app_id();
    let outcome = Outcome::default();
    let proxy = event_loop.create_proxy();
    let wakes = proxy.clone();
    let waker = Waker::new(move || wakes.wake_up());
    let runner = Runner {
        app,
        size,
        #[cfg(all(unix, not(target_os = "macos")))]
        program_id,
        surface: None,
        pointer: Pos2::ZERO,
        pressed: 0,
        wayland: false,
        fingers: Vec::new(),
        wheel: Wheel::new(cfg!(target_os = "macos")),
        touchpad: Touchpad::default(),
        dropping: None,
        error: None,
        next_update: None,
        prepared: false,
        presents: presents::Presents::default(),
        clipboard: Clipboard::new(),
        preferences: SystemPreferences::default(),
        proxy,
        openings: Openings::listen(waker.clone()),
        stopping: Stopping::listen(waker),
        outcome: outcome.clone(),
        #[cfg(all(
            unix,
            not(any(target_os = "android", target_os = "macos", target_os = "ios"))
        ))]
        x_server: None,
    };
    event_loop.run_app(runner)?;
    let finished = outcome.borrow_mut().take();
    Ok(finished.unwrap_or(Ok(()))?)
}

fn raise(window: &dyn Window) {
    window.set_minimized(false);
    window.focus_window();
}

struct Surface {
    window: Arc<dyn Window>,
    /// Whether it was shown, which it is once its program has something to show (`Readiness`).
    /// Until then no redraw is asked for, as Windows and macOS have none for a window not shown:
    /// its frames run as they are due.
    shown: bool,
    touch_cursor: Option<CustomCursor>,
    image_cursor: Option<(be_lib_window_system::window::CursorPixels, CustomCursor)>,
    fullscreen: bool,
    focused: bool,
    accessibility: Accessibility,
}

struct Runner {
    app: Box<dyn App>,
    size: Vec2,
    #[cfg(all(unix, not(target_os = "macos")))]
    program_id: Option<String>,
    surface: Option<Surface>,
    pointer: Pos2,
    pressed: u32,
    wayland: bool,
    fingers: Vec<TouchId>,
    wheel: Wheel,
    touchpad: Touchpad,
    dropping: Option<AsyncRequestSerial>,
    error: Option<String>,
    next_update: Option<Instant>,
    prepared: bool,
    /// Whether a frame run ahead still waits for its redraw, which holds the next back.
    presents: presents::Presents,
    clipboard: Clipboard,
    preferences: SystemPreferences,
    proxy: EventLoopProxy,
    stopping: Stopping,
    openings: Openings,
    outcome: Outcome,
    #[cfg(all(
        unix,
        not(any(target_os = "android", target_os = "macos", target_os = "ios"))
    ))]
    x_server: Option<x_server::Server>,
}

impl Drop for Runner {
    fn drop(&mut self) {
        let finished = self.app.outcome();
        *self.outcome.borrow_mut() = Some(match self.error.take() {
            Some(error) => Err(error),
            None => finished,
        });
    }
}

struct WinitPlatform<'a> {
    surface: &'a mut Surface,
    clipboard: &'a mut Clipboard,
    event_loop: &'a dyn ActiveEventLoop,
    proxy: &'a EventLoopProxy,
}

impl PlatformHandle for WinitPlatform<'_> {
    fn copy(&mut self, clip: Clip) {
        self.clipboard.copy(clip);
    }

    fn paste(&mut self, formats: &[String], answer: PasteAnswer) {
        self.clipboard.paste(formats, answer);
    }

    fn open_link(&mut self, url: &str) -> Result<(), Unopened> {
        be_lib_window_services::links::open(url)
    }

    fn pick_file(&mut self, request: FilePickRequest, answer: FilePickAnswer) {
        file_picker::open(request, answer);
    }

    fn save_file(&mut self, request: FileSaveRequest, answer: FileSaveAnswer) {
        file_saver::open(request, answer);
    }

    fn show_window(
        &mut self,
        _window: be_lib_ui_types::WindowId,
        state: &WindowState,
        shown: &WindowState,
    ) {
        if state.cursor_image != shown.cursor_image {
            self.surface.image_cursor = state.cursor_image.as_ref().and_then(|image| {
                let (x, y) = image.hotspot;
                let source = CustomCursorSource::from_rgba(
                    image.rgba.to_vec(),
                    image.width as u16,
                    image.height as u16,
                    x as u16,
                    y as u16,
                )
                .ok()?;
                let cursor = self.event_loop.create_custom_cursor(source).ok()?;
                Some((image.clone(), cursor))
            });
        }
        let surface = &*self.surface;
        if state.requests.pointer_locked != shown.requests.pointer_locked {
            self.event_loop
                .listen_device_events(match state.requests.pointer_locked {
                    true => DeviceEvents::WhenFocused,
                    false => DeviceEvents::Never,
                });
            lock_pointer(
                &*surface.window,
                state.requests.pointer_locked && surface.focused,
            );
        }
        if (state.requests.cursor, state.requests.pointer_locked)
            != (shown.requests.cursor, shown.requests.pointer_locked)
            || state.cursor_image != shown.cursor_image
        {
            show_cursor(surface, state);
        }
        if let Some(request) = ime_request(state, shown) {
            let _ = surface.window.request_ime_update(request);
        }
        if let Some(title) = &state.appearance.title
            && state.appearance.title != shown.appearance.title
        {
            surface.window.set_title(title);
        }
        #[cfg(all(
            unix,
            not(any(target_os = "android", target_os = "macos", target_os = "ios"))
        ))]
        if state.appearance.clear_color != shown.appearance.clear_color {
            backdrop::set(&*surface.window, state.appearance.clear_color);
        }
    }

    fn set_fullscreen(&mut self, fullscreen: bool) {
        self.surface
            .window
            .set_fullscreen(fullscreen.then_some(Fullscreen::Borderless(None)));
    }

    fn raise_window(&mut self, _window: be_lib_ui_types::WindowId) {
        raise(&*self.surface.window);
    }

    fn publish_accessibility(
        &mut self,
        _window: be_lib_ui_types::WindowId,
        tree: &mut dyn FnMut() -> TreeUpdate,
    ) {
        self.surface.accessibility.update_if_active(tree);
    }

    fn waker(&self) -> Option<Waker> {
        let proxy = self.proxy.clone();
        Some(Waker::new(move || proxy.wake_up()))
    }

    fn surface(
        &self,
        window: be_lib_ui_types::WindowId,
    ) -> Option<be_lib_window_system::platform::Surface> {
        (window == be_lib_ui_types::WindowId::MAIN).then(|| {
            be_lib_window_system::platform::Surface::Native(
                Arc::new(self.surface.window.clone()) as Arc<dyn WindowHandle>
            )
        })
    }

    fn window_size(&self, window: be_lib_ui_types::WindowId) -> Option<(u32, u32)> {
        let size = self.surface.window.surface_size();
        (window == be_lib_ui_types::WindowId::MAIN).then_some((size.width, size.height))
    }

    fn provide(&self, setup: &mut Setup) {
        setup.provide(self.surface.window.clone());
        if let Ok(handle) = self.surface.window.window_handle() {
            setup.provide(NativeWindow(handle.as_raw()));
        }
    }
}

fn ime_request(window: &WindowState, shown: &WindowState) -> Option<ImeRequest> {
    fn typed(state: &WindowState) -> Option<&ImeArea> {
        state
            .requests
            .ime
            .as_ref()
            .filter(|area| area.keyboard.shown())
    }
    let (wanted, asked) = (typed(window), typed(shown));
    if wanted == asked {
        return None;
    }
    let Some(area) = wanted else {
        return Some(ImeRequest::Disable);
    };
    let data = ImeRequestData::default().with_cursor_area(
        LogicalPosition::new(area.cursor.min.x, area.cursor.min.y).into(),
        LogicalSize::new(area.cursor.width().max(1.0), area.cursor.height().max(1.0)).into(),
    );
    match asked {
        Some(_) => Some(ImeRequest::Update(data)),
        None => ImeEnableRequest::new(ImeCapabilities::new().with_cursor_area(), data)
            .map(ImeRequest::Enable),
    }
}

impl Runner {
    fn fail(&mut self, event_loop: &dyn ActiveEventLoop, error: impl ToString) {
        self.error = Some(error.to_string());
        self.exit(event_loop);
    }

    fn exit(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.app.exit();
        event_loop.exit();
    }

    /// Hands the app `input` in the main window, in physical pixels at the window's scale, as
    /// it happens now.
    fn push(&mut self, input: Input) {
        let scale = self
            .surface
            .as_ref()
            .map_or(1.0, |surface| surface.window.scale_factor() as f32);
        self.app.event(Event::Input {
            window: be_lib_ui_types::WindowId::MAIN,
            input,
            at: Instant::now(),
            scale,
        });
    }

    fn push_drag(&mut self, drag: FileDrag) {
        self.app.event(Event::FileDrag {
            window: be_lib_ui_types::WindowId::MAIN,
            drag,
        });
    }

    fn gesture(&mut self, gesture: Gesture, phase: winit::event::TouchPhase) {
        if let Some(gesture) = self.touchpad.event(gesture, phase) {
            self.push(Input::Touchpad(gesture));
        }
    }

    fn locked(&self) -> bool {
        self.app.windows()[0].state.requests.pointer_locked
            && self.surface.as_ref().is_some_and(|surface| surface.focused)
    }

    fn request_redraw(&mut self) {
        match &self.surface {
            Some(surface) if surface.shown => surface.window.request_redraw(),
            Some(_) => self.next_update = Some(Instant::now()),
            None => {}
        }
    }

    /// Asks for a frame at the window's next redraw, or without one where none comes (`presents`).
    fn request_frame(&mut self) {
        if self.surface.is_some() {
            self.presents.asked(Instant::now());
        }
        self.request_redraw();
    }

    /// Shows the window once the frame last run has something to see.
    fn reveal(&mut self) {
        let readiness = self.app.windows()[0].state.appearance.readiness;
        if let Some(surface) = &mut self.surface
            && !surface.shown
            && readiness != Readiness::Nothing
        {
            surface.shown = true;
            surface.window.set_visible(true);
        }
    }

    /// Presents the frame last run. Whether the window wants another present.
    fn present(&mut self) -> bool {
        self.reveal();
        self.app.present()
    }

    fn update(&mut self, event_loop: &dyn ActiveEventLoop) -> bool {
        let Some(surface) = &mut self.surface else {
            return false;
        };
        let mut platform = WinitPlatform {
            surface,
            clipboard: &mut self.clipboard,
            event_loop,
            proxy: &self.proxy,
        };
        let began = Instant::now();
        self.presents.started(began);
        self.app.windows()[0]
            .reports
            .utc_offset(be_lib_window_services::time_zone::utc_offset());
        let Some(frame) = self.app.frame(&mut platform) else {
            self.next_update = None;
            if self.app.exited() {
                event_loop.exit();
            }
            return false;
        };
        let refresh = match frame.unpaced {
            true => Duration::ZERO,
            false => self.app.refresh_interval().unwrap_or(UNKNOWN_REFRESH),
        };
        self.next_update = frame.wait().and_then(|wait| {
            presents::next_frame(wait, frame.pending, (began, refresh), Instant::now())
        });
        frame.pending
    }

    fn redraw(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.presents.redrawn();
        let prepared = std::mem::take(&mut self.prepared);
        if presents::redraw_runs_frame(
            prepared,
            self.app.has_events(),
            self.next_update,
            (self.presents.last_started(), self.app.refresh_interval()),
            Instant::now(),
        ) {
            self.update(event_loop);
        }
        if self.present() {
            self.request_redraw();
        }
    }

    /// Hands the app the window to draw into: as it first exists, and again after it was
    /// suspended.
    fn resume(&mut self, event_loop: &dyn ActiveEventLoop) -> Result<(), String> {
        let Some(surface) = &mut self.surface else {
            return Ok(());
        };
        let mut platform = WinitPlatform {
            surface,
            clipboard: &mut self.clipboard,
            event_loop,
            proxy: &self.proxy,
        };
        self.app.resumed(&mut platform)?;
        self.request_redraw();
        Ok(())
    }

    fn touch(
        &mut self,
        device: Option<DeviceId>,
        finger: FingerId,
        phase: TouchPhase,
        position: Option<PhysicalPosition<f64>>,
        force: Option<Force>,
    ) {
        let id = TouchId {
            device: hash(device),
            finger: finger.into_raw() as u64,
        };
        let held = self.fingers.contains(&id);
        match phase {
            TouchPhase::Start if !held => self.fingers.push(id),
            TouchPhase::Start => return,
            TouchPhase::End | TouchPhase::Cancel if held => {
                self.fingers.retain(|finger| *finger != id);
            }
            TouchPhase::Move if held => {}
            _ => return,
        }
        let pos = position.map_or(self.pointer, physical);
        self.push(Input::Touch {
            id,
            phase,
            pos,
            force: force.map(|force| force.normalized(None) as f32),
        });
    }

    fn pen(
        &mut self,
        phase: PenPhase,
        position: Option<PhysicalPosition<f64>>,
        kind: TabletToolKind,
        data: TabletToolData,
    ) {
        if let Some(position) = position {
            self.pointer = physical(position);
        }
        let pressure = data
            .force
            .map_or(0.0, |force| force.normalized(None) as f32);
        let tilt = data.tilt().map_or(Vec2::ZERO, |tilt| {
            vec2(f32::from(tilt.x), f32::from(tilt.y))
        });
        self.push(Input::Pen {
            phase,
            pos: self.pointer,
            pen: Pen {
                pressure,
                tilt,
                eraser: kind == TabletToolKind::Eraser,
            },
        });
    }

    fn pointer_event(&mut self, event: WindowEvent) {
        match event {
            WindowEvent::PointerEntered { position, kind, .. } => match kind {
                PointerKind::TabletTool(kind) => {
                    self.pen(
                        PenPhase::Move,
                        Some(position),
                        kind,
                        TabletToolData::default(),
                    );
                }
                PointerKind::Touch(_) => {}
                _ => {
                    self.pointer = physical(position);
                    self.push(Input::PointerMoved(self.pointer));
                }
            },
            WindowEvent::PointerMoved {
                device_id,
                position,
                source,
                ..
            } => match source {
                PointerSource::Touch { finger_id, force } => {
                    self.touch(
                        device_id,
                        finger_id,
                        TouchPhase::Move,
                        Some(position),
                        force,
                    );
                }
                PointerSource::TabletTool { kind, data } => {
                    self.pen(PenPhase::Move, Some(position), kind, data);
                }
                _ => {
                    self.pointer = physical(position);
                    if !self.locked() {
                        self.push(Input::PointerMoved(self.pointer));
                    }
                }
            },
            WindowEvent::PointerLeft {
                device_id,
                position,
                kind,
                ..
            } => match kind {
                PointerKind::Touch(finger) => {
                    self.touch(device_id, finger, TouchPhase::Cancel, position, None);
                }
                PointerKind::TabletTool(kind) => {
                    self.pen(PenPhase::Gone, position, kind, TabletToolData::default());
                }
                _ => {
                    self.push(Input::PointerLeft);
                    if self.wayland && std::mem::take(&mut self.pressed) > 0 {
                        self.push(Input::PointersCancelled);
                    }
                }
            },
            WindowEvent::PointerButton {
                device_id,
                state,
                position,
                button,
                ..
            } => {
                let pressed = state == ElementState::Pressed;
                match button {
                    ButtonSource::Touch { finger_id, force } => {
                        let phase = match pressed {
                            true => TouchPhase::Start,
                            false => TouchPhase::End,
                        };
                        self.touch(device_id, finger_id, phase, Some(position), force);
                    }
                    ButtonSource::TabletTool { kind, button, data } => {
                        let button = pen_button(button);
                        let phase = match pressed {
                            true => PenPhase::Down(button),
                            false => PenPhase::Up(button),
                        };
                        self.pen(phase, Some(position), kind, data);
                    }
                    ButtonSource::Mouse(button) => {
                        self.pointer = physical(position);
                        self.pressed = match pressed {
                            true => self.pressed.saturating_add(1),
                            false => self.pressed.saturating_sub(1),
                        };
                        if let Some(button) = pointer_button(button) {
                            self.push(Input::PointerButton {
                                pos: self.pointer,
                                button,
                                pressed,
                            });
                        }
                    }
                    ButtonSource::Unknown(code) if code >= BUTTON_EVDEV_FIRST => {
                        self.pointer = physical(position);
                        self.pressed = match pressed {
                            true => self.pressed.saturating_add(1),
                            false => self.pressed.saturating_sub(1),
                        };
                        let button = PointerButton::Other(code);
                        self.push(Input::PointerButton {
                            pos: self.pointer,
                            button,
                            pressed,
                        });
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

impl ApplicationHandler for Runner {
    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        #[cfg(all(
            unix,
            not(any(target_os = "android", target_os = "macos", target_os = "ios"))
        ))]
        if self
            .x_server
            .as_ref()
            .is_some_and(x_server::Server::is_gone)
        {
            return self.fail(event_loop, "the X server is gone");
        }
        let now = Instant::now();
        let next = |runner: &Self| {
            let next = [runner.next_update, runner.presents.without_redraw()];
            next.into_iter().flatten().min()
        };
        let due = self.app.has_events() || next(self).is_some_and(|deadline| deadline <= now);
        // A frame run ahead whose redraw has not come holds this one back: the redraw runs it,
        // with whatever arrives until then (`presents`).
        let held = due && !self.presents.may_run(now);
        let ran = due && !held;
        let pending = ran && self.update(event_loop);
        if pending {
            match self.surface.as_ref().is_some_and(|surface| surface.shown) {
                true => {
                    self.prepared = true;
                    self.presents.ran_ahead(now);
                    self.request_redraw();
                }
                false if self.present() => self.request_redraw(),
                false => {}
            }
        } else if ran {
            // Nothing to present, as in a window taken for one no one sees.
            self.reveal();
        }
        let deadline = match held {
            true => self.presents.held_until(),
            false => next(self),
        };
        event_loop.set_control_flow(match deadline {
            Some(deadline) => ControlFlow::WaitUntil(deadline),
            None => ControlFlow::Wait,
        });
    }

    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            use winit::platform::wayland::ActiveEventLoopExtWayland;
            self.wayland = event_loop.is_wayland();
        }
        if self.surface.is_some() {
            if let Err(error) = self.resume(event_loop) {
                self.fail(event_loop, error);
            }
            return;
        }
        let attributes = WindowAttributes::default()
            .with_title(
                self.app.windows()[0]
                    .state
                    .appearance
                    .title
                    .clone()
                    .unwrap_or_default(),
            )
            .with_visible(false)
            .with_surface_size(LogicalSize::new(self.size.x, self.size.y));
        #[cfg(all(unix, not(target_os = "macos")))]
        let attributes = match &self.program_id {
            Some(program_id) => attributes.with_platform_attributes(Box::new(
                winit::platform::wayland::WindowAttributesWayland::default()
                    .with_name(program_id, program_id),
            )),
            None => attributes,
        };
        let window: Arc<dyn Window> = match event_loop.create_window(attributes) {
            Ok(window) => Arc::from(window),
            Err(error) => return self.fail(event_loop, error),
        };
        let accessibility = Accessibility::new(&*window, self.proxy.clone());
        let touch = be_lib_window_system::touch_cursor::image(window.scale_factor() as f32);
        let touch_cursor = CustomCursorSource::from_rgba(
            touch.rgba.to_vec(),
            touch.width as u16,
            touch.height as u16,
            touch.hotspot.0 as u16,
            touch.hotspot.1 as u16,
        )
        .ok()
        .and_then(|source| event_loop.create_custom_cursor(source).ok());
        self.app.windows()[0]
            .reports
            .scaled(window.scale_factor() as f32);
        report_refresh(&self.app.windows()[0].reports, &*window);
        self.preferences.window_theme(window.theme());
        self.preferences.read_system();
        let proxy = self.proxy.clone();
        self.preferences.watch_desktop(move || proxy.wake_up());
        self.app.windows()[0]
            .reports
            .system_preferences(self.preferences.layer());
        #[cfg(all(
            unix,
            not(any(target_os = "android", target_os = "macos", target_os = "ios"))
        ))]
        {
            use winit::raw_window_handle::HasDisplayHandle as _;

            backdrop::fresh(&*window);
            if let Ok(display) = event_loop.owned_display_handle().display_handle() {
                self.x_server = x_server::Server::outlive(display.as_raw());
            }
        }
        self.surface = Some(Surface {
            window,
            shown: false,
            touch_cursor,
            image_cursor: None,
            fullscreen: false,
            focused: true,
            accessibility,
        });
        if let Err(error) = self.resume(event_loop) {
            self.fail(event_loop, error);
        }
    }

    fn destroy_surfaces(&mut self, _event_loop: &dyn ActiveEventLoop) {
        self.app.suspended(be_lib_ui_types::WindowId::MAIN);
    }

    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        if let Some(left) = self.stopping.take() {
            self.app.stopped(left);
            if self.app.exited() {
                return event_loop.exit();
            }
        }
        for opened in self.openings.take() {
            // The system raises no window for a program started again.
            if let (None, Some(surface)) = (opened.window, &self.surface) {
                raise(&*surface.window);
            }
            self.app.event(Event::Opened(opened));
        }
        self.app.windows()[0]
            .reports
            .system_preferences(self.preferences.layer());
        self.prepared = false;
        self.request_frame();
        let Some(surface) = &self.surface else {
            return;
        };
        for request in surface.accessibility.take_requests() {
            let request = match request {
                Request::InitialTree => AccessibilityRequest::InitialTree,
                Request::Action(request) => AccessibilityRequest::Action(request),
                Request::Deactivated => AccessibilityRequest::Deactivated,
            };
            self.app
                .accessibility(be_lib_ui_types::WindowId::MAIN, request);
        }
    }

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let window = self.surface.as_ref().map(|surface| surface.window.id());
        if window != Some(window_id) {
            return;
        }
        if let Some(surface) = &mut self.surface {
            surface.accessibility.window_event(&*surface.window, &event);
        }
        if !matches!(event, WindowEvent::RedrawRequested) {
            self.prepared = false;
        }
        match event {
            WindowEvent::CloseRequested => match self.app.close_requested() {
                true => event_loop.exit(),
                false => self.request_frame(),
            },
            WindowEvent::Destroyed => self.exit(event_loop),
            WindowEvent::SurfaceResized(size) => {
                if let Some(surface) = &mut self.surface {
                    let reports = &self.app.windows()[0].reports;
                    let fullscreen = surface.window.fullscreen().is_some();
                    if std::mem::replace(&mut surface.fullscreen, fullscreen) != fullscreen {
                        reports.fullscreen(fullscreen);
                    }
                    reports.resized(size.width, size.height);
                }
                // Draw at the new size now, in answer to the resize, not at a redraw a frame
                // later: until then the system shows the grown part of the window as it likes
                // (black on X11 and Windows) or the last frame scaled.
                if self.surface.is_some() {
                    self.redraw(event_loop);
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.app.windows()[0].reports.scaled(scale_factor as f32);
                if let Some(surface) = &self.surface {
                    report_refresh(&self.app.windows()[0].reports, &*surface.window);
                }
                self.request_redraw();
            }
            WindowEvent::Moved(_) => {
                if let Some(surface) = &self.surface {
                    report_refresh(&self.app.windows()[0].reports, &*surface.window);
                }
            }
            WindowEvent::Focused(focused) => {
                if !focused {
                    self.pressed = 0;
                    self.push(Input::PointersCancelled);
                }
                if focused {
                    self.preferences.read_system();
                    self.app.windows()[0]
                        .reports
                        .system_preferences(self.preferences.layer());
                }
                if let Some(surface) = &mut self.surface {
                    surface.focused = focused;
                    let state = &self.app.windows()[0].state;
                    if state.requests.pointer_locked {
                        lock_pointer(&*surface.window, focused);
                        show_cursor(surface, state);
                    }
                }
                self.push(Input::Focus(focused));
                if focused {
                    self.app.lifecycle(Lifecycle::Focused);
                }
            }
            // One not shown yet isn't taken for one its person left.
            WindowEvent::Occluded(true) if self.surface.as_ref().is_some_and(|it| !it.shown) => {}
            WindowEvent::Occluded(occluded) => {
                self.app.lifecycle(match occluded {
                    true => Lifecycle::Background { may_end: false },
                    false => Lifecycle::Foreground,
                });
            }
            WindowEvent::ThemeChanged(theme) => {
                self.preferences.window_theme(Some(theme));
                self.app.windows()[0]
                    .reports
                    .system_preferences(self.preferences.layer());
                self.request_redraw();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                let state = modifiers.state();
                self.push(Input::Modifiers(Modifiers::with_meta(
                    state.alt_key(),
                    state.control_key(),
                    state.shift_key(),
                    state.meta_key(),
                    cfg!(target_os = "macos"),
                )));
            }
            WindowEvent::PointerEntered { .. }
            | WindowEvent::PointerMoved { .. }
            | WindowEvent::PointerLeft { .. }
            | WindowEvent::PointerButton { .. } => {
                self.pointer_event(event);
            }
            WindowEvent::MouseWheel { delta, phase, .. } => {
                let wheeled = self.wheel.event(phase, Instant::now());
                if wheeled == Wheeled::Ignore {
                    return;
                }
                if wheeled == Wheeled::StartAndScroll {
                    self.push(Input::ScrollStarted);
                }
                self.push(Input::Scroll(match delta {
                    MouseScrollDelta::LineDelta(x, y) => ScrollDelta::Lines(vec2(x, y)),
                    MouseScrollDelta::PixelDelta(position) => {
                        ScrollDelta::Pixels(physical(position).to_vec2())
                    }
                    _ => return,
                }));
                if wheeled == Wheeled::ScrollAndEnd {
                    self.push(Input::ScrollEnded);
                }
            }
            WindowEvent::PinchGesture { delta, phase, .. } => {
                self.gesture(Gesture::Pinch(delta), phase);
                if delta.is_finite() {
                    self.push(Input::Zoom(1.0 + delta as f32));
                }
            }
            WindowEvent::PanGesture { delta, phase, .. } => {
                self.gesture(Gesture::Pan(vec2(delta.x, delta.y)), phase);
            }
            WindowEvent::RotationGesture { delta, phase, .. } => {
                self.gesture(Gesture::Rotation(delta), phase);
            }
            WindowEvent::HoldGesture { phase, .. } => self.gesture(Gesture::Hold, phase),
            WindowEvent::KeyboardInput {
                is_synthetic: true,
                event,
                ..
            } if event.state == ElementState::Pressed => {}
            WindowEvent::KeyboardInput { event, .. } => {
                let evdev = evdev(event.physical_key);
                let key = logical_key(
                    &event.key_without_modifiers,
                    evdev.and_then(Key::from_evdev),
                );
                self.push(Input::Key(Keystroke {
                    key,
                    pressed: event.state == ElementState::Pressed,
                    repeat: event.repeat,
                    evdev,
                    // Text only as it is typed, as every platform hands it: not again as the
                    // key comes up, nor a control character for Escape, Enter or Tab, which
                    // the key names.
                    text: event
                        .text
                        .filter(|text| {
                            event.state == ElementState::Pressed
                                && !text.chars().any(char::is_control)
                        })
                        .map(|text| text.to_string()),
                }));
            }
            WindowEvent::Ime(Ime::Enabled) => self.push(Input::Ime(ImeEvent::Enabled)),
            WindowEvent::Ime(Ime::Preedit(text, _)) => {
                self.push(Input::Ime(ImeEvent::SetComposingText(text)));
            }
            WindowEvent::Ime(Ime::Commit(text)) => {
                self.push(Input::Ime(ImeEvent::CommitText(text)))
            }
            WindowEvent::Ime(Ime::Disabled) => {
                self.push(Input::Ime(ImeEvent::SetComposingText(String::new())));
                self.push(Input::Ime(ImeEvent::Disabled));
            }
            WindowEvent::DragEntered { id, position } => {
                let files = event_loop
                    .data_transfer(id)
                    .is_ok_and(|transfer| transfer.has_type(&TypeHint::UriList));
                if files
                    && event_loop
                        .set_valid_dnd_actions(id, &[DndAction::Copy])
                        .is_ok()
                {
                    // Where the files are is the pointer's: no pointer moves come while the
                    // system carries them.
                    if let Some(position) = position {
                        self.pointer = physical(position);
                        self.push(Input::PointerMoved(self.pointer));
                    }
                    self.push_drag(FileDrag::Hovered);
                }
            }
            WindowEvent::DragPosition { position, .. } => {
                self.pointer = physical(position);
                self.push(Input::PointerMoved(self.pointer));
            }
            WindowEvent::DragLeft { .. } => {
                self.dropping = None;
                self.push_drag(FileDrag::Cancelled);
            }
            WindowEvent::DragDropped { id, .. } => {
                self.dropping = event_loop.fetch_data_transfer(id, &TypeHint::UriList).ok();
                if self.dropping.is_none() {
                    self.push_drag(FileDrag::Cancelled);
                }
            }
            WindowEvent::DataTransferReceived { serial, value, .. }
                if self.dropping == Some(serial) =>
            {
                self.dropping = None;
                let paths = value.try_as_file_paths().unwrap_or_default();
                if paths.is_empty() {
                    self.push_drag(FileDrag::Cancelled);
                }
                for path in paths {
                    let name = path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or_default()
                        .to_owned();
                    self.push_drag(FileDrag::Dropped(DroppedFile {
                        name,
                        source: FileSource::Path(path),
                    }));
                }
            }
            WindowEvent::RedrawRequested => self.redraw(event_loop),
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &dyn ActiveEventLoop,
        _device: Option<DeviceId>,
        event: DeviceEvent,
    ) {
        let DeviceEvent::PointerMotion { delta } = event else {
            return;
        };
        if !self.locked() {
            return;
        }
        self.push(Input::PointerMotion(vec2(delta.0 as f32, delta.1 as f32)));
    }
}

fn hash(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn physical(position: PhysicalPosition<f64>) -> Pos2 {
    pos2(position.x as f32, position.y as f32)
}

fn pen_button(button: TabletToolButton) -> PointerButton {
    match button {
        TabletToolButton::Contact => PointerButton::Primary,
        TabletToolButton::Barrel => PointerButton::Secondary,
        TabletToolButton::Other(code) => Option::<MouseButton>::from(button)
            .and_then(pointer_button)
            .unwrap_or(PointerButton::Other(code)),
    }
}

fn pointer_button(button: MouseButton) -> Option<PointerButton> {
    match button {
        MouseButton::Left => Some(PointerButton::Primary),
        MouseButton::Right => Some(PointerButton::Secondary),
        MouseButton::Middle => Some(PointerButton::Middle),
        MouseButton::Back => Some(PointerButton::Back),
        MouseButton::Forward => Some(PointerButton::Forward),
        button => Some(PointerButton::Other(BUTTON_EVDEV_FIRST + button as u16)),
    }
}

fn cursor(icon: CursorIcon) -> Option<winit::cursor::CursorIcon> {
    Some(match icon {
        CursorIcon::Default => winit::cursor::CursorIcon::Default,
        CursorIcon::Crosshair | CursorIcon::Touch => winit::cursor::CursorIcon::Crosshair,
        CursorIcon::Grab => winit::cursor::CursorIcon::Grab,
        CursorIcon::Grabbing => winit::cursor::CursorIcon::Grabbing,
        CursorIcon::NotAllowed => winit::cursor::CursorIcon::NotAllowed,
        CursorIcon::PointingHand => winit::cursor::CursorIcon::Pointer,
        CursorIcon::ResizeHorizontal => winit::cursor::CursorIcon::EwResize,
        CursorIcon::ResizeVertical => winit::cursor::CursorIcon::NsResize,
        CursorIcon::ResizeNeSw => winit::cursor::CursorIcon::NeswResize,
        CursorIcon::ResizeNwSe => winit::cursor::CursorIcon::NwseResize,
        CursorIcon::Text => winit::cursor::CursorIcon::Text,
        CursorIcon::Wait => winit::cursor::CursorIcon::Wait,
        CursorIcon::Move => winit::cursor::CursorIcon::Move,
        CursorIcon::Progress => winit::cursor::CursorIcon::Progress,
        CursorIcon::Help => winit::cursor::CursorIcon::Help,
        CursorIcon::Alias => winit::cursor::CursorIcon::Alias,
        CursorIcon::ContextMenu => winit::cursor::CursorIcon::ContextMenu,
        CursorIcon::Cell => winit::cursor::CursorIcon::Cell,
        CursorIcon::VerticalText => winit::cursor::CursorIcon::VerticalText,
        CursorIcon::Copy => winit::cursor::CursorIcon::Copy,
        CursorIcon::NoDrop => winit::cursor::CursorIcon::NoDrop,
        CursorIcon::AllScroll => winit::cursor::CursorIcon::AllScroll,
        CursorIcon::ZoomIn => winit::cursor::CursorIcon::ZoomIn,
        CursorIcon::ZoomOut => winit::cursor::CursorIcon::ZoomOut,
        CursorIcon::ResizeColumn => winit::cursor::CursorIcon::ColResize,
        CursorIcon::ResizeRow => winit::cursor::CursorIcon::RowResize,
        CursorIcon::ResizeNorth => winit::cursor::CursorIcon::NResize,
        CursorIcon::ResizeEast => winit::cursor::CursorIcon::EResize,
        CursorIcon::ResizeSouth => winit::cursor::CursorIcon::SResize,
        CursorIcon::ResizeWest => winit::cursor::CursorIcon::WResize,
        CursorIcon::ResizeNorthEast => winit::cursor::CursorIcon::NeResize,
        CursorIcon::ResizeNorthWest => winit::cursor::CursorIcon::NwResize,
        CursorIcon::ResizeSouthEast => winit::cursor::CursorIcon::SeResize,
        CursorIcon::ResizeSouthWest => winit::cursor::CursorIcon::SwResize,
        CursorIcon::None => return None,
    })
}

fn evdev(physical: PhysicalKey) -> Option<u32> {
    match physical {
        PhysicalKey::Code(code) => Key::evdev_from_code(&code.to_string()),
        PhysicalKey::Unidentified(NativeKeyCode::Xkb(code)) => code.checked_sub(8),
        PhysicalKey::Unidentified(NativeKeyCode::Android(code)) => Some(code),
        PhysicalKey::Unidentified(_) => None,
    }
}

fn logical_key(logical: &winit::keyboard::Key, physical: Option<Key>) -> Option<Key> {
    use winit::keyboard::Key as Winit;
    let apple = cfg!(target_os = "macos");
    match logical {
        Winit::Named(named) => Key::from_value(&named.to_string(), physical, apple),
        Winit::Character(text) => Key::from_value(text, physical, apple),
        Winit::Unidentified(winit::keyboard::NativeKey::Xkb(XKB_AUDIO_MIC_MUTE)) => {
            Some(Key::MicMute)
        }
        Winit::Unidentified(_) | Winit::Dead(_) => physical,
    }
}

fn show_cursor(surface: &Surface, state: &WindowState) {
    let window = &surface.window;
    let locked = state.requests.pointer_locked && surface.focused;
    if state.requests.cursor == CursorIcon::Touch
        && let Some(touch) = &surface.touch_cursor
    {
        window.set_cursor(touch.clone().into());
        window.set_cursor_visible(!locked);
        return;
    }
    if let Some((_, image)) = surface
        .image_cursor
        .as_ref()
        .filter(|(image, _)| state.cursor_image.as_ref() == Some(image))
    {
        window.set_cursor(image.clone().into());
        window.set_cursor_visible(!locked);
        return;
    }
    match cursor(state.requests.cursor) {
        Some(icon) => {
            window.set_cursor(icon.into());
            window.set_cursor_visible(!locked);
        }
        None => window.set_cursor_visible(false),
    }
}

fn lock_pointer(window: &dyn Window, locked: bool) {
    let grab = match locked {
        true => CursorGrabMode::Locked,
        false => CursorGrabMode::None,
    };
    if window.set_cursor_grab(grab).is_err() && locked {
        let _ = window.set_cursor_grab(CursorGrabMode::Confined);
    }
    window.set_cursor_visible(!locked);
}

fn report_refresh(
    reports: &be_lib_window_system::window::WindowReports,
    window: &dyn winit::window::Window,
) {
    let refresh = window
        .current_monitor()
        .and_then(|monitor| monitor.current_video_mode())
        .and_then(|mode| mode.refresh_rate_millihertz());
    if let Some(millihertz) = refresh {
        reports.refreshes_every(Duration::from_secs_f64(
            1000.0 / f64::from(millihertz.get()),
        ));
    }
}
