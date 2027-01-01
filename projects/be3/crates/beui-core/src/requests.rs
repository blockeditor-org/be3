//! What a document asks of the platform it runs on and waits on: the clipboard, the share
//! sheet, a paste, links and file dialogs. The document queues them during a frame and hands them to
//! its `Context` at the end of it; answers come back through the `Context` in a later frame.

use crate::context::Context;
use be_lib_window_system::clip::Clip;
use be_lib_window_system::file_picker::FilePickId;
use be_lib_window_system::file_saver::FileSaveId;
use be_lib_window_system::links::LinkOpen;
use beui_reactive::{OwnedSignal, ReadSignal};
use beui_types::{FileFilter, FilePick, FileSave, SavedFile};

type PickedCallback = Box<dyn FnOnce(FilePick)>;
type SavedCallback = Box<dyn FnOnce(FileSave)>;

/// What a document asks of its platform (`Document::requests`).
pub struct DocumentRequests {
    copied: Option<Clip>,
    shared: Option<Clip>,
    links: Vec<LinkOpen>,
    paste: bool,
    unsent_picks: Vec<(FileFilter, PickedCallback)>,
    waiting_picks: Vec<(FilePickId, PickedCallback)>,
    unsent_saves: Vec<(SavedFile, SavedCallback)>,
    waiting_saves: Vec<(FileSaveId, SavedCallback)>,
    share_sheet: OwnedSignal<bool>,
}

impl DocumentRequests {
    pub(crate) fn new() -> Self {
        Self {
            copied: None,
            shared: None,
            links: Vec::new(),
            paste: false,
            unsent_picks: Vec::new(),
            waiting_picks: Vec::new(),
            unsent_saves: Vec::new(),
            waiting_saves: Vec::new(),
            share_sheet: OwnedSignal::new(false),
        }
    }

    /// Puts `clip` on the clipboard at the end of the frame.
    pub fn copy(&mut self, clip: Clip) {
        self.copied = Some(clip);
    }

    /// Hands `clip` to the platform's share sheet at the end of the frame.
    pub fn share(&mut self, clip: Clip) {
        self.shared = Some(clip);
    }

    /// Opens `link` in the person's browser at the end of the frame, and answers it.
    pub fn open_link(&mut self, link: LinkOpen) {
        self.links.push(link);
    }

    /// Whether the platform has a share sheet for `share`.
    pub fn watch_share_sheet(&self) -> ReadSignal<bool> {
        self.share_sheet.read_only()
    }

    pub(crate) fn share_sheet_writer(&self) -> ::beui_reactive::Signal<bool> {
        self.share_sheet.handle()
    }

    /// Asks for what the clipboard holds, which comes as a paste in a later frame.
    pub fn request_paste(&mut self) {
        self.paste = true;
    }

    pub(crate) fn paste_requested(&self) -> bool {
        self.paste
    }

    /// Opens a dialog to pick a file `filter` takes; `picked` hears what came of it.
    pub fn pick_file(&mut self, filter: FileFilter, picked: impl FnOnce(FilePick) + 'static) {
        self.unsent_picks.push((filter, Box::new(picked)));
    }

    /// Opens a dialog to save `file`; `saved` hears what came of it.
    pub fn save_file(&mut self, file: SavedFile, saved: impl FnOnce(FileSave) + 'static) {
        self.unsent_saves.push((file, Box::new(saved)));
    }

    /// Hands the frame's clipboard, share, link and paste requests to `ctx`. Whether one is a
    /// paste.
    pub(crate) fn send_asked(&mut self, ctx: &Context) -> bool {
        if let Some(clip) = self.copied.take() {
            ctx.requests().copy(clip);
        }
        if let Some(clip) = self.shared.take() {
            ctx.requests().share(clip);
        }
        for link in std::mem::take(&mut self.links) {
            ctx.requests().open_link(link);
        }
        let pastes = std::mem::take(&mut self.paste);
        if pastes {
            ctx.requests().request_paste();
        }
        pastes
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
