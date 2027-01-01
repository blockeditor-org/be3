//! What a context does for its documents through the platform: the clipboard, the share
//! sheet, pastes, links and file dialogs, queued for the runner each frame and answered later.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use beui_types::{ClipItem, FileFilter, FilePick, FileSave, SavedFile};

use be_lib_window_system::clip::Clip;
use be_lib_window_system::clipboard::{ClipboardRead, PasteRequest};
use be_lib_window_system::file_picker::{FilePickId, FilePickRequest};
use be_lib_window_system::file_saver::{FileSaveId, FileSaveRequest};
use be_lib_window_system::links::LinkOpen;

pub(crate) type CopyWatcher = Rc<dyn Fn(&Clip)>;

/// What a context's program asks of the platform's clipboard, share sheet and file dialogs, and
/// what the platform answers (`Context::requests`).
pub(crate) struct RequestsState {
    pub(crate) copied: RefCell<Option<Clip>>,
    pub(crate) shared: RefCell<Option<Clip>>,
    pub(crate) share_sheet: Cell<bool>,
    pub(crate) paste: Cell<Option<PasteRequest>>,
    pub(crate) clipboard_reads: RefCell<Vec<ClipboardRead>>,
    pub(crate) links: RefCell<Vec<LinkOpen>>,
    pub(crate) copy_watchers: RefCell<Vec<CopyWatcher>>,
    pub(crate) file_pick_requests: RefCell<Vec<FilePickRequest>>,
    pub(crate) file_picks: RefCell<Vec<(FilePickId, FilePick)>>,
    pub(crate) next_file_pick: Cell<u64>,
    pub(crate) file_save_requests: RefCell<Vec<FileSaveRequest>>,
    pub(crate) file_saves: RefCell<Vec<(FileSaveId, FileSave)>>,
    pub(crate) next_file_save: Cell<u64>,
}

impl RequestsState {
    /// Puts `clip` on the clipboard at the end of the frame.
    pub(crate) fn copy(&self, clip: Clip) {
        *self.copied.borrow_mut() = Some(clip);
    }

    /// Hands `clip` to the platform's share sheet at the end of the frame, where
    /// `has_share_sheet` says it has one.
    pub(crate) fn share(&self, clip: Clip) {
        *self.shared.borrow_mut() = Some(clip);
    }

    /// Opens `link` in the person's browser at the end of the frame.
    pub(crate) fn open_link(&self, link: LinkOpen) {
        self.links.borrow_mut().push(link);
    }

    /// Whether the platform has a share sheet, as its runner last said.
    pub(crate) fn has_share_sheet(&self) -> bool {
        self.share_sheet.get()
    }

    /// Says whether the platform has a share sheet, as its runner finds.
    pub(crate) fn set_share_sheet(&self, sheet: bool) {
        self.share_sheet.set(sheet);
    }

    /// Asks the platform to paste, unless a paste is asked already.
    pub(crate) fn request_paste(&self) {
        if self.paste.get().is_none() {
            self.paste.set(Some(PasteRequest::Asked));
        }
    }

    /// Asks the platform for a paste the person typed (the platform's paste key).
    pub(crate) fn request_typed_paste(&self) {
        self.paste.set(Some(PasteRequest::Typed));
    }

    /// Ctrl+V, or Ctrl+Shift+V (`plain`), which pastes plain text only.
    pub(crate) fn paste_shortcut(&self, plain: bool) {
        self.paste.set(Some(PasteRequest::Shortcut { plain }));
    }

    /// Reads the clipboard for the program itself, outside any focus: the first
    /// of `formats` it holds. Answered at the start of a later frame, `None`
    /// when it holds none of them.
    pub(crate) fn read_clipboard(
        &self,
        formats: Vec<String>,
        answer: impl FnOnce(Option<ClipItem>) + 'static,
    ) {
        self.clipboard_reads
            .borrow_mut()
            .push(ClipboardRead::new(formats, answer));
    }

    /// Calls `watcher` with each clip the program copies.
    pub(crate) fn watch_copies(&self, watcher: impl Fn(&Clip) + 'static) {
        self.copy_watchers.borrow_mut().push(Rc::new(watcher));
    }

    /// A view asks the platform to pick a file matching `filter`; the answer comes as
    /// `file_picked`.
    pub(crate) fn pick_file(&self, filter: FileFilter) -> FilePickId {
        let id = FilePickId(self.next_file_pick.get() + 1);
        self.next_file_pick.set(id.0);
        self.file_pick_requests
            .borrow_mut()
            .push(FilePickRequest { id, filter });
        id
    }

    /// The platform answers the pick `id` asked for.
    pub(crate) fn file_picked(&self, id: FilePickId, pick: FilePick) {
        self.file_picks.borrow_mut().push((id, pick));
    }

    /// The runner takes the answer to the pick `id`, once it has come.
    pub(crate) fn take_file_pick(&self, id: FilePickId) -> Option<FilePick> {
        let mut picks = self.file_picks.borrow_mut();
        let index = picks.iter().position(|(picked, _)| *picked == id)?;
        Some(picks.remove(index).1)
    }

    /// A view asks the platform to save `file`; the answer comes as `file_saved`.
    pub(crate) fn save_file(&self, file: SavedFile) -> FileSaveId {
        let id = FileSaveId(self.next_file_save.get() + 1);
        self.next_file_save.set(id.0);
        self.file_save_requests
            .borrow_mut()
            .push(FileSaveRequest { id, file });
        id
    }

    /// The platform answers the save `id` asked for.
    pub(crate) fn file_saved(&self, id: FileSaveId, save: FileSave) {
        self.file_saves.borrow_mut().push((id, save));
    }

    /// The runner takes the answer to the save `id`, once it has come.
    pub(crate) fn take_file_save(&self, id: FileSaveId) -> Option<FileSave> {
        let mut saves = self.file_saves.borrow_mut();
        let index = saves.iter().position(|(saved, _)| *saved == id)?;
        Some(saves.remove(index).1)
    }

    pub(crate) fn new() -> Self {
        Self {
            copied: RefCell::new(None),
            shared: RefCell::new(None),
            share_sheet: Cell::new(false),
            paste: Cell::new(None),
            clipboard_reads: RefCell::new(Vec::new()),
            links: RefCell::new(Vec::new()),
            copy_watchers: RefCell::new(Vec::new()),
            file_pick_requests: RefCell::new(Vec::new()),
            file_picks: RefCell::new(Vec::new()),
            next_file_pick: Cell::new(0),
            file_save_requests: RefCell::new(Vec::new()),
            file_saves: RefCell::new(Vec::new()),
            next_file_save: Cell::new(0),
        }
    }
}
