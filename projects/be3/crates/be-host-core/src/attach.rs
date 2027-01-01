//! Attaching a local account of this device to one on a server (projects/be3/guides/hosting.md,
//! "Attaching"): the person chooses that account on the account pages, sees what is added before
//! anything else of it, and the local account goes once all of it is there.

use be_host_base::{host, notices};
use be_host_stack::accounts::{Attached, ServerLocation};
use be_host_stack::attach::{self, Compared, Left, Local};
use be_wasm_stack_api::{AttachedTo, Comparing};
use uuid::Uuid;

use crate::{Account, StackState};

/// An account being attached, until the person says whether its files are added.
pub struct Attaching {
    account: Account,
    local: Local,
    /// Whether the two are being compared, or its files added.
    asked: Option<host::Mailbox>,
    /// The edits kept back, as the two were compared: one sent or discarded since says anew what
    /// is left to add.
    unsent: usize,
    compared: Option<Result<Compared, String>>,
    adding: bool,
    error: Option<String>,
}

/// Letting go of a local account whose files were added.
#[derive(Default)]
pub enum Finishing {
    #[default]
    Due,
    Asked {
        _answer: host::Mailbox,
    },
    /// Not all was sent: asked about again as the stack tells of a change.
    Sending,
    /// Not before it connects again.
    Failed,
}

impl StackState {
    /// The local account `id` as its stack would run.
    fn local(&self, id: Uuid) -> Option<(Account, Local)> {
        let accounts = self.book.accounts().iter();
        let account = accounts
            .filter(|account| account.server == ServerLocation::Local)
            .find(|account| account.id == id)?
            .clone();
        let identity = self.store.identity(&account).ok()??;
        let local = Local {
            account: account.id,
            identity,
            name: account.name.clone(),
        };
        Some((account, local))
    }

    /// Goes on attaching the account an earlier run was at.
    pub(crate) fn resume_attaching(&mut self) {
        let kept = self.store.attaching().ok().flatten();
        self.attaching = kept.and_then(|id| self.local(id)).map(Attaching::new);
    }

    /// Leaves the account open, a local one, for the one to attach it to.
    pub fn attach_account(&mut self) {
        if !self.signed_in || self.account.server != ServerLocation::Local {
            return;
        }
        // Closed first: a stop in between leaves it an account like any other.
        self.choose_account();
        if let Err(error) = self.store.set_attaching(Some(self.account.id)) {
            notices::report(format!("The account could not be attached: {error}"));
            self.switch_account(self.account.clone());
            return;
        }
        self.resume_attaching();
    }

    /// Attaches nothing, and opens the local account again.
    pub fn cancel_attach(&mut self) {
        if let Some(attaching) = self.attaching.as_ref().filter(|it| !it.adding) {
            let account = attaching.account.clone();
            self.book.cancel_sign_in(&self.store);
            self.switch_account(account);
        }
    }

    /// The local account being attached is the one opened, or gone.
    pub(crate) fn stop_attaching(&mut self) {
        if self.attaching.take().is_some()
            && let Err(error) = self.store.set_attaching(None)
        {
            self.book.error = Some(error.to_string());
        }
    }

    pub fn compare_again(&mut self) {
        if let Some(attaching) = &mut self.attaching
            && attaching.asked.is_none()
        {
            attaching.compared = None;
            attaching.error = None;
            if self.organization.is_none() {
                self.retry_organizations();
            }
        }
    }

    /// Adds the files of the account being attached, as they were shown.
    pub fn add_attached(&mut self) {
        let Some(attaching) = &mut self.attaching else {
            return;
        };
        if let (Some(Ok(compared)), None) = (&attaching.compared, &attaching.asked) {
            let added = attach::add(attaching.local.clone(), compared);
            attaching.error = None;
            attaching.adding = true;
            attaching.asked = Some(crate::request(added, StackState::added));
        }
    }

    fn added(&mut self, added: Result<bool, String>) {
        let Some(attaching) = &mut self.attaching else {
            return;
        };
        attaching.asked = None;
        attaching.adding = false;
        let stays = match (added, &attaching.compared) {
            (Ok(true), Some(Ok(compared))) => compared.shown.rows.iter().any(|row| row.stays()),
            (Ok(_), _) => {
                attaching.compared = None;
                attaching.error = Some("Something changed meanwhile. Look again.".to_owned());
                return;
            }
            (Err(why), _) => {
                attaching.error = Some(why);
                return;
            }
        };
        let attached = Attached {
            local: attaching.local.account,
            to: (self.account.server.key().to_owned(), self.account.id),
            stays,
        };
        self.keep_attached(|kept| {
            kept.retain(|kept| kept.local != attached.local);
            kept.push(attached);
        });
        self.stop_attaching();
        self.finishing = Finishing::Due;
        // It starts again with what was added.
        self.stop();
    }

    pub(crate) fn keep_attached(&mut self, change: impl FnOnce(&mut Vec<Attached>)) {
        let mut attached = self.store.attached();
        change(&mut attached);
        if let Err(error) = self.store.set_attached(&attached) {
            self.book.error = Some(error.to_string());
        }
    }

    /// What attaching needs as the block stack of the account open runs: the two accounts compared
    /// once the server is reached, or, attached, the local one let go of once all is sent. `changed`
    /// is whether the stack told of a change since the last step.
    pub(crate) fn serve_attaching(&mut self, changed: bool) {
        let status = be_host_stack::status();
        if let Some(attaching) = &mut self.attaching {
            if attaching.asked.is_none() && attaching.unsent != status.unsent {
                attaching.unsent = status.unsent;
                attaching.compared = None;
            }
            if status.connected && attaching.compared.is_none() && attaching.asked.is_none() {
                let compared = attach::compare(attaching.local.clone());
                attaching.asked = Some(crate::request(compared, StackState::compared));
            }
            return;
        }
        let again = match self.finishing {
            Finishing::Sending => changed,
            Finishing::Failed => !status.connected,
            Finishing::Due | Finishing::Asked { .. } => false,
        };
        if again {
            self.finishing = Finishing::Due;
        }
        // They wait to be sent in the organization they were added in (`goes_on_in`).
        let personal = (self.organization.as_ref()).is_some_and(|organization| {
            organization.kind == be_block_protocol::OrganizationKind::Personal
        });
        if !personal || !status.connected || status.waiting > 0 || status.syncing {
            return;
        }
        let open = |attached: &Attached| {
            !attached.stays
                && attached.to.0 == self.account.server.key()
                && attached.to.1 == self.account.id
        };
        if matches!(self.finishing, Finishing::Due)
            && let Some(attached) = self.store.attached().into_iter().find(open)
            && let Some((account, local)) = self.local(attached.local)
        {
            let finished = attach::finish(local);
            let answer = crate::request(finished, move |stack, left| {
                stack.finished(&account, left);
            });
            self.finishing = Finishing::Asked { _answer: answer };
        }
    }

    fn compared(&mut self, compared: Result<Compared, String>) {
        if let Some(attaching) = &mut self.attaching {
            attaching.asked = None;
            // One the connection went from is made again as it is back.
            attaching.compared = match be_host_stack::status().connected {
                true => Some(compared),
                false => None,
            };
        }
    }

    fn finished(&mut self, account: &Account, left: Result<Left, String>) {
        self.finishing = match left {
            Ok(Left::Nothing) => {
                self.forget_account(account);
                Finishing::Due
            }
            Ok(Left::Some) => {
                self.keep_attached(|kept| {
                    for attached in kept.iter_mut().filter(|kept| kept.local == account.id) {
                        attached.stays = true;
                    }
                });
                let name = &account.name;
                notices::tell(format!(
                    "Some files stayed in “{name}”. Open it from your accounts."
                ));
                Finishing::Due
            }
            Ok(Left::Sending) => Finishing::Sending,
            Err(why) => {
                eprintln!("be-host-core: a local account attached was not let go of: {why}");
                Finishing::Failed
            }
        };
    }

    /// The accounts the person is shown: not the one being attached to another.
    pub(crate) fn account_rows(&self, listed: bool) -> Vec<be_wasm_stack_api::AccountRow> {
        let attached = self.store.attached();
        let mut rows =
            self.book.rows(
                self.signed_in.then_some(&self.account),
                |account| match listed {
                    true => self.companies(account),
                    false => Vec::new(),
                },
            );
        let local = |key: &str| {
            let account = self.book.by_key(key)?;
            (account.server == ServerLocation::Local).then_some(account.id)
        };
        rows.retain_mut(|row| {
            let Some(id) = local(&row.key) else {
                return self.attaching.is_none() || row.server.is_some();
            };
            if self.attaching.is_some() {
                return false;
            }
            let attached = attached.iter().find(|attached| attached.local == id);
            row.attached_to = attached.and_then(|attached| {
                let to = (self.book.accounts().iter()).find(|account| {
                    account.server.key() == attached.to.0 && account.id == attached.to.1
                })?;
                Some(AttachedTo {
                    name: to.name.clone(),
                    stays: attached.stays,
                })
            });
            true
        });
        rows
    }

    pub(crate) fn attaching_view(&self) -> Option<be_wasm_stack_api::Attaching> {
        let attaching = self.attaching.as_ref()?;
        let status = be_host_stack::status();
        let unlisted = self.organization.is_none()
            && (self.organizations_loaded || self.organizations_load_failed);
        let comparing = match &attaching.compared {
            _ if unlisted => {
                let why = self.organization_error.as_ref();
                why.map_or(Comparing::Offline, |error| {
                    Comparing::Failed(error.why.clone())
                })
            }
            Some(Ok(compared)) => Comparing::Done(compared.shown.clone()),
            Some(Err(why)) => Comparing::Failed(why.clone()),
            None => match be_host_stack::failed() {
                Some(failed) if failed.tries.is_none() => Comparing::Failed(failed.detail),
                _ if status.connected || status.connecting || !status.running => {
                    Comparing::UnderWay
                }
                _ => Comparing::Offline,
            },
        };
        Some(be_wasm_stack_api::Attaching {
            from: attaching.account.name.clone(),
            comparing,
            busy: attaching.adding,
            error: attaching.error.clone(),
        })
    }
}

impl Attaching {
    fn new((account, local): (Account, Local)) -> Self {
        Self {
            account,
            local,
            asked: None,
            unsent: 0,
            compared: None,
            adding: false,
            error: None,
        }
    }

    pub(crate) fn is(&self, account: &Account) -> bool {
        account.server == ServerLocation::Local && self.account.id == account.id
    }

    /// Another account is opened to attach to, whose files are compared anew.
    pub(crate) fn elsewhere(&mut self) {
        let Self { account, local, .. } = self;
        *self = Self::new((account.clone(), local.clone()));
    }
}
