use std::time::{Duration, Instant};

use be_lib_ui_types::KeyboardConfig;
use smithay::backend::renderer::utils::{RendererSurfaceStateUserData, on_commit_buffer_handler};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use smithay::backend::allocator::dmabuf::Dmabuf;
use smithay::backend::allocator::{Buffer as _, Format};
use smithay::backend::drm::DrmDeviceFd;
use smithay::delegate_compositor;
use smithay::delegate_dmabuf;
use smithay::delegate_drm_syncobj;
use smithay::utils::DeviceFd;
use smithay::wayland::compositor::{
    Blocker, BlockerState, BufferAssignment, SurfaceAttributes, add_blocker, add_pre_commit_hook,
};
use smithay::wayland::dmabuf::{
    DmabufFeedbackBuilder, DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier, get_dmabuf,
};
use smithay::wayland::drm_syncobj::{
    DrmSyncobjCachedState, DrmSyncobjHandler, DrmSyncobjState, supports_syncobj_eventfd,
};

use crate::activation::Activation;
use crate::decoration::{Decorations, server_side};
use crate::focus::KeyboardFocus;
use crate::idle::Idle;
use crate::presentation::Presentation;
use crate::selection::Selection;
use crate::server::{Waiter, readable};
use crate::shortcuts_inhibit::Shortcuts;
use crate::toplevel_icon::ToplevelIcons;
use crate::xwayland::XWaylandState;
use smithay::backend::input::{Axis, AxisSource};
use smithay::delegate_cursor_shape;
use smithay::delegate_data_device;
use smithay::delegate_fractional_scale;
use smithay::delegate_output;
use smithay::delegate_shm;
use smithay::delegate_viewporter;
use smithay::delegate_xdg_shell;
use smithay::desktop::{
    PopupGrab, PopupKeyboardGrab, PopupKind, PopupManager, PopupPointerGrab, PopupUngrabStrategy,
    Window, WindowSurfaceType, find_popup_root_surface,
};
use smithay::input::keyboard::{FilterResult, KeyboardHandle, Keycode, XkbConfig};
use smithay::input::pointer::{
    AxisFrame, ButtonEvent, CursorImageStatus, Focus, MotionEvent, PointerHandle,
};
use smithay::input::{Seat, SeatHandler, SeatState};
use smithay::reexports::calloop::LoopHandle;
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;
use smithay::reexports::wayland_server::backend::{ClientData, ClientId, DisconnectReason};
use smithay::reexports::wayland_server::protocol::wl_buffer::WlBuffer;
use smithay::reexports::wayland_server::protocol::wl_seat::WlSeat;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{Client, DisplayHandle, Resource};
use smithay::utils::{Logical, Point, Rectangle, SERIAL_COUNTER, Serial, Size};
use smithay::wayland::buffer::BufferHandler;
use smithay::wayland::compositor::{
    CompositorClientState, CompositorHandler, CompositorState, TraversalAction, get_parent,
    with_states, with_surface_tree_upward,
};
use smithay::wayland::cursor_shape::CursorShapeManagerState;
use smithay::wayland::fractional_scale::{FractionalScaleHandler, FractionalScaleManagerState};
use smithay::wayland::output::{OutputHandler, OutputManagerState};
use smithay::wayland::seat::WaylandFocus;
use smithay::wayland::shell::PingError;
use smithay::wayland::shell::xdg::ShellClient;
use smithay::wayland::shell::xdg::{
    PopupSurface, PositionerState, SurfaceCachedState, ToplevelSurface, XdgShellHandler,
    XdgShellState, XdgToplevelSurfaceData,
};
use smithay::wayland::shm::{ShmHandler, ShmState};
use smithay::wayland::viewporter::ViewporterState;
use smithay::wayland::xdg_foreign::XdgForeignState;
use smithay::xwayland::XWaylandClientData;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WindowId(pub u64);

/// The axis value of one wheel notch: libinput's 15 degrees, which clients
/// read from every compositor that passes libinput's values on.
const WHEEL_NOTCH: f64 = 15.0;

pub const PING_TIMEOUT: Duration = Duration::from_secs(3);
/// How long the notice that closing a window again ends it is up before closing it does: sooner,
/// nobody read it, as with the second press of a double click.
pub const NOTICE_READ: Duration = Duration::from_secs(1);

struct Ping {
    client: ClientId,
    sent: Instant,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ServerEvent {
    Opened(WindowId),
    Closed(WindowId),
    Titled(WindowId, String),
    Changed(WindowId),
    Committed(WindowId),
    Unmapped(WindowId),
    Fullscreen(WindowId, bool),
    Activated(WindowId),
    Grabbed(WindowId, Grab),
    Menu(WindowId, beui::Vec2),
    Minimized(WindowId),
    Rang(WindowId),
    /// Something the compositor runs stopped for good, said for the person.
    Failed(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grab {
    Move,
    Resize(beui::WindowEdge),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub surface: WlSurface,
    pub rect: Rectangle<f64, Logical>,
    pub source: Rectangle<f64, Logical>,
    pub buffer: Size<f64, Logical>,
    pub popup: bool,
    pub alpha: f32,
}

pub(crate) struct ClientWindow {
    pub(crate) id: WindowId,
    pub(crate) window: Window,
    pub(crate) title: String,
    pub(crate) fullscreen: bool,
    pub(crate) maximized: bool,
    pub(crate) hidden: bool,
    /// Where its top-left corner shows in the compositor's space: that of where it shows
    /// (`shown`), which an X11 window is configured at.
    pub(crate) position: Point<i32, Logical>,
    /// From its own logical pixels to the compositor's space, as its place shows it: moved, and
    /// zoomed or turned where its host shows it so (a root's layer). Its popups fit the screen
    /// as it shows there.
    pub(crate) placed: be_lib_layers::Affine,
    pub(crate) chosen: Option<Size<i32, Logical>>,
    pub(crate) entered: Option<String>,
    pub(crate) mapped: bool,
}

impl ClientWindow {
    /// Where it shows in the compositor's space: what its place covers of it.
    pub(crate) fn shown(&self) -> Rectangle<i32, Logical> {
        let size = self.window.geometry().size;
        let own =
            beui::Rect::from_min_size(beui::Pos2::ZERO, beui::vec2(size.w as f32, size.h as f32));
        rectangle(self.placed.bounds(own))
    }

    /// `rect` of the compositor's space in its own logical pixels: what it covers of them as its
    /// place shows it.
    pub(crate) fn local(&self, rect: Rectangle<i32, Logical>) -> Rectangle<i32, Logical> {
        let Some(back) = self.placed.inverse() else {
            return Rectangle::new(rect.loc - self.position, rect.size);
        };
        let rect = beui::Rect::from_min_size(
            beui::pos2(rect.loc.x as f32, rect.loc.y as f32),
            beui::vec2(rect.size.w as f32, rect.size.h as f32),
        );
        rectangle(back.bounds(rect))
    }
}

/// `rect` in whole logical pixels, its corners rounded.
fn rectangle(rect: beui::Rect) -> Rectangle<i32, Logical> {
    let min = (rect.min.x.round() as i32, rect.min.y.round() as i32);
    let max = (rect.max.x.round() as i32, rect.max.y.round() as i32);
    Rectangle::new(min.into(), (max.0 - min.0, max.1 - min.1).into())
}

#[derive(Default)]
pub struct ClientState {
    pub compositor: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

pub type DmabufCheck = Box<dyn FnMut(&Dmabuf) -> bool>;

pub struct State {
    pub(crate) handle: DisplayHandle,
    waiter: Waiter,
    blocked: Vec<Blocked>,
    dmabuf: DmabufState,
    dmabuf_formats: Vec<Format>,
    dmabuf_check: Option<DmabufCheck>,
    syncobj: Option<DrmSyncobjState>,
    decorations: Decorations,
    pub(crate) idle: Idle,
    pub(crate) foreign: XdgForeignState,
    pub(crate) toplevel_list: crate::toplevel_list::ToplevelList,
    pub(crate) icons: ToplevelIcons,
    pub(crate) shortcuts: Shortcuts,
    pub(crate) presentation: Presentation,
    pub(crate) activation: Activation,
    pub(crate) text_inputs: crate::text_input::TextInputs,
    pub(crate) placeless: crate::layout::Placeless,
    pub(crate) start: Instant,
    compositor: CompositorState,
    xdg_shell: XdgShellState,
    shm: ShmState,
    seat_state: SeatState<State>,
    pub(crate) selection: Selection,
    pub(crate) seat: Seat<State>,
    pub(crate) heads: Vec<crate::heads::Head>,
    popups: PopupManager,
    popup_grab: Option<PopupGrab<State>>,
    pub(crate) windows: Vec<ClientWindow>,
    pub(crate) next_window: u64,
    pub(crate) events: Vec<ServerEvent>,
    committed: Vec<WlSurface>,
    pub(crate) cursor: CursorImageStatus,
    fullscreen_on: Vec<(WindowId, Rectangle<i32, Logical>)>,
    pub(crate) pointer_window: Option<WindowId>,
    pub(crate) pointer_target: Option<(WindowId, Point<f64, Logical>)>,
    buttons: Vec<u32>,
    /// Fingers are on a trackpad, scrolling, between `ScrollStarted` and
    /// `ScrollEnded`.
    fingers_scrolling: bool,
    /// How the touchpad gesture in progress ends when it is cancelled.
    pub(crate) gesture_end: Option<beui::TouchpadGesture>,
    pub(crate) keyboard_window: Option<WindowId>,
    pings: Vec<Ping>,
    unresponsive: Vec<ClientId>,
    /// The windows asked to close since their client stopped responding: closing one again ends it.
    close_ends: Vec<(WindowId, Instant)>,
    disconnected: Vec<ClientId>,
    pub(crate) xwayland: XWaylandState,
    pub(crate) tablet: crate::tablet::Tablet,
    pub(crate) touch: crate::touch::Touch,
    pub(crate) constraints: crate::pointer::Constraints,
    /// The window with the keyboard while what it holds is taken back (`take_back`).
    pub(crate) taken_back: Option<WindowId>,
}

pub(crate) type SurfaceAt = (WlSurface, Point<f64, Logical>);

/// Window ids start from the compositor's start time in microseconds, so an id never names
/// two windows across runs and a saved placeholder's window id is only adopted by that window.
fn first_window() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| u64::try_from(since.as_micros()).unwrap_or(0))
        .max(1)
}

impl State {
    pub fn new(
        handle: &DisplayHandle,
        waiter: Waiter,
        loop_handle: LoopHandle<'static, State>,
    ) -> Self {
        let compositor = CompositorState::new::<Self>(handle);
        let xdg_shell = XdgShellState::new_with_capabilities::<Self>(
            handle,
            [
                xdg_toplevel::WmCapabilities::Fullscreen,
                xdg_toplevel::WmCapabilities::Minimize,
                xdg_toplevel::WmCapabilities::WindowMenu,
            ],
        );
        let shm = ShmState::new::<Self>(handle, Vec::new());
        let selection = Selection::new(handle);
        let decorations = Decorations::new(handle);
        crate::dialog::create(handle);
        let idle = Idle::new(handle);
        crate::content_type::create(handle);
        crate::single_pixel::create(handle);
        crate::tearing::create(handle);
        crate::text_input::create(handle);
        crate::pointer::create(handle);
        crate::bell::create(handle);
        crate::alpha::create(handle);
        crate::pacing::create(handle);
        let presentation = Presentation::new(handle);
        let activation = Activation::new(handle);
        CursorShapeManagerState::new::<Self>(handle);
        ViewporterState::new::<Self>(handle);
        FractionalScaleManagerState::new::<Self>(handle);
        OutputManagerState::new_with_xdg_output::<Self>(handle);
        let mut seat_state = SeatState::new();
        let mut seat = seat_state.new_wl_seat(handle, "seat0");
        seat.add_keyboard(XkbConfig::default(), 600, 25)
            .expect("the default keymap compiles");
        seat.add_pointer();
        let xwayland = XWaylandState::new(handle, loop_handle);
        let mut state = Self {
            waiter,
            blocked: Vec::new(),
            dmabuf: DmabufState::new(),
            dmabuf_formats: Vec::new(),
            dmabuf_check: None,
            syncobj: None,
            decorations,
            idle,
            foreign: XdgForeignState::new::<Self>(handle),
            toplevel_list: crate::toplevel_list::ToplevelList::new(handle),
            icons: ToplevelIcons::new(handle),
            shortcuts: Shortcuts::new(handle),
            presentation,
            activation,
            text_inputs: Default::default(),
            placeless: Default::default(),
            handle: handle.clone(),
            start: Instant::now(),
            compositor,
            xdg_shell,
            shm,
            seat_state,
            selection,
            seat,
            heads: Vec::new(),
            popups: PopupManager::default(),
            popup_grab: None,
            windows: Vec::new(),
            next_window: first_window(),
            events: Vec::new(),
            committed: Vec::new(),
            cursor: CursorImageStatus::default_named(),
            fullscreen_on: Vec::new(),
            pointer_window: None,
            pointer_target: None,
            buttons: Vec::new(),
            fingers_scrolling: false,
            gesture_end: None,
            keyboard_window: None,
            pings: Vec::new(),
            unresponsive: Vec::new(),
            close_ends: Vec::new(),
            disconnected: Vec::new(),
            xwayland,
            tablet: crate::tablet::Tablet::new(handle),
            touch: crate::touch::Touch::default(),
            constraints: crate::pointer::Constraints::default(),
            taken_back: None,
        };
        state.set_heads(vec![crate::heads::HeadSpec {
            id: "be-wayland".to_owned(),
            name: "Nested".to_owned(),
            rect: Rectangle::from_size((1280, 800).into()),
            scale: 1.0,
        }]);
        state
    }

    pub fn decorations(&self) -> &Decorations {
        &self.decorations
    }

    pub fn waiter(&self) -> &Waiter {
        &self.waiter
    }

    pub fn enable_dmabuf(
        &mut self,
        formats: Vec<Format>,
        render_node: Option<u64>,
        check: Option<DmabufCheck>,
    ) {
        if formats.is_empty() {
            return;
        }
        self.dmabuf_formats = formats.clone();
        self.dmabuf_check = check;
        let handle = self.handle.clone();
        let feedback = render_node.and_then(|node| {
            DmabufFeedbackBuilder::new(node, formats.clone())
                .build()
                .ok()
        });
        match feedback {
            Some(feedback) => {
                self.dmabuf
                    .create_global_with_default_feedback::<Self>(&handle, &feedback);
            }
            None => {
                self.dmabuf.create_global::<Self>(&handle, formats);
            }
        }
    }

    pub fn enable_explicit_sync(&mut self, render_node: u64) -> bool {
        let Some(path) = device_path(render_node) else {
            return false;
        };
        let opened = rustix::fs::open(
            &path,
            rustix::fs::OFlags::RDWR | rustix::fs::OFlags::CLOEXEC,
            rustix::fs::Mode::empty(),
        );
        let Ok(fd) = opened else {
            return false;
        };
        let device = DrmDeviceFd::new(DeviceFd::from(fd));
        if !supports_syncobj_eventfd(&device) {
            return false;
        }
        self.syncobj = Some(DrmSyncobjState::new::<Self>(&self.handle, device));
        true
    }

    pub fn explicit_sync(&self) -> bool {
        self.syncobj.is_some()
    }

    fn pre_commit(&mut self, surface: &WlSurface) {
        let acquire = with_states(surface, |states| {
            states
                .cached_state
                .get::<DrmSyncobjCachedState>()
                .pending()
                .acquire_point
                .clone()
        });
        if let Some(acquire) = acquire {
            if let Ok(fd) = acquire.eventfd() {
                self.block_on(surface, fd.as_fd());
            }
            return;
        }
        let dmabuf = with_states(surface, |states| {
            let mut cached = states.cached_state.get::<SurfaceAttributes>();
            match cached.pending().buffer.as_ref() {
                Some(BufferAssignment::NewBuffer(buffer)) => get_dmabuf(buffer).cloned().ok(),
                _ => None,
            }
        });
        if let Some(dmabuf) = dmabuf {
            for fd in dmabuf.handles() {
                self.block_on(surface, fd);
            }
        }
    }

    fn block_on(&mut self, surface: &WlSurface, fd: BorrowedFd<'_>) {
        if readable(fd) {
            return;
        }
        let (Some(client), Ok(watched), Ok(kept)) = (
            surface.client(),
            fd.try_clone_to_owned(),
            fd.try_clone_to_owned(),
        ) else {
            return;
        };
        let ready = Arc::new(AtomicBool::new(false));
        add_blocker(surface, FlagBlocker(ready.clone()));
        self.waiter.wait(watched, ready.clone());
        self.blocked.push(Blocked {
            ready,
            fd: kept,
            client,
        });
    }

    pub fn blocked(&self) -> usize {
        self.blocked.len()
    }

    pub fn release_blockers(&mut self) {
        let (released, waiting): (Vec<Blocked>, Vec<Blocked>) = std::mem::take(&mut self.blocked)
            .into_iter()
            .partition(|blocked| {
                blocked.ready.load(Ordering::SeqCst) || readable(blocked.fd.as_fd())
            });
        self.blocked = waiting;
        let handle = self.handle.clone();
        for blocked in released {
            blocked.ready.store(true, Ordering::SeqCst);
            client_compositor(&blocked.client).blocker_cleared(self, &handle);
        }
    }

    pub fn cleanup(&mut self) {
        self.popups.cleanup();
        self.settle_popup_grab();
    }

    fn settle_popup_grab(&mut self) {
        let Some(grab) = self.popup_grab.clone() else {
            return;
        };
        let keyboard = self.keyboard();
        let serial = SERIAL_COUNTER.next_serial();
        if !grab.has_ended() {
            let current = grab.current_grab();
            if keyboard.has_grab(grab.serial()) && keyboard.current_focus() != current {
                keyboard.set_focus(self, current, serial);
            }
            return;
        }
        self.popup_grab = None;
        self.release_popup_grab(&grab);
        self.restore_keyboard_focus();
    }

    fn restore_keyboard_focus(&mut self) {
        let keyboard = self.keyboard();
        let focus = self.keyboard_window.and_then(|id| self.keyboard_focus(id));
        if keyboard.current_focus() != focus {
            keyboard.set_focus(self, focus, SERIAL_COUNTER.next_serial());
        }
    }

    fn release_popup_grab(&mut self, grab: &PopupGrab<State>) {
        let pointer = self.pointer();
        if pointer.has_grab(grab.serial()) {
            let time = self.time();
            pointer.unset_grab(self, SERIAL_COUNTER.next_serial(), time);
        }
        let keyboard = self.keyboard();
        if keyboard.has_grab(grab.serial()) {
            keyboard.unset_grab(self);
        }
    }

    pub fn dismiss_popups(&mut self) {
        let Some(mut grab) = self.popup_grab.take() else {
            return;
        };
        grab.ungrab(PopupUngrabStrategy::All);
        self.release_popup_grab(&grab);
        self.restore_keyboard_focus();
    }

    pub(crate) fn push_event(&mut self, event: ServerEvent) {
        self.events.push(event);
    }

    pub fn take_events(&mut self) -> Vec<ServerEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn take_committed(&mut self) -> Vec<WlSurface> {
        std::mem::take(&mut self.committed)
    }

    pub fn cursor(&self) -> &CursorImageStatus {
        &self.cursor
    }

    pub fn windows(&self) -> Vec<WindowId> {
        self.windows.iter().map(|window| window.id).collect()
    }

    pub fn title(&self, id: WindowId) -> Option<String> {
        self.find(id).map(|window| window.title.clone())
    }

    pub fn program_id(&self, id: WindowId) -> Option<String> {
        if let Some(surface) = self.find(id)?.window.x11_surface() {
            return Some(surface.class());
        }
        let toplevel = self.toplevel(id)?;
        with_states(toplevel.wl_surface(), |states| {
            states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .and_then(|data| data.lock().unwrap().app_id.clone())
        })
    }

    pub fn modal(&self, id: WindowId) -> bool {
        if let Some(surface) = self.find(id).and_then(|window| window.window.x11_surface()) {
            return surface.is_popup();
        }
        self.toplevel(id)
            .is_some_and(|toplevel| crate::dialog::is_modal(&toplevel))
    }

    pub fn parent(&self, id: WindowId) -> Option<WindowId> {
        let mut parent = self.set_parent(id)?;
        for _ in 0..self.windows.len() {
            if self.mapped_size(parent).is_some() {
                return Some(parent);
            }
            parent = self.set_parent(parent)?;
        }
        None
    }

    fn set_parent(&self, id: WindowId) -> Option<WindowId> {
        if let Some(surface) = self.find(id)?.window.x11_surface() {
            return self.x11_window(surface.is_transient_for()?);
        }
        let parent = self.toplevel(id)?.parent()?;
        self.window_of_root(&parent).map(|window| window.id)
    }

    pub(crate) fn find(&self, id: WindowId) -> Option<&ClientWindow> {
        self.windows.iter().find(|window| window.id == id)
    }

    fn window_of_root(&self, root: &WlSurface) -> Option<&ClientWindow> {
        self.windows.iter().find(|window| {
            window
                .window
                .wl_surface()
                .is_some_and(|surface| *surface == *root)
        })
    }

    pub fn inhibiting_windows(&mut self) -> Vec<WindowId> {
        let surfaces = self.idle.inhibitors().to_vec();
        surfaces
            .iter()
            .filter_map(|surface| Some(self.window_of_root(&self.root_of(surface))?.id))
            .collect()
    }

    pub(crate) fn window_of_surface(&self, surface: &WlSurface) -> Option<WindowId> {
        Some(self.window_of_root(&self.root_of(surface))?.id)
    }

    pub(crate) fn changed(&mut self, id: WindowId) {
        if !self.events.contains(&ServerEvent::Changed(id)) {
            self.events.push(ServerEvent::Changed(id));
        }
    }

    fn root_of(&self, surface: &WlSurface) -> WlSurface {
        let mut root = surface.clone();
        while let Some(parent) = get_parent(&root) {
            root = parent;
        }
        if let Some(popup) = self.popups.find_popup(&root)
            && let Ok(toplevel) = find_popup_root_surface(&popup)
        {
            root = toplevel;
        }
        root
    }

    fn toplevel(&self, id: WindowId) -> Option<ToplevelSurface> {
        self.find(id)?.window.toplevel().cloned()
    }

    pub fn surface(&self, id: WindowId) -> Option<WlSurface> {
        Some(self.find(id)?.window.wl_surface()?.into_owned())
    }

    fn keyboard_focus(&self, id: WindowId) -> Option<KeyboardFocus> {
        let window = &self.find(id)?.window;
        let surface = window.wl_surface()?.into_owned();
        Some(match window.x11_surface() {
            Some(x11) => KeyboardFocus::X11(Box::new(x11.clone()), surface),
            None => KeyboardFocus::Surface(surface),
        })
    }

    /// Shows `id` as `placed` carries it from its own logical pixels into the compositor's
    /// space.
    pub fn place(&mut self, id: WindowId, placed: be_lib_layers::Affine) {
        if let Some(window) = self.windows.iter_mut().find(|window| window.id == id) {
            window.placed = placed;
            let origin = window.shown().loc;
            window.position = origin;
        }
        self.place_x11(id);
        self.follow_heads();
    }

    pub fn take_fullscreen_output(&mut self, id: WindowId) -> Option<Rectangle<i32, Logical>> {
        let at = self
            .fullscreen_on
            .iter()
            .position(|(held, _)| *held == id)?;
        Some(self.fullscreen_on.remove(at).1)
    }

    pub fn fullscreen(&self, id: WindowId) -> bool {
        self.find(id).is_some_and(|window| window.fullscreen)
    }

    pub fn set_fullscreen(&mut self, id: WindowId, fullscreen: bool) {
        if let Some(window) = self.windows.iter_mut().find(|window| window.id == id) {
            window.fullscreen = fullscreen;
        }
    }

    pub fn set_hidden(&mut self, id: WindowId, hidden: bool) {
        if let Some(window) = self.windows.iter_mut().find(|window| window.id == id) {
            window.hidden = hidden;
        }
    }

    pub fn hidden(&self, id: WindowId) -> bool {
        self.find(id).is_some_and(|window| window.hidden)
    }

    pub fn maximized(&self, id: WindowId) -> bool {
        self.find(id).is_some_and(|window| window.maximized)
    }

    fn window_of(&mut self, surface: &ToplevelSurface) -> Option<&mut ClientWindow> {
        self.windows
            .iter_mut()
            .find(|window| window.window.toplevel() == Some(surface))
    }

    fn request_fullscreen(&mut self, surface: &ToplevelSurface, fullscreen: bool) {
        let Some(window) = self.window_of(surface) else {
            return;
        };
        let id = window.id;
        if window.fullscreen == fullscreen {
            if surface.is_initial_configure_sent() {
                surface.send_configure();
            }
            return;
        }
        window.fullscreen = fullscreen;
        surface.with_pending_state(|state| {
            set_state(state, xdg_toplevel::State::Fullscreen, fullscreen)
        });
        self.events.push(ServerEvent::Fullscreen(id, fullscreen));
    }

    fn request_maximized(&mut self, surface: &ToplevelSurface, maximized: bool) {
        let Some(window) = self.window_of(surface) else {
            return;
        };
        window.maximized = maximized;
        surface.with_pending_state(|state| {
            set_state(state, xdg_toplevel::State::Maximized, maximized)
        });
        if surface.is_initial_configure_sent() {
            surface.send_configure();
        }
    }

    pub fn configure(&mut self, id: WindowId, size: Size<i32, Logical>, activated: bool) {
        self.configure_sized(id, Some(size), activated);
    }

    pub fn configure_sized(
        &mut self,
        id: WindowId,
        size: Option<Size<i32, Logical>>,
        activated: bool,
    ) {
        let Some(toplevel) = self.toplevel(id) else {
            self.configure_x11(id, size, activated);
            return;
        };
        let (fullscreen, maximized) = (self.fullscreen(id), self.maximized(id));
        let hidden = self.hidden(id);
        let screen = self
            .find(id)
            .map(|window| self.screen_of(window.shown()))
            .unwrap_or_else(|| self.first_screen());
        toplevel.with_pending_state(|state| {
            set_state(state, xdg_toplevel::State::Fullscreen, fullscreen);
            set_state(state, xdg_toplevel::State::Maximized, maximized);
            match size {
                Some(size) => {
                    state.size = Some(size);
                    state.bounds = Some(size);
                }
                None if state.size.is_none() => state.bounds = Some(screen.size),
                None => {}
            }
            for tiled in [
                xdg_toplevel::State::TiledLeft,
                xdg_toplevel::State::TiledRight,
                xdg_toplevel::State::TiledTop,
                xdg_toplevel::State::TiledBottom,
            ] {
                set_state(state, tiled, state.size.is_some());
            }
            set_state(state, xdg_toplevel::State::Activated, activated);
            set_state(state, xdg_toplevel::State::Suspended, hidden);
        });
        if toplevel.is_initial_configure_sent() {
            toplevel.send_pending_configure();
        }
    }

    /// Whether `id` was configured since it last committed what it acknowledged: it has yet to
    /// draw what it was told (a size, a state). Never for an X11 window, which says nothing of
    /// a configure it took in.
    pub fn configure_outstanding(&self, id: WindowId) -> bool {
        let Some(toplevel) = self.toplevel(id) else {
            return false;
        };
        with_states(toplevel.wl_surface(), |states| {
            states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .is_some_and(|data| {
                    let data = data.lock().unwrap();
                    !data.pending_configures().is_empty()
                        || data.configure_serial != data.current_serial
                })
        })
    }

    pub fn mapped_size(&self, id: WindowId) -> Option<beui::Vec2> {
        let window = self.find(id)?;
        if self.layers(id).is_empty() {
            return None;
        }
        let size = window.chosen.unwrap_or(window.window.geometry().size);
        if size.w <= 0 || size.h <= 0 {
            return None;
        }
        Some(match picked(size) {
            true => beui::vec2(size.w as f32, size.h as f32),
            false => beui::Vec2::ZERO,
        })
    }

    pub fn drawn_size(&self, id: WindowId) -> beui::Vec2 {
        self.find(id).map_or(beui::Vec2::ZERO, |window| {
            let size = window.window.geometry().size;
            beui::vec2(size.w.max(0) as f32, size.h.max(0) as f32)
        })
    }

    pub fn size_limits(&self, id: WindowId) -> (beui::Vec2, beui::Vec2) {
        let points = |size: Option<Size<i32, Logical>>| {
            size.map_or(beui::Vec2::ZERO, |size| {
                beui::vec2(size.w.max(0) as f32, size.h.max(0) as f32)
            })
        };
        if let Some(surface) = self.find(id).and_then(|window| window.window.x11_surface()) {
            return (points(surface.min_size()), points(surface.max_size()));
        }
        let Some(toplevel) = self.toplevel(id) else {
            return (beui::Vec2::ZERO, beui::Vec2::ZERO);
        };
        with_states(toplevel.wl_surface(), |states| {
            let mut cached = states.cached_state.get::<SurfaceCachedState>();
            let current = cached.current();
            (
                points(Some(current.min_size)),
                points(Some(current.max_size)),
            )
        })
    }

    pub fn close(&mut self, id: WindowId, now: Instant) {
        if !self.responding(id) && self.close_ends(id).is_none() {
            self.close_ends.push((id, now));
            self.events.push(ServerEvent::Changed(id));
        }
        if let Some(toplevel) = self.toplevel(id) {
            toplevel.send_close();
        } else if let Some(surface) = self.find(id).and_then(|window| window.window.x11_surface()) {
            let _ = surface.close();
        }
    }

    fn client(&self, id: WindowId) -> Option<Client> {
        self.toplevel(id)?.wl_surface().client()
    }

    fn client_windows(&self, client: &ClientId) -> Vec<WindowId> {
        self.windows
            .iter()
            .filter(|window| {
                window
                    .window
                    .toplevel()
                    .and_then(|toplevel| toplevel.wl_surface().client())
                    .is_some_and(|owner| owner.id() == *client)
            })
            .map(|window| window.id)
            .collect()
    }

    pub fn ping(&mut self, id: WindowId, now: Instant) {
        let (Some(toplevel), Some(client)) = (self.toplevel(id), self.client(id)) else {
            return;
        };
        let client = client.id();
        if self.pings.iter().any(|ping| ping.client == client) {
            return;
        }
        match toplevel.client().send_ping(SERIAL_COUNTER.next_serial()) {
            Ok(()) | Err(PingError::PingAlreadyPending(_)) => {
                self.pings.push(Ping { client, sent: now });
            }
            Err(_) => {}
        }
    }

    pub fn check_pings(&mut self, now: Instant) -> Option<Instant> {
        let live: Vec<ClientId> = self
            .windows()
            .into_iter()
            .filter_map(|id| Some(self.client(id)?.id()))
            .collect();
        self.pings.retain(|ping| live.contains(&ping.client));
        self.unresponsive.retain(|client| live.contains(client));
        let windows = self.windows();
        self.close_ends.retain(|(id, _)| windows.contains(id));
        let mut due = None;
        let mut late = Vec::new();
        for ping in &self.pings {
            if self.unresponsive.contains(&ping.client) {
                continue;
            }
            let deadline = ping.sent + PING_TIMEOUT;
            if deadline <= now {
                late.push(ping.client.clone());
            } else {
                due = Some(due.map_or(deadline, |due: Instant| due.min(deadline)));
            }
        }
        if !late.is_empty() {
            due = Some(now);
        }
        for client in late {
            self.changed_client(&client);
            self.unresponsive.push(client);
        }
        due
    }

    fn changed_client(&mut self, client: &ClientId) {
        for id in self.client_windows(client) {
            self.events.push(ServerEvent::Changed(id));
        }
    }

    pub fn responding(&self, id: WindowId) -> bool {
        self.client(id)
            .is_none_or(|client| !self.unresponsive.contains(&client.id()))
    }

    /// Since when its notice says that closing `id` again ends it: it was asked to close then,
    /// and has not responded since before.
    pub fn close_ends(&self, id: WindowId) -> Option<Instant> {
        let (_, since) = self.close_ends.iter().find(|(held, _)| *held == id)?;
        Some(*since)
    }

    pub fn client_pid(&self, id: WindowId) -> Option<i32> {
        if let Some(surface) = self.find(id)?.window.x11_surface() {
            return surface.pid().and_then(|pid| i32::try_from(pid).ok());
        }
        let client = self.client(id)?;
        Some(client.get_credentials(&self.handle).ok()?.pid)
    }

    pub fn disconnect(&mut self, id: WindowId) {
        let (Some(toplevel), Some(client)) = (self.toplevel(id), self.client(id)) else {
            return;
        };
        let _ = toplevel.client().unresponsive();
        self.disconnected.push(client.id());
    }

    pub fn take_disconnected(&mut self) -> Vec<ClientId> {
        std::mem::take(&mut self.disconnected)
    }

    pub fn layers(&self, id: WindowId) -> Vec<Layer> {
        let Some(window) = self.find(id) else {
            return Vec::new();
        };
        let Some(surface) = window.window.wl_surface() else {
            return Vec::new();
        };
        let mut layers = Vec::new();
        let origin = Point::from((0, 0)) - window.window.geometry().loc;
        collect_layers(&surface, origin, false, &mut layers);
        for (popup, offset) in bottom_up(PopupManager::popups_for_surface(&surface).collect()) {
            let location = offset - popup.geometry().loc;
            collect_layers(popup.wl_surface(), location, true, &mut layers);
        }
        self.overlay_layers(id, &mut layers);
        layers
    }

    pub fn send_frames(&self, id: WindowId, time: Duration) {
        let (Some(window), Some(output)) = (self.find(id), self.output_of(id)) else {
            return;
        };
        let sent = output.clone();
        window
            .window
            .send_frame(&output, time, Some(Duration::ZERO), |_, _| {
                Some(sent.clone())
            });
        self.send_overlay_frames(id, time);
    }

    pub(crate) fn time(&self) -> u32 {
        self.start.elapsed().as_millis() as u32
    }

    pub(crate) fn pointer(&self) -> PointerHandle<Self> {
        self.seat.get_pointer().expect("the seat has a pointer")
    }

    pub(crate) fn seat(&self) -> &Seat<Self> {
        &self.seat
    }

    pub(crate) fn keyboard(&self) -> KeyboardHandle<Self> {
        self.seat.get_keyboard().expect("the seat has a keyboard")
    }

    pub fn pointer_window(&self) -> Option<WindowId> {
        self.pointer_window
    }

    pub(crate) fn under(
        &self,
        target: Option<(WindowId, Point<f64, Logical>)>,
    ) -> Option<(WindowId, Point<f64, Logical>, Option<SurfaceAt>)> {
        let (id, position) = target?;
        let window = self.find(id)?;
        let location = position + window.window.geometry().loc.to_f64();
        let under = self.overlay_under(id, location).or_else(|| {
            window
                .window
                .surface_under(location, WindowSurfaceType::ALL)
                .map(|(surface, origin)| (surface, origin.to_f64()))
        });
        Some((id, location, under))
    }

    pub fn pointer_motion(&mut self, target: Option<(WindowId, Point<f64, Logical>)>) {
        if self.holds_pointer_from(target) {
            return;
        }
        self.pointer_target = target;
        let focus = self.under(target);
        let pointer = self.pointer();
        let serial = SERIAL_COUNTER.next_serial();
        let time = self.time();
        let (was_on, was_at) = (pointer.current_focus(), pointer.current_location());
        match focus {
            Some((id, location, under)) => {
                self.pointer_window = Some(id);
                let stays = under
                    .as_ref()
                    .is_some_and(|(surface, _)| was_on.as_ref() == Some(surface));
                pointer.motion(
                    self,
                    under,
                    &MotionEvent {
                        location,
                        serial,
                        time,
                    },
                );
                if stays && location != was_at {
                    self.moved_by(location - was_at, location - was_at);
                }
            }
            None => {
                self.pointer_window = None;
                let location = pointer.current_location();
                pointer.motion(
                    self,
                    None,
                    &MotionEvent {
                        location,
                        serial,
                        time,
                    },
                );
            }
        }
        pointer.frame(self);
        self.settle_constraints();
    }

    pub fn pointer_button(&mut self, button: u32, pressed: bool) {
        self.buttons.retain(|held| *held != button);
        if pressed {
            self.buttons.push(button);
        }
        let pointer = self.pointer();
        let serial = SERIAL_COUNTER.next_serial();
        let time = self.time();
        pointer.button(
            self,
            &ButtonEvent {
                serial,
                time,
                button,
                state: if pressed {
                    smithay::backend::input::ButtonState::Pressed
                } else {
                    smithay::backend::input::ButtonState::Released
                },
            },
        );
        pointer.frame(self);
    }

    pub fn buttons_held(&self) -> bool {
        !self.buttons.is_empty()
    }

    pub fn release_buttons(&mut self) {
        for button in self.buttons.clone() {
            self.pointer_button(button, false);
        }
    }

    /// Scrolls the pointer's window by `delta` in surface coordinates, the
    /// way Wayland signs them (positive is down and right). `notches` is set
    /// when a mouse wheel turned, so the client scrolls its own wheel step
    /// rather than reading a turn as a slide. A slide between
    /// `pointer_fingers_scrolling(true)` and `(false)` comes from fingers on a
    /// trackpad, which clients pan by and fling once they stop.
    pub fn pointer_axis(&mut self, delta: (f64, f64), notches: Option<(f64, f64)>) {
        let pointer = self.pointer();
        let mut frame = AxisFrame::new(self.time());
        let axes = [
            (Axis::Horizontal, delta.0, notches.map(|n| n.0)),
            (Axis::Vertical, delta.1, notches.map(|n| n.1)),
        ];
        match notches {
            Some(_) => {
                frame = frame.source(AxisSource::Wheel);
                for (axis, _, notches) in axes {
                    let notches = notches.unwrap_or(0.0);
                    if notches != 0.0 {
                        frame = frame
                            .value(axis, notches * WHEEL_NOTCH)
                            .v120(axis, (notches * 120.0).round() as i32);
                    }
                }
            }
            None => {
                frame = frame.source(match self.fingers_scrolling {
                    true => AxisSource::Finger,
                    false => AxisSource::Continuous,
                });
                for (axis, delta, _) in axes {
                    if delta != 0.0 {
                        frame = frame.value(axis, delta);
                    }
                }
            }
        }
        pointer.axis(self, frame);
        pointer.frame(self);
    }

    /// Fingers touch a trackpad to scroll (`true`), or lift off it (`false`),
    /// which tells the pointer's window the slide stopped so it can fling.
    pub fn pointer_fingers_scrolling(&mut self, scrolling: bool) {
        let was = std::mem::replace(&mut self.fingers_scrolling, scrolling);
        if scrolling || !was {
            return;
        }
        let pointer = self.pointer();
        let frame = AxisFrame::new(self.time())
            .source(AxisSource::Finger)
            .stop(Axis::Horizontal)
            .stop(Axis::Vertical);
        pointer.axis(self, frame);
        pointer.frame(self);
    }

    pub fn keyboard_window(&self) -> Option<WindowId> {
        self.keyboard_window
    }

    pub fn focus_keyboard(&mut self, id: Option<WindowId>) {
        if id == self.keyboard_window {
            return;
        }
        self.dismiss_popups();
        self.keyboard_window = id;
        if let Some(had) = self.taken_back.take() {
            self.changed(had);
        }
        self.activation.focus_moved();
        let focus = id.and_then(|id| self.keyboard_focus(id));
        let keyboard = self.keyboard();
        keyboard.set_focus(self, focus, SERIAL_COUNTER.next_serial());
        if id.is_none() {
            // The keys held now reach no window, so their releases will not come here. This runs
            // after `set_focus(None)`, or the window that had the keyboard would hear them let go.
            self.release_keys();
        }
        self.settle_inhibitors();
        self.settle_constraints();
        if let Some(id) = id {
            self.raise_x11(id);
        }
    }

    /// Tells the window with the keyboard that a key it never heard was pressed between the keys it
    /// holds and their release, as an X11 grab does: the keyboard leaves and enters again with
    /// those keys held, so a release after it is no lone tap (Alt alone shows Firefox's menu bar).
    pub fn interrupt_keys(&mut self) {
        let keyboard = self.keyboard();
        let Some(focus) = keyboard.current_focus() else {
            return;
        };
        if keyboard.pressed_keys().is_empty() {
            return;
        }
        keyboard.set_focus(self, None, SERIAL_COUNTER.next_serial());
        keyboard.set_focus(self, Some(focus), SERIAL_COUNTER.next_serial());
    }

    pub fn set_keyboard(&mut self, keyboard: &KeyboardConfig) -> bool {
        let handle = self.seat.get_keyboard().expect("the seat has a keyboard");
        handle.change_repeat_info(
            keyboard.repeat_rate.cast_signed(),
            keyboard.repeat_delay.cast_signed(),
        );
        let xkb = XkbConfig {
            layout: &keyboard.layout,
            variant: &keyboard.variant,
            options: Some(keyboard.options.clone()).filter(|options| !options.is_empty()),
            ..XkbConfig::default()
        };
        handle.set_xkb_config(self, xkb).is_ok()
    }

    pub fn set_layout(&mut self, index: u32) {
        let keyboard = self.keyboard();
        keyboard.with_xkb_state(self, |mut context| {
            let count = context.xkb().lock().unwrap().layouts().count();
            if (index as usize) < count {
                context.set_layout(smithay::input::keyboard::Layout(index));
            }
        });
    }

    /// Presses or releases a key in the window with the keyboard. xkb counts the presses of a key
    /// and lets its modifier go only once as many releases came, so a press of a key already held
    /// (its release went elsewhere) is dropped, as is a release of a key not held: pressing and
    /// releasing a key always lets it go.
    pub fn key(&mut self, code: u32, pressed: bool) {
        let keyboard = self.keyboard();
        let keycode = Keycode::new(code + 8);
        if keyboard.pressed_keys().contains(&keycode) == pressed {
            return;
        }
        let time = self.time();
        keyboard.input::<(), _>(
            self,
            keycode,
            if pressed {
                smithay::backend::input::KeyState::Pressed
            } else {
                smithay::backend::input::KeyState::Released
            },
            SERIAL_COUNTER.next_serial(),
            time,
            |_, _, _| FilterResult::Forward,
        );
    }

    fn opened(&mut self, toplevel: ToplevelSurface) {
        let screen = self.first_screen();
        toplevel.with_pending_state(|state| state.bounds = Some(screen.size));
        let id = WindowId(self.next_window);
        self.next_window += 1;
        self.windows.push(ClientWindow {
            id,
            window: Window::new_wayland_window(toplevel),
            title: String::new(),
            fullscreen: false,
            maximized: false,
            hidden: false,
            position: Point::default(),
            placed: be_lib_layers::Affine::IDENTITY,
            chosen: None,
            entered: None,
            mapped: false,
        });
        self.events.push(ServerEvent::Opened(id));
    }

    pub(crate) fn remove_window(&mut self, id: WindowId) {
        let Some(index) = self.windows.iter().position(|window| window.id == id) else {
            return;
        };
        self.windows.remove(index);
        self.remove_overlays(id);
        self.forget_icon(id);
        if self.keyboard_window == Some(id) {
            // The keys held in the closed window (the Ctrl of Ctrl+W) are let go with it.
            self.focus_keyboard(None);
        }
        if self.pointer_window == Some(id) {
            self.pointer_window = None;
        }
        self.events.push(ServerEvent::Closed(id));
    }

    fn committed_window(&mut self, root: &WlSurface) {
        let Some(window) = self.window_of_root(root) else {
            self.committed_overlay(root);
            return;
        };
        let id = window.id;
        window.window.on_commit();
        let output = self.output_of(id);
        let scale = self.scale_of(id);
        let window = self.find(id).expect("the window committed");
        window.window.with_surfaces(|surface, data| {
            if let Some(output) = &output {
                output.enter(surface);
            }
            crate::heads::tell_scale(surface, data, scale);
        });
        if let Some(toplevel) = window.window.toplevel()
            && !toplevel.is_initial_configure_sent()
        {
            toplevel.send_configure();
        }
        let size = window.window.geometry().size;
        let asked = window
            .window
            .toplevel()
            .and_then(|toplevel| toplevel.current_state().size);
        let chosen = (picked(size) && asked != Some(size)).then_some(size);
        if let Some(chosen) = chosen
            && window.chosen != Some(chosen)
        {
            if let Some(window) = self.windows.iter_mut().find(|window| window.id == id) {
                window.chosen = Some(chosen);
            }
            self.events.push(ServerEvent::Changed(id));
        }
        let mapped = !self.layers(id).is_empty();
        let window = self
            .windows
            .iter_mut()
            .find(|window| window.id == id)
            .expect("the window committed");
        let unmapped = window.mapped && !mapped;
        window.mapped = mapped;
        if unmapped {
            window.fullscreen = false;
            window.maximized = false;
            window.chosen = None;
            self.events.push(ServerEvent::Unmapped(id));
        }
        if !self.events.contains(&ServerEvent::Committed(id)) {
            self.events.push(ServerEvent::Committed(id));
        }
    }
}

/// A side shorter than this, in points, makes a commit a placeholder rather than a size the
/// program picked, such as the 1×1 buffer a client commits to map before it is sized.
const PLACEHOLDER_SIDE: i32 = 8;

fn picked(size: Size<i32, Logical>) -> bool {
    size.w >= PLACEHOLDER_SIDE && size.h >= PLACEHOLDER_SIDE
}

fn set_state(
    state: &mut smithay::wayland::shell::xdg::ToplevelState,
    which: xdg_toplevel::State,
    on: bool,
) {
    if on {
        state.states.set(which);
    } else {
        state.states.unset(which);
    }
}

/// Orders a window's popups bottom up, as its layers are drawn. smithay lists them topmost
/// first, each popup after the ones opened from it, so a context menu opened from a menu would
/// otherwise be drawn under that menu. Each popup comes before the ones opened from it, and
/// popups opened from the same parent keep the order they were opened in.
fn bottom_up(
    popups: Vec<(PopupKind, Point<i32, Logical>)>,
) -> Vec<(PopupKind, Point<i32, Logical>)> {
    fn above(
        parent: Option<&WlSurface>,
        popups: &[(PopupKind, Point<i32, Logical>)],
        ordered: &mut Vec<(PopupKind, Point<i32, Logical>)>,
    ) {
        let opened_from = |popup: &PopupKind| match parent {
            Some(parent) => popup_parent(popup).as_ref() == Some(parent),
            None => !popup_parent(popup).is_some_and(|parent| {
                popups
                    .iter()
                    .any(|(other, _)| other.wl_surface() == &parent)
            }),
        };
        for (popup, offset) in popups.iter().filter(|(popup, _)| opened_from(popup)) {
            ordered.push((popup.clone(), *offset));
            above(Some(popup.wl_surface()), popups, ordered);
        }
    }
    let mut ordered = Vec::with_capacity(popups.len());
    above(None, &popups, &mut ordered);
    ordered
}

fn popup_parent(popup: &PopupKind) -> Option<WlSurface> {
    match popup {
        PopupKind::Xdg(popup) => popup.get_parent_surface(),
        PopupKind::InputMethod(popup) => popup.get_parent().map(|parent| parent.surface.clone()),
    }
}

pub(crate) fn collect_layers(
    surface: &WlSurface,
    location: Point<i32, Logical>,
    popup: bool,
    layers: &mut Vec<Layer>,
) {
    with_surface_tree_upward(
        surface,
        location,
        |_, states, location| {
            let data = states.data_map.get::<RendererSurfaceStateUserData>();
            match data.and_then(|data| data.lock().unwrap().view()) {
                Some(view) => TraversalAction::DoChildren(*location + view.offset),
                None => TraversalAction::SkipChildren,
            }
        },
        |surface, states, location| {
            let Some(data) = states.data_map.get::<RendererSurfaceStateUserData>() else {
                return;
            };
            let data = data.lock().unwrap();
            let (Some(view), Some(buffer)) = (data.view(), data.buffer_size()) else {
                return;
            };
            let single_pixel = data
                .buffer()
                .is_some_and(|buffer| crate::single_pixel::color(buffer).is_some());
            let view = crate::held_view::shown(states, view, single_pixel);
            let origin = *location + view.offset;
            layers.push(Layer {
                surface: surface.clone(),
                rect: Rectangle::new(origin.to_f64(), view.dst.to_f64()),
                source: view.src,
                buffer: buffer.to_f64(),
                popup,
                alpha: crate::alpha::alpha(states),
            });
        },
        |_, _, _| true,
    );
}

pub(crate) fn client_compositor(client: &Client) -> &CompositorClientState {
    if let Some(data) = client.get_data::<XWaylandClientData>() {
        return &data.compositor_state;
    }
    &client
        .get_data::<ClientState>()
        .expect("every client is inserted with a ClientState or by Xwayland")
        .compositor
}

struct Blocked {
    ready: Arc<AtomicBool>,
    fd: OwnedFd,
    client: Client,
}

struct FlagBlocker(Arc<AtomicBool>);

impl Blocker for FlagBlocker {
    fn state(&self) -> BlockerState {
        match self.0.load(Ordering::SeqCst) {
            true => BlockerState::Released,
            false => BlockerState::Pending,
        }
    }
}

fn device_path(device: u64) -> Option<std::path::PathBuf> {
    std::fs::read_dir("/dev/dri")
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| rustix::fs::stat(path).is_ok_and(|stat| stat.st_rdev == device))
}

impl DrmSyncobjHandler for State {
    fn drm_syncobj_state(&mut self) -> Option<&mut DrmSyncobjState> {
        self.syncobj.as_mut()
    }
}

impl DmabufHandler for State {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf
    }

    fn dmabuf_imported(
        &mut self,
        _global: &DmabufGlobal,
        dmabuf: Dmabuf,
        notifier: ImportNotifier,
    ) {
        let known = self.dmabuf_formats.contains(&dmabuf.format());
        let imported = known
            && self
                .dmabuf_check
                .as_mut()
                .is_none_or(|check| check(&dmabuf));
        if imported {
            let _ = notifier.successful::<Self>();
        } else {
            notifier.failed();
        }
    }
}

impl CompositorHandler for State {
    fn new_surface(&mut self, surface: &WlSurface) {
        add_pre_commit_hook::<Self, _>(surface, |state, _handle, surface| {
            state.pre_commit(surface);
        });
    }

    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        client_compositor(client)
    }

    fn commit(&mut self, surface: &WlSurface) {
        crate::held_view::before_commit(surface);
        on_commit_buffer_handler::<Self>(surface);
        self.popups.commit(surface);
        if let Some(PopupKind::Xdg(popup)) = self.popups.find_popup(surface)
            && !popup.is_initial_configure_sent()
        {
            let _ = popup.send_configure();
        }
        self.committed.push(surface.clone());
        let root = self.root_of(surface);
        self.committed_window(&root);
        self.icon_committed(&root);
    }
}

impl BufferHandler for State {
    fn buffer_destroyed(&mut self, _buffer: &WlBuffer) {}
}

impl ShmHandler for State {
    fn shm_state(&self) -> &ShmState {
        &self.shm
    }
}

impl XdgShellHandler for State {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell
    }

    fn client_pong(&mut self, shell: ShellClient) {
        let clients: Vec<ClientId> = self
            .windows
            .iter()
            .filter_map(|window| {
                let toplevel = window.window.toplevel()?;
                (toplevel.client() == shell).then(|| toplevel.wl_surface().client())?
            })
            .map(|client| client.id())
            .collect();
        for client in clients {
            self.pings.retain(|ping| ping.client != client);
            if let Some(index) = self.unresponsive.iter().position(|held| *held == client) {
                self.unresponsive.remove(index);
                let answered = self.client_windows(&client);
                self.close_ends.retain(|(id, _)| !answered.contains(id));
                self.changed_client(&client);
            }
        }
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        server_side(&surface);
        self.opened(surface);
    }

    fn new_popup(&mut self, surface: PopupSurface, positioner: PositionerState) {
        let geometry = self.constrained(&surface, positioner);
        surface.with_pending_state(|state| state.geometry = geometry);
        let _ = self.popups.track_popup(PopupKind::Xdg(surface));
    }

    fn reposition_request(
        &mut self,
        surface: PopupSurface,
        positioner: PositionerState,
        token: u32,
    ) {
        let geometry = self.constrained(&surface, positioner);
        surface.with_pending_state(|state| {
            state.geometry = geometry;
            state.positioner = positioner;
        });
        surface.send_repositioned(token);
        let _ = surface.send_configure();
    }

    /// Qt and GTK switch between menubar menus by destroying the first popup and grabbing again
    /// with the serial of the click that opened it, and Qt closes every menu if a `wl_display.sync`
    /// returns while none of its surfaces has the keyboard. smithay's popup pointer grab, when
    /// replaced, lets go of a keyboard grab with its serial, so this lets go of the keyboard grab
    /// itself before it replaces the pointer grab.
    fn grab(&mut self, surface: PopupSurface, _seat: WlSeat, serial: Serial) {
        let popup = PopupKind::Xdg(surface);
        let Ok(root) = find_popup_root_surface(&popup) else {
            return;
        };
        let keyboard = self.keyboard();
        let pointer = self.pointer();
        let owns = |focus: Option<WlSurface>| {
            focus.is_some_and(|focus| focus.id().same_client_as(&root.id()))
        };
        let focused =
            owns(keyboard.current_focus().map(WlSurface::from)) || owns(pointer.current_focus());
        if !focused || self.window_of_root(&root).is_none() {
            let _ = PopupManager::dismiss_popup(&root, &popup);
            return;
        }
        let seat = self.seat.clone();
        let Ok(mut grab) = self.popups.grab_popup(root.into(), popup, &seat, serial) else {
            return;
        };
        let previous = grab.previous_serial().unwrap_or(serial);
        let keyboard_taken =
            keyboard.is_grabbed() && !(keyboard.has_grab(serial) || keyboard.has_grab(previous));
        let pointer_taken =
            pointer.is_grabbed() && !(pointer.has_grab(serial) || pointer.has_grab(previous));
        if keyboard_taken || pointer_taken {
            grab.ungrab(PopupUngrabStrategy::All);
            return;
        }
        if keyboard.is_grabbed() {
            keyboard.unset_grab(self);
        }
        pointer.set_grab(self, PopupPointerGrab::new(&grab), serial, Focus::Keep);
        keyboard.set_focus(self, grab.current_grab(), serial);
        keyboard.set_grab(self, PopupKeyboardGrab::new(&grab), serial);
        self.popup_grab = Some(grab);
    }

    fn popup_destroyed(&mut self, _surface: PopupSurface) {
        self.cleanup();
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        if let Some(window) = self.window_of(&surface) {
            let id = window.id;
            self.remove_window(id);
        }
    }

    fn title_changed(&mut self, surface: ToplevelSurface) {
        let title = with_states(surface.wl_surface(), |states| {
            states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .and_then(|data| data.lock().unwrap().title.clone())
        })
        .unwrap_or_default();
        let Some(window) = self
            .windows
            .iter_mut()
            .find(|window| window.window.toplevel() == Some(&surface))
        else {
            return;
        };
        window.title = title.clone();
        let id = window.id;
        self.events.push(ServerEvent::Titled(id, title));
    }

    fn app_id_changed(&mut self, surface: ToplevelSurface) {
        if let Some(window) = self
            .windows
            .iter()
            .find(|window| window.window.toplevel() == Some(&surface))
        {
            self.events.push(ServerEvent::Changed(window.id));
        }
    }

    fn parent_changed(&mut self, surface: ToplevelSurface) {
        self.app_id_changed(surface);
    }

    fn fullscreen_request(
        &mut self,
        surface: ToplevelSurface,
        output: Option<smithay::reexports::wayland_server::protocol::wl_output::WlOutput>,
    ) {
        let on = output.and_then(|output| self.head_named(&output));
        if let (Some(on), Some(window)) = (on, self.window_of(&surface).map(|window| window.id)) {
            self.fullscreen_on.retain(|(held, _)| *held != window);
            self.fullscreen_on.push((window, on));
        }
        self.request_fullscreen(&surface, true);
    }

    fn unfullscreen_request(&mut self, surface: ToplevelSurface) {
        self.request_fullscreen(&surface, false);
    }

    fn maximize_request(&mut self, surface: ToplevelSurface) {
        self.request_maximized(&surface, true);
    }

    fn unmaximize_request(&mut self, surface: ToplevelSurface) {
        self.request_maximized(&surface, false);
    }

    fn move_request(&mut self, surface: ToplevelSurface, _seat: WlSeat, serial: Serial) {
        self.grab_from(&surface, serial, Grab::Move);
    }

    fn resize_request(
        &mut self,
        surface: ToplevelSurface,
        _seat: WlSeat,
        serial: Serial,
        edges: xdg_toplevel::ResizeEdge,
    ) {
        if let Some(edge) = xdg_edge(edges) {
            self.grab_from(&surface, serial, Grab::Resize(edge));
        }
    }

    fn show_window_menu(
        &mut self,
        surface: ToplevelSurface,
        _seat: WlSeat,
        _serial: Serial,
        location: Point<i32, Logical>,
    ) {
        let Some(window) = self.window_of(&surface) else {
            return;
        };
        let (id, at) = (window.id, location - window.window.geometry().loc);
        let at = beui::Vec2::new(at.x as f32, at.y as f32);
        self.events.push(ServerEvent::Menu(id, at));
    }

    fn minimize_request(&mut self, surface: ToplevelSurface) {
        if let Some(id) = self.window_of(&surface).map(|window| window.id) {
            self.events.push(ServerEvent::Minimized(id));
        }
    }
}

fn xdg_edge(edges: xdg_toplevel::ResizeEdge) -> Option<beui::WindowEdge> {
    use beui::WindowEdge;
    use xdg_toplevel::ResizeEdge;
    Some(match edges {
        ResizeEdge::Top => WindowEdge::Top,
        ResizeEdge::Bottom => WindowEdge::Bottom,
        ResizeEdge::Left => WindowEdge::Left,
        ResizeEdge::Right => WindowEdge::Right,
        ResizeEdge::TopLeft => WindowEdge::TopLeft,
        ResizeEdge::TopRight => WindowEdge::TopRight,
        ResizeEdge::BottomLeft => WindowEdge::BottomLeft,
        ResizeEdge::BottomRight => WindowEdge::BottomRight,
        _ => return None,
    })
}

impl State {
    fn grab_from(&mut self, surface: &ToplevelSurface, serial: Serial, grab: Grab) {
        let Some(id) = self.window_of(surface).map(|window| window.id) else {
            return;
        };
        if self.pointer().has_grab(serial)
            || self.touch_holds(id, serial)
            || self.pen_holds(id, Some(serial))
        {
            self.events.push(ServerEvent::Grabbed(id, grab));
        }
    }

    fn constrained(
        &self,
        popup: &PopupSurface,
        positioner: PositionerState,
    ) -> Rectangle<i32, Logical> {
        let Ok(root) = find_popup_root_surface(&PopupKind::Xdg(popup.clone())) else {
            return positioner.get_geometry();
        };
        let Some(window) = self.window_of_root(&root) else {
            return positioner.get_geometry();
        };
        let parent = popup
            .get_parent_surface()
            .map(|parent| parent_offset(&parent, &root))
            .unwrap_or_default();
        // The screen in the window's own pixels, as its place shows it, from its parent's corner.
        let screen = window.local(self.screen_of(window.shown()));
        let target = Rectangle::new(screen.loc - parent, screen.size);
        positioner.get_unconstrained_geometry(target)
    }
}

fn parent_offset(parent: &WlSurface, root: &WlSurface) -> Point<i32, Logical> {
    if parent == root {
        return Point::default();
    }
    let popup = with_states(parent, |states| {
        states
            .data_map
            .get::<smithay::wayland::shell::xdg::XdgPopupSurfaceData>()
            .map(|data| {
                let data = data.lock().unwrap();
                (data.parent.clone(), data.current.geometry.loc)
            })
    });
    match popup {
        Some((Some(grand), location)) => parent_offset(&grand, root) + location,
        _ => Point::default(),
    }
}

impl SeatHandler for State {
    type KeyboardFocus = KeyboardFocus;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn cursor_image(&mut self, _seat: &Seat<Self>, image: CursorImageStatus) {
        self.cursor = image;
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&KeyboardFocus>) {
        self.text_inputs.focus(focused.map(KeyboardFocus::surface));
        let client = focused.and_then(|focus| self.handle_of(focus.surface()));
        smithay::wayland::selection::data_device::set_data_device_focus(
            &self.display_handle(),
            seat,
            client.clone(),
        );
        smithay::wayland::selection::primary_selection::set_primary_focus(
            &self.display_handle(),
            seat,
            client,
        );
    }
}

impl State {
    fn handle_of(&self, surface: &WlSurface) -> Option<Client> {
        surface.client()
    }

    pub(crate) fn display_handle(&self) -> DisplayHandle {
        self.handle.clone()
    }
}

impl OutputHandler for State {}

impl FractionalScaleHandler for State {
    fn new_fractional_scale(&mut self, surface: WlSurface) {
        let scale = match self.window_of_surface(&surface) {
            Some(id) => self.scale_of(id),
            None => self.heads.first().map_or(1.0, |head| head.monitor.scale),
        };
        with_states(&surface, |data| {
            crate::heads::tell_scale(&surface, data, scale)
        });
    }
}

delegate_compositor!(State);
delegate_xdg_shell!(State);
delegate_shm!(State);
smithay::reexports::wayland_server::delegate_global_dispatch!(State: [WlSeat: smithay::wayland::seat::SeatGlobalData<State>] => SeatState<State>);
smithay::reexports::wayland_server::delegate_dispatch!(State: [smithay::reexports::wayland_server::protocol::wl_pointer::WlPointer: smithay::wayland::seat::PointerUserData<State>] => SeatState<State>);
smithay::reexports::wayland_server::delegate_dispatch!(State: [smithay::reexports::wayland_server::protocol::wl_keyboard::WlKeyboard: smithay::wayland::seat::KeyboardUserData<State>] => SeatState<State>);
delegate_data_device!(State);
delegate_output!(State);
delegate_cursor_shape!(State);
delegate_viewporter!(State);
delegate_fractional_scale!(State);
delegate_dmabuf!(State);
delegate_drm_syncobj!(State);
