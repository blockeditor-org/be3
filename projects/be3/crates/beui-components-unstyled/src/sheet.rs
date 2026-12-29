//! A panel rising from the bottom of a narrow screen, as one vertical `Scroll`.
//!
//! The scroll's viewport is as tall as the sheet's highest stop, and its content is the space
//! above the sheet (as tall as the viewport) and then the sheet itself. Its one offset is both
//! how far the sheet is raised and, past its highest stop, how far its content has scrolled:
//! pulling up raises the sheet until it is open and then scrolls what it holds, and a pull from
//! the content's top lowers it. The stops are the scroll's snap stops, with 0 (lowered out of
//! sight) among them: a release that settles there closes it. The grip is a sticky item, so it
//! stays put while the content scrolls under it, and the scroll's bar starts at the highest
//! stop, so it reads as the content's own. Taking the grip while the content is scrolled
//! lowers the sheet at once: how far the content was scrolled is held as the content's own
//! shift until the sheet is back at its top with the grip let go, when it becomes the scroll
//! again. Pulled past the end of what it holds, the sheet's surface carries on down to the
//! bottom edge, so no gap opens under it. It rises as it opens, and settles, as the scroll does
//! (`provide_settle`).

use crate::layer_policy::LayerPolicy;
use crate::layer_stack::Overlay;
use crate::layer_stack::{dismiss_layer, follows_back};
use be_lib_motion::Velocity;
use beui_view::types::layer::LayerEdge;
use beui_view::types::{Dismiss, OverlayAnchor, Placement, Pos2};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::gestures;
use crate::scroll::{Scroll, ScrollApi, ScrollHandle, ScrollViewport};
use accesskit::Role;

use super::back_slide::BACK_DRAG_SHARE;
use crate::presence::use_overlay_presence;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Direction;
use beui_view::types::Extent;
use beui_view::types::ScrollPosition;
use beui_view::types::{
    BackGesture, CursorIcon, DragGesture, InsetSides, PointerInput, PointerPress, PointerStage,
    Sides, Vec2, pos2, vec2,
};
use beui_view::types::{Key, KeyPress};

/// How near a stop the sheet counts as at it, and as lowered out of sight at 0.
const SETTLED: f32 = 0.5;
/// How soon after one sheet starts leaving another opening takes its place, and the other way.
const HANDOFF: Duration = Duration::from_millis(100);

/// What the parts of a sheet share, found through context.
#[derive(Clone, Copy)]
struct SheetRoot {
    height: Signal<f32>,
    leaving: Signal<bool>,
    scrolls: Memo<bool>,
    top: Memo<f32>,
    placed: Memo<Stops>,
    raised: Memo<f32>,
    screen: Memo<Screen>,
    kept: Signal<f32>,
    step: Callback<bool>,
    drag: Callback<DragGesture>,
    grip_taken: Callback<bool>,
    grip: Signal<f32>,
    foot: Memo<f32>,
    panel: NodeRef,
    close: Callback<()>,
    pages: SheetPages,
}

/// How pages that slide over one another in a sheet each keep how far they are scrolled, though the
/// sheet has one scroll for them.
#[derive(Clone, Copy)]
pub(crate) struct SheetPages {
    /// The most of a page the sheet shows at once, at its highest stop.
    pub(crate) room: Memo<f32>,
    /// Scrolls what the sheet holds to its top; how far past that it was.
    pub(crate) take: Func<(), f32>,
    /// Scrolls what the sheet holds that far past its top, once it is laid out so long.
    pub(crate) give: Callback<f32>,
}

/// The pages of the sheet around the caller, if any.
pub(crate) fn sheet_pages() -> Option<SheetPages> {
    use_context::<SheetRoot>().map(|root| root.pages)
}

impl SheetRoot {
    fn of(part: &str) -> Self {
        use_context::<Self>().unwrap_or_else(|| panic!("a `{part}` is placed in a `Sheet`"))
    }
}

pub struct SheetGripHandle {
    /// Whether the handle has the keyboard focus, for the grip's focus ring.
    pub focused: ReadSignal<bool>,
}

/// What a sheet leaving or entering offers the next, so a sheet opening just as another closes
/// takes its place at its height rather than both sliding.
#[derive(Clone, Copy)]
enum Offer {
    Leaving {
        at: Instant,
        from: f32,
        stand: Callback<()>,
        vanish: Callback<()>,
    },
    /// A sheet of another document stands this high until the first of this one shows.
    Standing(f32),
    Entering {
        at: Instant,
        take: Callback<f32>,
    },
}

impl Offer {
    fn stands(self) -> bool {
        match self {
            Offer::Leaving { at, .. } | Offer::Entering { at, .. } => {
                now().saturating_duration_since(at) < HANDOFF
            }
            Offer::Standing(_) => true,
        }
    }
}

#[derive(Clone, Default)]
struct Offers(Rc<Cell<Option<Offer>>>);

fn offers() -> Offers {
    tree_local(Offers::default)
}

/// The offer made within `HANDOFF` of now, taken.
fn take_offer() -> Option<Offer> {
    offers().0.take().filter(|offer| offer.stands())
}

fn offer(offer: Offer) {
    offers().0.set(Some(offer));
}

/// A sheet that closed just now and stands where it was, for one another document draws to take
/// its place ([`stand_sheet`]).
#[derive(Clone, Copy)]
pub struct StandingSheet {
    pub height: f32,
    /// Takes it away, once the other shows.
    pub vanish: Callback<()>,
}

/// Holds the sheet of this document that is closing where it stands, if one just began to: what
/// opens in its place is another document's sheet, which is told the height
/// ([`sheet_stands_at`]) and takes a while to show.
pub fn stand_sheet() -> Option<StandingSheet> {
    match take_offer()? {
        Offer::Leaving {
            from,
            stand,
            vanish,
            ..
        } => {
            stand.call(());
            Some(StandingSheet {
                height: from,
                vanish,
            })
        }
        other => {
            offer(other);
            None
        }
    }
}

/// The first sheet of this document to open takes the place of another document's, which stands
/// at `height` (`StandingSheet::height`): it goes on from there rather than rising.
pub fn sheet_stands_at(height: f32) {
    offer(Offer::Standing(height));
}

/// Which place a sheet is settling on, by name rather than offset, so it follows the stops as
/// what the sheet holds is measured.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Aim {
    Rest,
    Stop(usize),
    Away,
}

/// The screen a sheet rises over: how tall it is, and how much of that is covered at its foot (a
/// phone's gesture bar, its keyboard), which the sheet reaches under.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Screen {
    extent: f32,
    foot: f32,
}

impl Screen {
    fn clear(self) -> f32 {
        (self.extent - self.foot).max(1.0)
    }

    /// How high a sheet stands that takes `share` of what is clear.
    fn at(self, share: f32) -> f32 {
        self.foot + share * self.clear()
    }

    /// What such a sheet shows at once under its grip, `grip` high.
    fn room(self, share: f32, grip: f32) -> f32 {
        (share * self.clear() - grip).max(0.0)
    }

    /// The share of what is clear a sheet standing `raised` high takes.
    fn share(self, raised: f32) -> f32 {
        ((raised - self.foot) / self.clear()).max(0.0)
    }
}

/// Where a sheet stands, as offsets of its scroll: the highest it rises (the scroll's
/// viewport), its stops, lowest first, and the one it rests at when it opens.
#[derive(Clone, PartialEq, Debug, Default)]
struct Stops {
    top: f32,
    stops: Vec<f32>,
    rest: f32,
}

impl Stops {
    /// A sheet of `height` (its grip, what it holds and its foot) on `screen`, with stops at
    /// `shares` of it, never taller than it holds.
    fn of(height: f32, screen: Screen, shares: &[f32], rest: f32) -> Self {
        let highest = shares.iter().copied().fold(0.0, f32::max);
        let top = height.min(screen.at(highest)).max(0.0);
        let mut stops: Vec<f32> = shares
            .iter()
            .map(|share| screen.at(*share).min(top))
            .collect();
        stops.sort_by(f32::total_cmp);
        stops.dedup_by(|a, b| (*a - *b).abs() < SETTLED);
        Self {
            top,
            stops,
            rest: screen.at(rest).min(top),
        }
    }

    /// The offset `aim` stands for, which moves with the stops as the sheet is measured.
    fn offset(&self, aim: Aim) -> f32 {
        match aim {
            Aim::Rest => self.rest,
            Aim::Stop(index) => self.stops.get(index).copied().unwrap_or(self.top),
            Aim::Away => 0.0,
        }
    }

    /// The stop at `offset`, as an aim.
    fn aim_at(&self, offset: f32) -> Option<Aim> {
        if offset <= SETTLED {
            return Some(Aim::Away);
        }
        self.stops
            .iter()
            .position(|stop| (stop - offset).abs() < SETTLED)
            .map(Aim::Stop)
    }

    fn lowest(&self) -> f32 {
        self.stops.first().copied().unwrap_or(self.top)
    }

    /// The next stop from `at` up or down; the lowest is as far down as it goes.
    fn next(&self, at: f32, up: bool) -> Option<f32> {
        match up {
            true => self.stops.iter().copied().find(|stop| *stop > at + SETTLED),
            false => self
                .stops
                .iter()
                .rev()
                .copied()
                .find(|stop| *stop < at - SETTLED),
        }
    }
}

/// A panel rising from the bottom of a narrow screen: a vertical `Scroll` whose one offset
/// raises it and, past its highest stop, scrolls what it holds (the module's doc). It rests on
/// `stops` (shares of what of `extent` its `foot` leaves clear), never taller than it holds, and opens at `rest`. A flick takes it to
/// the next stop that way and a slower release to the nearest. One let go below its lowest stop slides
/// out and asks `on_dismiss` once it is out of sight, so a finger may catch it until then; kept open, it
/// rises again. A tap above it, Escape and a back gesture ask at once, and it slides out when `open`
/// turns false. Either way `on_gone` hears that it is gone. `on_presence` hears how far it is up,
/// from 0 to 1 at its lowest stop.
/// A sheet opening just as another closes in the same document starts at the other's height, so the
/// two read as one sheet changing content.
///
/// Its face places a [`SheetPanel`] around its surface, which holds a [`SheetGrip`] and then a
/// [`SheetContent`]. It is a `Scroll`, whose `Scrollbar` and `ScrollMarker` go beside the panel.
#[component]
pub fn Sheet(
    extent: Prop<f32>,
    #[prop(default = true)] open: Prop<bool>,
    rest: f32,
    stops: Vec<f32>,
    #[prop(default = ComponentRef::new())] scroll: ComponentRef<ScrollApi>,
    /// Told the height its grip takes.
    #[prop(default = create_signal(0.0))]
    grip: Signal<f32>,
    /// How much of its foot covers what the screen's edge has over it: what it holds ends above.
    #[prop(default = 0.0)]
    foot: Prop<f32>,
    /// Filled with its panel.
    #[prop(default = NodeRef::new())]
    panel: NodeRef,
    /// Told that it stands, closed, for another document's sheet to take its place (`stand_sheet`).
    #[prop(default = create_signal(false))]
    stands: Signal<bool>,
    on_presence: Callback<f32>,
    on_gone: Callback<()>,
    on_dismiss: Callback<()>,
    #[prop(children)] face: Render<ScrollHandle, NodeId>,
) -> NodeId {
    let shares: Rc<[f32]> = Rc::from(stops);
    let foot = foot.memo();
    let screen = create_memo(move || Screen {
        extent: extent.get().max(1.0),
        foot: foot.get(),
    });
    let height = create_signal(0.0_f32);
    let placed = {
        let shares = Rc::clone(&shares);
        create_memo(move || Stops::of(height.get(), screen.get(), &shares, rest))
    };
    let snaps = create_memo(move || {
        let mut snaps = vec![0.0];
        snaps.extend(placed.with(|placed| placed.stops.clone()));
        snaps
    });
    let top = create_memo(move || placed.with(|placed| placed.top));
    let position = create_signal(None::<ScrollPosition>);
    let raised = create_memo(move || position.get().map_or(0.0, |position| position.offset));
    let start = create_signal(0.0_f32);
    let gone = create_signal(!open.get_untracked());
    let leaving = create_signal(false);
    // Waiting to rise to its rest once laid out, from where it starts.
    let entering = create_signal(open.get_untracked());
    // The place it is settling on, and that place's offset when it set out for it.
    let aim = create_signal(None::<Aim>);
    let aimed = StoredCell::new(0.0_f32);
    // It is to stand at `aimed`, which it is yet to be laid out tall enough for.
    let owed = StoredCell::new(false);
    // How far what it holds was scrolled past its top when its grip was taken, held as that
    // content's own shift while the grip lowers the sheet, so it stays where it was scrolled.
    let kept = create_signal(0.0_f32);
    let gripped = create_signal(false);
    let moving_aside = StoredCell::new(false);
    // How far the scroll went as a page gave `kept`, until the sheet is laid out around that page.
    let given = StoredCell::new(None::<f32>);
    let api = move || scroll.try_get();
    let laid_out = move || position.with_untracked(Option::is_some) && top.get_untracked() > 0.0;
    // Settles on `to` from `thrown`, the speed a gesture let it go at, or else from the speed
    // it is moving at, so a new aim bends its path rather than stopping it.
    let settle_on = move |to: Aim, thrown: Option<f32>| {
        let offset = placed.with_untracked(|placed| placed.offset(to));
        aim.set(Some(to));
        aimed.set(offset);
        if let Some(api) = api() {
            api.settle_to(offset, thrown.unwrap_or_else(|| api.velocity()));
        }
    };
    // Its stops moved (what it holds measured anew) while it rests on, or heads for, a place:
    // it follows that place.
    create_effect(move || {
        let goal = placed.with(|placed| aim.get_untracked().map(|aim| placed.offset(aim)));
        untrack(|| {
            let Some(goal) = goal else {
                return;
            };
            let was = aimed.get();
            if (goal - was).abs() < SETTLED || leaving.get() || gone.get() {
                return;
            }
            let moving = api().is_some_and(|api| api.animating());
            let there = (raised.get() - was).abs() < SETTLED;
            if !(moving || there || owed.get()) {
                return;
            }
            match (moving, aim.get()) {
                (true, Some(to)) => settle_on(to, None),
                _ => {
                    aimed.set(goal);
                    owed.set(
                        position
                            .get()
                            .is_some_and(|at| at.max_offset() + SETTLED < goal),
                    );
                    if let Some(api) = api() {
                        api.scroll_to(goal);
                    }
                }
            }
        });
    });

    create_effect(move || {
        let most = position.get().map_or(0.0, |position| position.max_offset());
        if !owed.get() || most + SETTLED < aimed.get() {
            return;
        }
        owed.set(false);
        untrack(|| {
            let Some(api) = api() else {
                return;
            };
            let short = (raised.get() - aimed.get()).abs() >= SETTLED;
            if short && !api.held() && !api.animating() {
                api.scroll_to(aimed.get());
            }
        });
    });

    let vanish = Callback::new(move |()| {
        if !gone.is_alive() || gone.get_untracked() {
            return;
        }
        aim.set(None);
        leaving.set(false);
        entering.set(false);
        gone.set(true);
        on_presence.call(0.0);
        on_gone.call(());
    });
    let take = Callback::new(move |from: f32| {
        start.set(from);
        if laid_out()
            && let Some(api) = api()
        {
            api.scroll_to(from);
            entering.set(false);
            settle_on(Aim::Rest, Some(0.0));
        }
    });
    let stand = Callback::new(move |()| {
        aim.set(None);
        stands.set(true);
        if laid_out()
            && let Some(api) = api()
        {
            api.scroll_to(raised.get_untracked());
        }
    });
    let enter = move || {
        let turned_back = leaving.get_untracked() && laid_out();
        gone.set(false);
        leaving.set(false);
        stands.set(false);
        kept.set(0.0);
        given.set(None);
        match take_offer() {
            // The offer is its own, made as it set out: it rises back from where it is.
            _ if turned_back => return settle_on(Aim::Rest, None),
            Some(Offer::Leaving { from, vanish, .. }) => {
                vanish.call(());
                take.call(from);
            }
            Some(Offer::Standing(from)) => take.call(from),
            _ => offer(Offer::Entering { at: now(), take }),
        }
        match laid_out() {
            true => settle_on(Aim::Rest, Some(0.0)),
            false => entering.set(true),
        }
    };
    if open.get_untracked() {
        untrack(enter);
    }
    create_effect(move || {
        if entering.get() && top.get() > 0.0 && position.with(Option::is_some) {
            untrack(|| {
                entering.set(false);
                settle_on(Aim::Rest, Some(0.0));
            });
        }
    });
    let shown = open;
    create_effect_on(
        move || shown.get(),
        move |&now_open, was| {
            let Some(&was_open) = was else {
                return;
            };
            if now_open == was_open {
                return;
            }
            match now_open {
                true => enter(),
                false => {
                    entering.set(false);
                    leaving.set(true);
                    let from = raised.get_untracked();
                    if let Some(Offer::Entering { take, .. }) = take_offer()
                        && from > SETTLED
                    {
                        take.call(from);
                        vanish.call(());
                        return;
                    }
                    offer(Offer::Leaving {
                        at: now(),
                        from,
                        stand,
                        vanish,
                    });
                    match from > SETTLED && laid_out() {
                        true => settle_on(Aim::Away, None),
                        false => vanish.call(()),
                    }
                }
            }
        },
    );
    // Lowered out of sight while leaving, it is gone.
    create_effect(move || {
        if leaving.get() && raised.get() <= SETTLED {
            untrack(|| vanish.call(()));
        }
    });
    let lowest = create_memo(move || placed.with(Stops::lowest));
    create_effect(move || {
        if gone.get() || entering.get() {
            return;
        }
        let lowest = lowest.get();
        let presence = match lowest > 0.0 {
            true => (raised.get() / lowest).clamp(0.0, 1.0),
            false => 1.0,
        };
        untrack(|| on_presence.call(presence));
    });
    // A release that settles out of sight asks to close once it is there; kept open, it rises
    // again.
    let close = on_dismiss;
    let snapped = Callback::new(move |stop: f32| {
        aim.set(placed.with_untracked(|placed| placed.aim_at(stop)));
        aimed.set(stop);
    });
    create_effect(move || {
        let out = aim.get() == Some(Aim::Away)
            && !leaving.get()
            && raised.get() <= SETTLED
            && !scroll.try_get().is_some_and(|api| api.held());
        if out {
            untrack(|| {
                close.call(());
                if !leaving.get() {
                    settle_on(Aim::Rest, Some(0.0));
                }
            });
        }
    });
    // Where a back gesture took it from, and how fast it lowers it, so the settle once
    // it is let go starts at that speed.
    let backed = StoredCell::new(None::<f32>);
    let tracked = store(RefCell::new(None::<Velocity>));
    let released = move || {
        tracked.with(|tracked| {
            tracked
                .borrow_mut()
                .take()
                .map_or(0.0, |tracked| tracked.at(input_time()).y)
        })
    };
    follows_back(open, move |gesture: BackGesture| match gesture {
        BackGesture::Started { .. } => {
            let from = raised.get_untracked();
            backed.set(Some(from));
            tracked.with(|tracked| {
                *tracked.borrow_mut() = Some(Velocity::new(input_time(), pos2(0.0, from)));
            });
        }
        BackGesture::Progressed(progress) => {
            if let (Some(from), Some(api)) = (backed.get(), api()) {
                let to = from * (1.0 - progress * BACK_DRAG_SHARE);
                api.scroll_to(to);
                tracked.with(|tracked| {
                    if let Some(tracked) = tracked.borrow_mut().as_mut() {
                        tracked.sample(input_time(), pos2(0.0, to));
                    }
                });
            }
        }
        BackGesture::Cancelled => {
            if let Some(from) = backed.take() {
                let thrown = released();
                // Taken on its way to a place, it goes on there.
                let to = placed.with_untracked(|placed| {
                    let heading = aim.get_untracked().filter(|_| from < placed.top);
                    placed.aim_at(from).or(heading)
                });
                match to {
                    Some(to) => settle_on(to, Some(thrown)),
                    None => {
                        aimed.set(from);
                        if let Some(api) = api() {
                            api.settle_to(from, thrown);
                        }
                    }
                }
            }
        }
        BackGesture::Invoked => {
            backed.set(None);
            // It sets out back to its rest at the speed the gesture let it go at, and its
            // owner closing it, now or once this handler is done, turns it away from that
            // speed.
            settle_on(Aim::Rest, Some(released()));
            close.call(());
        }
    });

    let step = Callback::new(move |up: bool| {
        let from = match api().is_some_and(|api| api.animating()) {
            true => aimed.get(),
            false => raised.get_untracked(),
        };
        let next = placed.with_untracked(|placed| {
            let stop = placed.next(from, up)?;
            placed.aim_at(stop)
        });
        if let Some(to) = next {
            settle_on(to, None);
        }
    });
    // Moves the scroll past the sheet's top into `kept`. A drag that has hold of it goes on from there.
    let set_aside = move || {
        let top = top.get_untracked();
        let past = raised.get_untracked() - top;
        if past > SETTLED
            && let Some(api) = api()
        {
            kept.update(|kept| *kept += past);
            moving_aside.set(true);
            match api.held() {
                true => api.shift(-past),
                false => {
                    aim.set(placed.with_untracked(|placed| placed.aim_at(top)));
                    aimed.set(top);
                    api.scroll_to(top);
                }
            }
        }
    };
    // So the grip lowers the sheet at once rather than first scrolling what it holds back.
    let grip_taken = Callback::new(move |taken: bool| {
        gripped.set(taken);
        if taken {
            set_aside();
        }
    });
    // What was kept becomes the scroll again, looking just as it did, once the sheet is back
    // at its top with the grip let go, or as soon as anything scrolls it past its top (a drag
    // going on), so dragging, the wheel and the keys go on from where it shows and the
    // content never runs past its end.
    create_effect(move || {
        let (raised, top) = (raised.get(), top.get());
        // The scroll has yet to report the move to the top that set `kept` aside.
        if moving_aside.get() {
            match raised > top + SETTLED {
                true => return,
                false => moving_aside.set(false),
            }
        }
        let back = kept.get() > 0.0
            && (raised > top + SETTLED
                || (raised >= top - SETTLED
                    && !gripped.get()
                    && !api().is_some_and(|api| api.animating())));
        let most = position.get().map_or(0.0, |position| position.max_offset());
        let laid_out = given.get().is_none_or(|before| {
            (most - before).abs() > SETTLED || most + SETTLED >= top + kept.get()
        });
        if back && laid_out {
            untrack(|| {
                given.set(None);
                let by = kept.get();
                kept.set(0.0);
                if let Some(api) = api() {
                    api.shift(by);
                }
            });
        }
    });
    let highest = shares.iter().copied().fold(0.0, f32::max);
    let pages = SheetPages {
        room: create_memo(move || screen.get().room(highest, grip.get())),
        take: Func::new(move |()| {
            untrack(|| {
                set_aside();
                given.set(None);
                let taken = kept.get();
                kept.set(0.0);
                taken
            })
        }),
        give: Callback::new(move |past: f32| {
            untrack(|| {
                if past > 0.0 {
                    given.set(position.get().map(|position| position.max_offset()));
                    kept.update(|kept| *kept += past);
                }
            })
        }),
    };
    let drag = Callback::new(move |gesture: DragGesture| {
        if let Some(api) = api() {
            api.drag(gesture);
        }
    });
    let length = create_memo(move || match gone.get() {
        true => 0.0,
        false => top.get(),
    });
    let scrolls = create_memo(move || height.get() > top.get() + SETTLED);
    provide_context(SheetRoot {
        height,
        leaving,
        scrolls,
        top,
        placed,
        raised,
        screen,
        kept,
        step,
        drag,
        grip_taken,
        grip,
        foot,
        panel,
        close,
        pages,
    });
    view! {
        <Frame height={move || Extent::px(length.get())}>
            <Scroll
                api=scroll
                offset={start}
                snaps={snaps}
                keep_past_last_stop=true
                on_snap={snapped}
                bar_from={top}
                on_change={move |at: ScrollPosition| position.set(Some(at))}
            >|scroll: ScrollHandle| {
                face.call(scroll)
            }</Scroll>
        </Frame>
    }
}

/// The sheet itself, around its surface: what the sheet's scroll raises, below the space above
/// it, where a tap asks it to close. The sheet is as tall as its child.
#[component]
pub fn SheetPanel(children: Child) -> NodeId {
    let SheetRoot {
        height,
        leaving,
        top,
        panel,
        close,
        ..
    } = SheetRoot::of("SheetPanel");
    panel.fill(children);
    let measured = measure(children);
    create_effect(move || {
        // On its way out it keeps its height, whatever its owner empties it of as it closes.
        if let Some(measured) = measured.get()
            && !leaving.get()
        {
            height.set(measured.height());
        }
    });
    let least = move || match leaving.get() {
        true => height.get_untracked(),
        false => 0.0,
    };
    let press = crate::Press::new().on_click(move || close.call(()));
    view! {
        <ScrollViewport>
            <List spacing=0.0>
                <ListItem length={move || Some(top.get())}>
                    <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                        <Frame />
                    </Interactive>
                </ListItem>
                <ListItem min={least}>{children}</ListItem>
            </List>
        </ScrollViewport>
    }
}

/// What a sheet holds, under its [`SheetGrip`].
#[component]
pub fn SheetContent(children: Child) -> NodeId {
    let SheetRoot { kept, foot, .. } = SheetRoot::of("SheetContent");
    view! {
        <Frame padding={move || Sides::ZERO.bottom(foot.get())}>
            <Offset fit=true offset={kept}>{children}</Offset>
        </Frame>
    }
}

/// The room a sheet has for what it holds: the screen it rises over, less its grip and what covers
/// the screen's edge at its foot, as they were last laid out. Until it is, the screen is its
/// viewport, so what it holds has its height in the sheet's first layout.
#[derive(Clone, Copy)]
pub struct SheetRoom {
    viewport: Memo<Vec2>,
    extent: Signal<f32>,
    grip: Signal<f32>,
    foot: Signal<f32>,
}

impl SheetRoom {
    pub fn new() -> Self {
        Self {
            viewport: use_viewport_size(),
            extent: create_signal(0.0),
            grip: create_signal(0.0),
            foot: create_signal(0.0),
        }
    }

    /// The most a sheet standing at `stop`, a share of the clear screen, shows at once under its grip.
    pub fn at(self, stop: f32) -> f32 {
        let extent = match self.extent.get() {
            0.0 => self.viewport.get().y,
            extent => extent,
        };
        let foot = self.foot.get();
        Screen { extent, foot }.room(stop, self.grip.get())
    }
}

impl Default for SheetRoom {
    fn default() -> Self {
        Self::new()
    }
}

/// What a `ModalSheet` tells its face.
#[derive(Clone, Copy)]
pub struct ModalSheetHandle {
    /// How far the sheet is up, from 0 to 1 at its lowest stop: its backdrop fades with it.
    pub presence: ReadSignal<f32>,
}

/// Told that a `ModalSheet` beneath where it is provided has finished leaving.
#[derive(Clone, Copy)]
struct SheetGone(Callback<()>);

/// Calls `gone` each time a `ModalSheet` beneath this component, but for one inside another, has
/// finished leaving: what built it for one opening, or placed the view it is all of, can drop it.
pub fn on_sheet_gone(gone: impl Fn() + 'static) {
    let around = use_context::<SheetGone>();
    provide_context(SheetGone(Callback::new(move |()| {
        gone();
        if let Some(SheetGone(around)) = around {
            around.call(());
        }
    })));
}

#[derive(Clone, Copy)]
struct ModalSheetRoot {
    open: Prop<bool>,
    presence: Signal<f32>,
    rest: f32,
    stops: Stored<Vec<f32>>,
    room: SheetRoom,
    on_dismiss: Callback<()>,
    overlay: NodeRef,
}

/// A [`Sheet`] over its whole window. Its face is a `Backdrop` around a [`ModalSheetContent`],
/// built each time it opens.
#[component]
pub fn ModalSheet(
    open: Prop<bool>,
    rest: f32,
    stops: Vec<f32>,
    /// Told the room it has as it is laid out, for its owner to size what it holds by.
    #[prop(default = SheetRoom::new())]
    room: SheetRoom,
    /// A swipe away, Escape and back, and a press outside unless `on_outside` takes it.
    on_dismiss: Callback<()>,
    /// A press outside the sheet, on its scrim, in place of `on_dismiss`: a blocking dialog
    /// calls attention to itself there rather than closing.
    on_outside: Option<Callback<()>>,
    #[prop(children)] face: RenderFn<ModalSheetHandle, NodeId>,
) -> NodeId {
    let outside = on_outside.unwrap_or(on_dismiss);
    let presence = create_signal(0.0_f32);
    let overlay = NodeRef::new();
    provide_context(ModalSheetRoot {
        open,
        presence,
        rest,
        stops: store(stops),
        room,
        on_dismiss,
        overlay,
    });
    view! {
        <Overlay
            @node_ref=&overlay
            anchor=OverlayAnchor::Point(Pos2::ZERO)
            open={open}
            placement=Placement::Edge(LayerEdge::Bottom)
            policy=LayerPolicy::BlocksAll
            on_dismiss={move |reason: Dismiss| match reason {
                Dismiss::OutsidePress => outside.call(()),
                _ => on_dismiss.call(()),
            }}
        >|| {
            if let Some(SheetGone(gone)) = use_context() {
                // A sheet inside this one is not the popup's.
                provide_context(SheetGone(Callback::empty()));
                on_cleanup(move || gone.call(()));
            }
            face.call(ModalSheetHandle { presence: presence.read_only() })
        }</Overlay>
    }
}

/// The sheet of a [`ModalSheet`] and the space over it, which a press outside lands on and a
/// drag in lowers the sheet from.
#[component]
pub fn ModalSheetContent(#[prop(children)] face: Render<ScrollHandle, NodeId>) -> NodeId {
    let ModalSheetRoot {
        open,
        presence,
        rest,
        stops,
        room,
        on_dismiss,
        overlay,
    } = use_context().expect("a `ModalSheetContent` is placed in a `ModalSheet`");
    let stops = stops.with(Clone::clone);
    let panel = NodeRef::new();
    let gone = create_signal(false);
    let reopened = open;
    create_effect(move || {
        if reopened.get() {
            gone.set(false);
        }
    });
    let whole = NodeRef::new();
    let stands = create_signal(false);
    if let Some(presence) = use_overlay_presence() {
        // Standing for the sheet that takes its place, it still shuts out all that it covers.
        presence.linger_while(create_memo(move || stands.get() && !gone.get()), whole);
        presence.linger_while(create_memo(move || !gone.get()), panel);
    }
    let scroll = ComponentRef::<ScrollApi>::new();
    let SheetRoom { extent, foot, .. } = room;
    let highest = stops.iter().copied().fold(rest, f32::max);
    let press = crate::Press::new()
        .on_click(move || dismiss_layer(overlay.get(), Dismiss::OutsidePress))
        .listening(gestures::scroll_drag(
            Some(Direction::Vertical),
            move |gesture: DragGesture| {
                if let Some(scroll) = scroll.try_get() {
                    scroll.drag(gesture);
                }
            },
        ));
    let built = view! {
        <List @node_ref=&whole spacing=0.0>
            <ListItem grow=1.0 min={move || (extent.get() - foot.get()) * (1.0 - highest)}>
                <Interactive
                    @test_id={"sheet.outside"}
                    presses={press.presses()}
                    on_pointer={press.on_pointer()}
                >
                    <Frame />
                </Interactive>
            </ListItem>
            <ListItem shrink=1.0>
                <Sheet
                    extent
                    open
                    rest
                    stops
                    scroll
                    on_presence={presence}
                    on_gone={move || gone.set(true)}
                    grip={room.grip}
                    foot
                    panel
                    stands
                    on_dismiss={on_dismiss}
                >|sheet: ScrollHandle| {
                    face.call(sheet)
                }</Sheet>
            </ListItem>
        </List>
    };
    let measured = measure(built);
    create_effect(move || {
        if let Some(measured) = measured.get() {
            extent.set(measured.height());
        }
    });
    view! {
        <Frame
            takes_insets={InsetSides::NONE.bottom(true)}
            on_insets={move |taken: Sides| foot.set(taken.bottom)}
        >
            {built}
        </Frame>
    }
}

/// The sheet's handle: focused (by Tab, never by a press, so a drag on a phone keeps the field
/// being edited), Up and Down settle it on the next stop that way. Both keys are taken, pressed
/// and let go, even where no stop is that way, so they never scroll what holds the sheet. A
/// screen reader finds it as a slider named "Sheet height" whose value is the share of the
/// clear screen it takes, read as the stop it rests at ("Stop 2 of 3"), which its Increment and
/// Decrement step (a phone's screen reader swiping up and down). A Tab stop, and a slider, only
/// when the sheet has more than one stop. A finger's drag on it drags the sheet's scroll, as
/// anywhere on the sheet; a mouse's drags it too, as a finger's would.
///
/// The first thing in the list the sheet's surface holds: it sticks at its top while what the
/// sheet holds scrolls under it.
#[component]
pub fn SheetGrip(#[prop(children)] face: Render<SheetGripHandle, NodeId>) -> ListItem {
    let SheetRoot { scrolls, .. } = SheetRoot::of("SheetGrip");
    view! {
        <ListItem sticky={scrolls}>
            <GripControl face />
        </ListItem>
    }
}

#[component]
fn GripControl(face: Render<SheetGripHandle, NodeId>) -> NodeId {
    let SheetRoot {
        placed,
        raised,
        screen,
        step,
        drag,
        grip_taken,
        grip,
        ..
    } = SheetRoot::of("SheetGrip");
    let focused = create_signal(false);
    let children = face.call(SheetGripHandle {
        focused: focused.read_only(),
    });
    let measured = measure(children);
    create_effect(move || {
        if let Some(measured) = measured.get() {
            grip.set(measured.height());
        }
    });
    let steps = create_memo(move || placed.with(|placed| placed.stops.len() > 1));
    let accessibility =
        crate::labelled_node(Role::Slider, None, Prop::Static("Sheet height".to_owned()));
    component_accessibility(create_memo(move || {
        let mut node = accessibility.get();
        if !steps.get() {
            return node;
        }
        let (stops, top) = placed.with(|placed| (placed.stops.clone(), placed.top));
        let at = raised.get().min(top);
        let share = screen.get().share(at);
        node.set_numeric_value(f64::from(share * 100.0));
        node.set_min_numeric_value(0.0);
        node.set_max_numeric_value(100.0);
        // Read as the stop it rests at, or the share it was let go at between them.
        node.set_value(
            match stops.iter().position(|stop| (stop - at).abs() < SETTLED) {
                Some(stop) => format!("Stop {} of {}", stop + 1, stops.len()),
                None => format!("{}%", (share * 100.0).round()),
            },
        );
        node
    }));
    // Where a mouse's press on it last was, while it is held.
    let pressed = StoredCell::new(None::<f32>);
    let press = crate::Press::new()
        .on_press(move |press: PointerPress| {
            pressed.set(Some(press.pos.y));
            drag.call(DragGesture {
                started: true,
                ..still()
            });
        })
        .listening(move |input: PointerInput| {
            match input.stage {
                PointerStage::Down => grip_taken.call(true),
                PointerStage::Up | PointerStage::Cancel => grip_taken.call(false),
                PointerStage::Move | PointerStage::Held => {}
            }
            false
        });
    let gesture = crate::Drag::new()
        .on_drag(move |press: PointerPress| {
            let Some(last) = pressed.get() else {
                return;
            };
            pressed.set(Some(press.pos.y));
            drag.call(DragGesture {
                delta: vec2(0.0, press.pos.y - last),
                ..still()
            });
        })
        .press(
            press
                .on_pressed_change(move |active: bool| {
                    if !active {
                        grip_taken.call(false);
                    }
                    if !active && pressed.take().is_some() {
                        drag.call(DragGesture {
                            ended: true,
                            ..still()
                        });
                    }
                })
                .on_cancel(move || {
                    if pressed.take().is_some() {
                        drag.call(DragGesture {
                            cancelled: true,
                            ..still()
                        });
                    }
                }),
        );
    view! {
        <Interactive
            presses={gesture.presses()}
            on_pointer={gesture.on_pointer()}
            @test_id={"sheet.handle"}
            focusable=true
            tab_stop={steps}
            press_focus=false
            on_step={move |delta: f32| step.call(delta > 0.0)}
            on_focus_change={focused}
            on_key={move |press: KeyPress| {
                let up = match press.key {
                    Key::ArrowUp => true,
                    Key::ArrowDown => false,
                    _ => return false,
                };
                if press.pressed {
                    step.call(up);
                }
                true
            }}
            cursor=CursorIcon::ResizeVertical
            children={Some(children)}
        />
    }
}

/// A drag gesture that moved nothing, to fill in from.
fn still() -> DragGesture {
    DragGesture {
        started: false,
        ended: false,
        cancelled: false,
        delta: Vec2::ZERO,
        velocity: Vec2::ZERO,
    }
}
