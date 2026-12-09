//! be-host's own block stack serving the root on the page (`?root=`), where the root reaches
//! no stack's instance yet (plans/host_as_platform_adapter.md, steps 5 and 6): the registry's
//! catalog, the editors the root's apps open (`serving`), the stack's state, commands and secrets
//! (`block_stack`), and what drive reads of the stack the root reaches. Natively the root reaches
//! the stack's instance, which serves all of this itself, and the host reads only what the root
//! says of it (`RootShell::in_step`). Step 6 deletes this module whole.

mod block_stack;
mod serving;

use std::collections::HashMap;

use be_host_blocks::serving::HostChildStatus;
use be_host_blocks::serving::{EditorBlock, InstanceRole};
use be_host_runtime::Forwarded;
use be_sdk_api::{EditorInstanceId, ViewId, app::EditorEvent, shell_types::ShellMessage};
use be_wasm_root_api::OpenedEditor;
use be_wasm_root_host::EditorOpening;
use serving::*;
use uuid::Uuid;

use super::*;

/// What be-host serves the root from its own block stack, and what of that waits.
#[derive(Default)]
pub(super) struct OwnStack {
    /// The editors be-host serves the root's apps, and the asks for them that wait.
    editors: Editors,
    /// The catalog the root was last handed (`show_block_types`).
    block_types: HandedTypes,
    /// The block stack as the root is shown it, and the secrets it asked for.
    block_stack: block_stack::BlockStack,
    /// What the editors it serves watch and call of the published interfaces its own block
    /// stack publishes (`relay_published`).
    served_watching: be_host_blocks::forwarded::ServedWatching,
}

impl OwnStack {
    /// Reads what the editors it serves for the root (`Forwarded`) watch and call of the
    /// published interfaces its own block stack publishes, as its own runtimes' are read: the
    /// platform's own reach an app through its grant, never through here
    /// (decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md).
    pub(super) fn relay_published(&mut self) {
        self.served_watching.gather(self.editors.served.iter_mut());
    }

    /// Serves what the root asked of the block stack in its frame, done at once; what that
    /// changed reaches it with its next frame, which showing it wakes the host for.
    pub(super) fn serve(&mut self, core: &mut crate::HostCore, root: &mut Root) {
        show_block_types(core, root, &mut self.block_types);
        serve_editors(core, root, &mut self.editors);
        for (id, data) in std::mem::take(&mut self.editors.artifact_applies) {
            core.store_artifact_settings(id, data);
        }
        self.block_stack.step(core, root);
    }

    /// The root stopped: the editors served for it close.
    pub(super) fn stopped(&mut self) {
        self.editors.served.close_all();
        self.editors.closing.clear();
    }
}

/// What drive reads of the block stack the root reaches, which on the page is be-host's own.
impl RootShell {
    pub(super) fn stack_busy(&self) -> Vec<String> {
        let mut busy = self.core.busy(self.hurried);
        let editors = &self.own_stack.editors;
        if editors
            .served
            .values()
            .any(be_host_runtime::Forwarded::awaiting_content)
        {
            busy.push("an editor the root shows waits for a block's content".to_owned());
        }
        if !editors.asks.is_empty() || !editors.openings.is_empty() {
            busy.push("the root asked for an editor of a block not listed yet".to_owned());
        }
        if !editors.finds.is_empty() {
            busy.push("the root's quick open waits for the search index".to_owned());
        }
        if self.core.root_session_pending {
            busy.push("the session's block is not listed yet".to_owned());
        }
        busy
    }

    pub(super) fn stack_out_of_step(&self) -> Vec<String> {
        self.core.out_of_step()
    }

    pub(super) fn stack_running(&self) -> Vec<String> {
        serving::running(&self.own_stack.editors)
    }

    pub(super) fn stack_connected(&self) -> bool {
        be_host_stack::status().connected
    }

    /// The soonest of the host's own stack's type modules' timers.
    pub(super) fn stack_due(&self) -> Option<Instant> {
        be_host_stack::modules_due()
    }

    /// Whether closing must ask the root about changes not saved yet: the tab's close is
    /// answered at once, from the host's own stack.
    pub(super) fn unsaved_here() -> bool {
        be_host_stack::flush() != 0
    }
}

impl crate::HostCore {
    /// The app and editor that show `shown`'s block in a root, and the block as it is opened:
    /// the editor and view block its placement names, else the session's own editor for the
    /// session's block, which it views (`view_block`), else its type's default editor. Why
    /// not, when the block is not listed, the person may neither view nor join it, or no app
    /// edits its type.
    pub(super) fn editor_of(
        &self,
        shown: &be_wasm_root_api::ShownBlock,
    ) -> Result<
        (
            std::sync::Arc<be_sdk_manifest::AppManifest>,
            Uuid,
            crate::editors::Opened,
        ),
        String,
    > {
        let block = Uuid::from_bytes(shown.block);
        let node = be_host_stack::node(block).ok_or("no block of that id is listed")?;
        // A block this account may only join opens its editor as a Join member, with no
        // content, as under be-host's own UI (guides/blocks/hosted.md).
        if !be_host_stack::access(block).can_join() {
            return Err("the person may neither view nor join the block".to_owned());
        }
        let shell = match self.stack.showing == Some(block) {
            true => self.stack.root_settings.session_editor(block),
            false => None,
        };
        let named = shown.editor.map(Uuid::from_bytes);
        let opened = crate::editors::Opened {
            id: block,
            block_type: node.content_type,
            view_block: match shown.view_block {
                Some(view_block) => Some(Uuid::from_bytes(view_block)),
                None => shell.map(|_| block),
            },
        };
        let (app, editor) = self
            .registry
            .editor_app(opened, named.or(shell))
            .ok_or("no app edits the block's type")?;
        Ok((app, editor, opened))
    }
}

impl crate::HostCore {
    /// Opens the page the root asked to open (`host.open-page`): a browser sign-in's as its own
    /// Open browser does (`open_page`), any other as an app's link, which a notice offers where
    /// the browser blocked it, and why it could not open one a notice says.
    pub(super) fn open_root_page(&mut self, url: &str, sign_in: bool) {
        if sign_in {
            self.open_page(url);
        } else if let Err(error) = be_host_base::platform::open_link(url) {
            be_host_base::notices::report(error);
        }
    }

    /// Does the root's command of the host itself (`ask-host`) as be-host's own UI sends it
    /// (`UiCommand`).
    pub(super) fn ask_host(
        &mut self,
        context: &beui::native::Context,
        command: be_wasm_root_api::HostCommand,
    ) {
        // The root asked the person about the changes not saved yet: the close it sends
        // (`UiCommand::CloseApp`) asks the login session's power still, but not again about
        // them (`closing::close_answer`).
        if command == be_wasm_root_api::HostCommand::Close {
            self.discard_answered = true;
        }
        for command in host_command(command) {
            self.command(context, command);
        }
    }

    /// Dismisses the host's notice `id`, an account's on the server too.
    pub(super) fn dismiss_notice(&mut self, id: u64) {
        self.stack.dismiss_notice(id);
    }
}

/// What be-host's own UI sends for the root's `command` of the host itself: what the root asks
/// the person to confirm first, it asks and confirms in one.
fn host_command(command: be_wasm_root_api::HostCommand) -> Vec<crate::ui::UiCommand> {
    use crate::ui::UiCommand as Ui;
    match command {
        be_wasm_root_api::HostCommand::CycleTheme => vec![Ui::CycleTheme],
        be_wasm_root_api::HostCommand::StopHosting(block) => {
            vec![Ui::StopHosting(uuid::Uuid::from_bytes(block))]
        }
        be_wasm_root_api::HostCommand::Restart => vec![Ui::Restart],
        be_wasm_root_api::HostCommand::DeleteClientDatabase => vec![
            Ui::AskErrorAction(crate::ui::ErrorAction::DeleteClientDatabase),
            Ui::ConfirmErrorAction,
        ],
        be_wasm_root_api::HostCommand::Exit => vec![Ui::Exit],
        // Through `HostCore::close_requested`, which asks the login session's power: closing the
        // window outright would exit without logging out.
        be_wasm_root_api::HostCommand::Close => vec![Ui::CloseApp],
        be_wasm_root_api::HostCommand::OpenInspector => vec![Ui::OpenInspector],
    }
}
