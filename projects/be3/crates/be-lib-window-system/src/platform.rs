//! What an app asks of the platform under it (`PlatformHandle`), and the native windows a
//! renderer draws into (`WindowHandle`).

use std::error::Error;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use accesskit::TreeUpdate;
use be_lib_ui_types::WindowId;
use be_lib_ui_types::files::FileSave;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::app::{App, Setup, Waker};
use crate::clip::Clip;
use crate::clipboard::PasteAnswer;
use crate::file_picker::{FilePickAnswer, FilePickRequest};
use crate::file_saver::{FileSaveAnswer, FileSaveRequest};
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

    /// Called with the new and previously shown state only when they differ, so a
    /// platform compares only the fields it acts on. A new `WindowState` field means
    /// changes here and in every platform that uses it.
    fn show_window(&mut self, _window: &WindowState, _shown: &WindowState) {}

    /// Only a headless window can be resized by the program or a driver.
    fn resize(&mut self, _resize: Resize) -> Result<(), String> {
        Err("this window cannot be resized from here; run the program headless".to_owned())
    }

    fn set_fullscreen(&mut self, _fullscreen: bool) {}

    fn raise_window(&mut self) {}

    fn publish_accessibility(&mut self, _tree: &mut dyn FnMut() -> TreeUpdate) {}

    /// Wakes the app from any thread: the platform runs a frame soon after.
    fn waker(&self) -> Option<Waker> {
        None
    }

    /// The native window `window` is, for a renderer to draw into, once it exists.
    fn window_handle(&self, _window: WindowId) -> Option<Arc<dyn WindowHandle>> {
        None
    }

    /// `window`'s size in physical pixels, once it exists.
    fn window_size(&self, _window: WindowId) -> Option<(u32, u32)> {
        None
    }

    /// Hands the app what the platform offers it beside the window (winit's window itself, a
    /// display list), which it finds through `Setup::get`.
    fn provide(&self, _setup: &mut Setup) {}
}
