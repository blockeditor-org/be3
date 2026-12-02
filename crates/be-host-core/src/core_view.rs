//! The block stack as a root is shown it (`be3:stack`'s `core-view`): what only the stack's
//! state knows, which a host adds its own parts to (its sessions and profiles, a discard it asks
//! about, its failure, the blocks it hosts, the block it shows, its About and whether it closes).

use be_block_protocol::{InvitationState, OrganizationKind};
use be_host_base::host_state::SavedAccount;
pub use be_wasm_root_api::CoreWait;
use be_wasm_root_api::Invitation;
#[cfg(not(target_os = "android"))]
use be_wasm_root_api::{
    AgentRow, AgentsArea, CoreView, DefaultServer, Leaving, OrganizationRow, OrganizationsArea,
    OrganizationsListed, PairingRequest, Reauthenticating, RecoveryArea, Refusal, SetAside,
    UnlockArea, UnsentEdit,
};
use uuid::Uuid;

use crate::{Joining, StackState};

impl StackState {
    /// Which of the core's screens the person waits on, given whether the host failed and
    /// whether the person is choosing a session: none once an organization is open and
    /// unlocked.
    pub fn waits_for(&self, failed: bool, choosing_session: bool) -> Option<CoreWait> {
        match (failed, self.signed_in, &self.organization) {
            (true, _, _) => Some(CoreWait::Failure),
            (false, false, _) => Some(CoreWait::Account),
            (false, true, _) if self.keys.replacing() || self.keys.needs_recovery() => {
                Some(CoreWait::Recovery)
            }
            (false, true, _) if self.keys.needs_unlock(self.identity) => Some(CoreWait::Unlock),
            (false, true, None) => Some(CoreWait::Organization),
            (false, true, Some(_)) if self.identity.is_none() => Some(CoreWait::Unlock),
            (false, true, Some(_)) if choosing_session => Some(CoreWait::Session),
            (false, true, Some(_)) => None,
        }
    }

    /// The companies `account` belongs to, by name, as the device last listed them.
    pub fn companies(&self, account: &SavedAccount) -> Vec<String> {
        self.workspaces
            .workspaces(&account.server.url(), account.id)
            .into_iter()
            .filter(|organization| organization.kind == OrganizationKind::Company)
            .map(|organization| organization.name)
            .collect()
    }
}

#[cfg(not(target_os = "android"))]
impl StackState {
    /// The block stack as a root is shown it, waiting on `waits_for`: what the stack knows, with
    /// the host's own parts left for it to fill.
    pub fn core_view(&self, waits_for: Option<CoreWait>) -> CoreView {
        let organization = self.organization.as_ref();
        // Listed with their companies while the root shows the accounts or the organizations.
        let listed = matches!(waits_for, Some(CoreWait::Account | CoreWait::Organization));
        CoreView {
            generation: 0,
            unsent: be_host_stack::unsent()
                .into_iter()
                .map(|unsent| UnsentEdit {
                    block: unsent.block.into_bytes(),
                    name: unsent.name,
                    offerable: unsent.offerable,
                    aside: unsent.aside.map(set_aside),
                    kept_edits: u32::try_from(unsent.kept_edits).unwrap_or(u32::MAX),
                })
                .collect(),
            waits_for,
            accounts: self.book.rows(
                self.signed_in.then_some(&self.account),
                |account| match listed {
                    true => self.companies(account),
                    false => Vec::new(),
                },
            ),
            signing_in: self.book.signing_in_view(),
            account_error: self.book.error.clone(),
            organizations: OrganizationsArea {
                listed: match (self.organizations_loaded, self.organizations_load_failed) {
                    (true, _) => OrganizationsListed::Loaded(
                        self.organizations
                            .iter()
                            .map(|organization| OrganizationRow {
                                id: organization.id.into_bytes(),
                                name: organization.name.clone(),
                            })
                            .collect(),
                    ),
                    (false, true) => OrganizationsListed::Failed,
                    (false, false) => OrganizationsListed::Loading,
                },
                joining: self.joining.as_ref().and_then(Joining::invitation),
                busy: self.pending_organization_request.is_some(),
                error: self.organization_error.clone(),
            },
            reauthenticating: self.reauth.as_ref().map(|reauth| Reauthenticating {
                key: be_host_stack::accounts::account_key(&reauth.account),
                name: reauth.account.name.clone(),
                busy: self.book.signing_in().is_some(),
                error: reauth.error.clone(),
            }),
            invitations: self.invitations.root_area(),
            members: self.members.root_area(self.account.id),
            agents: AgentsArea {
                listed: self.agents_open && self.pending_organization_request.is_none(),
                agents: self
                    .agents
                    .iter()
                    .map(|agent| AgentRow {
                        account: agent.account.into_bytes(),
                        name: agent.name.clone(),
                    })
                    .collect(),
                busy: self.agents_open && self.pending_organization_request.is_some(),
                error: self
                    .agents_open
                    .then(|| self.organization_error.clone())
                    .flatten(),
            },
            contacts: self.contacts.root_area(),
            share_links: self.share_links.root_area(),
            leaving: self.leaving.map(|block| {
                let (name, within) = named_block(block);
                Leaving {
                    block: block.into_bytes(),
                    name,
                    within,
                    busy: self.leave_answers.is_some(),
                    refused: self.leave_refused.clone(),
                }
            }),
            recovery: {
                let recovery = self.keys.recovery_view();
                RecoveryArea {
                    words: u32::try_from(recovery.words.len()).unwrap_or(u32::MAX),
                    // The stack counts the words from 0; the root, as the person does, from 1.
                    checked: recovery
                        .checked
                        .iter()
                        .map(|position| u32::try_from(position + 1).unwrap_or(u32::MAX))
                        .collect(),
                    replacing: recovery.replacing,
                    busy: recovery.busy,
                    error: recovery.error.clone(),
                }
            },
            unlock: {
                let unlock = self.keys.unlock_view(&self.account.name);
                UnlockArea {
                    account: unlock.account.clone(),
                    pairing: unlock.code.is_some(),
                    error: unlock.error.clone(),
                }
            },
            // Pairing requests show while an organization is open.
            pairing: match waits_for {
                None => be_host_stack::pairing_requests()
                    .into_iter()
                    .map(|request| PairingRequest {
                        id: request.from,
                        device: request.device,
                        refused: self.pairing_refused.get(&request.from).cloned(),
                    })
                    .collect(),
                Some(_) => Vec::new(),
            },
            organization: organization.map(|organization| organization.name.clone()),
            company: organization
                .is_some_and(|organization| organization.kind == OrganizationKind::Company),
            local: self.account.server == be_host_base::host_state::ServerLocation::Local,
            administrator: organization.is_some_and(|organization| {
                organization.kind == OrganizationKind::Company
                    && organization.role == be_block_protocol::OrganizationRole::Administrator
            }),
            escrow_warning: be_host_stack::escrow_warning(),
            default_server: be_host_base::platform::default_account_server().map(|server| {
                DefaultServer {
                    name: server.name,
                    url: server.api_url,
                    gateway_required: server.gateway_required,
                }
            }),
            ..CoreView::default()
        }
    }
}

impl Joining {
    /// The invite link being opened as it shows: whose it is and into what, and whether the
    /// account signed in can join it, or why not; none until it was read.
    pub fn invitation(&self) -> Option<Invitation> {
        let (organization, inviter) = match (&self.invitation, &self.preview) {
            (Some(invited), _) => (invited.organization_name.clone(), invited.inviter.clone()),
            (None, Some(preview)) => (preview.organization_name.clone(), preview.inviter.clone()),
            (None, None) => return None,
        };
        // An ended invitation names neither.
        let (organization, inviter) = match organization.is_empty() {
            true => ("an organization".to_owned(), "Someone".to_owned()),
            false => (organization, inviter),
        };
        let ended = match self.preview.as_ref().map(|preview| preview.state) {
            Some(InvitationState::Accepted) => Some("This invitation was already used."),
            Some(InvitationState::Expired) => Some("This invitation expired."),
            Some(InvitationState::Revoked) => Some("This invitation was revoked."),
            _ => None,
        };
        let problem = match (ended, &self.refused) {
            (Some(ended), _) => Some(format!("{ended} Ask whoever invited you for a new link.")),
            (None, Some(refused)) => Some(format!(
                "{} Sign in with another account to accept it.",
                sentence(refused)
            )),
            (None, None) => None,
        };
        Some(Invitation {
            organization,
            inviter,
            can_join: self.invitation.is_some() && problem.is_none(),
            problem,
        })
    }
}

/// A block's name, and the name of the block it is in: what leaving it names.
pub fn named_block(block: Uuid) -> (String, Option<String>) {
    let node = be_host_stack::node(block);
    let name = node
        .as_ref()
        .and_then(|node| node.metadata.name())
        .unwrap_or_else(|| "Untitled".to_owned());
    let within = node
        .and_then(|node| node.parent?.block())
        .and_then(be_host_stack::node)
        .and_then(|parent| parent.metadata.name());
    (name, within)
}

/// A refusal as a sentence: capitalized, with a full stop.
fn sentence(text: &str) -> String {
    let mut characters = text.trim().chars();
    let Some(first) = characters.next() else {
        return String::new();
    };
    let mut sentence: String = first.to_uppercase().chain(characters).collect();
    if !sentence.ends_with('.') {
        sentence.push('.');
    }
    sentence
}

/// Why a block's changes were set aside, as the root words it.
#[cfg(not(target_os = "android"))]
fn set_aside(aside: be_block_client::Aside) -> SetAside {
    use be_block_protocol::ErrorCode;
    match aside {
        be_block_client::Aside::Refused(code) => SetAside::Refused(match code {
            ErrorCode::OverQuota => Refusal::OverQuota,
            ErrorCode::InvalidRequest => Refusal::Invalid,
            ErrorCode::PolicyRefused => Refusal::Policy,
            ErrorCode::PermissionDenied | ErrorCode::BlockNotFound => Refusal::NotPermitted,
            _ => Refusal::Unexplained,
        }),
        be_block_client::Aside::KeyOutdated => SetAside::KeyOutdated,
        be_block_client::Aside::Withheld => SetAside::Withheld,
        be_block_client::Aside::Misplaced => SetAside::Misplaced,
    }
}
