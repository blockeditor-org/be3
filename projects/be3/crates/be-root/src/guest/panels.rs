//! The host panels the root's apps place (`ChildContent::Host`, be-sdk-shell's host panel
//! tabs and a menu button's popover): be-host draws its own, and the root draws them itself, as
//! surfaces of its own the size of each place. Its
//! menu opens every one of them the way be-host's does, asking the session's editor to show it
//! (`stack.show-panel`).

use be_lib_layers::Layer;
use be_sdk_api::{ChildId, EditorInstanceId, HostPanel, ScreenId, ViewId};
use be_sdk_root::{Embedded, PanelPlace, PanelReport};
use beui::Vec2;

use super::stack_panel::{BlockStackPanel, StackShown};
use super::*;
use crate::{FIRST_PANEL_LAYER, MENU_SURFACE, PANEL_SURFACES};

/// What names a place among every app's: its placer, its view and its id there.
type PanelKey = (EditorInstanceId, ViewId, ChildId);

/// The statistics a performance panel shows and the memory over time it graphs, which the
/// host's answers set.
type Shown = (Signal<HostStatistics>, Signal<MemoryMinutes>);

/// A host panel the root draws, in one place.
pub(super) struct PanelSurface {
    key: PanelKey,
    panel: HostPanel,
    /// The size of its place, in points, and the pixels per point it is drawn at.
    size: (f32, f32),
    raster: f32,
    /// Whether it shows as a sheet, as its place opens it, and the height that goes on from.
    sheet: Option<u32>,
    surface: BeuiSurface,
    /// What a performance panel shows, once its view was made.
    statistics: Rc<Cell<Option<Shown>>>,
    /// What it says to its placer: the size a menu's rows want, and whether it is done.
    report: Rc<Cell<PanelReport>>,
    /// The apps a Running Apps panel lists, once its view was made.
    apps: Rc<Cell<Option<Signal<AppsListed>>>>,
    /// What a Block Stack State panel shows, once its view was made.
    stack: Rc<Cell<Option<Signal<StackShown>>>>,
}

/// What a Running Apps panel lists: the apps the root runs, and every app its host found staged.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct AppsListed {
    running: Vec<RunningApp>,
    staged: Vec<be_wasm_stack_api::FoundApp>,
}

/// An app the root runs, as its Running Apps panel lists it, as be-host's lists one of its own.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RunningApp {
    /// The staged app's id.
    id: String,
    /// How it is: starting, running, or why it stopped, and in how many instances.
    state: String,
    /// The screens its instances show, each as a line (`screen_line`).
    screens: Vec<String>,
}

/// A screen the app's `instance`th instance shows, counted from 1: the view, its size and scale,
/// and the size it was last painted at. None of the numbers the root names them by, which say
/// nothing to a reader.
fn screen_line(instance: usize, shown: &be_sdk_root::ScreenShown) -> String {
    let size = |size: be_lib_geometry::Vec2| format!("{:.0}x{:.0}", size.x, size.y);
    let painted = match (shown.painted, shown.presented) {
        (Some((width, height)), Some(_)) => format!("drawn {width}x{height} px"),
        _ => "not painted yet".to_owned(),
    };
    format!(
        "instance {instance} · view {} — {} pt @ {:.2}, {painted}{}{}",
        shown.view.0,
        size(shown.logical),
        shown.scale_factor,
        shown
            .used
            .map(|used| format!(" · used {} pt", size(used)))
            .unwrap_or_default(),
        if shown.loading { " · loading" } else { "" },
    )
}

/// What a Running Apps panel lists of `embedding` and the host's staged apps: each app the root
/// runs once, with how many instances run it. The bodies `docked` of the root's own dock are parts
/// of the session's view, which is listed.
fn apps_listed(
    embedding: &be_sdk_root::Embedding,
    docked: &[(Embedded, ScreenId, LayerId)],
) -> AppsListed {
    let mut running: Vec<(RunningApp, usize)> = Vec::new();
    let headless = be_sdk_root::headless::apps();
    for embedded in embedding.apps().iter().chain(&headless) {
        let id = embedded.app();
        let app = running.iter().find(|(app, _)| app.id == id);
        let instance = app.map_or(0, |(_, instances)| *instances) + 1;
        let body = |shown: &&be_sdk_root::ScreenShown| {
            docked.iter().any(|(app, screen, _)| {
                (app.instance(), *screen) == (embedded.instance(), shown.screen)
            })
        };
        let screens: Vec<String> = embedded
            .screens_shown()
            .iter()
            .filter(|shown| !body(shown))
            .map(|shown| screen_line(instance, shown))
            .collect();
        if let Some((app, instances)) = running.iter_mut().find(|(app, _)| app.id == id) {
            *instances += 1;
            app.screens.extend(screens);
            continue;
        }
        let state = match (embedded.failure(), embedded.started()) {
            (Some(why), _) => why,
            (None, true) => "running".to_owned(),
            (None, false) => "starting".to_owned(),
        };
        running.push((RunningApp { id, state, screens }, 1));
    }
    // The block stack's instance the root reaches, which it spawns again in place of one that
    // stops (`run_stack`).
    if let Some(stack) = be_sdk_root::stack::reach() {
        let state = stack.failure().unwrap_or_else(|| "running".to_owned());
        running.push((
            RunningApp {
                id: be_wasm_stack_api::STAGED_APP.to_owned(),
                state,
                screens: Vec::new(),
            },
            1,
        ));
    }
    AppsListed {
        running: running
            .into_iter()
            .map(|(app, instances)| match instances {
                1 => app,
                _ => RunningApp {
                    state: format!("{} · {instances} instances", app.state),
                    ..app
                },
            })
            .collect(),
        staged: be_sdk_root::staged_apps(),
    }
}

/// The apps the root runs, as be-host's Running Apps panel shows its own: how many, and each
/// with how it is, Kill and Crash, which `stop` asks for (`true` to crash); then every app the
/// host found staged, as be-host lists those it discovered.
#[component]
fn RunningAppsPanel(apps: Signal<AppsListed>, stop: Callback<(String, bool)>) -> NodeId {
    let ids = create_memo(move || {
        apps.with(|apps| {
            apps.running
                .iter()
                .map(|app| app.id.clone())
                .collect::<Vec<_>>()
        })
    });
    let running = create_memo(move || format!("Running ({})", ids.with(Vec::len)));
    let staged = create_memo(move || apps.with(|apps| apps.staged.clone()));
    let staged_heading = create_memo(move || format!("Staged ({})", staged.with(Vec::len)));
    let staged_rows = create_memo(move || {
        staged.with(|staged| {
            staged
                .iter()
                .map(|app| format!("{} {} ({})", app.id, app.version, app.name))
                .collect::<Vec<_>>()
        })
    });
    view! {
        <Page>
            <Section title={running}>
                <ForEach
                    value={ids}
                    fallback={|| view! {
                        <Text style=TextStyle::CAPTION>"no apps are running"</Text>
                    }}
                >|id: String| {
                    let key = id.clone();
                    let state = create_memo(move || {
                        apps.with(|apps| {
                            apps.running
                                .iter()
                                .find(|app| app.id == key)
                                .map(|app| app.state.clone())
                                .unwrap_or_default()
                        })
                    });
                    let screens_of = id.clone();
                    let screens = create_memo(move || {
                        apps.with(|apps| {
                            apps.running
                                .iter()
                                .find(|app| app.id == screens_of)
                                .map(|app| app.screens.clone())
                                .unwrap_or_default()
                        })
                    });
                    let (kill, crash) = (id.clone(), id.clone());
                    let kill_id = format!("debug.apps.kill.{id}");
                    let crash_id = format!("debug.apps.crash.{id}");
                    view! {
                        <List direction=Direction::Vertical spacing=Space::Xs>
                            <List
                                direction=Direction::Horizontal
                                align=Align::Center
                                spacing=Space::Md
                            >
                                <Text size=TextSize::Name>{id}</Text>
                                <ListItem grow=1.0>
                                    <Text style=TextStyle::CAPTION>{state}</Text>
                                </ListItem>
                                <Button
                                    label="Kill"
                                    @test_id={kill_id}
                                    on_click={move || stop.call((kill.clone(), false))}
                                />
                                <Button
                                    label="Crash"
                                    @test_id={crash_id}
                                    on_click={move || stop.call((crash.clone(), true))}
                                />
                            </List>
                            <ForEach value={screens}>|line: String|
                                <Text style=TextStyle::CAPTION>{line}</Text>
                            </ForEach>
                        </List>
                    }
                }</ForEach>
            </Section>
            <Section title={staged_heading}>
                <ForEach value={staged_rows}>|row: String|
                    <Text>{row}</Text>
                </ForEach>
            </Section>
        </Page>
    }
}

/// Where the root's menu and a menu panel send what is picked in them, and what they show
/// first: the one way both are built (`MenuParts::view`), so both follow the host's view of the
/// block stack and its saving as they change (`Root::menus_show`).
#[derive(Clone)]
pub(super) struct MenuParts {
    /// The surface drawing it, by which its signals are found again.
    surface: u32,
    core: RootView,
    saving: SavingState,
    wanted: Rc<RefCell<Option<Asking>>>,
    close_wanted: Rc<Cell<bool>>,
    panel_asked: Rc<Cell<Option<HostPanel>>>,
    menu_shows: MenuShows,
    redraw: Redraw,
}

impl MenuParts {
    /// The menu, made in the scope of the view drawing it, in its `shape`: behind its button,
    /// or a menu panel's rows or sheet.
    pub(super) fn view(self, shape: MenuShape) -> NodeId {
        let Self {
            surface,
            core,
            saving,
            wanted,
            close_wanted,
            panel_asked,
            menu_shows,
            redraw,
        } = self;
        let wakes = redraw.clone();
        let want = Callback::new(move |asking: Asking| {
            *wanted.borrow_mut() = Some(asking);
            wakes.ask();
        });
        let closes = redraw.clone();
        let close = Callback::new(move |()| {
            close_wanted.set(true);
            closes.ask();
        });
        let panel = Callback::new(move |shown: HostPanel| {
            panel_asked.set(Some(shown));
            redraw.ask();
        });
        let core = create_signal(core);
        let saving = create_signal(saving);
        menu_shows.borrow_mut().push((surface, core, saving));
        view! {
            <HostMenu
                core={core}
                saving={saving}
                want={want}
                close={close}
                panel={panel}
                shape={shape}
            />
        }
    }
}

impl Root {
    /// What its menu drawn on `surface` is made of: the host's views as they are now, and where
    /// its picks go.
    pub(super) fn menu_parts(&self, surface: u32) -> MenuParts {
        MenuParts {
            surface,
            core: self.core.borrow().clone(),
            saving: self.saving_now.borrow().clone(),
            wanted: Rc::clone(&self.wanted),
            close_wanted: Rc::clone(&self.close_wanted),
            panel_asked: Rc::clone(&self.panel_asked),
            menu_shows: Rc::clone(&self.menu_shows),
            redraw: self.redraw.clone(),
        }
    }

    /// Shows `core` and `saving`, the host's views as they changed, in every menu drawn: its
    /// own and each menu panel.
    pub(super) fn menus_show(&self, core: Option<&RootView>, saving: Option<&SavingState>) {
        let shows = self.menu_shows.borrow().clone();
        for (surface, shown_core, shown_saving) in shows {
            let set = || {
                if let Some(core) = core {
                    shown_core.set(core.clone());
                }
                if let Some(saving) = saving {
                    shown_saving.set(saving.clone());
                }
            };
            match surface {
                MENU_SURFACE => {
                    if let Some(menu) = &mut *self.menu.borrow_mut() {
                        menu.enter(set);
                    }
                }
                _ => {
                    let mut panels = self.panels.borrow_mut();
                    if let Some(held) = panels.iter_mut().find(|held| held.surface.id() == surface)
                    {
                        held.surface.enter(set);
                    }
                }
            }
        }
    }

    /// Draws each host panel placed now (`places`) on a surface of its own the size of its
    /// place, made as it is first placed and let go of once it is no longer, and answers the
    /// layers showing them, each by its place, with its top left at its surface's origin.
    pub(super) fn settle_panels(
        &self,
        places: &[PanelPlace],
        docked: &[(Embedded, ScreenId, LayerId)],
    ) -> Vec<(PanelKey, Layer, PanelReport)> {
        let gone: Vec<PanelSurface> = {
            let mut panels = self.panels.borrow_mut();
            let (kept, gone) = std::mem::take(&mut *panels).into_iter().partition(|held| {
                places.iter().any(|place| {
                    (place.key(), place.panel, place.sheet) == (held.key, held.panel, held.sheet)
                })
            });
            *panels = kept;
            gone
        };
        for held in gone {
            self.let_go_panel(held);
        }
        for place in places {
            let size = (place.size.x.max(1.0), place.size.y.max(1.0));
            let pixels = (
                be_sdk_root::pixels_over(size.0, place.raster),
                be_sdk_root::pixels_over(size.1, place.raster),
            );
            {
                let mut panels = self.panels.borrow_mut();
                if let Some(held) = panels.iter_mut().find(|held| held.key == place.key()) {
                    if (held.size, held.raster) != (size, place.raster) {
                        held.size = size;
                        held.raster = place.raster;
                        held.surface.resize(pixels, place.raster);
                    }
                    continue;
                }
            }
            if let Some(panel) = self.open_panel(place, docked, size, pixels) {
                self.panels.borrow_mut().push(panel);
            }
        }
        let mut layers = Vec::new();
        for held in self.panels.borrow_mut().iter_mut() {
            held.surface.frame();
            let id = held.surface.id();
            layers.push((
                held.key,
                held.surface
                    .layer(LayerId(FIRST_PANEL_LAYER + u64::from(id)), pos2(0.0, 0.0)),
                held.report.get(),
            ));
        }
        layers
    }

    /// Once what its Running Apps panels list changed (`apps_changed`, which be-sdk-root's
    /// `when_apps_change` sets as an app starts or stops, or the screens one shows change): says
    /// what of that no place does (`tell_stopped`), and shows every Running Apps panel what it lists
    /// now.
    pub(super) fn settle_apps(&self) {
        if !self.apps_changed.take() {
            return;
        }
        self.tell_stopped();
        let docked = self.with_children(|children| children.docked_screens());
        let listed = apps_listed(&self.embedding.borrow(), &docked.unwrap_or_default());
        for held in self.panels.borrow_mut().iter_mut() {
            if let Some(apps) = held.apps.get() {
                let listed = listed.clone();
                held.surface.enter(|| apps.set(listed));
            }
        }
    }

    /// Says in a toast what the person sees nowhere else of the apps the session runs: that one's
    /// last changes may be lost, as it had yet to finish closing an editor, and what is opened no
    /// more (`be_sdk_root::take_unsaid`).
    fn tell_stopped(&self) {
        for name in self.embedding.borrow_mut().take_given_up() {
            self.toast_failure(
                &format!("{name} did not finish closing"),
                "Its last changes may be lost.",
            );
        }
        for why in be_sdk_root::take_unsaid() {
            let (what, why) = why.split_once(": ").unwrap_or((&why, ""));
            self.toast_failure(what, why);
        }
    }

    /// Lets go of every panel, as when the session's editor that placed them goes.
    pub(super) fn let_go_panels(&self) {
        let gone = std::mem::take(&mut *self.panels.borrow_mut());
        for held in gone {
            self.let_go_panel(held);
        }
    }

    /// Lets go of `held`: its menu's signals, and its watch of the host's statistics, which the
    /// host stops once no panel watches them.
    fn let_go_panel(&self, held: PanelSurface) {
        let id = held.surface.id();
        self.menu_shows
            .borrow_mut()
            .retain(|(surface, ..)| *surface != id);
        if held.panel == HostPanel::BlockStack {
            let watchers = self.stack_watchers.get().saturating_sub(1);
            self.stack_watchers.set(watchers);
            if watchers == 0 {
                self.stack_following.take();
            }
        }
        if held.panel == HostPanel::Performance {
            let watchers = self.statistics_watchers.get().saturating_sub(1);
            self.statistics_watchers.set(watchers);
            if watchers == 0 {
                be_wasm_ops::guest::spawn(async {
                    // A host that cannot hear it has stopped, which the root hears from its
                    // frames.
                    let _ = host::watch_statistics(false).await;
                });
            }
        }
    }

    /// A surface drawing `place`'s panel at `pixels`, numbered after the last one made.
    fn open_panel(
        &self,
        place: &PanelPlace,
        docked: &[(Embedded, ScreenId, LayerId)],
        size: (f32, f32),
        pixels: (u32, u32),
    ) -> Option<PanelSurface> {
        let beui = self.beui.borrow().clone()?;
        let id = PANEL_SURFACES + self.panels_made.get();
        self.panels_made.set(self.panels_made.get() + 1);
        let statistics: Rc<Cell<Option<Shown>>> = Rc::default();
        let shown = Rc::clone(&statistics);
        let apps: Rc<Cell<Option<Signal<AppsListed>>>> = Rc::default();
        let listed = Rc::clone(&apps);
        let first_apps = match place.panel {
            HostPanel::Apps => apps_listed(&self.embedding.borrow(), docked),
            _ => AppsListed::default(),
        };
        let stack: Rc<Cell<Option<Signal<StackShown>>>> = Rc::default();
        let stack_shown = Rc::clone(&stack);
        let first_stack = StackShown {
            state: None,
            saving: self.saving_now.borrow().clone(),
        };
        let (asked, wakes_stop) = (Rc::clone(&self.apps_asked), self.redraw.clone());
        let (toasts, own) = (Rc::clone(&self.toasts), Rc::clone(&self.own_toasts));
        let wakes_copied = self.redraw.clone();
        let copies = move |()| {
            let wake = wakes_copied.clone();
            copy_performance_report(Rc::clone(&toasts), Rc::clone(&own), move || wake.ask());
        };
        let recording: Rc<Cell<Option<Signal<Option<Recording>>>>> = Rc::default();
        let recorded = Rc::clone(&recording);
        let (close_wanted, wakes_quit) = (Rc::clone(&self.close_wanted), self.redraw.clone());
        let quits = move |()| {
            close_wanted.set(true);
            wakes_quit.ask();
        };
        let panel = place.panel;
        let menu = self.menu_parts(id);
        let report: Rc<Cell<PanelReport>> = Rc::default();
        // What the menu says of itself reaches its placer with the next settle, which a frame
        // brings.
        let (said, wakes, sheet) = (Rc::clone(&report), self.redraw.clone(), place.sheet);
        let shape = move || {
            let (sized, wakes_sized) = (Rc::clone(&said), wakes.clone());
            let wants = Callback::new(move |size: Vec2| {
                let mut now = sized.get();
                if now.size != Some(size) {
                    now.size = Some(size);
                    sized.set(now);
                    wakes_sized.ask();
                }
            });
            let (said, wakes) = (Rc::clone(&said), wakes.clone());
            let done = Callback::new(move |()| {
                let mut now = said.get();
                if !now.done {
                    now.done = true;
                    said.set(now);
                    wakes.ask();
                }
            });
            match sheet {
                Some(stands) => MenuShape::Sheet {
                    stands,
                    wants,
                    done,
                },
                None => MenuShape::Rows { wants, done },
            }
        };
        let mut surface = BeuiSurface::new(
            &beui,
            id,
            pixels,
            place.raster,
            self.redraw.heeds(),
            move || match panel {
                HostPanel::Performance => {
                    let statistics = create_signal(HostStatistics {
                        generation: 0,
                        performance: Vec::new(),
                        memory: Vec::new(),
                        memory_file: None,
                    });
                    let history = create_signal(MemoryMinutes::default());
                    shown.set(Some((statistics, history)));
                    let recording = create_signal(None);
                    recorded.set(Some(recording));
                    view! {
                        <Root>
                            <StatisticsPanel
                                statistics={statistics}
                                history={history}
                                recording={recording}
                                on_copy={Callback::new(copies)}
                                on_quit={Callback::new(quits)}
                            />
                        </Root>
                    }
                }
                // A sheet's scrim shows its placer beneath it.
                HostPanel::Menu if sheet.is_some() => view! {
                    <Root clear_color=ColorRole::None>{menu.view(shape())}</Root>
                },
                HostPanel::Menu => view! {
                    <Root>{menu.view(shape())}</Root>
                },
                HostPanel::Apps => {
                    let apps = create_signal(first_apps);
                    listed.set(Some(apps));
                    let stop = Callback::new(move |(app, crash): (String, bool)| {
                        asked.borrow_mut().push((app, crash));
                        wakes_stop.ask();
                    });
                    view! {
                        <Root>
                            <RunningAppsPanel apps={apps} stop={stop} />
                        </Root>
                    }
                }
                HostPanel::BlockStack => {
                    let shown = create_signal(first_stack);
                    stack_shown.set(Some(shown));
                    view! {
                        <Root>
                            <BlockStackPanel shown={shown} />
                        </Root>
                    }
                }
            },
        )
        .ok()?;
        // Shown in its place among the session's views, Tab walks on out of it.
        surface.hand_tab_on();
        if let Some(recording) = recording.take() {
            self.watch_statistics();
            self.show_recording(id, recording);
        }
        if panel == HostPanel::BlockStack {
            self.watch_stack_state();
        }
        Some(PanelSurface {
            key: place.key(),
            panel,
            size,
            raster: place.raster,
            sheet: place.sheet,
            surface,
            statistics,
            report,
            apps,
            stack,
        })
    }

    /// Shows the performance panel `panel` how its host records.
    fn show_recording(&self, panel: u32, shown: Signal<Option<Recording>>) {
        let (panels, redraw) = (Rc::clone(&self.panels), self.redraw.clone());
        be_wasm_ops::guest::spawn(async move {
            let Ok(recording) = host::recording().await else {
                return;
            };
            let mut panels = panels.borrow_mut();
            let mut panels = panels.iter_mut();
            if let Some(held) = panels.find(|held| held.surface.id() == panel) {
                held.surface.enter(|| shown.set(recording));
                redraw.ask();
            }
        });
    }

    /// Counts another watcher of the host's statistics: the first asks the host to keep them,
    /// and the feeds that hand them to every performance panel run while any watches.
    fn watch_statistics(&self) {
        let watchers = self.statistics_watchers.get() + 1;
        self.statistics_watchers.set(watchers);
        if watchers == 1 {
            be_wasm_ops::guest::spawn(async {
                // A host that cannot hear it has stopped, which the root hears from its frames.
                let _ = host::watch_statistics(true).await;
            });
        }
        if !self.statistics_fed.replace(true) {
            be_wasm_ops::guest::spawn(feed_statistics(
                Rc::clone(&self.panels),
                Rc::clone(&self.statistics_watchers),
                Rc::clone(&self.statistics_fed),
            ));
        }
        if !self.memory_fed.replace(true) {
            be_wasm_ops::guest::spawn(feed_memory(
                Rc::clone(&self.panels),
                Rc::clone(&self.statistics_watchers),
                Rc::clone(&self.memory_fed),
            ));
        }
    }

    /// Counts another Block Stack State panel: the first follows what the stack the root reaches
    /// says of its state (`stack.state`), handing each change to every such panel, until the
    /// last goes.
    fn watch_stack_state(&self) {
        self.stack_watchers.set(self.stack_watchers.get() + 1);
        if self.stack_following.borrow().is_some() {
            return;
        }
        let panels = Rc::downgrade(&self.panels);
        let following = be_sdk_root::stack::follow(
            |stack, seen| Some(stack.state(seen)),
            |state| state.generation,
            move |heard| {
                let Some(panels) = panels.upgrade() else {
                    return;
                };
                let state = match heard {
                    be_sdk_root::stack::Heard::Said(state) => Some(state),
                    // Another stack, or none, has said nothing yet.
                    _ => None,
                };
                stack_panels_show(&panels, |shown| shown.state = state.clone());
            },
        );
        *self.stack_following.borrow_mut() = Some(following);
    }

    /// Changes what every Block Stack State panel shows with `change`.
    pub(super) fn stack_panels_show(&self, change: impl Fn(&mut StackShown)) {
        stack_panels_show(&self.panels, change);
    }

    /// Asks the session's editor to show the host's panel `panel`, as be-host asks its shell
    /// (`stack.show-panel`): it places it, and the root draws it there.
    pub(super) fn show_panel(&self, panel: HostPanel) {
        let Some((instance, editor)) = self.session_editor() else {
            return;
        };
        let shown = be_sdk_root::stack::reached(|stack| {
            stack.show_panel(instance, editor, be_wasm_ops::encode(&panel))
        });
        be_wasm_ops::guest::spawn(async move {
            // A host that stopped answering stops the root too.
            let _ = shown.await;
        });
    }

    /// Hands each panel what the root's router delivered to it.
    pub(super) fn panels_heard(&self, own: &[Delivery]) {
        for held in self.panels.borrow_mut().iter_mut() {
            held.surface.input(own);
        }
    }

    /// When the panels want their next frame.
    pub(super) fn panels_next(&self) -> Option<Duration> {
        self.panels
            .borrow()
            .iter()
            .filter_map(|held| held.surface.next())
            .min()
    }

    /// Runs `each` on the surface of every host panel it draws.
    pub(super) fn each_panel_surface(&self, each: &mut dyn FnMut(&mut BeuiSurface)) {
        for held in self.panels.borrow_mut().iter_mut() {
            each(&mut held.surface);
        }
    }

    /// What each panel painted last, by its surface's id.
    pub(super) fn panels_painted(&self) -> Vec<(u64, Painting)> {
        self.panels
            .borrow()
            .iter()
            .flat_map(|held| held.surface.paintings())
            .collect()
    }
}

/// The signals of each menu drawn, by the surface drawing it (`MENU_SURFACE` for the root's
/// own): what `Root::menus_show` sets as the host's views change.
pub(super) type MenuShows = Rc<RefCell<Vec<(u32, Signal<RootView>, Signal<SavingState>)>>>;

/// Hands each change of the host's statistics to every performance panel in `panels` while
/// `watchers` counts any, then says it stopped (`fed`). It holds only what it hands them to.
async fn feed_statistics(
    panels: Rc<RefCell<Vec<PanelSurface>>>,
    watchers: Rc<Cell<u32>>,
    fed: Rc<Cell<bool>>,
) {
    let mut seen = 0;
    while let Ok(statistics) = host::statistics(seen).await {
        if watchers.get() == 0 {
            break;
        }
        seen = statistics.generation;
        for held in panels.borrow_mut().iter_mut() {
            if let Some((shown, _)) = held.statistics.get() {
                let statistics = statistics.clone();
                held.surface.enter(|| shown.set(statistics));
            }
        }
    }
    fed.set(false);
}

/// Changes what every Block Stack State panel in `panels` shows with `change`.
fn stack_panels_show(panels: &RefCell<Vec<PanelSurface>>, change: impl Fn(&mut StackShown)) {
    for held in panels.borrow_mut().iter_mut() {
        if let Some(shown) = held.stack.get() {
            held.surface.enter(|| shown.update(|shown| change(shown)));
        }
    }
}

/// Hands each change of the host's memory over time to every performance panel in `panels`
/// while `watchers` counts any, as `feed_statistics` does: they change once a minute, the
/// statistics every frame, so it is a feed of its own.
async fn feed_memory(
    panels: Rc<RefCell<Vec<PanelSurface>>>,
    watchers: Rc<Cell<u32>>,
    fed: Rc<Cell<bool>>,
) {
    let mut seen = 0;
    while let Ok(history) = host::memory_history(seen).await {
        if watchers.get() == 0 {
            break;
        }
        seen = history.generation;
        for held in panels.borrow_mut().iter_mut() {
            if let Some((_, shown)) = held.statistics.get() {
                let history = history.clone();
                held.surface.enter(|| shown.set(history));
            }
        }
    }
    fed.set(false);
}
