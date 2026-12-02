//! The block stack's state as the stack's instance serves it (be-host-stack's
//! `instance::Core`): `core`, `ask-core` and `make-secret` answered from a `StackState` over the
//! accounts in the directory the instance was granted, as be-host answers a root from its own.

use std::path::Path;

use be_host_base::host_state::{ACCOUNTS_FILE, AccountStore};
use be_host_stack::instance::{Answer, Core};
use be_wasm_root_api::{CoreCommand, CoreView, SecretCommand};
use uuid::Uuid;

use crate::secrets::Secrets;
use crate::{StackEvent, StackState, workspaces};

/// The stack's state the instance serves, and the secrets a root asked it for.
pub struct InstanceCore {
    stack: StackState,
    secrets: Secrets,
    client: Uuid,
    /// The pages the stack's state asked to open, until the instance takes them (`pages`).
    pages: Vec<String>,
}

impl InstanceCore {
    /// Opens the accounts kept in `data` (`accounts.sqlite3`), and the organizations each last
    /// listed (the refs database there).
    pub fn open(data: &str) -> Result<Box<dyn Core>, String> {
        let data = Path::new(data);
        let store =
            AccountStore::open(data.join(ACCOUNTS_FILE)).map_err(|error| error.to_string())?;
        let client = store.client_id().map_err(|error| error.to_string())?;
        let mut stack = StackState::open(store)?;
        stack.workspaces = workspaces::WorkspaceCache::open(data, stack.book.accounts());
        Ok(Box::new(Self {
            stack,
            secrets: Secrets::default(),
            client,
            pages: Vec::new(),
        }))
    }

    /// Does what the stack's state asked of its host since it was last heard, as far as an
    /// instance can: the rest is the root's.
    fn hear(&mut self) {
        for event in std::mem::take(&mut self.stack.events) {
            match event {
                // Signed out with no push registration to turn off: the instance has none
                // until it receives pushes itself (plans/host_as_platform_adapter.md, 5i).
                StackEvent::SignedOut {
                    url,
                    token,
                    last: _,
                } => {
                    be_host_base::platform::spawn_request(async move {
                        let _ = be_host_stack::accounts::logout(url, token, None).await;
                    });
                }
                // The root opens it, through its host's `open-page`.
                StackEvent::SignInPage(page) => self.pages.push(page),
                // The root starts and stops the stack for an organization (`start`, `stop`) and
                // keeps what it held for one (plans/host_as_platform_adapter.md, 5g): the
                // instance has none of these to let go of.
                StackEvent::OrganizationOpened
                | StackEvent::AccountSwitched
                | StackEvent::LocalAccountAdded => {}
            }
        }
    }
}

impl Core for InstanceCore {
    fn view(&self) -> CoreView {
        self.stack.core_view()
    }

    fn ask(&mut self, command: CoreCommand) {
        self.stack.core_command(command);
        self.hear();
    }

    fn make_secret(&mut self, id: u64, command: SecretCommand, answer: &mut Answer<'_>) {
        self.secrets
            .ask(&mut self.stack, vec![(id, command)], &mut *answer);
        self.hear();
    }

    fn step(&mut self, answer: &mut Answer<'_>) {
        crate::desk().deliver(&mut self.stack);
        self.secrets.answer_made(&mut self.stack, &mut &mut *answer);
        // An agent deferred until the organization's last request was answered.
        self.secrets.ask(&mut self.stack, Vec::new(), &mut *answer);
        self.hear();
    }

    fn client(&self) -> Result<Uuid, String> {
        Ok(self.client)
    }

    fn pages(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pages)
    }

    fn dismiss_notice(&mut self, id: u64) {
        if let Some(account) = be_host_base::notices::dismiss(id) {
            let dismissing = be_host_stack::accounts::dismiss_account_notice(
                self.stack.server_url.clone(),
                self.stack.account.token.clone(),
                account,
            );
            be_host_base::platform::spawn_request(async move {
                let _ = dismissing.await;
            });
        }
    }
}
