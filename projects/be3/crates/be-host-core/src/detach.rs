//! Having the account open, one on a server, go on without it on this device alone
//! (projects/be3/guides/hosting.md, "Detaching"): the person is told first what that means, then all
//! its files are had here, over as many runs as it takes, and only then does a local account take
//! its place.

use be_host_base::host;
use be_host_stack::accounts::{self, Detached, ServerLocation};
use be_host_stack::attach::Local;
use be_host_stack::detach::{self, Going, Outcome};
use be_wasm_stack_api::{LackingRow, Leaves, NotCarried};
use uuid::Uuid;

use crate::{Account, StackState};

/// The account open being detached, until a local one has its files.
pub struct Detaching {
    account: Account,
    /// The local account it becomes, once the person said so, and how far that is.
    to: Option<(Local, Going)>,
    /// Whether the stack is asked what stays, or has the files had.
    asked: Option<host::Mailbox>,
    leaves: Option<Leaves>,
    lacking: Option<Vec<(Uuid, LackingRow)>>,
    /// The files that the person said to go on without, as far as the server lost them.
    without: Vec<Uuid>,
    failed: Option<String>,
}

impl Detaching {
    fn new(account: Account, to: Option<Local>) -> Self {
        Self {
            account,
            to: to.map(|to| (to, Going::default())),
            asked: None,
            leaves: None,
            lacking: None,
            without: Vec::new(),
            failed: None,
        }
    }

    pub(crate) fn is(&self, account: &Account) -> bool {
        self.account.server == account.server && self.account.id == account.id
    }
}

impl StackState {
    /// Goes on detaching the account `of` if an earlier run was at it, or the person opened another
    /// meanwhile.
    pub(crate) fn resume_detaching(&mut self, of: &Account) {
        if (self.detaching.as_ref()).is_some_and(|detaching| detaching.is(of)) {
            return;
        }
        let kept = self.store.detaching().filter(|kept| kept.is_of(of));
        self.detaching = kept.map(|kept| Detaching::new(of.clone(), Some(local(&kept, of))));
    }

    /// An earlier run ended once the local account was kept, before the other was let go of.
    pub(crate) fn finish_detached(&mut self) {
        let Some(kept) = self.store.detaching() else {
            return;
        };
        let mut accounts = self.book.accounts().iter();
        let made = |account: &&Account| {
            account.server == ServerLocation::Local && account.id == kept.local
        };
        let Some(made) = accounts.find(made).cloned() else {
            return;
        };
        let of = (self.book.accounts().iter()).find(|account| kept.is_of(account));
        self.open_detached(made, of.cloned(), kept.identity);
    }

    /// Shows what detaching the account open takes, its own files open alone meanwhile.
    pub fn detach_account(&mut self) {
        if !self.signed_in || self.account.server == ServerLocation::Local {
            return;
        }
        self.detaching = Some(Detaching::new(self.account.clone(), None));
        self.switch_account(self.account.clone());
    }

    /// Has the files of the account open had here, and then a local account take its place.
    pub fn detach(&mut self) {
        let Some(detaching) = &mut self.detaching else {
            return;
        };
        if detaching.to.is_some() || detaching.leaves.is_none() {
            return;
        }
        let (made, identity) = accounts::local_account(detaching.account.name.clone());
        let kept = Detached {
            from: (
                detaching.account.server.key().to_owned(),
                detaching.account.id,
            ),
            local: made.id,
            identity,
        };
        if let Err(error) = self.store.set_detaching(Some(&kept)) {
            detaching.failed = Some(error.to_string());
            return;
        }
        detaching.to = Some((local(&kept, &detaching.account), Going::default()));
    }

    /// Tries again what did not go on, without what the server lost once that is all it lacks.
    pub fn detach_again(&mut self) {
        if let Some(detaching) = &mut self.detaching
            && detaching.asked.is_none()
        {
            detaching.failed = None;
            if let Some(lacking) = detaching.lacking.take()
                && lacking.iter().all(|(_, row)| row.why == NotCarried::Lost)
            {
                let lost = lacking.into_iter().map(|(block, _)| block);
                detaching.without.extend(lost);
            }
            if self.organization.is_none() {
                self.retry_organizations();
            }
        }
    }

    /// Detaches nothing, unless the local account is being given the files already, and opens the
    /// account as it was.
    pub fn cancel_detach(&mut self) {
        let cancels = |detaching: &mut Detaching| {
            (detaching.to.as_ref()).is_none_or(|(_, going)| going.cancel())
        };
        if let Some(detaching) = self.detaching.take_if(cancels) {
            self.forget_detaching();
            self.switch_account(detaching.account);
        }
    }

    fn forget_detaching(&mut self) {
        if let Some(kept) = self.store.detaching() {
            let listed = |account: &Account| {
                account.server == ServerLocation::Local && account.id == kept.local
            };
            if !self.book.accounts().iter().any(listed) {
                self.events.push(crate::StackEvent::GivenUp(kept.local));
            }
        }
        if let Err(error) = self.store.set_detaching(None) {
            self.book.error = Some(error.to_string());
        }
    }

    /// The account being detached is forgotten on this device.
    pub(crate) fn stop_detaching(&mut self, account: &Account) {
        self.detaching.take_if(|detaching| detaching.is(account));
        if (self.store.detaching()).is_some_and(|kept| kept.is_of(account)) {
            self.forget_detaching();
        }
    }

    /// What detaching needs as the block stack of the account open runs: once the server is
    /// reached, what stays looked up, or the files had. What the connection went from goes on as
    /// it is back.
    pub(crate) fn serve_detaching(&mut self) {
        let Some(detaching) = &mut self.detaching else {
            return;
        };
        let waits = detaching.asked.is_some()
            || detaching.failed.is_some()
            || detaching.lacking.is_some()
            || detaching.to.is_none() && detaching.leaves.is_some();
        if waits || !be_host_stack::status().connected {
            return;
        }
        detaching.asked = Some(match &mut detaching.to {
            None => crate::request(detach::look(), StackState::looked),
            Some((to, going)) => {
                *going = Going::default();
                let name = detaching.account.name.clone();
                let without = detaching.without.clone();
                let detached = detach::detach(to.clone(), name, without, going.clone());
                crate::request(detached, StackState::detached)
            }
        });
    }

    fn looked(&mut self, looked: Result<Option<Leaves>, String>) {
        let companies = self.companies(&self.account);
        if let Some(detaching) = &mut self.detaching {
            detaching.asked = None;
            match looked {
                Ok(leaves) => {
                    detaching.leaves = leaves.map(|leaves| Leaves {
                        companies,
                        ..leaves
                    });
                }
                Err(why) => detaching.failed = Some(why),
            }
        }
    }

    fn detached(&mut self, detached: Result<Outcome, String>) {
        let Some(detaching) = &mut self.detaching else {
            return;
        };
        detaching.asked = None;
        match detached {
            Ok(Outcome::Done) => {}
            Ok(Outcome::Lacking(lacking)) => {
                detaching.lacking = Some(lacking);
                return;
            }
            Ok(Outcome::CutOff) => return,
            Err(why) => {
                detaching.failed = Some(why);
                return;
            }
        }
        let Some((to, _)) = &detaching.to else {
            return;
        };
        let made = accounts::SavedAccount {
            id: to.account,
            ..accounts::local_account(to.name.clone()).0
        };
        let (of, identity) = (detaching.account.clone(), to.identity);
        self.open_detached(made, Some(of), identity);
    }

    /// Keeps `made`, a local account that has all the files of `of`, in its place.
    fn open_detached(&mut self, made: Account, of: Option<Account>, identity: [u8; 32]) {
        if let Err(error) = self.book.keep_local(&self.store, &made, identity) {
            if let Some(detaching) = &mut self.detaching {
                detaching.failed = Some(error.to_string());
                // It can be given up again, or tried.
                if let Some((_, going)) = &mut detaching.to {
                    *going = Going::default();
                }
            }
            return;
        }
        self.detaching = None;
        self.switch_account(made);
        if let Some(of) = of {
            self.forget_account(&of);
        }
        self.forget_detaching();
    }

    pub(crate) fn detaching_view(&self) -> Option<be_wasm_stack_api::Detaching> {
        use be_wasm_stack_api::Detaching as Shown;
        let detaching = self.detaching.as_ref()?;
        let status = be_host_stack::status();
        let unlisted = self.organization.is_none()
            && (self.organizations_loaded || self.organizations_load_failed);
        let fetching = match &detaching.to {
            Some((_, going)) if going.giving() => return Some(Shown::Finishing),
            Some((_, going)) => Shown::Fetching(going.fetched()),
            None => Shown::Looking,
        };
        Some(match (&detaching.lacking, &detaching.failed) {
            (Some(lacking), _) => {
                Shown::Lacking(lacking.iter().map(|(_, row)| row.clone()).collect())
            }
            (None, Some(why)) => Shown::Failed(why.clone()),
            (None, None) if unlisted => match &self.organization_error {
                Some(error) => Shown::Failed(error.why.clone()),
                None => Shown::Offline,
            },
            (None, None) => match (&detaching.leaves, be_host_stack::failed()) {
                (Some(leaves), _) if detaching.to.is_none() => Shown::Asks(leaves.clone()),
                (_, Some(failed)) if failed.tries.is_none() => Shown::Failed(failed.detail),
                _ if status.connected || status.connecting || !status.running => fetching,
                _ => Shown::Offline,
            },
        })
    }
}

fn local(kept: &Detached, of: &Account) -> Local {
    Local {
        account: kept.local,
        identity: kept.identity,
        name: of.name.clone(),
    }
}
