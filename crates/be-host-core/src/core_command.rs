//! What the person asks of the block stack, as its state does it: be-host's own UI's commands
//! (`stack_command` and `HostCore::command`) and a root's `ask-core` (`StackState::core_command`)
//! share these, and a host does the rest.

use be_block_protocol::OrganizationRole;
use be_host_base::host_state::ServerLocation;
use be_host_base::{notices, platform};
use be_host_stack::accounts;
use be_wasm_password::Password;
use be_wasm_root_api::{CoreCommand, MemberRole, NewAccount};
use uuid::Uuid;

use crate::{AccountForm, NO_SERVER, OrganizationOperation, StackState};

impl StackState {
    /// Does what the root asked (`be3:stack`'s `ask-core`) as far as the block stack's state
    /// does it, handing back what only the host does: its sessions and profiles, its theme, the
    /// discards it asks about, the blocks it hosts, restarting, closing and the inspector. What
    /// the root asks the person to confirm first, it asks and confirms in one.
    pub fn core_command(&mut self, command: CoreCommand) -> Option<CoreCommand> {
        let text = |secret: Password| secret.as_str().unwrap_or_default().to_owned();
        let id = Uuid::from_bytes;
        match command {
            CoreCommand::RestoreUnsent(block) => be_host_stack::restore_unsent(id(block)),
            CoreCommand::DiscardUnsent(block) => be_host_stack::discard_unsent(id(block)),
            CoreCommand::OpenAccount(key) => self.open_account_by_key(&key, false),
            CoreCommand::ChooseOrganization(key) => self.open_account_by_key(&key, true),
            // A local account is only removed once confirmed, which the root has asked.
            CoreCommand::ForgetAccount(key) => {
                self.log_out(&key);
                self.confirm_remove_account();
            }
            CoreCommand::AddAccount(account) => {
                self.open_add_account();
                self.submit_account(match account {
                    NewAccount::Local(name) => AccountForm {
                        remote: false,
                        remote_url: String::new(),
                        authorization: String::new(),
                        display_name: name,
                    },
                    NewAccount::Server(server) => AccountForm {
                        remote: true,
                        remote_url: server.url,
                        authorization: server.gateway.map(text).unwrap_or_default(),
                        display_name: String::new(),
                    },
                });
            }
            CoreCommand::OpenSignInPage => self.open_login_browser(),
            CoreCommand::CheckSignIn => self.book.check_sign_in(),
            CoreCommand::CancelSignIn => self.close_add_account(),
            CoreCommand::SwitchAccount => self.choose_account(),
            CoreCommand::ReloadOrganizations => self.reload_organizations(),
            CoreCommand::OpenOrganization(organization) => {
                self.open_listed(id(organization));
            }
            // Opened here; the host lists its sessions.
            CoreCommand::ChooseSessionIn(organization) => {
                if self.open_listed(id(organization)) {
                    return Some(CoreCommand::ChooseSession);
                }
            }
            CoreCommand::CreateOrganization(name) => self.create_organization(name),
            CoreCommand::OpenInvitation(link) => self.open_invite(&text(link)),
            CoreCommand::JoinInvited => self.join_invited(),
            CoreCommand::CancelJoin => self.joining = None,
            CoreCommand::Reauthenticate => self.begin_reauth_request(),
            CoreCommand::ListInvitations => self.invitations.show(),
            CoreCommand::RevokeInvitation(invitation) => self.invitations.revoke(id(invitation)),
            CoreCommand::ListMembers => self.members.show(),
            CoreCommand::SetMemberRole(change) => self.members.set_role(
                id(change.account),
                match change.role {
                    MemberRole::Administrator => OrganizationRole::Administrator,
                    MemberRole::Editor => OrganizationRole::Editor,
                    MemberRole::Guest => OrganizationRole::Guest,
                },
            ),
            CoreCommand::RemoveMember(account) => {
                self.members.ask_remove(id(account));
                self.members.confirm_remove();
            }
            CoreCommand::ListAgents => self.open_agents(),
            CoreCommand::RemoveAgent(account) => self.remove_agent(id(account)),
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
                self.contacts.ask_remove(id(account));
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
            CoreCommand::ConfirmLeave(block) => self.confirm_leave(id(block)),
            CoreCommand::CancelLeave => self.cancel_leave(),
            CoreCommand::ConfirmRecovery(words) => self.confirm_recovery(
                &text(words)
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect::<Vec<_>>(),
            ),
            CoreCommand::NewRecoveryPhrase => self.keys.replace_recovery(),
            CoreCommand::CancelRecovery => self.keys.cancel_replacing(),
            CoreCommand::UnlockWithPhrase(phrase) => self.unlock_with_phrase(&text(phrase)),
            CoreCommand::CancelPairing => self.keys.cancel_pairing(),
            CoreCommand::ApprovePairing(approval) => {
                self.approve_pairing(approval.id, text(approval.code))
            }
            host @ (CoreCommand::CycleTheme
            | CoreCommand::ChooseSession
            | CoreCommand::CloseSessions
            | CoreCommand::OpenSession(_)
            | CoreCommand::NewSession(_)
            | CoreCommand::UseProfile(_)
            | CoreCommand::NewProfile
            | CoreCommand::SwitchOrganization
            | CoreCommand::ConfirmDiscard
            | CoreCommand::CancelDiscard
            | CoreCommand::StopHosting(_)
            | CoreCommand::Restart
            | CoreCommand::DeleteClientDatabase
            | CoreCommand::Exit
            | CoreCommand::Close
            | CoreCommand::OpenInspector) => return Some(host),
        }
        None
    }

    /// Opens the account `key` names, its organizations to choose from when
    /// `choose_organization`, else the one it last had open.
    pub fn open_account_by_key(&mut self, key: &str, choose_organization: bool) {
        let Some(mut account) = self.account_by_key(key) else {
            return;
        };
        if choose_organization {
            account.last_organization_id = None;
            if let Err(error) = self.store.set_last_organization(&account, None) {
                self.book.error = Some(error.to_string());
            }
        }
        self.switch_account(account);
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
    pub fn choose_account(&mut self) {
        self.signed_in = false;
        if let Err(error) = self.store.clear_active_account() {
            self.book.error = Some(error.to_string());
        }
    }

    pub fn open_add_account(&mut self) {
        self.book.error = None;
        self.add_account_open = true;
        self.add_account_generation += 1;
    }

    pub fn close_add_account(&mut self) {
        self.add_account_open = false;
        self.book.cancel_sign_in();
    }

    /// Signs in or adds the account `form` describes, unless one is being signed in already.
    pub fn submit_account(&mut self, form: AccountForm) {
        if self.book.signing_in().is_none() {
            self.begin_account_request(form, None);
        }
    }

    /// Opens the page signing in waits on in the person's browser.
    pub fn open_login_browser(&mut self) {
        if let Some(browser) = self
            .book
            .signing_in()
            .and_then(|signing_in| signing_in.browser.as_ref())
        {
            self.book.error = platform::open_browser(&browser.url).err();
        }
    }

    /// Gives up signing in, and asks again where an account is signed in afresh.
    pub fn retry_account(&mut self) {
        self.book.cancel_sign_in();
        if self.reauth.is_some() {
            self.begin_reauth_request();
        }
    }

    /// Signs out the account asked to sign in afresh, and stops asking.
    pub fn reauth_log_out(&mut self) {
        if let Some(account) = self.reauth.take().map(|reauth| reauth.account) {
            self.log_out_account(&account);
        }
        self.close_reauth();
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
            .paste(text, &accounts::link_base(&self.server_url));
    }

    /// Opens the share link pasted as `text`.
    pub fn open_share_link(&mut self, text: &str) {
        self.share_links
            .paste(text, &accounts::link_base(&self.server_url));
    }

    /// Leaves the block the leave dialog showed (`shown`), while it is still the one pending
    /// and no leave is being answered.
    pub fn confirm_leave(&mut self, shown: Uuid) {
        if let Some(block) = confirmed_leave(self.leaving, shown)
            && self.leave_answers.is_none()
        {
            let (answers, post) = crate::desk().mailbox(StackState::left);
            be_host_stack::leave(block, move |left| post.send(left));
            self.leave_answers = Some(answers);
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
            self.organization_error = Some(error.to_string());
        }
        self.identity = Some(secret);
        if self.organization.is_none() {
            self.begin_organization_request(OrganizationOperation::Load);
        }
    }

    /// Approves the pairing request `from` with the `code` the other device shows.
    pub fn approve_pairing(&mut self, from: u64, code: String) {
        self.pairing_refused.remove(&from);
        let (answers, post) = crate::desk().mailbox(move |stack: &mut StackState, approved| {
            stack.pairing_approved(from, approved)
        });
        be_host_stack::approve_pairing(from, code, move |approved| post.send(approved));
        self.pairing_answers.insert(from, answers);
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
