//! The file dialogs a root asks of its host for an editor of its stack's instance
//! (`host.pick-file`, `host.save-file`, projects/be3/guides/apps/host_services.md, "Platform services through
//! the root"): each for the app the host runs in the root's instance it names, refused for one
//! it runs none in, opened as be-host's own editors' are, and answered to the root it was asked
//! for alone, since another root counts its asks anew.
//!
//! TODO: the instance a dialog is for is the stack's instance's word, which the root passes on
//! unchecked. Once a dialog names the app it is for, the root must check that `instance` is one
//! its stack's instance opened an editor in before it asks.

use std::sync::{Arc, Mutex, PoisonError};

use be_lib_ui_types::FilePick;
use be_sdk_api::{FileFilter, FileSave, SavedFile};
use be_wasm_root_host::{FileAsk, FileAskKind};

/// Why a dialog for no app the host runs is refused.
const NO_APP: &str = "no app the host runs asked for it";

/// How a dialog the person closed was answered: a pick with the file picked, which the host
/// keeps for the root to read (`keep_file` in be-host's `root.rs`); a save with its `FileSave` as the app
/// protocol encodes it.
#[derive(Debug, PartialEq)]
pub(super) enum Answered {
    Pick(FilePick),
    Save(Vec<u8>),
}

/// The dialogs the person closed, each with the root it was asked for (the host's count of the
/// roots it started) and the id that root waits on it by, with its answer.
#[derive(Clone, Default)]
pub(super) struct FileDialogs(Arc<Mutex<Vec<(u64, u64, Answered)>>>);

impl FileDialogs {
    /// The answers for the root `root` since the last call, by the id it waits on each by: those
    /// for a root that stopped since go.
    pub(super) fn answered(&self, root: u64) -> Vec<(u64, Answered)> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
            .into_iter()
            .filter(|(asked_for, _, _)| *asked_for == root)
            .map(|(_, id, answer)| (id, answer))
            .collect()
    }

    /// Opens a dialog for each of `asks`, which the root `root` asked, with `pick` and `save`
    /// (`be_host_base::host::pick_file`, `save_file`); one for no app the host runs, or whose
    /// request does not decode, is answered refused at once.
    pub(super) fn ask(
        &self,
        root: u64,
        asks: Vec<FileAsk>,
        pick: impl Fn(FileFilter, Box<dyn FnOnce(FilePick)>),
        save: impl Fn(SavedFile, Box<dyn FnOnce(FileSave) + Send>),
    ) {
        for ask in asks {
            let answers = Arc::clone(&self.0);
            let id = ask.id;
            let answer = move |answer: Answered| {
                answers
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push((root, id, answer));
                be_host_base::host::wake();
            };
            // TODO: name `ask.app` in the dialog once the platforms' dialogs take a title.
            match ask.kind {
                FileAskKind::Pick(filter) => {
                    match ask.app.and(be_sdk_api::ops::decode::<FileFilter>(&filter)) {
                        Some(filter) => pick(
                            filter,
                            Box::new(move |picked| answer(Answered::Pick(picked))),
                        ),
                        None => answer(Answered::Pick(Err(NO_APP.to_owned()))),
                    }
                }
                FileAskKind::Save(file) => {
                    match ask.app.and(be_sdk_api::ops::decode::<SavedFile>(&file)) {
                        Some(file) => save(
                            file,
                            Box::new(move |saved| {
                                answer(Answered::Save(be_sdk_api::ops::encode(&saved)))
                            }),
                        ),
                        None => answer(Answered::Save(be_sdk_api::ops::encode(&FileSave::Failed(
                            NO_APP.to_owned(),
                        )))),
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
