//! What the person asks of the block stack, as its state does it: a root's `ask-core`
//! (`StackState::core_command`).

use be_block_protocol::OrganizationRole;
use be_host_base::notices;
use be_host_stack::accounts;
use be_host_stack::accounts::ServerLocation;
use be_wasm_password::Password;
use be_wasm_stack_api::{CoreCommand, MemberRole, NewAccount, ServerError};
use uuid::Uuid;

use crate::{AccountForm, NO_SERVER, OrganizationOperation, StackState};

impl StackState {
    /// Does what the root asked (`be3:stack`'s `ask-core`). What the root asks the person to
    /// confirm first, it asks and confirms in one.
    pub fn core_command(&mut self, command: CoreCommand) {
        let text = |secret: Password| secret.as_str().unwrap_or_default().to_owned();
        match command {
            // The stack's instance does these before the state is asked: whoever runs the host
            // components stops it, and it runs the stack and holds the device's data.
            CoreCommand::HostBlock(_)
            | CoreCommand::StopHosting(_)
            | CoreCommand::TryAgain
            | CoreCommand::StartOver(_) => {}
            CoreCommand::RestoreUnsent(block) => be_host_stack::restore_unsent(block),
            CoreCommand::DiscardUnsent { block, aside } => {
                let listed = be_host_stack::unsent().into_iter().find(|unsent| {
                    unsent.block == block && unsent.aside.map(be_host_stack::set_aside) == aside
                });
                if let Some(unsent) = listed {
                    be_host_stack::discard_unsent(block, unsent.aside);
                }
            }
            CoreCommand::OpenAccount(key) => self.open_account_by_key(&key, false),
            CoreCommand::ChooseOrganization(key) => self.open_account_by_key(&key, true),
            CoreCommand::AttachAccount => self.attach_account(),
            CoreCommand::AddAttached => self.add_attached(),
            CoreCommand::MoveFromAccount(key) => self.move_from_account(&key),
            CoreCommand::CompareAgain => self.compare_again(),
            CoreCommand::CancelAttach => self.cancel_attach(),
            CoreCommand::DetachAccount => self.detach_account(),
            CoreCommand::Detach => self.detach(),
            CoreCommand::DetachAgain => self.detach_again(),
            CoreCommand::CancelDetach => self.cancel_detach(),
            // A local account is only removed once confirmed, which the root has asked.
            CoreCommand::ForgetAccount(key) => {
                self.log_out(&key);
                self.confirm_remove_account();
            }
            CoreCommand::AddAccount(account) => {
                if self.book.signing_in().is_some() {
                    return;
                }
                // The person was told on the page this is asked on.
                self.leave_link();
                match account {
                    // Asked twice before its page went, it opened the first already.
                    NewAccount::Local if self.signed_in => {}
                    NewAccount::Local => self.add_local_account(self.book.local_name()),
                    NewAccount::Server(server) => self.submit_account(AccountForm {
                        url: server.url,
                        authorization: server.gateway.map(text).unwrap_or_default(),
                    }),
                }
            }
            CoreCommand::CheckSignIn => self.book.check_sign_in(),
            CoreCommand::CancelSignIn => self.book.cancel_sign_in(&self.store),
            CoreCommand::SwitchAccount => self.choose_account(),
            CoreCommand::ReloadOrganizations => {
                self.try_again();
                self.reload_organizations();
            }
            CoreCommand::OpenOrganization(organization) => {
                self.open_listed(organization);
            }
            CoreCommand::CreateOrganization(name) => self.create_organization(name),
            CoreCommand::OpenInvitation(link) => self.open_invite(&text(link)),
            CoreCommand::OpenLink(link) => self.open_link(&text(link)),
            CoreCommand::ReadLinkAgain => self.preview_invite(),
            CoreCommand::LeaveLink => self.leave_link(),
            CoreCommand::JoinInvited => self.join_invited(),
            CoreCommand::CancelJoin => self.joining = None,
            CoreCommand::Reauthenticate => self.begin_reauth_request(),
            CoreCommand::AuthorizeGateway(token) => self.authorize_gateway(token.map(text)),
            CoreCommand::SignInShown => self.book.show_sign_in(),
            CoreCommand::ListInvitations => self.invitations.show(),
            CoreCommand::RevokeInvitation(invitation) => self.invitations.revoke(invitation),
            CoreCommand::ListMembers => self.members.show(),
            CoreCommand::SetMemberRole(change) => self.members.set_role(
                change.account,
                match change.role {
                    MemberRole::Administrator => OrganizationRole::Administrator,
                    MemberRole::Editor => OrganizationRole::Editor,
                    MemberRole::Guest => OrganizationRole::Guest,
                },
            ),
            CoreCommand::RemoveMember(account) => {
                self.members.ask_remove(account);
                self.members.confirm_remove();
            }
            CoreCommand::ListAgents => self.open_agents(),
            CoreCommand::RemoveAgent(account) => self.remove_agent(account),
            // Opened as the host's own dialog opens it, so the area shows it.
            CoreCommand::OpenContactLink(link) => {
                if self.has_server() {
                    self.contacts.show();
                    self.open_contact_link(&text(link));
                }
            }
            CoreCommand::AcceptContact => self.contacts.accept(),
            CoreCommand::ForgetContactLink => self.contacts.close(),
            CoreCommand::RemoveContact(account) => {
                self.contacts.ask_remove(account);
                self.contacts.confirm_remove();
            }
            CoreCommand::OpenShareLink(link) => {
                if self.has_server() {
                    self.share_links.show();
                    self.open_share_link(&text(link));
                }
            }
            CoreCommand::AcceptShareLink => self.share_links.accept(),
            CoreCommand::ForgetShareLink => self.share_links.close(),
            CoreCommand::ConfirmLeave(block) => self.confirm_leave(block),
            CoreCommand::CancelLeave => self.cancel_leave(),
            CoreCommand::SwitchOrganization => self.scheduled_organization_list = true,
            CoreCommand::ConfirmRecovery(words) => self.confirm_recovery(
                &text(words)
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect::<Vec<_>>(),
            ),
            CoreCommand::NewRecoveryPhrase => self.new_recovery_phrase(),
            CoreCommand::CancelRecovery => self.keys.cancel_replacing(),
            CoreCommand::UnlockWithPhrase(phrase) => self.unlock_with_phrase(&text(phrase)),
            CoreCommand::CancelPairing => self.keys.cancel_pairing(),
            CoreCommand::ApprovePairing(approval) => {
                self.approve_pairing(approval.id, text(approval.code))
            }
            CoreCommand::ChooseSession => self.choosing_session = true,
            CoreCommand::CloseSessions => self.choosing_session = false,
            CoreCommand::OpenSession(session) => self.open_session(session),
            CoreCommand::NewSession(editor) => self.open_new_session(editor),
            CoreCommand::UseProfile(profile) => self.use_profile(profile),
            CoreCommand::NewProfile => self.new_profile(),
        }
    }

    /// Opens the account `key` names, its organizations to choose from when
    /// `choose_organization`, else the one it last had open.
    pub fn open_account_by_key(&mut self, key: &str, choose_organization: bool) {
        let Some(account) = self.account_by_key(key) else {
            return;
        };
        self.book.error = None;
        match choose_organization {
            true => self.choose_organization_of(account),
            false => self.switch_account(account),
        }
    }

    /// Signs the account `key` names out: a local one, once the person confirms
    /// (`confirm_remove_account`).
    pub fn log_out(&mut self, key: &str) {
        if let Some(account) = self.account_by_key(key) {
            self.log_out_account(&account);
        }
    }

    /// Signs the account signed in out.
    pub fn log_out_current(&mut self) {
        let account = self.account.clone();
        self.log_out_account(&account);
    }

    /// Removes the local account the person was asked about.
    pub fn confirm_remove_account(&mut self) {
        if let Some(account) = self.removing_account.take() {
            self.forget_account(&account);
        }
    }

    /// Shows the accounts to choose from, none signed in until one is.
    /// Leaves the account signed in for the accounts, and stops asking it to sign in again: the
    /// question of an account left is moot.
    pub fn choose_account(&mut self) {
        self.reauth = None;
        self.signed_in = false;
        if let Err(error) = self.store.clear_active_account() {
            self.book.error = Some(error.to_string());
        }
        self.marked_clean = None;
    }

    /// Signs in or adds the account `form` describes, unless one is being signed in already.
    pub fn submit_account(&mut self, form: AccountForm) {
        if self.book.signing_in().is_none() {
            self.begin_account_request(form, None, None);
        }
    }

    /// Gives up signing in, and asks again where an account is signed in afresh.
    pub fn retry_account(&mut self) {
        self.book.cancel_sign_in(&self.store);
        if self.reauth.is_some() {
            self.begin_reauth_request();
        }
    }

    /// Signs out the account asked to sign in afresh, and stops asking.
    pub fn reauth_log_out(&mut self) {
        if let Some(account) = self.reauth.take().map(|reauth| reauth.account) {
            self.log_out_account(&account);
        }
        self.choose_account();
    }

    pub fn reload_organizations(&mut self) {
        self.organizations_loaded = false;
        self.organizations_load_failed = false;
        self.begin_organization_request(OrganizationOperation::Load);
    }

    /// Opens the listed organization `id`, saying whether it was listed.
    pub fn open_listed(&mut self, id: Uuid) -> bool {
        let Some(organization) = self
            .organizations
            .iter()
            .find(|organization| organization.id == id)
            .cloned()
        else {
            return false;
        };
        self.open_organization(organization);
        true
    }

    pub fn create_organization(&mut self, name: String) {
        if !name.trim().is_empty() {
            self.begin_organization_request(OrganizationOperation::Create(name));
        }
    }

    /// Joins the organization of the invite link being opened, once it was read.
    pub fn join_invited(&mut self) {
        if let Some(joining) = &self.joining
            && joining.invitation.is_some()
        {
            let code = joining.link.code.clone();
            self.begin_organization_request(OrganizationOperation::Join(code));
        }
    }

    /// Lists the organization's agents.
    pub fn open_agents(&mut self) {
        self.agents_open = true;
        self.agent_created = None;
        if self.organization.is_some() {
            self.begin_organization_request(OrganizationOperation::ListAgents);
        }
    }

    pub fn close_agents(&mut self) {
        self.agents_open = false;
        self.agent_created = None;
    }

    /// Starts taking a new phrase, unless the account signed in is a local one: it has no
    /// server, and so no phrase to replace, its key kept on the device, and no menu offers one.
    pub fn new_recovery_phrase(&mut self) {
        if !(self.signed_in && self.account.server == ServerLocation::Local) {
            self.keys.replace_recovery();
        }
    }

    /// Whether the account signed in has a server, which contacts and share links need; the
    /// person is told when not.
    pub fn has_server(&self) -> bool {
        let local = self.account.server == ServerLocation::Local;
        if local {
            notices::refuse(NO_SERVER.to_owned());
        }
        !local
    }

    /// Opens the contact link pasted as `text`.
    pub fn open_contact_link(&mut self, text: &str) {
        self.contacts
            .paste(text, &accounts::server_address(&self.server_url));
    }

    /// Opens the share link pasted as `text`.
    pub fn open_share_link(&mut self, text: &str) {
        self.share_links
            .paste(text, &accounts::server_address(&self.server_url));
    }

    /// Leaves the block the leave dialog showed (`shown`), while it is still the one pending
    /// and no leave is being answered.
    pub fn confirm_leave(&mut self, shown: Uuid) {
        if let Some(block) = confirmed_leave(self.leaving, shown)
            && self.leave_answers.is_none()
        {
            let left = be_host_stack::calls::leave(block);
            self.leave_answers = Some(crate::request(left, StackState::left));
            self.leave_refused = None;
        }
    }

    pub fn cancel_leave(&mut self) {
        self.leaving = None;
        self.leave_answers = None;
        self.leave_refused = None;
    }

    /// Checks the recovery phrase's `words` the person typed back.
    pub fn confirm_recovery(&mut self, words: &[String]) {
        self.keys.confirm_recovery(
            words,
            self.server_url.clone(),
            self.account.token.clone(),
            self.identity,
            StackState::recovery_saved(),
        );
    }

    /// Unlocks this device's keys with the recovery `phrase`, then lists the organizations if
    /// none is open.
    pub fn unlock_with_phrase(&mut self, phrase: &str) {
        let Some(secret) = self.keys.unlock_with_phrase(phrase) else {
            return;
        };
        if let Err(error) = self.store.set_identity(&self.account, secret) {
            self.organization_error = Some(ServerError::said(error.to_string()));
        }
        self.identity = Some(secret);
        if self.organization.is_none() {
            self.begin_organization_request(OrganizationOperation::Load);
        }
    }

    /// Approves the pairing request `from` with the `code` the other device shows.
    pub fn approve_pairing(&mut self, from: u64, code: String) {
        self.pairing_refused.remove(&from);
        let approved = be_host_stack::calls::approve_pairing(from, code);
        let answers = crate::request(approved, move |stack, approved| {
            stack.pairing_approved(from, approved)
        });
        self.pairing_answers.insert(from, answers);
    }

    /// Lets go of the notice `id`: an account's notice from the server it dismisses there too,
    /// for every device of the account.
    pub fn dismiss_notice(&self, id: u64) {
        if let Some(account) = accounts::notices::dismiss(id) {
            let dismissing = accounts::dismiss_account_notice(
                self.server_url.clone(),
                self.account.token.clone(),
                account,
            );
            be_host_stack::spawn_request(async move {
                let _ = dismissing.await;
            });
        }
    }

    /// Lets go of the pairing request `from`.
    pub fn dismiss_pairing(&mut self, from: u64) {
        self.pairing_refused.remove(&from);
        self.pairing_answers.remove(&from);
        be_host_stack::dismiss_pairing(from);
    }
}

/// The block a confirm in the leave dialog leaves: the one it showed, and only while that is
/// still the one pending.
pub fn confirmed_leave(pending: Option<Uuid>, shown: Uuid) -> Option<Uuid> {
    pending.filter(|pending| *pending == shown)
}
