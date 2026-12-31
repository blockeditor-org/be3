//! The pages shown while no account is open: the accounts this device keeps, or a first launch's
//! welcome, and the ways to one more of them (`be-root-accounts-ui` draws them).

use super::onboarding::WhyNot;
use super::*;
use be_root_accounts_ui::{
    AccountsScreen, AddAccount, GatewayPage, LinkPage, ServerPage, SignInAt, SignInCode,
    SignInFailedPage, SignInPage, Welcome,
};
use be_wasm_stack_api::{BrowserSignIn, WaitingLink};

/// A page the person went to, over the accounts or the welcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Add,
    Server,
    Link,
}

/// What shows: a sign-in, or why the last one failed, ahead of the page the person is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Welcome,
    Accounts,
    Add,
    Server,
    Link,
    Gateway,
    SigningIn,
    Failed,
}

/// The account pages, from the one the person is on: each step back leads to the one before it.
#[component]
pub(super) fn AccountPages(
    core: Signal<RootView>,
    want: Callback<Asking>,
    /// Asks the browser to keep the site's data, for an account made on this device.
    keep_storage: Callback<()>,
) -> NodeId {
    // A memo per area of the core's view: these change only when their part of it does.
    let accounts = create_memo(move || core.with(|view| view.stack.accounts.clone()));
    let signing = create_memo(move || core.with(|view| view.stack.signing_in.clone()));
    let failed = create_memo(move || core.with(|view| view.stack.sign_in_failed.clone()));
    let link = create_memo(move || core.with(|view| view.stack.waiting_link.clone()));
    let kept_in_browser = create_memo(move || core.with(|view| view.host.kept_in_browser));
    let error = create_memo(move || {
        core.with(|view| {
            let failed = view.stack.sign_in_failed.as_ref();
            let not_made = failed.filter(|failed| failed.server.is_none());
            not_made
                .map(|failed| failed.error.why.clone())
                .or_else(|| view.stack.account_error.clone())
        })
    });
    let why = create_memo(move || failed.with(|failed| Some(failed.as_ref()?.error.clone())));
    let steps = create_signal(Vec::<Step>::new());
    let typed = create_signal(String::new());
    let gateway_tried = create_signal(false);
    let page = create_memo(move || {
        if signing.with(Option::is_some) {
            return Page::SigningIn;
        }
        let at = steps.with(|steps| steps.last().copied());
        let refused = failed.with(|failed| {
            let failed = failed.as_ref().filter(|failed| failed.server.is_some())?;
            Some(failed.gateway)
        });
        match (refused, at) {
            (Some(true), _) => Page::Gateway,
            (_, Some(Step::Server)) => Page::Server,
            (Some(false), _) => Page::Failed,
            (None, Some(Step::Add)) => Page::Add,
            (None, Some(Step::Link)) => Page::Link,
            (None, None) if accounts.with(Vec::is_empty) => Page::Welcome,
            (None, None) => Page::Accounts,
        }
    });
    // The person sees the sign-in, which one begun by an earlier run waited for.
    create_effect(move || {
        if signing.with(Option::is_some) {
            ask_core(CoreCommand::SignInShown);
        }
    });
    let sign_in_at = Callback::new(move |url: String| {
        gateway_tried.set(false);
        ask_core(CoreCommand::AddAccount(NewAccount::Server(ServerAccount {
            url,
            gateway: None,
        })));
    });
    // At the server the link that waits is from, or else the build's own.
    let sign_in = Callback::new(move |()| {
        let server = link.with_untracked(|link| link.as_ref()?.server.clone());
        let server = server.or_else(|| {
            core.with_untracked(|view| Some(view.stack.default_server.as_ref()?.url.clone()))
        });
        match server {
            Some(server) => sign_in_at.call(server),
            None => steps.update(|steps| steps.push(Step::Server)),
        }
    });
    let back = Callback::new(move |()| {
        // What was being signed in to, or failed to, goes, and the page beneath it is back. The
        // page a server is typed on is the one that says why, and is left with it.
        let over = matches!(
            page.get_untracked(),
            Page::SigningIn | Page::Failed | Page::Gateway
        );
        ask_core(CoreCommand::CancelSignIn);
        if !over {
            steps.update(|steps| {
                steps.pop();
            });
        }
    });
    let other_server = Callback::new(move |()| {
        ask_core(CoreCommand::CancelSignIn);
        steps.update(|steps| {
            if steps.last() != Some(&Step::Server) {
                steps.push(Step::Server);
            }
        });
    });
    let start_again = Callback::new(move |()| {
        if let Some(server) = failed_at(failed) {
            sign_in_at.call(server);
        }
    });
    let on_device = Callback::new(move |()| {
        ask_core(CoreCommand::AddAccount(NewAccount::Local));
        if kept_in_browser.get_untracked() {
            keep_storage.call(());
        }
    });
    let on_link = Callback::new(move |()| steps.update(|steps| steps.push(Step::Link)));
    // A link taken leads on to signing in where it is from, unless an account there can open it.
    create_effect_on(
        move || link.get(),
        move |link, _| {
            let Some(link) = link else { return };
            if steps.with_untracked(|steps| steps.last() != Some(&Step::Link)) {
                return;
            }
            steps.set(Vec::new());
            let known = accounts.with_untracked(|accounts| {
                accounts
                    .iter()
                    .any(|account| account.server.is_some() && account.server == link.server)
            });
            if !known {
                sign_in.call(());
            }
        },
    );
    let waits = create_memo(move || {
        let known = accounts.with(|accounts| !accounts.is_empty());
        link.with(|link| link.as_ref().map(|link| link_waits(link, known)))
    });
    let shows = move |which: Page| create_memo(move || page.get() == which);
    let failure = move || {
        view! {
            <WhyNot core error={why} />
        }
    };
    view! {
        <List spacing=Space::None>
            <Show value={shows(Page::Welcome)}>
                <ListItem grow=1.0>
                    <Welcome
                        kept_in_browser
                        waits
                        error
                        on_device={on_device}
                        on_sign_in={sign_in}
                        on_link={on_link}
                    />
                </ListItem>
            </Show>
            <Show value={shows(Page::Accounts)}>
                <ListItem grow=1.0>
                    <Accounts
                        accounts
                        waits
                        error
                        want={want}
                        on_add={move || steps.update(|steps| steps.push(Step::Add))}
                    />
                </ListItem>
            </Show>
            <Show value={shows(Page::Add)}>
                <ListItem grow=1.0>
                    <AddAccount
                        kept_in_browser
                        waits
                        error
                        back={back}
                        on_device={on_device}
                        on_sign_in={sign_in}
                        on_link={on_link}
                    />
                </ListItem>
            </Show>
            <Show value={shows(Page::Server)}>
                <ListItem grow=1.0>
                    <ServerPage
                        url={typed}
                        failure={failure()}
                        back={back}
                        on_continue={move || sign_in_at.call(typed.get_untracked().trim().to_owned())}
                    />
                </ListItem>
            </Show>
            <Show value={shows(Page::Link)}>
                <ListItem grow=1.0>
                    <LinkPage
                        error={create_memo(move || core.with(|view| view.stack.link_error.clone()))}
                        back={back}
                        on_open={|link: String| ask_core(CoreCommand::OpenLink(Password::from(link)))}
                    />
                </ListItem>
            </Show>
            <Show value={shows(Page::Gateway)}>
                <ListItem grow=1.0>
                    <GatewayPage
                        server={failed_at(failed).unwrap_or_default()}
                        error={create_memo(move || {
                            // That a token is needed at all is what the page says itself.
                            gateway_tried.get().then(|| why.get()).flatten().map(|why| why.why)
                        })}
                        back={back}
                        on_continue={move |token: String| {
                            let Some(url) = failed_at(failed) else { return };
                            gateway_tried.set(true);
                            let gateway = Some(Password::from(token));
                            ask_core(CoreCommand::AddAccount(NewAccount::Server(ServerAccount {
                                url,
                                gateway,
                            })));
                        }}
                    />
                </ListItem>
            </Show>
            <Show value={shows(Page::SigningIn)}>
                <ListItem grow=1.0>
                    <SignInPage
                        server={create_memo(move || {
                            signing.with(|it| it.as_ref().map(|it| it.server.clone()).unwrap_or_default())
                        })}
                        at={sign_in_at_of(core)}
                        back={back}
                        on_open={opens_browser(core)}
                        on_other_server={other_server}
                    />
                </ListItem>
            </Show>
            <Show value={shows(Page::Failed)}>
                <ListItem grow=1.0>
                    <SignInFailedPage
                        server={failed_at(failed).unwrap_or_default()}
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

/// The address of the server that signing in at failed.
fn failed_at(failed: Memo<Option<SignInFailed>>) -> Option<String> {
    failed.with_untracked(|failed| failed.as_ref()?.server.clone())
}

/// What `link` waits for, in words, on a device that keeps an account already or not.
fn link_waits(link: &WaitingLink, known: bool) -> String {
    let whose = link.invitation.as_ref().map(|it| {
        let (inviter, organization) = (&it.inviter, &it.organization);
        format!("{inviter} invited you to {organization}. ")
    });
    let next = match known {
        true => "Choose an account to open the link.",
        false => "Sign in or create an account to open the link.",
    };
    format!("{}{next}", whose.unwrap_or_default())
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

/// The accounts this device keeps: opening one, choosing its organization, removing it (asking
/// first for one kept on this device alone, whose blocks go with it), or adding one.
#[component]
fn Accounts(
    accounts: Memo<Vec<AccountRow>>,
    waits: Memo<Option<String>>,
    error: Memo<Option<String>>,
    want: Callback<Asking>,
    on_add: Callback<()>,
) -> NodeId {
    let rows = create_memo(move || {
        accounts.with(|accounts| accounts.iter().map(account_row).collect::<Vec<_>>())
    });
    let forget = move |key: String| {
        let local = accounts.with_untracked(|accounts| {
            accounts
                .iter()
                .find(|account| account.key == key)
                .filter(|account| account.server.is_none())
                .map(|account| account.name.clone())
        });
        match local {
            Some(name) => want.call(Asking::ForgetAccount { key, name }),
            None => ask_core(CoreCommand::ForgetAccount(key)),
        }
    };
    view! {
        <AccountsScreen
            accounts={rows}
            waits
            error
            on_add={on_add}
            on_open={|key: String| ask_core(CoreCommand::OpenAccount(key))}
            on_choose_organization={|key: String| ask_core(CoreCommand::ChooseOrganization(key))}
            on_log_out={forget}
        />
    }
}

/// An account as be-root-accounts-ui shows it.
pub(super) fn account_row(account: &AccountRow) -> be_root_accounts_ui::AccountRow {
    be_root_accounts_ui::AccountRow {
        key: account.key.clone(),
        name: account.name.clone(),
        email: account.email.clone(),
        server: account
            .server
            .clone()
            .unwrap_or_else(|| "On this device".to_owned()),
        local: account.server.is_none(),
        has_last_organization: account.has_last_organization,
        current: account.current,
        companies: account.organizations.clone(),
    }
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

/// The question before removing an account kept on this device alone, `name`, whose blocks go
/// with it: Remove, which asks the block stack to forget it, or Keep. Escape keeps it.
#[component]
pub(super) fn ForgetAccountDialog(key: String, name: String, done: Callback<Closed>) -> NodeId {
    let remove = move || {
        ask_core(CoreCommand::ForgetAccount(key.clone()));
        done.call(Closed::Dismissed);
    };
    view! {
        <Dialog
            open=true
            kind=DialogKind::Alert
            title={format!("Remove {name}?")}
            id="host.remove-account"
            actions={vec![
                DialogAction::destructive("Remove", remove).named("remove"),
                DialogAction::cancel("Keep"),
            ]}
            on_dismiss={move || done.call(Closed::Dismissed)}
        >
            <DialogMessage
                text="This account lives only on this device and has no password, so once it is removed nobody can open it again. Its blocks and settings are lost, except what it shared with other accounts."
            />
        </Dialog>
    }
}
