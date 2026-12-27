use beui::icons::Glyph;
#[cfg(target_os = "android")]
use beui::icons::ICON_ARROW_LEFT;
use beui::icons::{
    ICON_CIRCLE_X, ICON_FILE, ICON_MERGE, ICON_REFRESH_CW, ICON_SCAN_SEARCH, ICON_SEARCH,
    ICON_SPLIT,
};
use beui::native::Document;
use beui::native::with_document;
use beui::reactive::*;
use beui::styled::*;
use beui::{Color32, NodeId};

use crate::actions::MainActions;
#[cfg(target_os = "android")]
use crate::detail::{Detail, placeholder};
use crate::github::{Filter, Label, PullRequest, State};
use crate::model::{Loaded, Model};
use crate::time::{now, relative};
use crate::viewer::ImageViewer;
#[cfg(not(target_os = "android"))]
use crate::workspace::Workspace;
use beui::TextAlign;
use beui::{Align, Direction};

#[cfg(not(target_os = "android"))]
const SIDEBAR_WIDTH: f32 = 380.0;
pub(crate) const PADDING: Space = Space::Xl;
const SPACING: Space = Space::Md;
const ROW_SPACING: Space = Space::Xs;
pub(crate) const MERGED: Color32 = Color32::from_rgb(163, 113, 247);
#[cfg(not(target_os = "android"))]
const CURRENT: &str = "last run";
#[cfg(target_os = "android")]
const CURRENT: &str = "installed";

#[cfg(target_os = "android")]
#[component]
pub(crate) fn Launcher(model: Model) -> NodeId {
    let listing = create_memo(move || model.opened.with(Vec::is_empty));
    let opened = create_memo(move || {
        model.opened.with(|opened| {
            opened
                .iter()
                .map(|pull_request| pull_request.number)
                .collect::<Vec<u64>>()
        })
    });
    let theme = use_theme();
    let page = theme.background;
    view! {
        <List spacing=Space::None>
            <KeepAlive>
                <Show
                    value={listing}
                    fallback={move || {
                        // It slides in once it is there.
                        let slide = ComponentRef::<BackSlideApi>::new();
                        create_effect(move || slide.get().arrive());
                        view! {
                            <ListItem grow=1.0>
                                <BackSlide
                                    api=slide
                                    on_back={move || model.deselect()}
                                    behind={move || view! {
                                        <KeptSidebar model />
                                    }}
                                >
                                    <Frame fill={ColorRole::custom(page)}>
                                        <List spacing=Space::None>
                                            <Frame
                                                padding={Padding::symmetric(Space::Md, Space::Xs)}
                                            >
                                                <Button
                                                    icon_only=true
                                                    glyph=ICON_ARROW_LEFT
                                                    label="Back to the pull requests"
                                                    on_click={move || {
                                                        slide.get().go_back();
                                                    }}
                                                />
                                            </Frame>
                                            <ForEach value={opened}>|number: u64| {
                                                let pull_request = create_memo(move || {
                                                    model.opened.with(|opened| {
                                                        opened
                                                            .iter()
                                                            .find(|pull_request| pull_request.number == number)
                                                            .cloned()
                                                            .unwrap_or_else(|| placeholder(number))
                                                    })
                                                });
                                                view! {
                                                    <ListItem grow=1.0>
                                                        <Detail model={model} pull_request />
                                                    </ListItem>
                                                }
                                            }</ForEach>
                                        </List>
                                    </Frame>
                                </BackSlide>
                            </ListItem>
                        }
                    }}
                >
                    <ListItem grow=1.0>
                        <KeptSidebar model />
                    </ListItem>
                </Show>
            </KeepAlive>
            <ImageViewer model={model} />
        </List>
    }
}

/// The list of pull requests, one and the same as the page shown and as the page behind an open
/// one, so it keeps its scroll and its filter.
#[cfg(target_os = "android")]
#[component]
fn KeptSidebar(model: Model) -> NodeId {
    view! {
        <Kept>
            <Sidebar model={model} />
        </Kept>
    }
}

#[cfg(not(target_os = "android"))]
#[component]
pub(crate) fn Launcher(model: Model) -> NodeId {
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <ListItem length=SIDEBAR_WIDTH>
                <Frame fill=ColorRole::Surface>
                    <Sidebar model={model} />
                </Frame>
            </ListItem>
            <Separator direction=Direction::Vertical />
            <ListItem grow=1.0>
                <Frame>
                    <Workspace model />
                </Frame>
            </ListItem>
            <ImageViewer model={model} />
        </List>
    }
}

#[component]
fn Sidebar(model: Model) -> NodeId {
    let repository = create_memo(move || match model.repository.get() {
        Loaded::Loading => "Connecting to GitHub".to_owned(),
        Loaded::Ready(name) => name,
        Loaded::Failed(error) => error,
    });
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
    let refresh = move || model.refresh_list();
    let query = model.query;
    view! {
        <List spacing=Space::None>
            <Frame padding=PADDING>
                <List spacing=SPACING>
                    <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                        <ListItem grow=1.0>
                            <List spacing=Space::Xs2>
                                <Text style=TextStyle::HEADING>"Pull requests"</Text>
                                <Text style=TextStyle::CAPTION>{repository}</Text>
                            </List>
                        </ListItem>
                        <Button
                            icon_only=true
                            glyph=ICON_SCAN_SEARCH
                            label="Open the inspector"
                            on_click={|| with_document(Document::open_inspector)}
                        />
                        <Button
                            icon_only=true
                            glyph=ICON_REFRESH_CW
                            label="Refresh"
                            on_click={refresh}
                        />
                    </List>
                    <MainActions model={model} />
                    <SegmentedControl
                        label="State"
                        options={view! {
                            <ChoiceItem value=Filter::Open label="Open" />
                            <ChoiceItem value=Filter::Closed label="Closed" />
                        }}
                        selected={Binding::new(model.filter, move |filter: Filter| model.show(filter))}
                    />
                    <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                        <Text color=TextColor::Muted align=TextAlign::Center>
                            <Icon glyph=ICON_SEARCH />
                        </Text>
                        <ListItem grow=1.0>
                            <TextInput
                                value={query}
                                placeholder="Filter by title, author, branch or number"
                                label="Filter pull requests"
                            />
                        </ListItem>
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
                </List>
            </Frame>
            <ListItem grow=1.0>
                <Scroll>
                    <Frame padding={Padding::horizontal(PADDING).bottom(PADDING)}>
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
                            current={model.selection}
                            on_open={move |open: CollectionOpen<u64>| model.select(open.key, open.beside)}
                        >||
                            <CollectionList
                                keys={visible}
                                entry_test_id={|number: u64| format!("launcher.pull_request.{number}")}
                            >|row: CollectionEntryHandle<u64>|
                                <PullRequestRow model={model} row />
                            </CollectionList>
                        </Collection>
                    </Frame>
                </Scroll>
            </ListItem>
        </List>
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
    let checked_out = create_memo(move || model.current(&pull_request.get()));
    view! {
        <List direction=Direction::Horizontal spacing=Space::Md>
            <StateIcon state />
            <ListItem grow=1.0>
                <List spacing=ROW_SPACING>
                    <Text>{title}</Text>
                    <Text style=TextStyle::CAPTION>{details}</Text>
                    <Show
                        value={move || labels.with(|labels| !labels.is_empty()) || checked_out.get()}
                    >
                        <Labels labels={labels} checked_out={checked_out} />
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
pub(crate) fn Labels(labels: Memo<Vec<Label>>, checked_out: Memo<bool>) -> NodeId {
    let theme = use_theme();
    let keys = create_memo(move || (0..labels.get().len()).collect::<Vec<_>>());
    view! {
        <List direction=Direction::Horizontal spacing=Space::Sm>
            <Show value={checked_out}>
                <Chip text=CURRENT color={move || resolve_color(theme.accent.get())} />
            </Show>
            <ForEach value={keys}>|index: usize| {
                let label = create_memo(move || labels.get().get(index).cloned());
                view! {
                    <Chip
                        text={move || label.get().map(|label| label.name).unwrap_or_default()}
                        color={move || label.get().map_or(Color32::from_gray(128), |label| label.color)}
                    />
                }
            }</ForEach>
            <Spacer />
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
