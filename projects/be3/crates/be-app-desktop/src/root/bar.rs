use be_lib_stable_hash::State;
use be_sdk_beui::LiveExt;
use std::hash::BuildHasher;
use std::time::Duration;

use be_sdk_beui::be_block::DisplaySettings;
use be_sdk_beui::beui::datetime::{HourCycle, SECONDS_PER_DAY, Time};
use be_sdk_beui::beui::dock::styled::{DockBarGrip, DockBarSurface};
use be_sdk_beui::beui::dock::{
    DockAlign, DockBar, DockBarPlacement, DockEdge, DockNode, TabId, use_dock_bar,
};
use be_sdk_beui::beui::icons::{ICON_KEYBOARD, ICON_REFRESH_CW};
use be_sdk_beui::beui::reactive::toggle_keyboard;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{NodeId, Pos2, Rect, Vec2};
use be_sdk_beui::desktop::Desktop;
use be_sdk_beui::{HostDisplay, SettingsExt, utc_offset};
use be_sdk_shell::{SHELL_BARS, Workspace};

use super::clock::ClockButton;
use super::layouts::{LayoutButton, Layouts};
use super::notifications::DesktopNotifications;
use super::programs_panel::{ProgramsPanel, ProgramsPanelButton};
use super::rotate::RotateButton;
use super::status::{Status, StatusButton};
use super::tray::TrayItems;
use super::windows::{DeskWindows, WindowChips};
use beui::{Align, Direction, Placement};

/// How many monitors' names are told apart.
const MONITORS: u64 = 1 << 32;
const STATUS_SPACING: Space = Space::Xs2;
/// What a bar floating at an edge keeps from it.
const OVER_GAP: Space = Space::Md;
const SECONDS_PER_MINUTE: u64 = 60;

pub(crate) fn local_minutes(unix: Duration) -> u32 {
    let seconds = i64::try_from(unix.as_secs()).unwrap_or(0) + i64::from(utc_offset());
    let minutes = seconds.rem_euclid(SECONDS_PER_DAY) / 60;
    u32::try_from(minutes).unwrap_or(0)
}

fn wall_clock() -> ReadSignal<String> {
    let unix = be_sdk_beui::wall_clock;
    let shown = move || Time::from_minutes(local_minutes(unix())).format(HourCycle::H24);
    let until_next_minute = move || {
        let into = unix().as_secs() % SECONDS_PER_MINUTE;
        Duration::from_secs(SECONDS_PER_MINUTE - into)
    };
    let clock = create_signal(untrack(shown));
    // As the device goes to another time zone too.
    create_effect(move || clock.set(shown()));
    let ticking = create_timer(move || {
        clock.set(shown());
        Some(until_next_minute())
    });
    ticking.start(until_next_minute());
    clock.read_only()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum BarKind {
    Programs,
    Windows,
    Status,
}

impl BarKind {
    const ALL: [Self; 3] = [Self::Programs, Self::Windows, Self::Status];

    fn title(self) -> &'static str {
        match self {
            Self::Programs => "Apps",
            Self::Windows => "Windows",
            Self::Status => "Status",
        }
    }

    /// Where one starts: in a band they share along the foot.
    fn placement(self) -> DockBarPlacement {
        let align = match self {
            Self::Programs => DockAlign::Start,
            Self::Windows => DockAlign::Center,
            Self::Status => DockAlign::End,
        };
        DockBarPlacement::Beside(DockEdge::Bottom, align)
    }
}

/// A bar declared on the monitor `home`, which shows while that is a further display or it was
/// moved to another; with none, on the first display, whichever monitor that is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ShellBar {
    kind: BarKind,
    home: Option<String>,
}

impl ShellBar {
    /// The first display's status bar.
    pub(crate) const STATUS: Self = Self {
        kind: BarKind::Status,
        home: None,
    };

    /// The monitors' come before the first display's, as the dock numbers the tabs of those that
    /// join it from after its own.
    pub(crate) fn tab(&self) -> TabId {
        let first = match &self.home {
            None => SHELL_BARS,
            Some(name) => SHELL_BARS - 3 * (1 + State::default().hash_one(name) % MONITORS),
        };
        TabId::new(first + self.kind as u64)
    }
}

/// The bars of the first display and of each further one there is, was since the shell started, or
/// its saved layout has some of, which may have been moved to a display that is there.
fn shell_bars(workspace: Workspace, displays: Memo<Vec<HostDisplay>>) -> Memo<Vec<ShellBar>> {
    let kept = workspace.bar_homes();
    let monitors = create_memo(move |before: Option<&Vec<String>>| {
        let mut monitors = before.cloned().unwrap_or_default();
        monitors.extend(kept.get());
        displays.with(|displays| {
            monitors.extend(displays.iter().skip(1).map(|shown| shown.id.clone()));
        });
        monitors.sort();
        monitors.dedup();
        monitors
    });
    create_memo(move || {
        let homes = std::iter::once(None).chain(monitors.get().into_iter().map(Some));
        homes
            .flat_map(|home| {
                BarKind::ALL.map(|kind| ShellBar {
                    kind,
                    home: home.clone(),
                })
            })
            .collect()
    })
}

/// `bar`, whose content is made again on another display once it is there.
#[component]
pub(crate) fn ShellDockBar(shell: Shell, bar: ShellBar) -> DockNode {
    let tab = bar.tab();
    let kind = bar.kind;
    let home = bar.home.clone();
    let like = home.is_some().then(|| ShellBar { kind, home: None }.tab());
    let layout = shell.workspace.layout();
    let displays = shell.displays;
    let on = create_memo(move || {
        if layout.area(0).is_some() {
            return layout.bar_display(&tab);
        }
        // The dock is not laid out yet: where the bar is unless it was moved.
        let Some(home) = &home else {
            return Some(0);
        };
        let at = displays.with(|displays| displays.iter().position(|shown| shown.id == *home));
        at.filter(|at| *at > 0).map(|at| at as u32)
    });
    // One of no display there now isn't listed.
    let title = move || match on.get()? {
        0 => Some(kind.title().to_owned()),
        at => displays.with(|displays| {
            let display = displays.get(at as usize)?;
            Some(format!("{} ({})", kind.title(), display.connector))
        }),
    };
    let first = bar == ShellBar::STATUS;
    view! {
        <DockBar
            id={tab}
            title={move || title().unwrap_or_default()}
            placement={kind.placement()}
            display={bar.home}
            like
        >
            <Layers>
                <ForEach value={move || on.get().into_iter().collect::<Vec<_>>()}>|display: u32| {
                    match kind {
                        BarKind::Programs => view! {
                            <ProgramsBar shell bar={tab} display />
                        },
                        BarKind::Windows => view! {
                            <WindowsBar shell display />
                        },
                        BarKind::Status => view! {
                            <StatusBar shell first={first && display == 0} display />
                        },
                    }
                }</ForEach>
            </Layers>
        </DockBar>
    }
}

/// How far the display a bar is on may reach past it.
const ANYWHERE: f32 = 1e5;

/// Where what opens from the bar goes, in the coordinates of the bar's own view: the side of it
/// away from its edge of the display, clear of all of it. None for a bar floating anywhere, whose
/// popups have the whole display.
fn bar_bounds() -> Memo<Option<Rect>> {
    let bar = use_dock_bar();
    create_memo(move || {
        let bar = bar?;
        let placement = bar.placement();
        if placement.is_window() {
            return None;
        }
        let surface = follow_window_rect(bar.surface().try_get()?)?;
        let mut beside = Rect::from_center_size(surface.center(), Vec2::splat(ANYWHERE));
        match placement.edge() {
            DockEdge::Top => beside.min.y = surface.bottom(),
            DockEdge::Bottom => beside.max.y = surface.top(),
            DockEdge::Left => beside.min.x = surface.right(),
            DockEdge::Right => beside.max.x = surface.left(),
        }
        Some(beside)
    })
}

/// Keeps the popups of the bar this is called in on its display, beside the bar.
fn keep_popups_clear() {
    let direction = bar_direction();
    provide_context(PopupArea {
        area: bar_bounds(),
        placement: create_memo(move || match direction.get() {
            Direction::Horizontal => Placement::BELOW_START,
            Direction::Vertical => Placement::RIGHT_START,
        }),
    });
}

pub(crate) fn bar_direction() -> Memo<Direction> {
    let bar = use_dock_bar();
    create_memo(move || bar.map_or(Direction::Horizontal, |bar| bar.direction()))
}

pub(crate) fn toast_corner(placement: Option<DockBarPlacement>) -> Edge {
    let Some(placement) = placement.filter(|placement| !placement.is_window()) else {
        return Edge::BottomEnd;
    };
    match (placement.edge(), placement.align()) {
        (DockEdge::Top | DockEdge::Left, DockAlign::Start) => Edge::TopStart,
        (DockEdge::Top, DockAlign::Center) => Edge::Top,
        (DockEdge::Top, DockAlign::End) | (DockEdge::Right, DockAlign::Start) => Edge::TopEnd,
        (DockEdge::Bottom, DockAlign::Start) | (DockEdge::Left, _) => Edge::BottomStart,
        (DockEdge::Bottom, DockAlign::Center) => Edge::Bottom,
        (DockEdge::Bottom, DockAlign::End) | (DockEdge::Right, _) => Edge::BottomEnd,
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Shell {
    pub(crate) workspace: Workspace,
    pub(crate) notifications: DesktopNotifications,
    pub(crate) programs_panel: ProgramsPanel,
    pub(crate) windows: DeskWindows,
    pub(crate) clock: ReadSignal<String>,
    pub(crate) layouts: Layouts,
    /// How large the first display's status bar is.
    status: Signal<Vec2>,
    pub(crate) bars: Memo<Vec<ShellBar>>,
    displays: Memo<Vec<HostDisplay>>,
}

impl Shell {
    pub(crate) fn new(
        workspace: Workspace,
        notifications: DesktopNotifications,
        programs_panel: ProgramsPanel,
        windows: DeskWindows,
        layouts: Layouts,
    ) -> Self {
        let displays = create_memo(move || {
            Desktop::of(workspace.editor())
                .displays()
                .get()
                .unwrap_or_default()
        });
        Self {
            workspace,
            notifications,
            programs_panel,
            windows,
            clock: wall_clock(),
            layouts,
            status: create_signal(Vec2::ZERO),
            bars: shell_bars(workspace, displays),
            displays,
        }
    }

    /// What the bars leave of the display `display`, which it is drawn on, from its corner.
    pub(crate) fn area(&self, display: u32) -> Memo<Rect> {
        let layout = self.workspace.layout();
        let size = container_size();
        create_memo(move || {
            let whole = || size.map_or(Vec2::ZERO, |size| size.get());
            let area = layout.area(display);
            area.unwrap_or_else(|| Rect::from_min_size(Pos2::ZERO, whole()))
        })
    }

    /// Whether `bar` is one of the display `display`'s own, not moved there from another.
    pub(crate) fn is_home(&self, bar: TabId, display: u32) -> bool {
        let home = self.displays.with(|displays| {
            let further = displays.get(display as usize).filter(|_| display > 0);
            further.map(|further| further.id.clone())
        });
        self.bars.with(|bars| {
            let own = bars.iter().find(|shown| shown.tab() == bar);
            own.is_some_and(|own| own.home == home)
        })
    }

    /// The bars on the display `display`, hidden or not.
    pub(crate) fn bars_on(&self, display: u32) -> Vec<TabId> {
        let layout = self.workspace.layout();
        let bars = self
            .bars
            .with(|bars| bars.iter().map(ShellBar::tab).collect::<Vec<_>>());
        bars.into_iter()
            .filter(|bar| layout.bar_display(bar) == Some(display))
            .collect()
    }

    /// `area`, clear of the first display's status bar where it is at `placement`, floating over
    /// it: a docked one is off it already.
    pub(crate) fn clear_of_status(&self, placement: Option<DockBarPlacement>, area: Rect) -> Rect {
        let Some(DockBarPlacement::Over(edge, _)) = placement else {
            return area;
        };
        let over = self.status.get() + Vec2::splat(OVER_GAP.px());
        let mut clear = area;
        match edge {
            DockEdge::Top => clear.min.y += over.y,
            DockEdge::Bottom => clear.max.y -= over.y,
            DockEdge::Left => clear.min.x += over.x,
            DockEdge::Right => clear.max.x -= over.x,
        }
        match clear.is_positive() {
            true => clear,
            false => area,
        }
    }
}

#[component]
pub(crate) fn ProgramsBar(shell: Shell, bar: TabId, display: u32) -> NodeId {
    keep_popups_clear();
    let control = use_dock_bar();
    let shown = create_memo(move || control.is_none_or(|bar| !bar.is_hidden()));
    view! {
        <DockBarSurface label={BarKind::Programs.title()} @test_id={"desktop.bar.apps"}>||
            <DockBarGrip />
            <Show value={shown}>
                <ProgramsPanelButton shell bar display />
            </Show>
        </DockBarSurface>
    }
}

#[component]
pub(crate) fn WindowsBar(shell: Shell, display: u32) -> NodeId {
    keep_popups_clear();
    let direction = bar_direction();
    view! {
        <DockBarSurface label={BarKind::Windows.title()} @test_id={"desktop.bar.windows"}>||
            <DockBarGrip />
            <ListItem shrink=1.0>
                <WindowChips windows={shell.windows} direction display />
            </ListItem>
        </DockBarSurface>
    }
}

#[component]
pub(crate) fn StatusBar(
    shell: Shell,
    /// The first display's own.
    first: bool,
    display: u32,
) -> NodeId {
    keep_popups_clear();
    let bar = view! {
        <DockBarSurface label={BarKind::Status.title()} @test_id={"desktop.bar.status"}>||
            <DockBarGrip />
            <StatusItems shell display />
        </DockBarSurface>
    };
    if first {
        report_size(bar, shell.status);
    }
    bar
}

#[component]
fn StatusItems(shell: Shell, display: u32) -> NodeId {
    let direction = bar_direction();
    let editor = shell.workspace.editor();
    let desktop = Desktop::of(shell.workspace.editor());
    let levels = create_memo(move || desktop.media().get().unwrap_or_default());
    let audible = create_memo(move || levels.with(|levels| levels.output.is_some()));
    let wifi = create_memo(move || desktop.wifi().get().unwrap_or_default());
    let wireless = create_memo(move || wifi.with(|wifi| wifi.available));
    let powered = create_memo(move || desktop.power().get().is_some());
    let epaper = create_memo(move || desktop.epaper().get().unwrap_or_default());
    let refresh = Callback::new(move |()| desktop.refresh_epaper());
    let displays = shell.displays;
    let screen =
        create_memo(move || displays.with(|displays| displays.get(display as usize).cloned()));
    let display_settings = editor.effective_settings::<DisplaySettings>();
    let rotatable = create_memo(move || {
        display_settings.with(DisplaySettings::rotate_in_bar) && screen.with(Option::is_some)
    });
    let keyboard = create_memo(move || display_settings.with(DisplaySettings::keyboard_in_bar));
    let status = Status {
        editor,
        wifi,
        wireless,
        levels,
        audible,
        powered,
        epaper,
        screen,
    };
    view! {
        <List direction align=Align::Center spacing=STATUS_SPACING>
            <TrayItems editor={editor} direction />
            <Show value={shell.layouts.several}>
                <LayoutButton layouts={shell.layouts} />
            </Show>
            <Show value={keyboard}>
                <Button
                    icon_only=true
                    glyph=ICON_KEYBOARD
                    label="On-screen keyboard"
                    @test_id={"desktop.keyboard"}
                    on_click={toggle_keyboard}
                />
            </Show>
            <Show value={rotatable}>
                <RotateButton editor={editor} display={screen} />
            </Show>
            <Show value={epaper}>
                <Button
                    icon_only=true
                    glyph=ICON_REFRESH_CW
                    label="Refresh the screen"
                    @test_id={"desktop.refresh"}
                    on_click={refresh}
                />
            </Show>
            <StatusButton status direction />
            <ClockButton
                workspace={shell.workspace}
                notifications={shell.notifications}
                clock={shell.clock}
                direction
            />
        </List>
    }
}
