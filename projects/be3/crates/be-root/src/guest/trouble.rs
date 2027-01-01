//! Why no session comes to the window, or what comes meanwhile: how the root stands to its block
//! stack (`Reaching`), what the stack says of the session it opens (`core-view.opening`), and the
//! one page (`FailureCard`) that says what failed and what a person can do. A loader shows only
//! while `under_way` names work that ends in a session or in this page.

use super::*;
use be_wasm_stack_api::{NotOpened, Opening, OpeningFailure, OpeningWork, Tries};
use beui::accesskit::{Live, Node, Role};

/// How the root stands to the block stack's instance.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Reaching {
    /// It reads what is staged, or the instance starts and has yet to say what it shows.
    #[default]
    Starting,
    Reached,
    /// The instance loaded, and has not answered for a while (`crate::arrival::Silence`).
    Silent,
    /// It is not started again unasked (`Root::fail_stack`).
    Failed(String),
    /// Its host ships no block stack.
    None,
}

impl RootView {
    /// What the session still waits for, or why it does not come.
    fn opening(&self) -> Option<Opening> {
        match self.reaching {
            Reaching::Starting => Some(Opening::UnderWay(OpeningWork::Starting)),
            Reaching::Reached => self.stack.opening.clone(),
            Reaching::Silent | Reaching::Failed(_) | Reaching::None => None,
        }
    }

    /// The work under way that ends in the session, in words, if any is.
    pub(super) fn under_way(&self) -> Option<&'static str> {
        match self.opening()? {
            Opening::UnderWay(OpeningWork::Starting) => Some("Starting"),
            Opening::UnderWay(OpeningWork::Connecting) => Some("Connecting to the server"),
            Opening::UnderWay(OpeningWork::ReadingSettings) => Some("Reading your settings"),
            Opening::Failed(_) => None,
        }
    }

    /// When what failed is tried again by itself, if it is.
    pub(super) fn tries(&self) -> Option<Tries> {
        match self.opening()? {
            Opening::Failed(failure) => failure.tries,
            Opening::UnderWay(_) => None,
        }
    }

    /// The update of the app that has it at the version of the server of the account open: none for
    /// a server not this build's own, whose version no update is known to match.
    pub(super) fn update(&self) -> Option<Update> {
        let mut accounts = self.stack.accounts.iter();
        let open = accounts.find(|account| account.current)?;
        self.update_to(open.server.as_deref()?)
    }

    /// The update of the app that mends `error`, if one does.
    pub(super) fn mends(&self, error: &ServerError) -> Option<Update> {
        self.update_to(error.other_build.as_deref()?)
    }

    /// The update of the app that has it at the version of `server`: this build's own alone.
    fn update_to(&self, server: &str) -> Option<Update> {
        let own = self.stack.default_server.as_ref()?;
        (own.url == server).then(|| self.host.update.clone())?
    }

    /// What failed, for the page to say: none while this device's clock is what keeps the
    /// session, which its notice says.
    pub(super) fn trouble(&self) -> Option<Trouble> {
        if let Some(failure) = &self.host.failure {
            return Some(Trouble {
                sentence: None,
                detail: failure.message.clone(),
                remedy: Remedy::Restart,
                update: None,
                leaves: false,
                switches: false,
            });
        }
        match &self.reaching {
            Reaching::Silent => {
                return Some(Trouble {
                    sentence: Some("The app is not responding."),
                    detail: "The block stack loaded and does not answer.".to_owned(),
                    remedy: Remedy::TryAgain,
                    update: None,
                    leaves: false,
                    switches: false,
                });
            }
            Reaching::Failed(why) => {
                return Some(Trouble {
                    sentence: Some("The app could not start."),
                    detail: why.clone(),
                    remedy: Remedy::TryAgain,
                    update: None,
                    leaves: false,
                    switches: false,
                });
            }
            _ => {}
        }
        let Some(Opening::Failed(OpeningFailure { why, detail, .. })) = self.opening() else {
            return None;
        };
        if self.stack.clock_ahead.is_some() {
            return None;
        }
        let sentence = match why {
            NotOpened::Unreadable(_) => {
                "The data on this device was made by another version of the app or is \
                 damaged. Update the app, or start over."
            }
            NotOpened::Newer(_) => {
                "A newer version of the app made the data on this device. Update the app to open it."
            }
            NotOpened::Settings => "This account's settings can't be opened.",
            NotOpened::Unreached => {
                "The server can't be reached, and there is no copy on this device to open."
            }
            NotOpened::OtherBuild => OTHER_BUILD,
            NotOpened::Other => "Your files could not open.",
        };
        Some(Trouble {
            sentence: Some(sentence),
            detail,
            remedy: match why {
                NotOpened::Unreadable(keeps) => Remedy::StartOver(keeps),
                NotOpened::Newer(_) => Remedy::Update,
                _ => Remedy::TryAgain,
            },
            update: match why {
                NotOpened::Newer(_) => self.host.update.clone(),
                NotOpened::OtherBuild => self.update(),
                _ => None,
            },
            leaves: !self.is_local() && matches!(why, NotOpened::OtherBuild | NotOpened::Unreached),
            switches: !matches!(
                why,
                NotOpened::Unreadable(Keeps::Accounts) | NotOpened::Newer(Keeps::Accounts)
            ),
        })
    }

    /// Whether the account open is kept on this device alone.
    fn is_local(&self) -> bool {
        let mut accounts = self.stack.accounts.iter();
        accounts.any(|account| account.current && account.server.is_none())
    }
}

/// What failed, as the page says it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Trouble {
    /// What happened, in one sentence: none for the host's, whose message says it.
    sentence: Option<&'static str>,
    /// What a report needs.
    detail: String,
    remedy: Remedy,
    /// The update of the app that mends it.
    update: Option<Update>,
    /// Whether another organization may open where this one has nothing on this device.
    leaves: bool,
    /// Whether another account may open where this one does not.
    switches: bool,
}

/// What a person can do about it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Remedy {
    /// The host's failure: start it again, quit, or delete everything kept on this device and
    /// quit, which a host in a browser leaves to the browser.
    Restart,
    TryAgain,
    /// Nothing but an update of the app (`Trouble::update`).
    Update,
    /// Remove what does not read, asked first.
    StartOver(Keeps),
}

/// What starting over on this device loses.
fn losing_all(what: &str, losing: u32) -> String {
    match losing {
        0 => what.to_owned(),
        1 => format!(
            "{what} One block has changes that have not reached the server yet, and they will be lost."
        ),
        count => format!(
            "{what} {count} blocks have changes that have not reached the server yet, and they will be lost."
        ),
    }
}

const EVERY_ACCOUNT: &str = "This removes every account and its key from this device, and its copies of their blocks. The blocks of a local account are kept nowhere else and are lost for good. To open any other account again, sign in and unlock it with its recovery phrase or another device.";

/// When what failed is tried again by itself, counted down a second at a time; or that it is.
fn next_try(core: Signal<RootView>) -> Memo<Option<String>> {
    let tries = create_memo(move || core.with(RootView::tries));
    let left = create_signal(0);
    let at = StoredCell::new(now());
    let tick = create_timer(move || {
        let seconds = at
            .get()
            .saturating_duration_since(now())
            .as_millis()
            .div_ceil(1000);
        left.set(seconds);
        (seconds > 0).then_some(Duration::from_secs(1))
    });
    create_effect(move || {
        if let Some(Tries::In(ahead)) = tries.get() {
            at.set(now() + Duration::from_millis(ahead));
            tick.restart(Duration::ZERO);
        }
    });
    create_memo(move || match (tries.get()?, left.get()) {
        (Tries::Now, _) | (_, 0) => Some("Trying again…".to_owned()),
        (_, 1) => Some("Tries again in 1 second.".to_owned()),
        (_, seconds) => Some(format!("Tries again in {seconds} seconds.")),
    })
}

/// What a screen reader says as it comes.
#[component]
fn Alerting(said: Memo<String>, color: TextColor) -> NodeId {
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Alert);
        node.set_live(Live::Assertive);
        node.set_label(said.get());
        node
    }));
    view! {
        <Text color>{said}</Text>
    }
}

/// What failed, why, and what a person can do about it (`Remedy`): asked first, saying what is
/// lost, where it deletes anything. It takes the keyboard as it comes, and a screen reader says
/// what happened.
#[component]
pub(super) fn FailureCard(
    core: Signal<RootView>,
    losing: Signal<u32>,
    try_again: Callback<()>,
    start_over: Callback<Keeps>,
) -> NodeId {
    let trouble = create_memo(move || core.with(RootView::trouble));
    let remedy = create_memo(move || trouble.with(|it| it.as_ref().map(|it| it.remedy)));
    let detail = create_memo(move || {
        trouble
            .with(|it| it.as_ref().map(|it| it.detail.clone()))
            .unwrap_or_default()
    });
    let sentence = create_memo(move || trouble.with(|it| it.as_ref().and_then(|it| it.sentence)));
    // `scripts/android-emulator` looks for this line: a start that ends here has failed.
    create_effect(move || {
        if trouble.with(Option::is_some) {
            let sentence = sentence.get().unwrap_or_default();
            eprintln!("a failure page: {sentence} {}", detail.get());
        }
    });
    let switches =
        create_memo(move || trouble.with(|it| it.as_ref().is_some_and(|it| it.switches)));
    let restarts = create_memo(move || remedy.get() == Some(Remedy::Restart));
    let in_browser = create_memo(move || restarts.get() && core.with(|it| it.host.kept_in_browser));
    let update =
        create_memo(move || trouble.with(|it| it.as_ref().and_then(|it| it.update.clone())));
    let leaves = create_memo(move || trouble.with(|it| it.as_ref().is_some_and(|it| it.leaves)));
    let title = create_memo(move || match update.with(Option::is_some) {
        true => "Update the app".to_owned(),
        false if leaves.get() => "Not on this device yet".to_owned(),
        false => FAILURE_TITLE.to_owned(),
    });
    let deletes = create_memo(move || match remedy.get() {
        Some(Remedy::Restart) if !in_browser.get() => Some("Delete device data..."),
        Some(Remedy::StartOver(_)) => Some("Start over on this device..."),
        _ => None,
    });
    let next = next_try(core);
    let asking = create_signal(false);
    let confirmation = create_memo(move || {
        match remedy.get() {
        Some(Remedy::StartOver(Keeps::Accounts)) => EVERY_ACCOUNT.to_owned(),
        Some(Remedy::StartOver(keeps)) => match (keeps, core.with(RootView::is_local)) {
            (Keeps::Organization(_), true) => "This removes the blocks of this account. They are kept nowhere else and are lost for good.".to_owned(),
            (Keeps::Organization(_), false) => "This removes this device's copy of this organization. It is downloaded again from the server, and changes that never reached the server are lost.".to_owned(),
            (_, _) => "This removes this device's copies of the blocks of every account. The blocks of a local account are kept nowhere else and are lost for good. The others are downloaded again from their server, and changes that never reached it are lost.".to_owned(),
        },
        _ => losing_all(&format!("{EVERY_ACCOUNT} This device's settings go too. Then it quits."), losing.get()),
    }
    });
    let copy = move || {
        let text = match sentence.get_untracked() {
            Some(sentence) => format!("{sentence}\n\n{}", detail.get_untracked()),
            None => detail.get_untracked(),
        };
        copy(Clip::text(text));
    };
    let delete = move || {
        asking.set(false);
        match remedy.get_untracked() {
            Some(Remedy::Restart) => ask_host(HostCommand::DeleteDeviceData),
            Some(Remedy::StartOver(keeps)) => start_over.call(keeps),
            _ => {}
        }
    };
    // What was asked about is no longer what failed.
    create_effect_on(
        move || remedy.get(),
        move |_, before| {
            if before.is_some() {
                asking.set(false);
            }
        },
    );
    let buttons = NodeRef::new();
    let page = view! {
        <Page narrow=true title={title}>
            <Show value={sentence}>|sentence: ReadSignal<&'static str>|
                <Alerting
                    said={create_memo(move || sentence.get().to_owned())}
                    color=TextColor::Default
                />
            </Show>
            <Show value={next}>|next: ReadSignal<String>|
                <Text style=TextStyle::CAPTION>{next}</Text>
            </Show>
            <List @node_ref={&buttons} direction=Direction::Horizontal spacing=Space::Md wrap=true>
                <Show value={restarts}>
                    <Button
                        label="Restart"
                        role=ButtonRole::Primary
                        on_click={|| ask_host(HostCommand::Restart)}
                    />
                </Show>
                <Show value={update}>|update: ReadSignal<Update>|
                    <Button
                        label={create_memo(move || update.with(update_label).to_owned())}
                        role=ButtonRole::Primary
                        on_click={move || run_update(update.get_untracked())}
                    />
                </Show>
                <Show
                    value={create_memo(move || {
                        !matches!(remedy.get(), Some(Remedy::Restart | Remedy::Update))
                    })}
                >
                    <Button
                        label="Try again"
                        role={create_memo(move || match update.with(Option::is_some) {
                            true => ButtonRole::Secondary,
                            false => ButtonRole::Primary,
                        })}
                        on_click={move || try_again.call(())}
                    />
                </Show>
                <Button label="Copy" on_click={copy} />
                <Show value={deletes}>|deletes: ReadSignal<&'static str>|
                    <Button
                        label={create_memo(move || deletes.get().to_owned())}
                        on_click={move || asking.set(true)}
                    />
                </Show>
                <Show value={leaves}>
                    <Button
                        label="Switch organization"
                        on_click={|| ask_core(CoreCommand::SwitchOrganization)}
                    />
                </Show>
                <Show value={switches}>
                    <Button
                        label="Switch account"
                        on_click={|| ask_core(CoreCommand::SwitchAccount)}
                    />
                </Show>
                <Show value={restarts}>
                    <Button label="Exit" on_click={|| ask_host(HostCommand::Exit)} />
                </Show>
            </List>
            <Show value={in_browser}>
                <Text style=TextStyle::CAPTION>
                    "To delete what be3 keeps on this device, clear this site's data in the browser."
                </Text>
            </Show>
            <Show
                value={create_memo(move || sentence.with(Option::is_none))}
                fallback={move || view! {
                    <Text color=TextColor::Muted>{detail}</Text>
                }}
            >
                <Alerting said={detail} color=TextColor::Muted />
            </Show>
            <Dialog
                open={asking}
                kind=DialogKind::Alert
                title="Delete this device's data?"
                actions={vec![
                    DialogAction::destructive("Delete", delete),
                    DialogAction::cancel("Cancel"),
                ]}
                on_dismiss={move || asking.set(false)}
            >
                <DialogMessage text={confirmation} />
            </Dialog>
        </Page>
    };
    if let Some(buttons) = buttons.try_get() {
        buttons.focus_into();
    }
    page
}
