//! What a document asks of the platform it runs on and waits on: the clipboard, the share
//! sheet, a paste, and file dialogs. The document queues them during a frame and hands them to
//! its `Context` at the end of it; answers come back through the `Context` in a later frame.

use be_lib_window_system::clip::Clip;
use crate::context::Context;
use be_lib_window_system::file_picker::FilePickId;
use be_lib_window_system::file_saver::FileSaveId;
use beui_types::{FileFilter, FilePick, FileSave, SavedFile};

type PickedCallback = Box<dyn FnOnce(FilePick)>;
type SavedCallback = Box<dyn FnOnce(FileSave)>;

#[derive(Default)]
pub(crate) struct DocumentRequests {
    copied: Option<Clip>,
    shared: Option<Clip>,
    paste: bool,
    unsent_picks: Vec<(FileFilter, PickedCallback)>,
    waiting_picks: Vec<(FilePickId, PickedCallback)>,
    unsent_saves: Vec<(SavedFile, SavedCallback)>,
    waiting_saves: Vec<(FileSaveId, SavedCallback)>,
}

impl DocumentRequests {
    pub(crate) fn copy(&mut self, clip: Clip) {
        self.copied = Some(clip);
    }

    pub(crate) fn share(&mut self, clip: Clip) {
        self.shared = Some(clip);
    }

    pub(crate) fn request_paste(&mut self) {
        self.paste = true;
    }

    pub(crate) fn paste_requested(&self) -> bool {
        self.paste
    }

    pub(crate) fn pick_file(&mut self, filter: FileFilter, picked: PickedCallback) {
        self.unsent_picks.push((filter, picked));
    }

    pub(crate) fn save_file(&mut self, file: SavedFile, saved: SavedCallback) {
        self.unsent_saves.push((file, saved));
    }

    /// Hands the frame's clipboard, share and paste requests to `ctx`.
    pub(crate) fn send_clipboard(&mut self, ctx: &Context) {
        if let Some(clip) = self.copied.take() {
            ctx.requests().copy(clip);
        }
        if let Some(clip) = self.shared.take() {
            ctx.requests().share(clip);
        }
        if std::mem::take(&mut self.paste) {
            ctx.requests().request_paste();
        }
    }

    /// Opens the file dialogs asked for since the last frame.
    pub(crate) fn send_file_dialogs(&mut self, ctx: &Context) {
        for (filter, picked) in std::mem::take(&mut self.unsent_picks) {
            let id = ctx.requests().pick_file(filter);
            self.waiting_picks.push((id, picked));
        }
        for (file, saved) in std::mem::take(&mut self.unsent_saves) {
            let id = ctx.requests().save_file(file);
            self.waiting_saves.push((id, saved));
        }
    }

    /// The answers `ctx` has for the dialogs waiting on one, each ready to be told; the rest
    /// go on waiting.
    pub(crate) fn answered_file_dialogs(&mut self, ctx: &Context) -> Vec<Box<dyn FnOnce()>> {
        let mut delivered: Vec<Box<dyn FnOnce()>> = Vec::new();
        for (id, picked) in std::mem::take(&mut self.waiting_picks) {
            match ctx.requests().take_file_pick(id) {
                Some(pick) => delivered.push(Box::new(move || picked(pick))),
                None => self.waiting_picks.push((id, picked)),
            }
        }
        for (id, saved) in std::mem::take(&mut self.waiting_saves) {
            match ctx.requests().take_file_save(id) {
                Some(save) => delivered.push(Box::new(move || saved(save))),
                None => self.waiting_saves.push((id, saved)),
            }
        }
        delivered
    }
}
