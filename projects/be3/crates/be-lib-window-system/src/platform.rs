//! What an app asks of the platform under it (`PlatformHandle`), and the native windows a
//! renderer draws into (`WindowHandle`).

use std::error::Error;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use accesskit::TreeUpdate;
use be_lib_ui_types::WindowId;
use be_lib_ui_types::files::FileSave;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::app::{App, Setup, Waker};
use crate::clip::Clip;
use crate::clipboard::PasteAnswer;
use crate::file_picker::{FilePickAnswer, FilePickRequest};
use crate::file_saver::{FileSaveAnswer, FileSaveRequest};
use crate::links::Unopened;
use crate::window::{Resize, WindowState};

/// A platform's run, which ends once its app exited, with how it ended.
pub type Running = Pin<Box<dyn Future<Output = Result<(), Box<dyn Error>>>>>;

/// A window system: it owns the event loop and the windows, and runs an `App` on them, handing
/// it every event and asking it for frames.
pub trait Platform {
    fn name(&self) -> &'static str;

    fn run(self: Box<Self>, app: Box<dyn App>) -> Running;
}

/// The native window a platform opened, which a program that reaches the OS itself (be-host's
/// focus mode on Windows) finds through `Setup::get`.
#[derive(Clone, Copy, Debug)]
pub struct NativeWindow(pub raw_window_handle::RawWindowHandle);

impl NativeWindow {
    pub fn win32(&self) -> Option<isize> {
        match self.0 {
            raw_window_handle::RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
            _ => None,
        }
    }
}

/// What a window draws into, as its platform has it.
#[derive(Clone)]
pub enum Surface {
    /// A native window (winit's, Android's).
    Native(Arc<dyn WindowHandle>),
    /// A native window the OS may take back at any time (Android's): a renderer draws to it
    /// only while `lease` stays at `handed`, and loading holds it (`SurfaceLease::hold`).
    Leased {
        window: Arc<dyn WindowHandle>,
        lease: Arc<SurfaceLease>,
        handed: u64,
    },
    /// A window no one sees, `width` by `height` pixels, which a renderer draws offscreen (the
    /// dummy platform's): the app treats it as covered, drawing each frame without presenting it.
    Offscreen { width: u32, height: u32 },
    /// The window `window`, `width` by `height` pixels, which the platform shows itself from the
    /// picture the renderer hands it each time it drew (the displays' platform, under a cursor).
    Pictured {
        window: WindowId,
        width: u32,
        height: u32,
    },
    /// A canvas in a web page, which a renderer opens asynchronously.
    #[cfg(target_arch = "wasm32")]
    Canvas(web_sys::HtmlCanvasElement),
}

/// Whether the device a program draws on is lost: set by whoever opened it, as it hears of the
/// loss, and read by what draws on it and by a platform that shows its pictures. The opener may
/// hear of it on any thread, between frames, so the window drawn on the device is woken for a frame.
#[derive(Clone, Default, Debug)]
pub struct Lost(Arc<Mutex<Loss>>);

#[derive(Default, Debug)]
struct Loss {
    lost: bool,
    wakes: Option<Waker>,
}

impl Lost {
    pub fn set(&self) {
        let wakes = {
            let mut loss = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            loss.lost = true;
            loss.wakes.take()
        };
        if let Some(waker) = wakes {
            waker.wake();
        }
    }

    pub fn is_lost(&self) -> bool {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).lost
    }

    /// Has the loss wake `waker` once, at once if it came already.
    pub fn wakes(&self, waker: Waker) {
        let mut loss = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if !loss.lost {
            loss.wakes = Some(waker);
            return;
        }
        drop(loss);
        waker.wake();
    }
}

/// Where drawing a window changed its picture (`Surface::Pictured`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Changed {
    Everything,
    /// These parts of its pixels, `[x, y, width, height]` each.
    Parts(Vec<[u32; 4]>),
}

impl Changed {
    pub const NOTHING: Self = Self::Parts(Vec::new());

    /// What this and then `other` changed.
    pub fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::Parts(mut parts), Self::Parts(more)) => {
                parts.extend(more);
                Self::Parts(parts)
            }
            _ => Self::Everything,
        }
    }
}

/// A native window a renderer can draw into.
pub trait WindowHandle: HasWindowHandle + HasDisplayHandle + Send + Sync {}

impl<T: HasWindowHandle + HasDisplayHandle + Send + Sync> WindowHandle for T {}

/// What an app asks of the platform under it: its windows, the clipboard, files, the share
/// sheet and accessibility. Every method has a default, so a platform implements only what it
/// has; beui's layers receive the handle below them and forward to it by default.
pub trait PlatformHandle {
    /// Puts `clip` on the clipboard. A platform keeps it to answer pastes of
    /// what it cannot put on the system clipboard (lazy representations, be3
    /// formats), until another program copies.
    fn copy(&mut self, _clip: Clip) {}

    /// Hands `clip` to the platform's share sheet (the web's `navigator.share`,
    /// Android's send intent). Called at the end of the frame whose input asked
    /// for it, so still within the press's user gesture. Only called where
    /// `has_share_sheet` says there is one.
    fn share(&mut self, _clip: Clip) {}

    /// Opens `url`, a page of the web (`links::is_web`), in the person's browser. Called at the
    /// end of the frame whose input asked for it, as `share` is.
    fn open_link(&mut self, url: &str) -> Result<(), Unopened> {
        let _ = url;
        Err(Unopened::Failed(
            "Opening a link is unavailable here.".to_owned(),
        ))
    }

    /// True where the platform has the system's cursors to show for a window's `CursorIcon`
    /// (`WindowRequests::cursor`). Where it has none (a login session's displays), the runner
    /// hands it each icon drawn as an image (`WindowState::cursor_image`), and it shows that.
    fn has_system_cursors(&self) -> bool {
        true
    }

    /// True where the platform has a share sheet for `share`.
    fn has_share_sheet(&self) -> bool {
        false
    }

    /// Answers with the first of `formats` the clipboard holds.
    fn paste(&mut self, formats: &[String], answer: PasteAnswer) {
        let _ = formats;
        answer.send(None);
    }

    fn pick_file(&mut self, request: FilePickRequest, answer: FilePickAnswer) {
        let _ = request;
        answer.send(Err("Choosing a file is unavailable here".to_owned()));
    }

    fn save_file(&mut self, request: FileSaveRequest, answer: FileSaveAnswer) {
        let _ = request;
        answer.send(FileSave::Failed(
            "Saving a file is unavailable here".to_owned(),
        ));
    }

    /// True where Ctrl+V already arrives as a paste (the browser's paste event, an
    /// app's host), so the runner does not also ask `paste` for it.
    fn delivers_paste_shortcut(&self) -> bool {
        false
    }

    fn shows_keyboard(&self) -> bool {
        false
    }

    /// Called with the new and previously shown state of `window` only when they differ, so a
    /// platform compares only the fields it acts on. A new `WindowState` field means
    /// changes here and in every platform that uses it.
    fn show_window(&mut self, _window: WindowId, _state: &WindowState, _shown: &WindowState) {}

    /// Only a headless window can be resized by the program or a driver.
    fn resize(&mut self, _resize: Resize) -> Result<(), String> {
        Err("this window cannot be resized from here; run the program headless".to_owned())
    }

    fn set_fullscreen(&mut self, _fullscreen: bool) {}

    /// Brings `window` before the person, in front of whatever covers it.
    fn raise_window(&mut self, _window: WindowId) {}

    fn publish_accessibility(&mut self, _window: WindowId, _tree: &mut dyn FnMut() -> TreeUpdate) {}

    /// Wakes the app from any thread: the platform runs a frame soon after.
    fn waker(&self) -> Option<Waker> {
        None
    }

    /// What `window` draws into, for a renderer to draw there, while it exists.
    fn surface(&self, _window: WindowId) -> Option<Surface> {
        None
    }

    /// `window`'s size in physical pixels, once it exists.
    fn window_size(&self, _window: WindowId) -> Option<(u32, u32)> {
        None
    }

    /// The app's last frame had `threads` work for `worked`, of the `refresh` the display leaves one:
    /// the window's own, which comes first, and those it waited for, by the system's ids. Answers
    /// whether the system is told of them, so that it gives them the processor that takes, as
    /// Android does. Called as each frame starts that presented something before.
    fn frame_worked(&mut self, threads: &[i32], worked: Duration, refresh: Duration) -> bool {
        let _ = (threads, worked, refresh);
        false
    }

    /// Hands the app what the platform offers it beside the window (winit's window itself, a
    /// display list), which it finds through `Setup::get`.
    fn provide(&self, _setup: &mut Setup) {}
}

/// Lets another thread take the window's surface away from a renderer running on
/// the platform's thread, as Android's `surfaceDestroyed` does: the surface must
/// be out of use when it returns. `revoke` waits only for a draw in progress,
/// never for a whole frame, so a long step of the program cannot hold it up. A
/// draw in progress may itself be waiting for the swapchain's next image, so
/// `revoke` can wait about a display refresh.
///
/// The renderer is detached later, on the platform's thread, so its swapchain
/// can outlive the surface; a platform whose graphics API minds that (EGL)
/// waits briefly for the detach before it revokes.
///
/// Each surface the platform is handed is a lease, numbered by `current` on the
/// thread that hands it over and given to `Leased::attaching` before the renderer
/// is attached to it. Once `revoke` ends that lease, the renderer does not touch
/// the surface again: what would draw to it does nothing until the platform
/// detaches the renderer and attaches the next surface.
#[derive(Default)]
pub struct SurfaceLease {
    current: std::sync::Mutex<u64>,
}

impl SurfaceLease {
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    /// The lease of the surface the platform is being handed now.
    pub fn current(&self) -> u64 {
        *self.lock()
    }

    /// Whether something holds the surface now (a draw, a load probing it).
    pub fn held(&self) -> bool {
        self.current.try_lock().is_err()
    }

    /// Ends the current surface's lease. Returns once nothing draws to it.
    pub fn revoke(&self) {
        *self.lock() += 1;
    }

    /// Keeps the surface of lease `handed` from being revoked while the guard
    /// lives, as while renderers load and probe it; `None` once it has been.
    /// Loading at a cold start opens the GPU, and `revoke` (Android's
    /// `surfaceDestroyed`, on the UI thread) waits that long if it comes then.
    pub fn hold(&self, handed: u64) -> Option<SurfaceHeld<'_>> {
        let current = self.lock();
        (*current == handed).then_some(SurfaceHeld { _held: current })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, u64> {
        self.current
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// A surface kept from being revoked (`SurfaceLease::hold`) while it lives.
pub struct SurfaceHeld<'a> {
    _held: std::sync::MutexGuard<'a, u64>,
}
