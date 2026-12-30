//! Tool bars (`DockBar`): bands, floating runs and popped-out windows, and carrying a bar the user
//! drags. A carried bar is a carry on the drag board
//! (projects/be3/decisions/beui_drags_are_reachable_places.md): the dock is a drop site whose
//! places are the slots of every band the bar may dock in, read from the bars' laid-out rects,
//! and, away from them, wherever it floats: `closest(band slots, sticky)
//! .when_far(float).thrown()`. The band chosen shows the carried bar as it would lie there, the
//! bars beside it springing aside; away from them all it is drawn under the pointer, in a layer of
//! its own that takes no input at the bars' level. The dock's own bands are `reveal`'s. Each run of floating dock bars is its own
//! layer at `LayerLevel::Raised`: floating dock windows pass under it, menus and modals over it.

use be_lib_stable_hash::HashMap;
use be_lib_ui_types::LATE_PICTURE;
use beui_view::types::InertBelow;
use std::cell::RefCell;
use std::rc::Rc;

use beui_components_unstyled::OverlaysWithin;
use beui_components_unstyled::Window;
use beui_components_unstyled::{Glide, drag_board};
use beui_view::components::overlay::Overlay;
use beui_view::components::root::Root;
use beui_view::drag::{Candidate, Carry, DragPoint, DragSpec, Driver, closest, custom, floating};
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::OverlayAnchor;
use beui_view::reactive::*;
use beui_view::types::input::PointerId;
use beui_view::types::window::{WindowId, WindowPlacement, WindowReport};
use beui_view::types::{
    Align, Align2, Color, Direction, Extent, LayerLevel, Placement, PointerPress,
};
use beui_view::types::{Pos2, Rect, Sides, Vec2, pos2};
use beui_view::window::WindowHandle;
use std::time::Instant;

use beui_dock::{
    BarAutoHide, BarDrawn, DockBarControl, DockBarDriver, DockBarMove, DockDragStage, DockRequest,
    DockTabOpening, bar_menu,
};

use super::fluid::{DockCarriedLayer, Springing};
use super::reveal::DockEdgeBand;
use super::{
    DockAlign, DockBand, DockBarPlacement, DockDragged, DockEdge, DockMode, DockState, Entry,
    FLOAT_INSET, Held, State, TabId, holding_area, report_size,
};

const WINDOW_ROOM: f32 = 4096.0;
const WINDOW_SIZE: Vec2 = Vec2::new(240.0, 40.0);
const POP_OFFSET: Vec2 = Vec2::new(16.0, 16.0);
const BAND_SHARE: f32 = 0.12;
const BAND_MIN: f32 = 24.0;
const BAND_MAX: f32 = 56.0;
/// How near an edge, in bars (the carried bar's thickness), the pointer docks a bar in that
/// edge's band.
const DOCK_REACH: f32 = 1.0;
/// How far out, in bars, a band the pointer has reached holds on to it.
const DOCK_HOLD: f32 = 1.5;
/// A bar grabbed while floating over an edge docks there only once the pointer has come this
/// share of the way from where it grabbed towards the edge, so a grab alone keeps it floating.
const FLOAT_HOLD: f32 = 0.5;

pub struct DockBarBandHandle {
    pub edge: DockEdge,
    pub body: NodeId,
}

impl DockBarDriver for State {
    fn placement(&self, bar: TabId) -> Option<DockBarPlacement> {
        if !self.panels.is_alive() {
            return None;
        }
        self.lifting
            .looks(bar)
            .or_else(|| self.state.with(|state| state.bar_placement(bar)))
    }

    fn runs_beneath(&self, bar: TabId) -> bool {
        self.panels.is_alive() && self.stacks() && !self.state.with(|state| state.is_dock_bar(bar))
    }

    fn display(&self, bar: TabId) -> Option<u32> {
        let at = self.panels.is_alive().then(|| self.bar_display(bar))??;
        Some(self.display_number(at))
    }

    fn body_drawn(&self, bar: TabId, drawn: Option<BarDrawn>) {
        let bodies = self.lifting.bodies;
        if self.panels.is_alive()
            && bodies.with_untracked(|bodies| bodies.get(&bar).copied() != drawn)
        {
            bodies.update(|bodies| match drawn {
                Some(drawn) => {
                    bodies.insert(bar, drawn);
                }
                None => {
                    bodies.remove(&bar);
                }
            });
        }
    }

    fn is_hidden(&self, bar: TabId) -> bool {
        self.panels.is_alive() && self.state.with(|state| state.is_bar_hidden(bar))
    }

    fn set_hidden(&self, bar: TabId, hidden: bool) {
        if self.panels.is_alive() {
            self.hide_bar(bar, hidden);
        }
    }

    fn moving(&self, bar: TabId) -> bool {
        self.panels.is_alive() && self.carries(DockDragged::Bar(bar))
    }

    fn place(&self, bar: TabId, placement: DockBarPlacement) {
        if self.panels.is_alive() {
            self.place_bar(bar, placement);
        }
    }

    fn pop_out(&self, bar: TabId) {
        if self.panels.is_alive() {
            self.pop_out_bar(bar);
        }
    }

    fn carry(&self, bar: TabId, down: PointerPress) -> Option<Carry> {
        let dock = *self;
        if !dock.panels.is_alive() {
            return None;
        }
        // A bar in a window of its own that moves itself moves that window.
        if dock.moves_bar_window(bar) {
            return None;
        }
        let rect = dock.bar_home_rect(bar)?;
        let down = dock.at_home(DragPoint::of(down));
        Some(dock.lift_carry(bar, rect, down.pos - rect.min, false))
    }
}

/// Any node's paint order and window, for a carry the dock relays: the board notes only the
/// windows, and every place of a bar is in the dock's.
fn order_of(node: NodeId) -> (Vec<usize>, WindowId) {
    (Vec::new(), window_of(node))
}

impl State {
    /// Builds `bar`'s panel, in the scope of the `Kept` that keeps it (`State::kept`).
    pub(super) fn build_bar_panel(&self, bar: TabId) -> NodeId {
        let dock = *self;
        provide_kept_shown(self.shown);
        provide_context(DockTabOpening {
            tab: bar,
            openings: self.openings,
        });
        let panel = {
            let state = dock.state;
            // A bar it lends a host goes there while the host holds it: its choices go through
            // the host layout, which forwards them then, and its placement is the host's.
            let lent = dock
                .bars_lent
                .filter(|_| !state.with_untracked(|state| state.is_dock_bar(bar)));
            let placement = create_memo(move || {
                let hosted = lent.and_then(|lent| {
                    lent.hosted.with(|hosted| {
                        hosted
                            .as_ref()
                            .map(|hosted| hosted.state.bar_placement(bar))
                    })
                });
                hosted.unwrap_or_else(|| state.with(|state| state.bar_placement(bar)))
            });
            let place = Callback::new(move |placement: Option<DockBarPlacement>| match lent {
                Some(lent) => lent.request.call(DockRequest::PlaceBar(bar, placement)),
                None => match placement {
                    Some(placement) => dock.place_bar(bar, placement),
                    None => dock.pop_out_bar(bar),
                },
            });
            let hide = Callback::new(move |()| match lent {
                Some(lent) => lent.request.call(DockRequest::HideBar(bar, true)),
                None => dock.hide_bar(bar, true),
            });
            let auto_hide = BarAutoHide {
                offered: create_memo(move || dock.offers_auto_hide(bar)),
                on: create_memo(move || {
                    let band = dock.band_of(bar);
                    state.with(|state| band.is_some_and(|band| state.is_band_auto_hidden(&band)))
                }),
                set: Callback::new(move |hidden: bool| dock.auto_hide_band(bar, hidden)),
            };
            let menu = bar_menu(placement, place, hide, Some(auto_hide));
            provide_context(match lent {
                Some(lent) => {
                    DockBarControl::joined(bar, Rc::new(dock), menu, lent.hosted, lent.request)
                }
                None => DockBarControl::local(bar, Rc::new(dock), menu),
            });
            // A menu or panel open from the bar keeps its hidden band out from under it.
            let within = OverlaysWithin::new();
            provide_context(within);
            let reveal = dock.reveal;
            create_effect(move || {
                let held = within.any();
                untrack(|| reveal.hold(bar, held));
            });
            on_cleanup(move || reveal.hold(bar, false));
            self.content.call(bar)
        };
        self.bar_panels.value().borrow_mut().insert(bar, panel);
        let (panels, placements) = (self.bar_panels, self.bar_placements);
        let dock = *self;
        on_cleanup(move || {
            if panels.is_alive() {
                panels.value().borrow_mut().remove(&bar);
                dock.body_drawn(bar, None);
            }
            if placements.is_alive() {
                placements.update(|placements| {
                    placements.remove(&bar);
                });
            }
        });
        panel
    }

    fn place_bar(&self, bar: TabId, placement: DockBarPlacement) {
        if placement.is_window() {
            self.bar_placements.update(|placements| {
                placements.remove(&bar);
            });
        }
        self.edit(|state| state.set_bar_placement(bar, placement));
    }

    /// The level of a bar somewhere in `area` of the dock's window.
    pub(super) fn bar_level(&self, area: Rect) -> LayerLevel {
        match self.fullscreen_covers(area) {
            true => LayerLevel::Normal,
            false => LayerLevel::Raised,
        }
    }

    /// The band the dock's own bar `bar` is, or would be docked in.
    fn band_of(&self, bar: TabId) -> Option<DockBand> {
        let edge = self.state.with(|state| state.bar_placement(bar))?.edge();
        Some(self.band(self.bar_display(bar)?, edge))
    }

    fn auto_hide_band(&self, bar: TabId, hidden: bool) {
        if let Some(band) = untrack(|| self.band_of(bar)) {
            self.edit(|state| state.set_band_auto_hidden(band, hidden));
        }
    }

    fn hide_bar(&self, bar: TabId, hidden: bool) {
        self.edit(|state| state.set_bar_hidden(bar, hidden));
    }

    /// Whether `bar` shows in a window of its own: with its tab, or, one of the dock's own, while the
    /// display it is on is there.
    fn has_window(&self, state: &DockState, bar: TabId) -> bool {
        let popped = state.bar_placement(bar);
        popped.is_some_and(DockBarPlacement::is_window)
            && self.draws(state, bar)
            && state.is_bar_shown(bar, DockMode::Tiled)
            && (!state.is_dock_bar(bar) || state.bar_display(bar, &self.names.get()).is_some())
    }

    /// Where the `origin` of `bar`'s window counts from, in the points of the dock: the corner of
    /// what its tab shows, so that a layout two tabs share puts the window of each at its own.
    /// None while that is not laid out.
    fn window_corner(&self, bar: TabId) -> Option<Vec2> {
        let Some(owner) = self.state.with(|state| state.bar_owner(bar)) else {
            return Some(Vec2::ZERO);
        };
        let (_, pane) = self.page_of(owner)?;
        let pane = pane.try_get()?;
        let corner = follow_window_rect(pane)?.min;
        let corner = window_point(corner, window_of(pane), self.home()).unwrap_or(corner);
        Some(corner - self.rect.get().min)
    }

    /// `bar` in a window at `origin` of the dock, or as near as one can be grabbed there.
    fn windowed(&self, bar: TabId, edge: DockEdge, origin: Pos2, size: Vec2) -> DockBarPlacement {
        untrack(|| {
            let origin = self.clamped_origin(Rect::from_min_size(origin, size));
            let origin = origin - self.window_corner(bar).unwrap_or_default();
            DockBarPlacement::Window { edge, origin }
        })
    }

    fn pop_out_bar(&self, bar: TabId) {
        let dock = self.rect.get_untracked();
        let rect = self.bar_panel_rect(bar);
        let origin = rect.map_or(pos2(FLOAT_INSET.x, FLOAT_INSET.y), |rect| {
            rect.min - dock.min.to_vec2() + POP_OFFSET
        });
        let size = rect.map_or(WINDOW_SIZE, |rect| rect.size());
        let edge = self
            .state
            .with_untracked(|state| state.bar_placement(bar))
            .map_or(DockEdge::Top, DockBarPlacement::edge);
        self.place_bar(bar, self.windowed(bar, edge, origin, size));
    }

    pub(super) fn ask_bar(&self, request: DockRequest) {
        match request {
            DockRequest::PlaceBar(bar, Some(placement)) => self.place_bar(bar, placement),
            DockRequest::PlaceBar(bar, None) => self.pop_out_bar(bar),
            DockRequest::MoveBar(bar, moved) => self.carry_bar(bar, moved),
            DockRequest::HideBar(bar, hidden) => self.hide_bar(bar, hidden),
            DockRequest::Show(_)
            | DockRequest::Open(..)
            | DockRequest::GiveKeyboard(_)
            | DockRequest::Restore(_)
            | DockRequest::Fullscreen(_)
            | DockRequest::PlaceWindow(..) => {}
        }
    }

    fn moves_bar_window(&self, bar: TabId) -> bool {
        let windowed = self
            .state
            .with_untracked(|state| state.bar_placement(bar))
            .is_some_and(DockBarPlacement::is_window);
        if !windowed || untrack(|| self.stacks()) || self.bar_window_in_dock(bar) {
            return false;
        }
        let handle = self.bar_windows.value().borrow().get(&bar).copied();
        handle.is_some_and(WindowHandle::begin_move)
    }

    /// A bar an app's grip carries across the app protocol: `moved.at` is the pointer in the
    /// bar as it was laid out when the carry began.
    fn carry_bar(&self, bar: TabId, moved: DockBarMove) {
        if self.lifting.window_moved.get() == Some(bar) {
            if moved.stage != DockDragStage::Move {
                self.lifting.window_moved.set(None);
            }
            return;
        }
        let relayed = self
            .relayed
            .get_untracked()
            .filter(|(held, _)| *held == bar);
        let rect = match relayed {
            Some((_, rect)) => Some(rect),
            None => self.bar_home_rect(bar),
        };
        let Some(rect) = rect else {
            return;
        };
        let mut point = DragPoint::at(rect.min + moved.at.to_vec2(), Default::default());
        point.window = self.home();
        match moved.stage {
            DockDragStage::Move if relayed.is_some() => self.relay(point),
            DockDragStage::Move => {
                if self.relayed.get_untracked().is_some() {
                    return;
                }
                if self.moves_bar_window(bar) {
                    self.lifting.window_moved.set(Some(bar));
                    return;
                }
                self.relay_lift(bar, rect, moved.at.to_vec2(), point);
            }
            DockDragStage::Drop if relayed.is_some() => {
                self.relay(point);
                self.relay_end(false);
            }
            DockDragStage::Cancel if relayed.is_some() => self.relay_end(true),
            DockDragStage::Drop | DockDragStage::Cancel => {}
        }
    }

    /// The carry of `bar`, laid out at `rect` (in the dock's window) and held `grab` from its
    /// top left corner. The item the board carries is a square as long as the bar, centred on
    /// the pointer: a band then chooses by how near the pointer comes across it, whichever way
    /// the bar lies, and a slot by how near it comes along it (`following`). The dock draws the bar
    /// itself: in the slot chosen, or under the pointer away from them all (`DockBarLifted`).
    fn lift_carry(&self, bar: TabId, rect: Rect, grab: Vec2, hosted: bool) -> Carry {
        let dock = *self;
        let state = self.state.get_untracked();
        let placement = untrack(|| self.bar_lies(&state, bar));
        let edge = placement.map_or(DockEdge::Top, DockBarPlacement::edge);
        let floated = match placement {
            Some(DockBarPlacement::Over(edge, _)) => self
                .bar_pane(bar)
                .map(|(_, _, pane)| (edge, edge_distance(pane, edge, rect.min + grab))),
            _ => None,
        };
        self.lifting.drawn.set(None);
        self.lifting.lift.set(Some(Lift {
            bar,
            edge,
            grab,
            size: rect.size(),
            from: untrack(|| self.bar_display(bar)).zip(placement),
            floated,
            hosted,
        }));
        let length = rect.width().max(rect.height());
        Carry::new(self.carry(DockDragged::Bar(bar)))
            .drawn_by_site()
            .kept_in(self.home())
            .item(Rect::from_center_size(Pos2::ZERO, Vec2::splat(length)))
            .outside(move |point| dock.bar_outside(bar, point))
    }

    /// Lifts `bar` for a carry the dock relays (`PointerId::Relayed`) for an app's grip, at
    /// `point` in its window.
    fn relay_lift(&self, bar: TabId, rect: Rect, grab: Vec2, point: DragPoint) {
        let carry = self.lift_carry(bar, rect, grab, true);
        let point = DragPoint {
            pointer: PointerId::Relayed,
            ..point
        };
        if drag_board().lift(carry, point).is_some() {
            self.relayed.set(Some((bar, rect)));
        }
    }

    fn relay(&self, point: DragPoint) {
        let point = DragPoint {
            pointer: PointerId::Relayed,
            ..point
        };
        Driver::track(&*drag_board(), point, &order_of);
    }

    /// Lets go of the carry the dock relays: dropped where it was last moved, or put back.
    fn relay_end(&self, cancelled: bool) {
        self.relayed.set(None);
        Driver::release(&*drag_board(), PointerId::Relayed, cancelled, &order_of);
    }

    /// Puts down a bar an app's grip carries once the dock has the bar no more: an app that
    /// stopped never says how its carry ends.
    pub(super) fn put_down_when_gone(&self) {
        let dock = *self;
        create_effect(move || {
            let held = dock.relayed.get().map(|(bar, _)| bar);
            if held.is_some_and(|bar| !dock.state.with(|state| state.bars().contains(&bar))) {
                untrack(|| dock.relay_end(true));
            }
        });
    }

    fn bar_home_rect(&self, bar: TabId) -> Option<Rect> {
        let rect = self.bar_panel_rect(bar)?;
        let placement = self
            .state
            .with_untracked(|state| state.bar_placement(bar))?;
        let origin = match placement {
            DockBarPlacement::Window { origin, .. } if !untrack(|| self.stacks()) => origin,
            _ => return Some(rect),
        };
        let window = self
            .bar_windows
            .value()
            .borrow()
            .get(&bar)
            .map(|handle| handle.id);
        if let Some(min) = window.and_then(|window| window_point(rect.min, window, self.home())) {
            return Some(Rect::from_min_size(min, rect.size()));
        }
        let dock = self.rect.get_untracked();
        let origin = untrack(|| {
            let origin = origin + self.window_corner(bar).unwrap_or_default();
            self.clamped_origin(Rect::from_min_size(origin, rect.size()))
        });
        Some(Rect::from_min_size(
            dock.min + origin.to_vec2(),
            rect.size(),
        ))
    }

    /// Whether it shows one tab at a time, with no windows: a bar that has one is over the middle
    /// of its edge.
    fn stacks(&self) -> bool {
        self.mode.get() == DockMode::Stacked
    }

    fn bar_window_in_dock(&self, bar: TabId) -> bool {
        if !self.opens.get_untracked() {
            return true;
        }
        let window = self
            .bar_windows
            .value()
            .borrow()
            .get(&bar)
            .map(|handle| handle.id);
        window.is_none_or(|window| window_point(Pos2::ZERO, window, self.home()).is_some())
    }

    /// `bar`'s panel, once it is built.
    pub(super) fn bar_panel(&self, bar: TabId) -> Option<NodeId> {
        self.bar_panels.try_value()?.borrow().get(&bar).copied()
    }

    fn bar_panel_rect(&self, bar: TabId) -> Option<Rect> {
        window_rect(self.bar_panel(bar)?)
    }

    /// Where `bar` shows, with its body and pane rects.
    fn bar_pane(&self, bar: TabId) -> Option<(BarOn, Rect, Rect)> {
        let state = self.state.get_untracked();
        if state.is_dock_bar(bar) {
            return self.display_areas(untrack(|| self.bar_display(bar))?);
        }
        self.tab_areas(state.bar_owner(bar)?)
    }

    /// A display and what its bands leave of it.
    fn display_areas(&self, at: usize) -> Option<(BarOn, Rect, Rect)> {
        let (body, pane) = untrack(|| (self.display_body(at), self.display_rect(at)));
        pane.is_positive()
            .then_some((BarOn::Display(at), body, pane))
    }

    /// The body and the pane of the page that the bars of `tab` are around.
    fn page_of(&self, tab: TabId) -> Option<(NodeRef, NodeRef)> {
        self.bar_bodies.with(|bodies| {
            let mut bodies = bodies.iter();
            let (_, body, pane) =
                bodies.find(|(owners, ..)| owners.with(|owners| owners.contains(&tab)))?;
            Some((*body, *pane))
        })
    }

    /// How far down what the tabs of `holder` show together the page starts that their bars lie over:
    /// below what any panel in sight says of it. `None` while none is.
    fn page_top(&self, holder: BarHolder) -> Option<f32> {
        let BarHolder::Tabs(owners) = holder else {
            return None;
        };
        let mode = self.mode.get();
        let shown: Vec<TabId> = self.state.with(|state| {
            let shown = |owner: &TabId| state.shown_of_page(*owner, mode);
            owners.with(|owners| owners.iter().flat_map(shown).collect())
        });
        self.page_tops.with(|tops| {
            let tops = shown.iter().filter_map(|tab| tops.get(tab));
            tops.map(|(_, top)| top.get()).reduce(f32::max)
        })
    }

    /// What `tab` shows, with its body and pane rects.
    fn tab_areas(&self, tab: TabId) -> Option<(BarOn, Rect, Rect)> {
        let mode = self.mode.get_untracked();
        if !self
            .state
            .with_untracked(|state| state.is_page_shown(tab, mode))
        {
            return None;
        }
        let (body, pane) = untrack(|| self.page_of(tab))?;
        let body = body.try_get().and_then(window_rect)?;
        let pane = pane.try_get().and_then(window_rect).unwrap_or(body);
        Some((BarOn::Tab(tab), body, pane))
    }

    /// Where a carried `bar` may land, each with its body and pane rects: any display for the
    /// dock's own bars, else what its tab shows.
    fn landings(&self, bar: TabId) -> Vec<(BarOn, Rect, Rect)> {
        let owner = self.state.with_untracked(|state| state.bar_owner(bar));
        if let Some(owner) = owner {
            return self.tab_areas(owner).into_iter().collect();
        }
        let displays = self.names.with_untracked(Vec::len).max(1);
        (0..displays)
            .filter_map(|at| self.display_areas(at))
            .collect()
    }

    /// Of the panes a carried `bar` may land on, the first holding `pos`.
    fn pane_at(&self, bar: TabId, pos: Pos2) -> Option<(BarOn, Rect, Rect)> {
        self.landings(bar)
            .into_iter()
            .find(|(_, _, pane)| pane.contains(pos))
    }

    /// Where a tab's bar lies: where it was placed, but showing one tab at a time one declared
    /// beside its tab always lies beside it. One over it would look the same there and leave the
    /// page's end beneath it.
    fn bar_lies(&self, state: &DockState, bar: TabId) -> Option<DockBarPlacement> {
        let placed = state.bar_placement(bar)?;
        Some(match self.keeps_beside(state, bar) {
            true => DockBarPlacement::Beside(placed.edge(), placed.align()),
            false => placed,
        })
    }

    /// Whether the dock draws `bar`: not one hidden, nor one it lends that the host shows.
    fn draws(&self, state: &DockState, bar: TabId) -> bool {
        let taken =
            (self.bars_lent).is_some_and(|lent| lent.taken.with(|taken| taken.contains(&bar)));
        !state.is_bar_hidden(bar) && !taken
    }

    fn keeps_beside(&self, state: &DockState, bar: TabId) -> bool {
        self.stacks() && !state.is_dock_bar(bar) && self.bar_beside.call(bar)
    }

    fn stacked_on(&self, bar: TabId, on: BarOn, placement: DockBarPlacement) -> Vec<(TabId, Rect)> {
        let state = self.state.get_untracked();
        let held = match on {
            BarOn::Tab(tab) => state.bars_of(Some(tab)),
            BarOn::Display(at) => self
                .names
                .with_untracked(|displays| state.bars_on(at, displays)),
        };
        held.into_iter()
            .filter(|other| {
                *other != bar && untrack(|| self.bar_lies(&state, *other)) == Some(placement)
            })
            .filter_map(|other| Some((other, self.bar_panel_rect(other)?)))
            .collect()
    }

    /// Where a carried bar can land, read at the lift from where the bars are laid out: each
    /// slot of each band of each pane it may land on (`band_slots`), open while the pointer
    /// is over that pane within `DOCK_REACH` of its edge, the slot nearest along the band
    /// chosen and held until another is clearly nearer; farther from every band it floats
    /// (`float_at`); and a release at speed carries on along its path before choosing. A bar
    /// grabbed while floating over an edge reaches that edge's band only once pulled halfway
    /// from where it was grabbed towards the edge.
    pub(super) fn bar_spec(&self, bar: TabId, tiles: NodeRef) -> DragSpec<BarPlace> {
        let Some(lift) = self
            .lifting
            .lift
            .get_untracked()
            .filter(|lift| lift.bar == bar)
        else {
            return floating();
        };
        let Some(origin) = tiles.try_get().and_then(window_rect).map(|tiles| tiles.min) else {
            return floating();
        };
        let own = self.bar_pane(bar).map(|(on, ..)| on);
        let thickness = lift.size.x.min(lift.size.y);
        let mut bands = Vec::new();
        for (on, body, pane) in self.landings(bar) {
            for edge in DockEdge::ALL {
                let slots = self.band_slots(bar, on, edge, (body, pane), lift.size);
                let slots: Vec<Candidate<BarPlace>> = slots
                    .into_iter()
                    .map(|(place, rest, label)| {
                        Candidate::new(place, rest.translate(-origin.to_vec2()), tiles)
                            .labelled(label)
                    })
                    .collect();
                if slots.is_empty() {
                    continue;
                }
                let floated = lift
                    .floated
                    .filter(|(over, _)| *over == edge && Some(on) == own);
                // Reached within `DOCK_REACH` of the edge, from a little past it too, where a
                // pointer carrying a bar to the edge of the window may end up, and held on to
                // out to `DOCK_HOLD` once reached.
                let reached = pane.expand(thickness);
                let held = Rc::new(std::cell::Cell::new(false));
                bands.push(closest(slots).following(edge.direction()).open_where(
                    move |point: DragPoint| {
                        let from_edge = edge_distance(pane, edge, point.pos);
                        let reach = match held.get() {
                            true => DOCK_HOLD,
                            false => DOCK_REACH,
                        } * thickness;
                        let open = reached.contains(point.pos)
                            && from_edge <= reach
                            && floated.is_none_or(|(_, grabbed)| from_edge <= grabbed * FLOAT_HOLD);
                        held.set(open);
                        open
                    },
                ));
            }
        }
        let dock = *self;
        let float = custom(tiles, move |local: Pos2, _| {
            let tiles = tiles.try_get().and_then(window_rect)?;
            Some(dock.float_at(bar, tiles.min + local.to_vec2()))
        });
        // A band's reach is where it is open, so the bands hold the bar wherever one is;
        // only a floating bar is thrown: let go at speed in a band, it docks there. With
        // motion reduced nothing is thrown, as nothing would be seen flying.
        let float = match motion().animates() {
            true => float.thrown(),
            false => float,
        };
        closest(bands).when_far(float).with_distance(f32::INFINITY)
    }

    /// The slots of `edge`'s band of a pane (`areas`: its body and its whole rect, bands
    /// included), each with where a bar of `size` rests there, in the window's points, and
    /// what a screen reader says for it. A run of bars (`Beside(edge, align)`) gives a slot at
    /// each gap between its bars and at its ends, each resting across the gap, so the slot
    /// chosen is the gap nearest the pointer; an empty run gives one where the bar would sit
    /// alone. Across, each rests in a band a bar thick along the pane's edge.
    fn band_slots(
        &self,
        bar: TabId,
        on: BarOn,
        edge: DockEdge,
        (body, area): (Rect, Rect),
        size: Vec2,
    ) -> Vec<(BarPlace, Rect, String)> {
        let (length, thickness) = (size.x.max(size.y), size.x.min(size.y));
        let (body, area) = match on {
            BarOn::Tab(_) if untrack(|| self.stacks()) => {
                (body.shrink(self.bar_margin), area.shrink(self.bar_margin))
            }
            _ => (body, area),
        };
        let rest = |along: f32| {
            let (start, end) = (along - length / 2.0, along + length / 2.0);
            match edge {
                DockEdge::Top => {
                    Rect::from_min_max(pos2(start, area.top()), pos2(end, area.top() + thickness))
                }
                DockEdge::Bottom => Rect::from_min_max(
                    pos2(start, area.bottom() - thickness),
                    pos2(end, area.bottom()),
                ),
                DockEdge::Left => {
                    Rect::from_min_max(pos2(area.left(), start), pos2(area.left() + thickness, end))
                }
                DockEdge::Right => Rect::from_min_max(
                    pos2(area.right() - thickness, start),
                    pos2(area.right(), end),
                ),
            }
        };
        let named = match on {
            BarOn::Tab(tab) => format!(
                "the {} band of {}",
                edge_name(edge),
                self.entry_title(Entry::Tab(tab))
            ),
            BarOn::Display(0) => format!("the {} band", edge_name(edge)),
            BarOn::Display(at) => format!("the {} band of display {}", edge_name(edge), at + 1),
        };
        let (start, end) = (along_start(edge, body), along_end(edge, body));
        let mut slots = Vec::new();
        for align in DockAlign::ALL {
            let placement = DockBarPlacement::Beside(edge, align);
            let lined = self.stacked_on(bar, on, placement);
            let gaps: Vec<f32> = match lined.as_slice() {
                [] => vec![match align {
                    DockAlign::Start => start + length / 2.0,
                    DockAlign::Center => (start + end) / 2.0,
                    DockAlign::End => end - length / 2.0,
                }],
                lined => std::iter::once(along_start(edge, lined[0].1))
                    .chain(lined.windows(2).map(|pair| {
                        (along_end(edge, pair[0].1) + along_start(edge, pair[1].1)) / 2.0
                    }))
                    .chain(std::iter::once(along_end(edge, lined[lined.len() - 1].1)))
                    .collect(),
            };
            for (slot, along) in gaps.into_iter().enumerate() {
                slots.push((
                    BarPlace {
                        placement,
                        slot,
                        on: Some(on),
                        shown: true,
                    },
                    rest(along),
                    named.clone(),
                ));
            }
        }
        slots
    }

    /// Where a bar let go at `pos` (in the dock's window) away from every band floats: over the
    /// edge of the pane under it that it is nearest, in the third of that edge it is in and
    /// among the bars floating there by how far in it is; outside every pane it may land on, in
    /// a window of its own, held where it was grabbed. The place floating over an edge shows
    /// while carried only within two bands of that edge, or of the bars floating there; farther
    /// in, the bar floats as it was until let go. A point past every display (a throw's path runs
    /// on out of them) is taken where it leaves the nearest.
    fn float_at(&self, bar: TabId, pos: Pos2) -> BarPlace {
        let bodies = (0..self.names.with_untracked(Vec::len).max(1))
            .map(|at| untrack(|| self.display_body(at)));
        let at = Rect::from_min_size(pos, Vec2::ZERO);
        let area = holding_area(at, bodies.map(|body| (body, body)))
            .unwrap_or_else(|| self.rect.get_untracked());
        let pos = pos2(
            pos.x.clamp(area.left(), area.right() - 1.0),
            pos.y.clamp(area.top(), area.bottom() - 1.0),
        );
        // Showing one tab at a time it has no windows, and the pane that shows the bar takes it.
        let own = || {
            let (on, body, pane) = self.bar_pane(bar)?;
            Some((on, body, pane)).filter(|_| untrack(|| self.stacks()))
        };
        if let Some((on, body, pane)) = self.pane_at(bar, pos).or_else(own) {
            let pos = pos2(
                pos.x.clamp(pane.left(), pane.right()),
                pos.y.clamp(pane.top(), pane.bottom()),
            );
            let (edge, distance) = nearest_edge(pane, pos);
            let near = reach(pane, body, edge) + band(body) * 2.0;
            let state = self.state.get_untracked();
            let beside = untrack(|| self.keeps_beside(&state, bar));
            if beside && let Some(lift) = self.lifting.lift.get_untracked() {
                let slots = self.band_slots(bar, on, edge, (body, pane), lift.size);
                let along = along_of(edge, pos);
                let off = |rest: &Rect| (along_of(edge, rest.center()) - along).abs();
                let nearest = slots
                    .into_iter()
                    .min_by(|(_, one, _), (_, other, _)| off(one).total_cmp(&off(other)));
                if let Some((place, ..)) = nearest {
                    return BarPlace {
                        shown: distance < near,
                        ..place
                    };
                }
            }
            let placement = DockBarPlacement::Over(edge, along_third(body, edge, pos));
            let stacked = self.stacked_on(bar, on, placement);
            let slot = stacked
                .iter()
                .filter(|(_, rect)| centre_reach(pane, *rect, edge) < distance)
                .count();
            let over = stacked
                .iter()
                .map(|(_, rect)| reach_far(pane, *rect, edge))
                .fold(0.0_f32, f32::max);
            return BarPlace {
                placement,
                slot,
                on: Some(on),
                shown: distance < near.max(over + band(body)),
            };
        }
        let lift = self.lifting.lift.get_untracked();
        let (grab, size, edge) = lift.map_or((Vec2::ZERO, WINDOW_SIZE, DockEdge::Top), |lift| {
            (lift.grab, lift.size, lift.edge)
        });
        let dock = self.rect.get_untracked();
        let origin = pos - dock.min.to_vec2() - grab;
        BarPlace {
            placement: self.windowed(bar, edge, origin, size),
            slot: 0,
            on: None,
            shown: false,
        }
    }

    /// Drops a carried bar on `place`.
    pub(super) fn commit_bar(&self, bar: TabId, place: BarPlace) {
        if place.placement.is_window() {
            // No line takes it over from where it was carried.
            self.lifting.drawn.set(None);
            self.place_bar(bar, place.placement);
            return;
        }
        let dock = *self;
        self.edit(|state| {
            dock.names
                .with_untracked(|displays| place.apply(state, bar, displays));
        });
    }

    fn at_home(&self, point: DragPoint) -> DragPoint {
        let home = self.home();
        match window_point(point.pos, point.window, home) {
            Some(pos) => DragPoint {
                pos,
                window: home,
                ..point
            },
            None => point,
        }
    }

    fn bar_outside(&self, bar: TabId, _: DragPoint) {
        if !self.opens.get_untracked() {
            return;
        }
        let edge = self
            .state
            .with_untracked(|state| state.bar_placement(bar))
            .map_or(DockEdge::Top, DockBarPlacement::edge);
        let origin = pos2(FLOAT_INSET.x, FLOAT_INSET.y);
        self.place_bar(bar, DockBarPlacement::Window { edge, origin });
        self.bar_placements.update(|placements| {
            placements.insert(bar, WindowPlacement::AtPointer);
        });
    }

    pub(super) fn bars_at(
        &self,
        holder: BarHolder,
        edge: DockEdge,
        stacked: bool,
        wanted: impl Fn(DockBarPlacement) -> bool + 'static,
    ) -> Memo<Vec<TabId>> {
        let dock = *self;
        create_memo(move || {
            let mut bars = dock.shown(|state: &DockState| -> Vec<TabId> {
                let held = match holder {
                    BarHolder::Tabs(owners) => owners.with(|owners| {
                        let bars = owners.iter().flat_map(|owner| state.bars_of(Some(*owner)));
                        bars.collect()
                    }),
                    BarHolder::Display(at) => {
                        dock.names.with(|displays| state.bars_on(at, displays))
                    }
                };
                held.into_iter()
                    .filter(|bar| dock.draws(state, *bar))
                    .filter(|bar| dock.bar_lies(state, *bar).is_some_and(&wanted))
                    .collect()
            });
            if stacked && matches!(edge, DockEdge::Bottom | DockEdge::Right) {
                bars.reverse();
            }
            bars
        })
    }

    pub(super) fn shown<R>(&self, read: impl FnOnce(&DockState) -> R) -> R {
        let mut read = Some(read);
        let previewed = self.lifting.told.with(|told| {
            let Told(state) = told.as_ref()?;
            Some(read.take()?(state))
        });
        match previewed {
            Some(value) => value,
            None => self
                .state
                .with(|state| read.take().expect("read once")(state)),
        }
    }
}

/// The bar a carry lifted and how: where it was grabbed, its size, the edge it was on, the
/// display and placement the dock's own bar left (whose layer stays open, as the press began
/// there), and, grabbed floating over an edge, that edge and how far from it the pointer grabbed,
/// and whether an app's grip carries it across the app protocol.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Lift {
    bar: TabId,
    edge: DockEdge,
    grab: Vec2,
    size: Vec2,
    pub(super) from: Option<(usize, DockBarPlacement)>,
    floated: Option<(DockEdge, f32)>,
    hosted: bool,
}

/// Where a bar shows: on a display of the dock's, by its place among them, for the dock's own bars,
/// else around what the tab it belongs to shows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum BarOn {
    Display(usize),
    Tab(TabId),
}

/// Where a carried bar would land: its placement, its slot among the bars there, what it would show
/// on (none for a window), and whether the dock shows it there while it is carried (a window, or a
/// floating place far from its edge, only takes it when let go).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct BarPlace {
    placement: DockBarPlacement,
    slot: usize,
    on: Option<BarOn>,
    shown: bool,
}

impl BarPlace {
    fn apply(self, state: &mut DockState, bar: TabId, displays: &[String]) {
        match self.on {
            Some(BarOn::Display(at)) => {
                state.place_dock_bar(bar, at, displays, self.placement, self.slot);
            }
            Some(BarOn::Tab(_)) => state.place_tab_bar(bar, self.placement, self.slot),
            None => state.set_bar_placement(bar, self.placement),
        }
    }
}

/// Where one bar shows.
#[derive(Clone, Copy, PartialEq)]
enum Look {
    Nowhere,
    /// Under the pointer that carries it, or where that let go of it.
    Under(Lift),
    At(BarPlace),
}

impl Look {
    /// As `state` has `bar`, on one of `displays` if it is the dock's own.
    fn of(state: &DockState, bar: TabId, displays: &[String]) -> Option<Self> {
        let placement = state.bar_placement(bar)?;
        if state.is_bar_hidden(bar) {
            return Some(Look::Nowhere);
        }
        let (on, there) = match state.bar_owner(bar) {
            Some(owner) => (Some(BarOn::Tab(owner)), state.bars_of(Some(owner))),
            None => match state.bar_display(bar, displays) {
                Some(at) => (Some(BarOn::Display(at)), state.bars_on(at, displays)),
                None => (None, Vec::new()),
            },
        };
        let beside = |other: &&TabId| {
            let other = state.bar_placement(**other);
            other.is_some_and(|other| other.same_place(placement))
        };
        Some(Look::At(BarPlace {
            placement,
            slot: (there.iter().filter(beside).position(|other| *other == bar)).unwrap_or(0),
            on,
            shown: true,
        }))
    }

    /// The placement a bar that shows takes: floating under the pointer.
    fn placement(self) -> Option<DockBarPlacement> {
        match self {
            Look::Nowhere => None,
            Look::Under(lift) => Some(DockBarPlacement::Window {
                edge: lift.edge,
                origin: Pos2::ZERO,
            }),
            Look::At(place) => Some(place.placement),
        }
    }

    /// Where it is, over what it would lie beside.
    fn over(self) -> Self {
        match self {
            Look::At(place) if place.placement.is_beside() => Look::At(BarPlace {
                placement: DockBarPlacement::Over(place.placement.edge(), place.placement.align()),
                ..place
            }),
            look => look,
        }
    }

    /// Whether a bar lies along another direction here than it is `drawn` along.
    fn turns(self, drawn: Option<&BarDrawn>) -> bool {
        match (drawn, self.placement()) {
            (Some(BarDrawn::Along(drawn)), Some(along)) => along.direction() != *drawn,
            _ => false,
        }
    }

    fn apply(self, state: &mut DockState, bar: TabId, displays: &[String]) {
        match self {
            Look::Nowhere | Look::Under(_) => state.set_bar_hidden(bar, true),
            Look::At(place) => {
                state.set_bar_hidden(bar, false);
                place.apply(state, bar, displays);
            }
        }
    }
}

/// The bars that show otherwise than the dock's state has them: a carried one where it would land,
/// one not measured yet nowhere, one lent over its page, and one that turns as it did.
#[derive(PartialEq)]
struct Lie {
    looks: Vec<(TabId, Look)>,
    /// Whether one is carried.
    carried: bool,
}

/// The dock's state with a `Lie` told, new each time it is made.
struct Told(Rc<DockState>);

impl PartialEq for Told {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Which bars turned for longer than they are waited for (`LATE_PICTURE`), each by itself, of those
/// that `turning` says turn.
fn late_bars(turning: Memo<Vec<TabId>>) -> Signal<Vec<TabId>> {
    let late = create_signal(Vec::<TabId>::new());
    // When each of the others has been waited for.
    let ends = store(RefCell::new(Vec::<(TabId, Instant)>::new()));
    let waits = create_timer(move || {
        let (now, ends) = (now(), ends.value());
        let mut ends = ends.borrow_mut();
        let over = ends.extract_if(.., |(_, end)| *end <= now);
        let over: Vec<TabId> = over.map(|(bar, _)| bar).collect();
        let next = ends.iter().map(|(_, end)| *end - now).min();
        drop(ends);
        if !over.is_empty() {
            late.update(|late| late.extend(over));
        }
        next
    });
    create_effect(move || {
        let turning = turning.get();
        let (now, ends) = (now(), ends.value());
        if late.with_untracked(|late| late.iter().any(|bar| !turning.contains(bar))) {
            untrack(|| late.update(|late| late.retain(|bar| turning.contains(bar))));
        }
        let mut ends = ends.borrow_mut();
        ends.retain(|(bar, _)| turning.contains(bar));
        for bar in turning {
            let known = ends.iter().any(|(held, _)| *held == bar)
                || late.with_untracked(|late| late.contains(&bar));
            if !known {
                ends.push((bar, now + LATE_PICTURE));
            }
        }
        match ends.iter().map(|(_, end)| *end).min() {
            Some(end) => waits.start(end.saturating_duration_since(now)),
            None => waits.stop(),
        }
    });
    late
}

#[derive(Clone, Copy)]
pub(super) struct Lifting {
    /// What the bar site chose for the carried bar (its `over`).
    pub(super) over: Signal<Option<ReadSignal<Option<BarPlace>>>>,
    /// The bar the dock's carry lifted, while the board carries it.
    pub(super) lifted: Memo<Option<Lift>>,
    lift: Signal<Option<Lift>>,
    /// A bar and where it was drawn last under the pointer, in the dock's window, which the slot it
    /// comes to glides from.
    drawn: Signal<Option<(TabId, Pos2)>>,
    window_moved: StoredCell<Option<TabId>>,
    /// How the bars that others draw are drawn (`DockBarControl::body_drawn`).
    bodies: Signal<HashMap<TabId, BarDrawn>>,
    /// The bars that do not show just as the state has them.
    lies: Memo<Option<Rc<Lie>>>,
    /// The state with those told, while there are any.
    told: Memo<Option<Told>>,
    /// That while one is carried, whose slots glide as it changes.
    carried: Memo<Option<Rc<Lie>>>,
}

impl Lifting {
    pub(super) fn new(
        state: Binding<DockState>,
        names: Memo<Vec<String>>,
        carried: Memo<Option<TabId>>,
        shown: Signal<Option<(TabId, DockBarPlacement)>>,
    ) -> Self {
        let lift = create_signal(None::<Lift>);
        let over = create_signal(None::<ReadSignal<Option<BarPlace>>>);
        let bodies = create_signal(HashMap::default());
        let lifted = create_memo(move || {
            let bar = carried.get()?;
            lift.get().filter(|lift| lift.bar == bar)
        });
        // Of the bars others draw and the carried one, by bar: where each would show.
        let wanted = create_memo(move || {
            let lift = lifted.get();
            let mut bars: Vec<TabId> = bodies.with(|bodies| bodies.keys().copied().collect());
            bars.extend(lift.map(|lift| lift.bar));
            bars.sort_unstable();
            bars.dedup();
            let look = |bar: TabId| {
                if let Some(lift) = lift.filter(|lift| lift.bar == bar) {
                    return Some(landing(over).map_or(Look::Under(lift), Look::At));
                }
                if bodies.with(|bodies| bodies.get(&bar) == Some(&BarDrawn::Unmeasured)) {
                    return Some(Look::Nowhere);
                }
                let look =
                    names.with(|displays| state.with(|state| Look::of(state, bar, displays)));
                match bodies.with(|bodies| bodies.get(&bar) == Some(&BarDrawn::Lent)) {
                    true => look.map(Look::over),
                    false => look,
                }
            };
            let looks = bars.into_iter().filter_map(|bar| Some((bar, look(bar)?)));
            looks.collect::<Vec<(TabId, Look)>>()
        });
        let turning = create_memo(move || {
            let turns = |(bar, look): &(TabId, Look)| {
                let turns = bodies.with(|bodies| look.turns(bodies.get(bar)));
                turns.then_some(*bar)
            };
            wanted.with(|wanted| wanted.iter().filter_map(turns).collect::<Vec<TabId>>())
        });
        let late = late_bars(turning);
        // One that turns shows as it did until it is drawn along its new direction, or is late.
        let looks = create_memo(move |before: Option<&Vec<(TabId, Look)>>| {
            let mut looks = wanted.get();
            for (bar, look) in &mut looks {
                let waits = turning.with(|turning| turning.contains(bar))
                    && !late.with(|late| late.contains(bar));
                let was = before.and_then(|before| before.iter().find(|(held, _)| held == bar));
                if let Some((_, was)) = was.filter(|_| waits)
                    && !bodies.with(|bodies| was.turns(bodies.get(bar)))
                {
                    *look = *was;
                }
            }
            looks
        });
        let lies = create_memo(move || {
            let mut looks = looks.get();
            names.with(|displays| {
                state.with(|state| {
                    looks.retain(|(bar, look)| Look::of(state, *bar, displays) != Some(*look));
                });
            });
            let carried = lifted.with(Option::is_some);
            (carried || !looks.is_empty()).then(|| Rc::new(Lie { looks, carried }))
        });
        let told = create_memo(move || {
            let lie = lies.get()?;
            let mut state = state.get();
            names.with(|displays| {
                for (bar, look) in &lie.looks {
                    look.apply(&mut state, *bar, displays);
                }
            });
            Some(Told(Rc::new(state)))
        });
        let goes = create_memo(move || Some((lifted.get()?.bar, landing(over)?.placement)));
        create_effect(move || {
            let goes = goes.get();
            if shown.get_untracked() != goes {
                shown.set(goes);
            }
        });
        Self {
            over,
            lifted,
            lift,
            drawn: create_signal(None),
            window_moved: StoredCell::new(None),
            bodies,
            lies,
            told,
            carried: create_memo(move || lies.get().filter(|lie| lie.carried)),
        }
    }

    /// The placement `bar` shows in.
    fn looks(&self, bar: TabId) -> Option<DockBarPlacement> {
        self.lies.with(|lies| {
            let mut looks = lies.as_ref()?.looks.iter();
            looks.find(|(held, _)| *held == bar)?.1.placement()
        })
    }

    /// The bar drawn under the pointer.
    fn under(&self) -> Option<Lift> {
        self.lies.with(|lies| {
            let mut looks = lies.as_ref()?.looks.iter();
            looks.find_map(|(_, look)| match look {
                Look::Under(lift) => Some(*lift),
                _ => None,
            })
        })
    }
}

/// Of what `over` chose, the place the dock shows a bar in.
fn landing(over: Signal<Option<ReadSignal<Option<BarPlace>>>>) -> Option<BarPlace> {
    let place = over.get()?.get()?;
    place.shown.then_some(place)
}

/// How deep a band of a body this size is, for how near its edge a floating bar shows there.
fn band(body: Rect) -> f32 {
    (body.width().min(body.height()) * BAND_SHARE).clamp(BAND_MIN, BAND_MAX)
}

fn edge_name(edge: DockEdge) -> &'static str {
    match edge {
        DockEdge::Top => "top",
        DockEdge::Bottom => "bottom",
        DockEdge::Left => "left",
        DockEdge::Right => "right",
    }
}

fn along_third(body: Rect, edge: DockEdge, pos: Pos2) -> DockAlign {
    let (start, length, at) = match edge.direction() {
        Direction::Horizontal => (body.left(), body.width(), pos.x),
        Direction::Vertical => (body.top(), body.height(), pos.y),
    };
    let share = (at - start) / length.max(1.0);
    if share < 1.0 / 3.0 {
        DockAlign::Start
    } else if share > 2.0 / 3.0 {
        DockAlign::End
    } else {
        DockAlign::Center
    }
}

fn nearest_edge(body: Rect, pos: Pos2) -> (DockEdge, f32) {
    [
        (DockEdge::Top, pos.y - body.top()),
        (DockEdge::Bottom, body.bottom() - pos.y),
        (DockEdge::Left, pos.x - body.left()),
        (DockEdge::Right, body.right() - pos.x),
    ]
    .into_iter()
    .min_by(|(_, first), (_, second)| first.total_cmp(second))
    .unwrap_or((DockEdge::Top, 0.0))
}

fn edge_distance(pane: Rect, edge: DockEdge, pos: Pos2) -> f32 {
    match edge {
        DockEdge::Top => pos.y - pane.top(),
        DockEdge::Bottom => pane.bottom() - pos.y,
        DockEdge::Left => pos.x - pane.left(),
        DockEdge::Right => pane.right() - pos.x,
    }
}

fn reach(pane: Rect, rect: Rect, edge: DockEdge) -> f32 {
    match edge {
        DockEdge::Top => rect.top() - pane.top(),
        DockEdge::Bottom => pane.bottom() - rect.bottom(),
        DockEdge::Left => rect.left() - pane.left(),
        DockEdge::Right => pane.right() - rect.right(),
    }
}

fn reach_far(pane: Rect, rect: Rect, edge: DockEdge) -> f32 {
    match edge {
        DockEdge::Top => rect.bottom() - pane.top(),
        DockEdge::Bottom => pane.bottom() - rect.top(),
        DockEdge::Left => rect.right() - pane.left(),
        DockEdge::Right => pane.right() - rect.left(),
    }
}

fn along_of(edge: DockEdge, pos: Pos2) -> f32 {
    match edge.direction() {
        Direction::Horizontal => pos.x,
        Direction::Vertical => pos.y,
    }
}

fn along_start(edge: DockEdge, rect: Rect) -> f32 {
    along_of(edge, rect.min)
}

fn along_end(edge: DockEdge, rect: Rect) -> f32 {
    along_of(edge, rect.max)
}

fn centre_reach(pane: Rect, rect: Rect, edge: DockEdge) -> f32 {
    (reach(pane, rect, edge) + reach_far(pane, rect, edge)) / 2.0
}

fn float_align(edge: DockEdge, align: DockAlign) -> Align2 {
    let along = match align {
        DockAlign::Start => Align::Start,
        DockAlign::Center => Align::Center,
        DockAlign::End => Align::End,
    };
    match edge {
        DockEdge::Top => Align2::new(along, Align::Start),
        DockEdge::Bottom => Align2::new(along, Align::End),
        DockEdge::Left => Align2::new(Align::Start, along),
        DockEdge::Right => Align2::new(Align::End, along),
    }
}

#[component]
pub(super) fn DockBarred(dock: State, holder: BarHolder, children: Child) -> NodeId {
    let (body, pane) = match holder {
        BarHolder::Display(_) => (dock.dock_body, dock.dock_pane),
        BarHolder::Tabs(_) => (NodeRef::new(), NodeRef::new()),
    };
    if let BarHolder::Tabs(owners) = holder {
        let bodies = dock.bar_bodies;
        bodies.update(|bodies| bodies.push((owners, body, pane)));
        on_cleanup(move || {
            if bodies.is_alive() {
                bodies.update(|bodies| bodies.retain(|(_, held, _)| *held != body));
            }
        });
    }
    // Rebuilt with the dock's tree as it stacks or is tiled again.
    let over = matches!(holder, BarHolder::Tabs(_)) && untrack(|| dock.stacks());
    if over {
        return view! {
            <DockBarredOver dock holder pane body>{children}</DockBarredOver>
        };
    }
    view! {
        <List @node_ref=&pane direction=Direction::Vertical spacing=0.0>
            <DockBand dock holder edge=DockEdge::Top over />
            <ListItem grow=1.0>
                <List direction=Direction::Horizontal spacing=0.0>
                    <DockBand dock holder edge=DockEdge::Left over />
                    <ListItem grow=1.0>
                        <DockBarredPage dock holder body>{children}</DockBarredPage>
                    </ListItem>
                    <DockBand dock holder edge=DockEdge::Right over />
                </List>
            </ListItem>
            <DockBand dock holder edge=DockEdge::Bottom over />
        </List>
    }
}

/// What the tab of `holder` shows, with the bars beside it over it, each along its edge: how far
/// they reach over it is offered to it as insets. The keyboard and a screen reader come to those
/// along its top and left before it, and to the others after.
#[component]
fn DockBarredOver(
    dock: State,
    holder: BarHolder,
    pane: NodeRef,
    body: NodeRef,
    children: Child,
) -> NodeId {
    let bands = DockEdge::ALL.map(|edge| {
        let band = view! {
            <DockBand dock holder edge over=true />
        };
        let size = create_signal(Vec2::ZERO);
        report_size(band, size);
        (band, size)
    });
    let [
        (top, above),
        (bottom, below),
        (left, before),
        (right, after),
    ] = bands;
    let covers = create_memo(move || Sides {
        top: above.get().y,
        bottom: below.get().y,
        left: before.get().x,
        right: after.get().x,
    });
    view! {
        <Layers @node_ref=&pane>
            <Frame raised=true padding={move || Sides::ZERO.bottom(below.get().y)}>
                <List direction=Direction::Vertical spacing=0.0>
                    {top}
                    <ListItem grow=1.0>
                        <List direction=Direction::Horizontal spacing=0.0>{left}</List>
                    </ListItem>
                </List>
            </Frame>
            <Frame padding={covers}>
                <DockBarredPage dock holder body>{children}</DockBarredPage>
            </Frame>
            <Frame padding={move || Sides::ZERO.top(above.get().y)}>
                <List direction=Direction::Vertical spacing=0.0>
                    <ListItem grow=1.0>
                        <List direction=Direction::Horizontal spacing=0.0>
                            <ListItem grow=1.0>
                                <Frame />
                            </ListItem>
                            {right}
                        </List>
                    </ListItem>
                    {bottom}
                </List>
            </Frame>
        </Layers>
    }
}

/// What the tab of `holder` shows, with the bars over its page: `body`, below what is said of the
/// page (`dock_page_top`).
#[component]
fn DockBarredPage(dock: State, holder: BarHolder, body: NodeRef, children: Child) -> NodeId {
    // A page on its way out keeps its bars where they were.
    let top = create_memo(move |last: Option<&f32>| {
        let last = last.copied().unwrap_or(0.0);
        dock.page_top(holder).unwrap_or(last)
    });
    view! {
        <Layers>
            {children}
            <Frame padding={move || Sides::ZERO.top(top.get())}>
                <Layers @node_ref=&body>
                    <DockBarFloats dock holder />
                </Layers>
            </Frame>
        </Layers>
    }
}

/// The bars of `holder` floating over the edges of its body, and a display's docked ones, which are
/// drawn over the room its body leaves them (`DockEdgeBand`).
#[component]
fn DockBarFloats(dock: State, holder: BarHolder) -> NodeId {
    let [top, bottom, left, right] = [(); 4].map(|()| create_signal(Taken::default()));
    let beside = [top, bottom];
    view! {
        <Layers>
            <DockBarFloat dock holder edge=DockEdge::Top align=DockAlign::Start taken={top} />
            <DockBarFloat dock holder edge=DockEdge::Top align=DockAlign::Center taken={top} />
            <DockBarFloat dock holder edge=DockEdge::Top align=DockAlign::End taken={top} />
            <DockBarFloat dock holder edge=DockEdge::Bottom align=DockAlign::Start taken={bottom} />
            <DockBarFloat
                dock
                holder
                edge=DockEdge::Bottom
                align=DockAlign::Center
                taken={bottom}
            />
            <DockBarFloat dock holder edge=DockEdge::Bottom align=DockAlign::End taken={bottom} />
            <DockBarFloat
                dock
                holder
                edge=DockEdge::Left
                align=DockAlign::Start
                taken={left}
                beside
            />
            <DockBarFloat
                dock
                holder
                edge=DockEdge::Left
                align=DockAlign::Center
                taken={left}
                beside
            />
            <DockBarFloat
                dock
                holder
                edge=DockEdge::Left
                align=DockAlign::End
                taken={left}
                beside
            />
            <DockBarFloat
                dock
                holder
                edge=DockEdge::Right
                align=DockAlign::Start
                taken={right}
                beside
            />
            <DockBarFloat
                dock
                holder
                edge=DockEdge::Right
                align=DockAlign::Center
                taken={right}
                beside
            />
            <DockBarFloat
                dock
                holder
                edge=DockEdge::Right
                align=DockAlign::End
                taken={right}
                beside
            />
            {match holder {
                BarHolder::Tabs(_) => None,
                BarHolder::Display(display) => Some(view! {
                    <Layers>
                        <DockEdgeBand dock display edge=DockEdge::Top />
                        <DockEdgeBand dock display edge=DockEdge::Bottom />
                        <DockEdgeBand dock display edge=DockEdge::Left />
                        <DockEdgeBand dock display edge=DockEdge::Right />
                    </Layers>
                }),
            }}
        </Layers>
    }
}

/// The bars of a further display, over what they leave of it, which is told to the dock's owner
/// (`DockHostLayout::areas`).
#[component]
pub(super) fn DockDisplayBars(dock: State, display: usize) -> NodeId {
    let works = dock.works;
    create_effect(move || {
        let work = dock.display_body(display);
        untrack(|| works.update(|works| works.insert(display, work)));
    });
    on_cleanup(move || {
        if works.is_alive() {
            works.update(|works| works.remove(&display));
        }
    });
    view! {
        <DockBarFloats dock holder={BarHolder::Display(display)} />
    }
}

/// The band along `edge` of what `holder` holds, or the room for it: the dock's own are drawn over
/// it (`DockEdgeBand`). `over` is whether a tab's float over its page.
#[component]
fn DockBand(dock: State, holder: BarHolder, edge: DockEdge, over: bool) -> NodeId {
    let BarHolder::Display(at) = holder else {
        return view! {
            <DockTabBand dock holder edge over />
        };
    };
    let room = create_memo(move || dock.band_room(at, edge));
    let along = edge.direction();
    // One without room is not there, or it would keep the window's insets from what is beside it.
    view! {
        <List direction={along.across()} spacing=0.0>
            <Show value={move || room.get() > 0.0}>
                <ListItem length={room}>
                    <Frame />
                </ListItem>
            </Show>
        </List>
    }
}

#[component]
fn DockTabBand(dock: State, holder: BarHolder, edge: DockEdge, over: bool) -> NodeId {
    let bars = dock.bars_at(holder, edge, false, move |placement| {
        placement.is_beside() && placement.edge() == edge
    });
    let margin = match over {
        true => dock.bar_margin,
        false => 0.0,
    };
    view! {
        <List direction={edge.direction().across()} spacing=0.0>
            <Show value={move || !bars.with(Vec::is_empty)}>|| {
                let dock = dock;
                let taken = create_signal(Taken::default());
                let body = view! {
                    <Layers>
                        <DockBarRun
                            dock
                            holder
                            edge
                            placement={DockBarPlacement::Beside(edge, DockAlign::Start)}
                            margin
                            taken
                        />
                        <DockBarRun
                            dock
                            holder
                            edge
                            placement={DockBarPlacement::Beside(edge, DockAlign::Center)}
                            margin
                            taken
                        />
                        <DockBarRun
                            dock
                            holder
                            edge
                            placement={DockBarPlacement::Beside(edge, DockAlign::End)}
                            margin
                            taken
                        />
                    </Layers>
                };
                match over {
                    true => body,
                    false => dock.bar_band.call(DockBarBandHandle { edge, body }),
                }
            }</Show>
        </List>
    }
}

#[component]
pub(super) fn DockBarRun(
    dock: State,
    holder: BarHolder,
    edge: DockEdge,
    placement: DockBarPlacement,
    #[prop(default = 0.0)] margin: f32,
    taken: Signal<Taken>,
) -> NodeId {
    let bars = dock.bars_at(holder, edge, false, move |held| held == placement);
    view! {
        <DockBarLine
            dock
            bars
            placement
            direction={edge.direction()}
            margin
            taken
            held={NodeRef::new()}
        />
    }
}

/// How much longer than `area`, a pane's, the bars along it in `direction` are laid out while the
/// panes spring: as long as the pane comes to rest, so that no app draws its bar again for each
/// size its pane has on the way. A pane that closes keeps them as they were.
fn rest_growth(area: ReadSignal<Option<Rect>>, direction: Direction) -> Memo<f32> {
    let within = use_context::<Springing>();
    let scale = pixels_per_point();
    let laid = create_memo(move |last: Option<&(f32, f32)>| {
        let now = area.get().map_or(0.0, |area| direction.main(area.size()));
        let Some(within) = within.filter(Springing::moves) else {
            return (now, now);
        };
        let scale = scale.get();
        let rests = now + direction.main(within.grows());
        let length = match rests > 0.5 {
            true => (rests * scale).round() / scale,
            false => last.map_or(now, |(length, _)| *length),
        };
        (length, now)
    });
    create_memo(move || laid.with(|(length, now)| length - now))
}

/// How much of an edge the bars at its start, centre and end want, each with the margin after it, as
/// long as they are where nothing holds them in. How long they were laid out says nothing of how
/// long the others may be, or each would be laid out for what the others were laid out for.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Taken {
    along: [f32; 3],
    /// How far they reach in from the edge, with the margin after them.
    across: [f32; 3],
}

impl Taken {
    /// `extent` is along the edge, then across it.
    fn want(taken: Signal<Self>, align: DockAlign, extent: [f32; 2]) {
        let at = align_place(align);
        let held = taken.with_untracked(|taken| [taken.along[at], taken.across[at]]);
        if held != extent {
            taken.update(|taken| [taken.along[at], taken.across[at]] = extent);
        }
    }

    /// How much of `room` those at the start and the end get where each may be this long at most:
    /// those at the centre keep up to a third, and the two share the rest, each leaving the other
    /// what it wants, up to half. All are on whole pixels and take no more together than there is.
    fn ends(self, room: f32, scale: f32) -> [f32; 2] {
        let [start, centre, end] = self.along;
        let room = (room.max(0.0) * scale).round();
        let shared = (room - (centre * scale).min((room / 3.0).floor())).max(0.0);
        let half = (shared / 2.0).floor();
        [
            (shared - (end * scale).min(half)) / scale,
            (shared - (start * scale).min(shared - half)) / scale,
        ]
    }

    /// How much of `room` those at `align` leave free before and after what they are laid out
    /// in, where the bars of other edges have taken `corners` of its start and end.
    fn leaves(self, align: DockAlign, room: f32, corners: [f32; 2], scale: f32) -> [f32; 2] {
        let [before, after] = corners;
        let [first, last] = self.ends(room - before - after, scale);
        let [start, centre, end] = self.along;
        match align {
            DockAlign::Start => [before, room - before - first],
            DockAlign::End => [room - after - last, after],
            DockAlign::Center => {
                let (start, end) = (before + start.min(first), after + end.min(last));
                if start + centre + end >= room - 0.5 {
                    return [start, end];
                }
                // As much room on both sides of where it lies, so that it grows about there.
                let centred = (room - centre) / 2.0;
                let at = centred.min(room - end - centre).max(start);
                let shift = (at - centred) * 2.0;
                [shift.max(0.0), (-shift).max(0.0)]
            }
        }
    }

    /// How far in those that come within `depth` of the start and of the end of `room` reach.
    fn corners(self, room: f32, depth: f32, scale: f32) -> [f32; 2] {
        let mut corners = [0.0_f32; 2];
        for align in [DockAlign::Start, DockAlign::Center, DockAlign::End] {
            let at = align_place(align);
            if self.along[at] <= 0.0 {
                continue;
            }
            let [before, after] = self.leaves(align, room, [0.0; 2], scale);
            let spare = (room - before - after - self.along[at]).max(0.0);
            let (before, after) = match align {
                DockAlign::Start => (before, after + spare),
                DockAlign::Center => (before + spare / 2.0, after + spare / 2.0),
                DockAlign::End => (before + spare, after),
            };
            for (corner, clear) in corners.iter_mut().zip([before, after]) {
                if clear < depth {
                    *corner = corner.max(self.across[at]);
                }
            }
        }
        corners
    }
}

fn align_place(align: DockAlign) -> usize {
    match align {
        DockAlign::Start => 0,
        DockAlign::Center => 1,
        DockAlign::End => 2,
    }
}

#[component]
fn DockBarLine(
    dock: State,
    bars: Memo<Vec<TabId>>,
    placement: DockBarPlacement,
    direction: Direction,
    margin: f32,
    taken: Signal<Taken>,
    /// What the edges at the start and the end of this one have taken, whose bars keep the corners.
    beside: Option<[Signal<Taken>; 2]>,
    held: NodeRef,
) -> NodeId {
    let (edge, align) = (placement.edge(), placement.align());
    let scale = pixels_per_point();
    let padding = create_signal(Sides::all(margin));
    let held_in = NodeRef::new();
    // As long as the edge whatever its padding, which is worked out from that length: a line that
    // could be longer would widen its pane, and hold it open as it shrinks.
    let (wide, high) = match edge.direction() {
        Direction::Horizontal => (Extent::fraction(1.0), Extent::INTRINSIC),
        Direction::Vertical => (Extent::INTRINSIC, Extent::fraction(1.0)),
    };
    let built = view! {
        <Frame width={wide} height={high} padding={padding}>
            <Frame @node_ref=&held_in align={float_align(edge, align)}>
                <List @node_ref=&held direction={direction} spacing={margin}>
                    <ForEach value={bars}>|bar: TabId| {
                        let dock = dock;
                        view! {
                            <ListItem shrink=1.0>
                                <DockBarSlot dock bar />
                            </ListItem>
                        }
                    }</ForEach>
                </List>
            </Frame>
        </Frame>
    };
    let Some(list) = held.try_get() else {
        return built;
    };
    let area = measure(built);
    let covered = measure(list);
    let run = edge.direction();
    let along = move |size: Vec2| run.main(size);
    let growth = rest_growth(area, run);
    let across_growth = beside.map(|_| rest_growth(area, run.across()));
    // Laid out for where the pane comes to rest, the line goes with the edge it is aligned to.
    let resting = move |mut sides: Sides| {
        let growth = growth.get();
        let scale = scale.get();
        let before = match align {
            DockAlign::Start => 0.0,
            DockAlign::Center => (growth / 2.0 * scale).round() / scale,
            DockAlign::End => growth,
        };
        let (start, end) = match run {
            Direction::Horizontal => (&mut sides.left, &mut sides.right),
            Direction::Vertical => (&mut sides.top, &mut sides.bottom),
        };
        *start -= before;
        *end -= growth - before;
        sides
    };
    let given = measure(held_in.get());
    let wanted = StoredCell::new(0.0_f32);
    create_effect(move || {
        let (Some(own), Some(given)) = (covered.get(), given.get()) else {
            return;
        };
        let (length, given) = (along(own.size()), along(given.size()));
        // Bars as long as what they were given may only have been squeezed into it.
        let wants = match (bars.with(Vec::is_empty), length >= given - 0.5) {
            (true, _) => 0.0,
            (false, true) => length.max(wanted.get()),
            (false, false) => length,
        };
        wanted.set(wants);
        let extent = match wants > 0.0 {
            true => [wants + margin, run.across().main(own.size()) + margin],
            false => [0.0; 2],
        };
        untrack(|| Taken::want(taken, align, extent));
    });
    create_effect(move || {
        let Some(area) = area.get() else {
            return;
        };
        // A line of no bars has nothing to keep clear of the others.
        if bars.with(Vec::is_empty) {
            padding.set(resting(Sides::all(margin)));
            return;
        }
        let (wants, scale) = (taken.get(), scale.get());
        let room = along(area.size()) + growth.get() - margin;
        let corners = beside.zip(across_growth).map(|(beside, growth)| {
            let across = run.across();
            let room = across.main(area.size()) + growth.get() - margin;
            // One depth for the whole side: where a bar lies along it starts from the others'.
            let depth = wants.across.into_iter().fold(0.0, f32::max);
            let side = usize::from(edge == DockEdge::Right);
            beside.map(|edge| edge.get().corners(room, depth, scale)[side])
        });
        let [before, after] = wants.leaves(align, room, corners.unwrap_or_default(), scale);
        let mut sides = Sides::all(margin);
        match run {
            Direction::Horizontal => {
                sides.left += before.max(0.0);
                sides.right += after.max(0.0);
            }
            Direction::Vertical => {
                sides.top += before.max(0.0);
                sides.bottom += after.max(0.0);
            }
        }
        padding.set(resting(sides));
    });
    built
}

#[component]
fn DockBarFloat(
    dock: State,
    holder: BarHolder,
    edge: DockEdge,
    align: DockAlign,
    taken: Signal<Taken>,
    beside: Option<[Signal<Taken>; 2]>,
) -> NodeId {
    let tab = match holder {
        // The page they are over is the innermost one's.
        BarHolder::Tabs(owners) => {
            create_memo(move || owners.with(|owners| owners.last().copied()))
        }
        BarHolder::Display(display) => {
            return view! {
                <DockBarOverlay dock display edge align taken />
            };
        }
    };
    let bars = dock.bars_at(holder, edge, true, move |placement| match placement {
        DockBarPlacement::Over(held, at) => held == edge && at == align,
        DockBarPlacement::Window { edge: held, .. } => {
            held == edge && align == DockAlign::Center && dock.stacks()
        }
        DockBarPlacement::Beside(..) => false,
    });
    let margin = dock.bar_margin;
    let held = NodeRef::new();
    let built = view! {
        <DockBarLine
            dock
            bars
            placement={DockBarPlacement::Over(edge, align)}
            direction={edge.direction().across()}
            margin
            taken
            beside={beside}
            held
        />
    };
    let Some(list) = held.try_get() else {
        return built;
    };
    let area = measure(built);
    let covered = measure(list);
    keep_clear(
        list,
        create_memo(move || {
            covered
                .get()
                .map(|covered| vec![Rect::from_min_size(Pos2::ZERO, covered.size())])
                .unwrap_or_default()
        }),
    );
    let covers = dock.covers;
    let held_tab = StoredCell::new(None::<TabId>);
    let forget = move || {
        if let Some(tab) = held_tab.get() {
            held_tab.set(None);
            if covers.is_alive() {
                covers.update(|covers| {
                    covers.remove(&(tab, edge, align));
                });
            }
        }
    };
    create_effect(move || {
        // While panes move about, the panel keeps its size and what covers it: it is laid out for
        // where the bar comes to rest, once.
        if dock.in_motion.get() && tab.get().is_some_and(|tab| held_tab.get() == Some(tab)) {
            return;
        }
        let cover = tab
            .get()
            .filter(|_| !bars.with(Vec::is_empty))
            .zip(area.get().zip(covered.get()))
            .map(|(tab, (area, covered))| (tab, covered.translate(-area.min.to_vec2())))
            .filter(|(_, rect)| rect.is_positive());
        untrack(|| {
            if cover.map(|(tab, _)| tab) != held_tab.get() {
                forget();
            }
            if let Some((tab, rect)) = cover {
                held_tab.set(Some(tab));
                if covers.with(|covers| covers.get(&(tab, edge, align)) != Some(&rect)) {
                    covers.update(|covers| {
                        covers.insert((tab, edge, align), rect);
                    });
                }
            }
        });
    });
    on_cleanup(forget);
    built
}

#[component]
fn DockBarOverlay(
    dock: State,
    display: usize,
    edge: DockEdge,
    align: DockAlign,
    taken: Signal<Taken>,
) -> NodeId {
    let bars =
        dock.bars_at(
            BarHolder::Display(display),
            edge,
            true,
            move |placement| match placement {
                DockBarPlacement::Over(held, at) => held == edge && at == align,
                DockBarPlacement::Window { edge: held, .. } => {
                    held == edge && align == DockAlign::Center && dock.stacks()
                }
                DockBarPlacement::Beside(..) => false,
            },
        );
    let margin = dock.bar_margin;
    let line = view! {
        <List direction={edge.direction().across()} spacing={margin}>
            <ForEach value={bars}>|bar: TabId| {
                let dock = dock;
                view! {
                    <ListItem shrink=1.0>
                        <DockBarSlot dock bar />
                    </ListItem>
                }
            }</ForEach>
        </List>
    };
    let covered = measure(line);
    keep_clear(
        line,
        create_memo(move || {
            covered
                .get()
                .map(|covered| vec![Rect::from_min_size(Pos2::ZERO, covered.size())])
                .unwrap_or_default()
        }),
    );
    let area = create_memo(move || dock.display_body(display));
    let along = move |size: Vec2| match edge.direction() {
        Direction::Horizontal => size.x,
        Direction::Vertical => size.y,
    };
    let size = create_memo(move || covered.get().map_or(Vec2::ZERO, |own| own.size()));
    if align != DockAlign::Center {
        create_effect(move || {
            let length = along(size.get());
            let across = edge.direction().across().main(size.get());
            let extent = match bars.with(Vec::is_empty) || length <= 0.0 {
                true => [0.0; 2],
                false => [length + margin, across + margin],
            };
            untrack(|| Taken::want(taken, align, extent));
        });
    }
    let at = create_memo(move || {
        let rect = area.get();
        let own = size.get();
        let length = along(own);
        let room = along(rect.size()) - margin * 2.0;
        let [start, _, end] = taken.get().along;
        let offset = margin
            + match align {
                DockAlign::Start => 0.0,
                DockAlign::End => room - length,
                DockAlign::Center => {
                    let centred = (room - length) / 2.0;
                    centred.min(room - end - length).max(start)
                }
            };
        let pos = match edge {
            DockEdge::Top => pos2(offset, margin),
            DockEdge::Bottom => pos2(offset, rect.height() - margin - own.y),
            DockEdge::Left => pos2(margin, offset),
            DockEdge::Right => pos2(rect.width() - margin - own.x, offset),
        };
        rect.min + pos.to_vec2()
    });
    let anchor = create_memo(move || OverlayAnchor::Point(at.get()));
    let lifting = dock.lifting;
    let home = DockBarPlacement::Over(edge, align);
    let lifted_here = create_memo(move || {
        lifting
            .lifted
            .with(|lift| lift.is_some_and(|lift| lift.from == Some((display, home))))
    });
    let open = create_memo(move || {
        (!bars.with(Vec::is_empty) || lifted_here.get()) && area.get().is_positive()
    });
    let level = create_memo(move || dock.bar_level(dock.display_rect(display)));
    let layer = NodeRef::new();
    let view = view! {
        <Overlay
            @node_ref=&layer
            anchor={anchor}
            placement={Placement::Over(0)}
            inert_below=InertBelow::Nothing
            level={level}
            contains_focus=false
            open={open}
        >
            <Frame align=Align2::START>
                <Portal node={Some(line)} />
            </Frame>
        </Overlay>
    };
    create_effect(move || {
        if open.get() {
            untrack(|| dock.raise_window(layer));
        }
    });
    view
}

#[component]
pub(super) fn DockBarWindows(dock: State) -> NodeId {
    let lifting = dock.lifting;
    // A bar lifted out of its window keeps that window while carried, as the press carrying
    // it began there.
    let lifted_from = create_memo(move || {
        let bar = lifting
            .lifted
            .with(|lift| lift.filter(|lift| !lift.hosted).map(|lift| lift.bar))?;
        dock.state
            .with(|state| state.bar_placement(bar))
            .is_some_and(DockBarPlacement::is_window)
            .then_some(bar)
    });
    let bars = create_memo(move |before: Option<&Vec<TabId>>| {
        let mut bars = dock.shown(|state| {
            let mut bars = state.bars();
            bars.retain(|bar| dock.has_window(state, *bar));
            bars
        });
        // One that shows stays while its page is laid out anew, as its tab moves to another pane.
        let shows = |bar: &TabId| before.is_some_and(|before| before.contains(bar));
        bars.retain(|bar| shows(bar) || dock.window_corner(*bar).is_some());
        if let Some(bar) = lifted_from.get()
            && !bars.contains(&bar)
        {
            bars.push(bar);
        }
        bars
    });
    view! {
        <List spacing=0.0>
            <ForEach value={bars}>|bar: TabId| {
                let dock = dock;
                view! {
                    <DockBarWindow dock bar />
                }
            }</ForEach>
        </List>
    }
}

#[component]
fn DockBarWindow(dock: State, bar: TabId) -> NodeId {
    let state = dock.state;
    let size = create_signal(
        untrack(|| dock.bar_panel_rect(bar))
            .map(|rect| rect.size())
            .filter(|size| size.x > 0.0 && size.y > 0.0)
            .unwrap_or(WINDOW_SIZE),
    );
    let corner = create_memo(move |before: Option<&Vec2>| {
        let corner = dock.window_corner(bar);
        corner.or(before.copied()).unwrap_or_default()
    });
    let origin = create_memo(move || {
        let origin = match state.with(|state| state.bar_placement(bar)) {
            Some(DockBarPlacement::Window { origin, .. }) => origin,
            _ => pos2(FLOAT_INSET.x, FLOAT_INSET.y),
        };
        dock.clamped_origin(Rect::from_min_size(origin + corner.get(), size.get()))
    });
    let at = create_memo(move || dock.rect.get().min + origin.get().to_vec2());
    let level = create_memo(move || dock.bar_level(Rect::from_min_size(at.get(), size.get())));
    let parent = dock.watch_home();
    let placement = create_memo(move || {
        dock.bar_placements
            .with(|placements| placements.get(&bar).cloned())
            .unwrap_or_else(|| WindowPlacement::Over {
                window: parent.get(),
                at: at.get(),
            })
    });
    let overlay = NodeRef::new();
    let windows = dock.bar_windows;
    on_cleanup(move || {
        windows.try_with(|windows| windows.borrow_mut().remove(&bar));
    });
    // While it is carried, the bar is drawn where the carry is.
    let here = create_memo(move || dock.shown(|state| dock.has_window(state, bar)));
    let view = view! {
        <Window
            @node_ref=&overlay
            id={None}
            size={size}
            at={at}
            level={level}
            placement={placement}
            on_report={move |report: WindowReport| match report {
                WindowReport::Placed { placement, .. } => dock.bar_placements.update(|placements| {
                    placements.insert(bar, WindowPlacement::Host(placement));
                }),
                WindowReport::Closed(_) => {
                    let edge = dock
                        .state
                        .with_untracked(|state| state.bar_placement(bar))
                        .map_or(DockEdge::Top, DockBarPlacement::edge);
                    dock.place_bar(bar, DockBarPlacement::Over(edge, DockAlign::Center));
                }
                _ => {}
            }}
        >|handle: WindowHandle| {
            windows.value().borrow_mut().insert(bar, handle);
            view! {
                <Root clear_color=Color::TRANSPARENT>
                    <Canvas>
                        <CanvasItem x=0.0 y=0.0 width=WINDOW_ROOM height=WINDOW_ROOM clip=false>
                            <Frame align=Align2::START>
                                <Layers>
                                    <Show value={here}>|| {
                                        let held = dock.kept(Held::Bar(bar), None);
                                        let measured = measure(held);
                                        create_effect(move || {
                                            let measured = measured.get().map(|rect| rect.size());
                                            let measured = measured
                                                .filter(|size| size.x > 0.0 && size.y > 0.0);
                                            if let Some(measured) = measured {
                                                size.set(measured);
                                            }
                                        });
                                        held
                                    }</Show>
                                </Layers>
                            </Frame>
                        </CanvasItem>
                    </Canvas>
                </Root>
            }
            .child()
        }</Window>
    };
    create_effect(move || untrack(|| dock.raise_window(overlay)));
    view
}

/// One bar in a run or floating line, gliding from where it was drawn to where its line puts
/// it whenever a carried bar's place changes (the bars beside a slot moving aside for it), the
/// carried one too, which comes from under the pointer where it was drawn there.
#[component]
fn DockBarSlot(dock: State, bar: TabId) -> NodeId {
    let lifting = dock.lifting;
    let from = create_memo(move || {
        let drawn = lifting.drawn.get()?;
        (drawn.0 == bar).then_some(drawn.1)
    });
    let panel = view! {
        <DockBarPanel dock bar={Some(bar)} />
    };
    // Carried on to another line, it glides there from here.
    let carried = StoredCell::new(None::<Pos2>);
    create_effect(move || {
        let lifted = lifting
            .lifted
            .with(|lift| lift.is_some_and(|lift| lift.bar == bar));
        let rect = lifted.then(|| follow_window_rect(panel)).flatten();
        carried.set(rect.map(|rect| rect.min));
    });
    on_cleanup(move || {
        if let Some(at) = carried.get().filter(|_| lifting.drawn.is_alive()) {
            lifting.drawn.set(Some((bar, at)));
        }
    });
    let glided = view! {
        <Glide on={lifting.carried} from={from}>{panel}</Glide>
    };
    // The glide has taken where to start from; a slot built later starts where it is laid out.
    create_effect(move || {
        if from.get().is_some() {
            untrack(|| lifting.drawn.set(None));
        }
    });
    glided
}

/// The carried bar where no line shows it, under the pointer as it was grabbed.
#[component]
pub(super) fn DockBarLifted(dock: State) -> NodeId {
    let lifting = dock.lifting;
    let board = drag_board();
    let lifted = create_memo(move || lifting.under());
    let bar = create_memo(move || lifted.with(|lift| lift.map(|lift| lift.bar)));
    let held = view! {
        <DockBarPanel dock bar />
    };
    let at = create_memo(move || {
        let lift = lifted.get()?;
        let frame = board.frame_of(&dock.carry(DockDragged::Bar(lift.bar)));
        let carried = frame.map(|frame| frame.item.center() - lift.grab);
        // Let go of where it turns, it stays until it is drawn so.
        carried.or_else(|| {
            let drawn = lifting.drawn.get_untracked();
            drawn.filter(|(bar, _)| *bar == lift.bar).map(|(_, at)| at)
        })
    });
    create_effect(move || {
        if let Some(drawn) = bar.get().zip(at.get()) {
            untrack(|| lifting.drawn.set(Some(drawn)));
        }
    });
    let level = create_memo(move || {
        let size = lifted.with(|lift| lift.map(|lift| lift.size));
        let area = Rect::from_min_size(at.get().unwrap_or(Pos2::ZERO), size.unwrap_or(Vec2::ZERO));
        dock.bar_level(area)
    });
    view! {
        <DockCarriedLayer dock at level>
            <Frame align=Align2::START>{held}</Frame>
        </DockCarriedLayer>
    }
}

#[derive(Clone, Copy)]
pub(super) enum BarHolder {
    /// The bars of the tabs one page shows, each in the place of one of those before it.
    Tabs(Memo<Vec<TabId>>),
    /// The dock's own bars, on one of its displays, by its place among them.
    Display(usize),
}

/// The bars' panels built now, kept by the dock's `KeepAlive` (`Held::Bar`).
pub(super) type BarPanels = RefCell<HashMap<TabId, NodeId>>;

/// `bar`'s panel, kept built and paused while no `DockBarPanel` shows it.
#[component]
fn DockBarPanel(dock: State, bar: Prop<Option<TabId>>) -> NodeId {
    view! {
        <Dynamic
            value={bar}
            fallback={|| view! {
                <Frame />
            }}
        >|bar: TabId| {
            dock.kept(Held::Bar(bar), None)
        }</Dynamic>
    }
}

pub(crate) type BarCovers = HashMap<(TabId, DockEdge, DockAlign), Rect>;
