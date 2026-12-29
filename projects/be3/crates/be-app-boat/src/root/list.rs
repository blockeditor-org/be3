//! The sandboxes: how old the list is, the key's standing, the filters, and a row per
//! sandbox with its start or stop.

use be_sdk_beui::beui::icons::{
    ICON_CIRCLE_PLAY, ICON_CIRCLE_STOP, ICON_CLOUD_OFF, ICON_REFRESH_CW, ICON_SQUARE_TERMINAL,
    ICON_TRIANGLE_ALERT, ICON_UNPLUG,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Align, Direction, NodeId, Overflow};

use super::state::{KeyStanding, State};
use super::terminals::TerminalStatus;
use super::ui::SPACING;
use crate::api::{self, Action, BoatError, Phase, Sandbox};
use crate::time;

/// The least of a sentence that stands beside its buttons: with less, they go below it.
const SENTENCE_LEAST: f32 = 160.0;

#[component]
pub(super) fn Sandboxes(state: State) -> NodeId {
    let listed = state.listed;
    let failure = state.failure;
    let now = state.now;
    let whose = create_memo(move || {
        let login = state
            .key
            .with(|key| key.as_ref().map(|key| key.login.clone()));
        let organization = state.filters.with(|filters| filters.organization.clone());
        match (login.unwrap_or_default(), organization.is_empty()) {
            (login, true) => login,
            (login, false) => format!("{organization}, as {login}"),
        }
    });
    let offline =
        create_memo(move || failure.with(|failure| matches!(failure, Some(BoatError::Offline(_)))));
    let status = create_memo(move || {
        let fetched = listed.with(|listed| listed.as_ref().map(|listed| listed.fetched));
        let failed = failure.with(|failure| match failure {
            Some(BoatError::Refused { message, .. }) => Some(message.clone()),
            _ => None,
        });
        let cut_off = listed.with(|listed| listed.as_ref().is_some_and(|listed| listed.cut_off));
        let status = match (fetched, offline.get(), failed) {
            (None, true, _) => "Offline, and no list was kept from before".to_owned(),
            (None, _, Some(message)) => message,
            (None, _, None) => "Reading the list...".to_owned(),
            (Some(fetched), true, _) => {
                format!("Offline: the list from {}", time::ago(fetched, now.get()))
            }
            (Some(fetched), false, Some(message)) => {
                format!("{message}. The list from {}", time::ago(fetched, now.get()))
            }
            (Some(fetched), false, None) => format!("Updated {}", time::ago(fetched, now.get())),
        };
        match cut_off {
            true => format!(
                "{status}. Only the first {} are shown",
                api::PAGES * api::PAGE
            ),
            false => status,
        }
    });
    let ids = create_memo(move || {
        listed.with(|listed| {
            listed
                .iter()
                .flat_map(|listed| listed.sandboxes.iter().map(|sandbox| sandbox.id.clone()))
                .collect::<Vec<_>>()
        })
    });
    let empty = create_memo(move || {
        listed.with(|listed| {
            listed
                .as_ref()
                .is_some_and(|listed| listed.sandboxes.is_empty())
        })
    });
    let rows = move |id: String| {
        view! {
            <SandboxRow state id />
        }
    };
    view! {
        <Page title="boat.dev" description={whose} @test_id="boat.list">
            <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                <Spacer />
                <Show value={offline}>
                    <Text color=TextColor::Muted>
                        <Icon glyph=ICON_CLOUD_OFF />
                    </Text>
                </Show>
                <Text style=TextStyle::CAPTION @test_id="boat.status">{status}</Text>
                <Button
                    label="Refresh"
                    glyph=ICON_REFRESH_CW
                    icon_only=true
                    @test_id="boat.refresh"
                    on_click={move || state.refresh()}
                />
            </List>
            <KeyNotice state />
            <Filters state />
            <Show value={empty}>
                <EmptyState
                    title="No sandboxes"
                    message="Sandboxes made with boat's command line or its dashboard show up here."
                    @test_id="boat.empty"
                />
            </Show>
            <List spacing=SPACING>
                <ForEach value={ids} view={rows} />
            </List>
            <GoneTerminals state />
        </Page>
    }
}

/// The viewer's terminals whose sandbox the list no longer shows, each offering to remove it,
/// which removes its agent too.
#[component]
fn GoneTerminals(state: State) -> DynamicSegment<ListItem> {
    let gone = create_memo(move || state.gone_terminals());
    let shown = create_memo(move || gone.with(|gone| !gone.is_empty()));
    let blocks = create_memo(move || {
        gone.with(|gone| gone.iter().map(|(block, _)| *block).collect::<Vec<_>>())
    });
    let rows = move |block: uuid::Uuid| {
        let sandbox = create_memo(move || {
            gone.with(|gone| {
                gone.iter()
                    .find(|(gone, _)| *gone == block)
                    .map(|(_, sandbox)| sandbox.clone())
                    .unwrap_or_default()
            })
        });
        let text = create_memo(move || {
            format!(
                "The terminal of {}, which the list no longer shows",
                sandbox.get()
            )
        });
        view! {
            <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                <Text color=TextColor::Muted>
                    <Icon glyph=ICON_SQUARE_TERMINAL />
                </Text>
                <ListItem grow=1.0>
                    <Text style=TextStyle::CAPTION>{text}</Text>
                </ListItem>
                <Toolbar>||
                    <Button
                        label="Remove"
                        @test_id={format!("boat.gone.{block}.remove")}
                        on_click={move || state.disconnect_terminal(block)}
                    />
                </Toolbar>
            </List>
        }
    };
    view! {
        <Show value={shown}>
            <List spacing=SPACING @test_id="boat.gone">
                <ForEach value={blocks} view={rows} />
            </List>
        </Show>
    }
}

/// A sandbox's terminal: Connect while it runs and the viewer sees none, and otherwise the
/// terminal's standing with Open, and Disconnect for the viewer's own.
#[component]
fn TerminalLine(state: State, id: String, phase: Memo<Phase>, name: Memo<String>) -> NodeId {
    let sandbox = store(id);
    let shown = create_memo(move || sandbox.with(|sandbox| state.terminal_of(sandbox)));
    let block = create_memo(move || shown.with(|shown| shown.as_ref().map(|shown| shown.block)));
    let own =
        create_memo(move || shown.with(|shown| shown.as_ref().is_some_and(|shown| shown.own)));
    let status = create_memo(move || {
        let block = block.get()?;
        state
            .terminal_status
            .with(|status| status.get(&block).cloned())
    });
    let has_terminal = create_memo(move || block.get().is_some());
    let connectable =
        create_memo(move || phase.get() == Phase::Running && state.account().is_some());
    let text = create_memo(move || match status.get() {
        Some(TerminalStatus::Connecting) => "Connecting the terminal…".to_owned(),
        Some(TerminalStatus::Reconnecting) => "Terminal offline, reconnecting…".to_owned(),
        Some(TerminalStatus::Failed(message)) => {
            format!("The terminal could not connect: {message}")
        }
        Some(TerminalStatus::NotRemoved(message)) => message,
        _ if !own.get() => "Terminal, shared with you".to_owned(),
        _ => "Terminal".to_owned(),
    });
    let color = move || match status.get() {
        Some(TerminalStatus::Failed(_) | TerminalStatus::NotRemoved(_)) => TextColor::Danger,
        Some(TerminalStatus::Connecting | TerminalStatus::Reconnecting) => TextColor::Muted,
        _ => TextColor::Default,
    };
    let failed = create_memo(move || matches!(status.get(), Some(TerminalStatus::Failed(_))));
    let busy = create_memo(move || {
        matches!(
            status.get(),
            Some(
                TerminalStatus::Checking
                    | TerminalStatus::Connecting
                    | TerminalStatus::Reconnecting
            )
        )
    });
    let disconnectable = create_memo(move || own.get() && !busy.get());
    let retryable = create_memo(move || failed.get() && phase.get() == Phase::Running);
    let part = move |part: &str| sandbox.with(|id| format!("boat.sandbox.{id}.terminal.{part}"));
    let open = move || {
        if let Some(block) = block.get_untracked() {
            state.open_terminal(block);
        }
    };
    let disconnect = move || {
        if let Some(block) = block.get_untracked() {
            state.disconnect_terminal(block);
        }
    };
    let retry = move || {
        if let Some(block) = block.get_untracked() {
            state.retry_terminal(block);
        }
    };
    let connect = move || {
        state.connect_terminal(sandbox.with(Clone::clone), name.get_untracked());
    };
    view! {
        <List spacing=Space::None>
            <Show
                value={has_terminal}
                fallback={move || view! {
                    <Show value={connectable}>
                        <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                            <Button
                                label="Connect a terminal"
                                glyph=ICON_SQUARE_TERMINAL
                                @test_id={part("connect")}
                                on_click={connect}
                            />
                        </List>
                    </Show>
                }}
            >
                <List direction=Direction::Horizontal align=Align::Center spacing=SPACING wrap=true>
                    <ListItem grow=1.0 min=SENTENCE_LEAST>
                        <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                            <Text color=TextColor::Muted>
                                <Icon glyph=ICON_SQUARE_TERMINAL />
                            </Text>
                            <ListItem grow=1.0>
                                <Text
                                    style=TextStyle::CAPTION
                                    color={color}
                                    @test_id={part("status")}
                                >
                                    {text}
                                </Text>
                            </ListItem>
                        </List>
                    </ListItem>
                    <Toolbar label="Sandbox" wrap=true>||
                        <Show value={retryable}>
                            <Button label="Retry" @test_id={part("retry")} on_click={retry} />
                        </Show>
                        <Show value={disconnectable}>
                            <Button
                                label="Disconnect"
                                glyph=ICON_UNPLUG
                                @test_id={part("disconnect")}
                                on_click={disconnect}
                            />
                        </Show>
                        <Button label="Open" @test_id={part("open")} on_click={open} />
                    </Toolbar>
                </List>
            </Show>
        </List>
    }
}

/// Warns before the key expires, and offers Reconnect once boat no longer takes it.
#[component]
fn KeyNotice(state: State) -> DynamicSegment<ListItem> {
    let standing = create_memo(move || state.standing());
    let shown = create_memo(move || {
        standing.with(|standing| !matches!(standing, None | Some(KeyStanding::Good)))
    });
    let message = create_memo(move || match standing.get() {
        Some(KeyStanding::Expiring(expires)) => format!(
            "This boat.dev key expires on {}. Make a new one and reconnect before then.",
            time::date(expires)
        ),
        Some(KeyStanding::Expired) => {
            "This boat.dev key has expired. Make a new one and reconnect.".to_owned()
        }
        Some(KeyStanding::Refused) => {
            "boat.dev no longer accepts this key. Make a new one and reconnect.".to_owned()
        }
        Some(KeyStanding::Lacking) => "This boat.dev key can't connect terminals: it lacks the \
                                       exec and file.write actions. Make a new one and reconnect."
            .to_owned(),
        _ => String::new(),
    });
    let color = move || match standing
        .with(|standing| matches!(standing, Some(KeyStanding::Expiring(_))))
    {
        true => TextColor::Warning,
        false => TextColor::Danger,
    };
    view! {
        <Show value={shown}>
            <Card>
                <List direction=Direction::Horizontal align=Align::Center spacing=SPACING wrap=true>
                    <ListItem grow=1.0 min=SENTENCE_LEAST>
                        <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                            <Text color={color}>
                                <Icon glyph=ICON_TRIANGLE_ALERT />
                            </Text>
                            <ListItem grow=1.0>
                                <Text @test_id="boat.key-notice">{message}</Text>
                            </ListItem>
                        </List>
                    </ListItem>
                    <Button
                        label="Reconnect"
                        role=ButtonRole::Primary
                        @test_id="boat.reconnect"
                        on_click={move || state.reconnecting.set(true)}
                    />
                </List>
            </Card>
        </Show>
    }
}

/// The block's filters, kept in its content once a field is left or submitted.
#[component]
fn Filters(state: State) -> NodeId {
    let read_only = state.read_only;
    let prefix = create_memo(move || state.filters.with(|filters| filters.name_prefix.clone()));
    let label = create_memo(move || state.filters.with(|filters| filters.label.clone()));
    let prefix_draft = create_linked_signal(move || prefix.get());
    let label_draft = create_linked_signal(move || label.get());
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
            <ListItem grow=1.0>
                <TextInput
                    value={prefix_draft}
                    label="Name starts with"
                    placeholder="Any name"
                    disabled={read_only}
                    @test_id="boat.filter.prefix"
                    on_submit={move |value: String| state.set_name_prefix(value)}
                    on_focus_change={move |focused: bool| {
                        if !focused && prefix_draft.get_untracked() != prefix.get_untracked() {
                            state.set_name_prefix(prefix_draft.get_untracked());
                        }
                    }}
                />
            </ListItem>
            <ListItem grow=1.0>
                <TextInput
                    value={label_draft}
                    label="Label"
                    placeholder="key=value"
                    disabled={read_only}
                    @test_id="boat.filter.label"
                    on_submit={move |value: String| state.set_label(value)}
                    on_focus_change={move |focused: bool| {
                        if !focused && label_draft.get_untracked() != label.get_untracked() {
                            state.set_label(label_draft.get_untracked());
                        }
                    }}
                />
            </ListItem>
        </List>
    }
}

#[component]
fn SandboxRow(state: State, id: String) -> NodeId {
    let sandbox = {
        let id = id.clone();
        create_memo(move || {
            state.listed.with(|listed| {
                listed
                    .as_ref()
                    .and_then(|listed| listed.sandboxes.iter().find(|sandbox| sandbox.id == id))
                    .cloned()
                    .unwrap_or_default()
            })
        })
    };
    let phase = create_memo(move || sandbox.with(|sandbox| state.phase(sandbox)));
    let name = create_memo(move || sandbox.with(|sandbox| sandbox.name.clone()));
    let detail = create_memo(move || sandbox.with(|sandbox| detail(sandbox, phase.get())));
    let confirming = create_signal(false);
    create_effect(move || {
        if phase.get() != Phase::Stopped {
            confirming.set(false);
        }
    });
    let startable = create_memo(move || phase.get() == Phase::Stopped && !confirming.get());
    let stoppable = create_memo(move || phase.get() == Phase::Running);
    let actionable = create_memo(move || startable.get() || stoppable.get());
    let asking = create_memo(move || confirming.get() && phase.get() == Phase::Stopped);
    let question = create_memo(move || {
        format!(
            "Starting {} bills compute time until it stops. Start it?",
            name.get()
        )
    });
    // Starting and stopping use the viewer's own key and change nothing in the block, so a
    // read-only viewer may do them too.
    let disabled = create_memo(move || state.account().is_none());
    let id = store(id);
    let row_id = move |part: &str| id.with(|id| format!("boat.sandbox.{id}.{part}"));
    let start = move || {
        confirming.set(false);
        state.act(id.with(Clone::clone), Action::Resume);
    };
    let stop = move || state.act(id.with(Clone::clone), Action::Stop);
    let sandbox_id = id.with(Clone::clone);
    view! {
        <Frame
            fill=ColorRole::Control
            radius=Radius::Md
            padding={Padding::symmetric(Space::Lg, Space::Md)}
        >
            <List spacing=SPACING>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                    <ListItem grow=1.0>
                        <List spacing=Space::Xs>
                            <Text weight=Weight::Bold overflow=Overflow::Ellipsis>{name}</Text>
                            <Text style=TextStyle::CAPTION @test_id={row_id("detail")}>
                                {detail}
                            </Text>
                        </List>
                    </ListItem>
                    <Show value={actionable}>
                        <Toolbar>||
                            <Show value={startable}>
                                <Button
                                    label="Start"
                                    glyph=ICON_CIRCLE_PLAY
                                    disabled={disabled}
                                    @test_id={row_id("start")}
                                    on_click={move || confirming.set(true)}
                                />
                            </Show>
                            <Show value={stoppable}>
                                <Button
                                    label="Stop"
                                    glyph=ICON_CIRCLE_STOP
                                    disabled={disabled}
                                    @test_id={row_id("stop")}
                                    on_click={stop}
                                />
                            </Show>
                        </Toolbar>
                    </Show>
                </List>
                <TerminalLine state id={sandbox_id} phase name />
                <Show value={asking}>
                    <List
                        direction=Direction::Horizontal
                        align=Align::Center
                        spacing=SPACING
                        wrap=true
                    >
                        <ListItem grow=1.0 min=SENTENCE_LEAST>
                            <Text style=TextStyle::CAPTION>{question}</Text>
                        </ListItem>
                        <Button
                            label="Start"
                            role=ButtonRole::Primary
                            @test_id={row_id("confirm")}
                            on_click={start}
                        />
                        <Button
                            label="Cancel"
                            @test_id={row_id("cancel")}
                            on_click={move || confirming.set(false)}
                        />
                    </List>
                </Show>
            </List>
        </Frame>
    }
}

/// `Running · default, 4 vCPU, 8 GB · 2001:db8::23`, or why it failed.
fn detail(sandbox: &Sandbox, phase: Phase) -> String {
    let mut parts = vec![phase.label().to_owned()];
    if phase == Phase::Failed
        && let Some(error) = sandbox.error.as_ref().filter(|error| !error.is_empty())
    {
        parts.push(error.clone());
        return parts.join(" · ");
    }
    let size = [
        sandbox.size.clone(),
        sandbox.vcpu.map(|vcpu| format!("{vcpu} vCPU")),
        sandbox.memory_gb.map(|memory| format!("{memory} GB")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    if !size.is_empty() {
        parts.push(size.join(", "));
    }
    if phase == Phase::Running
        && let Some(address) = sandbox.ssh_endpoint.clone().or_else(|| sandbox.ip.clone())
    {
        parts.push(address);
    }
    parts.join(" · ")
}
