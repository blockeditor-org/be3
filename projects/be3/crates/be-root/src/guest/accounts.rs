//! The pages shown while no account is open: the accounts this device keeps, or a first launch's
//! welcome, and the ways to one more of them (`be-root-accounts-ui` draws them).

use super::sign_in::*;
use super::*;
use be_root_accounts_ui::{AccountsScreen, AddAccount, AttachToPage, LinkPage, Ways, Welcome};
use be_wasm_stack_api::WaitingLink;

/// A page the person went to, over the accounts or the welcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Add,
    Link,
}

/// What shows: signing in, ahead of the page the person is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Welcome,
    Accounts,
    /// The accounts that the files of one kept on this device can be added to.
    Attach,
    Add,
    Link,
    SignIn,
}

/// The account pages, from the one the person is on: each step back leads to the one before it.
#[component]
pub(super) fn AccountPages(
    core: Signal<RootView>,
    want: Callback<Asking>,
    /// Makes an account on this device alone.
    on_device: Callback<()>,
) -> NodeId {
    // A memo per area of the core's view: these change only when their part of it does.
    let accounts = create_memo(move || core.with(|view| view.stack.accounts.clone()));
    let attaching =
        create_memo(move || core.with(|view| Some(view.stack.attaching.as_ref()?.from.clone())));
    let link = create_memo(move || core.with(|view| view.stack.waiting_link.clone()));
    let kept_in_browser = create_memo(move || core.with(|view| view.host.kept_in_browser));
    let error = create_memo(move || {
        core.with(|view| {
            let failed = view.stack.sign_in_failed.as_ref();
            let not_made = failed.filter(|failed| failed.server.is_none());
            not_made
                .map(|failed| failed.error.why.clone())
                .or_else(|| view.stack.account_error.clone())
                .or_else(|| view.stack.link_error.clone())
        })
    });
    let signing = SigningIn::new(core);
    let steps = create_signal(Vec::<Step>::new());
    let page = create_memo(move || {
        if signing.shown() {
            return Page::SignIn;
        }
        match steps.with(|steps| steps.last().copied()) {
            Some(Step::Add) => Page::Add,
            Some(Step::Link) => Page::Link,
            None if attaching.with(Option::is_some) => Page::Attach,
            None if accounts.with(Vec::is_empty) => Page::Welcome,
            None => Page::Accounts,
        }
    });
    // At the server the link that waits is from, or else the build's own.
    let sign_in = Callback::new(move |()| {
        signing.begin(link.with_untracked(|link| link.as_ref()?.server.clone()));
    });
    let back = Callback::new(move |()| {
        // Why an account was not added, or a link opens nothing, goes with the page that said it.
        ask_core(CoreCommand::CancelSignIn);
        ask_core(CoreCommand::LeaveLink);
        steps.update(|steps| {
            steps.pop();
        });
    });
    // Whether a link was handed over on the page it is opened on.
    let handed = create_signal(false);
    let on_link = Callback::new(move |()| {
        handed.set(false);
        steps.update(|steps| steps.push(Step::Link));
    });
    let read_again = Callback::new(move |()| {
        handed.set(true);
        ask_core(CoreCommand::ReadLinkAgain);
    });
    // A link taken leads on to signing in where it is from, unless an account there can open it,
    // once its server said that it opens something.
    create_effect_on(
        move || link.get(),
        move |link, _| {
            let taken = |link: &&WaitingLink| !link.reading && link.unread.is_none();
            let Some(link) = link.as_ref().filter(taken) else {
                return;
            };
            let on_page = steps.with_untracked(|steps| steps.last() == Some(&Step::Link));
            if !on_page || !handed.get_untracked() {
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
    let unread = create_memo(move || link.with(|link| link.as_ref()?.unread.clone()));
    let reading = create_memo(move || {
        link.with(|link| link.as_ref().is_some_and(|link| link.reading)) && handed.get()
    });
    let ways = Ways {
        kept_in_browser,
        opens_browser: !core.with_untracked(|view| view.host.login_session),
        waits,
        unread,
        error,
        on_device,
        on_sign_in: sign_in,
        on_link,
        on_link_again: read_again,
    };
    let shows = move |which: Page| create_memo(move || page.get() == which);
    view! {
        <List spacing=Space::None>
            <Show value={shows(Page::Welcome)}>
                <ListItem grow=1.0>
                    <Welcome ways />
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
            <Show value={shows(Page::Attach)}>
                <ListItem grow=1.0>
                    <AttachToPage
                        from={create_memo(move || attaching.get().unwrap_or_default())}
                        accounts={rows_of(accounts)}
                        error
                        back={|| ask_core(CoreCommand::CancelAttach)}
                        on_choose={|key: String| ask_core(CoreCommand::OpenAccount(key))}
                        on_sign_in={sign_in}
                    />
                </ListItem>
            </Show>
            <Show value={shows(Page::Add)}>
                <ListItem grow=1.0>
                    <AddAccount ways back={back} />
                </ListItem>
            </Show>
            <Show value={shows(Page::Link)}>
                <ListItem grow=1.0>
                    <LinkPage
                        reading
                        error={create_memo(move || core.with(|view| view.stack.link_error.clone()))}
                        unread
                        back={back}
                        on_open={move |link: String| {
                            handed.set(true);
                            ask_core(CoreCommand::OpenLink(Password::from(link)));
                        }}
                        on_again={read_again}
                    />
                </ListItem>
            </Show>
            <Show value={shows(Page::SignIn)}>
                <ListItem grow=1.0>
                    <SignInPages signing />
                </ListItem>
            </Show>
        </List>
    }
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
            accounts={rows_of(accounts)}
            waits
            error
            on_add={on_add}
            on_open={|key: String| ask_core(CoreCommand::OpenAccount(key))}
            on_choose_organization={|key: String| ask_core(CoreCommand::ChooseOrganization(key))}
            on_log_out={forget}
        />
    }
}

fn rows_of(accounts: Memo<Vec<AccountRow>>) -> Memo<Vec<be_root_accounts_ui::AccountRow>> {
    create_memo(move || accounts.with(|accounts| accounts.iter().map(account_row).collect()))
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
        attached_to: account.attached_to.clone(),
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
                text="This account lives only on this device and has no password, so once it is removed nobody can open it again. Its blocks and settings are lost."
            />
        </Dialog>
    }
}
