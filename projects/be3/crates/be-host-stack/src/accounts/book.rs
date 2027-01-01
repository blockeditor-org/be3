//! The accounts this device keeps and adding one:
//! what be-host's core and the block stack's instance share, the saved accounts read from and
//! kept in the device's `AccountStore`. Switching to an account, and what that starts, is the
//! keeper's caller's.

use be_host_base::host::{Mailbox, Post};
use be_wasm_stack_api::{ServerError, SignInFailed};
use futures_util::future::FutureExt;
use uuid::Uuid;

use super::{
    AccountError, AccountStore, Begun, BrowserLogin, LoginEvent, PendingSignIn, SavedAccount,
    ServerLocation, Session,
};

/// The accounts this device keeps, an account being added, and why adding one failed last, and
/// opening or removing one.
#[derive(Default)]
pub struct Book {
    accounts: Vec<SavedAccount>,
    signing_in: Option<SigningIn>,
    /// Why adding an account failed last, until the next attempt.
    pub sign_in_failed: Option<SignInFailed>,
    /// Why opening or removing an account failed last.
    pub error: Option<String>,
}

/// An account being added at a server: the sign-in in flight, which answers its mailbox.
pub struct SigningIn {
    _answers: Mailbox,
    /// The page to sign in at and its code, once the server gave them (`LoginEvent::Begun`).
    pub browser: Option<BrowserLogin>,
    /// Dropped, the sign-in stops.
    _asking: tokio::sync::oneshot::Sender<()>,
    check_now: tokio::sync::mpsc::UnboundedSender<()>,
    request: Request,
    /// Whether it asks for its answer. One an earlier run began (`Book::resume`) waits until its
    /// page is shown, as its answer opens the account it adds.
    shown: bool,
}

impl SigningIn {
    /// The account it signs in to again, by its key.
    pub fn again(&self) -> Option<&str> {
        self.request.again.as_deref()
    }
}

/// What an account added at a server was asked of: its server, by its address
/// (`server_address`), and the gateway credential the person gave it.
#[derive(Clone)]
pub struct Request {
    pub server: ServerLocation,
    pub url: String,
    pub authorization: Option<String>,
    /// The account signed in to again, by its key (`account_key`): none for one to add.
    pub again: Option<String>,
    /// The browser sign-in its server began.
    begun: Option<be_block_protocol::BrowserLogin>,
}

impl Request {
    /// Has the server let go of the browser sign-in it began, whose account this device does not
    /// have, with the session it may have answered it, without waiting for it.
    pub fn let_go(&self) {
        let Some(begun) = self.begun.clone() else {
            return;
        };
        let (url, authorization) = (self.url.clone(), self.authorization.clone());
        crate::spawn_request(async move {
            let step = be_block_protocol::DeviceLoginStep::End {
                code: begun.code,
                secret: begun.secret,
            };
            let ended = be_block_client::call_once(&url, authorization.as_deref(), |peer| {
                be_block_protocol::server::client::device_login(peer, step)
            });
            if let Err(error) = ended.await {
                eprintln!("be-host: a sign-in could not be ended at its server: {error}");
            }
        });
    }

    /// The page to sign in at with `code`.
    fn page(&self, code: &str) -> BrowserLogin {
        let page = super::default_server()
            .filter(|server| server.api_url == self.url)
            .map(|server| server.auth_url)
            .unwrap_or_else(|| format!("{}/auth", self.url));
        BrowserLogin {
            code: code.to_owned(),
            url: format!("{page}?code={code}"),
        }
    }
}

/// What the person is told as the device could not keep an account, for `error`, which only the log
/// says.
pub fn not_kept(error: &be_host_base::host_state::HostStateError) -> String {
    eprintln!("be-host: an account could not be kept: {error}");
    "The account couldn’t be saved on this device. Try again.".to_owned()
}

/// What a sign-in said (`Book::answered`).
pub enum Answered {
    /// The page to sign in at, which the person's host opens.
    Browser(BrowserLogin),
    /// How it ended, and what it was asked.
    Finished(Result<Session, AccountError>, Request),
}

/// The key an account is named by among those a device keeps: its server's and its id.
pub fn account_key(account: &SavedAccount) -> String {
    format!("{}\u{0}{}", account.server.key(), account.id)
}

impl Book {
    /// Keeps `accounts`, as the device's `AccountStore` read them.
    pub fn new(accounts: Vec<SavedAccount>) -> Self {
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
    /// (`sign_in_failed`).
    pub fn add_local(&mut self, store: &AccountStore, name: String) -> Option<SavedAccount> {
        let (saved, identity) = local_account(name);
        if let Err(error) = self.keep_local(store, &saved, identity) {
            self.not_kept(None, &error);
            return None;
        }
        self.sign_in_failed = None;
        Some(saved)
    }

    /// Keeps `saved`, a local account made before (`local_account`), and its `identity`.
    pub fn keep_local(
        &mut self,
        store: &AccountStore,
        saved: &SavedAccount,
        identity: [u8; 32],
    ) -> Result<(), be_host_base::host_state::HostStateError> {
        // Listed last, as one without its identity would not open.
        store.set_identity(saved, identity)?;
        store.save_account(saved)?;
        self.refresh(store);
        Ok(())
    }

    /// What to call the next account kept on this device alone, which the person is not asked: a
    /// second one is told apart by a number.
    pub fn local_name(&self) -> String {
        const NAME: &str = "Local account";
        let taken = |name: &str| self.accounts.iter().any(|account| account.name == name);
        std::iter::once(NAME.to_owned())
            .chain((2..).map(|number| format!("{NAME} {number}")))
            .find(|name| !taken(name))
            .unwrap_or_default()
    }

    /// Signs in at the server `url`: with `token` when given (a dev workspace's, whose server is
    /// behind no gateway), and otherwise through the browser, with the gateway credential
    /// `authorization` if the server is behind one; to the account
    /// under the key `again` when it is one signed in to again. What it says
    /// is posted to `answers`, which the caller hands back (`answered`). Does nothing while
    /// another sign-in is in flight.
    pub fn sign_in(
        &mut self,
        url: &str,
        authorization: Option<String>,
        token: Option<String>,
        again: Option<String>,
        (mailbox, post): (Mailbox, Post<LoginEvent>),
    ) {
        if self.signing_in.is_some() {
            return;
        }
        let url = super::server_address(url);
        if url.is_empty() {
            self.sign_in_failed = Some(SignInFailed {
                server: None,
                gateway: false,
                error: ServerError::said("Enter the server’s address."),
            });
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
                again,
                begun: None,
            },
            token,
            None,
            (mailbox, post),
        );
    }

    /// Goes on with the browser sign-in the last run left in flight, if `store` keeps one whose
    /// server may still answer it: the page was closed, or its browser dropped it, before it
    /// heard. It asks for its answer once shown (`show_sign_in`). Answers the link that waits for
    /// its account, if one does.
    pub fn resume(
        &mut self,
        store: &AccountStore,
        answers: (Mailbox, Post<LoginEvent>),
    ) -> Option<String> {
        let kept = store.sign_in().ok()??;
        if self.signing_in.is_some() {
            return None;
        }
        if kept.until <= be_block_commit::now_milliseconds() {
            self.keep_sign_in(store, None);
            return kept.link;
        }
        let login = be_block_protocol::BrowserLogin {
            code: kept.code,
            secret: be_block_protocol::Secret(kept.secret),
            interval: kept.interval,
            expires: 0,
        };
        let request = Request {
            server: ServerLocation::Remote(kept.url.clone()),
            url: kept.url,
            authorization: kept.authorization,
            again: None,
            begun: Some(login.clone()),
        };
        let page = request.page(&login.code);
        let begun = Begun {
            login,
            until: kept.until,
        };
        self.ask(request, None, Some(begun), answers);
        if let Some(signing_in) = &mut self.signing_in {
            signing_in.browser = Some(page);
            signing_in.shown = false;
        }
        kept.link
    }

    /// The person sees the sign-in in flight: one that waited for it (`resume`) asks for its
    /// answer at once.
    pub fn show_sign_in(&mut self) {
        if let Some(signing_in) = &mut self.signing_in
            && !std::mem::replace(&mut signing_in.shown, true)
        {
            self.check_sign_in();
        }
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
        begun: Option<Begun>,
        (mailbox, post): (Mailbox, Post<LoginEvent>),
    ) {
        let requested = request.url.clone();
        let gateway = request.authorization.clone();
        let (asking, stopped) = tokio::sync::oneshot::channel();
        let (check_now, checks) = tokio::sync::mpsc::unbounded_channel();
        crate::spawn_request(async move {
            let notify = post.clone();
            let result = match token {
                Some(token) => super::token_login(requested, token).await,
                None => {
                    super::browser_login(
                        requested,
                        gateway,
                        begun,
                        move |begun| notify.send(LoginEvent::Begun(begun)),
                        checks,
                        stopped.map(drop).boxed(),
                    )
                    .await
                }
            };
            post.send(LoginEvent::Finished(result));
        });
        self.sign_in_failed = None;
        self.signing_in = Some(SigningIn {
            _answers: mailbox,
            browser: None,
            _asking: asking,
            check_now,
            request,
            shown: true,
        });
    }

    /// Asks the sign-in in flight to check now whether the person signed in, rather than at its
    /// next turn.
    pub fn check_sign_in(&self) {
        if let Some(signing_in) = &self.signing_in
            && signing_in.shown
        {
            let _ = signing_in.check_now.send(());
        }
    }

    /// Stops the sign-in in flight, if one is, at its server too.
    pub fn cancel_sign_in(&mut self, store: &AccountStore) {
        self.sign_in_failed = None;
        if let Some(signing_in) = self.signing_in.take() {
            signing_in.request.let_go();
            self.sign_in_ended(store, None);
        }
    }

    /// The sign-in in flight ended for good, with why it failed if it did: `store` forgets it.
    pub fn sign_in_ended(&mut self, store: &AccountStore, failed: Option<SignInFailed>) {
        self.sign_in_failed = failed;
        self.keep_sign_in(store, None);
    }

    /// Says that the device could not keep the account at `server`, for `error`.
    fn not_kept(
        &mut self,
        server: Option<String>,
        error: &be_host_base::host_state::HostStateError,
    ) {
        self.sign_in_failed = Some(SignInFailed {
            server,
            gateway: false,
            error: ServerError::said(not_kept(error)),
        });
    }

    /// Takes in what the sign-in in flight said, which `store` keeps until its account is kept
    /// (`keep`) or it failed (`sign_in_ended`), with the `link` that waits for that account.
    pub fn answered(
        &mut self,
        store: &AccountStore,
        event: LoginEvent,
        link: Option<String>,
    ) -> Option<Answered> {
        match event {
            LoginEvent::Begun(begun) => {
                let signing_in = self.signing_in.as_mut()?;
                let Begun { login, until } = begun;
                signing_in.request.begun = Some(login.clone());
                let request = signing_in.request.clone();
                let browser = request.page(&login.code);
                signing_in.browser = Some(browser.clone());
                self.keep_sign_in(
                    store,
                    Some(PendingSignIn {
                        url: request.url,
                        authorization: request.authorization,
                        code: login.code,
                        secret: login.secret.0,
                        interval: login.interval,
                        until,
                        link,
                    }),
                );
                Some(Answered::Browser(browser))
            }
            LoginEvent::Finished(result) => {
                let signing_in = self.signing_in.take()?;
                Some(Answered::Finished(result, signing_in.request))
            }
        }
    }

    /// Keeps the account `session` signed in to at the server `request` asked, with the last
    /// organization it opened if the device kept it before: the account to switch to, or none
    /// once it says why not (`sign_in_failed`) and lets go of the sign-in.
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
        };
        if let Err(error) = store.save_signed_in(&saved, request.authorization.as_deref()) {
            self.keep_sign_in(store, None);
            self.not_kept(Some(request.url.clone()), &error);
            request.let_go();
            return None;
        }
        store.authorize_gateways();
        self.sign_in_failed = None;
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
                attached_to: None,
            })
            .collect()
    }

    /// Adding an account as the person sees it, while one is being added.
    pub fn signing_in_view(&self) -> Option<be_wasm_stack_api::SigningIn> {
        self.signing_in
            .as_ref()
            .map(|signing_in| be_wasm_stack_api::SigningIn {
                server: signing_in.request.url.clone(),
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

    /// Forgets `account` on this device. Whether it did, or says why not (`error`). The requests
    /// that sign it out still carry its gateway's token (`AccountStore::signed_out`).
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

/// A new local account called `name`, and its identity, which no device keeps yet.
pub fn local_account(name: String) -> (SavedAccount, [u8; 32]) {
    let saved = SavedAccount {
        server: ServerLocation::Local,
        id: Uuid::now_v7(),
        email: String::new(),
        name,
        token: String::new(),
        last_organization_id: None,
    };
    let identity = be_block_keys::RecoveryPhrase::generate()
        .secret()
        .to_bytes();
    (saved, identity)
}
