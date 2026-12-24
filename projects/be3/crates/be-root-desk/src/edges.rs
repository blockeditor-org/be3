//! Hidden bands: an auto-hidden band of bars, and every band while a full screen window covers
//! its display, comes out from its edge of the display when the pointer, resting against the edge,
//! pushes on past it, or when a finger swipes in from it. It slides away as soon as nothing keeps
//! it out: the pointer has left it and no bar in it holds it out (a menu or panel open from it).
//! The pointer coming back before it is gone brings it out again.
//!
//! The dock hides the band and slides it out as far as asked (`DockHostLayout::hidden_bands`,
//! `reveal`). A host that moves the pointer itself walls it where asked and says how far it was
//! pushed on past each wall, whether the pointer is in each region asked about, and hands over the
//! fingers landing in regions that capture them (`host.watch-screen`, `host.screen-input`). Every
//! rule about what that means is here. Where the host does not, no band hides: nothing could bring
//! it out.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use be_lib_ui_types::{
    ScreenInputState, ScreenRegion, ScreenRegionState, ScreenSide, ScreenWall, ScreenWallState,
    WatchedScreen,
};
use beui::dock::DockEdge;
use beui::dock_host::styled::{DockHostLayout, HiddenBand};
use beui::reactive::*;
use beui::styled::*;
use beui::{NodeId, Pos2, Rect, Vec2, pos2, vec2};

use super::Around;

/// How long the pointer rests against an edge before its pushes count, so a sweep that ends at the
/// edge never counts, however fast it was.
const SETTLE: Duration = Duration::from_millis(150);
/// How much of the band a push or a swipe must bring out for it to open the rest of the way.
const OPENS_AT: f32 = 0.5;
/// How long after the last push the pushed distance starts draining.
const DRAINS_AFTER: Duration = Duration::from_millis(120);
/// How fast pushed distance drains, in band thicknesses a second.
const DRAIN: f32 = 2.0;
/// How fast the band slides once it opens or goes, in its thickness a second.
const SLIDE: f32 = 6.0;
/// How far past an open band the pointer still counts as near it, in band thicknesses.
const KEEP: f32 = 1.0;
/// How far in from an edge a finger may land to swipe it, in points: little, since what lies under
/// a hidden band may have its own controls near the edge.
const SWIPE_REACH: f32 = 6.0;
const TICK: Duration = Duration::from_millis(16);

/// What one band asks of the host: a wall while it is hidden, and regions.
#[derive(Clone, Debug, Default, PartialEq)]
struct Asked {
    wall: Option<ScreenWall>,
    regions: Vec<ScreenRegion>,
}

/// The walls and regions of every display's hidden bands, sent to the host as one, in the
/// desktop's points where a band's are its document's.
#[derive(Clone, Copy)]
struct HiddenEdges {
    around: Signal<Around>,
    input: Signal<Option<ScreenInputState>>,
    asked: Signal<BTreeMap<u32, Asked>>,
}

impl HiddenEdges {
    fn new(
        around: Signal<Around>,
        input: Signal<Option<ScreenInputState>>,
        on_watch: Callback<WatchedScreen>,
    ) -> Self {
        let edges = Self {
            around,
            input,
            asked: create_signal(BTreeMap::new()),
        };
        create_effect(move || {
            let corner = edges.corner();
            let watched = edges.asked.with(|asked| WatchedScreen {
                walls: asked
                    .values()
                    .filter_map(|asked| asked.wall)
                    .map(|wall| {
                        let display = wall.display.translate(corner);
                        let along = match wall.side {
                            ScreenSide::Top | ScreenSide::Bottom => corner.x,
                            ScreenSide::Left | ScreenSide::Right => corner.y,
                        };
                        ScreenWall {
                            display,
                            start: wall.start + along,
                            end: wall.end + along,
                            ..wall
                        }
                    })
                    .collect(),
                regions: asked
                    .values()
                    .flat_map(|asked| &asked.regions)
                    .map(|region| ScreenRegion {
                        rect: region.rect.translate(corner),
                        ..*region
                    })
                    .collect(),
            });
            untrack(|| on_watch.call(watched));
        });
        edges
    }

    /// Where the document's corner is on the desktop.
    fn corner(&self) -> Vec2 {
        self.around.with(|around| around.corner.to_vec2())
    }

    /// Whether the host says what happens at them.
    fn heard(&self) -> Memo<bool> {
        let input = self.input;
        create_memo(move || input.with(Option::is_some))
    }

    /// The screen of the display numbered `display`, in the document.
    fn screen(&self, display: u32) -> Option<Rect> {
        self.around.with(|around| {
            let mut displays = around.displays.iter();
            let shown = displays.find(|shown| shown.display == display)?;
            Some(shown.screen)
        })
    }

    fn ask(&self, id: u32, asked: Option<Asked>) {
        if !self.asked.is_alive()
            || self
                .asked
                .with_untracked(|held| held.get(&id) == asked.as_ref())
        {
            return;
        }
        self.asked.update(|held| match asked {
            Some(asked) => {
                held.insert(id, asked);
            }
            None => {
                held.remove(&id);
            }
        });
    }
}

/// Lets `layout`'s bands hide where the host says what happens at the edges of the displays, and
/// brings out each hidden one.
#[component]
pub(super) fn HiddenBands(
    around: Signal<Around>,
    input: Signal<Option<ScreenInputState>>,
    layout: DockHostLayout,
    on_watch: Callback<WatchedScreen>,
) -> NodeId {
    let edges = HiddenEdges::new(around, input, on_watch);
    let heard = edges.heard();
    create_effect(move || {
        if heard.get() {
            untrack(|| layout.offer_hidden_bands());
        }
    });
    let hidden = create_memo(move || {
        layout
            .hidden_bands()
            .into_iter()
            .map(|band| (band.display, band.edge))
            .collect::<Vec<_>>()
    });
    view! {
        <Layers>
            <ForEach value={hidden}>|(display, edge): (u32, DockEdge)|
                <HiddenBandEdge edges layout display edge />
            </ForEach>
        </Layers>
    }
}

/// Where a band is, and whether it is held out or covers a full screen window.
fn band_of(layout: DockHostLayout, display: u32, edge: DockEdge) -> Option<HiddenBand> {
    layout
        .hidden_bands()
        .into_iter()
        .find(|band| (band.display, band.edge) == (display, edge))
}

/// The id of the wall along `edge` of `display`; its regions are the two after twice it.
fn edge_id(display: u32, edge: DockEdge) -> u32 {
    let side = match edge {
        DockEdge::Top => 0,
        DockEdge::Bottom => 1,
        DockEdge::Left => 2,
        DockEdge::Right => 3,
    };
    display * 4 + side
}

/// The strip along the edge a finger swipes the band out from.
fn swipe_id(id: u32) -> u32 {
    id * 2
}

/// The band and a thickness around it, where the pointer keeps it out.
fn keep_id(id: u32) -> u32 {
    id * 2 + 1
}

fn across(edge: DockEdge, rect: Rect) -> f32 {
    match edge {
        DockEdge::Top | DockEdge::Bottom => rect.height(),
        DockEdge::Left | DockEdge::Right => rect.width(),
    }
}

/// How far in from `edge` of `screen` a point is.
fn inward(edge: DockEdge, screen: Rect, at: Pos2) -> f32 {
    match edge {
        DockEdge::Top => at.y - screen.top(),
        DockEdge::Bottom => screen.bottom() - at.y,
        DockEdge::Left => at.x - screen.left(),
        DockEdge::Right => screen.right() - at.x,
    }
}

/// What the host said about one band's wall and regions.
#[derive(Clone, Debug, Default, PartialEq)]
struct Heard {
    wall: Option<ScreenWallState>,
    swipe: Option<ScreenRegionState>,
    keep: Option<ScreenRegionState>,
    touch_downs: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Motion {
    /// Pushed distance not yet drained, in points.
    pressure: f32,
    last_push: Option<Instant>,
    /// Since when the pointer has rested against the edge.
    resting: Option<Instant>,
    /// How far in from the edge a swiping finger is.
    pulling: Option<f32>,
    /// How far out the band is.
    amount: f32,
    ticked: Option<Instant>,
}

#[component]
fn HiddenBandEdge(
    edges: HiddenEdges,
    layout: DockHostLayout,
    display: u32,
    edge: DockEdge,
) -> NodeId {
    let id = edge_id(display, edge);
    let band = create_memo(move || band_of(layout, display, edge));
    let screen = create_memo(move || edges.screen(display));
    let heard = create_memo(move || {
        let corner = edges.corner();
        edges.input.with(|input| {
            let Some(state) = input else {
                return Heard::default();
            };
            let region = |id: u32| {
                let region = state.regions.iter().find(|region| region.id == id)?;
                Some(ScreenRegionState {
                    touch: region.touch.map(|at| at - corner),
                    lifted: region.lifted.map(|at| at - corner),
                    ..*region
                })
            };
            Heard {
                wall: state.walls.iter().find(|wall| wall.id == id).copied(),
                swipe: region(swipe_id(id)),
                keep: region(keep_id(id)),
                touch_downs: state.touch_downs,
            }
        })
    });
    let open = create_signal(false);
    // Sliding away after it was open: the pointer coming back near brings it out again.
    let closing = create_signal(false);
    let motion = StoredCell::new(Motion::default());
    let seen = StoredCell::new(None::<Heard>);
    // Opened by a finger, which has no pointer to go away: it goes when a finger lands elsewhere.
    let by_touch = create_signal(false);
    let preferences = use_preferences();
    let animates = create_memo(move || preferences.get().motion.animates());
    let thickness = move || {
        band.get_untracked()
            .map_or(0.0, |band| across(edge, band.rect))
            .max(1.0)
    };

    let step = move || -> bool {
        let now = now();
        let mut held = motion.get();
        let delta = held.ticked.map_or(0.0, |ticked| {
            now.saturating_duration_since(ticked).as_secs_f32()
        });
        held.ticked = Some(now);
        let thick = thickness();
        let is_open = open.get_untracked();
        let drains = held
            .last_push
            .is_none_or(|last| now.saturating_duration_since(last) >= DRAINS_AFTER);
        if drains && held.pressure > 0.0 {
            held.pressure = (held.pressure - DRAIN * thick * delta).max(0.0);
        }
        let following = !is_open && (held.pressure > 0.0 || held.pulling.is_some());
        let goal = match (is_open, held.pulling) {
            (true, _) => 1.0,
            (false, Some(pulled)) => pulled / thick,
            // The first band's worth of a push brings nothing out, so only a push meant for it,
            // not a pointer overshooting on its way to something by the edge, shows the band.
            (false, None) => (held.pressure - thick) / thick,
        }
        .clamp(0.0, 1.0);
        if following && held.pulling.is_none() && goal >= OPENS_AT {
            held.pressure = 0.0;
            motion.set(held);
            open.set(true);
            return true;
        }
        held.amount = match following || !animates.get_untracked() {
            true => goal,
            false => match held.amount < goal {
                true => (held.amount + SLIDE * delta).min(goal),
                false => (held.amount - SLIDE * delta).max(goal),
            },
        };
        let busy = held.pressure > 0.0 || held.amount != goal;
        if !busy {
            held.ticked = None;
        }
        motion.set(held);
        layout.reveal(display, edge, held.amount);
        if closing.get_untracked() && (is_open || held.amount == 0.0) {
            closing.set(false);
        }
        busy
    };
    let ticking = create_timer(move || step().then_some(TICK));
    let nudge = move || {
        if !ticking.running() {
            ticking.start(Duration::ZERO);
        }
    };

    create_effect(move || {
        let heard = heard.get();
        untrack(|| {
            let Some(screen) = screen.get() else {
                return;
            };
            let before = seen.replace(Some(heard.clone())).unwrap_or_default();
            let now = now();
            let mut held = motion.get();
            let settled = held
                .resting
                .is_some_and(|since| now.saturating_duration_since(since) >= SETTLE);
            if let Some(wall) = &heard.wall {
                // A wall not heard before (just asked for again, as the band closed) is fresh, its
                // `pushed` counting from zero, so all of it is new; so is all of one whose
                // `pushed` went back, which only a fresh wall's can.
                let push = match &before.wall {
                    Some(was) if wall.pushed >= was.pushed => wall.pushed - was.pushed,
                    _ => wall.pushed,
                };
                if push > 0.0 && settled && !open.get() {
                    held.pressure += push;
                    held.last_push = Some(now);
                }
            }
            held.resting = match heard.wall.as_ref().is_some_and(|wall| wall.against) {
                true => held.resting.or(Some(now)),
                false => None,
            };
            let landed = heard.touch_downs.saturating_sub(before.touch_downs);
            let landed_near = match (&heard.keep, &before.keep) {
                (Some(keep), Some(was)) => keep.touch_downs.saturating_sub(was.touch_downs),
                _ => 0,
            };
            if landed > landed_near && by_touch.get() {
                by_touch.set(false);
                open.set(false);
            }
            if let Some(swipe) = &heard.swipe {
                let lifts = before.swipe.as_ref().map_or(0, |was| was.lifts);
                if swipe.lifts > lifts {
                    held.pulling = None;
                    let pulled = swipe
                        .lifted
                        .map_or(0.0, |lifted| inward(edge, screen, lifted));
                    if pulled >= thickness() * OPENS_AT {
                        by_touch.set(true);
                        open.set(true);
                    } else if !open.get() {
                        held.pressure = 0.0;
                    }
                }
                if let Some(touch) = swipe.touch
                    && !open.get()
                {
                    held.pulling = Some(inward(edge, screen, touch).max(0.0));
                }
            }
            // No finger is swiping: the strip goes while the band is out (it opened another way
            // mid-swipe), and the finger it held is never heard lifting there.
            if heard.swipe.as_ref().and_then(|swipe| swipe.touch).is_none() {
                held.pulling = None;
            }
            motion.set(held);
            nudge();
        });
    });

    let held_out = create_memo(move || band.get().is_some_and(|band| band.held));
    create_effect(move || {
        if held_out.get() {
            untrack(|| open.set(true));
        }
    });
    create_effect_on(
        move || open.get(),
        move |&is_open, _| {
            if is_open {
                // Whatever was pushing or swiping it out is spent: it must not leave the band
                // part way out once it goes.
                let mut held = motion.get();
                held.pulling = None;
                held.pressure = 0.0;
                motion.set(held);
            }
            nudge();
        },
    );

    // Whether the pointer is near the band, once the host has said.
    let near =
        create_memo(move || heard.with(|heard| heard.keep.as_ref().map(|keep| keep.pointer)));
    create_effect(move || {
        if !open.get() {
            untrack(|| by_touch.set(false));
        }
    });
    // Goes the moment nothing keeps it: not before the host has first said where the pointer is,
    // as just after a push opens it, but then at once if the pointer is already away, as when it
    // left before the host heard of the region around the band.
    let stays = create_memo(move || held_out.get() || near.get() == Some(true) || by_touch.get());
    let kept = StoredCell::new((false, None::<bool>));
    create_effect(move || {
        let (stays, near) = (stays.get(), near.get());
        untrack(|| {
            let (was, was_near) = kept.replace((stays, near));
            let first_heard_away = was_near.is_none() && near == Some(false);
            if !stays && (was || first_heard_away) && open.get() {
                closing.set(animates.get());
                open.set(false);
            }
        });
    });
    create_effect(move || {
        if closing.get() && near.get() == Some(true) {
            untrack(|| open.set(true));
        }
    });

    create_effect(move || {
        let asked = band.get().zip(screen.get()).map(|(band, screen)| {
            let rect = band.rect;
            let (side, start, end) = match edge {
                DockEdge::Top => (ScreenSide::Top, rect.left(), rect.right()),
                DockEdge::Bottom => (ScreenSide::Bottom, rect.left(), rect.right()),
                DockEdge::Left => (ScreenSide::Left, rect.top(), rect.bottom()),
                DockEdge::Right => (ScreenSide::Right, rect.top(), rect.bottom()),
            };
            let strip = match edge {
                DockEdge::Top => Rect::from_min_max(
                    pos2(start, screen.top()),
                    pos2(end, screen.top() + SWIPE_REACH),
                ),
                DockEdge::Bottom => Rect::from_min_max(
                    pos2(start, screen.bottom() - SWIPE_REACH),
                    pos2(end, screen.bottom()),
                ),
                DockEdge::Left => Rect::from_min_max(
                    pos2(screen.left(), start),
                    pos2(screen.left() + SWIPE_REACH, end),
                ),
                DockEdge::Right => Rect::from_min_max(
                    pos2(screen.right() - SWIPE_REACH, start),
                    pos2(screen.right(), end),
                ),
            };
            let reach = across(edge, rect) * KEEP;
            let open = open.get();
            let mut regions = Vec::new();
            if !open {
                regions.push(ScreenRegion {
                    id: swipe_id(id),
                    rect: strip,
                    captures_touch: true,
                });
            }
            if open || closing.get() {
                regions.push(ScreenRegion {
                    id: keep_id(id),
                    rect: Rect::from_min_max(
                        rect.min - vec2(reach, reach),
                        rect.max + vec2(reach, reach),
                    ),
                    captures_touch: false,
                });
            }
            Asked {
                wall: (!open).then_some(ScreenWall {
                    id,
                    display: screen,
                    side,
                    start,
                    end,
                }),
                regions,
            }
        });
        untrack(|| edges.ask(id, asked));
    });
    on_cleanup(move || {
        edges.ask(id, None);
        layout.reveal(display, edge, 0.0);
    });
    view! {
        <Frame />
    }
}
