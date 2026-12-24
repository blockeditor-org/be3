//! The desk be-host's root shows a session's docks on: one document over every display, in the
//! desktop's points, with a dock on each display whose bars it keeps clear of the windows on it.
//! The windows are the first display's dock's, and go on any of them. It is the session's window
//! manager: its keys (`window_keys`), Super+drag and the bands that hide (`edges`) are the same
//! whatever the session shows.

mod edges;
mod window_keys;

use std::collections::BTreeMap;

use be_lib_ui_types::{ScreenInputState, WatchedScreen};
use beui::dock_host::styled::{DockArea, DockHost, DockHostLayout};
use beui::reactive::*;
use beui::styled::*;
use beui::{Align, Direction, Modifiers, NodeId, Pos2, Rect};

use edges::{HiddenBands, HiddenEdges};
use window_keys::{WindowShortcuts, tab_keys};

/// What the desk goes by of what it runs on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Around {
    /// The displays it shows on by their numbers, from its own corner.
    pub displays: BTreeMap<u32, Rect>,
    /// Where that corner is on the host's desktop.
    pub corner: Pos2,
    /// The display the pointer is on.
    pub pointed: Option<u32>,
    /// Whether the session shows the windows of programs, which keep Ctrl+Tab.
    pub programs: bool,
    /// Whether the system keeps Super's chords for itself.
    pub keeps_super: bool,
    pub locked: bool,
}

/// Hosts what `dock` declares for each display: the first, and each of `further`.
#[component]
pub fn Desk(
    around: Signal<Around>,
    /// What happened at what `on_watch` last asked for, where the host says.
    input: Signal<Option<ScreenInputState>>,
    further: Memo<Vec<u32>>,
    /// Hears what the bars leave of each display.
    on_works: Callback<BTreeMap<u32, Rect>>,
    /// Hears where the pointer and fingers are to be watched.
    on_watch: Callback<WatchedScreen>,
    /// Hears whether a window is being moved or resized.
    on_carry: Callback<bool>,
    #[prop(children)] dock: RenderFn<u32, NodeId>,
) -> NodeId {
    let layout = DockHostLayout::new();
    // What the bars of each further display leave of it.
    let works = create_signal(BTreeMap::new());
    let areas = create_memo(move || {
        let displays = around.with(|around| around.displays.clone());
        works.with(|works| {
            let areas = displays.into_iter().map(|(display, screen)| {
                let work = match display {
                    0 => Some(layout.area()),
                    _ => works.get(&display).copied(),
                };
                let work = work.filter(Rect::is_positive).unwrap_or(screen);
                DockArea {
                    display,
                    screen,
                    work,
                }
            });
            areas.collect::<Vec<_>>()
        })
    });
    create_effect(move || {
        let areas = areas.get();
        untrack(|| {
            let works = areas.iter().map(|area| (area.display, area.work));
            on_works.call(works.collect());
            layout.set_areas(areas);
        });
    });
    let carries = create_memo(move || layout.carries_window());
    create_effect(move || on_carry.call(carries.get()));
    let pointed = create_memo(move || around.with(|around| around.pointed));
    let tell_pointed = move |layout: DockHostLayout| {
        create_effect(move || {
            let pointed = pointed.get();
            untrack(|| layout.set_pointed_display(pointed));
        });
    };
    tell_pointed(layout);
    let programs = create_memo(move || around.with(|around| around.programs));
    let keeps_super = create_memo(move || around.with(|around| around.keeps_super));
    let locked = create_memo(move || around.with(|around| around.locked));
    let edges = HiddenEdges::new(around, input, on_watch);
    let beside = dock.clone();
    view! {
        <Layers>
            <ForEach value={further}>|display: u32| {
                let bars = DockHostLayout::new();
                cover_under_fullscreen(layout, bars, display);
                tell_pointed(bars);
                create_effect(move || {
                    let area = bars.area();
                    works.update(|works| works.insert(display, area));
                });
                on_cleanup(move || {
                    if works.is_alive() {
                        works.update(|works| works.remove(&display));
                    }
                });
                view! {
                    <OnDisplay area={display_area(around, display)}>
                        <DockHost layout=bars @test_id={format!("root.dock.{display}")}>
                            {beside.call(display)}
                        </DockHost>
                    </OnDisplay>
                    <HiddenBands edges layout=bars display />
                }
            }</ForEach>
            <OnDisplay area={display_area(around, 0)}>
                <DockHost
                    layout
                    drag_modifier={Some(Modifiers::LOGO)}
                    tab_keys={move || tab_keys(programs.get(), keeps_super.get())}
                    @test_id={"root.dock"}
                >
                    {dock.call(0)}
                </DockHost>
            </OnDisplay>
            <WindowShortcuts layout keeps_super locked />
            <HiddenBands edges layout display=0 />
        </Layers>
    }
}

fn display_area(around: Signal<Around>, display: u32) -> Memo<Rect> {
    create_memo(move || {
        let area = around.with(|around| around.displays.get(&display).copied());
        area.unwrap_or(Rect::ZERO)
    })
}

/// Covers `bars`, on `display`, while a tab of `windows` fills it.
fn cover_under_fullscreen(windows: DockHostLayout, bars: DockHostLayout, display: u32) {
    let covered = create_memo(move || {
        windows
            .fullscreen()
            .and_then(|tab| windows.display_of_window(tab))
            .is_some_and(|on| on == display)
    });
    create_effect(move || {
        let covered = covered.get();
        untrack(|| bars.set_covered(covered));
    });
}

/// Its children over `area` of the document.
#[component]
fn OnDisplay(area: Memo<Rect>, children: Child) -> NodeId {
    let size = |length: f32| Length::Size(Size::Custom(length));
    view! {
        <List spacing=Space::None align=Align::Start>
            <Frame height={move || size(area.get().min.y)} />
            <List direction=Direction::Horizontal spacing=Space::None align=Align::Start>
                <Frame width={move || size(area.get().min.x)} />
                <Frame
                    width={move || size(area.get().width())}
                    height={move || size(area.get().height())}
                >
                    {children}
                </Frame>
            </List>
        </List>
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
