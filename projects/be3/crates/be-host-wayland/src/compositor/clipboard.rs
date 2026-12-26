use std::cell::RefCell;
use std::collections::BTreeMap;
use std::os::fd::OwnedFd;
use std::rc::Rc;
use std::sync::Arc;

use be_lib_window_system::clip::Clip;
use be_lib_window_system::event::FileDrag;
use beui::ClipItem;
use beui::FileSource;
use beui::native::Context;

use super::Compositor;
use crate::state::WindowId;

/// Bridges the host's clipboard and the programs'. A program's copy is read at
/// once, its text and image, and copied in the host, so it outlives the
/// program. A host copy is offered to programs under the MIME types of every
/// format it holds; a program asking for one reads it from the host's clip, a
/// be3 format as `ClipItem::stored`, its refs with its bytes.
#[derive(Default)]
pub(super) struct Clipboard {
    watching: bool,
    copied: Rc<RefCell<Option<Vec<String>>>>,
    program: Option<Vec<ClipItem>>,
    host_offered: bool,
    asked: Vec<(String, OwnedFd)>,
    reading: BTreeMap<String, Rc<RefCell<Option<Option<ClipItem>>>>>,
    checking: Option<Rc<RefCell<Option<Option<ClipItem>>>>>,
}

impl Compositor {
    pub fn set_primary_selection(&mut self, on: bool) {
        self.server.state.set_primary_selection(on);
    }

    pub(super) fn sync_clipboard(&mut self, context: &Context) {
        let started = self.watch_copies(context);
        let state = &mut self.server.state;
        let clipboard = &mut self.clipboard;
        if started {
            clipboard.host_offered = true;
            state.offer_host_clipboard(&[beui::clipboard::formats::TEXT.to_owned()]);
        }
        if state.take_program_copied() {
            clipboard.host_offered = false;
            clipboard.program = None;
            // What the host is asked for now is older than the program's copy.
            clipboard.checking = None;
        }
        if let Some(items) = state.take_selection_items() {
            clipboard.program = Some(items.clone());
            context.requests().copy(Clip::items(items));
        }
        let copied = clipboard.copied.borrow_mut().take();
        if let Some(formats) = copied {
            let echoed = clipboard
                .program
                .as_ref()
                .is_some_and(|items| items.iter().map(|item| &item.format).eq(formats.iter()));
            if !echoed {
                clipboard.program = None;
                clipboard.host_offered = true;
                state.offer_host_clipboard(&formats);
            }
        }
        clipboard
            .asked
            .extend(state.take_asked_for_host_clipboard());
        let refocused = self.windows.take_refocused();
        clipboard.answer_asked();
        clipboard.check_host(context, refocused, state);
        for format in clipboard
            .asked
            .iter()
            .map(|(format, _)| format.clone())
            .collect::<Vec<_>>()
        {
            if clipboard.reading.contains_key(&format) {
                continue;
            }
            let read = Rc::new(RefCell::new(None));
            clipboard.reading.insert(format.clone(), read.clone());
            context
                .requests()
                .read_clipboard(vec![format], move |item| *read.borrow_mut() = Some(item));
        }
    }

    fn watch_copies(&mut self, context: &Context) -> bool {
        let clipboard = &mut self.clipboard;
        if clipboard.watching {
            return false;
        }
        clipboard.watching = true;
        let copied = clipboard.copied.clone();
        let waker = self.waker.clone();
        context.requests().watch_copies(move |clip| {
            *copied.borrow_mut() = Some(clip.formats().map(str::to_owned).collect());
            if let Some(waker) = &waker {
                waker.wake();
            }
        });
        true
    }

    /// What files dragged from outside the host do over `id`, which takes none while a dialog of
    /// its blocks it.
    pub(super) fn drag_files(&mut self, id: WindowId, drags: &[FileDrag]) {
        let state = &mut self.server.state;
        if !state.windows().contains(&id) || self.windows.blocked_by(id).is_some() {
            state.file_drag_cancelled();
            return;
        }
        let mut dropped = Vec::new();
        for drag in drags {
            match drag {
                FileDrag::Hovered => state.file_hovered(),
                FileDrag::Cancelled => state.file_drag_cancelled(),
                FileDrag::Dropped(file) => {
                    if let FileSource::Path(path) = &file.source {
                        dropped.push(path.clone());
                    }
                }
            }
        }
        state.files_dropped(dropped);
    }
}

impl Clipboard {
    /// Writes each format the host's clip answered to the pipes that asked
    /// for it; nothing when the clip does not hold it.
    fn answer_asked(&mut self) {
        let answered = self
            .reading
            .iter()
            .filter_map(|(format, read)| Some((format.clone(), read.borrow_mut().take()?)))
            .collect::<Vec<_>>();
        for (format, item) in answered {
            self.reading.remove(&format);
            // A be3 format goes with the blocks it names, as other system
            // clipboards carry it (`ClipItem::stored`).
            let data: Arc<[u8]> = item
                .map(
                    |item| match beui::clipboard::formats::is_be3(&item.format) {
                        true => item.stored(),
                        false => item.data,
                    },
                )
                .unwrap_or_default()
                .into();
            for (_, fd) in self.asked.extract_if(.., |(asked, _)| *asked == format) {
                crate::selection::send_data(fd, data.clone());
            }
        }
    }

    /// When the window is focused again and a program owns the selection, the
    /// host's own clipboard may have changed meanwhile (a program outside the
    /// compositor copied): its text, when it differs from the program's, is
    /// offered instead.
    fn check_host(&mut self, context: &Context, refocused: bool, state: &mut crate::state::State) {
        let answered = self
            .checking
            .as_ref()
            .and_then(|read| read.borrow_mut().take());
        if let Some(answer) = answered {
            self.checking = None;
            let program_text = self
                .program
                .as_ref()
                .and_then(|items| items.iter().find_map(ClipItem::as_text));
            if let Some(text) = answer.and_then(|item| item.as_text())
                && !self.host_offered
                && program_text.as_ref() != Some(&text)
            {
                self.program = None;
                self.host_offered = true;
                state.offer_host_clipboard(&[beui::clipboard::formats::TEXT.to_owned()]);
            }
        }
        if refocused && !self.host_offered && self.checking.is_none() {
            let read = Rc::new(RefCell::new(None));
            self.checking = Some(read.clone());
            context.requests().read_clipboard(
                vec![beui::clipboard::formats::TEXT.to_owned()],
                move |item| *read.borrow_mut() = Some(item),
            );
        }
    }
}
