//! What a context does for its documents through the platform: the clipboard, the share
//! sheet, pastes, and file dialogs, queued for the runner each frame and answered later.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use beui_types::{FilePick, FileSave};

use crate::clipboard::{Clip, ClipboardRead, PasteRequest};
use crate::file_picker::{FilePickId, FilePickRequest};
use crate::file_saver::{FileSaveId, FileSaveRequest};

pub(crate) type CopyWatcher = Rc<dyn Fn(&Clip)>;

pub(crate) struct PlatformServices {
    pub(crate) copied: RefCell<Option<Clip>>,
    pub(crate) shared: RefCell<Option<Clip>>,
    pub(crate) share_sheet: Cell<bool>,
    pub(crate) paste: Cell<Option<PasteRequest>>,
    pub(crate) clipboard_reads: RefCell<Vec<ClipboardRead>>,
    pub(crate) copy_watchers: RefCell<Vec<CopyWatcher>>,
    pub(crate) file_pick_requests: RefCell<Vec<FilePickRequest>>,
    pub(crate) file_picks: RefCell<Vec<(FilePickId, FilePick)>>,
    pub(crate) next_file_pick: Cell<u64>,
    pub(crate) file_save_requests: RefCell<Vec<FileSaveRequest>>,
    pub(crate) file_saves: RefCell<Vec<(FileSaveId, FileSave)>>,
    pub(crate) next_file_save: Cell<u64>,
}

impl PlatformServices {
    pub(crate) fn new() -> Self {
        Self {
            copied: RefCell::new(None),
            shared: RefCell::new(None),
            share_sheet: Cell::new(false),
            paste: Cell::new(None),
            clipboard_reads: RefCell::new(Vec::new()),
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
