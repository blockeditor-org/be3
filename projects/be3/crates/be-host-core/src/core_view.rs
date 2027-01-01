//! The block stack as a root is shown it (`be3:stack`'s `core-view`), all from the stack's
//! state: a host shows its own parts beside it (`be3:root`'s `host-view`).

use be_block::SettingsContent;
use be_block_content::BlockContent;
use be_block_protocol::{InvitationState, OrganizationKind};
use be_host_stack::Status;
use be_host_stack::accounts::SavedAccount;
pub use be_wasm_stack_api::CoreWait;
use be_wasm_stack_api::Invitation;
use be_wasm_stack_api::{
    AgentRow, AgentsArea, CoreView, DefaultServer, GatewayToken, Leaving, NotOpened, OpenableBlock,
    Opening, OpeningFailure, OpeningWork, OrganizationRow, OrganizationsArea, OrganizationsListed,
    PairingRequest, ProfileRow, Reauthenticating, RecoveryArea, SessionKind, SessionRow,
    SessionsArea, UnlockArea, UnsentEdit,
};
use uuid::Uuid;

use crate::{Arriving, Joining, StackState};

impl StackState {
    /// What the stack waits for the person to do: none once an organization is open and
    /// unlocked. A host adds its own waits (its failure, choosing a session).
    pub fn waits_for(&self) -> Option<CoreWait> {
        match (self.signed_in, &self.organization) {
            (false, _) => Some(CoreWait::Account),
            (true, _)
                if self.keys.needs_recovery() && self.phrase_unseen() && !self.keys.failed() =>
            {
                Some(CoreWait::Arriving)
            }
            (true, _) if self.keys.replacing() || self.keys.needs_recovery() => {
                Some(CoreWait::Recovery)
            }
            (true, _) if self.keys.needs_unlock(self.identity) => Some(CoreWait::Unlock),
            (true, None) if self.arrives() => Some(CoreWait::Arriving),
            (true, None) if self.attaching.is_some() => Some(CoreWait::Attach),
            (true, None) if self.detaching.is_some() => Some(CoreWait::Detach),
            (true, None) => Some(CoreWait::Organization),
            (true, Some(_)) if self.identity.is_none() => Some(CoreWait::Unlock),
            (true, Some(_)) if self.attaching.is_some() => Some(CoreWait::Attach),
            (true, Some(_)) if self.detaching.is_some() => Some(CoreWait::Detach),
            (true, Some(_)) => None,
        }
    }

    /// Whether the server is still to say what the account just opened holds, with nothing in the
    /// way of asking it.
    fn arrives(&self) -> bool {
        self.arriving != Arriving::No
            && !self.organizations_loaded
            && !self.organizations_load_failed
            && self.reauth.is_none()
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

impl StackState {
    /// What the session of the organization open still waits for, or why it does not open: what
    /// failed to open here or to reach the server, or settings that do not read; else the work the
    /// stack is at. None while a session shows, or the person is asked for something.
    pub(crate) fn opening(&self) -> Option<Opening> {
        if self.showing.is_some() || self.choosing_session || self.waits_for().is_some() {
            return None;
        }
        let status = be_host_stack::status();
        let settings = self.root_settings.find();
        // With a session to show, one that doesn't open holds nothing up.
        let awaited = (self.root_settings.awaited()).filter(|_| self.awaited.is_none());
        let unopened = awaited.and_then(be_host_stack::unopened);
        // Offline, what this device holds opens all the same: it fails only for what it lacks.
        let lacks = !status.connected
            && match settings {
                // The session they name is one this device doesn't know.
                Some(_) if self.awaited.is_some() => true,
                Some(settings) => be_host_stack::out_of_reach(awaited.unwrap_or(settings)),
                None => !be_host_stack::ready(be_host_stack::Query::Roots),
            };
        let failed = be_host_stack::failed().filter(|failed| failed.tries.is_none() || lacks);
        if let Some(unopened) = unopened {
            return Some(Opening::Failed(OpeningFailure {
                why: NotOpened::Settings,
                detail: unopened.told,
                tries: None,
            }));
        }
        if let Some(failed) = failed {
            return Some(Opening::Failed(failed));
        }
        if let Some(detail) = self
            .never_comes(settings)
            .filter(|_| status.connected || status.local)
        {
            return Some(Opening::Failed(OpeningFailure {
                why: NotOpened::Other,
                detail,
                tries: None,
            }));
        }
        Some(Opening::UnderWay(match status {
            Status { running: false, .. } => OpeningWork::Starting,
            Status {
                connecting: true,
                local: false,
                ..
            } => OpeningWork::Connecting,
            _ => OpeningWork::ReadingSettings,
        }))
    }

    /// Why the session waits for what a connected server, or a local account's device, does not
    /// give: the blocks at the root it refused to list or cannot all read, or the `settings` or
    /// the session, as the settings name it or this device made it.
    fn never_comes(&self, settings: Option<Uuid>) -> Option<String> {
        let made = settings.into_iter().chain(self.awaited);
        be_host_stack::failure(be_host_stack::Query::Roots)
            .filter(|_| settings.is_none())
            .or_else(|| be_host_stack::failure(be_host_stack::Query::Block(self.awaited?)))
            .or_else(|| made.into_iter().find_map(be_host_stack::refused_to_make))
    }

    /// The block stack as a root is shown it (`be3:stack`'s `core-view`).
    pub fn core_view(&self) -> CoreView {
        let waits_for = self.waits_for();
        let organization = self.organization.as_ref();
        // Listed with their companies while the root shows the accounts or the organizations.
        let listed = matches!(waits_for, Some(CoreWait::Account | CoreWait::Organization));
        let settings = self.showing.and_then(|_| self.root_settings.find());
        CoreView {
            generation: 0,
            settings: settings.map(|block| OpenableBlock {
                block,
                block_type: SettingsContent::CONTENT_TYPE,
                name: "Settings".to_owned(),
                contents: false,
            }),
            unsent: be_host_stack::unsent()
                .into_iter()
                .map(|unsent| UnsentEdit {
                    block: unsent.block,
                    name: unsent.name,
                    offerable: unsent.offerable,
                    aside: unsent.aside.map(be_host_stack::set_aside),
                    kept_edits: u32::try_from(unsent.kept_edits).unwrap_or(u32::MAX),
                    entries: u32::try_from(unsent.entries).unwrap_or(u32::MAX),
                    made_in: u32::try_from(unsent.made_in).unwrap_or(u32::MAX),
                })
                .collect(),
            waits_for,
            opening: self.opening(),
            accounts: self.account_rows(listed),
            attaching: self.attaching_view(),
            detaching: self.detaching_view(),
            signing_in: self.book.signing_in_view(),
            account_error: self.book.error.clone(),
            sign_in_failed: self.book.sign_in_failed.clone(),
            organizations: OrganizationsArea {
                listed: match (self.organizations_loaded, self.organizations_load_failed) {
                    (true, _) => OrganizationsListed::Loaded(
                        self.organizations
                            .iter()
                            .map(|organization| OrganizationRow {
                                id: organization.id,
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
                busy: self.signing_in_again(),
                error: reauth.error.clone(),
                gateway: reauth
                    .gateway
                    .then(|| match self.store.gateway(&reauth.account.server) {
                        Some(_) => GatewayToken::Refused,
                        None => GatewayToken::Missing,
                    }),
            }),
            invitations: self.invitations.root_area(),
            members: self.members.root_area(self.account.id),
            agents: AgentsArea {
                listed: self.agents_open && self.pending_organization_request.is_none(),
                agents: self
                    .agents
                    .iter()
                    .map(|agent| AgentRow {
                        account: agent.account,
                        name: agent.name.clone(),
                    })
                    .collect(),
                busy: self.agents_open && self.pending_organization_request.is_some(),
                error: self
                    .agents_open
                    .then(|| {
                        self.organization_error
                            .as_ref()
                            .map(|error| error.why.clone())
                    })
                    .flatten(),
            },
            waiting_link: self.waiting_link(),
            link_error: self.link_error(),
            contacts: self.contacts.root_area(),
            share_links: self.share_links.root_area(),
            leaving: self.leaving.map(|block| {
                let (name, within) = named_block(block);
                Leaving {
                    block,
                    name,
                    within,
                    busy: self.leave_answers.is_some(),
                    refused: self.leave_refused.clone(),
                }
            }),
            recovery: {
                let recovery = self.keys.recovery_view();
                RecoveryArea {
                    words: u32::try_from(recovery.words).unwrap_or(u32::MAX),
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
            local: self.account.server == be_host_stack::accounts::ServerLocation::Local,
            administrator: organization.is_some_and(|organization| {
                organization.kind == OrganizationKind::Company
                    && organization.role == be_block_protocol::OrganizationRole::Administrator
            }),
            escrow_warning: be_host_stack::escrow_warning(),
            clock_ahead: be_host_stack::clock_ahead().and_then(|ahead| u64::try_from(ahead).ok()),
            default_server: be_host_stack::accounts::default_server().map(|server| DefaultServer {
                name: server.name,
                url: server.api_url,
            }),
            choosing_session: self.choosing_session,
            sessions: SessionsArea {
                loaded: self.root_settings.loaded(),
                sessions: self
                    .root_settings
                    .sessions(self.client, true)
                    .into_iter()
                    .map(|session| SessionRow {
                        id: session.id,
                        name: session.name,
                        session_type: session.editor,
                        current: session.current,
                    })
                    .collect(),
                session_kinds: crate::root_settings::SESSION_TYPES
                    .iter()
                    .map(|(id, name)| SessionKind {
                        id: *id,
                        name: (*name).to_owned(),
                    })
                    .collect(),
                session_type: self.root_settings.shell(),
                profiles: self
                    .root_settings
                    .profiles(self.client)
                    .into_iter()
                    .map(|profile| ProfileRow {
                        id: profile.id,
                        name: profile.name,
                        current: profile.current,
                    })
                    .collect(),
            },
            showing: self.showing,
            // Kept by whoever runs the host components (the stack's instance's editors), not
            // this state, as is whether it is connected.
            hosting: Vec::new(),
            connected: false,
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
        let organization = match organization.is_empty() {
            true => "an organization".to_owned(),
            false => organization,
        };
        let problem = match (self.ended(), &self.refused) {
            (Some(ended), _) => Some(ended),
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

    /// Why nobody can take the invitation any more, once it was read.
    fn ended(&self) -> Option<String> {
        let ended = match self.preview.as_ref()?.state {
            InvitationState::Accepted => "This invitation was already used.",
            InvitationState::Expired => "This invitation expired.",
            InvitationState::Revoked => "This invitation was revoked.",
            InvitationState::Waiting | InvitationState::Opened => return None,
        };
        Some(format!("{ended} Ask whoever invited you for a new link."))
    }

    /// Why the link opens nothing, whoever signs in: its invitation ended, or its server knows of
    /// none.
    pub fn dead(&self) -> Option<String> {
        let refused = self.unread.as_ref().filter(|error| !error.passing);
        self.ended()
            .or_else(|| refused.map(|error| error.message.clone()))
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
