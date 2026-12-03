//! What the editors the block stack's instance serves ask of their host that only the platform
//! does (guides/apps/host_services.md, "Platform services through the root"): picking and saving
//! a file, opening a link and copying, which the instance hands its root
//! (`be3:stack`'s `service-requests`) to do with its own host, the root's instance the editor
//! runs in naming its app to the host. A pick or save the root answers (`answer-service`)
//! reaches the editor that asked; at most one of them waits per editor, and another asked
//! meanwhile is refused.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use be_sdk_api::{EditorInstanceId, FileFilter, FilePick, FileSave, SavedFile};

/// What a pick or save that waits answers.
enum Answering {
    Pick(Box<dyn FnOnce(FilePick)>),
    Save(Box<dyn FnOnce(FileSave) + Send>),
}

impl Answering {
    /// Answers that it was refused, for `why`.
    fn refuse(self, why: &str) {
        match self {
            Self::Pick(deliver) => deliver(Err(why.to_owned())),
            Self::Save(deliver) => deliver(FileSave::Failed(why.to_owned())),
        }
    }
}

/// A save an editor asked for, from whichever thread (`ServingHost::file_saver`), not yet
/// queued.
type UnsentSave = (EditorInstanceId, SavedFile, Box<dyn FnOnce(FileSave) + Send>);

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
}

#[derive(Default)]
struct Queue {
    next: u64,
    /// Asked, by its id and the editor, until the root takes it (`take`).
    asked: Vec<(u64, EditorInstanceId, Asked)>,
    /// The picks and saves the root has yet to answer, by id.
    waiting: std::collections::BTreeMap<u64, (EditorInstanceId, Answering)>,
    /// The picks asked since the last step, not yet queued.
    picks: Vec<(EditorInstanceId, FileFilter, Box<dyn FnOnce(FilePick)>)>,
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
}

impl Services {
    /// The editor `editor` asks to pick a file.
    pub fn pick(
        &self,
        editor: EditorInstanceId,
        filter: FileFilter,
        deliver: Box<dyn FnOnce(FilePick)>,
    ) {
        self.queue.borrow_mut().picks.push((editor, filter, deliver));
    }

    /// A saver for the editor `editor`, which may be called from any thread.
    pub fn saver(&self, editor: EditorInstanceId) -> crate::serving::FileSaver {
        let saves = Arc::clone(&self.saves);
        Box::new(move |file, deliver| {
            saves
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((editor, file, deliver));
        })
    }

    /// The editor `editor` asks to open `url`, which the root opens as an app's link.
    pub fn open_link(&self, editor: EditorInstanceId, url: &str) {
        self.push(editor, Asked::OpenLink(url.to_owned()));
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
        queue.next += 1;
        let id = queue.next;
        queue.asked.push((id, copying.editor, Asked::Copy(items)));
    }

    fn push(&self, editor: EditorInstanceId, asked: Asked) {
        let mut queue = self.queue.borrow_mut();
        queue.next += 1;
        let id = queue.next;
        queue.asked.push((id, editor, asked));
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

    /// Queues the picks and saves asked since, refusing one of an editor that already waits on
    /// one (`ONE_AT_A_TIME`), and answers what was asked since, by id and editor, oldest first.
    pub fn take(&self) -> Vec<(u64, EditorInstanceId, Asked)> {
        let saves = std::mem::take(&mut *self.saves.lock().unwrap_or_else(PoisonError::into_inner));
        let mut refused = Vec::new();
        let asked = {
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
                if queue.waiting.values().any(|(waiting, _)| *waiting == editor) {
                    refused.push(answering);
                    continue;
                }
                queue.next += 1;
                let id = queue.next;
                queue.waiting.insert(id, (editor, answering));
                queue.asked.push((id, editor, asked));
            }
            let mut asked = std::mem::take(&mut queue.asked);
            asked.sort_by_key(|(id, _, _)| *id);
            asked
        };
        for answering in refused {
            answering.refuse(ONE_AT_A_TIME);
        }
        asked
    }

    /// Answers the pick or save `id` with `answer`, its `FilePick` or `FileSave` as the app
    /// protocol encodes it: one that does not decode answers that it failed. Whether one waited.
    pub fn answer(&self, id: u64, answer: &[u8]) -> bool {
        let Some((_, answering)) = self.queue.borrow_mut().waiting.remove(&id) else {
            return false;
        };
        match answering {
            Answering::Pick(deliver) => deliver(
                be_sdk_api::ops::decode::<FilePick>(answer)
                    .unwrap_or_else(|| Err("the host's answer did not decode".to_owned())),
            ),
            Answering::Save(deliver) => deliver(
                be_sdk_api::ops::decode::<FileSave>(answer)
                    .unwrap_or_else(|| FileSave::Failed("the host's answer did not decode".to_owned())),
            ),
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
            ids.into_iter()
                .filter_map(|id| queue.waiting.remove(&id))
                .map(|(_, answering)| answering)
                .collect::<Vec<_>>()
        };
        for answering in gone {
            match answering {
                Answering::Pick(deliver) => deliver(Ok(None)),
                Answering::Save(deliver) => deliver(FileSave::Cancelled),
            }
        }
    }
}

#[cfg(test)]
mod tests;
