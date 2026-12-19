//! The secrets a root asks the block stack to make (`be3:root`'s `make-secret`): an
//! invitation's or a contact's link, an agent's credentials, a pairing code, the recovery phrase.
//! Each is handed over once made and then let go of here, since the root holds it while it
//! shows it.

use be_wasm_password::Password;
use be_wasm_stack_api::{AgentCredentials, CoreSecret, SecretCommand};
use uuid::Uuid;

use crate::StackState;

/// The `make-secret` requests a root made that are not answered yet.
#[derive(Default)]
pub struct Secrets {
    making: Vec<(u64, Making)>,
    /// Requests that cannot start yet: an agent asked for while another of the organization's
    /// requests is in flight (listing the agents), which the stack's state would drop.
    deferred: Vec<(u64, SecretCommand)>,
}

/// A secret being made for a root, which it is handed once made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Making {
    Invite,
    ContactLink,
    Agent,
    PairingCode,
}

impl Secrets {
    /// How many secrets are being made, and how many wait to start.
    pub fn waiting(&self) -> (usize, usize) {
        (self.making.len(), self.deferred.len())
    }

    /// Starts making the secrets `asked` for, answering at once through `answer` those that
    /// need no making (or cannot be made), and deferring an agent while the organization's
    /// last request is in flight.
    pub fn ask(
        &mut self,
        stack: &mut StackState,
        asked: Vec<(u64, SecretCommand)>,
        mut answer: impl FnMut(u64, Option<CoreSecret>) -> bool,
    ) {
        let asked = std::mem::take(&mut self.deferred).into_iter().chain(asked);
        for (id, command) in asked {
            if matches!(command, SecretCommand::CreateAgent(_))
                && stack.pending_organization_request.is_some()
            {
                self.deferred.push((id, command));
                continue;
            }
            match self.start(stack, command) {
                Ok(making) => self.making.push((id, making)),
                Err(secret) => {
                    answer(id, secret);
                }
            }
        }
    }

    /// Answers each secret being made that is made by now, keeping the rest.
    pub fn answer_made(
        &mut self,
        stack: &mut StackState,
        answer: &mut impl FnMut(u64, Option<CoreSecret>) -> bool,
    ) {
        let mut waiting = Vec::new();
        for (id, making) in std::mem::take(&mut self.making) {
            // The agent being made, by its account, once it is.
            let agent = match making {
                Making::Agent => stack.agent_created.as_ref().map(|(account, _)| *account),
                _ => None,
            };
            match made(stack, making) {
                Some(secret) => {
                    // An agent's credentials cannot be had again: one nobody waits for any more
                    // is removed, as the root's `make-secret` says.
                    if !answer(id, secret)
                        && let Some(account) = agent
                    {
                        stack.remove_agent(account);
                    }
                }
                None => waiting.push((id, making)),
            }
        }
        self.making = waiting;
    }

    /// Starts making the secret `command` asks for: what it is making, or at once the secret,
    /// or none if it cannot be made.
    fn start(
        &self,
        stack: &mut StackState,
        command: SecretCommand,
    ) -> Result<Making, Option<CoreSecret>> {
        let making = match command {
            SecretCommand::InvitationLink(id) => {
                let link = stack.invitations.link_of(Uuid::from_bytes(id));
                return Err(link.map(|link| CoreSecret::Link(Password::from(link))));
            }
            SecretCommand::RecoveryPhrase => {
                let words = stack.keys.recovery_view().words;
                return Err((!words.is_empty())
                    .then(|| CoreSecret::Phrase(Password::from(words.join(" ")))));
            }
            SecretCommand::InviteMember => {
                stack.invite_member();
                Making::Invite
            }
            SecretCommand::ContactLink => {
                stack.contacts.new_link();
                Making::ContactLink
            }
            SecretCommand::CreateAgent(name) => {
                stack.agent_created = None;
                stack.create_agent(name);
                Making::Agent
            }
            SecretCommand::PairingCode => {
                stack.start_pairing();
                Making::PairingCode
            }
        };
        // Making one can fail at once, before anything waits on it.
        match made(stack, making) {
            Some(secret) => Err(secret),
            None => Ok(making),
        }
    }
}

/// The secret `making`, once made or failed, which the stack then lets go of: none while it is
/// still being made.
fn made(stack: &mut StackState, making: Making) -> Option<Option<CoreSecret>> {
    let link = |made: Result<String, String>| made.ok().map(|link| CoreSecret::Link(link.into()));
    match making {
        Making::Invite => {
            let made = stack.invitations.made()?;
            stack.invitations.close_invite();
            Some(link(made))
        }
        Making::ContactLink => {
            let made = stack.contacts.made()?;
            stack.contacts.forget_link();
            Some(link(made))
        }
        Making::Agent => {
            if let Some((_, created)) = stack.agent_created.take() {
                return Some(Some(CoreSecret::Agent(AgentCredentials {
                    name: created.name.clone(),
                    bundle: Password::from(created.bundle(false)),
                    proxy_bundle: Password::from(created.bundle(true)),
                    proxy_header: Password::from(format!("Bearer {}", created.token)),
                })));
            }
            // Making it failed, why in the agents' error.
            stack.pending_organization_request.is_none().then_some(None)
        }
        Making::PairingCode => {
            let unlock = stack.keys.unlock_view(&stack.account.name);
            match (unlock.code, unlock.error) {
                (Some(code), _) => Some(Some(CoreSecret::Code(Password::from(code)))),
                (None, Some(_)) => Some(None),
                (None, None) => None,
            }
        }
    }
}
