//! What the editors the block stack's instance serves ask of their host that only the platform
//! does (projects/be3/guides/apps/host_services.md, "Platform services through the root"), directly or behind
//! another call of theirs (an export saved, an import picked): picking and saving a file, opening
//! a link, copying and turning the device's notifications on or off, which the instance asks its root to do with its own host, a call of its
//! own each (`be3:stack`'s `services`, which the root serves the instance), the root's instance
//! the editor runs in naming its app to the host. A pick or save the root answers reaches the
//! editor that asked; at most one of them waits per editor, and another asked meanwhile is
//! refused.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use be_sdk_api::{EditorInstanceId, FileFilter, FileSave, SavedFile, StoredPick};

use be_wasm_stack_api::MAX_SERVICE_REQUESTS;

/// What a pick or save that waits answers.
enum Answering {
    Pick(Box<dyn FnOnce(StoredPick)>),
    Save(Box<dyn FnOnce(FileSave) + Send>),
    /// The device's notifications turned on or off.
    Push(Box<dyn FnOnce(Result<(), String>)>),
}

impl Answering {
    /// Answers that it was refused, for `why`.
    fn refuse(self, why: &str) {
        match self {
            Self::Pick(deliver) => deliver(Err(why.to_owned())),
            Self::Save(deliver) => deliver(FileSave::Failed(why.to_owned())),
            Self::Push(deliver) => deliver(Err(why.to_owned())),
        }
    }

    /// Answers that it was cancelled, as its editor closed.
    fn cancel(self) {
        match self {
            Self::Pick(deliver) => deliver(Ok(None)),
            Self::Save(deliver) => deliver(FileSave::Cancelled),
            Self::Push(deliver) => deliver(Err("its editor closed".to_owned())),
        }
    }

    /// Whether it holds its editor's one dialog (`hold_dialog`).
    fn dialog(&self) -> bool {
        matches!(self, Self::Pick(_) | Self::Save(_))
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
    /// What it copied, every representation rendered.
    Copy(Vec<be_sdk_api::ClipItem>),
    /// The device's notifications turned on or off.
    SetPushDevice(bool),
}

#[derive(Default)]
struct Queue {
    next: u64,
    /// Asked, by its id and the editor, until the root takes it (`take`).
    asked: Vec<(u64, EditorInstanceId, Asked)>,
    /// The picks and saves the root has yet to answer, by id.
    waiting: std::collections::BTreeMap<u64, (EditorInstanceId, Answering)>,
    /// The picks asked since the last step, not yet queued.
    picks: Vec<(EditorInstanceId, FileFilter, Box<dyn FnOnce(StoredPick)>)>,
    /// The editors whose presence is wanted (`ServingHost::want_presence`).
    presence: std::collections::BTreeSet<EditorInstanceId>,
    /// What an editor copied since, not yet rendered: the newest only.
    offered: Option<(EditorInstanceId, be_sdk_api::shell_types::ClipOffer)>,
    /// The copy whose representations its editor renders now, until each is.
    copying: Option<Copying>,
}

/// A copy whose lazy representations its editor is asked to render (`EditorCall::RenderClip`),
/// handed to the root once each answered.
struct Copying {
    editor: EditorInstanceId,
    /// Each representation, by format, with its body once it has one.
    items: Vec<(String, Option<be_sdk_api::clipboard::ClipBody>)>,
    /// The render requests not answered yet, each with its representation's place.
    waiting: std::collections::BTreeMap<u64, usize>,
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
    /// The editor `editor` asks to pick a file: refused at once while it waits on a dialog.
    pub fn pick(
        &self,
        editor: EditorInstanceId,
        filter: FileFilter,
        deliver: Box<dyn FnOnce(StoredPick)>,
    ) {
        if !hold_dialog(&self.dialogs, editor) {
            return deliver(Err(ONE_AT_A_TIME.to_owned()));
        }
        self.queue
            .borrow_mut()
            .picks
            .push((editor, filter, deliver));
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
        let mut queue = self.queue.borrow_mut();
        queue.next += 1;
        let id = queue.next;
        queue.waiting.insert(id, (editor, Answering::Push(deliver)));
        queue.asked.push((id, editor, Asked::SetPushDevice(on)));
        let refused = self.bound(&mut queue);
        drop(queue);
        for answering in refused {
            answering.refuse(TOO_MANY);
        }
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

    /// The editor `editor` copied `offer`, which is rendered (`take_offer`, `copying`) and then
    /// handed to the root, in place of any copy before it not handed on yet.
    pub fn offer(&self, editor: EditorInstanceId, offer: be_sdk_api::shell_types::ClipOffer) {
        let mut queue = self.queue.borrow_mut();
        queue.copying = None;
        queue.offered = Some((editor, offer));
    }

    /// The copy offered since, to render.
    pub fn take_offer(&self) -> Option<(EditorInstanceId, be_sdk_api::shell_types::ClipOffer)> {
        self.queue.borrow_mut().offered.take()
    }

    /// The editor `editor`'s copy of `items` is rendered: each without a body by the render
    /// request `renders` names for its place, asked of the editor. With none to render, it is
    /// handed on at once.
    pub fn copying(
        &self,
        editor: EditorInstanceId,
        items: Vec<be_sdk_api::OfferedClipItem>,
        renders: impl IntoIterator<Item = (u64, usize)>,
    ) {
        let copying = Copying {
            editor,
            items: items
                .into_iter()
                .map(|item| (item.format, item.body))
                .collect(),
            waiting: renders.into_iter().collect(),
        };
        self.queue.borrow_mut().copying = Some(copying);
        self.copied();
    }

    /// The editor `editor` answered the render `request` with `body` (none where it has no
    /// such representation any more), which the copy that waits on it takes.
    pub fn rendered(
        &self,
        editor: EditorInstanceId,
        request: u64,
        body: Option<be_sdk_api::clipboard::ClipBody>,
    ) {
        {
            let mut queue = self.queue.borrow_mut();
            let Some(copying) = queue
                .copying
                .as_mut()
                .filter(|copying| copying.editor == editor)
            else {
                return;
            };
            let Some(place) = copying.waiting.remove(&request) else {
                return;
            };
            copying.items[place].1 = body;
        }
        self.copied();
    }

    /// Hands the copy on once nothing of it waits: each representation rendered, those its
    /// editor had none of left out.
    fn copied(&self) {
        let mut queue = self.queue.borrow_mut();
        if !queue
            .copying
            .as_ref()
            .is_some_and(|copying| copying.waiting.is_empty())
        {
            return;
        }
        let Some(copying) = queue.copying.take() else {
            return;
        };
        let items = copying
            .items
            .into_iter()
            .filter_map(|(format, body)| Some(be_sdk_api::ClipItem::of_body(format, body?)))
            .collect();
        let editor = copying.editor;
        drop(queue);
        self.push(editor, Asked::Copy(items));
    }

    /// Asks the root `asked` for the editor `editor`: a link or a copy in place of one of the
    /// same editor's the root has not taken yet, and at most `MAX_SERVICE_REQUESTS` waiting.
    fn push(&self, editor: EditorInstanceId, asked: Asked) {
        let mut queue = self.queue.borrow_mut();
        let replaces = |waiting: &Asked| {
            matches!(
                (waiting, &asked),
                (Asked::OpenLink(_), Asked::OpenLink(_)) | (Asked::Copy(_), Asked::Copy(_))
            )
        };
        queue
            .asked
            .retain(|(_, by, waiting)| !(*by == editor && replaces(waiting)));
        queue.next += 1;
        let id = queue.next;
        queue.asked.push((id, editor, asked));
        let refused = self.bound(&mut queue);
        drop(queue);
        for answering in refused {
            answering.refuse(TOO_MANY);
        }
    }

    /// Drops the oldest asks past `MAX_SERVICE_REQUESTS`, answering the picks and saves among
    /// them (`TOO_MANY`), which it hands back to answer once the queue is let go of.
    fn bound(&self, queue: &mut Queue) -> Vec<Answering> {
        let excess = queue.asked.len().saturating_sub(MAX_SERVICE_REQUESTS);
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

    /// Whether the editor `editor` wants its presence shown to others.
    pub fn presence_wanted(&self, editor: EditorInstanceId) -> bool {
        self.queue.borrow().presence.contains(&editor)
    }

    pub fn want_presence(&self, editor: EditorInstanceId, visible: bool) {
        let mut queue = self.queue.borrow_mut();
        match visible {
            true => queue.presence.insert(editor),
            false => queue.presence.remove(&editor),
        };
    }

    /// Queues the picks and saves asked since (one of each editor at most, `pick`, `saver`),
    /// and answers at most `limit` of what was asked, by id and editor, oldest first: the rest
    /// waits for a later call (the calls of the root waiting, `MAX_SERVICE_REQUESTS`).
    pub fn take(&self, limit: usize) -> Vec<(u64, EditorInstanceId, Asked)> {
        let saves = std::mem::take(&mut *self.saves.lock().unwrap_or_else(PoisonError::into_inner));
        let (asked, refused) = {
            let mut queue = self.queue.borrow_mut();
            let picks = std::mem::take(&mut queue.picks);
            let asks = picks
                .into_iter()
                .map(|(editor, filter, deliver)| {
                    (editor, Asked::PickFile(filter), Answering::Pick(deliver))
                })
                .chain(saves.into_iter().map(|(editor, file, deliver)| {
                    (editor, Asked::SaveFile(file), Answering::Save(deliver))
                }));
            for (editor, asked, answering) in asks {
                queue.next += 1;
                let id = queue.next;
                queue.waiting.insert(id, (editor, answering));
                queue.asked.push((id, editor, asked));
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
            Answering::Pick(deliver) => deliver(
                be_sdk_api::ops::decode::<StoredPick>(answer)
                    .unwrap_or_else(|| Err("the host's answer did not decode".to_owned())),
            ),
            Answering::Save(deliver) => deliver(
                be_sdk_api::ops::decode::<FileSave>(answer).unwrap_or_else(|| {
                    FileSave::Failed("the host's answer did not decode".to_owned())
                }),
            ),
            push @ Answering::Push(_) => push.refuse("the host answered another call"),
        }
        true
    }

    /// Lets go of what the editor `editor`, which closed, asked: what waits is answered that it
    /// was cancelled, as an app's own editor's are when it closes.
    pub fn closed(&self, editor: EditorInstanceId) {
        let gone = {
            let mut queue = self.queue.borrow_mut();
            queue.presence.remove(&editor);
            if queue
                .copying
                .as_ref()
                .is_some_and(|copying| copying.editor == editor)
            {
                queue.copying = None;
            }
            if queue
                .offered
                .as_ref()
                .is_some_and(|(offered, _)| *offered == editor)
            {
                queue.offered = None;
            }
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
            // Asked and not yet queued: a pick, or a save from whichever thread.
            let (picks, others): (Vec<_>, Vec<_>) = std::mem::take(&mut queue.picks)
                .into_iter()
                .partition(|(by, _, _)| *by == editor);
            queue.picks = others;
            gone.extend(
                picks
                    .into_iter()
                    .map(|(_, _, deliver)| Answering::Pick(deliver)),
            );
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
