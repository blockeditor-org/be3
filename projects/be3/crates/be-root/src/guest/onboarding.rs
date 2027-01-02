//! What the block stack waits for before an organization's blocks open: the account pages (`accounts`), the organizations, the sessions, the recovery phrase, unlocking, and a failure.

use super::*;
use be_wasm_stack_api::{Invitation, OrganizationsArea, SessionKind, SessionsArea};
use beui::icons::{
    ICON_BOXES, ICON_CHECK, ICON_CHEVRON_DOWN, ICON_ELLIPSIS, ICON_PLUS, ICON_REFRESH_CW,
    ICON_USERS_ROUND,
};

/// How many of the recovery phrase's words are typed back.
const CHECKED_WORDS: usize = 3;
/// How long an account may take to say what it holds before the page offers another.
const ARRIVING_LONG: Duration = Duration::from_secs(3);

/// What the block stack waits for the person to do: the accounts, the organizations or the
/// sessions, each splitting its own memo off the one view.
#[component]
pub(super) fn Onboarding(
    core: Signal<RootView>,
    losing: Signal<u32>,
    want: Callback<Asking>,
    secret: Signal<Option<Held>>,
    pending: Signal<bool>,
    ask: Callback<SecretCommand>,
    try_again: Callback<()>,
    start_over: Callback<Keeps>,
    on_device: Callback<()>,
) -> NodeId {
    let waits = create_memo(move || core.with(waits_for));
    let recovery = create_memo(move || waits.get() == Some(Wait::Recovery));
    let unlock = create_memo(move || waits.get() == Some(Wait::Unlock));
    let failure = create_memo(move || waits.get() == Some(Wait::Failure));
    let account = create_memo(move || waits.get() == Some(Wait::Account));
    let arriving = create_memo(move || waits.get() == Some(Wait::Arriving));
    let organizations = create_memo(move || waits.get() == Some(Wait::Organization));
    let sessions = create_memo(move || waits.get() == Some(Wait::Session));
    let attach = create_memo(move || match waits.get() {
        Some(Wait::Attach) => core.with(|view| view.stack.attaching.clone()),
        _ => None,
    });
    let detach = create_memo(move || match waits.get() {
        Some(Wait::Detach) => core.with(|view| view.stack.detaching.clone()),
        _ => None,
    });
    view! {
        <Layers>
            <Frame fill_insets=true fill=ColorRole::Background />
            <List spacing=Space::None>
                <Show value={account}>
                    <ListItem grow=1.0>
                        <accounts::AccountPages core={core} want={want} on_device={on_device} />
                    </ListItem>
                </Show>
                <Show value={arriving}>
                    <ListItem grow=1.0>
                        <ArrivingCard />
                    </ListItem>
                </Show>
                <Show value={organizations}>
                    <ListItem grow=1.0>
                        <OrganizationsCard core={core} want={want} />
                    </ListItem>
                </Show>
                <Show value={sessions}>
                    <ListItem grow=1.0>
                        <SessionsCard core={core} />
                    </ListItem>
                </Show>
                <Show value={recovery}>
                    <ListItem grow=1.0>
                        <RecoveryCard core={core} secret={secret} pending={pending} ask={ask} />
                    </ListItem>
                </Show>
                <Show value={unlock}>
                    <ListItem grow=1.0>
                        <UnlockCard core={core} secret={secret} pending={pending} ask={ask} />
                    </ListItem>
                </Show>
                <Show value={attach}>|attaching: ReadSignal<be_wasm_stack_api::Attaching>|
                    <ListItem grow=1.0>
                        <AttachCard core={core} attaching want={want} />
                    </ListItem>
                </Show>
                <Show value={detach}>|detaching: ReadSignal<Detaching>|
                    <ListItem grow=1.0>
                        <DetachCard core={core} detaching />
                    </ListItem>
                </Show>
                <Show value={failure}>
                    <ListItem grow=1.0>
                        <FailureCard
                            core={core}
                            losing={losing}
                            try_again={try_again}
                            start_over={start_over}
                        />
                    </ListItem>
                </Show>
            </List>
        </Layers>
    }
}

/// Whose account it is that is open, as its server knows them: its email, or its name.
fn signed_in_as(core: Signal<RootView>) -> Memo<String> {
    create_memo(move || {
        core.with(|view| {
            let open = view.stack.accounts.iter().find(|account| account.current);
            open.map(|account| match account.email.is_empty() {
                true => account.name.clone(),
                false => account.email.clone(),
            })
            .unwrap_or_default()
        })
    })
}

/// The recovery phrase, while the person writes it down: its words, asked for as it shows and held
/// only while it does, then three of them typed back, as one secret, the words in order and
/// separated by spaces. A new phrase in an old one's place can be left with Cancel or Escape.
#[component]
pub(super) fn RecoveryCard(
    core: Signal<RootView>,
    secret: Signal<Option<Held>>,
    pending: Signal<bool>,
    ask: Callback<SecretCommand>,
) -> NodeId {
    provide_secret_text();
    let area = create_memo(move || core.with(|view| view.stack.recovery.clone()));
    let busy = create_memo(move || pending.get() || area.with(|area| area.busy));
    let error = create_memo(move || area.with(|area| area.error.clone()));
    let replacing = create_memo(move || area.with(|area| area.replacing));
    let asked = create_memo(move || area.with(|area| area.checked.clone()));
    ask.call(SecretCommand::RecoveryPhrase);
    let copy_words = move || {
        let phrase = secret.with_untracked(|secret| {
            let phrase = secret.as_ref().and_then(Held::phrase);
            phrase.map(str::to_owned)
        });
        if let Some(phrase) = phrase {
            copy(Clip::text(phrase).secret());
        }
    };
    // The one copy of the words it shows beside the phrase itself.
    let words = create_memo(move || {
        secret.with(|secret| {
            let phrase = secret.as_ref().and_then(Held::phrase).unwrap_or_default();
            phrase.split_whitespace().map(str::to_owned).collect()
        })
    });
    let checking = create_signal(false);
    let typed: Vec<_> = (0..CHECKED_WORDS)
        .map(|_| create_signal(String::new()))
        .collect();
    let read = typed.clone();
    let confirm = Callback::new(move |()| {
        let words: Vec<_> = read
            .iter()
            .map(|word| word.with_untracked(|word| word.trim().to_owned()))
            .collect();
        ask_core(CoreCommand::ConfirmRecovery(Password::from(
            words.join(" "),
        )));
    });
    let cancel = Callback::new(|()| ask_core(CoreCommand::CancelRecovery));
    // Escape cancels replacing the phrase, as Cancel does; a first phrase has nothing to go
    // back to.
    on_key(
        KeyAt::Node(component_node()),
        KeyPhase::Bubble,
        KeyReveal::Focus,
        move |event| {
            let cancels = replacing.get_untracked()
                && event.press().is_some_and(|press| {
                    press.pressed && !press.repeat && press.key == Key::Escape
                });
            if cancels {
                cancel.call(());
            }
            cancels
        },
    );
    view! {
        <Show
            value={checking}
            fallback={move || view! {
                <be_root_accounts_ui::RecoveryWords
                    who={signed_in_as(core)}
                    words
                    replacing
                    back={cancel}
                    on_switch={|| ask_core(CoreCommand::SwitchAccount)}
                    on_copy={copy_words}
                    on_written={move || checking.set(true)}
                />
            }}
        >
            <be_root_accounts_ui::RecoveryCheck
                asked
                typed={typed.clone()}
                error
                busy
                back={move || checking.set(false)}
                on_done={confirm}
            />
        </Show>
    }
}

/// Unlocking the account's keys on this device: with its recovery phrase, handed over as a secret
/// and cleared; or with another device, whose code, asked for, shows until it is withdrawn.
#[component]
pub(super) fn UnlockCard(
    core: Signal<RootView>,
    secret: Signal<Option<Held>>,
    pending: Signal<bool>,
    ask: Callback<SecretCommand>,
) -> NodeId {
    let error = create_memo(move || core.with(|view| view.stack.unlock.error.clone()));
    let code = create_memo(move || {
        secret.with(|secret| secret.as_ref().and_then(Held::code).map(str::to_owned))
    });
    view! {
        <be_root_accounts_ui::UnlockPage
            who={signed_in_as(core)}
            code
            pending={create_memo(move || pending.get())}
            error
            on_switch={|| ask_core(CoreCommand::SwitchAccount)}
            on_show_code={move || ask.call(SecretCommand::PairingCode)}
            on_hide_code={move || {
                secret.set(None);
                ask_core(CoreCommand::CancelPairing);
            }}
            on_unlock={|words: String| ask_core(CoreCommand::UnlockWithPhrase(Password::from(words)))}
        />
    }
}

/// While the account just opened is asked for its organizations: that its files open, and once
/// that takes a while, a way to another account.
#[component]
fn ArrivingCard() -> NodeId {
    let late = create_signal(false);
    let timer = create_timer(move || {
        late.set(true);
        None
    });
    timer.start(ARRIVING_LONG);
    view! {
        <List justify=Justify::Center align=Align::Center spacing=Space::Lg>
            <LoadingState label="Opening your files" />
            <Show value={late}>
                <Button
                    label="Use a different account"
                    @test_id="account.switch"
                    on_click={|| ask_core(CoreCommand::SwitchAccount)}
                />
            </Show>
        </List>
    }
}

/// What the files of an account kept on this device add to the one just opened, before anything
/// else of it shows.
#[component]
fn AttachCard(
    core: Signal<RootView>,
    attaching: ReadSignal<be_wasm_stack_api::Attaching>,
    want: Callback<Asking>,
) -> NodeId {
    let beside = create_memo(move || {
        core.with(|view| {
            let accounts = &view.stack.accounts;
            let server = accounts.iter().find(|account| account.current);
            let server = server.map(|account| &account.server);
            (accounts.iter())
                .filter(|account| !account.current && server == Some(&account.server))
                .map(accounts::account_row)
                .collect::<Vec<_>>()
        })
    });
    view! {
        <be_root_accounts_ui::AttachPage
            to={signed_in_as(core)}
            attaching={create_memo(move || attaching.get())}
            refused={create_memo(move || core.with(|view| view.stack.unsent.len()))}
            on_refused={move || want.call(Asking::Unsent)}
            on_add={|| ask_core(CoreCommand::AddAttached)}
            on_again={|| ask_core(CoreCommand::CompareAgain)}
            beside={beside}
            on_move={|key: String| ask_core(CoreCommand::MoveFromAccount(key))}
            on_switch={|| ask_core(CoreCommand::SwitchAccount)}
            on_cancel={|| ask_core(CoreCommand::CancelAttach)}
        />
    }
}

/// What detaching the account open from its server takes, and how far it is.
#[component]
fn DetachCard(core: Signal<RootView>, detaching: ReadSignal<Detaching>) -> NodeId {
    view! {
        <be_root_accounts_ui::DetachPage
            of={signed_in_as(core)}
            detaching={create_memo(move || detaching.get())}
            free={create_memo(move || core.with(|view| view.free_storage))}
            kept_in_browser={create_memo(move || core.with(|view| view.host.kept_in_browser))}
            on_detach={|| ask_core(CoreCommand::Detach)}
            on_again={|| ask_core(CoreCommand::DetachAgain)}
            on_cancel={|| ask_core(CoreCommand::CancelDetach)}
        />
    }
}

/// The account's organizations: each to open, in its last session or choosing one; an
/// invitation opened, to join or put aside; creating one; opening an invitation's link, which
/// the field hands over as a secret and clears; and switching account.
#[component]
pub(super) fn OrganizationsCard(core: Signal<RootView>, want: Callback<Asking>) -> NodeId {
    let area = create_memo(move || core.with(|view| view.stack.organizations.clone()));
    let listed = create_memo(move || area.with(|area| area.listed.clone()));
    let rows = create_memo(move || match listed.get() {
        OrganizationsListed::Loaded(rows) => rows,
        _ => Vec::new(),
    });
    let busy = create_memo(move || area.with(|area| area.busy));
    let error = create_memo(move || area.with(|area| area.error.clone()));
    let account = create_memo(move || {
        core.with(|view| {
            view.stack
                .accounts
                .iter()
                .find(|account| account.current)
                .map(accounts::account_row)
                .unwrap_or_default()
        })
    });
    let name = create_memo(move || account.with(|account| account.name.clone()));
    let leave = move || {
        let (key, name, local) =
            account.with_untracked(|it| (it.key.clone(), it.name.clone(), it.local));
        match local {
            // One kept on this device alone asks first, as removing it does from the accounts.
            true => want.call(Asking::ForgetAccount { key, name }),
            false => ask_core(CoreCommand::ForgetAccount(key)),
        }
    };
    view! {
        <Page narrow=true title=ORGANIZATIONS_TITLE>
            <Card>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                    <ListItem grow=1.0>
                        <List spacing=Space::Xs>
                            <Text size=TextSize::Name>{name}</Text>
                            <be_root_accounts_ui::AccountDetails account />
                        </List>
                    </ListItem>
                    <Button
                        label="Switch account"
                        glyph=ICON_USERS_ROUND
                        on_click={|| ask_core(CoreCommand::SwitchAccount)}
                    />
                    <Button
                        label="Account options"
                        glyph=ICON_ELLIPSIS
                        icon_only=true
                        menu={view! {
                            <MenuItem
                                label="Reload organizations"
                                glyph=ICON_REFRESH_CW
                                disabled={busy}
                                on_click={|| ask_core(CoreCommand::ReloadOrganizations)}
                            />
                            <MenuItem
                                label={move || be_root_accounts_ui::leave_label(account.get().local).to_owned()}
                                on_click={leave}
                            />
                        }}
                    />
                </List>
            </Card>
            <Section title="Open an organization">
                <ForEach
                    value={rows}
                    key={|row: &OrganizationRow| row.id}
                    fallback={move || view! {
                        <Card>
                            <OrganizationsPlaceholder listed />
                        </Card>
                    }}
                >|row: ReadSignal<OrganizationRow>| {
                    let id = row.with_untracked(|row| row.id);
                    let label = create_memo(move || row.with(|row| row.name.clone()));
                    view! {
                        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
                            <ListItem grow=1.0>
                                <Button
                                    label={label}
                                    glyph=ICON_BOXES
                                    on_click={move || ask_core(CoreCommand::OpenOrganization(id))}
                                />
                            </ListItem>
                            <Button
                                icon_only=true
                                glyph=ICON_CHEVRON_DOWN
                                label="Choose a session or profile"
                                on_click={move || {
                                    // Opened by the stack; its sessions are the host's to list.
                                    ask_core(CoreCommand::OpenOrganization(id));
                                    ask_core(CoreCommand::ChooseSession);
                                }}
                            />
                        </List>
                    }
                }</ForEach>
            </Section>
            <Section title="Join an organization">
                <JoinOrganization area={area} busy={busy} />
            </Section>
            <Section title="Create an organization">
                <CreateOrganization busy={busy} />
            </Section>
            <WhyNot core error />
        </Page>
    }
}

/// Why something was not done, with the update of the app that mends it, if one does.
#[component]
pub(super) fn WhyNot(core: Signal<RootView>, error: Memo<Option<ServerError>>) -> NodeId {
    let mends =
        create_memo(move || error.with(|error| core.with(|view| view.mends(error.as_ref()?))));
    let why =
        create_memo(move || error.with(|error| error.as_ref().map(|error| error.why.clone())));
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
            <ListItem grow=1.0>
                <be_root_accounts_ui::ErrorText text={why} />
            </ListItem>
            <Show value={mends}>|mends: ReadSignal<Update>|
                <Button
                    label={create_memo(move || mends.with(update_label).to_owned())}
                    on_click={move || run_update(mends.get_untracked())}
                />
            </Show>
        </List>
    }
}

/// What shows in place of the organizations while there are none: that there are none yet,
/// that they could not be listed, with Retry, or that they are loading.
#[component]
fn OrganizationsPlaceholder(listed: Memo<OrganizationsListed>) -> NodeId {
    let loading = create_memo(move || listed.get() == OrganizationsListed::Loading);
    let failed = create_memo(move || listed.get() == OrganizationsListed::Failed);
    let none = create_memo(move || matches!(listed.get(), OrganizationsListed::Loaded(_)));
    view! {
        <List spacing=Space::None>
            <Show value={none}>
                <EmptyState title="No organizations yet" message="Create one below." />
            </Show>
            <Show value={failed}>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                    <Text style=TextStyle::CAPTION>"Could not load organizations."</Text>
                    <Button
                        label="Retry"
                        on_click={|| ask_core(CoreCommand::ReloadOrganizations)}
                    />
                </List>
            </Show>
            <Show value={loading}>
                <LoadingState label="Loading organizations" />
            </Show>
        </List>
    }
}

/// Joining an organization by an invite link: the link, pasted and handed over as a secret,
/// shown as typed and cleared as it goes; then the invitation it opened, to join or put aside,
/// and why it cannot be joined, with Use another account.
#[component]
fn JoinOrganization(area: Memo<OrganizationsArea>, busy: Memo<bool>) -> NodeId {
    let joining = create_memo(move || area.with(|area| area.joining.clone()));
    // Shown as typed, and a secret all the same.
    provide_secret_text();
    takes_secret(create_memo(|| true));
    let link = create_signal(String::new());
    let cannot = create_memo(move || busy.get() || link.with(|link| link.trim().is_empty()));
    let open = move || {
        if cannot.get_untracked() {
            return;
        }
        // The link is a bearer secret: shown as typed, so the person sees what they pasted,
        // it leaves the field as it is handed over.
        let typed = link.get_untracked();
        link.set(String::new());
        ask_core(CoreCommand::OpenInvitation(Password::from(typed)));
    };
    view! {
        <List spacing=Space::Md @test_id={"host.join"}>
            <Show
                value={joining}
                fallback={move || view! {
                    <List spacing=Space::Md>
                        <Text style=TextStyle::CAPTION>
                            "Paste the invite link someone sent you."
                        </Text>
                        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                            <ListItem grow=1.0>
                                <TextInput
                                    value={link}
                                    label="Invite link"
                                    placeholder="https://…/#invite/…"
                                    @test_id={"host.join.link"}
                                    on_submit={move |_: String| open()}
                                />
                            </ListItem>
                            <Button
                                label="Open"
                                disabled={cannot}
                                @test_id={"host.join.open"}
                                on_click={open}
                            />
                        </List>
                    </List>
                }}
            >|invitation: ReadSignal<Invitation>| {
                let title = create_memo(move || {
                    invitation.with(|it| format!("Join {}?", it.organization))
                });
                let invited = create_memo(move || {
                    invitation.with(|it| format!("Invited by {}. You join as an editor.", it.inviter))
                });
                let problem = create_memo(move || invitation.with(|it| it.problem.clone()));
                let can_join = create_memo(move || invitation.with(|it| it.can_join));
                let refused = create_memo(move || problem.with(Option::is_some));
                let problem_text = create_memo(move || problem.get().unwrap_or_default());
                view! {
                    <Card>
                        <List spacing=Space::Md>
                            <List
                                direction=Direction::Horizontal
                                align=Align::Center
                                spacing=Space::Md
                            >
                                <ListItem grow=1.0>
                                    <List spacing=Space::Xs2>
                                        <Text size=TextSize::Name>{title}</Text>
                                        <Text style=TextStyle::CAPTION>{invited}</Text>
                                    </List>
                                </ListItem>
                                <Button
                                    label="Cancel"
                                    disabled={busy}
                                    on_click={|| ask_core(CoreCommand::CancelJoin)}
                                />
                                <Show value={can_join}>
                                    <Button
                                        label="Join"
                                        role=ButtonRole::Primary
                                        disabled={busy}
                                        @test_id={"host.join.confirm"}
                                        on_click={|| ask_core(CoreCommand::JoinInvited)}
                                    />
                                </Show>
                            </List>
                            <Show value={refused}>
                                <List
                                    direction=Direction::Horizontal
                                    align=Align::Center
                                    spacing=Space::Md
                                >
                                    <ListItem grow=1.0>
                                        <Text
                                            style=TextStyle::CAPTION
                                            @test_id={"host.join.problem"}
                                        >
                                            {problem_text}
                                        </Text>
                                    </ListItem>
                                    <Button
                                        label="Use another account"
                                        @test_id={"host.join.another"}
                                        on_click={|| ask_core(CoreCommand::SwitchAccount)}
                                    />
                                </List>
                            </Show>
                        </List>
                    </Card>
                }
            }</Show>
        </List>
    }
}

/// Creating an organization by its name, which clears once asked.
#[component]
fn CreateOrganization(busy: Memo<bool>) -> NodeId {
    let name = create_signal(String::new());
    let cannot = create_memo(move || busy.get() || name.with(|name| name.trim().is_empty()));
    let create = move || {
        if cannot.get_untracked() {
            return;
        }
        let named = name.get_untracked().trim().to_owned();
        name.set(String::new());
        ask_core(CoreCommand::CreateOrganization(named));
    };
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
            <ListItem grow=1.0>
                <TextInput
                    value={name}
                    placeholder="Organization name"
                    label="Organization name"
                    on_submit={move |_: String| create()}
                />
            </ListItem>
            <Button label="Create" role=ButtonRole::Primary disabled={cannot} on_click={create} />
        </List>
    }
}

/// The organization's sessions: those of the type this device opens, or of every type, each to
/// open; a new one; this device's profiles, each to use, and a new one; and Close, back in the
/// session open.
#[component]
pub(super) fn SessionsCard(core: Signal<RootView>) -> NodeId {
    let area = create_memo(move || core.with(|view| view.stack.sessions.clone()));
    let loading = create_memo(move || !area.with(|area| area.loaded));
    let title =
        create_memo(move || core.with(|view| view.stack.organization.clone().unwrap_or_default()));
    // Which types it lists is the root's own choice, not the host's.
    let every = create_signal(false);
    let kind_name = move |area: &SessionsArea, kind: Uuid| {
        area.session_kinds
            .iter()
            .find(|it| it.id == kind)
            .map(|it| it.name.clone())
    };
    let shown = create_memo(move || {
        let every = every.get();
        area.with(|area| {
            area.sessions
                .iter()
                .filter(|session| every || session.session_type == area.session_type)
                .map(|session| {
                    let kind = every
                        .then(|| kind_name(area, session.session_type))
                        .flatten();
                    let label = match (kind, session.current) {
                        (Some(kind), true) => format!("{} ({kind}, last used)", session.name),
                        (Some(kind), false) => format!("{} ({kind})", session.name),
                        (None, true) => format!("{} (last used)", session.name),
                        (None, false) => session.name.clone(),
                    };
                    (session.id, label)
                })
                .collect::<Vec<_>>()
        })
    });
    let profiles = create_memo(move || area.with(|area| area.profiles.clone()));
    let kinds = create_memo(move || area.with(|area| area.session_kinds.clone()));
    let new_label = create_memo(move || {
        area.with(|area| {
            format!(
                "New {} session",
                kind_name(area, area.session_type).unwrap_or_default()
            )
        })
    });
    let back = Callback::new(|()| ask_core(CoreCommand::SwitchOrganization));
    steps_back(true, back);
    view! {
        <Page narrow=true title={title}>
            <Show value={loading}>
                <LoadingState label="Loading sessions and profiles" />
            </Show>
            <Section
                title="Settings profile"
                description="The settings this device uses. Each device starts with a profile of its own."
            >
                <ForEach
                    value={profiles}
                    key={|profile: &ProfileRow| profile.id}
                >|profile: ReadSignal<ProfileRow>| {
                    let id = profile.with_untracked(|profile| profile.id);
                    let label = create_memo(move || {
                        profile.with(|profile| match profile.current {
                            true => format!("{} (this device)", profile.name),
                            false => profile.name.clone(),
                        })
                    });
                    let glyph = create_memo(move || profile.with(|profile| profile.current.then_some(ICON_CHECK)));
                    view! {
                        <Button
                            label={label}
                            glyph={glyph}
                            @test_id={format!("sessions.profile.{}", id)}
                            on_click={move || ask_core(CoreCommand::UseProfile(id))}
                        />
                    }
                }</ForEach>
                <Button
                    label="New settings profile"
                    glyph=ICON_PLUS
                    disabled={loading}
                    @test_id={"sessions.new-profile"}
                    on_click={|| ask_core(CoreCommand::NewProfile)}
                />
            </Section>
            <Section
                title="Session"
                description="The blocks you had open. Start a new session to begin again with the same settings."
            >
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                    <ListItem grow=1.0>
                        <Text>"Show every type"</Text>
                    </ListItem>
                    <Switch on={every} label="Show sessions of every type" />
                </List>
                <ForEach
                    value={shown}
                    key={|session: &(Uuid, String)| session.0}
                >|session: ReadSignal<(Uuid, String)>| {
                    let id = session.with_untracked(|session| session.0);
                    let label = create_memo(move || session.with(|session| session.1.clone()));
                    view! {
                        <Button
                            label={label}
                            @test_id={format!("sessions.session.{}", id)}
                            on_click={move || ask_core(CoreCommand::OpenSession(id))}
                        />
                    }
                }</ForEach>
                <Button
                    label={new_label}
                    glyph=ICON_PLUS
                    menu_label="New session of another type"
                    disabled={loading}
                    menu={view! {
                        <ForEach
                            value={kinds}
                            key={|kind: &SessionKind| kind.id}
                        >|kind: ReadSignal<SessionKind>| {
                            let id = kind.with_untracked(|kind| kind.id);
                            let label = create_memo(move || kind.with(|kind| format!("New {} session", kind.name)));
                            view! {
                                <MenuItem
                                    label={label}
                                    on_click={move || ask_core(CoreCommand::NewSession(id))}
                                />
                            }
                        }</ForEach>
                    }}
                    on_click={move || ask_core(CoreCommand::NewSession(area.with_untracked(|area| area.session_type)))}
                />
            </Section>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md wrap=true>
                <Button
                    label="Keep the current session"
                    @test_id={"sessions.keep"}
                    on_click={|| ask_core(CoreCommand::CloseSessions)}
                />
                <Button label="Back to organizations" on_click={back} />
            </List>
        </Page>
    }
}
