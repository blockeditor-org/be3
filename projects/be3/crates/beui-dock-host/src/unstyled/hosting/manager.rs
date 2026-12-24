//! The dock as window manager of its floating windows, for any shell: areas (displays), hiding and
//! show-desktop, groups, closing and the window actions. The shell picks the keys.
use be_lib_stable_hash::HashMap;
use beui_components_unstyled::{Action, ActionBuilder};

use beui_view::reactive::*;
use beui_view::types::icons::{
    ICON_ARROW_LEFT_TO_LINE, ICON_ARROW_RIGHT_TO_LINE, ICON_BRING_TO_FRONT, ICON_CIRCLE_X,
    ICON_EYE_OFF, ICON_LAYERS, ICON_MAXIMIZE, ICON_MAXIMIZE_2, ICON_MINIMIZE_2, ICON_MONITOR,
    ICON_PANEL_LEFT, ICON_PANEL_RIGHT, ICON_X,
};
use beui_view::types::{Pos2, Rect, Vec2};

use super::{DockHostLayout, DockSnap, DockState, DockWindowPlace, TabId, standing_in};
use beui_dock_state::SurfaceId;

pub struct DockWindowActions {
    pub close: ActionBuilder,
    pub hide: ActionBuilder,
    pub snap_left: ActionBuilder,
    pub snap_right: ActionBuilder,
    pub maximize: ActionBuilder,
    pub restore: ActionBuilder,
    pub fullscreen: ActionBuilder,
    pub show_desktop: ActionBuilder,
    pub next_area: ActionBuilder,
    pub previous_area: ActionBuilder,
    pub next_of_group: ActionBuilder,
    pub switch_next: ActionBuilder,
    pub switch_previous: ActionBuilder,
    pub switch_cancel: ActionBuilder,
}

/// A display the dock's bars and floating windows live on, in the points of the dock's window.
#[derive(Clone, Debug, PartialEq)]
pub struct DockDisplay {
    /// Its number, by which a window's place names it (`DockWindowPlace`).
    pub display: u32,
    /// What it is known by whatever its number, by which a bar's place names it
    /// (`DockState::bar_display`).
    pub name: String,
    /// The whole display, which a fullscreen window covers, bars and all.
    pub screen: Rect,
}

/// A display and what the dock's bars leave of it: where windows are kept, snapped and maximized.
#[derive(Clone, Debug, PartialEq)]
pub struct DockArea {
    pub display: u32,
    pub screen: Rect,
    pub work: Rect,
}

fn overlap(left: Rect, right: Rect) -> f32 {
    let shared = left.intersect(right);
    shared.width().max(0.0) * shared.height().max(0.0)
}

/// Which of `areas` most of `window` is on, or the nearest where it is on none (let go over the
/// bars, say).
pub(crate) fn holding_area<T>(
    window: Rect,
    areas: impl IntoIterator<Item = (T, Rect)>,
) -> Option<T> {
    let away = |area: Rect| {
        let gap = |low: f32, high: f32| low.max(high).max(0.0);
        let x = gap(area.left() - window.right(), window.left() - area.right());
        let y = gap(area.top() - window.bottom(), window.top() - area.bottom());
        x.hypot(y)
    };
    let mut best = None::<(T, (f32, f32))>;
    for (of, area) in areas {
        let held = (overlap(window, area), -away(area));
        if best.as_ref().is_none_or(|(_, most)| held > *most) {
            best = Some((of, held));
        }
    }
    best.map(|(of, _)| of)
}

fn moved_onto(window: Rect, from: Rect, to: Rect) -> Pos2 {
    let along = |offset: f32, length: f32| match length > 0.0 {
        true => offset / length,
        false => 0.0,
    };
    let offset = window.min - from.min;
    let wanted = to.min
        + Vec2::new(
            along(offset.x, from.width()) * to.width(),
            along(offset.y, from.height()) * to.height(),
        );
    let room = to.max - window.size();
    Pos2::new(
        wanted.x.min(room.x).max(to.min.x),
        wanted.y.min(room.y).max(to.min.y),
    )
}

pub(crate) fn floating_surface(state: &DockState, tab: TabId) -> Option<SurfaceId> {
    let surface = state.find(standing_in(state, tab))?.surface;
    state.window_rect(surface).map(|_| surface)
}

/// Hides the floating window `tab`, or what stands in for it, is in.
pub(crate) fn hide_floating(state: &mut DockState, tab: TabId) {
    if let Some(surface) = floating_surface(state, tab) {
        state.hide_window(surface);
    }
}

impl DockHostLayout {
    /// Puts the dock on `displays`, the first of which it is laid out over.
    pub fn set_displays(&self, displays: Vec<DockDisplay>) {
        if self.displays.with_untracked(|held| *held != displays) {
            self.displays.set(displays);
        }
    }

    /// Tells the dock's tabs which display the pointer is on (`DockingLayout::pointed_display`).
    pub fn set_pointed_display(&self, display: Option<u32>) {
        if self.pointed.get_untracked() != display {
            self.pointed.set(display);
        }
    }

    /// What its bars leave of each of its displays, once it is laid out there: `work` is not
    /// positive before. A dock given none is on one, whose corner is its window's.
    pub(super) fn laid_out(&self) -> Vec<DockArea> {
        let body = self.area.get();
        if self.displays.with(Vec::is_empty) {
            return vec![DockArea {
                display: 0,
                screen: Rect::from_min_max(Pos2::ZERO, body.max),
                work: body,
            }];
        }
        let works = self.works.get();
        self.displays.with(|displays| {
            let areas = displays.iter().enumerate().map(|(at, shown)| DockArea {
                display: shown.display,
                screen: shown.screen,
                work: match at {
                    0 => body.intersect(shown.screen),
                    _ => works.get(&shown.display).copied().unwrap_or(Rect::ZERO),
                },
            });
            areas.collect()
        })
    }

    /// Those of the displays it was given (`set_displays`).
    pub(super) fn given_areas(&self) -> Vec<DockArea> {
        match self.displays.with(Vec::is_empty) {
            true => Vec::new(),
            false => self.areas(),
        }
    }

    /// What its bars leave of each of its displays: all of one it is not laid out on yet.
    pub fn areas(&self) -> Vec<DockArea> {
        let mut areas = self.laid_out();
        if self.displays.with(|displays| !displays.is_empty()) {
            for area in &mut areas {
                if !area.work.is_positive() {
                    area.work = area.screen;
                }
            }
        }
        areas
    }

    /// The area the window is on: the one it overlaps most.
    fn window_area(&self, tab: TabId) -> Option<DockArea> {
        let rect = self.window_rect(tab)?;
        let areas = self.areas().into_iter();
        holding_area(
            rect,
            areas.map(|area| {
                let work = area.work;
                (area, work)
            }),
        )
    }

    /// The display the window is on (`DockArea::display`).
    pub fn display_of_window(&self, tab: TabId) -> Option<u32> {
        Some(self.window_area(tab)?.display)
    }

    /// Keeps the window's place in proportion, inside the area, and keeps a snapped window snapped.
    fn move_to_display(&self, tab: TabId, display: u32) {
        let (Some(from), Some(to)) = (
            untrack(|| self.window_area(tab)),
            untrack(|| self.display(display)),
        ) else {
            return;
        };
        let snap = untrack(|| self.window_snap(tab));
        if snap.is_some() {
            self.unsnap_window(tab);
        }
        let Some(rect) = untrack(|| self.window_rect(tab)) else {
            return;
        };
        self.move_window(tab, moved_onto(rect, from.work, to.work));
        if let Some(snap) = snap {
            self.snap_window(tab, snap, to.work);
        }
    }

    pub(super) fn display(&self, display: u32) -> Option<DockArea> {
        let mut areas = self.areas().into_iter();
        areas.find(|area| area.display == display)
    }

    /// Puts the window of `tab` at `place` (`DockRequest::PlaceWindow`), inside the display's work
    /// area. A display there is none of leaves it where it is.
    pub(crate) fn put_window(&self, tab: TabId, place: DockWindowPlace) {
        let display = |display| untrack(|| self.display(display));
        match place {
            DockWindowPlace::Hidden => self.hide_window(tab),
            DockWindowPlace::Snapped {
                snap,
                display: number,
            } => {
                let Some(area) = display(number) else {
                    return;
                };
                self.show(tab);
                if untrack(|| self.display_of_window(tab)) != Some(number) {
                    self.move_to_display(tab, number);
                }
                self.snap_window(tab, snap, area.work);
            }
            DockWindowPlace::At {
                rect,
                display: number,
            } => {
                let Some(DockArea { screen, work, .. }) = display(number) else {
                    return;
                };
                self.show(tab);
                let rect = rect.translate(screen.min.to_vec2());
                let size = rect.size().min(work.size());
                let room = work.max - size;
                let min = Pos2::new(
                    rect.min.x.min(room.x).max(work.min.x),
                    rect.min.y.min(room.y).max(work.min.y),
                );
                self.place_window(tab, Rect::from_min_size(min, size));
            }
        }
    }

    /// Where the floating window of each tab in one is (`DockHosted::windows`), a tab a joined
    /// dock stands in for too.
    pub(crate) fn window_places(&self) -> Vec<(TabId, DockWindowPlace)> {
        let windows: Vec<(Vec<TabId>, bool)> = self.state.with(|state| {
            let mut hosts = HashMap::<SurfaceId, Vec<TabId>>::default();
            for (_, host) in state.joined_groups() {
                if let Some(place) = state.find(standing_in(state, host)) {
                    hosts.entry(place.surface).or_default().push(host);
                }
            }
            let windows = state.windows().into_iter();
            windows
                .map(|window| {
                    let mut tabs = state.surface_tabs(window);
                    tabs.extend(hosts.remove(&window).unwrap_or_default());
                    (tabs, state.is_hidden(window))
                })
                .collect()
        });
        let mut places = Vec::new();
        for (tabs, hidden) in windows {
            let place = match hidden {
                true => Some(DockWindowPlace::Hidden),
                false => self.shown_place(&tabs),
            };
            places.extend(
                place
                    .into_iter()
                    .flat_map(|place| tabs.iter().map(move |tab| (*tab, place))),
            );
        }
        places
    }

    fn shown_place(&self, tabs: &[TabId]) -> Option<DockWindowPlace> {
        let first = *tabs.first()?;
        let rect = self.window_rect(first)?;
        let DockArea {
            display, screen, ..
        } = self.window_area(first)?;
        if let Some(snap) = tabs.iter().find_map(|tab| self.window_snap(*tab)) {
            return Some(DockWindowPlace::Snapped { snap, display });
        }
        Some(DockWindowPlace::At {
            rect: rect.translate(-screen.min.to_vec2()),
            display,
        })
    }

    pub(crate) fn step_area(&self, tab: TabId, backwards: bool) {
        let areas = untrack(|| self.areas());
        let own = untrack(|| self.display_of_window(tab));
        let Some(own) = areas.iter().position(|area| Some(area.display) == own) else {
            return;
        };
        if areas.len() < 2 {
            return;
        }
        let step = match backwards {
            true => areas.len() - 1,
            false => 1,
        };
        self.move_to_display(tab, areas[(own + step) % areas.len()].display);
    }

    pub(crate) fn snap_in_area(&self, tab: TabId, snap: DockSnap) {
        if let Some(area) = untrack(|| self.window_area(tab)) {
            self.snap_window(tab, snap, area.work);
        }
    }

    pub fn hide_window(&self, tab: TabId) {
        self.edit(|state| hide_floating(state, tab));
    }

    pub(crate) fn shown_windows(&self) -> Vec<TabId> {
        let tabs = self.state.with(|state| {
            let mut tabs = Vec::new();
            for surface in state.shown_windows() {
                tabs.extend(state.surface_tabs(surface));
            }
            tabs
        });
        tabs
    }

    fn cleared_windows(&self) -> Vec<TabId> {
        self.state.with(|state| {
            state
                .shown_windows()
                .into_iter()
                .filter_map(|surface| {
                    let leaves = state.leaves(surface);
                    leaves
                        .iter()
                        .find(|leaf| Some(**leaf) == state.focused_leaf())
                        .or(leaves.first())
                        .and_then(|leaf| state.active_tab(*leaf))
                })
                .collect()
        })
    }

    pub fn shows_desktop(&self) -> bool {
        self.cleared.with(Option::is_some) && self.cleared_windows().is_empty()
    }

    /// Hides every shown window; pressed again while none has been shown since, brings back what it hid.
    /// Anything shown meanwhile ends it, so the next press hides again.
    pub fn show_desktop(&self) {
        let shown = untrack(|| self.cleared_windows());
        if shown.is_empty()
            && let Some(cleared) = self.cleared.get_untracked()
        {
            self.cleared.set(None);
            self.edit(|state| {
                for tab in cleared.into_iter().rev() {
                    state.show(tab);
                }
            });
            return;
        }
        if shown.is_empty() {
            return;
        }
        let recent = untrack(|| self.state.with(DockState::recent_tabs));
        let mut order: Vec<TabId> = recent
            .into_iter()
            .filter(|tab| shown.contains(tab))
            .collect();
        let rest: Vec<TabId> = shown
            .iter()
            .copied()
            .filter(|tab| !order.contains(tab))
            .collect();
        order.extend(rest);
        self.edit(|state| {
            for tab in &order {
                if let Some(surface) = floating_surface(state, *tab) {
                    state.hide_window(surface);
                }
            }
        });
        self.cleared.set(Some(order));
    }

    pub fn group_of(&self, tab: TabId) -> Option<String> {
        self.declared_group(tab)
    }

    fn group_mates(&self, tab: TabId) -> Vec<TabId> {
        let Some(group) = self.group_of(tab) else {
            return Vec::new();
        };
        let mut same: Vec<TabId> = self
            .shown_windows()
            .into_iter()
            .filter(|other| self.group_of(*other).as_ref() == Some(&group))
            .collect();
        same.sort();
        same
    }

    /// Cycles the shown windows' tabs of the same `DockTab` `group` (one app's windows), in tab order.
    pub fn next_of_group(&self, tab: TabId, backwards: bool) {
        let same = untrack(|| self.group_mates(tab));
        let Some(at) = same.iter().position(|other| *other == tab) else {
            return;
        };
        if same.len() < 2 {
            return;
        }
        let next = match backwards {
            true => same[(at + same.len() - 1) % same.len()],
            false => same[(at + 1) % same.len()],
        };
        self.show(next);
    }

    /// Closes through the tab's own `on_close`, so the shell decides what closing means.
    pub fn close_tab(&self, tab: TabId) {
        self.close(tab);
    }

    fn toggle_window_fullscreen(&self, tab: TabId) {
        match untrack(|| self.fullscreen()) == Some(tab) {
            true => self.leave_fullscreen(),
            false => self.enter_fullscreen(tab),
        }
    }

    fn dialog_root(&self, tab: TabId) -> TabId {
        let mut tab = tab;
        let mut seen = vec![tab];
        while let Some(parent) = self.dialog_parent(tab) {
            if seen.contains(&parent) {
                break;
            }
            seen.push(parent);
            tab = parent;
        }
        tab
    }

    fn focused_window(&self) -> Option<TabId> {
        let focused = self.focused()?;
        let dialog = self
            .focused_dialog()
            .filter(|dialog| self.dialog_root(*dialog) == focused);
        let focused = dialog.unwrap_or(focused);
        let root = self.dialog_root(focused);
        let shown = self.state.with(|state| {
            floating_surface(state, root).is_some_and(|surface| !state.is_hidden(surface))
        });
        shown.then_some(focused)
    }

    fn focused_root(&self) -> Option<TabId> {
        let focused = self.focused_window()?;
        Some(self.dialog_root(focused))
    }

    /// The window manager's actions, with ids, labels and icons but no keys: the shell binds them.
    /// Each acts on the focused window (its focused tab, or a focused dock dialog) when that window floats
    /// and is shown, and is disabled while `disabled` is true (the desktop's lock screen).
    /// `dock.switch.next` and `previous` commit at once unless Alt, Ctrl or Super is held, in which case
    /// letting go of all of them commits.
    pub fn window_actions(&self, disabled: Memo<bool>) -> DockWindowActions {
        let layout = *self;
        let focused = create_memo(move || match disabled.get() {
            true => None,
            false => layout.focused_window(),
        });
        let root = create_memo(move || {
            focused.get()?;
            layout.focused_root()
        });
        let snap = create_memo(move || root.get().and_then(|tab| layout.window_snap(tab)));
        let has_focus = create_memo(move || focused.with(Option::is_some));
        let snapped_as = move |wanted: DockSnap| {
            create_memo(move || root.with(Option::is_some) && snap.get() != Some(wanted))
        };
        let on_root = move |act: fn(&DockHostLayout, TabId)| {
            move || {
                if let Some(tab) = root.get_untracked() {
                    act(&layout, tab);
                }
            }
        };
        let several = create_memo(move || root.with(Option::is_some) && layout.areas().len() > 1);
        let can_clear = create_memo(move || {
            !disabled.get() && (!layout.cleared_windows().is_empty() || layout.shows_desktop())
        });
        let shows_desktop = create_memo(move || layout.shows_desktop());
        let more_of_group = create_memo(move || {
            root.get()
                .is_some_and(|tab| layout.group_mates(tab).len() > 1)
        });
        let fullscreen = create_memo(move || {
            root.get()
                .is_some_and(|tab| layout.fullscreen() == Some(tab))
        });
        let switchable = create_memo(move || {
            let some = |state: &DockState| {
                state.all_tabs().len() > 1 || state.shown_windows() != state.windows()
            };
            !disabled.get() && layout.state.with(some)
        });
        let switching = create_memo(move || !disabled.get() && layout.switching());
        let modifiers = held_modifiers();
        let holding = move |held: beui_view::types::Modifiers| held.alt || held.ctrl || held.logo;
        create_effect(move || {
            if !holding(modifiers.get()) && untrack(|| layout.switching()) {
                untrack(|| layout.commit_switch());
            }
        });
        let switch = move |backwards: bool| {
            move || {
                match layout.switching() {
                    true => layout.step_switch(backwards),
                    false => layout.begin_switch(backwards),
                }
                if !holding(modifiers.get_untracked()) {
                    layout.commit_switch();
                }
            }
        };
        DockWindowActions {
            close: Action::new("dock.window.close", "Close window", move || {
                if let Some(tab) = focused.get_untracked() {
                    layout.close_tab(tab);
                }
            })
            .glyph(ICON_X)
            .enabled(has_focus),
            hide: Action::new(
                "dock.window.hide",
                "Hide window",
                on_root(DockHostLayout::hide_window),
            )
            .glyph(ICON_EYE_OFF)
            .enabled(create_memo(move || {
                let hides = root.get().is_some_and(|tab| layout.may_hide(tab));
                hides && snap.with(Option::is_none)
            })),
            snap_left: Action::new(
                "dock.window.snap_left",
                "Snap window to the left half",
                on_root(|layout, tab| match layout.window_snap(tab) {
                    Some(DockSnap::Right) => {
                        layout.unsnap_window(tab);
                    }
                    _ => layout.snap_in_area(tab, DockSnap::Left),
                }),
            )
            .glyph(ICON_PANEL_LEFT)
            .enabled(snapped_as(DockSnap::Left)),
            snap_right: Action::new(
                "dock.window.snap_right",
                "Snap window to the right half",
                on_root(|layout, tab| match layout.window_snap(tab) {
                    Some(DockSnap::Left) => {
                        layout.unsnap_window(tab);
                    }
                    _ => layout.snap_in_area(tab, DockSnap::Right),
                }),
            )
            .glyph(ICON_PANEL_RIGHT)
            .enabled(snapped_as(DockSnap::Right)),
            maximize: Action::new(
                "dock.window.maximize",
                "Maximize window",
                on_root(|layout, tab| layout.snap_in_area(tab, DockSnap::Fill)),
            )
            .glyph(ICON_MAXIMIZE_2)
            .enabled(snapped_as(DockSnap::Fill)),
            restore: Action::new(
                "dock.window.restore",
                "Restore window",
                on_root(|layout, tab| {
                    layout.unsnap_window(tab);
                }),
            )
            .glyph(ICON_MINIMIZE_2)
            .enabled(create_memo(move || snap.with(Option::is_some))),
            fullscreen: Action::new(
                "dock.window.fullscreen",
                "Show window full screen",
                on_root(DockHostLayout::toggle_window_fullscreen),
            )
            .glyph(ICON_MAXIMIZE)
            .checked(fullscreen)
            .enabled(create_memo(move || root.with(Option::is_some))),
            show_desktop: Action::new("dock.window.show_desktop", "Show desktop", move || {
                layout.show_desktop();
            })
            .glyph(ICON_MONITOR)
            .checked(shows_desktop)
            .enabled(can_clear),
            next_area: Action::new(
                "dock.window.next_area",
                "Move window to the next display",
                on_root(|layout, tab| layout.step_area(tab, false)),
            )
            .glyph(ICON_ARROW_RIGHT_TO_LINE)
            .enabled(several),
            previous_area: Action::new(
                "dock.window.previous_area",
                "Move window to the previous display",
                on_root(|layout, tab| layout.step_area(tab, true)),
            )
            .glyph(ICON_ARROW_LEFT_TO_LINE)
            .enabled(several),
            next_of_group: Action::new(
                "dock.window.next_of_group",
                "Switch to the app's next window",
                on_root(|layout, tab| layout.next_of_group(tab, false)),
            )
            .glyph(ICON_LAYERS)
            .enabled(more_of_group),
            switch_next: Action::new(
                "dock.switch.next",
                "Switch to the next window",
                switch(false),
            )
            .glyph(ICON_BRING_TO_FRONT)
            .enabled(switchable),
            switch_previous: Action::new(
                "dock.switch.previous",
                "Switch to the previous window",
                switch(true),
            )
            .glyph(ICON_BRING_TO_FRONT)
            .enabled(switchable),
            switch_cancel: Action::new("dock.switch.cancel", "Stop switching windows", move || {
                layout.cancel_switch()
            })
            .glyph(ICON_CIRCLE_X)
            .enabled(switching),
        }
    }
}
