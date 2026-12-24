//! The bands of the dock's own bars along the edges of its displays, each drawn in its own layer at
//! the bars' level, so the dock's floating windows pass under it, over the room the body leaves it.
//!
//! Some hide until the dock's owner reveals them: bands the user auto-hid
//! (`DockState::is_band_auto_hidden`) and, where the owner offers hidden bands
//! (`DockHostLayout::offer_hidden_bands`), every band of a display a full screen tab covers. A
//! hidden band takes no room from the body. The owner hears where each one is
//! (`DockHostLayout::hidden_bands`) and says how far it is out (`DockHostLayout::reveal`); it
//! slides in from its edge at `LayerLevel::Raised`, over everything the dock shows. A bar keeps its
//! band out while an overlay opened from it is open (a menu, its grip's menu, a panel;
//! `OverlaysWithin`), so the band never slides away from under it.

use be_lib_stable_hash::HashMap;
use beui_components_unstyled::LayerPolicy;

use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::OverlayAnchor;
use beui_view::reactive::*;
use beui_view::types::{Align2, Direction, Extent, LayerLevel, Placement};
use beui_view::types::{Rect, Vec2, pos2, vec2};

use super::bars::{BarHolder, DockBarBandHandle, DockBarRun, Lift};
use super::{DockAlign, DockBand, DockBarPlacement, DockEdge, State, TabId};

/// How thick a band is taken to be before it was ever shown and measured.
const UNMEASURED: f32 = 48.0;

/// A hidden band of the dock's own bars along `edge` of a display, by its number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HiddenBand {
    pub display: u32,
    pub edge: DockEdge,
    /// Where the band is once fully out, in the dock's window.
    pub rect: Rect,
    /// It hides because a full screen tab covers the display, not because the user auto-hid it.
    pub covered: bool,
    /// A bar in it holds it out.
    pub held: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct BandReveal {
    pub(crate) offered: Signal<bool>,
    pub(crate) amounts: Signal<HashMap<(u32, DockEdge), f32>>,
    pub(crate) bands: Signal<Vec<HiddenBand>>,
    pub(crate) holds: Signal<Vec<TabId>>,
    /// How thick the band along each edge of each display was last laid out.
    thickness: Signal<HashMap<(u32, DockEdge), f32>>,
}

impl BandReveal {
    pub(crate) fn new() -> Self {
        Self {
            offered: create_signal(false),
            amounts: create_signal(HashMap::default()),
            bands: create_signal(Vec::new()),
            holds: create_signal(Vec::new()),
            thickness: create_signal(HashMap::default()),
        }
    }

    pub(crate) fn amount(&self, display: u32, edge: DockEdge) -> f32 {
        self.amounts
            .with(|amounts| amounts.get(&(display, edge)).copied().unwrap_or(0.0))
    }

    pub(crate) fn set_amount(&self, display: u32, edge: DockEdge, amount: f32) {
        let amount = amount.clamp(0.0, 1.0);
        if untrack(|| self.amount(display, edge)) != amount {
            self.amounts.update(|amounts| {
                amounts.insert((display, edge), amount);
            });
        }
    }

    fn thickness(&self, display: u32, edge: DockEdge) -> f32 {
        self.thickness
            .with(|held| held.get(&(display, edge)).copied())
            .unwrap_or(UNMEASURED)
    }

    pub(crate) fn hold(&self, bar: TabId, held: bool) {
        if !self.holds.is_alive() || self.holds.with_untracked(|holds| holds.contains(&bar)) == held
        {
            return;
        }
        self.holds.update(|holds| match held {
            true => holds.push(bar),
            false => holds.retain(|held| *held != bar),
        });
    }

    /// Replaces what was last said of a band, `was`, by `band`.
    fn report(&self, was: Option<HiddenBand>, band: Option<HiddenBand>) {
        if !self.bands.is_alive() || was == band {
            return;
        }
        self.bands.update(|bands| {
            bands.retain(|held| Some(*held) != was);
            bands.extend(band);
        });
    }
}

impl State {
    /// The number of the display at `at` among the dock's (`DockArea::display`).
    pub(super) fn display_number(&self, at: usize) -> u32 {
        let displays = self.displays;
        displays.with(|displays| displays.get(at).map_or(0, |display| display.display))
    }

    /// The place among the dock's displays of the one its own bar `bar` shows on.
    pub(super) fn bar_display(&self, bar: TabId) -> Option<usize> {
        let state = self.state;
        self.names.with(|displays| {
            state.with(|state| {
                state
                    .is_dock_bar(bar)
                    .then(|| state.bar_display(bar, displays))?
            })
        })
    }

    /// The whole of the display at `at`, in the dock's window: for the first, the dock.
    pub(super) fn display_rect(&self, at: usize) -> Rect {
        if at == 0 {
            let pane = self.dock_pane.try_get();
            let whole = pane.and_then(|pane| measure(pane).get());
            return whole.map_or(self.rect.get(), |whole| whole.rect);
        }
        self.displays.with(|displays| {
            displays
                .get(at)
                .map_or(Rect::ZERO, |display| display.screen)
        })
    }

    /// What the bands leave of the display at `at`.
    pub(super) fn display_body(&self, at: usize) -> Rect {
        if at == 0 {
            return self.rect.get();
        }
        let mut body = self.display_rect(at);
        body.min.y += self.band_room(at, DockEdge::Top);
        body.max.y -= self.band_room(at, DockEdge::Bottom);
        body.min.x += self.band_room(at, DockEdge::Left);
        body.max.x -= self.band_room(at, DockEdge::Right);
        body
    }

    pub(super) fn band(&self, at: usize, edge: DockEdge) -> DockBand {
        let display = match at {
            0 => None,
            at => self.names.with(|displays| displays.get(at).cloned()),
        };
        DockBand { display, edge }
    }

    /// Whether the band along `edge` of the display at `at` hides until it is revealed.
    pub(super) fn conceals(&self, at: usize, edge: DockEdge) -> bool {
        let band = self.band(at, edge);
        self.state.with(|state| state.is_band_auto_hidden(&band))
            || (self.reveal.offered.get() && self.fullscreen_covers(self.display_rect(at)))
    }

    fn edge_bars(&self, at: usize, edge: DockEdge) -> Memo<Vec<TabId>> {
        self.bars_at(BarHolder::Display(at), edge, false, move |placement| {
            placement.is_beside() && placement.edge() == edge
        })
    }

    /// The room the band along `edge` takes from the body of the display at `at`: none while it
    /// hides.
    pub(super) fn band_room(&self, at: usize, edge: DockEdge) -> f32 {
        let docked = self.shown(|state| {
            let bars = self.names.with(|displays| state.bars_on(at, displays));
            bars.into_iter().any(|bar| {
                let placement = state.bar_placement(bar);
                !state.is_bar_hidden(bar)
                    && placement.is_some_and(|at| at.is_beside() && at.edge() == edge)
            })
        });
        match !docked || self.conceals(at, edge) {
            true => 0.0,
            false => self.reveal.thickness(self.display_number(at), edge),
        }
    }

    pub(super) fn offers_auto_hide(&self, bar: TabId) -> bool {
        self.reveal.offered.get()
            && self.state.with(|state| {
                state.is_dock_bar(bar) && state.bar_placement(bar).is_some_and(|at| at.is_beside())
            })
    }
}

/// The band of the dock's own bars along `edge` of the display at `display` among its displays.
#[component]
pub(super) fn DockEdgeBand(dock: State, display: usize, edge: DockEdge) -> NodeId {
    let bars = dock.edge_bars(display, edge);
    let number = create_memo(move || dock.display_number(display));
    let reveal = dock.reveal;
    let concealed = create_memo(move || !bars.with(Vec::is_empty) && dock.conceals(display, edge));
    let held = create_memo(move || {
        reveal
            .holds
            .with(|holds| bars.with(|bars| bars.iter().any(|bar| holds.contains(bar))))
    });
    let amount = create_memo(move || match held.get() || !concealed.get() {
        true => 1.0,
        false => reveal.amount(number.get(), edge),
    });
    // Those along the top and bottom run past the ends of those along the sides.
    let full = create_memo(move || {
        let mut rect = dock.display_rect(display);
        if edge.direction() == Direction::Vertical {
            rect.min.y += dock.band_room(display, DockEdge::Top);
            rect.max.y -= dock.band_room(display, DockEdge::Bottom);
        }
        let thick = reveal.thickness(number.get(), edge);
        match edge {
            DockEdge::Top => Rect::from_min_size(rect.min, vec2(rect.width(), thick)),
            DockEdge::Bottom => Rect::from_min_size(
                pos2(rect.left(), rect.bottom() - thick),
                vec2(rect.width(), thick),
            ),
            DockEdge::Left => Rect::from_min_size(rect.min, vec2(thick, rect.height())),
            DockEdge::Right => Rect::from_min_size(
                pos2(rect.right() - thick, rect.top()),
                vec2(thick, rect.height()),
            ),
        }
    });
    let reported = StoredCell::new(None::<HiddenBand>);
    create_effect(move || {
        let band = concealed.get().then(|| HiddenBand {
            display: number.get(),
            edge,
            rect: full.get(),
            covered: dock.fullscreen_covers(dock.display_rect(display)),
            held: held.get(),
        });
        untrack(|| reveal.report(reported.replace(band), band));
    });
    on_cleanup(move || reveal.report(reported.get(), None));
    let across = move |size: Vec2| match edge.direction() {
        Direction::Horizontal => size.y,
        Direction::Vertical => size.x,
    };
    let empty = create_memo(move || bars.with(Vec::is_empty));
    let translate = create_memo(move || {
        let out = if empty.get() { 0.0 } else { amount.get() };
        let away = (1.0 - out) * across(full.get().size());
        match edge {
            DockEdge::Top => vec2(0.0, -away),
            DockEdge::Bottom => vec2(0.0, away),
            DockEdge::Left => vec2(-away, 0.0),
            DockEdge::Right => vec2(away, 0.0),
        }
    });
    let width = create_memo(move || match edge.direction() {
        Direction::Horizontal => Extent::px(full.get().width()),
        Direction::Vertical => Extent::INTRINSIC,
    });
    let height = create_memo(move || match edge.direction() {
        Direction::Horizontal => Extent::INTRINSIC,
        Direction::Vertical => Extent::px(full.get().height()),
    });
    let lifting = dock.lifting;
    let from_here = move |lift: Lift| {
        lift.from
            .is_some_and(|(on, from)| on == display && from.is_beside() && from.edge() == edge)
    };
    // It keeps the press on the grip of its last bar while that is carried off, empty and away.
    let lifted_here = create_memo(move || lifting.lifted.with(|lift| lift.is_some_and(from_here)));
    let open = create_memo(move || match empty.get() {
        true => lifted_here.get(),
        false => amount.get() > 0.0,
    });
    let level = create_memo(move || match concealed.get() {
        true => LayerLevel::Raised,
        false => dock.bar_level(dock.display_rect(display)),
    });
    let anchor = create_memo(move || OverlayAnchor::Point(full.get().min));
    let layer = NodeRef::new();
    let view = view! {
        <beui_components_unstyled::Overlay
            @node_ref=&layer
            anchor={anchor}
            placement={Placement::Over(0)}
            policy=LayerPolicy::Pass
            level={level}
            contains_focus=false
            open={open}
        >|| {
            let ends = create_signal([0.0_f32; 2]);
            let body = view! {
                <Layers>
                    <DockBarRun
                        dock
                        holder={BarHolder::Display(display)}
                        edge
                        placement={DockBarPlacement::Beside(edge, DockAlign::Start)}
                        ends
                    />
                    <DockBarRun
                        dock
                        holder={BarHolder::Display(display)}
                        edge
                        placement={DockBarPlacement::Beside(edge, DockAlign::Center)}
                        ends
                    />
                    <DockBarRun
                        dock
                        holder={BarHolder::Display(display)}
                        edge
                        placement={DockBarPlacement::Beside(edge, DockAlign::End)}
                        ends
                    />
                </Layers>
            };
            let band = dock.bar_band.call(DockBarBandHandle { edge, body });
            let measured = measure(band);
            create_effect(move || {
                let Some(thick) = measured.get().map(|measured| across(measured.rect.size())) else {
                    return;
                };
                let (held, band) = (reveal.thickness, (number.get(), edge));
                if thick > 0.0 && held.with_untracked(|held| held.get(&band) != Some(&thick)) {
                    held.update(|held| held.insert(band, thick));
                }
            });
            view! {
                <Frame align=Align2::START>
                    <Frame width={width} height={height} translate={translate}>{band}</Frame>
                </Frame>
            }
        }</beui_components_unstyled::Overlay>
    };
    create_effect(move || {
        if open.get() {
            untrack(|| dock.raise_window(layer));
        }
    });
    view
}
