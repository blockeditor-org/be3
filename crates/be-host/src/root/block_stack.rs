//! The host's block stack as a root guest shows it (plans/host_as_platform_adapter.md, 4g7b2):
//! `be3:root`'s `core-view`, the stack's state as it words it (`StackState::core_view`) with the
//! host's own parts added; the root's `ask-core` commands, done as be-host's own UI sends them
//! (`UiCommand`); and its `make-secret` requests, answered once the stack made the secret and
//! then let go of on the host's side, since the root holds it while it shows it.

use be_wasm_root_api::{
    AboutHost, CoreCommand, CoreFailure, CoreSecret, CoreView, DiscardReason, HostedBlock,
    ProfileRow, SecretCommand, SessionKind, SessionRow, SessionsArea,
};
use be_wasm_root_host::Root;
use uuid::Uuid;

use be_host_core::secrets::Secrets;

use crate::{HostCore, PendingDestructiveAction, root_settings, ui};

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
        let asked = root.take_secret_requests();
        self.serve(core, context, commands, asked, |id, secret| {
            root.answer_secret(id, secret)
        });
        root.show_core(view(core));
    }

    /// Answers the secrets made since the last step through `answer`, which says whether the
    /// root still waited for each, then does the root's `commands` and starts making the secrets
    /// it `asked` for. What was made is answered first, so nothing started here (an agent
    /// deferred until the request before it was answered, a command that opens the agents)
    /// replaces or clears it.
    fn serve(
        &mut self,
        core: &mut HostCore,
        context: &beui::native::Context,
        commands: Vec<CoreCommand>,
        asked: Vec<(u64, SecretCommand)>,
        mut answer: impl FnMut(u64, Option<CoreSecret>) -> bool,
    ) {
        self.secrets.answer_made(&mut core.stack, &mut answer);
        for command in commands {
            match core.stack.core_command(command) {
                Some(command) => {
                    for command in host_command(command) {
                        core.command(context, command);
                    }
                }
                // What the block stack's state asked of the host in doing it.
                None => core.hear_stack(),
            }
        }
        self.secrets.ask(&mut core.stack, asked, answer);
    }
}

/// What be-host's own UI sends for what only the host does of the root's commands, which
/// `StackState::core_command` hands back.
fn host_command(command: CoreCommand) -> Vec<ui::UiCommand> {
    use ui::UiCommand as Ui;
    let id = Uuid::from_bytes;
    match command {
        CoreCommand::CycleTheme => vec![Ui::CycleTheme],
        CoreCommand::ChooseSession => vec![Ui::SwitchSession],
        CoreCommand::CloseSessions => vec![Ui::CloseSessions],
        CoreCommand::OpenSession(session) => vec![Ui::OpenSession(id(session))],
        CoreCommand::NewSession(kind) => vec![Ui::OpenNewSession(id(kind))],
        CoreCommand::UseProfile(profile) => vec![Ui::UseProfile(id(profile))],
        CoreCommand::NewProfile => vec![Ui::NewProfile],
        CoreCommand::SwitchOrganization => vec![Ui::SwitchOrganization],
        CoreCommand::ConfirmDiscard => vec![Ui::Discard],
        CoreCommand::CancelDiscard => vec![Ui::CancelDiscard],
        CoreCommand::StopHosting(block) => vec![Ui::StopHosting(id(block))],
        CoreCommand::Restart => vec![Ui::Restart],
        // Confirmed already: the root asked.
        CoreCommand::DeleteClientDatabase => vec![
            Ui::AskErrorAction(ui::ErrorAction::DeleteClientDatabase),
            Ui::ConfirmErrorAction,
        ],
        CoreCommand::Exit => vec![Ui::Exit],
        CoreCommand::Close => vec![Ui::CloseApp],
        CoreCommand::OpenInspector => vec![Ui::OpenInspector],
        _ => unreachable!("the block stack's state does the rest"),
    }
}

/// The block stack as the root shows it: what the stack's state shows (`StackState::core_view`),
/// with the host's own parts: its sessions and profiles, the discard it asks about, its failure,
/// the blocks it hosts, the block it shows, its About and whether it closes.
fn view(core: &HostCore) -> CoreView {
    let waits_for = core
        .stack
        .waits_for(core.error.is_some(), core.choosing_session);
    let status = be_host_stack::status();
    CoreView {
        sessions: SessionsArea {
            loaded: core.root_settings.loaded(),
            sessions: core
                .root_settings
                .sessions(core.client_id, true)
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
            session_type: core.root_settings.shell().into_bytes(),
            profiles: core
                .root_settings
                .profiles(core.client_id)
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
        ..core.stack.core_view(waits_for)
    }
}

#[cfg(test)]
mod tests;
