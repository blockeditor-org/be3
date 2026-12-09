#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod win32;
#[cfg(any(windows, test))]
mod win32_content;
#[cfg(any(windows, test))]
mod win32_map;
#[cfg(any(windows, test))]
mod win32_overlay;
#[cfg(any(windows, test))]
mod win32_shape;

use std::time::Duration;

use be_sdk_api::{HostWindow, HostWindowId};
use beui::native::{Context, Document, Setup};
use beui::reactive::*;
use beui::styled::*;
use beui::{NodeId, Rect};

use crate::programs::ProgramSource;
use crate::window_body::{WindowBody, WindowStatus};

#[cfg(target_os = "linux")]
pub use linux::{Linux as Host, screenshot, set_keyboard, set_layout};
#[cfg(windows)]
pub use win32::Win32 as Host;

#[cfg(not(any(target_os = "linux", windows)))]
pub struct Host;

/// How the host runs the desktop, set by different parts of be-host and handed to the
/// platform whole whenever one changes ([`configure`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DesktopSettings {
    /// Whether a desktop shell owns the program windows: without one they get no input.
    pub owned: bool,
    /// How long the session idles before the screens blank, if ever.
    pub blank_after: Option<Duration>,
    /// How long the session idles before it locks, if ever.
    pub lock_after: Option<Duration>,
    /// Whether middle-click pastes the primary selection.
    pub primary_selection: bool,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        let display = be_block::DisplaySettings::default();
        Self {
            owned: false,
            blank_after: display.screen_off().after(),
            lock_after: display.lock_time(),
            primary_selection: false,
        }
    }
}

thread_local! {
    static SETTINGS: std::cell::Cell<DesktopSettings> = std::cell::Cell::new(DesktopSettings::default());
}

/// The desktop's settings as last configured, for a platform that starts after they were.
pub fn settings() -> DesktopSettings {
    SETTINGS.get()
}

/// Changes the desktop's settings, telling the platform when they changed.
pub fn configure(change: impl FnOnce(&mut DesktopSettings)) {
    let before = SETTINGS.get();
    let mut settings = before;
    change(&mut settings);
    if settings != before {
        SETTINGS.set(settings);
        Host::configure(&settings);
    }
}

/// Publishes the platform's program windows and their programs to the apps
/// (be3:desktop's `windows` and `open-programs`), less the windows bound to a block's editor,
/// from an effect in the current scope that runs again whenever either changes.
pub fn publish_windows() {
    let bound = crate::programs::bound_windows();
    create_effect(move || {
        let listed = bound.with(|bound| Host::listed(bound));
        be_host_base::watches::publish::<be_sdk_api::OpenProgramsWatch>(&open_programs(&listed));
        be_host_base::watches::publish::<be_sdk_api::WindowsWatch>(&listed);
    });
}

/// The programs of the listed windows, each once, for apps other than the shell.
fn open_programs(listed: &[HostWindow]) -> Vec<be_sdk_api::OpenProgram> {
    let mut programs: Vec<be_sdk_api::OpenProgram> = Vec::new();
    for window in listed {
        if window.kind != be_sdk_api::WindowKind::Window {
            continue;
        }
        let program = be_sdk_api::OpenProgram {
            program_id: window.program_id.clone(),
            command: window.origin.command.clone(),
        };
        if !programs.contains(&program) {
            programs.push(program);
        }
    }
    programs
}

#[cfg(not(any(target_os = "linux", windows)))]
impl DesktopHost for Host {
    type Source = ();
}

#[component]
pub trait DesktopHost {
    type Source: ProgramSource;

    fn create() {}

    fn start(_setup: &Setup) {}

    fn environment() -> Vec<(String, String)> {
        Vec::new()
    }

    fn running() -> bool {
        false
    }

    fn before(_context: &Context, _rect: Rect, _document: &mut Document) {}

    fn after(_context: &Context, _document: &mut Document) {}

    fn frame() {}

    fn replace_gpu(_setup: &Setup) {}

    fn exiting() {}

    fn configure(_settings: &DesktopSettings) {}

    fn take_lock_due() -> bool {
        false
    }

    /// Whether the person has left the session alone past its blank time (the screens off).
    fn idle() -> bool {
        false
    }

    fn set_locked(_locked: bool) {}

    /// The program windows listed, less `hidden`, tracking what they are read from, so an
    /// effect over them (`publish_windows`) runs again when they change.
    fn listed(_hidden: &[HostWindowId]) -> Vec<HostWindow> {
        Vec::new()
    }

    fn opening_windows() -> Vec<(uuid::Uuid, HostWindowId)> {
        Vec::new()
    }

    fn window_status(_window: HostWindowId) -> Option<WindowStatus> {
        None
    }

    /// What each program window listed says of itself (`window_status`), each built once,
    /// tracking what they are read from, so an effect over them runs again when they change.
    fn window_statuses() -> Vec<(HostWindowId, WindowStatus)> {
        Vec::new()
    }

    /// What `window` shows, for a host that composites program windows itself rather than in
    /// their views (be-host's `RootShell`): none until it drew, and none on a platform whose
    /// windows are not textures.
    fn picture(_window: HostWindowId) -> Option<WindowPicture> {
        None
    }

    /// The program windows a host that composites them itself shows this frame, each with its
    /// size in its logical pixels and the transform from them to the host window's points (its
    /// layer's, which may zoom or turn it): each configured to its size, as a view laid out there
    /// configures it, with its popups kept on the screen as it shows there, and every other one
    /// it showed before let go of, as a view's going does.
    fn place_windows(_placed: &[(HostWindowId, beui::Vec2, be_lib_layers::Affine)]) {}

    /// Hands `window`, which a host that composites windows itself shows (`place_windows`),
    /// what its router delivered to it, in the window's logical pixels, each with when it was
    /// sampled: the pointer, the keys and the keyboard's focus, as its view would catch them.
    /// `over` is another window the pointer is over while a press on this one holds it, the
    /// positions in its pixels, which a drag the program began enters.
    fn deliver(
        _window: HostWindowId,
        _input: Vec<(beui::Input, std::time::Instant)>,
        _over: Option<HostWindowId>,
    ) {
    }

    /// The cursor the program showing `window` asks for while the pointer is over it, which a
    /// host that composites it itself (`place_windows`) shows there: a shape, and the image a
    /// program drew for it, if it drew one.
    fn cursor(_window: HostWindowId) -> (beui::CursorIcon, Option<beui::CursorImage>) {
        (beui::CursorIcon::Default, None)
    }

    /// Why the desktop is not settled, if it is not (a program window shown has yet to draw
    /// what it was configured to), which a host waits out as it waits for its own UI.
    fn busy() -> Option<String> {
        None
    }

    fn close(_window: HostWindowId) {}

    fn fullscreen(_window: HostWindowId, _fullscreen: bool) {}

    fn exec(_arguments: Vec<String>, _launch: Option<u64>) -> bool {
        false
    }

    #[component]
    fn WindowActions() -> NodeId {
        view! {
            <Frame />
        }
    }

    /// Draws `window`. `focus` fires when the shell gives the window the keyboard: it gives the
    /// surface's node beui's keyboard focus and nothing more, so on Windows it never starts focus
    /// mode, which only a click on the content does (`win32_content`).
    #[component]
    fn WindowSurface(window: HostWindowId, focus: Trigger) -> NodeId {
        let _ = (window, focus);
        view! {
            <Frame />
        }
    }
}

/// What a program window shows (`DesktopHost::picture`): its surfaces, bottom first, each a
/// texture on the host's device where it is in the window's logical pixels. The same picture
/// while the window draws nothing new (`same`).
#[derive(Clone)]
pub struct WindowPicture {
    pub surfaces: Vec<PictureSurface>,
    source: std::rc::Rc<dyn PictureSource>,
}

/// One of a window's surfaces in its picture: the part of `texture` that `uv` (from 0 to 1
/// across and down) names, drawn over `rect`, in the window's logical pixels.
#[derive(Clone)]
pub struct PictureSurface {
    pub texture: wgpu::Texture,
    pub opaque: bool,
    pub rect: Rect,
    pub uv: Rect,
    pub alpha: f32,
    /// Whether it is one of the window's popups', which a host shows over every window.
    pub popup: bool,
}

/// Where a picture came from, which hears that it was drawn.
trait PictureSource {
    fn painted(&self);
    fn pixels(&self, texture: &wgpu::Texture) -> Option<beui::native::painting::Pixels>;
    fn key(&self) -> usize;
}

impl WindowPicture {
    /// Whether it is `other`: what the window drew last both times.
    pub fn same(&self, other: &Self) -> bool {
        self.source.key() == other.source.key()
    }

    /// It was drawn, which the program hears with its next frame callbacks, as when its view
    /// draws it.
    pub fn painted(&self) {
        self.source.painted();
    }

    /// The pixels of one of its surfaces' textures, for a painting: none for one the device
    /// cannot read back.
    pub fn pixels(&self, texture: &wgpu::Texture) -> Option<beui::native::painting::Pixels> {
        self.source.pixels(texture)
    }
}

#[component]
pub fn PlacedWindow(window: HostWindowId, focus: Trigger) -> NodeId {
    let status = create_memo(move || Host::window_status(window));
    let on_force_close = Callback::new(move |()| Host::close(window));
    view! {
        <WindowBody status on_force_close>
            <Host::WindowSurface window focus />
        </WindowBody>
    }
}

#[cfg(test)]
mod tests;
