//! The accounts this device keeps and adding one:
//! what be-host's core and the block stack's instance share, the saved accounts read from and
//! kept in the device's `AccountStore`. Switching to an account, and what that starts, is the
//! keeper's caller's.

use be_host_base::host::{Mailbox, Post};
use uuid::Uuid;

use super::{
    AccountStore, BrowserLogin, LoginEvent, PendingSignIn, SavedAccount, ServerLocation, Session,
};

/// The accounts this device keeps, an account being added, and why adding one failed last, and
/// opening or removing one.
#[derive(Default)]
pub struct Book {
    accounts: Vec<SavedAccount>,
    signing_in: Option<SigningIn>,
    /// Why adding an account failed last, until the next attempt: for the dialog it is added in.
    pub sign_in_error: Option<String>,
    /// Why opening or removing an account failed last.
    pub error: Option<String>,
}

/// An account being added at a server: the sign-in in flight, which answers its mailbox.
pub struct SigningIn {
    _answers: Mailbox,
    /// The page to sign in at and its code, once the server gave them (`LoginEvent::Browser`).
    pub browser: Option<BrowserLogin>,
    _cancel: tokio::sync::oneshot::Sender<()>,
    check_now: tokio::sync::mpsc::UnboundedSender<()>,
    request: Request,
}

/// What an account added at a server was asked of: its server, as the person wrote its
/// address, and the gateway credential the person gave it.
#[derive(Clone)]
pub struct Request {
    pub server: ServerLocation,
    pub url: String,
    pub authorization: Option<String>,
}

impl Request {
    /// The page to sign in at with `code`.
    fn page(&self, code: &str) -> BrowserLogin {
        let page = super::default_server()
            .filter(|server| server.api_url == self.url)
            .map(|server| server.auth_url)
            .unwrap_or_else(|| format!("{}/auth", super::link_base(&self.url)));
        BrowserLogin {
            code: code.to_owned(),
            url: format!("{page}?code={code}"),
        }
    }
}

/// What a sign-in said (`Book::answered`).
pub enum Answered {
    /// The page to sign in at, which the person's host opens.
    Browser(BrowserLogin),
    /// How it ended, and what it was asked.
    Finished(Result<Session, String>, Request),
}

/// The key an account is named by among those a device keeps: its server's and its id.
pub fn account_key(account: &SavedAccount) -> String {
    format!("{}\u{0}{}", account.server.key(), account.id)
}

impl Book {
    /// Keeps `accounts`, as the device's `AccountStore` read them, authorized at their
    /// servers' gateways.
    pub fn new(accounts: Vec<SavedAccount>) -> Self {
        super::authorize(&accounts);
        Self {
            accounts,
            ..Self::default()
        }
    }

    /// The accounts it keeps, in the order the device keeps them.
    pub fn accounts(&self) -> &[SavedAccount] {
        &self.accounts
    }

    /// The account it keeps under `key` (`account_key`).
    pub fn by_key(&self, key: &str) -> Option<SavedAccount> {
        self.accounts
            .iter()
            .find(|account| account_key(account) == key)
            .cloned()
    }

    /// The account being added, while one is.
    pub fn signing_in(&self) -> Option<&SigningIn> {
        self.signing_in.as_ref()
    }

    /// Adds a local account, which has no server (projects/be3/guides/hosting.md, Local accounts and the
    /// default server): its id, its identity and its one organization are made on this device,
    /// the organization under the account's own id. Its key is kept in plaintext beside its
    /// data, as a device that holds everything it has has nothing a phrase would protect.
    /// Answers the account, to sign in to at once, or none once it says why not
    /// (`sign_in_error`).
    pub fn add_local(&mut self, store: &AccountStore, name: String) -> Option<SavedAccount> {
        let saved = SavedAccount {
            server: ServerLocation::Local,
            id: Uuid::now_v7(),
            email: String::new(),
            name,
            token: String::new(),
            last_organization_id: None,
            authorization: None,
        };
        let identity = be_block_keys::RecoveryPhrase::generate()
            .secret()
            .to_bytes();
        let kept = store
            .save_account(&saved)
            .and_then(|()| store.set_identity(&saved, identity));
        if let Err(error) = kept {
            self.sign_in_error = Some(error.to_string());
            return None;
        }
        self.refresh(store);
        self.sign_in_error = None;
        Some(saved)
    }

    /// Signs in at the server `url`, with the gateway credential `authorization` if the server
    /// is behind one: with `token` when given, and through the browser otherwise. What it says
    /// is posted to `answers`, which the caller hands back (`answered`). Does nothing while
    /// another sign-in is in flight.
    pub fn sign_in(
        &mut self,
        url: &str,
        authorization: Option<String>,
        token: Option<String>,
        (mailbox, post): (Mailbox, Post<LoginEvent>),
    ) {
        if self.signing_in.is_some() {
            return;
        }
        let url = url.trim().trim_end_matches('/').to_owned();
        if url.is_empty() {
            self.sign_in_error = Some("Enter the server’s address.".to_owned());
            return;
        }
        let authorization = authorization
            .map(|header| header.trim().to_owned())
            .filter(|header| !header.is_empty());
        self.ask(
            Request {
                server: ServerLocation::Remote(url.clone()),
                url,
                authorization,
            },
            token,
            None,
            (mailbox, post),
        );
    }

    /// Goes on with the browser sign-in the last run left in flight, if `store` keeps one whose
    /// server may still answer it: the page was closed, or its browser dropped it, before it
    /// heard.
    pub fn resume(&mut self, store: &AccountStore, answers: (Mailbox, Post<LoginEvent>)) {
        let Ok(Some(kept)) = store.sign_in() else {
            return;
        };
        if self.signing_in.is_some() {
            return;
        }
        if kept.until <= be_block_commit::now_milliseconds() {
            self.keep_sign_in(store, None);
            return;
        }
        let request = Request {
            server: ServerLocation::Remote(kept.url.clone()),
            url: kept.url,
            authorization: kept.authorization,
        };
        let page = request.page(&kept.code);
        let begun = be_block_protocol::BrowserLogin {
            code: kept.code,
            secret: be_block_protocol::Secret(kept.secret),
            interval: kept.interval,
            expires: 0,
        };
        self.ask(request, None, Some(begun), answers);
        if let Some(signing_in) = &mut self.signing_in {
            signing_in.browser = Some(page);
        }
        self.check_sign_in();
    }

    fn keep_sign_in(&mut self, store: &AccountStore, pending: Option<PendingSignIn>) {
        if let Err(error) = store.set_sign_in(pending) {
            eprintln!("be-host: the sign-in in flight could not be kept: {error}");
        }
    }

    /// Asks `request`'s server to sign in: with `token` when given, and otherwise through the
    /// browser, going on with `begun` if it is.
    fn ask(
        &mut self,
        request: Request,
        token: Option<String>,
        begun: Option<be_block_protocol::BrowserLogin>,
        (mailbox, post): (Mailbox, Post<LoginEvent>),
    ) {
        be_block_client::authorize(&request.url, request.authorization.clone());
        let requested = request.url.clone();
        let (cancel, cancelled) = tokio::sync::oneshot::channel();
        let (check_now, checks) = tokio::sync::mpsc::unbounded_channel();
        crate::spawn_request(async move {
            let notify = post.clone();
            let result = match token {
                Some(token) => super::token_login(requested, token)
                    .await
                    .map_err(|error| error.to_string()),
                None => {
                    super::browser_login(
                        requested,
                        begun,
                        move |begun| notify.send(LoginEvent::Begun(begun)),
                        checks,
                        Box::pin(async {
                            let _ = cancelled.await;
                        }),
                    )
                    .await
                }
            };
            post.send(LoginEvent::Finished(result));
        });
        self.sign_in_error = None;
        self.signing_in = Some(SigningIn {
            _answers: mailbox,
            browser: None,
            _cancel: cancel,
            check_now,
            request,
        });
    }

    /// Asks the sign-in in flight to check now whether the person signed in, rather than at its
    /// next turn.
    pub fn check_sign_in(&self) {
        if let Some(signing_in) = &self.signing_in {
            let _ = signing_in.check_now.send(());
        }
    }

    /// Stops the sign-in in flight, if one is.
    pub fn cancel_sign_in(&mut self, store: &AccountStore) {
        self.sign_in_error = None;
        if self.signing_in.take().is_some() {
            self.keep_sign_in(store, None);
        }
    }

    /// Takes in what the sign-in in flight said, which `store` keeps until it is answered.
    pub fn answered(&mut self, store: &AccountStore, event: LoginEvent) -> Option<Answered> {
        match event {
            LoginEvent::Begun(begun) => {
                let signing_in = self.signing_in.as_mut()?;
                let request = signing_in.request.clone();
                let browser = request.page(&begun.code);
                signing_in.browser = Some(browser.clone());
                // An approval lasts as long again as the sign-in waited for it did.
                let lasts = 2 * 1000 * i64::from(begun.expires);
                self.keep_sign_in(
                    store,
                    Some(PendingSignIn {
                        url: request.url,
                        authorization: request.authorization,
                        code: begun.code,
                        secret: begun.secret.0,
                        interval: begun.interval,
                        until: be_block_commit::now_milliseconds() + lasts,
                    }),
                );
                Some(Answered::Browser(browser))
            }
            LoginEvent::Finished(result) => {
                let signing_in = self.signing_in.take()?;
                self.keep_sign_in(store, None);
                Some(Answered::Finished(result, signing_in.request))
            }
        }
    }

    /// Keeps the account `session` signed in to at the server `request` asked, with the last
    /// organization it opened if the device kept it before: the account to switch to, or none
    /// once it says why not (`sign_in_error`).
    pub fn keep(
        &mut self,
        store: &AccountStore,
        session: Session,
        request: &Request,
    ) -> Option<SavedAccount> {
        let saved = SavedAccount {
            server: request.server.clone(),
            id: session.account,
            email: session.email,
            name: session.display_name,
            token: session.token,
            last_organization_id: self
                .accounts
                .iter()
                .find(|account| account.server == request.server && account.id == session.account)
                .and_then(|account| account.last_organization_id),
            authorization: request.authorization.clone(),
        };
        if let Err(error) = store.save_account(&saved) {
            self.sign_in_error = Some(error.to_string());
            return None;
        }
        self.refresh(store);
        Some(saved)
    }

    /// The accounts it keeps as the person sees them: `current` is the account open now, if
    /// one is, and `organizations` names the organizations an account belongs to, as far as the
    /// device knows.
    pub fn rows(
        &self,
        current: Option<&SavedAccount>,
        organizations: impl Fn(&SavedAccount) -> Vec<String>,
    ) -> Vec<be_wasm_stack_api::AccountRow> {
        self.accounts
            .iter()
            .map(|account| be_wasm_stack_api::AccountRow {
                key: account_key(account),
                name: account.name.clone(),
                email: account.email.clone(),
                server: match &account.server {
                    ServerLocation::Local => None,
                    ServerLocation::Remote(url) => Some(url.clone()),
                },
                has_last_organization: account.last_organization_id.is_some(),
                current: current.is_some_and(|current| {
                    current.server == account.server && current.id == account.id
                }),
                organizations: organizations(account),
            })
            .collect()
    }

    /// Adding an account as the person sees it, while one is being added.
    pub fn signing_in_view(&self) -> Option<be_wasm_stack_api::SigningIn> {
        self.signing_in
            .as_ref()
            .map(|signing_in| be_wasm_stack_api::SigningIn {
                browser: signing_in.browser.as_ref().map(|browser| {
                    be_wasm_stack_api::BrowserSignIn {
                        url: browser.url.clone(),
                        code: browser.code.clone(),
                    }
                }),
            })
    }

    /// Holds `updated` in place of the account it keeps with the same server and id, as the
    /// device's `AccountStore` now keeps it.
    pub fn update(&mut self, updated: &SavedAccount) {
        if let Some(saved) = self
            .accounts
            .iter_mut()
            .find(|saved| saved.server == updated.server && saved.id == updated.id)
        {
            *saved = updated.clone();
        }
    }

    /// Forgets `account` on this device. Whether it did, or says why not (`error`).
    pub fn forget(&mut self, store: &AccountStore, account: &SavedAccount) -> bool {
        if let Err(error) = store.remove_account(account) {
            self.error = Some(error.to_string());
            return false;
        }
        self.error = None;
        self.accounts
            .retain(|saved| saved.server != account.server || saved.id != account.id);
        true
    }

    /// Reads the accounts `store` keeps again, saying why it could not (`error`).
    pub fn refresh(&mut self, store: &AccountStore) {
        self.accounts = store.accounts().unwrap_or_else(|error| {
            self.error = Some(error.to_string());
            Vec::new()
        });
    }
}
