use beui::icons::{
    Glyph, ICON_ARROW_LEFT, ICON_CIRCLE_X, ICON_DOWNLOAD, ICON_EXTERNAL_LINK, ICON_FILE,
    ICON_MERGE, ICON_REFRESH_CW, ICON_SPLIT,
};
use beui::reactive::*;
use beui::styled::*;
use beui::{Align, Color32, Direction, NodeId, TextAlign};

use crate::apps::{App, Apps, Stage, Standing};
use crate::detail::Detail;
use crate::github::{Filter, Label, PullRequest, State};
use crate::model::{Loaded, Model};
use crate::time::{now, relative};
use crate::viewer::ImageViewer;

pub(crate) const PADDING: Space = Space::Xl;
const ROW_SPACING: Space = Space::Xs;
pub(crate) const MERGED: Color32 = Color32::from_rgb(163, 113, 247);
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

/// The pull request that is open, over the page it was opened from.
#[component]
fn Reader(model: Model) -> NodeId {
    let first = model.opened.get_untracked();
    let first = first.expect("it is shown while a pull request is open");
    // What it shows stays as it closes.
    let pull_request = create_memo(move || model.opened.get().unwrap_or_else(|| first.clone()));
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
                            label="Back to the pull requests"
                            @test_id="launcher.back"
                            on_click={move || {
                                slide.get().go_back();
                            }}
                        />
                        <Spacer />
                    </List>
                </Frame>
                <ListItem grow=1.0>
                    <Detail model={model} pull_request />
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
            <Show value={move || !error.with(String::is_empty)}>
                <Text color=TextColor::Danger>{error}</Text>
            </Show>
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
        let size = download.get().map(|download| megabytes(download.size));
        match (work.get(), standing.get(), size) {
            (Some(Stage::Downloading { done, total }), _, _) => {
                format!("Downloading {} of {}", megabytes(done), megabytes(total))
            }
            (Some(Stage::Waiting(_) | Stage::Installing(_)), _, _) => {
                "Waiting for Android to install it".to_owned()
            }
            (None, Standing::Looking, _) => String::new(),
            (None, _, None) if matches!(apps.deployed.get(), Loaded::Ready(_)) => {
                "This version has no Android app.".to_owned()
            }
            (None, Standing::Absent, Some(size)) => format!("Not installed · {size}"),
            (None, Standing::Absent, None) => "Not installed".to_owned(),
            (None, Standing::Installed { behind: true }, Some(size)) => match app {
                App::Host => format!("Another build is deployed · {size}"),
                App::Launcher => format!("{size}. The launcher closes as Android replaces it."),
            },
            (None, Standing::Installed { .. }, Some(_)) => "The deployed build".to_owned(),
            (None, Standing::Installed { .. }, None) => "Installed".to_owned(),
        }
    });
    let progress = create_memo(move || match work.get() {
        Some(Stage::Downloading { done, total }) => Some(done as f32 / total.max(1) as f32),
        _ => None,
    });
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

fn megabytes(bytes: u64) -> String {
    format!("{:.0} MB", bytes as f64 / MEGABYTE)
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
            <TextInput
                value={model.query}
                placeholder="Title, author, branch or number"
                label="Filter pull requests"
            />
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
