use be_tool_build_helper_protocol::is_hex;
use beui::icons::{
    Glyph, ICON_ARROW_LEFT, ICON_CIRCLE_X, ICON_DOWNLOAD, ICON_EXTERNAL_LINK, ICON_FILE,
    ICON_GIT_BRANCH, ICON_GIT_COMMIT_HORIZONTAL, ICON_MERGE, ICON_REFRESH_CW, ICON_SPLIT,
};
use beui::reactive::*;
use beui::styled::*;
use beui::{Align, Color32, Direction, NodeId, TextAlign};

use crate::apps::{App, Apps, Stage, Standing};
use crate::commits::{BuildCard, Commits};
use crate::detail::Detail;
use crate::github::{Filter, Label, PullRequest, State};
use crate::model::{Loaded, Model, Opened};
use crate::time::{now, relative};
use crate::viewer::ImageViewer;

pub(crate) const PADDING: Space = Space::Xl;
const ROW_SPACING: Space = Space::Xs;
pub(crate) const MERGED: Color32 = Color32::from_rgb(163, 113, 247);
/// How many of the branches found are listed.
const BRANCHES: usize = 20;
/// The least of a commit's hash that is looked for as one.
const LEAST_HASH: usize = 7;
const MEGABYTE: f64 = 1_000_000.0;

#[component]
pub(crate) fn Launcher(model: Model) -> NodeId {
    let listing = create_memo(move || model.opened.with(Option::is_none));
    view! {
        <List spacing=Space::None>
            <KeepAlive>
                <Show
                    value={listing}
                    fallback={move || view! {
                        <ListItem grow=1.0>
                            <Reader model />
                        </ListItem>
                    }}
                >
                    <ListItem grow=1.0>
                        <KeptHome model />
                    </ListItem>
                </Show>
            </KeepAlive>
            <ImageViewer model={model} />
        </List>
    }
}

/// The pull request or the commits that are open, over the page it was opened from.
#[component]
fn Reader(model: Model) -> NodeId {
    let first = model.opened.get_untracked();
    let first = first.expect("it is shown while something is open");
    // What it shows stays as it closes.
    let shown = create_memo(move || model.opened.get().unwrap_or_else(|| first.clone()));
    let slide = ComponentRef::<BackSlideApi>::new();
    create_effect(move || slide.get().arrive());
    view! {
        <BackSlide
            api=slide
            on_back={move || model.deselect()}
            behind={move || view! {
                <KeptHome model />
            }}
        >
            <List spacing=Space::None>
                <Frame padding={Padding::symmetric(Space::Md, Space::Xs)}>
                    <List direction=Direction::Horizontal spacing=Space::None>
                        <Button
                            icon_only=true
                            glyph=ICON_ARROW_LEFT
                            label="Back"
                            @test_id="launcher.back"
                            on_click={move || {
                                slide.get().go_back();
                            }}
                        />
                        <Spacer />
                    </List>
                </Frame>
                <ListItem grow=1.0>
                    {match shown.get_untracked() {
                        Opened::PullRequest(first) => {
                            let pull_request = create_memo(move || match shown.get() {
                                Opened::PullRequest(pull_request) => pull_request,
                                Opened::Commits(_) => first.clone(),
                            });
                            view! {
                                <Detail model pull_request />
                            }
                        }
                        Opened::Commits(reference) => view! {
                            <Commits model reference />
                        },
                    }}
                </ListItem>
            </List>
        </BackSlide>
    }
}

/// The launcher's first page, one and the same as the page shown and as the page behind an open
/// pull request, so it keeps its scroll and its filter.
#[component]
fn KeptHome(model: Model) -> NodeId {
    view! {
        <Kept>
            <Home model={model} />
        </Kept>
    }
}

#[component]
fn Home(model: Model) -> NodeId {
    let apps = model.apps;
    let error = create_memo(move || match apps.deployed.get() {
        Loaded::Failed(error) => format!("What is deployed is not known. {error}"),
        _ => String::new(),
    });
    let behind =
        create_memo(move || apps.standing(App::Launcher) == Standing::Installed { behind: true });
    view! {
        <Page title="be3 launcher">
            <Section grouped=true>
                <Show value={behind}>
                    <AppRow apps app=App::Launcher label="Another launcher is deployed" />
                </Show>
                <AppRow apps app=App::Host label="be-host" />
            </Section>
            <BuildCard model />
            <Show value={move || !error.with(String::is_empty)}>
                <Text color=TextColor::Danger>{error}</Text>
            </Show>
            <TextInput
                value={Binding::new(model.query, move |query: String| model.search(query))}
                placeholder="Pull request, branch or commit"
                label="Find a pull request, a branch or a commit"
                @test_id="launcher.search"
            />
            <Branches model />
            <PullRequests model />
        </Page>
    }
}

/// An app as it is installed and deployed, and what can be done about it.
#[component]
fn AppRow(apps: Apps, app: App, label: &'static str) -> NodeId {
    let standing = create_memo(move || apps.standing(app));
    let download = create_memo(move || apps.download(app));
    let work = create_memo(move || {
        let work = apps.work.get().filter(|work| work.app == app);
        work.map(|work| work.stage)
    });
    let busy = create_memo(move || {
        apps.work.with(|work| {
            work.as_ref()
                .is_some_and(|work| work.app != app || !work.asks())
        })
    });
    let caption = create_memo(move || {
        if let Some(stage) = work.get() {
            return stage_text(&stage);
        }
        let size = download.get().map(|download| megabytes(download.size));
        match (standing.get(), size) {
            (Standing::Looking, _) => String::new(),
            (_, None) if matches!(apps.deployed.get(), Loaded::Ready(_)) => {
                "This version has no Android app.".to_owned()
            }
            (Standing::Absent, Some(size)) => format!("Not installed · {size}"),
            (Standing::Absent, None) => "Not installed".to_owned(),
            (Standing::Installed { behind: true }, Some(size)) => match app {
                App::Launcher => format!("{size}. The launcher closes as Android replaces it."),
                _ => format!("Another build is deployed · {size}"),
            },
            (Standing::Installed { .. }, Some(_)) => "The deployed build".to_owned(),
            (Standing::Installed { .. }, None) => "Installed".to_owned(),
        }
    });
    let progress = create_memo(move || work.with(|work| work.as_ref().and_then(downloaded)));
    let problem = create_memo(move || match apps.problem.get() {
        Some((failed, problem)) if failed == app => problem,
        _ => String::new(),
    });
    let install = create_memo(move || match standing.get() {
        Standing::Absent if download.with(Option::is_some) => Some("Install"),
        Standing::Installed { behind: true } => Some("Update"),
        _ => None,
    });
    let opens = create_memo(move || {
        app != App::Launcher && matches!(standing.get(), Standing::Installed { .. })
    });
    view! {
        <Frame padding=PADDING>
            <List spacing=Space::Md>
                <List spacing=ROW_SPACING>
                    <Text style=TextStyle::HEADING>{label}</Text>
                    <Text
                        style=TextStyle::CAPTION
                        @test_id={format!("launcher.{}.caption", app.package())}
                    >
                        {caption}
                    </Text>
                </List>
                <Show value={move || progress.with(Option::is_some)}>
                    <Progress value={progress} label="Download" />
                </Show>
                <Show value={move || !problem.with(String::is_empty)}>
                    <Text color=TextColor::Danger>{problem}</Text>
                </Show>
                <Show value={move || install.get().is_some() || opens.get()}>
                    <List direction=Direction::Horizontal spacing=Space::Md>
                        <Show value={move || install.get().is_some()}>
                            <Button
                                label={move || install.get().unwrap_or_default().to_owned()}
                                glyph=ICON_DOWNLOAD
                                role=ButtonRole::Primary
                                disabled={busy}
                                @test_id={format!("launcher.{}.install", app.package())}
                                on_click={move || apps.install(app)}
                            />
                        </Show>
                        <Show value={opens}>
                            <Button
                                label="Open"
                                glyph=ICON_EXTERNAL_LINK
                                @test_id={format!("launcher.{}.open", app.package())}
                                on_click={move || apps.open(app)}
                            />
                        </Show>
                    </List>
                </Show>
            </List>
        </Frame>
    }
}

pub(crate) fn stage_text(stage: &Stage) -> String {
    match stage {
        Stage::Downloading { done, total } => {
            format!("Downloading {} of {}", megabytes(*done), megabytes(*total))
        }
        Stage::Removing(_) => "Waiting for Android to remove the installed build".to_owned(),
        Stage::Waiting(_) | Stage::Installing(_) => "Waiting for Android to install it".to_owned(),
    }
}

/// How much of a download is there, from 0 to 1.
pub(crate) fn downloaded(stage: &Stage) -> Option<f32> {
    match stage {
        Stage::Downloading { done, total } => Some(*done as f32 / (*total).max(1) as f32),
        _ => None,
    }
}

fn megabytes(bytes: u64) -> String {
    format!("{:.0} MB", bytes as f64 / MEGABYTE)
}

/// main, or what is looked for among the branches and the commits, each of which opens to the
/// commits that can be installed.
#[component]
fn Branches(model: Model) -> DynamicSegment<ListItem> {
    let query = create_memo(move || model.query.get().trim().to_lowercase());
    let hash = create_memo(move || {
        query.with(|query| (LEAST_HASH..=40).contains(&query.len()) && is_hex(query))
    });
    let found = create_memo(move || {
        let query = query.get();
        if query.is_empty() {
            return vec!["main".to_owned()];
        }
        let branches = match model.branches.get() {
            Some(Loaded::Ready(branches)) => branches,
            _ => Vec::new(),
        };
        let found = branches.into_iter();
        let found = found.filter(|branch| branch.to_lowercase().contains(&query));
        let commit = hash.get().then(|| query.clone());
        commit.into_iter().chain(found.take(BRANCHES)).collect()
    });
    let failed = create_memo(move || match model.branches.get() {
        Some(Loaded::Failed(error)) => format!("The branches are not known. {error}"),
        _ => String::new(),
    });
    let shown = create_memo(move || !found.with(Vec::is_empty) || !failed.with(String::is_empty));
    let glyph = move |name: &str| match hash.get() && query.with(|query| query == name) {
        true => ICON_GIT_COMMIT_HORIZONTAL,
        false => ICON_GIT_BRANCH,
    };
    view! {
        <Show value={shown}>
            <Section title="Branches">
                <Show value={move || !failed.with(String::is_empty)}>
                    <Text color=TextColor::Danger>{failed}</Text>
                </Show>
                <Collection
                    label="Branches"
                    item={move |name: String| CollectionItem {
                        label: name,
                        ..CollectionItem::default()
                    }}
                    on_open={move |open: CollectionOpen<String>| model.open_commits(open.key)}
                >||
                    <CollectionList
                        keys={found}
                        entry_test_id={|name: String| format!("launcher.branch.{name}")}
                    >|row: CollectionEntryHandle<String>| {
                        let name = row.key;
                        view! {
                            <List
                                direction=Direction::Horizontal
                                align=Align::Center
                                spacing=Space::Md
                            >
                                <Text color=TextColor::Muted>
                                    <Icon glyph={move || glyph(&name.get()).to_owned()} />
                                </Text>
                                <ListItem grow=1.0>
                                    <Text>{name}</Text>
                                </ListItem>
                            </List>
                        }
                    }</CollectionList>
                </Collection>
            </Section>
        </Show>
    }
}

#[component]
fn PullRequests(model: Model) -> NodeId {
    let loading = create_memo(move || model.listing.get() == Loaded::Loading);
    let error = create_memo(move || match model.listing.get() {
        Loaded::Failed(error) => error,
        _ => String::new(),
    });
    let failed = create_memo(move || !error.with(String::is_empty));
    let query = create_memo(move || model.query.get().to_lowercase());
    let visible = model.pull_requests.filter(move |_, pull_request| {
        query.with(|query| query.is_empty() || matches(pull_request, query))
    });
    let empty = create_memo(move || visible.with(Vec::is_empty) && !loading.get() && !failed.get());
    let empty_text =
        create_memo(
            move || match (model.filter.get(), model.query.with(String::is_empty)) {
                (_, false) => "Nothing matches the filter".to_owned(),
                (Filter::Open, true) => "No open pull requests".to_owned(),
                (Filter::Closed, true) => "No closed pull requests".to_owned(),
            },
        );
    view! {
        <Section title="Pull requests">
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <ListItem grow=1.0>
                    <SegmentedControl
                        label="State"
                        options={view! {
                            <ChoiceItem value=Filter::Open label="Open" />
                            <ChoiceItem value=Filter::Closed label="Closed" />
                        }}
                        selected={Binding::new(model.filter, move |filter: Filter| model.show(filter))}
                    />
                </ListItem>
                <Button
                    icon_only=true
                    glyph=ICON_REFRESH_CW
                    label="Refresh"
                    @test_id="launcher.refresh"
                    on_click={move || model.refresh()}
                />
            </List>
            <Show value={loading}>
                <LoadingState label="Loading pull requests" />
            </Show>
            <Show value={failed}>
                <Text color=TextColor::Danger>{error}</Text>
            </Show>
            <Show value={empty}>
                <EmptyState title={empty_text} />
            </Show>
            <Collection
                label="Pull requests"
                item={move |number: u64| {
                    let pull_request = model.pull_requests.get(&number).get();
                    CollectionItem {
                        description: details(&pull_request),
                        label: pull_request.title,
                        ..CollectionItem::default()
                    }
                }}
                on_open={move |open: CollectionOpen<u64>| model.select(open.key)}
            >||
                <CollectionList
                    keys={visible}
                    entry_test_id={|number: u64| format!("launcher.pull_request.{number}")}
                >|row: CollectionEntryHandle<u64>|
                    <PullRequestRow model={model} row />
                </CollectionList>
            </Collection>
        </Section>
    }
}

fn matches(pull_request: &PullRequest, query: &str) -> bool {
    let query = query.trim_start_matches('#');
    pull_request.number.to_string().starts_with(query)
        || pull_request.title.to_lowercase().contains(query)
        || pull_request.author.login.to_lowercase().contains(query)
        || pull_request.branch.to_lowercase().contains(query)
        || pull_request
            .labels
            .iter()
            .any(|label| label.name.to_lowercase().contains(query))
}

fn details(pull_request: &PullRequest) -> String {
    format!(
        "#{} by {} · updated {}",
        pull_request.number,
        pull_request.author.login,
        relative(now(), pull_request.updated)
    )
}

#[component]
fn PullRequestRow(model: Model, row: CollectionEntryHandle<u64>) -> NodeId {
    let pull_request = create_memo(move || model.pull_requests.get(&row.key.get()).get());
    let item = row.item;
    let title = create_memo(move || item.with(|item| item.label.clone()));
    let details = create_memo(move || item.with(|item| item.description.clone()));
    let state = create_memo(move || pull_request.get().state);
    let labels = create_memo(move || pull_request.get().labels);
    view! {
        <List direction=Direction::Horizontal spacing=Space::Md>
            <StateIcon state />
            <ListItem grow=1.0>
                <List spacing=ROW_SPACING>
                    <Text>{title}</Text>
                    <Text style=TextStyle::CAPTION>{details}</Text>
                    <Show value={move || labels.with(|labels| !labels.is_empty())}>
                        <Labels labels={labels} />
                    </Show>
                </List>
            </ListItem>
        </List>
    }
}

#[component]
pub(crate) fn StateIcon(state: Memo<State>) -> NodeId {
    view! {
        <Text
            color={move || match state.get() {
                State::Open => TextColor::Success,
                State::Draft => TextColor::Muted,
                State::Merged => TextColor::Custom(MERGED.into()),
                State::Closed => TextColor::Danger,
            }}
            align=TextAlign::Center
        >
            <Icon glyph={move || state_glyph(state.get()).to_owned()} />
        </Text>
    }
}

pub(crate) fn state_glyph(state: State) -> Glyph {
    match state {
        State::Open => ICON_SPLIT,
        State::Draft => ICON_FILE,
        State::Merged => ICON_MERGE,
        State::Closed => ICON_CIRCLE_X,
    }
}

#[component]
pub(crate) fn Labels(labels: Memo<Vec<Label>>) -> NodeId {
    let keys = create_memo(move || (0..labels.get().len()).collect::<Vec<_>>());
    view! {
        <List direction=Direction::Horizontal wrap=true spacing=Space::Sm>
            <ForEach value={keys}>|index: usize| {
                let label = create_memo(move || labels.get().get(index).cloned());
                view! {
                    <Chip
                        text={move || label.get().map(|label| label.name).unwrap_or_default()}
                        color={move || label.get().map_or(Color32::from_gray(128), |label| label.color)}
                    />
                }
            }</ForEach>
        </List>
    }
}

#[component]
fn Chip(text: Prop<String>, color: Prop<Color32>) -> NodeId {
    let ink = create_memo(move || TextColor::Custom((readable_on(color.get())).into()));
    view! {
        <Frame
            fill={ColorRole::custom(color)}
            radius=Radius::Full
            padding={Padding::symmetric(Space::Sm, Space::Xs2)}
        >
            <Text size=TextSize::Sm color={ink}>{text}</Text>
        </Frame>
    }
}

pub(crate) fn readable_on(background: Color32) -> Color32 {
    let [red, green, blue, _] = background.to_array();
    let luminance = 0.299 * f32::from(red) + 0.587 * f32::from(green) + 0.114 * f32::from(blue);
    if luminance > 150.0 {
        Color32::from_rgb(20, 22, 26)
    } else {
        Color32::WHITE
    }
}
