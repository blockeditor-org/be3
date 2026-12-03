//! The host's block stack as a root guest shows it (plans/host_as_platform_adapter.md, 4g7b2):
//! `be3:root`'s `host-view`, the stack's state as it words it (`StackState::core_view`) with the
//! host's own parts beside it; the root's `ask-core` commands, which the stack's state does
//! (`StackState::core_command`), and its `ask-host` commands, done as be-host's own UI sends them
//! (`UiCommand`); and its `make-secret` requests, answered once the stack made the secret and
//! then let go of on the host's side, since the root holds it while it shows it. The layer
//! blocks of the settings the host applies itself it names to the root (`settings-blocks`), and
//! applies what the root hands it of them (`apply-settings`); until the root reaches the stack
//! through its instance (5g6) the host holds them itself, so it hands the root no writes
//! (`settings-writes`).

use be_wasm_root_api::{
    AboutHost, CoreCommand, CoreFailure, CoreSecret, DiscardReason, HostCommand, HostView,
    HostedBlock, ProfileRow, SecretCommand, SessionKind, SessionRow, SessionsArea, SettingsBlocks,
    SettingsKind,
};
use be_wasm_root_host::Root;
use uuid::Uuid;

use be_host_core::secrets::Secrets;

use be_host_core::root_settings;

use crate::{HostCore, PendingDestructiveAction, ui};

/// What the root asked of the block stack that the host has not answered yet.
#[derive(Default)]
pub(super) struct BlockStack {
    /// The secrets it asked for being made (`make-secret`).
    secrets: Secrets,
}

impl BlockStack {
    /// Does what the root asked of the block stack since the last frame, answers the secrets it
    /// asked for that are made, and shows it the block stack as it now stands. The root is
    /// woken only when what it is shown changed (`Root::show_core`).
    pub(super) fn step(
        &mut self,
        core: &mut HostCore,
        root: &mut Root,
        context: &beui::native::Context,
    ) {
        let commands = root.take_core_commands();
        let host_commands = root.take_host_commands();
        for (page, sign_in) in root.take_pages() {
            core.open_root_page(&page, sign_in);
        }
        let asked = root.take_secret_requests();
        self.serve(
            core,
            context,
            commands,
            host_commands,
            asked,
            |id, secret| root.answer_secret(id, secret),
        );
        root.show_core(view(core));
        root.show_settings_blocks(
            settings_blocks(core.display.blocks()),
            settings_blocks(core.input.blocks()),
        );
        for (kind, held) in root.take_applied_settings() {
            match kind {
                SettingsKind::Display => core.display.apply_held(&core.host_state, held),
                SettingsKind::Input => core.input.apply_held(&core.host_state, held),
            }
        }
    }

    /// Answers the secrets made since the last step through `answer`, which says whether the
    /// root still waited for each, then does the root's `commands` of the block stack and of
    /// the host (`host_commands`) and starts making the secrets it `asked` for, then does what
    /// the block stack's state asked of the host in all that. What was made is answered first,
    /// so nothing started here (an agent deferred until the request before it was answered, a
    /// command that opens the agents) replaces or clears it.
    fn serve(
        &mut self,
        core: &mut HostCore,
        context: &beui::native::Context,
        commands: Vec<CoreCommand>,
        host_commands: Vec<HostCommand>,
        asked: Vec<(u64, SecretCommand)>,
        mut answer: impl FnMut(u64, Option<CoreSecret>) -> bool,
    ) {
        self.secrets.answer_made(&mut core.stack, &mut answer);
        for command in commands {
            core.stack.core_command(command);
            // What the block stack's state asked of the host in doing it, before the next.
            core.hear_stack();
        }
        for command in host_commands {
            for command in self::host_command(command) {
                core.command(context, command);
            }
        }
        self.secrets.ask(&mut core.stack, asked, answer);
        core.hear_stack();
    }
}

/// The blocks of `layers` as `be3:root` names them.
fn settings_blocks(layers: be_block_content::Layers) -> SettingsBlocks {
    SettingsBlocks {
        every_device: layers.every_device.map(Uuid::into_bytes),
        this_device: layers.this_device.map(Uuid::into_bytes),
    }
}

/// What be-host's own UI sends for the root's `command` of the host itself: what the root asks
/// the person to confirm first, it asks and confirms in one.
fn host_command(command: HostCommand) -> Vec<ui::UiCommand> {
    use ui::UiCommand as Ui;
    let id = Uuid::from_bytes;
    match command {
        HostCommand::CycleTheme => vec![Ui::CycleTheme],
        HostCommand::ChooseSession => vec![Ui::SwitchSession],
        HostCommand::CloseSessions => vec![Ui::CloseSessions],
        HostCommand::OpenSession(session) => vec![Ui::OpenSession(id(session))],
        HostCommand::NewSession(kind) => vec![Ui::OpenNewSession(id(kind))],
        HostCommand::UseProfile(profile) => vec![Ui::UseProfile(id(profile))],
        HostCommand::NewProfile => vec![Ui::NewProfile],
        HostCommand::SwitchOrganization => vec![Ui::SwitchOrganization],
        HostCommand::ConfirmDiscard => vec![Ui::Discard],
        HostCommand::CancelDiscard => vec![Ui::CancelDiscard],
        HostCommand::StopHosting(block) => vec![Ui::StopHosting(id(block))],
        HostCommand::Restart => vec![Ui::Restart],
        HostCommand::DeleteClientDatabase => vec![
            Ui::AskErrorAction(ui::ErrorAction::DeleteClientDatabase),
            Ui::ConfirmErrorAction,
        ],
        HostCommand::Exit => vec![Ui::Exit],
        HostCommand::Close => vec![Ui::CloseApp],
        HostCommand::OpenInspector => vec![Ui::OpenInspector],
    }
}

/// What the root is shown: what the stack's state shows (`StackState::core_view`), and beside
/// it the host's own parts: its failure, its sessions and profiles, the discard it asks about,
/// the blocks it hosts, the block it shows, its About and whether it closes.
fn view(core: &HostCore) -> HostView {
    let status = be_host_stack::status();
    HostView {
        generation: 0,
        stack: core.stack.core_view(),
        choosing_session: core.stack.choosing_session,
        sessions: SessionsArea {
            loaded: core.stack.root_settings.loaded(),
            sessions: core
                .stack
                .root_settings
                .sessions(core.stack.client, true)
                .into_iter()
                .map(|session| SessionRow {
                    id: session.id.into_bytes(),
                    name: session.name,
                    session_type: session.editor.into_bytes(),
                    current: session.current,
                })
                .collect(),
            session_kinds: root_settings::SESSION_TYPES
                .iter()
                .map(|(id, name)| SessionKind {
                    id: id.into_bytes(),
                    name: (*name).to_owned(),
                })
                .collect(),
            session_type: core.stack.root_settings.shell().into_bytes(),
            profiles: core
                .stack
                .root_settings
                .profiles(core.stack.client)
                .into_iter()
                .map(|profile| ProfileRow {
                    id: profile.id.into_bytes(),
                    name: profile.name,
                    current: profile.current,
                })
                .collect(),
        },
        discarding: core
            .pending_destructive_action
            .as_ref()
            .map(|action| match action {
                PendingDestructiveAction::ChooseOrganization => DiscardReason::SwitchOrganization,
                PendingDestructiveAction::Close => DiscardReason::Close,
            }),
        failure: core.error.as_ref().map(|message| CoreFailure {
            message: message.clone(),
            unsaved: u32::try_from(status.unsaved + status.kept).unwrap_or(u32::MAX),
        }),
        hosting: core
            .hosts
            .kept(&core.registry)
            .iter()
            .map(|kept| HostedBlock {
                block: kept.block.into_bytes(),
                name: kept.name.clone(),
                now: kept.now,
            })
            .collect(),
        showing: core.root_session.map(Uuid::into_bytes),
        about: AboutHost {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            build: crate::build().to_owned(),
        },
        // As be-host's own menu offers Close be-host: everywhere but a browser.
        can_close: !cfg!(target_arch = "wasm32"),
    }
}

#[cfg(test)]
mod tests;
