//! What the editors the block stack's instance serves ask of their host that only the platform
//! does (projects/be3/guides/apps/host_services.md, "Platform services through the root"), directly or behind
//! another call of theirs (an export saved, an import picked): picking and saving a file, opening
//! a link, copying and turning the device's notifications on or off, which the instance asks its
//! root to do with its own host, a call of its own each (`be3:stack`'s `services`, which the root serves the instance), the root's instance
//! the editor runs in naming its app to the host. A pick or save the root answers reaches the
//! editor that asked; at most one of them waits per editor, and another asked meanwhile is
//! refused.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use be_sdk_api::shell_types::CopiedItems;
use be_sdk_api::{EditorInstanceId, FileFilter, FileSave, KeptStorage, SavedFile, StoredPick};

use be_wasm_stack_api::MAX_SERVICE_REQUESTS;

/// What is done with the file a pick stored.
type DeliverPick = Box<dyn FnOnce(StoredPick)>;

/// Whether what asked for a pick withdrew it since.
type Withdrawn = Box<dyn Fn() -> bool>;

/// What a pick or save that waits answers.
enum Answering {
    /// Where the file goes, and whether what asked for it no longer waits.
    Pick(DeliverPick, Withdrawn),
    Save(Box<dyn FnOnce(FileSave) + Send>),
    /// The device's notifications turned on or off.
    Push(Box<dyn FnOnce(Result<(), String>)>),
    /// Whether what the device holds stays kept.
    Storage(Box<dyn FnOnce(Result<KeptStorage, String>)>),
}

impl Answering {
    /// Answers that it was refused, for `why`.
    fn refuse(self, why: &str) {
        match self {
            Self::Pick(deliver, _) => deliver(Err(why.to_owned())),
            Self::Save(deliver) => deliver(FileSave::Failed(why.to_owned())),
            Self::Push(deliver) => deliver(Err(why.to_owned())),
            Self::Storage(deliver) => deliver(Err(why.to_owned())),
        }
    }

    /// Answers that it was cancelled, as its editor closed.
    fn cancel(self) {
        match self {
            Self::Pick(deliver, _) => deliver(Ok(None)),
            Self::Save(deliver) => deliver(FileSave::Cancelled),
            Self::Push(deliver) => deliver(Err("its editor closed".to_owned())),
            Self::Storage(deliver) => deliver(Err("its editor closed".to_owned())),
        }
    }

    /// Whether it holds its editor's one dialog (`hold_dialog`).
    fn dialog(&self) -> bool {
        matches!(self, Self::Pick(..) | Self::Save(_))
    }
}

/// Why a pick or save is refused that waited past `MAX_SERVICE_REQUESTS`.
pub const TOO_MANY: &str = "too many requests of the platform wait";

/// A save an editor asked for, from whichever thread (`ServingHost::file_saver`), not yet
/// queued.
type UnsentSave = (
    EditorInstanceId,
    SavedFile,
    Box<dyn FnOnce(FileSave) + Send>,
);

/// Why a second pick or save of an editor's is refused.
pub const ONE_AT_A_TIME: &str = "another file dialog of this editor is still open";

/// What an editor asked of the platform that its root has not taken yet.
#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    PickFile(FileFilter),
    SaveFile(SavedFile),
    OpenLink(String),
    /// What the copy started last holds.
    Copy(Vec<be_sdk_api::ClipItem>),
    /// The device's notifications turned on or off.
    SetPushDevice(bool),
    /// Whether what the device holds stays kept, asking for that first if set.
    KeepStorage(bool),
}

#[derive(Default)]
struct Queue {
    next: u64,
    /// The copy started last, by who started it and its number there, until it is rendered
    /// (`Services::copying`).
    copying: Option<(EditorInstanceId, u64)>,
    /// Asked, by its id and the editor, until the root takes it (`take`).
    asked: Vec<(u64, EditorInstanceId, Asked)>,
    /// The picks and saves the root has yet to answer, by id.
    waiting: std::collections::BTreeMap<u64, (EditorInstanceId, Answering)>,
}

/// The services its editors asked of the platform, which every `InstanceHost` of the instance
/// shares with its `StackEditors`.
#[derive(Clone, Default)]
pub struct Services {
    queue: Rc<RefCell<Queue>>,
    /// Saves, which a saver may be called with from another thread.
    saves: Arc<Mutex<Vec<UnsentSave>>>,
    /// The editors with a pick or save asked and not yet answered, whose next one is refused as
    /// it is asked (`ONE_AT_A_TIME`): shared with the savers, which any thread calls.
    dialogs: Arc<Mutex<std::collections::BTreeSet<EditorInstanceId>>>,
}

/// Holds `editor`'s one dialog in `dialogs`: false when it holds one already.
fn hold_dialog(
    dialogs: &Mutex<std::collections::BTreeSet<EditorInstanceId>>,
    editor: EditorInstanceId,
) -> bool {
    dialogs
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(editor)
}

impl Services {
    /// The editor `editor` asks to pick a file: refused at once while it waits on a dialog, though
    /// not on one it withdrew.
    pub fn pick(
        &self,
        editor: EditorInstanceId,
        filter: FileFilter,
        withdrawn: Withdrawn,
        deliver: DeliverPick,
    ) {
        self.let_go_withdrawn();
        if !hold_dialog(&self.dialogs, editor) {
            return deliver(Err(ONE_AT_A_TIME.to_owned()));
        }
        self.wait(
            editor,
            Asked::PickFile(filter),
            Answering::Pick(deliver, withdrawn),
        );
    }

    /// Lets go of the picks that were withdrawn: none the root has not taken yet reaches it, and
    /// what it answers to the others goes nowhere.
    fn let_go_withdrawn(&self) {
        let mut queue = self.queue.borrow_mut();
        let withdrawn: Vec<u64> = queue
            .waiting
            .iter()
            .filter(|(_, (_, answering))| {
                matches!(answering, Answering::Pick(_, withdrawn) if withdrawn())
            })
            .map(|(id, _)| *id)
            .collect();
        queue.asked.retain(|(id, _, _)| !withdrawn.contains(id));
        for id in withdrawn {
            self.let_go(&mut queue, id);
        }
    }

    /// Asks the root `asked` for the editor `editor`, which `answering` answers.
    fn wait(&self, editor: EditorInstanceId, asked: Asked, answering: Answering) {
        let mut queue = self.queue.borrow_mut();
        queue.next += 1;
        let id = queue.next;
        queue.waiting.insert(id, (editor, answering));
        queue.asked.push((id, editor, asked));
        let refused = self.bound(&mut queue);
        drop(queue);
        for answering in refused {
            answering.refuse(TOO_MANY);
        }
    }

    /// A saver for the editor `editor`, which may be called from any thread: refused at once
    /// while it waits on a dialog.
    pub fn saver(&self, editor: EditorInstanceId) -> crate::serving::FileSaver {
        let (saves, dialogs) = (Arc::clone(&self.saves), Arc::clone(&self.dialogs));
        Box::new(move |file, deliver| {
            if !hold_dialog(&dialogs, editor) {
                return deliver(FileSave::Failed(ONE_AT_A_TIME.to_owned()));
            }
            saves
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((editor, file, deliver));
        })
    }

    /// The editor `editor` asks to open `url`, which the root opens as an app's link: in place of
    /// one it asked before that the root has not taken yet.
    pub fn open_link(&self, editor: EditorInstanceId, url: &str) {
        self.queue
            .borrow_mut()
            .asked
            .retain(|(_, by, waiting)| *by != editor || !matches!(waiting, Asked::OpenLink(_)));
        self.push(editor, Asked::OpenLink(url.to_owned()));
    }

    /// The editor `editor` asks to turn this device's notifications on or off, answered once the
    /// root's host did, or why not.
    pub fn set_push_device(
        &self,
        editor: EditorInstanceId,
        on: bool,
        deliver: Box<dyn FnOnce(Result<(), String>)>,
    ) {
        self.wait(editor, Asked::SetPushDevice(on), Answering::Push(deliver));
    }

    /// Answers the switch of notifications `id` with how the root's host did it.
    pub fn answer_push(&self, id: u64, set: Result<(), String>) {
        let answering = self.let_go(&mut self.queue.borrow_mut(), id);
        match answering {
            Some(Answering::Push(deliver)) => deliver(set),
            Some(other) => other.refuse("the host answered another call"),
            None => {}
        }
    }

    /// The editor `editor` asks whether what this device holds stays kept, and a browser to keep it
    /// first if `ask`.
    pub fn keep_storage(
        &self,
        editor: EditorInstanceId,
        ask: bool,
        deliver: Box<dyn FnOnce(Result<KeptStorage, String>)>,
    ) {
        self.wait(editor, Asked::KeepStorage(ask), Answering::Storage(deliver));
    }

    /// Answers `id`, which asked that, with what the root's host said.
    pub fn answer_storage(&self, id: u64, kept: Result<KeptStorage, String>) {
        let answering = self.let_go(&mut self.queue.borrow_mut(), id);
        match answering {
            Some(Answering::Storage(deliver)) => deliver(kept),
            Some(other) => other.refuse("the host answered another call"),
            None => {}
        }
    }

    /// The editor `editor` started its copy `copy`, which takes the place of any editor's before it that
    /// is still rendered or that the root has not taken yet.
    pub fn copying(&self, editor: EditorInstanceId, copy: u64) {
        let mut queue = self.queue.borrow_mut();
        queue.copying = Some((editor, copy));
        queue
            .asked
            .retain(|(_, _, waiting)| !matches!(waiting, Asked::Copy(_)));
    }

    /// A copy of the editor `editor` holds `copied`, which the root hands the platform's
    /// clipboard: nothing where a copy was started since.
    pub fn copy(&self, editor: EditorInstanceId, copied: CopiedItems) {
        let latest = self
            .queue
            .borrow_mut()
            .copying
            .take_if(|copying| *copying == (editor, copied.copy));
        if latest.is_some() {
            self.push(editor, Asked::Copy(copied.items));
        }
    }

    /// Asks the root `asked` for the editor `editor`, with at most `MAX_SERVICE_REQUESTS`
    /// waiting.
    fn push(&self, editor: EditorInstanceId, asked: Asked) {
        let mut queue = self.queue.borrow_mut();
        queue.next += 1;
        let id = queue.next;
        queue.asked.push((id, editor, asked));
        let refused = self.bound(&mut queue);
        drop(queue);
        for answering in refused {
            answering.refuse(TOO_MANY);
        }
    }

    /// Drops the oldest asks past `MAX_SERVICE_REQUESTS`, those that wait for an answer last, which
    /// it hands back to answer (`TOO_MANY`) once the queue is let go of.
    fn bound(&self, queue: &mut Queue) -> Vec<Answering> {
        let excess = queue.asked.len().saturating_sub(MAX_SERVICE_REQUESTS);
        if excess == 0 {
            return Vec::new();
        }
        let waiting = &queue.waiting;
        let kept_last = |(id, _, _): &(u64, _, _)| (waiting.contains_key(id), *id);
        queue.asked.sort_by_key(kept_last);
        let dropped: Vec<_> = queue.asked.drain(..excess).collect();
        dropped
            .into_iter()
            .filter_map(|(id, _, _)| self.let_go(queue, id))
            .collect()
    }

    /// Lets go of the ask `id` that waits, if one does, freeing its editor's dialog if it held it.
    fn let_go(&self, queue: &mut Queue, id: u64) -> Option<Answering> {
        let (editor, answering) = queue.waiting.remove(&id)?;
        if answering.dialog() {
            self.dialogs
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&editor);
        }
        Some(answering)
    }

    /// Answers the pick or save `id` that it failed, for `why` (its call of the root did).
    pub fn fail(&self, id: u64, why: &str) {
        let answering = self.let_go(&mut self.queue.borrow_mut(), id);
        if let Some(answering) = answering {
            answering.refuse(why);
        }
    }

    /// Queues the saves asked since (one of each editor at most, `saver`), and answers at most
    /// `limit` of what was asked, by id and editor, oldest first: the rest waits for a later call
    /// (the calls of the root waiting, `MAX_SERVICE_REQUESTS`).
    pub fn take(&self, limit: usize) -> Vec<(u64, EditorInstanceId, Asked)> {
        self.let_go_withdrawn();
        let saves = std::mem::take(&mut *self.saves.lock().unwrap_or_else(PoisonError::into_inner));
        let (asked, refused) = {
            let mut queue = self.queue.borrow_mut();
            for (editor, file, deliver) in saves {
                queue.next += 1;
                let id = queue.next;
                queue.waiting.insert(id, (editor, Answering::Save(deliver)));
                queue.asked.push((id, editor, Asked::SaveFile(file)));
            }
            let refused = self.bound(&mut queue);
            queue.asked.sort_by_key(|(id, _, _)| *id);
            let taken = limit.min(queue.asked.len());
            let asked: Vec<_> = queue.asked.drain(..taken).collect();
            (asked, refused)
        };
        for answering in refused {
            answering.refuse(TOO_MANY);
        }
        asked
    }

    /// Answers the pick or save `id` with `answer`, its `StoredPick` or `FileSave` as the app
    /// protocol encodes it: one that does not decode answers that it failed. Whether one waited.
    pub fn answer(&self, id: u64, answer: &[u8]) -> bool {
        let answering = self.let_go(&mut self.queue.borrow_mut(), id);
        let Some(answering) = answering else {
            return false;
        };
        match answering {
            Answering::Pick(deliver, _) => deliver(
                be_sdk_api::ops::decode::<StoredPick>(answer)
                    .unwrap_or_else(|| Err("the host's answer did not decode".to_owned())),
            ),
            Answering::Save(deliver) => deliver(
                be_sdk_api::ops::decode::<FileSave>(answer).unwrap_or_else(|| {
                    FileSave::Failed("the host's answer did not decode".to_owned())
                }),
            ),
            other @ (Answering::Push(_) | Answering::Storage(_)) => {
                other.refuse("the host answered another call")
            }
        }
        true
    }

    /// Lets go of what the editor `editor`, which closed, asked: what waits is answered that it
    /// was cancelled, as an app's own editor's are when it closes.
    pub fn closed(&self, editor: EditorInstanceId) {
        let gone = {
            let mut queue = self.queue.borrow_mut();
            queue.asked.retain(|(_, asked, _)| *asked != editor);
            let ids: Vec<u64> = queue
                .waiting
                .iter()
                .filter(|(_, (waiting, _))| *waiting == editor)
                .map(|(id, _)| *id)
                .collect();
            let mut gone: Vec<Answering> = ids
                .into_iter()
                .filter_map(|id| queue.waiting.remove(&id))
                .map(|(_, answering)| answering)
                .collect();
            // Asked and not yet queued: a save from whichever thread.
            let mut saves = self.saves.lock().unwrap_or_else(PoisonError::into_inner);
            let (unsent, others): (Vec<_>, Vec<_>) = std::mem::take(&mut *saves)
                .into_iter()
                .partition(|(by, _, _)| *by == editor);
            *saves = others;
            gone.extend(
                unsent
                    .into_iter()
                    .map(|(_, _, deliver)| Answering::Save(deliver)),
            );
            gone
        };
        self.dialogs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&editor);
        for answering in gone {
            answering.cancel();
        }
    }
}

#[cfg(test)]
mod tests;
