use std::time::{Duration, Instant};

use accesskit::TreeUpdate;

use crate::renderer::Capture;
use be_lib_window_system::app::Setup;
use be_lib_window_system::clip::Clip;
use be_lib_window_system::clipboard::PasteAnswer;
use be_lib_window_system::file_picker::{FilePickAnswer, FilePickRequest};
use be_lib_window_system::file_saver::{FileSaveAnswer, FileSaveRequest};
use be_lib_window_system::links::Unopened;
use be_lib_window_system::window::{Resize, WindowState};
use beui_core::context::Context;
use beui_core::frame_output::{FrameOutput, WindowOutput};
use beui_core::program::Program;
use beui_types::{Pos2, Vec2};
use beui_types::{WindowId, WindowRequest};

use super::Incoming;
use be_lib_window_system::app::Frame;
use be_lib_window_system::platform::PlatformHandle;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LayerView {
    pub platform: Vec2,
    pub pixels_per_point: f32,
    pub now: Instant,
}

#[derive(Clone, Default)]
pub struct Shown {
    pub windows: Vec<WindowOutput>,
    pub requests: Vec<WindowRequest>,
}

impl Shown {
    pub fn of(output: &FrameOutput) -> Self {
        Self {
            windows: output.windows.clone(),
            requests: output.window_requests.clone(),
        }
    }

    pub fn window(&self, window: WindowId) -> Option<&WindowOutput> {
        self.windows.iter().find(|shown| shown.id == window)
    }

    pub fn main(&self) -> Option<&WindowOutput> {
        self.window(WindowId::MAIN)
    }
}

/// Middleware between a platform and the program. In a stack the layer nearest
/// the platform comes first: input goes up (bottom first), output and service
/// calls go down (top first). Every hook defaults to changing nothing. An
/// `Rc<RefCell<L>>` is a layer too, so a test can keep a handle on one it stacked.
pub trait Layer {
    fn attach(&mut self, _context: &Context) {}

    fn setup(&mut self, _setup: &Setup) {}

    /// A layer that paces frames (an XR headset) blocks for the next one and returns
    /// its predicted display time. While any layer paces, the runner turns vsync off
    /// and keeps framing a window with no size, unseen at its last size.
    fn pace(&mut self) -> Option<Instant> {
        None
    }

    fn now(&mut self, now: Instant) -> Instant {
        now
    }

    /// A layer that steps the program (a driven session whose clock is stopped, between its
    /// commands) holds its frames: none runs, and the input and events waiting keep for the next
    /// frame the layer lets run. It wakes the runner when it lets them run again.
    fn holds_frames(&self) -> bool {
        false
    }

    fn input(&mut self, _incoming: &mut Vec<Incoming>, _frame: &mut LayerFrame<'_>) {}

    fn output(&mut self, _shown: &mut Shown, _output: &FrameOutput, _frame: &mut LayerFrame<'_>) {}

    fn framed(&mut self, _frame: &mut Frame, _output: &FrameOutput, _layer: &mut LayerFrame<'_>) {}

    /// Keeps an occluded window's frames drawn (a driver taking a shot).
    fn wants_sight(&self) -> bool {
        false
    }

    /// Asked top first after `input`; the first `Some` overrides whether the
    /// platform reports a keyboard attached.
    fn keyboard_attached(&self) -> Option<bool> {
        None
    }

    /// Whether it wants what `window`, one the platform shows, was last drawn (`captured`):
    /// `drawn` anew just now, or as it was, where this frame changed nothing it shows.
    fn wants_capture(&self, _window: WindowId, _drawn: bool) -> bool {
        false
    }

    fn captured(&mut self, _window: WindowId, _capture: Option<Capture>) {}

    /// Asks, once, that the renderer lose its device as a lost device is (a driver's
    /// `lose-gpu`), before the frame recovers from what is lost; `device_lost` says whether it
    /// could.
    fn take_device_loss(&mut self) -> bool {
        false
    }

    fn device_lost(&mut self, _lost: bool) {}

    fn up(&self, window: WindowId, at: Pos2) -> Option<(WindowId, Pos2)> {
        Some((window, at))
    }

    fn down(&self, window: WindowId, at: Pos2) -> Option<(WindowId, Pos2)> {
        Some((window, at))
    }

    fn copy(&mut self, clip: Clip, below: &mut dyn PlatformHandle) {
        below.copy(clip);
    }

    fn share(&mut self, clip: Clip, below: &mut dyn PlatformHandle) {
        below.share(clip);
    }

    fn open_link(&mut self, url: &str, below: &mut dyn PlatformHandle) -> Result<(), Unopened> {
        below.open_link(url)
    }

    fn paste(&mut self, formats: &[String], answer: PasteAnswer, below: &mut dyn PlatformHandle) {
        below.paste(formats, answer);
    }

    fn pick_file(
        &mut self,
        request: FilePickRequest,
        answer: FilePickAnswer,
        below: &mut dyn PlatformHandle,
    ) {
        below.pick_file(request, answer);
    }

    fn save_file(
        &mut self,
        request: FileSaveRequest,
        answer: FileSaveAnswer,
        below: &mut dyn PlatformHandle,
    ) {
        below.save_file(request, answer);
    }

    fn delivers_paste_shortcut(&self, below: &dyn PlatformHandle) -> bool {
        below.delivers_paste_shortcut()
    }

    fn shows_keyboard(&self, below: &dyn PlatformHandle) -> bool {
        below.shows_keyboard()
    }

    fn has_share_sheet(&self, below: &dyn PlatformHandle) -> bool {
        below.has_share_sheet()
    }

    fn has_system_cursors(&self, below: &dyn PlatformHandle) -> bool {
        below.has_system_cursors()
    }

    fn show_window(
        &mut self,
        window: WindowId,
        state: &WindowState,
        shown: &WindowState,
        below: &mut dyn PlatformHandle,
    ) {
        below.show_window(window, state, shown);
    }

    fn resize(&mut self, resize: Resize, below: &mut dyn PlatformHandle) -> Result<(), String> {
        below.resize(resize)
    }

    fn set_fullscreen(&mut self, fullscreen: bool, below: &mut dyn PlatformHandle) {
        below.set_fullscreen(fullscreen);
    }

    fn raise_window(&mut self, window: WindowId, below: &mut dyn PlatformHandle) {
        below.raise_window(window);
    }

    fn publish_accessibility(
        &mut self,
        window: WindowId,
        tree: &mut dyn FnMut() -> TreeUpdate,
        below: &mut dyn PlatformHandle,
    ) {
        below.publish_accessibility(window, tree);
    }

    fn frame_worked(
        &mut self,
        threads: &[i32],
        worked: Duration,
        refresh: Duration,
        below: &mut dyn PlatformHandle,
    ) -> bool {
        below.frame_worked(threads, worked, refresh)
    }
}

pub struct Below<'a> {
    pub(crate) layers: &'a mut [Box<dyn Layer>],
    pub(crate) platform: &'a mut dyn PlatformHandle,
}

impl Below<'_> {
    pub fn to_platform(&self, window: WindowId, at: Pos2) -> Option<(WindowId, Pos2)> {
        self.layers
            .iter()
            .rev()
            .try_fold((window, at), |(window, at), layer| layer.down(window, at))
    }

    pub fn from_platform(&self, window: WindowId, at: Pos2) -> Option<(WindowId, Pos2)> {
        self.layers
            .iter()
            .try_fold((window, at), |(window, at), layer| layer.up(window, at))
    }

    fn beneath(&self) -> Beneath<'_> {
        Beneath {
            layers: &*self.layers,
            platform: &*self.platform,
        }
    }

    fn split(&mut self) -> Option<(&mut Box<dyn Layer>, Below<'_>)> {
        let (top, rest) = self.layers.split_last_mut()?;
        Some((
            top,
            Below {
                layers: rest,
                platform: &mut *self.platform,
            },
        ))
    }
}

impl PlatformHandle for Below<'_> {
    fn copy(&mut self, clip: Clip) {
        match self.split() {
            Some((top, mut below)) => top.copy(clip, &mut below),
            None => self.platform.copy(clip),
        }
    }

    fn share(&mut self, clip: Clip) {
        match self.split() {
            Some((top, mut below)) => top.share(clip, &mut below),
            None => self.platform.share(clip),
        }
    }

    fn open_link(&mut self, url: &str) -> Result<(), Unopened> {
        match self.split() {
            Some((top, mut below)) => top.open_link(url, &mut below),
            None => self.platform.open_link(url),
        }
    }

    fn paste(&mut self, formats: &[String], answer: PasteAnswer) {
        match self.split() {
            Some((top, mut below)) => top.paste(formats, answer, &mut below),
            None => self.platform.paste(formats, answer),
        }
    }

    fn pick_file(&mut self, request: FilePickRequest, answer: FilePickAnswer) {
        match self.split() {
            Some((top, mut below)) => top.pick_file(request, answer, &mut below),
            None => self.platform.pick_file(request, answer),
        }
    }

    fn save_file(&mut self, request: FileSaveRequest, answer: FileSaveAnswer) {
        match self.split() {
            Some((top, mut below)) => top.save_file(request, answer, &mut below),
            None => self.platform.save_file(request, answer),
        }
    }

    fn delivers_paste_shortcut(&self) -> bool {
        self.beneath().delivers_paste_shortcut()
    }

    fn shows_keyboard(&self) -> bool {
        self.beneath().shows_keyboard()
    }

    fn has_share_sheet(&self) -> bool {
        self.beneath().has_share_sheet()
    }

    fn has_system_cursors(&self) -> bool {
        self.beneath().has_system_cursors()
    }

    fn show_window(&mut self, window: WindowId, state: &WindowState, shown: &WindowState) {
        match self.split() {
            Some((top, mut below)) => top.show_window(window, state, shown, &mut below),
            None => self.platform.show_window(window, state, shown),
        }
    }

    fn resize(&mut self, resize: Resize) -> Result<(), String> {
        match self.split() {
            Some((top, mut below)) => top.resize(resize, &mut below),
            None => self.platform.resize(resize),
        }
    }

    fn set_fullscreen(&mut self, fullscreen: bool) {
        match self.split() {
            Some((top, mut below)) => top.set_fullscreen(fullscreen, &mut below),
            None => self.platform.set_fullscreen(fullscreen),
        }
    }

    fn raise_window(&mut self, window: WindowId) {
        match self.split() {
            Some((top, mut below)) => top.raise_window(window, &mut below),
            None => self.platform.raise_window(window),
        }
    }

    fn publish_accessibility(&mut self, window: WindowId, tree: &mut dyn FnMut() -> TreeUpdate) {
        match self.split() {
            Some((top, mut below)) => top.publish_accessibility(window, tree, &mut below),
            None => self.platform.publish_accessibility(window, tree),
        }
    }

    fn frame_worked(&mut self, threads: &[i32], worked: Duration, refresh: Duration) -> bool {
        match self.split() {
            Some((top, mut below)) => top.frame_worked(threads, worked, refresh, &mut below),
            None => self.platform.frame_worked(threads, worked, refresh),
        }
    }
}

struct Beneath<'a> {
    layers: &'a [Box<dyn Layer>],
    platform: &'a dyn PlatformHandle,
}

impl PlatformHandle for Beneath<'_> {
    fn delivers_paste_shortcut(&self) -> bool {
        match self.layers.split_last() {
            Some((top, rest)) => top.delivers_paste_shortcut(&Beneath {
                layers: rest,
                platform: self.platform,
            }),
            None => self.platform.delivers_paste_shortcut(),
        }
    }

    fn shows_keyboard(&self) -> bool {
        match self.layers.split_last() {
            Some((top, rest)) => top.shows_keyboard(&Beneath {
                layers: rest,
                platform: self.platform,
            }),
            None => self.platform.shows_keyboard(),
        }
    }

    fn has_share_sheet(&self) -> bool {
        match self.layers.split_last() {
            Some((top, rest)) => top.has_share_sheet(&Beneath {
                layers: rest,
                platform: self.platform,
            }),
            None => self.platform.has_share_sheet(),
        }
    }

    fn has_system_cursors(&self) -> bool {
        match self.layers.split_last() {
            Some((top, rest)) => top.has_system_cursors(&Beneath {
                layers: rest,
                platform: self.platform,
            }),
            None => self.platform.has_system_cursors(),
        }
    }
}

pub struct Above<'a> {
    pub(crate) layers: &'a [Box<dyn Layer>],
}

impl Above<'_> {
    pub fn to_program(&self, window: WindowId, at: Pos2) -> Option<(WindowId, Pos2)> {
        self.layers
            .iter()
            .try_fold((window, at), |(window, at), layer| layer.up(window, at))
    }

    pub fn from_program(&self, window: WindowId, at: Pos2) -> Option<(WindowId, Pos2)> {
        self.layers
            .iter()
            .rev()
            .try_fold((window, at), |(window, at), layer| layer.down(window, at))
    }
}

pub struct LayerFrame<'a> {
    pub view: LayerView,
    pub context: &'a Context,
    pub program: &'a mut dyn Program,
    pub below: Below<'a>,
    pub above: Above<'a>,
    pub started: Instant,
    pub(crate) closing: &'a mut bool,
}

impl LayerFrame<'_> {
    pub fn close(&mut self) {
        *self.closing = true;
    }
}

impl<L: Layer> Layer for std::rc::Rc<std::cell::RefCell<L>> {
    fn attach(&mut self, context: &Context) {
        self.borrow_mut().attach(context);
    }

    fn setup(&mut self, setup: &Setup) {
        self.borrow_mut().setup(setup);
    }

    fn pace(&mut self) -> Option<Instant> {
        self.borrow_mut().pace()
    }

    fn holds_frames(&self) -> bool {
        self.borrow().holds_frames()
    }

    fn now(&mut self, now: Instant) -> Instant {
        self.borrow_mut().now(now)
    }

    fn input(&mut self, incoming: &mut Vec<Incoming>, frame: &mut LayerFrame<'_>) {
        self.borrow_mut().input(incoming, frame);
    }

    fn output(&mut self, shown: &mut Shown, output: &FrameOutput, frame: &mut LayerFrame<'_>) {
        self.borrow_mut().output(shown, output, frame);
    }

    fn framed(&mut self, frame: &mut Frame, output: &FrameOutput, layer: &mut LayerFrame<'_>) {
        self.borrow_mut().framed(frame, output, layer);
    }

    fn wants_sight(&self) -> bool {
        self.borrow().wants_sight()
    }

    fn keyboard_attached(&self) -> Option<bool> {
        self.borrow().keyboard_attached()
    }

    fn wants_capture(&self, window: WindowId, drawn: bool) -> bool {
        self.borrow().wants_capture(window, drawn)
    }

    fn captured(&mut self, window: WindowId, capture: Option<Capture>) {
        self.borrow_mut().captured(window, capture);
    }

    fn take_device_loss(&mut self) -> bool {
        self.borrow_mut().take_device_loss()
    }

    fn device_lost(&mut self, lost: bool) {
        self.borrow_mut().device_lost(lost);
    }

    fn up(&self, window: WindowId, at: Pos2) -> Option<(WindowId, Pos2)> {
        self.borrow().up(window, at)
    }

    fn down(&self, window: WindowId, at: Pos2) -> Option<(WindowId, Pos2)> {
        self.borrow().down(window, at)
    }

    fn copy(&mut self, clip: Clip, below: &mut dyn PlatformHandle) {
        self.borrow_mut().copy(clip, below);
    }

    fn share(&mut self, clip: Clip, below: &mut dyn PlatformHandle) {
        self.borrow_mut().share(clip, below);
    }

    fn open_link(&mut self, url: &str, below: &mut dyn PlatformHandle) -> Result<(), Unopened> {
        self.borrow_mut().open_link(url, below)
    }

    fn paste(&mut self, formats: &[String], answer: PasteAnswer, below: &mut dyn PlatformHandle) {
        self.borrow_mut().paste(formats, answer, below);
    }

    fn pick_file(
        &mut self,
        request: FilePickRequest,
        answer: FilePickAnswer,
        below: &mut dyn PlatformHandle,
    ) {
        self.borrow_mut().pick_file(request, answer, below);
    }

    fn save_file(
        &mut self,
        request: FileSaveRequest,
        answer: FileSaveAnswer,
        below: &mut dyn PlatformHandle,
    ) {
        self.borrow_mut().save_file(request, answer, below);
    }

    fn delivers_paste_shortcut(&self, below: &dyn PlatformHandle) -> bool {
        self.borrow().delivers_paste_shortcut(below)
    }

    fn shows_keyboard(&self, below: &dyn PlatformHandle) -> bool {
        self.borrow().shows_keyboard(below)
    }

    fn has_share_sheet(&self, below: &dyn PlatformHandle) -> bool {
        self.borrow().has_share_sheet(below)
    }

    fn has_system_cursors(&self, below: &dyn PlatformHandle) -> bool {
        self.borrow().has_system_cursors(below)
    }

    fn show_window(
        &mut self,
        window: WindowId,
        state: &WindowState,
        shown: &WindowState,
        below: &mut dyn PlatformHandle,
    ) {
        self.borrow_mut().show_window(window, state, shown, below);
    }

    fn resize(&mut self, resize: Resize, below: &mut dyn PlatformHandle) -> Result<(), String> {
        self.borrow_mut().resize(resize, below)
    }

    fn set_fullscreen(&mut self, fullscreen: bool, below: &mut dyn PlatformHandle) {
        self.borrow_mut().set_fullscreen(fullscreen, below);
    }

    fn raise_window(&mut self, window: WindowId, below: &mut dyn PlatformHandle) {
        self.borrow_mut().raise_window(window, below);
    }

    fn publish_accessibility(
        &mut self,
        window: WindowId,
        tree: &mut dyn FnMut() -> TreeUpdate,
        below: &mut dyn PlatformHandle,
    ) {
        self.borrow_mut().publish_accessibility(window, tree, below);
    }

    fn frame_worked(
        &mut self,
        threads: &[i32],
        worked: Duration,
        refresh: Duration,
        below: &mut dyn PlatformHandle,
    ) -> bool {
        self.borrow_mut()
            .frame_worked(threads, worked, refresh, below)
    }
}
