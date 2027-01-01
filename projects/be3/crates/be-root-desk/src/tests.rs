use be_lib_ui_types::{ScreenRegion, ScreenRegionState, ScreenSide, ScreenWall, ScreenWallState};
use be_sdk_test::DocumentTest;
use be_sdk_test::prelude::*;
use beui::dock::styled::{DockBarGrip, DockBarSurface};
use beui::dock::{
    DockAlign, DockBar, DockBarPlacement, DockDialog, DockEdge, DockPane, DockTab, DockWindow,
    DockWindowOpening, Docking, DockingLayout,
};
use beui::{Input, Key, KeyChord, PointerButton, Vec2, pos2, vec2};
use beui_host::native::build;

use super::*;

mod a_band_opened_another_way_mid_swipe_goes_all_the_way_once_let_go;
mod a_band_opened_with_the_pointer_already_away_goes_once_the_host_says_so;
mod a_band_over_a_full_screen_window_comes_out_only_for_a_long_push;
mod a_bar_dragged_to_another_display_stays_there_and_comes_home_without_it;
mod a_display_is_known_by_its_number_where_one_before_it_shows_nothing;
mod a_display_keeps_its_own_bars_and_a_new_one_starts_like_the_first;
mod a_finger_swiping_in_from_a_hidden_bands_edge_brings_it_out;
mod a_maximized_window_fills_whatever_becomes_of_its_display;
mod a_monitor_away_at_a_restart_has_its_bars_where_they_were_once_back;
mod a_new_display_hides_its_bar_while_the_first_does;
mod a_panel_opened_by_its_key_brings_its_auto_hidden_band_out;
mod a_window_and_its_tab_are_dragged_from_one_display_to_another;
mod a_window_covers_only_the_bars_of_the_display_it_fills;
mod alt_tab_or_a_click_brings_a_full_screen_window_back_in_front;
mod alt_tab_switches_to_the_window_two_back_once_alt_is_let_go;
mod an_auto_hidden_band_comes_out_for_a_long_push_and_goes_as_the_pointer_leaves;
mod an_auto_hidden_band_stays_out_while_a_menu_from_its_grip_is_open;
mod further_displays_that_swap_places_keep_their_own_bars;
mod super_arrows_snap_maximize_and_restore_the_focused_window;
mod super_shift_arrows_move_the_focused_window_to_the_next_display;
mod super_tab_walks_a_windows_tabs_and_leaves_ctrl_tab_to_the_programs;
mod the_window_keys_answer_nothing_while_the_screen_is_locked;
mod the_window_keys_close_hide_and_cycle_windows;
mod the_window_keys_use_ctrl_alt_where_the_system_keeps_super;

const SCREEN: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(800.0, 600.0));
const BESIDE: Rect = Rect::from_min_max(Pos2::new(800.0, 100.0), Pos2::new(1500.0, 600.0));
const WINDOW: Vec2 = Vec2::new(360.0, 240.0);
/// The tab of each display's bar.
const BARS: u64 = 100;
const DIALOG: u64 = 50;

/// A desk with a bar along the foot of each display and a window for each of `windows`.
struct Fixture {
    _root: RootScope,
    test: DocumentTest,
    around: Signal<Around>,
    input: Signal<Option<ScreenInputState>>,
    layout: DockingLayout<u64>,
    /// The displays it has a bar of.
    bars: Signal<Vec<u32>>,
    /// What the panel opened from the first display's bar is bound to.
    panel: Signal<bool>,
    closed: Signal<Vec<u64>>,
    /// The window that has a dialog.
    asking: Signal<Option<u64>>,
    watched: Signal<WatchedScreen>,
}

#[derive(Clone, Copy)]
struct Shell {
    layout: DockingLayout<u64>,
    windows: Signal<Vec<u64>>,
    /// The displays it has a bar of.
    bars: Signal<Vec<u32>>,
    panel: Signal<bool>,
    closed: Signal<Vec<u64>>,
    asking: Signal<Option<u64>>,
}

#[component]
fn ShellDock(shell: Shell) -> NodeId {
    let layout = shell.layout;
    let windows = shell.windows;
    let asking = move || shell.asking.get();
    let bars = shell.bars;
    view! {
        <Docking layout>
            <DockPane id={"desk".to_owned()} bare=true></DockPane>
            <ForEach value={windows}>|window: u64|
                <ShellWindow shell window />
            </ForEach>
            <ForEach value={move || asking().into_iter().collect::<Vec<_>>()}>|parent: u64|
                <DockDialog
                    id=DIALOG
                    parent
                    title="Save changes?"
                    size={vec2(200.0, 120.0)}
                    on_close={move || shell.closed.update(|closed| closed.push(DIALOG))}
                >
                    <Frame />
                </DockDialog>
            </ForEach>
            <ForEach value={bars}>|display: u32|
                <ShellBar shell display />
            </ForEach>
        </Docking>
    }
}

/// The bar declared on `display`, the first's one of whichever display is first.
#[component]
fn ShellBar(shell: Shell, display: u32) -> beui::dock::DockNode {
    let foot = DockBarPlacement::Beside(DockEdge::Bottom, DockAlign::Center);
    view! {
        <DockBar
            id={BARS + u64::from(display)}
            title="Tools"
            placement=foot
            display={(display > 0).then(|| name_of(display))}
            like={(display > 0).then_some(BARS)}
        >
            <DockBarSurface label="Tools" @test_id={format!("bar.{display}")}>||
                <DockBarGrip />
                <Text>"A bar"</Text>
                <Button
                    label="Panel"
                    open={shell.panel}
                    @test_id={format!("panel.{display}")}
                >|_: PopupHandle|
                    <Text @test_id={"panel.content"}>"What the panel holds"</Text>
                </Button>
            </DockBarSurface>
        </DockBar>
    }
}

fn name_of(display: u32) -> String {
    format!("display {display}")
}

fn shown(displays: impl IntoIterator<Item = (u32, Rect)>) -> Vec<DockDisplay> {
    let displays = displays.into_iter().map(|(display, screen)| DockDisplay {
        display,
        name: name_of(display),
        screen,
    });
    displays.collect()
}

#[component]
fn ShellWindow(shell: Shell, window: u64) -> beui::dock::DockNode {
    let at = pos2(20.0, 20.0) + vec2(1.0, 1.0) * (window as f32 * 50.0);
    let title = match window {
        1 => "A window whose title keeps going well past the edge of the switcher".to_owned(),
        _ => format!("Window {window}"),
    };
    view! {
        <DockWindow
            id={format!("window.{window}")}
            opens={DockWindowOpening::At(Rect::from_min_size(at, WINDOW))}
        >
            <DockPane id={format!("pane.{window}")}>
                <DockTab
                    id=window
                    title
                    group={Some(format!("program {}", window % 2))}
                    may_fullscreen=true
                    may_hide=true
                    on_close={move || shell.closed.update(|closed| closed.push(window))}
                >
                    <Frame fill=ColorRole::Surface @test_id={format!("window.{window}")} />
                </DockTab>
            </DockPane>
        </DockWindow>
    }
}

impl Fixture {
    fn with_windows(windows: &[u64]) -> Self {
        Self::on(&[SCREEN], windows)
    }

    /// On `displays`, whose first starts at the document's corner.
    fn on(displays: &[Rect], windows: &[u64]) -> Self {
        let root = RootScope::new();
        let around = create_signal(Around {
            displays: shown((0..).zip(displays.iter().copied())),
            programs: true,
            ..Around::default()
        });
        let input = create_signal(None);
        let watched = create_signal(WatchedScreen::default());
        let shell = Shell {
            layout: DockingLayout::new(),
            windows: create_signal(windows.to_vec()),
            bars: create_signal((0..displays.len() as u32).collect()),
            panel: create_signal(false),
            closed: create_signal(Vec::new()),
            asking: create_signal(None),
        };
        let document = build(move || {
            view! {
                <Root clear_color=ColorRole::Background>
                    <Desk
                        layout={DockHostLayout::new()}
                        around
                        input
                        on_works={|_: BTreeMap<u32, Rect>| {}}
                        on_hold={|_: bool| {}}
                        on_watch={move |asked| watched.set(asked)}
                    >
                        <ShellDock shell />
                    </Desk>
                </Root>
            }
        });
        let whole = displays
            .iter()
            .fold(SCREEN, |whole, area| whole.union(*area));
        let mut fixture = Self {
            _root: root,
            test: DocumentTest::new(document, whole.max.to_vec2()),
            around,
            input,
            layout: shell.layout,
            bars: shell.bars,
            panel: shell.panel,
            closed: shell.closed,
            asking: shell.asking,
            watched,
        };
        fixture.test.settle();
        for window in windows {
            fixture.layout.show(window);
            fixture.test.settle();
        }
        fixture
    }

    fn show_on(&mut self, displays: impl IntoIterator<Item = (u32, Rect)>) {
        let displays = shown(displays);
        self.bars.update(|bars| {
            for shown in &displays {
                if !bars.contains(&shown.display) {
                    bars.push(shown.display);
                }
            }
        });
        let whole = displays.iter().map(|shown| shown.screen);
        let whole = whole.fold(SCREEN, |whole, area| whole.union(area));
        self.around.update(|around| around.displays = displays);
        self.test.resize(whole.max.to_vec2());
        self.test.settle();
    }

    fn display_of(&self, window: u64) -> Option<u32> {
        self.layout.window_place(&window)?.display()
    }

    /// Has the host say what happens at the edges of the display, auto-hides the band along its
    /// foot, and answers where that was.
    fn auto_hidden(&mut self) -> Rect {
        self.screen_input(ScreenInputState {
            walls: Vec::new(),
            regions: Vec::new(),
            touch_downs: 0,
        });
        let band = self.test.rect_of("dock.bar.band.bottom");
        self.open_bar_menu();
        self.test.click("grip.dock.bar.auto-hide");
        self.wait(300);
        self.screen_input(at_foot(0.0, false, false));
        band
    }

    /// Drags the bar `id` by its grip and lets it go at the middle of the top or foot of `display`.
    fn carry(&mut self, id: &str, display: Rect, edge: DockEdge) {
        let y = match edge {
            DockEdge::Top => display.top() + 4.0,
            _ => display.bottom() - 4.0,
        };
        let to = pos2(display.center().x, y);
        let bar = self.test.rect_of(id);
        self.test.drag(pos2(bar.left() + 12.0, bar.center().y), to);
        self.wait(500);
        self.test.settle();
    }

    fn open_bar_menu(&mut self) {
        let bar = self.test.rect_of("bar.0");
        let grip = pos2(bar.left() + 12.0, bar.center().y);
        self.test.click(grip);
        self.wait(300);
    }

    /// Rests the pointer against the foot, having pushed `pushed` in all, long enough for the
    /// pushes after to count.
    fn rest_on_foot(&mut self, pushed: f32) {
        self.screen_input(at_foot(pushed, true, false));
        self.wait(200);
    }

    fn screen_input(&mut self, state: ScreenInputState) {
        self.input.set(Some(state));
        self.wait(16);
    }

    fn sent_input(&self) -> WatchedScreen {
        self.watched.get_untracked()
    }

    /// Paints frame after frame for about `millis`, a frame interval each.
    fn wait(&mut self, millis: u64) {
        for _ in 0..(millis * 3 / 50).max(1) {
            self.test.run();
        }
    }

    fn intercepted(&self) -> Vec<KeyChord> {
        self.test.document().input().intercepted_keys()
    }

    /// Presses `key` with `modifiers` held, unless the desk does not take that ahead of the
    /// programs, and leaves them held.
    fn hold(&mut self, modifiers: Modifiers, key: Key) -> bool {
        if !self.intercepted().contains(&KeyChord::new(key, modifiers)) {
            return false;
        }
        let press = |pressed| Input::InterceptedKey {
            key,
            pressed,
            repeat: false,
        };
        self.test
            .frame(vec![Input::Modifiers(modifiers), press(true), press(false)]);
        self.test.settle();
        true
    }

    fn let_go(&mut self) {
        self.test.frame(vec![Input::Modifiers(Modifiers::NONE)]);
        self.test.settle();
    }

    /// `hold`, letting go of `modifiers` after.
    fn press(&mut self, modifiers: Modifiers, key: Key) -> bool {
        let taken = self.hold(modifiers, key);
        self.let_go();
        taken
    }

    fn window_rect(&self, window: u64) -> Option<Rect> {
        let id = format!("window.{window}");
        self.test.shown(&id).then(|| self.test.rect_of(&id))
    }
}

impl Fixture {
    /// Drops the tab of window 2 on the bar of window 1, in front.
    fn join_first_two(&mut self) {
        let first = self.window_rect(1).expect("window 1 shows");
        let second = self.window_rect(2).expect("window 2 shows");
        let tab = pos2(second.left() + 40.0, second.top() - 16.0);
        let onto = pos2(first.right() - 60.0, first.top() - 16.0);
        self.test.drag(tab, onto);
        self.test.settle();
        assert!(self.window_rect(1).is_none() && self.window_rect(2).is_some());
    }
}

fn shifted(modifiers: Modifiers) -> Modifiers {
    Modifiers {
        shift: true,
        ..modifiers
    }
}

/// What the host says of the bottom band of the only display: its wall, pushed `pushed` in all
/// and with the pointer `against` it, and whether the pointer is `near` the band once it is out.
fn at_foot(pushed: f32, against: bool, near: bool) -> ScreenInputState {
    ScreenInputState {
        walls: vec![ScreenWallState {
            id: 1,
            against,
            pushed,
        }],
        regions: vec![
            foot_region(FOOT_SWIPE),
            ScreenRegionState {
                pointer: near,
                ..foot_region(FOOT_KEEP)
            },
        ],
        touch_downs: 0,
    }
}

/// The swipe strip and the band's keep region of the bottom band of the only display.
const FOOT_SWIPE: u32 = 2;
const FOOT_KEEP: u32 = 3;

fn foot_region(id: u32) -> ScreenRegionState {
    ScreenRegionState {
        id,
        pointer: false,
        touch_downs: 0,
        touch: None,
        lifts: 0,
        lifted: None,
    }
}
