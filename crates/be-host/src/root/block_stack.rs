//! The host's block stack as a root guest shows it (plans/host_as_platform_adapter.md, 4g7b2):
//! `be3:root`'s `core-view`, the stack's state as it words it (`StackState::core_view`) with the
//! host's own parts added; the root's `ask-core` commands, done as be-host's own UI sends them
//! (`UiCommand`); and its `make-secret` requests, answered once the stack made the secret and
//! then let go of on the host's side, since the root holds it while it shows it.

use be_wasm_password::Password;
use be_wasm_root_api::{
    AboutHost, CoreCommand, CoreFailure, CoreSecret, CoreView, DiscardReason, HostedBlock,
    MemberRole, NewAccount, ProfileRow, SecretCommand, SessionKind, SessionRow, SessionsArea,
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
            for command in self::commands(command) {
                core.command(context, command);
            }
        }
        self.secrets.ask(&mut core.stack, asked, answer);
    }
}

/// What be-host's own UI sends for the root's `command`: what the root asks the person to
/// confirm first, it asks and confirms in one.
fn commands(command: CoreCommand) -> Vec<ui::UiCommand> {
    use ui::UiCommand as Ui;
    let text = |secret: Password| secret.as_str().unwrap_or_default().to_owned();
    let id = Uuid::from_bytes;
    match command {
        CoreCommand::RestoreUnsent(block) => vec![Ui::RestoreUnsent(id(block))],
        CoreCommand::DiscardUnsent(block) => {
            vec![Ui::DiscardUnsent(id(block)), Ui::ConfirmDiscardUnsent]
        }
        CoreCommand::OpenAccount(key) => vec![Ui::OpenAccount(key)],
        CoreCommand::ChooseOrganization(key) => vec![Ui::ChooseOrganization(key)],
        // A local account is only removed once confirmed, which the root has asked.
        CoreCommand::ForgetAccount(key) => vec![Ui::LogOut(key), Ui::ConfirmRemoveAccount],
        CoreCommand::AddAccount(account) => {
            let form = match account {
                NewAccount::Local(name) => be_host_core::AccountForm {
                    remote: false,
                    remote_url: String::new(),
                    authorization: String::new(),
                    display_name: name,
                },
                NewAccount::Server(server) => be_host_core::AccountForm {
                    remote: true,
                    remote_url: server.url,
                    authorization: server.gateway.map(text).unwrap_or_default(),
                    display_name: String::new(),
                },
            };
            vec![Ui::OpenAddAccount, Ui::SubmitAccount(form)]
        }
        CoreCommand::OpenSignInPage => vec![Ui::OpenLoginBrowser],
        CoreCommand::CheckSignIn => vec![Ui::CheckLoginNow],
        CoreCommand::CancelSignIn => vec![Ui::CloseAddAccount],
        CoreCommand::SwitchAccount => vec![Ui::SwitchAccount],
        CoreCommand::CycleTheme => vec![Ui::CycleTheme],
        CoreCommand::ReloadOrganizations => vec![Ui::ReloadOrganizations],
        CoreCommand::OpenOrganization(organization) => vec![Ui::OpenOrganization(id(organization))],
        CoreCommand::ChooseSessionIn(organization) => vec![Ui::ChooseSession(id(organization))],
        CoreCommand::CreateOrganization(name) => vec![Ui::CreateOrganization(name)],
        CoreCommand::OpenInvitation(link) => vec![Ui::OpenInvite(text(link))],
        CoreCommand::JoinInvited => vec![Ui::JoinInvited],
        CoreCommand::CancelJoin => vec![Ui::CancelJoin],
        CoreCommand::ChooseSession => vec![Ui::SwitchSession],
        CoreCommand::CloseSessions => vec![Ui::CloseSessions],
        CoreCommand::OpenSession(session) => vec![Ui::OpenSession(id(session))],
        CoreCommand::NewSession(kind) => vec![Ui::OpenNewSession(id(kind))],
        CoreCommand::UseProfile(profile) => vec![Ui::UseProfile(id(profile))],
        CoreCommand::NewProfile => vec![Ui::NewProfile],
        CoreCommand::Reauthenticate => vec![Ui::ReauthSubmit],
        CoreCommand::SwitchOrganization => vec![Ui::SwitchOrganization],
        CoreCommand::ConfirmDiscard => vec![Ui::Discard],
        CoreCommand::CancelDiscard => vec![Ui::CancelDiscard],
        CoreCommand::ListInvitations => vec![Ui::OpenInvitations],
        CoreCommand::RevokeInvitation(invitation) => vec![Ui::RevokeInvitation(id(invitation))],
        CoreCommand::ListMembers => vec![Ui::OpenMembers],
        CoreCommand::SetMemberRole(change) => vec![Ui::SetMemberRole(
            id(change.account),
            match change.role {
                MemberRole::Administrator => be_block_protocol::OrganizationRole::Administrator,
                MemberRole::Editor => be_block_protocol::OrganizationRole::Editor,
                MemberRole::Guest => be_block_protocol::OrganizationRole::Guest,
            },
        )],
        CoreCommand::RemoveMember(account) => {
            vec![Ui::RemoveMember(id(account)), Ui::ConfirmRemoveMember]
        }
        CoreCommand::ListAgents => vec![Ui::OpenAgents],
        CoreCommand::RemoveAgent(account) => vec![Ui::RemoveAgent(id(account))],
        // Opened as the host's own dialog does, so the area shows it.
        CoreCommand::OpenContactLink(link) => {
            vec![Ui::OpenContacts, Ui::OpenContactLink(text(link))]
        }
        CoreCommand::AcceptContact => vec![Ui::AcceptContact],
        CoreCommand::ForgetContactLink => vec![Ui::CloseContacts],
        CoreCommand::RemoveContact(account) => {
            vec![Ui::RemoveContact(id(account)), Ui::ConfirmRemoveContact]
        }
        CoreCommand::OpenShareLink(link) => {
            vec![Ui::OpenShareLinks, Ui::OpenShareLink(text(link))]
        }
        CoreCommand::AcceptShareLink => vec![Ui::AcceptShareLink],
        CoreCommand::ForgetShareLink => vec![Ui::CloseShareLinks],
        CoreCommand::ConfirmLeave(block) => vec![Ui::ConfirmLeave(id(block))],
        CoreCommand::CancelLeave => vec![Ui::CancelLeave],
        CoreCommand::ConfirmRecovery(words) => vec![Ui::ConfirmRecovery(
            text(words).split_whitespace().map(str::to_owned).collect(),
        )],
        CoreCommand::NewRecoveryPhrase => vec![Ui::NewRecoveryPhrase],
        CoreCommand::StopHosting(block) => vec![Ui::StopHosting(id(block))],
        CoreCommand::CancelRecovery => vec![Ui::CancelRecovery],
        CoreCommand::UnlockWithPhrase(phrase) => vec![Ui::UnlockWithPhrase(text(phrase))],
        CoreCommand::CancelPairing => vec![Ui::CancelPairing],
        CoreCommand::ApprovePairing(approval) => {
            vec![Ui::ApprovePairing(approval.id, text(approval.code))]
        }
        CoreCommand::Restart => vec![Ui::Restart],
        CoreCommand::DeleteClientDatabase => vec![
            Ui::AskErrorAction(ui::ErrorAction::DeleteClientDatabase),
            Ui::ConfirmErrorAction,
        ],
        CoreCommand::Exit => vec![Ui::Exit],
        CoreCommand::Close => vec![Ui::CloseApp],
        CoreCommand::OpenInspector => vec![Ui::OpenInspector],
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
