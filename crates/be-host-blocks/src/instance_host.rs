//! What the block stack's instance reaches of a host for the editors it serves
//! (`InstanceHost`), and how it acts on what they raise (`act`), as be-host acts on what a
//! root's editors raise (plans/host_as_platform_adapter.md, 5g4d).

use std::{cell::RefCell, rc::Rc};

use be_sdk_api::{BlockCommand, EditorInstanceId};
use uuid::Uuid;

use crate::serving::{FileSaver, Focus, ServedEvent, ServingHost};

/// What the editors of a `StackEditors` raised (`ServingHost::emit`), by editor, until its next
/// step acts on it: held by it and the `InstanceHost` of each app it serves.
pub type Raised = Rc<RefCell<Vec<(EditorInstanceId, ServedEvent)>>>;

/// What acting on what an editor raised reaches (`act`): the stack's instance's editors and
/// block stack, or a test's.
pub trait RaisedTargets {
    /// Has the editor that handles show requests from `from` (the root's instance and the
    /// editor) show `request`.
    fn show_block(&mut self, from: Option<(u64, u64)>, request: be_sdk_api::blocks::OpenRequest);
    /// Shows `dialog` for `block` in the session's shell, trying the asker's app `from` (the
    /// root's instance) first. Answers whether a shell showed it.
    fn show_dialog(
        &mut self,
        from: Option<u64>,
        block: Uuid,
        dialog: be_sdk_api::ShellDialog,
    ) -> bool;
    /// Shows `block`'s history at `commit` in the session's shell, as `show_dialog`.
    fn show_history(&mut self, from: Option<u64>, block: Uuid, commit: Option<[u8; 32]>) -> bool;
    /// Whether the account may edit `block`: undo and redo change it.
    fn may_edit(&self, block: Uuid) -> bool;
    fn undo(&mut self, block: Uuid);
    fn redo(&mut self, block: Uuid);
    /// Asks the person whether to leave `block`.
    fn leave(&mut self, block: Uuid);
    /// The block the editor `editor` (the root's instance and the editor) shows.
    fn block_of(&self, editor: (u64, u64)) -> Option<Uuid>;
    /// Has the editor that handles dialogs around `editor`, which asked to close itself and is
    /// not the session's, ask the person whether to close it (`ShellDialog::Close`), as be-host
    /// asks for its own editors. Answers whether one asks.
    fn ask_to_close(&mut self, editor: (u64, u64)) -> bool;
}

/// Acts on `event`, which the editor `from` (the root's instance and the editor) raised: a
/// block it opens goes to the editor that handles show requests; a share, export or history
/// dialog shows in the session's shell; undo and redo go to the stack where the account may
/// edit the block; leaving it is asked of the person, and so is closing an editor that asks
/// to close itself, by what places it. The rest waits for the slices that move
/// it (plans/host_as_platform_adapter.md, 5g4d2, 5g4d3, 5g4e and 5g4g): closing the session
/// or another's editor, artifacts and simulated access, keeping a block hosted, and the transfers of blocks between
/// containers.
pub fn act(from: Option<(u64, u64)>, event: ServedEvent, targets: &mut impl RaisedTargets) {
    let app = from.map(|(instance, _)| instance);
    match event {
        ServedEvent::OpenBlock(request) => targets.show_block(from, request),
        ServedEvent::Command { block, command } => match command {
            BlockCommand::Share => {
                if !targets.show_dialog(app, block, be_sdk_api::ShellDialog::Share) {
                    eprintln!("be-host-stack: no shell is open to share block {block}");
                }
            }
            BlockCommand::Export(request) => {
                if !targets.show_dialog(app, block, be_sdk_api::ShellDialog::Export(request)) {
                    eprintln!("be-host-stack: no shell is open to export block {block}");
                }
            }
            BlockCommand::History(commit) => {
                if !targets.show_history(app, block, commit) {
                    eprintln!("be-host-stack: no shell is open to show {block}'s history");
                }
            }
            BlockCommand::Undo if targets.may_edit(block) => targets.undo(block),
            BlockCommand::Redo if targets.may_edit(block) => targets.redo(block),
            BlockCommand::Leave => targets.leave(block),
            // An editor closing itself is asked about by what places it; closing the session,
            // or another's editor, waits for the root to hear it (plans/host_as_platform_adapter.md,
            // 5g4d2).
            BlockCommand::CloseEditor => {
                if let Some(editor) = from
                    && targets.block_of(editor) == Some(block)
                    && !targets.ask_to_close(editor)
                {
                    eprintln!(
                        "be-host-stack: nothing around block {block}'s editor asks to close it"
                    );
                }
            }
            _ => {}
        },
        _ => {}
    }
}

/// Whether `show` showed something in one of `served` (by the root's instance), trying the
/// instance `first` before the others, in their order.
pub fn first_that<T>(
    served: &mut be_lib_stable_hash::HashMap<u64, T>,
    first: Option<u64>,
    mut show: impl FnMut(&mut T) -> bool,
) -> bool {
    if let Some(first) = first
        && served.get_mut(&first).is_some_and(&mut show)
    {
        return true;
    }
    let mut others: Vec<u64> = served
        .keys()
        .copied()
        .filter(|instance| Some(*instance) != first)
        .collect();
    others.sort_unstable();
    others
        .into_iter()
        .any(|instance| served.get_mut(&instance).is_some_and(&mut show))
}

/// What the stack's instance reaches of a host for the editors it serves: the focus they set;
/// nothing it would show the person (a link, a file picker, the clipboard),
/// which reaches the root only through the root (plans/host_as_platform_adapter.md, 5f).
#[derive(Default)]
pub struct InstanceHost {
    focus: RefCell<Focus>,
    /// Where what its editors raise goes, for the stack to act on (`act`).
    raised: Raised,
}

impl InstanceHost {
    /// A host whose editors' raises go to `raised`, which its `StackEditors` holds.
    pub fn raising_into(raised: Raised) -> Self {
        Self {
            focus: RefCell::default(),
            raised,
        }
    }
}

impl ServingHost for InstanceHost {
    fn emit(&self, _: &str, instance: EditorInstanceId, event: ServedEvent) {
        self.raised.borrow_mut().push((instance, event));
    }

    fn copy(&self, _: &str, _: EditorInstanceId, _: be_sdk_api::shell_types::ClipOffer) {}

    fn paste(&self, _: &str, _: EditorInstanceId) {}

    fn report_failure(&self, message: String) {
        eprintln!("be-host-stack: {message}");
    }

    fn pick_file(&self, _: be_sdk_api::FileFilter, deliver: Box<dyn FnOnce(be_sdk_api::FilePick)>) {
        deliver(Err("the block stack's instance picks no files".to_owned()));
    }

    fn file_saver(&self) -> FileSaver {
        Box::new(|_, deliver| {
            deliver(be_sdk_api::FileSave::Failed(
                "the block stack's instance saves no files".to_owned(),
            ))
        })
    }

    fn open_link(&self, _: &str) -> Result<(), String> {
        Err("the block stack's instance opens no links".to_owned())
    }

    fn picker(&self, _: EditorInstanceId) -> be_sdk_api::OpenPicker {
        // Asked only of a picker, which the stack opens none of.
        be_sdk_api::OpenPicker {
            filter: Default::default(),
            parent: be_sdk_api::BlockLocation::Root,
            sheet: false,
        }
    }

    fn export_request(&self, _: EditorInstanceId) -> Option<be_sdk_api::ExportRequest> {
        None
    }

    fn page_origin(&self) -> String {
        String::new()
    }

    fn host_draws_palette(&self) -> bool {
        false
    }

    fn hosting(&self, _: Uuid) -> be_sdk_api::blocks::HostingHere {
        be_sdk_api::blocks::HostingHere::No
    }

    fn ask_phone_layout(&self, _: &str, _: EditorInstanceId, _: bool) {}

    fn presence_wanted(&self, _: EditorInstanceId) -> bool {
        false
    }

    fn want_presence(&self, _: EditorInstanceId, _: bool) {}

    fn focus(&self) -> Focus {
        self.focus.borrow().clone()
    }

    fn set_focus(&self, focus: Focus) {
        *self.focus.borrow_mut() = focus;
    }
}

#[cfg(test)]
mod tests;
