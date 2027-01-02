//! What a program learns of its life on the platform and how other threads wake it.

use std::any::Any;
use std::sync::Arc;
use std::time::Duration;

use be_lib_ui_types::{BackGesture, Input, Modifiers, WindowId};

use crate::event::Event;
use crate::platform::PlatformHandle;
use crate::window::{WindowReports, WindowState};

/// How far a window's edges are covered (a notch, rounded corners, the system's bars, a soft
/// keyboard), in pixels from each side (`WindowReports::covered`).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct SafeArea {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    /// How much higher the room between them, or the window itself, would be without the soft
    /// keyboard: 0 while none is up.
    pub keyboard: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lifecycle {
    /// Nobody sees the app. If it `may_end`, as on Android, the system may end it from now on with
    /// no further word, once the program's `lifecycle` returned.
    Background {
        may_end: bool,
    },
    Foreground,
    Focused,
    NetworkChanged,
}

impl Lifecycle {
    /// What each of the program's windows hears with the change: as it goes to the background, that
    /// what is held is let go of, which may happen while it hears nothing.
    pub fn lets_go(self) -> Vec<Input> {
        match self {
            Self::Background { .. } => vec![
                Input::Modifiers(Modifiers::NONE),
                Input::PointersCancelled,
                Input::Back(BackGesture::Cancelled),
            ],
            Self::Foreground | Self::Focused | Self::NetworkChanged => Vec::new(),
        }
    }
}

pub struct Setup {
    pub waker: Waker,
    resources: Vec<Box<dyn Any>>,
}

impl Setup {
    pub fn new(waker: Waker) -> Self {
        Self {
            waker,
            resources: Vec::new(),
        }
    }

    pub fn provide(&mut self, resource: impl Any) {
        self.resources.push(Box::new(resource));
    }

    pub fn get<T: Any>(&self) -> Option<&T> {
        self.resources
            .iter()
            .find_map(|resource| resource.downcast_ref::<T>())
    }
}

#[derive(Clone)]
pub struct Waker(Arc<dyn Fn() + Send + Sync>);

impl Waker {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(wake))
    }

    pub fn wake(&self) {
        (self.0)();
    }
}

impl std::fmt::Debug for Waker {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Waker")
    }
}

/// What a frame left to do, which tells the platform when to run the next.
pub struct Frame {
    pub pending: bool,
    pub deferred: bool,
    pub repaint: bool,
    pub repaint_after: Duration,
    pub animating: bool,
    pub unpaced: bool,
}

impl Frame {
    pub fn again(&self) -> bool {
        self.deferred || self.repaint || self.repaint_after.is_zero()
    }

    pub fn wait(&self) -> Option<Duration> {
        match self.again() {
            true => Some(Duration::ZERO),
            false => (self.repaint_after != Duration::MAX).then_some(self.repaint_after),
        }
    }

    pub fn next(&self, presenting: bool) -> Option<Duration> {
        match presenting {
            true => Some(Duration::ZERO),
            false => self.wait(),
        }
    }

    /// Whether the next frame is an animation's, on a display that refreshes every `refresh`: it
    /// begins as the display next refreshes, and a wake or input meanwhile waits for it, as what
    /// an app answers the last with is for that one too. Input to an app at rest, or waiting on a
    /// timer, is taken in at once.
    pub fn holds_wakes(&self, presenting: bool, refresh: Duration) -> bool {
        !self.unpaced && self.next(presenting).is_some_and(|wait| wait <= refresh)
    }
}

/// What an assistive technology asks of a window's accessibility tree.
pub enum AccessibilityRequest {
    /// It started listening: the app publishes the window's whole tree, and then what changes.
    InitialTree,
    Action(accesskit::ActionRequest),
    /// It stopped listening: the app stops publishing.
    Deactivated,
}

/// What the app asks of its main window as the platform opens it.
#[derive(Clone, Debug, PartialEq)]
pub struct MainWindow {
    /// Its size in logical pixels.
    pub size: be_lib_geometry::Vec2,
    /// The id the system knows the program by (Wayland's app id), if it has one.
    pub app_id: Option<String>,
}

impl Default for MainWindow {
    fn default() -> Self {
        Self {
            size: be_lib_geometry::Vec2::new(1280.0, 800.0),
            app_id: None,
        }
    }
}

/// A window an app has open, as it asks its platform to show it (`App::windows`).
#[derive(Clone)]
pub struct AppWindow {
    /// The window: `WindowId::MAIN` for the main window, which every app has.
    pub id: WindowId,
    /// Where it opens: the main window where the platform opens its own, another at its
    /// placement: a display's (`display::Displays::placement`), or as a top-level window of its
    /// own (`top_level::TopLevels::placement`). A platform that cannot show it there shows it
    /// nowhere.
    pub placement: be_lib_ui_types::window::WindowPlacement,
    /// The size it opens at, in logical pixels.
    pub size: be_lib_geometry::Vec2,
    /// What the app wants of it now.
    pub state: WindowState,
    /// Where the platform reports what happened to it.
    pub reports: WindowReports,
}

impl AppWindow {
    /// A window `id` opening at `placement`, `size` logical pixels across, wanting nothing yet.
    pub fn new(
        id: WindowId,
        placement: be_lib_ui_types::window::WindowPlacement,
        size: be_lib_geometry::Vec2,
    ) -> Self {
        Self {
            id,
            placement,
            size,
            state: WindowState::default(),
            reports: WindowReports::default(),
        }
    }
}

/// A program a platform runs (as SDL or GLFW run theirs): the platform hands it every event and
/// asks it for frames, and it calls back on the `PlatformHandle` it is given.
pub trait App {
    /// The id the system knows the program by (Wayland's app id), if it has one, before
    /// `resumed`.
    fn app_id(&self) -> Option<String>;

    /// The windows it has open: the main window first, then each other it opened, in order. The
    /// platform opens one the list names that it has not, closes one the list no longer names,
    /// and reports what happens to each through its `reports`.
    fn windows(&self) -> &[AppWindow];

    /// The main window exists: the app loads what it draws with on `platform`'s window handle.
    fn resumed(&mut self, platform: &mut dyn PlatformHandle) -> Result<(), String>;

    /// What `window` draws into went away (Android's surface destroyed, as it is covered): the app
    /// lets go of drawing into it, and goes on drawing its others. The window stays open, unseen.
    /// The main one draws again once it is `resumed`, another once `PlatformHandle::surface` has
    /// something for it.
    fn suspended(&mut self, window: WindowId);

    fn event(&mut self, event: Event);

    /// Whether events wait for a frame.
    fn has_events(&self) -> bool;

    /// Runs a frame, if the app has one to run; `None` once it exited, before it resumed or while
    /// none of its windows has anything to draw into.
    fn frame(&mut self, platform: &mut dyn PlatformHandle) -> Option<Frame>;

    /// Presents what the last frame drew: whether it presents again.
    fn present(&mut self) -> bool;

    fn lifecycle(&mut self, change: Lifecycle);

    /// The main window was asked to close from outside: whether the app agreed, and exited.
    /// Another that closed is reported (`WindowReport::Closed`).
    fn close_requested(&mut self) -> bool;

    /// The system stops the program (a shutdown, a service manager, its terminal closing), which
    /// it cannot refuse: it has `left` to save what it holds and exit, and is ended soon after.
    /// Where the system ends a program without a word, as Android does and a browser, none comes:
    /// `Lifecycle::Background` says so before.
    fn stopped(&mut self, left: Duration) {
        let _ = left;
        self.exit();
    }

    /// What an assistive technology asks of `window`'s tree.
    fn accessibility(&mut self, window: WindowId, request: AccessibilityRequest);

    /// How often the display refreshes, as the app paces to it, once known.
    fn refresh_interval(&self) -> Option<Duration>;

    fn exit(&mut self);

    fn exited(&self) -> bool;

    /// Exits, and says whether the app stopped cleanly.
    fn outcome(&mut self) -> Result<(), String>;
}

#[cfg(test)]
mod tests;
