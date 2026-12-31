//! Signing in at a server, wherever it is asked for: the pages an account is added by, and the
//! dialog the account open is signed in to again by (`be-root-accounts-ui` draws them).

use super::onboarding::WhyNot;
use super::*;
use be_root_accounts_ui::{
    GatewayPage, ServerPage, SignInAt, SignInCode, SignInFailedPage, SignInPage,
};
use be_wasm_stack_api::BrowserSignIn;

/// The page of a sign-in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum At {
    /// The server's address, which the person types.
    Server,
    /// The token of a gateway that asked for one.
    Gateway,
    Browser,
    /// Why it failed.
    Failed,
}

/// Signing in to one more account, which is signed in to once it is added. `SignInPages` shows it
/// while `shown`, and leads back to whatever began it. The account that comes of it is the one of
/// the view's accounts that is `current`.
#[derive(Clone, Copy)]
pub(super) struct SigningIn {
    core: Signal<RootView>,
    /// Whether the person is asked for the server's address, and what they typed.
    asks_server: Signal<bool>,
    typed: Signal<String>,
    /// Whether they gave a token, which was refused if it is asked for again.
    gateway_tried: Signal<bool>,
    failed: Memo<Option<SignInFailed>>,
    page: Memo<Option<At>>,
}

impl SigningIn {
    pub(super) fn new(core: Signal<RootView>) -> Self {
        let signing = create_memo(move || core.with(|view| view.stack.signing_in.is_some()));
        let failed = create_memo(move || core.with(|view| view.stack.sign_in_failed.clone()));
        let asks_server = create_signal(false);
        let page = create_memo(move || {
            if signing.get() {
                return Some(At::Browser);
            }
            let refused = failed.with(|failed| {
                let failed = failed.as_ref().filter(|failed| failed.server.is_some())?;
                Some(failed.gateway)
            });
            match (refused, asks_server.get()) {
                (Some(true), _) => Some(At::Gateway),
                (_, true) => Some(At::Server),
                (Some(false), false) => Some(At::Failed),
                (None, false) => None,
            }
        });
        // The person sees the sign-in, which one begun by an earlier run waited for.
        create_effect(move || {
            if signing.get() {
                ask_core(CoreCommand::SignInShown);
            }
        });
        Self {
            core,
            asks_server,
            typed: create_signal(String::new()),
            gateway_tried: create_signal(false),
            failed,
            page,
        }
    }

    pub(super) fn shown(self) -> bool {
        self.page.with(Option::is_some)
    }

    /// Signs in at `server`, or else the build's own, or else the one the person is asked for.
    pub(super) fn begin(self, server: Option<String>) {
        let server = server.or_else(|| {
            let default = |view: &RootView| Some(view.stack.default_server.as_ref()?.url.clone());
            self.core.with_untracked(default)
        });
        match server {
            Some(server) => self.at(server),
            None => self.asks_server.set(true),
        }
    }

    fn at(self, url: String) {
        self.gateway_tried.set(false);
        self.asks(url, None);
    }

    fn asks(self, url: String, gateway: Option<Password>) {
        ask_core(CoreCommand::AddAccount(NewAccount::Server(ServerAccount {
            url,
            gateway,
        })));
    }

    /// A step back: what was being signed in to, or failed to, goes, and the page beneath it is
    /// back. The page a server is typed on is the one that says why, and is left with it.
    fn back(self) {
        let typing = self.page.get_untracked() == Some(At::Server);
        ask_core(CoreCommand::CancelSignIn);
        if typing {
            self.asks_server.set(false);
        }
    }

    fn other_server(self) {
        ask_core(CoreCommand::CancelSignIn);
        self.asks_server.set(true);
    }

    /// The address of the server that signing in at failed.
    fn failed_at(self) -> Option<String> {
        self.failed
            .with_untracked(|failed| failed.as_ref()?.server.clone())
    }
}

#[component]
pub(super) fn SignInPages(signing: SigningIn) -> NodeId {
    let SigningIn {
        core,
        typed,
        gateway_tried,
        failed,
        page,
        ..
    } = signing;
    let why = create_memo(move || failed.with(|failed| Some(failed.as_ref()?.error.clone())));
    let shows = move |which: At| create_memo(move || page.get() == Some(which));
    let failure = move || {
        view! {
            <WhyNot core error={why} />
        }
    };
    let back = Callback::new(move |()| signing.back());
    let other_server = Callback::new(move |()| signing.other_server());
    let start_again = Callback::new(move |()| {
        if let Some(server) = signing.failed_at() {
            signing.at(server);
        }
    });
    let server = create_memo(move || {
        core.with(|view| {
            let signing = view.stack.signing_in.as_ref();
            signing.map(|it| it.server.clone()).unwrap_or_default()
        })
    });
    view! {
        <List spacing=Space::None>
            <Show value={shows(At::Server)}>
                <ListItem grow=1.0>
                    <ServerPage
                        url={typed}
                        failure={failure()}
                        back={back}
                        on_continue={move || signing.at(typed.get_untracked().trim().to_owned())}
                    />
                </ListItem>
            </Show>
            <Show value={shows(At::Gateway)}>
                <ListItem grow=1.0>
                    <GatewayPage
                        server={signing.failed_at().unwrap_or_default()}
                        error={create_memo(move || {
                            // That a token is needed at all is what the page says itself.
                            gateway_tried.get().then(|| why.get()).flatten().map(|why| why.why)
                        })}
                        back={back}
                        on_continue={move |token: String| {
                            let Some(url) = signing.failed_at() else { return };
                            gateway_tried.set(true);
                            signing.asks(url, Some(Password::from(token)));
                        }}
                    />
                </ListItem>
            </Show>
            <Show value={shows(At::Browser)}>
                <ListItem grow=1.0>
                    <SignInPage
                        server
                        at={sign_in_at_of(core)}
                        back={back}
                        on_open={opens_browser(core)}
                        on_other_server={other_server}
                    />
                </ListItem>
            </Show>
            <Show value={shows(At::Failed)}>
                <ListItem grow=1.0>
                    <SignInFailedPage
                        server={signing.failed_at().unwrap_or_default()}
                        failure={failure()}
                        back={back}
                        on_start_again={start_again}
                        on_other_server={other_server}
                    />
                </ListItem>
            </Show>
        </List>
    }
}

/// The page the sign-in under way is approved on, once its server named it.
fn sign_in_at_of(core: Signal<RootView>) -> Memo<Option<SignInAt>> {
    create_memo(move || {
        core.with(|view| {
            let BrowserSignIn { url, code } = view.stack.signing_in.as_ref()?.browser.clone()?;
            Some(SignInAt { url, code })
        })
    })
}

/// Opening that page in a browser: none in a login session, which has none of the person's.
fn opens_browser(core: Signal<RootView>) -> Option<Callback<()>> {
    let at = sign_in_at_of(core);
    let session = core.with_untracked(|view| view.host.login_session);
    (!session).then(|| {
        Callback::new(move |()| {
            if let Some(at) = at.get_untracked() {
                open_page(at.url);
            }
        })
    })
}

/// Signing in again to the account that is open, over what it shows: the code its browser page
/// asks for, until that is approved, or why it failed.
#[component]
pub(super) fn SignInDialog(core: Signal<RootView>, done: Callback<Closed>) -> NodeId {
    let at = sign_in_at_of(core);
    let waiting = create_memo(move || at.with(Option::is_some));
    let error = create_memo(move || {
        core.with(|view| Some(view.stack.sign_in_failed.as_ref()?.error.clone()))
    });
    let ended = create_memo(move || {
        core.with(|view| view.stack.signing_in.is_none() && view.stack.sign_in_failed.is_none())
    });
    create_effect(move || {
        if ended.get() {
            done.call(Closed::SignedIn);
        }
    });
    let open = opens_browser(core);
    let mut actions = vec![DialogAction::cancel("Cancel")];
    if let Some(open) = open {
        actions.push(
            DialogAction::primary("Open browser", move || open.call(()))
                .shown(waiting)
                .named("open-browser"),
        );
    }
    view! {
        <Dialog
            open=true
            title=SIGN_IN_TITLE
            id="account"
            actions
            on_dismiss={move || done.call(Closed::Dismissed)}
        >
            <List spacing=Space::Lg>
                <Show value={waiting}>
                    <List spacing=Space::Lg>
                        <Text color=TextColor::Muted>
                            "Open this address in any browser and approve the code."
                        </Text>
                        <SignInCode at={create_memo(move || at.get().unwrap_or_default())} />
                    </List>
                </Show>
                <Show
                    value={create_memo(move || {
                        !waiting.get() && core.with(|view| view.stack.signing_in.is_some())
                    })}
                >
                    <LoadingState label="Connecting to the server" />
                </Show>
                <Show value={move || error.with(Option::is_some)}>
                    <WhyNot core error />
                </Show>
            </List>
        </Dialog>
    }
}
