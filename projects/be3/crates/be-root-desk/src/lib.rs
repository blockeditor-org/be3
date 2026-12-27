//! The desk be-host's root shows a session's dock on: one document over every display, in the
//! desktop's points, whose windows and bars go on any of them. It is the session's window
//! manager: its keys (`window_keys`), Super+drag and the bands that hide (`edges`) are the same
//! whatever the session shows.

mod edges;
mod window_keys;

use std::collections::BTreeMap;

use be_lib_ui_types::{ScreenInputState, WatchedScreen};
use beui::dock_host::styled::{DockDisplay, DockHost, DockHostLayout};
use beui::reactive::*;
use beui::styled::*;
use beui::unstyled::layer_blocks;
use beui::{Direction, Modifiers, NodeId, Pos2, Rect};

use edges::HiddenBands;
use window_keys::{WindowShortcuts, tab_keys};

/// What the desk goes by of what it runs on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Around {
    /// The displays it shows on, from its own corner.
    pub displays: Vec<DockDisplay>,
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

/// Hosts what its children declare over the displays.
#[component]
pub fn Desk(
    around: Signal<Around>,
    /// What happened at what `on_watch` last asked for, where the host says.
    input: Signal<Option<ScreenInputState>>,
    /// Hears what the bars leave of each display.
    on_works: Callback<BTreeMap<u32, Rect>>,
    /// Hears where the pointer and fingers are to be watched.
    on_watch: Callback<WatchedScreen>,
    /// Hears whether what shows in it is on its way somewhere (`DockHostLayout::carries`).
    on_carry: Callback<bool>,
    /// Hears whether the next back gesture is the dock's to catch: for a page it holds
    /// (`DockHostLayout::holds_page`), or a sheet or menu of its own open over everything.
    on_hold: Callback<bool>,
    #[prop(children)] dock: Build<NodeId>,
) -> NodeId {
    let layout = DockHostLayout::new();
    let displays = create_memo(move || around.with(|around| around.displays.clone()));
    create_effect(move || {
        let displays = displays.get();
        untrack(|| layout.set_displays(displays));
    });
    let areas = create_memo(move || layout.areas());
    create_effect(move || {
        let areas = areas.get();
        let works = areas.iter().map(|area| (area.display, area.work));
        untrack(|| on_works.call(works.collect()));
    });
    let carries = create_memo(move || layout.carries());
    create_effect(move || on_carry.call(carries.get()));
    let blocks = layer_blocks();
    let holds = create_memo(move || layout.holds_page() || blocks.get());
    create_effect(move || on_hold.call(holds.get()));
    let pointed = create_memo(move || around.with(|around| around.pointed));
    create_effect(move || {
        let pointed = pointed.get();
        untrack(|| layout.set_pointed_display(pointed));
    });
    let programs = create_memo(move || around.with(|around| around.programs));
    let keeps_super = create_memo(move || around.with(|around| around.keeps_super));
    let locked = create_memo(move || around.with(|around| around.locked));
    let first = create_memo(move || {
        displays.with(|displays| match displays.as_slice() {
            [first, _, ..] => Some(first.screen),
            _ => None,
        })
    });
    view! {
        <Layers>
            <OnDisplay area={first}>
                <DockHost
                    layout
                    drag_modifier={Some(Modifiers::LOGO)}
                    tab_keys={move || tab_keys(programs.get(), keeps_super.get())}
                    @test_id={"root.dock"}
                >
                    {dock.call()}
                </DockHost>
            </OnDisplay>
            <WindowShortcuts layout keeps_super locked />
            <HiddenBands around input layout on_watch />
        </Layers>
    }
}

/// Its children over `area` of the document, or all of it, where they are offered what covers its
/// edges as insets: what has a size of its own passes none on.
#[component]
fn OnDisplay(area: Memo<Option<Rect>>, children: Child) -> NodeId {
    let placed = create_memo(move || area.with(Option::is_some));
    let filling = create_memo(move || f32::from(!placed.get()));
    let [left, top] = [
        create_memo(move || area.get().map_or(0.0, |area| area.min.x)),
        create_memo(move || area.get().map_or(0.0, |area| area.min.y)),
    ];
    let [width, height] = [
        create_memo(move || area.get().map(|area| area.width())),
        create_memo(move || area.get().map(|area| area.height())),
    ];
    view! {
        <List spacing=Space::None>
            <Show value={placed}>
                <ListItem length={top}>
                    <Frame />
                </ListItem>
            </Show>
            <ListItem length={height} grow={filling}>
                <List direction=Direction::Horizontal spacing=Space::None>
                    <Show value={placed}>
                        <ListItem length={left}>
                            <Frame />
                        </ListItem>
                    </Show>
                    <ListItem length={width} grow={filling}>{children}</ListItem>
                </List>
            </ListItem>
        </List>
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
