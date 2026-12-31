use beui::icons::{ICON_DOWNLOAD, ICON_EXTERNAL_LINK, ICON_REFRESH_CW};
use beui::reactive::*;
use beui::styled::*;
use beui::{Align, Direction, NodeId};

use crate::apps::App;
use crate::builds::{Build, Progress};
use crate::github::{Commit, short};
use crate::model::{Loaded, Model};
use crate::time::{now, relative};
use crate::view::{PADDING, downloaded, stage_text};

/// How many of a log's last lines are shown.
const LOG_LINES: usize = 30;

/// The newest commits of a branch, or those up to the commit of a hash, each of which can be
/// installed.
#[component]
pub(crate) fn Commits(model: Model, reference: String) -> NodeId {
    let commits = model.commits(&reference);
    let title = match be_tool_build_helper_protocol::is_commit(&reference) {
        true => short(&reference).to_owned(),
        false => reference.clone(),
    };
    let refreshed = reference.clone();
    let error = create_memo(move || match commits.get() {
        Loaded::Failed(error) => error,
        _ => String::new(),
    });
    let listed = create_memo(move || match commits.get() {
        Loaded::Ready(commits) => commits,
        _ => Vec::new(),
    });
    view! {
        <Scroll>
            <Frame padding={Padding::horizontal(PADDING).bottom(PADDING)}>
                <List spacing=Space::Lg>
                    <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                        <ListItem grow=1.0>
                            <Text style=TextStyle::TITLE>{title}</Text>
                        </ListItem>
                        <Button
                            icon_only=true
                            glyph=ICON_REFRESH_CW
                            label="Reload the commits"
                            on_click={move || model.refresh_commits(&refreshed)}
                        />
                    </List>
                    <BuildNote model />
                    <BuildCard model />
                    <Show value={move || commits.get() == Loaded::Loading}>
                        <LoadingState label="Loading the commits" />
                    </Show>
                    <Show value={move || !error.with(String::is_empty)}>
                        <Text color=TextColor::Danger>{error}</Text>
                    </Show>
                    <ForEach value={listed}>|commit: Commit| {
                        let Commit { sha, title, author, when } = commit;
                        let message = title.clone();
                        let details = format!("{} by {author} · {}", short(&sha), relative(now(), when));
                        view! {
                            <List
                                direction=Direction::Horizontal
                                align=Align::Center
                                spacing=Space::Md
                            >
                                <ListItem grow=1.0>
                                    <List spacing=Space::Xs>
                                        <Text>{message}</Text>
                                        <Text style=TextStyle::CAPTION>{details}</Text>
                                    </List>
                                </ListItem>
                                <InstallCommit model commit={sha} title />
                            </List>
                        }
                    }</ForEach>
                </List>
            </Frame>
        </Scroll>
    }
}

/// What installing the build of a commit does.
#[component]
pub(crate) fn BuildNote(model: Model) -> NodeId {
    let note = create_memo(move || {
        let beside =
            "A commit is installed beside be-host and cannot sync with the deployed server.";
        match model.apps.installed(App::Build) {
            Some(_) => {
                format!(
                    "{beside} It replaces the one installed now. If an older one cannot open its data, uninstall it in Android's settings."
                )
            }
            None => beside.to_owned(),
        }
    });
    view! {
        <Text style=TextStyle::CAPTION @test_id="launcher.note">{note}</Text>
    }
}

/// Installs the build of a commit, or opens it if it is the one installed.
#[component]
pub(crate) fn InstallCommit(
    model: Model,
    commit: Prop<String>,
    title: Prop<String>,
    #[prop(default = false)] plain: bool,
) -> NodeId {
    let commit = commit.memo();
    let title = title.memo();
    let builds = model.builds;
    let installed = create_memo(move || {
        let installed = builds.installed();
        installed.is_some_and(|build| commit.with(|commit| build.commit == *commit))
    });
    let busy = create_memo(move || !installed.get() && commit.with(|commit| builds.busy(commit)));
    view! {
        <Button
            label={move || if installed.get() { "Open" } else { "Install" }.to_owned()}
            glyph={move || (!plain).then_some(if installed.get() { ICON_EXTERNAL_LINK } else { ICON_DOWNLOAD })}
            disabled={busy}
            @test_id={move || commit.with(|commit| format!("launcher.commit.{}", short(commit)))}
            on_click={move || match installed.get_untracked() {
                true => model.apps.open(App::Build),
                false => builds.install(&commit.get_untracked(), &title.get_untracked()),
            }}
        />
    }
}

fn named(build: &Build) -> String {
    format!("{} · {}", build.title, short(&build.commit))
}

/// The build of a commit that is asked for or installed, if there is one.
#[component]
pub(crate) fn BuildCard(model: Model) -> DynamicSegment<ListItem> {
    let (apps, builds) = (model.apps, model.builds);
    let held = create_memo(move || apps.installed(App::Build).is_some());
    let asked = create_memo(move || builds.asked());
    let shown = create_memo(move || held.get() || asked.with(Option::is_some));
    let name = create_memo(move || match asked.get().or_else(|| builds.installed()) {
        Some(build) => named(&build),
        None => "A build that was not installed from here".to_owned(),
    });
    let work = create_memo(move || {
        let work = apps.work.get().filter(|work| work.app == App::Build);
        work.map(|work| work.stage)
    });
    let caption = create_memo(move || {
        if let Some(stage) = work.get() {
            return stage_text(&stage);
        }
        if builds.locked.get() {
            return "The build service asks for its key.".to_owned();
        }
        match (builds.progress.get(), asked.get()) {
            (Some(Progress::Asking), _) => "Asking the build service".to_owned(),
            (Some(Progress::Queued(1)), _) => "Waiting for one other build".to_owned(),
            (Some(Progress::Queued(ahead)), _) => format!("Waiting for {ahead} other builds"),
            (Some(Progress::Building), _) => {
                "Building. It goes on if you leave the launcher.".to_owned()
            }
            (Some(Progress::Lost(_)), _) => "The build could not be asked for.".to_owned(),
            (Some(Progress::Failed(_)), _) => "It was not built.".to_owned(),
            (None, Some(_)) => "Built, not installed".to_owned(),
            (None, None) => "Installed".to_owned(),
        }
    });
    let waits = create_memo(move || {
        let progress = builds.progress.get();
        let building = matches!(
            progress,
            Some(Progress::Asking | Progress::Queued(_) | Progress::Building)
        );
        building || work.with(|work| matches!(work, Some(crate::apps::Stage::Downloading { .. })))
    });
    let done = create_memo(move || work.with(|work| work.as_ref().and_then(downloaded)));
    let problem = create_memo(move || {
        let refused = apps.problem.get().filter(|(app, _)| *app == App::Build);
        match (builds.progress.get(), refused) {
            (Some(Progress::Failed(error) | Progress::Lost(error)), _) => error,
            (_, Some((_, error))) => error,
            _ => String::new(),
        }
    });
    let again = create_memo(
        move || match (builds.progress.get(), work.get(), asked.get()) {
            _ if builds.locked.get() => None,
            (Some(Progress::Failed(_) | Progress::Lost(_)), ..) => Some("Try again"),
            (None, Some(stage), _) if stage.asked() => Some("Install"),
            (None, None, Some(_)) => Some("Install"),
            _ => None,
        },
    );
    let elsewhere = create_memo(move || {
        apps.work
            .with(|work| work.as_ref().is_some_and(|work| work.app != App::Build))
    });
    let log = create_memo(move || {
        builds.log.with(|log| {
            let lines: Vec<&str> = log.lines().collect();
            lines[lines.len().saturating_sub(LOG_LINES)..].join("\n")
        })
    });
    let logged =
        create_memo(move || builds.progress.with(Option::is_some) && !log.with(String::is_empty));
    let log_open = create_signal(false);
    let opens = create_memo(move || held.get() && work.with(Option::is_none));
    view! {
        <Show value={shown}>
            <Section grouped=true>
                <Frame padding=PADDING>
                    <List spacing=Space::Md>
                        <List spacing=Space::Xs>
                            <Text style=TextStyle::HEADING>{name}</Text>
                            <Text style=TextStyle::CAPTION @test_id="launcher.build.caption">
                                {caption}
                            </Text>
                        </List>
                        <Show value={waits}>
                            <Progress value={done} label="Build" />
                        </Show>
                        <Show value={move || !problem.with(String::is_empty)}>
                            <Text color=TextColor::Danger>{problem}</Text>
                        </Show>
                        <Show value={builds.locked}>
                            <KeyForm model />
                        </Show>
                        <Show value={move || again.get().is_some() || opens.get()}>
                            <List direction=Direction::Horizontal spacing=Space::Md>
                                <Show value={move || again.get().is_some()}>
                                    <Button
                                        label={move || again.get().unwrap_or_default().to_owned()}
                                        role=ButtonRole::Primary
                                        disabled={elsewhere}
                                        @test_id="launcher.build.again"
                                        on_click={move || builds.again()}
                                    />
                                </Show>
                                <Show value={opens}>
                                    <Button
                                        label={move || if asked.with(Option::is_some) { "Open the installed one" } else { "Open" }.to_owned()}
                                        glyph=ICON_EXTERNAL_LINK
                                        @test_id="launcher.build.open"
                                        on_click={move || apps.open(App::Build)}
                                    />
                                </Show>
                            </List>
                        </Show>
                        <Show value={logged}>
                            <Disclosure
                                title="Log"
                                size=TextSize::Detail
                                open={log_open}
                                @test_id="launcher.build.log"
                            >
                                <Text size=TextSize::Small family=Family::Mono>{log}</Text>
                            </Disclosure>
                        </Show>
                    </List>
                </Frame>
            </Section>
        </Show>
    }
}

/// Asks for the key of the build service, once.
#[component]
fn KeyForm(model: Model) -> NodeId {
    let key = create_signal(String::new());
    let give = move || model.builds.unlock(&key.get_untracked());
    view! {
        <List spacing=Space::Md>
            <Show value={model.builds.refused}>
                <Text color=TextColor::Danger>"The build service refused that key."</Text>
            </Show>
            <TextInput
                value={key}
                kind=InputKind::Password
                label="Key of the build service"
                placeholder="Key"
                on_submit={move |_: String| give()}
                @test_id="launcher.key"
            />
            <List direction=Direction::Horizontal spacing=Space::None>
                <Button
                    label="Continue"
                    role=ButtonRole::Primary
                    disabled={move || key.with(|key| key.trim().is_empty())}
                    @test_id="launcher.key.give"
                    on_click={give}
                />
                <Spacer />
            </List>
        </List>
    }
}
