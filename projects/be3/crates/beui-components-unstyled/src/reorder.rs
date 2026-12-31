//! A list whose rows are carried to new places in it, or into another `Reorder` that accepts
//! them: a drop site over `slots_in` whose rows are drag sources. While a row is carried the
//! list shows it at the place chosen and the rows between glide aside; a carry from another
//! list opens a gap where it would land (its rows are a `Parting`'s). Only the release writes anything: `on_move` hears
//! the payload and where it goes, and the app makes the move
//! (projects/be3/decisions/beui_a_move_between_drop_sites_is_the_apps.md).

use crate::CarryFace;
use crate::status::Status;
use beui_view::types::InertBelow;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::hash::Hash;
use std::rc::Rc;

use crate::drag_board::drag_board;
use crate::drop_site::{rows_in, slots_in, use_drop_site};
use beui_view::components::overlay::Overlay;
use beui_view::drag::{
    After, Candidate, Carry, CarryScrolls, DragPoint, DragSpec, REACH, Stop, closest, custom,
    floating, move_after,
};
use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::reactive::{NodeId, OverlayAnchor};
use beui_view::types::{
    CursorIcon, Direction, FingerClaim, LayerLevel, Placement, PointerPress, Pos2, Rect, Vec2,
    input::PointerId,
};

use crate::glide::{GlideApi, GlideHold};
use crate::parting::{Parting, PartingEntry, PartingGap};

#[derive(Clone, Debug, PartialEq)]
pub struct ReorderMove<K, P> {
    pub payload: P,
    pub key: Option<K>,
    pub after: Option<K>,
    pub index: usize,
}

/// How far off a list that nothing else takes its rows from a row still finds its places.
const ANYWHERE: f32 = 1e5;
/// How much of a row at each end is beside it, where its middle is into it.
const BESIDE: f32 = 0.25;

/// Where a carried row would go: after another (`None`, first), or into one.
#[derive(Clone, Debug, PartialEq)]
enum ReorderPlace<K> {
    After(Option<K>),
    Into(K),
}

/// The places along `rows`, each with the stretch of the line the pointer chooses it on, the first
/// and last of them without end. The middle half of a row that takes the carried one (`into`) is into
/// it; the rest is beside the nearer row. Read from where the rows rest, so a row stays the pointer's
/// target while the others part.
fn row_places<K: Clone + PartialEq>(
    rows: &[(K, (f32, f32))],
    carried: Option<&K>,
    into: impl Fn(&K) -> bool,
) -> Vec<(ReorderPlace<K>, (f32, f32))> {
    let mut places = Vec::with_capacity(rows.len() * 2 + 1);
    let mut after = None;
    let mut from = f32::NEG_INFINITY;
    for (key, (start, end)) in rows.iter().filter(|(key, _)| Some(key) != carried) {
        let takes = into(key);
        let beside = (end - start) * if takes { BESIDE } else { 0.5 };
        let (lead, trail) = (start + beside, end - beside);
        places.push((ReorderPlace::After(after), (from, lead)));
        if takes {
            places.push((ReorderPlace::Into(key.clone()), (lead, trail)));
        }
        after = Some(key.clone());
        from = trail;
    }
    places.push((ReorderPlace::After(after), (from, f32::INFINITY)));
    places
}

#[derive(Clone, Copy)]
pub struct ReorderEntryHandle {
    /// Whether what is carried would go into this row.
    pub takes: Memo<bool>,
    /// Whether this row is carried: it stays in the list, at the place chosen, and the
    /// `preview` floats while it is over none.
    pub lifted: Memo<bool>,
    pub raised: Memo<bool>,
    pub draggable: Memo<bool>,
}

enum Arrival<K> {
    New(Vec<K>, Pos2),
}

struct State<K: 'static, P: 'static> {
    /// The rows' gap and glides.
    parting: Parting<K>,
    keys: Memo<Vec<K>>,
    direction: Prop<Direction>,
    payload: Func<K, Option<P>>,
    disabled: Prop<bool>,
    lifts_on_long_press: bool,
    scrolls: CarryScrolls,
    text: Callback<K, String>,
    into: Option<Func<(P, K), bool>>,
    ground: Option<Func<(), Option<(NodeRef, Rect)>>>,
    on_move: Callback<ReorderMove<K, P>>,
    on_outside: Callback<(P, DragPoint)>,
    /// The row of this list that it carries.
    carried: Signal<Option<K>>,
    /// The row that is carried: that one, or one that something else carries, by its payload, while
    /// that has a place for it.
    held: Memo<Option<K>>,
    /// The payload of that row's carry, which names it on the board.
    own: Signal<Option<P>>,
    /// The place in this list the carry is on.
    place: ReadSignal<Option<ReorderPlace<K>>>,
    /// The folded row's slot as it was laid out before it collapsed: its length and spacing.
    folded_length: Cell<f32>,
    visited: Signal<bool>,
    /// Counts the moves the list makes by a drop or a step; with the carry's place, it is the
    /// parting's `moved`.
    marks: Signal<u64>,
    raised: Signal<Option<K>>,
    announcement: Signal<String>,
    arrival: RefCell<Option<Arrival<K>>>,
    /// The node the rows sit in, which their places are relative to.
    area: NodeRef,
    /// How many of its rows are held under a carry or gliding home.
    gliding: Signal<usize>,
}

pub struct ReorderHandle<K: 'static, P: 'static> {
    state: Stored<State<K, P>>,
    pub order: Memo<Vec<K>>,
    /// Hand this to the `ForEach` or `VirtualList` that shows `order`, as its `handle`: it is
    /// how the list finds its rows.
    pub rows: ForEachRef<K, NodeId>,
    pub dragging: Memo<Option<K>>,
    pub gap: Memo<Option<PartingGap<K>>>,
    /// The row what is carried would go into.
    pub into: Memo<Option<K>>,
    /// Whether a row of it is on its way somewhere: held under a carry, gliding home, or moved
    /// by a gap that is open or closing.
    pub moving: Memo<bool>,
    pub visited: Memo<bool>,
    pub direction: Prop<Direction>,
}

/// The one of `keys` whose row carries `payload`.
fn carries<K: Clone + 'static, P: Clone + PartialEq + 'static>(
    keys: Vec<K>,
    row: &Func<K, Option<P>>,
    payload: &P,
) -> Option<K> {
    let mut keys = keys.into_iter();
    keys.find(|key| row.call(key.clone()).as_ref() == Some(payload))
}

/// The row a carried `payload` is of, if it is of one.
fn row_of<K, P>(state: &State<K, P>, payload: &P) -> Option<K>
where
    K: Clone + Eq + Hash + 'static,
    P: Clone + PartialEq + 'static,
{
    let carried = state.carried.get_untracked();
    carried.or_else(|| {
        let keys = state.keys.get_untracked();
        untrack(|| carries(keys, &state.payload, payload))
    })
}

impl<K, P> Clone for ReorderHandle<K, P> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, P> Copy for ReorderHandle<K, P> {}

impl<K, P> ReorderHandle<K, P>
where
    K: Clone + Eq + Hash + 'static,
    P: Clone + PartialEq + 'static,
{
    pub fn step(&self, key: K, by: isize) -> bool {
        step(self.state, key, by)
    }

    pub fn draggable(&self, key: K) -> bool {
        self.state.with(|state| can_drag(state, &key))
    }
}

fn along(direction: Direction, pos: Pos2) -> f32 {
    direction.main(pos.to_vec2())
}

fn can_drag<K: Clone, P>(state: &State<K, P>, key: &K) -> bool {
    !state.disabled.get_untracked() && state.payload.call(key.clone()).is_some()
}

/// Where a row held at `item` is drawn: along the list no further than its ends, as a row
/// that has nowhere else to go never leaves its list.
fn clamped<K, P>(state: &State<K, P>, item: Rect) -> Pos2 {
    let Some(area) = state.area.try_get().and_then(window_rect) else {
        return item.min;
    };
    let direction = state.direction.get_untracked();
    let low = along(direction, area.min);
    let high = (along(direction, area.max) - direction.main(item.size())).max(low);
    match direction {
        Direction::Horizontal => Pos2::new(item.min.x.clamp(low, high), item.min.y),
        Direction::Vertical => Pos2::new(item.min.x, item.min.y.clamp(low, high)),
    }
}

/// Says where `key` went for a screen reader, in this list's live region: a row moved within
/// it, or one that arrived from another list. A row moved between lists is said by the list it
/// lands in; the list it left says nothing (its row, and the live region the carry spoke in,
/// went with the move).
fn announce<K: Clone, P>(state: &State<K, P>, key: &K, index: usize, count: usize) {
    let name = match state.text.is_empty() {
        true => "Item".to_owned(),
        false => state.text.call(key.clone()),
    };
    state
        .announcement
        .set(format!("{name} moved to position {} of {count}", index + 1));
}

/// A gap this list's site has opened (`visited`) or closed: the rows part for it.
fn open_gap<K, P>(stored: Stored<State<K, P>>, gap: Option<PartingGap<K>>)
where
    K: Clone + Eq + Hash + 'static,
    P: 'static,
{
    let parting = stored.with(|state| {
        state.visited.set(gap.is_some());
        state.parting
    });
    parting.part(gap);
}

/// This list's row `key` is carried off it (`away`) or comes back: it folds out of the rows
/// (or, carried by the keyboard, `spaced`, shrinks to nothing but keeps its spacing) and the
/// slot it leaves closes on the spring, or, let go where nothing takes it, the slot opens
/// again before it grows back into it; carried back onto the list, it is shown at once.
fn fold<K, P>(stored: Stored<State<K, P>>, key: K, away: bool, length: f32, spaced: bool)
where
    K: Clone + Eq + Hash + 'static,
    P: Clone + PartialEq + 'static,
{
    let (parting, before, size, stays) = stored.with(|state| {
        let keys = state.keys.get_untracked();
        let at = keys.iter().position(|shown| *shown == key);
        let before = at.and_then(|at| keys.get(at + 1).cloned());
        // Measured as it leaves; collapsed, it measures nothing on its way back.
        if away {
            let spacing = match spaced {
                true => 0.0,
                false => state.parting.spacing(),
            };
            state.folded_length.set(length + spacing);
        }
        let carried = state
            .held
            .with_untracked(|held| held.as_ref() == Some(&key));
        (
            state.parting,
            before,
            state.folded_length.get(),
            at.is_some() && !carried,
        )
    });
    parting.fold(key, before, away, size, spaced, stays);
}

/// The places a carried `payload` can land in this list: its own row's among the rows,
/// or, from elsewhere, one at each gap.
fn spec<K, P>(stored: Stored<State<K, P>>, payload: P) -> DragSpec<ReorderPlace<K>>
where
    K: Clone + Eq + Hash + 'static,
    P: Clone + PartialEq + 'static,
{
    stored.with(|state| {
        let own = row_of(state, &payload);
        let direction = state.direction.get_untracked();
        let slots = slots_in(state.area, state.parting.rows, own.as_ref(), direction);
        // A row of this list that no other site takes stays on this list's places however
        // far it is carried, as it has nowhere else to go; anything else floats when far.
        let stays = own.is_some() && drag_board().takers(&payload) <= 1;
        let near = match state.into {
            Some(into) => {
                let into = |key: &K| into.call((payload.clone(), key.clone()));
                among(state, slots, own.as_ref(), stays, into)
            }
            // Sticky by the spacing between rows: a row trades places with its neighbour once its
            // leading edge passes the neighbour's middle, having covered half of it, whatever their
            // lengths.
            None => {
                let slots = slots.into_iter().map(slotted);
                closest(slots).with_distance(state.parting.spacing())
            }
        };
        let near = near.following(direction);
        // A row that stays in this list does so wherever it is carried.
        if stays {
            return near;
        }
        // Its places say themselves where they end, also while another list is shown there.
        if state.into.is_some() {
            return near.when_far(floating()).with_distance(f32::INFINITY);
        }
        let (area, board) = (state.area, Rc::downgrade(&drag_board()));
        near.when_far(floating())
            .with_distance(REACH)
            .open_where(move |point| {
                let board = board.upgrade();
                board.is_none_or(|board| !board.over_another_list(area, point))
            })
    })
}

fn slotted<K: Clone + 'static>(slot: Candidate<After<K>>) -> DragSpec<ReorderPlace<K>> {
    DragSpec::from(slot).map(Rc::new(|After(after)| ReorderPlace::After(after)))
}

/// The places of a list whose rows take others: its `slots` and its rows' middles, each on its
/// stretch of the list (`row_places`), and none where the pointer is off it, unless the row `stays`.
/// They lie on the `ground`, where the list was at the lift: what the carry shows moves the list, and
/// places that moved with it would leave a pointer held still, and end what moved them.
fn among<K, P>(
    state: &State<K, P>,
    slots: Vec<Candidate<After<K>>>,
    own: Option<&K>,
    stays: bool,
    into: impl Fn(&K) -> bool,
) -> DragSpec<ReorderPlace<K>>
where
    K: Clone + Eq + Hash + 'static,
{
    let direction = state.direction.get_untracked();
    let (list, rows) = rows_in(state.area, state.parting.rows);
    let space = beui_view::drag::space();
    let placed = |node: NodeRef| node.try_get().and_then(|node| space.placed(node));
    let ground = state.ground.and_then(|ground| ground.call(()));
    let still = ground.and_then(|(ground, list)| {
        let ((at, scale), (from, _)) = (placed(state.area)?, placed(ground)?);
        Some((ground, list, (at.min - from.min) / scale))
    });
    let (ground, list, moved) = still.unwrap_or((state.area, list, Vec2::ZERO));
    let list = match stays {
        true => list.expand(ANYWHERE),
        false => list,
    };
    let spans: Vec<_> = (rows.iter())
        .map(|(key, rect)| {
            let rect = rect.translate(moved);
            let span = (along(direction, rect.min), along(direction, rect.max));
            (key.clone(), span)
        })
        .collect();
    let mut slots = slots.into_iter();
    let specs = row_places(&spans, own, into)
        .into_iter()
        .filter_map(|(place, (from, to))| {
            let mut zone = list;
            match direction {
                Direction::Horizontal => {
                    zone.min.x = zone.min.x.max(from);
                    zone.max.x = zone.max.x.min(to);
                }
                Direction::Vertical => {
                    zone.min.y = zone.min.y.max(from);
                    zone.max.y = zone.max.y.min(to);
                }
            }
            let named = |key: &K| state.text.call(key.clone());
            Some(match place {
                ReorderPlace::After(after) => {
                    let label = match &after {
                        Some(after) => format!("after {}", named(after)),
                        None => "first".to_owned(),
                    };
                    let slot = slots.next()?;
                    let slot = Candidate {
                        rest: slot.rest.translate(moved),
                        node: ground,
                        ..slot
                    };
                    slotted(slot.zoned(zone).labelled(label))
                }
                ReorderPlace::Into(key) => {
                    let stop = Stop::into(zone, format!("with {}", named(&key)));
                    custom(ground, move |local, _| {
                        zone.contains(local)
                            .then(|| ReorderPlace::Into(key.clone()))
                    })
                    .stepping(move |_| vec![stop.clone()])
                }
            })
        });
    closest(specs.collect::<Vec<_>>())
}

/// A carried `payload` let go on the place after `after`: the app hears the move, and a row
/// from elsewhere glides in from where it was let go.
fn commit<K, P>(stored: Stored<State<K, P>>, payload: P, after: Option<K>)
where
    K: Clone + Eq + Hash + 'static,
    P: Clone + PartialEq + 'static,
{
    let moved = stored.with(|state| {
        let keys = state.keys.get_untracked();
        let own = row_of(state, &payload);
        let rest: Vec<K> = keys
            .iter()
            .filter(|key| Some(*key) != own.as_ref())
            .cloned()
            .collect();
        let index = match &after {
            Some(after) => rest
                .iter()
                .position(|key| key == after)
                .map_or(0, |at| at + 1),
            None => 0,
        };
        let from = own
            .as_ref()
            .and_then(|own| keys.iter().position(|key| key == own));
        if own.is_none()
            && let Some(frame) = untrack(|| drag_board().frame_of(&payload))
        {
            *state.arrival.borrow_mut() = Some(Arrival::New(keys.clone(), frame.item.min));
        }
        state.parting.shut();
        state.visited.set(false);
        state.marks.update(|marks| *marks += 1);
        if let Some(own) = &own {
            announce(state, own, index, keys.len());
        }
        (from != Some(index)).then(|| ReorderMove {
            payload,
            key: own,
            after,
            index,
        })
    });
    let Some(moved) = moved else {
        return;
    };
    let arrived = moved.key.is_none().then(|| moved.payload.clone());
    stored.with(|state| state.on_move.call(moved));
    // A row from elsewhere is announced here, where it lands, by its own name and place once
    // the app has taken it in. One the app did not take glides back and is said nowhere: it
    // did not move. (Payloads are unique among a list's rows, so the first match is the row.)
    if let Some(payload) = arrived {
        stored.with(|state| {
            let keys = state.keys.get_untracked();
            let shown = keys
                .iter()
                .position(|key| state.payload.call(key.clone()).as_ref() == Some(&payload));
            if let Some(at) = shown {
                announce(state, &keys[at], at, keys.len());
            }
        });
    }
}

fn step<K, P>(stored: Stored<State<K, P>>, key: K, by: isize) -> bool
where
    K: Clone + Eq + Hash + 'static,
    P: Clone + PartialEq + 'static,
{
    let moved = stored.with(|state| {
        if !can_drag(state, &key) || state.carried.with_untracked(Option::is_some) {
            return None;
        }
        let keys = state.keys.get_untracked();
        let from = keys.iter().position(|shown| *shown == key)?;
        let to = from.saturating_add_signed(by).min(keys.len() - 1);
        if to == from {
            return None;
        }
        let rest: Vec<K> = keys
            .iter()
            .filter(|shown| **shown != key)
            .cloned()
            .collect();
        state.marks.update(|marks| *marks += 1);
        state.raised.set(Some(key.clone()));
        announce(state, &key, to, keys.len());
        Some(ReorderMove {
            payload: state.payload.call(key.clone())?,
            key: Some(key.clone()),
            after: to.checked_sub(1).and_then(|at| rest.get(at).cloned()),
            index: to,
        })
    });
    let Some(moved) = moved else {
        return false;
    };
    stored.with(|state| state.on_move.call(moved));
    true
}

/// The carry a row of this list lifts, if it can be carried.
fn lift<K, P>(stored: Stored<State<K, P>>, key: K) -> Option<Carry>
where
    K: Clone + Eq + Hash + 'static,
    P: Clone + PartialEq + 'static,
{
    stored.with(|state| {
        if !can_drag(state, &key) {
            return None;
        }
        let payload = state.payload.call(key.clone())?;
        state.carried.set(Some(key.clone()));
        state.own.set(Some(payload.clone()));
        state.raised.set(Some(key.clone()));
        // The list draws the row's preview itself, at its root, while it floats: the row is
        // collapsed by then.
        let on_outside = state.on_outside;
        let outside = payload.clone();
        Some(
            Carry::new(payload)
                .drawn_by_site()
                .scrolls(state.scrolls)
                .outside(move |point| on_outside.call((outside.clone(), point))),
        )
    })
}

#[component]
pub fn Reorder<K, P>(
    value: Prop<Vec<K>>,
    #[prop(default = Direction::Vertical)] direction: Prop<Direction>,
    /// The payload a row's carry holds, which names it on the board: unique among the rows of
    /// every list it can move between (a row arriving from another list is found by it).
    payload: Func<K, Option<P>>,
    accepts: Option<Func<P, bool>>,
    #[prop(default = false)] disabled: Prop<bool>,
    /// Whether a finger's long press lifts a row; off, the long press is the row's menu, and
    /// a finger lifts a row by dragging it across the list.
    #[prop(default = false)]
    lifts_on_long_press: bool,
    /// What a row held near the edge of a scroll scrolls.
    #[prop(default = CarryScrolls::Any)]
    scrolls: CarryScrolls,
    text: Callback<K, String>,
    /// Whether what a carry holds can go into a row, let go on its middle (`on_into`).
    into: Option<Func<(P, K), bool>>,
    /// What stays still where a carry shown in the list moves the list itself, and the stretch of it
    /// the list takes: with `into`, its places lie there, where they were at the lift.
    ground: Option<Func<(), Option<(NodeRef, Rect)>>>,
    on_move: Callback<ReorderMove<K, P>>,
    on_into: Callback<(P, K)>,
    /// Heard when a carried row is let go outside every window (a dock floats a tab there).
    on_outside: Callback<(P, DragPoint)>,
    preview: RenderFn<P, NodeId>,
    #[prop(children)] face: Render<ReorderHandle<K, P>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
    P: Clone + PartialEq + 'static,
{
    let keys = value.memo();
    let carried = create_signal(None::<K>);
    let own = create_signal(None::<P>);
    // The payload of the carry this list's site gives places to (its own row's, or one from
    // elsewhere): a site serves one carry at a time.
    let serving = create_signal(None::<P>);
    let visited = create_signal(false);
    let announcement = create_signal(String::new());
    let area = NodeRef::new();
    let takes = move |payload: P| {
        carried.with_untracked(Option::is_some)
            || (!disabled.get_untracked() && accepts.is_some_and(|accepts| accepts.call(payload)))
    };
    let taken = move |payload: &dyn Any| {
        let payload = payload.downcast_ref::<P>();
        payload.is_some_and(|payload| takes(payload.clone()))
    };
    drag_board().add_list(area, Rc::new(taken));
    // The list's state, once built: the site's places and drops read it, which only a carry
    // asks for, after the list is built.
    let built = StoredCell::new(None::<Stored<State<K, P>>>);
    let built_state = move || {
        built
            .get()
            .expect("a Reorder is carried over only once it is built")
    };
    let site = use_drop_site(
        Func::new(takes),
        Func::new(move |payload: P| {
            serving.set(Some(payload.clone()));
            spec(built_state(), payload)
        }),
        Callback::new(move |(payload, place): (P, ReorderPlace<K>)| match place {
            ReorderPlace::After(after) => commit(built_state(), payload, after),
            ReorderPlace::Into(key) => on_into.call((payload, key)),
        }),
    );
    let held = create_memo(move || {
        carried.get().or_else(|| {
            let served = serving.get()?;
            drag_board().frame_of(&served)?.chosen?;
            carries(keys.get(), &payload, &served)
        })
    });
    let order = create_memo(move || {
        let mut order = keys.get();
        if let (Some(own), Some(ReorderPlace::After(after))) = (held.get(), site.over.get())
            && order.contains(&own)
        {
            move_after(&mut order, own, after);
        }
        order
    });
    // Each move the list makes: its row carried to another place, carried or let go, or
    // dropped or stepped (`marks`). Derived from what `order` is, so a row pulls it with its
    // place and glides for a place changed by one, whatever runs first.
    let marks = create_signal(0_u64);
    let moved = create_memo(move |was: Option<&u64>| {
        site.over.track();
        held.track();
        marks.track();
        was.map_or(0, |was| was + 1)
    });
    let parting = Parting::new(order, Some(moved), direction);
    let gliding = create_signal(0);
    let state = store(State {
        parting,
        keys,
        direction,
        payload,
        disabled,
        lifts_on_long_press,
        scrolls,
        text,
        into,
        ground,
        on_move,
        on_outside,
        carried,
        held,
        own,
        place: site.over,
        folded_length: Cell::new(0.0),
        visited,
        marks,
        raised: create_signal(None),
        announcement,
        arrival: RefCell::new(None),
        area,
        gliding,
    });
    built.set(Some(state));
    // This list's row's carry ends when the board no longer carries its payload: whatever
    // it was dropped on has heard.
    create_effect(move || {
        let ended = own.with(|own| own.as_ref().is_some_and(|own| !drag_board().carries(own)));
        if ended {
            own.set(None);
            if carried.with_untracked(Option::is_some) {
                carried.set(None);
            }
        }
    });
    // The site serves no carry once the one it served ends.
    create_effect(move || {
        let ended = serving.with(|served| {
            served
                .as_ref()
                .is_some_and(|served| !drag_board().carries(served))
        });
        if ended {
            serving.set(None);
        }
    });
    // A carry from elsewhere parts the rows where it would land; this list's own row is
    // shown there instead.
    create_effect_on_change(
        move || site.over.get(),
        move |over, _| {
            if held.with_untracked(Option::is_some) {
                return;
            }
            let after = match over {
                Some(ReorderPlace::After(after)) => Some(after.clone()),
                _ => None,
            };
            let gap = after.map(|after| {
                let keys = keys.get_untracked();
                let index = after
                    .and_then(|after| keys.iter().position(|key| *key == after))
                    .map_or(0, |at| at + 1);
                let item = drag_board().carried_item().unwrap_or(Rect::ZERO);
                PartingGap {
                    before: keys.get(index).cloned(),
                    size: parting.gap_for(item),
                }
            });
            open_gap(state, gap);
        },
    );
    let handle = ReorderHandle {
        state,
        order,
        rows: parting.rows,
        dragging: held,
        gap: parting.gap,
        into: create_memo(move || match site.over.get() {
            Some(ReorderPlace::Into(key)) => Some(key),
            _ => None,
        }),
        moving: create_memo(move || parting.gap.with(Option::is_some) || gliding.get() > 0),
        visited: create_memo(move || visited.get()),
        direction,
    };
    let face = face.call(handle);
    // A carry from elsewhere is drawn in the gap it opens, from this list's own `preview`;
    // this list's own row, floating off it, is drawn here too, under the pointer: the row
    // itself is collapsed then, and what a collapsed row holds is not shown.
    let floating = create_memo(move || {
        carried.with(Option::is_some)
            && own.with(|own| {
                own.as_ref()
                    .and_then(|own| drag_board().frame_of(own))
                    .is_some_and(|frame| frame.floating)
            })
    });
    // What the overlay draws: this list's own row while it floats, else the carry from
    // elsewhere that visits it.
    let previewing = create_memo(move || match floating.get() {
        true => own.get(),
        false => visited.get().then(|| serving.get()).flatten(),
    });
    let visiting = create_memo(move || previewing.with(Option::is_some));
    let anchor = create_memo(move || {
        OverlayAnchor::Point(
            previewing
                .with(|shown| {
                    shown
                        .as_ref()
                        .and_then(|shown| drag_board().frame_of(shown))
                })
                .map_or(Pos2::ZERO, |frame| frame.item.min),
        )
    });
    let shown = view! {
        <Layers @node_ref=&area>
            {face}
            <Status said={announcement.read_only()} />
            <Overlay
                anchor={anchor}
                placement=Placement::At
                takes_input=false
                inert_below=InertBelow::Nothing
                level=LayerLevel::Top
                contains_focus=false
                open={visiting}
            >
                <Dynamic
                    value={move || previewing.get()}
                    fallback={|| view! {
                        <Frame />
                    }}
                >|carried: P| {
                    preview.call(carried)
                }</Dynamic>
            </Overlay>
        </Layers>
    };
    shown
}

/// One row of a `Reorder`, which a pointer or the keyboard (Ctrl+Shift and an arrow) carries: a
/// `PartingEntry` of the list's parting, so it parts and glides as the list's rows do.
#[component]
pub fn ReorderEntry<K, P>(
    reorder: ReorderHandle<K, P>,
    item: Prop<K>,
    #[prop(default = CursorIcon::Default)] cursor: Prop<CursorIcon>,
    on_click: Callback<()>,
    #[prop(children)] face: Render<ReorderEntryHandle, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
    P: Clone + PartialEq + 'static,
{
    let state = reorder.state;
    let direction = reorder.direction;
    let key = item.memo();
    let (parting, carried, place, raised_key) =
        state.with(|state| (state.parting, state.held, state.place, state.raised));
    let own = state.with(|state| state.own);
    let mine =
        create_memo(move || carried.with(|carried| key.with(|key| carried.as_ref() == Some(key))));
    // Carried and on a place in this list: shown there, following the pointer along it.
    let moved = move || place.with(|place| matches!(place, Some(ReorderPlace::After(_))));
    let lifted = create_memo(move || mine.get() && moved());
    // Carried off this list (floating, or over another) or into another row: the row folds away,
    // and comes back from where it was let go if it is not taken.
    let away = create_memo(move || mine.get() && !moved());
    let into = reorder.into;
    let takes = create_memo(move || {
        into.with(|into| into.is_some() && key.with(|key| into.as_ref() == Some(key)))
    });
    let raised =
        create_memo(move || raised_key.with(|raised| key.with(|key| raised.as_ref() == Some(key))));
    let draggable = create_memo(move || {
        state.with(|state| !state.disabled.get() && state.payload.call(key.get()).is_some())
    });
    let folded = parting.folded();
    let folded_here = create_memo(move || {
        folded.with(|folded| key.with(|key| folded.as_ref().map(|(folded, _)| folded) == Some(key)))
    });
    // A row dropped in from elsewhere glides in from where it was let go.
    let from = create_signal(None::<Pos2>);
    create_effect(move || {
        let key = key.get();
        let arrived = state.with(|state| {
            let mut arrival = state.arrival.borrow_mut();
            let at = match arrival.as_ref() {
                Some(Arrival::New(known, at)) if !known.contains(&key) => Some(*at),
                _ => None,
            };
            if at.is_some() {
                arrival.take();
                state.raised.set(Some(key.clone()));
            }
            at
        });
        if let Some(at) = arrived {
            from.set(Some(at));
        }
    });
    let api = ComponentRef::<GlideApi>::new();
    let face = face.call(ReorderEntryHandle {
        takes,
        lifted,
        raised,
        draggable,
    });
    // While on a place here the row is held where the carry draws it; let go, it springs
    // to its slot.
    let holding = Cell::new(false);
    create_effect(move || {
        let frame = lifted
            .get()
            .then(|| own.with(|own| own.as_ref().and_then(|own| drag_board().frame_of(own))))
            .flatten();
        if frame.is_none() && !holding.get() {
            return;
        }
        holding.set(frame.is_some());
        let along = Some(direction.get_untracked());
        untrack(|| {
            let at = frame.map(|frame| state.with(|state| clamped(state, frame.item)));
            api.get().hold(at.map(|at| GlideHold { at, along }))
        });
    });
    let row = NodeRef::new();
    // Where the carry was last drawn while the row was away, to glide back in from.
    let last = Rc::new(Cell::new(None::<Pos2>));
    {
        let last = Rc::clone(&last);
        create_effect(move || {
            if away.get()
                && let Some(frame) =
                    own.with(|own| own.as_ref().and_then(|own| drag_board().frame_of(own)))
            {
                last.set(Some(frame.item.min));
            }
        });
    }
    create_effect_on_change(
        move || away.get(),
        move |away, was| {
            if away == was {
                return;
            }
            let main = direction.get_untracked();
            let length = row
                .try_get()
                .and_then(|row| measure(row).get_untracked())
                .map_or(0.0, |row| main.main(row.size()));
            // Carried off by the keyboard, it keeps the focus: it shrinks rather than
            // collapses.
            let spaced = *away && drag_board().carried_by(PointerId::Keyboard);
            fold(state, key.get_untracked(), *away, length, spaced);
        },
    );
    // Uncollapsed after coming back, the row glides in from where it was let go.
    create_effect_on_change(
        move || folded_here.get(),
        move |collapsed, was| {
            if *was
                && !*collapsed
                && let Some(at) = last.take()
            {
                from.set(Some(at));
            }
        },
    );
    let clicked = move |_: PointerPress| {
        if lifted.get_untracked() {
            return;
        }
        on_click.call(());
    };
    let source = NodeRef::new();
    let drag = Func::new(move |press: PointerPress| {
        let carry = lift(state, key.get_untracked())?;
        if press.pointer != PointerId::Keyboard {
            return Some(carry);
        }
        // The keyboard steps from the row's place, though it may still be gliding there.
        let item = Rect::from_min_size(Pos2::ZERO - press.size / 2.0, press.size);
        let gliding = api.get().displacement();
        Some(carry.lifted_from(source.get(), item.translate(-gliding)))
    });
    let lifts_on_long_press = state.with(|state| state.lifts_on_long_press);
    let press = crate::Press::new().on_click_at(clicked);
    let drag_source = crate::DragSource::new(drag)
        .node(source)
        .drag(crate::Drag::new().press(press))
        .lifts_on_long_press(lifts_on_long_press)
        .build();
    let shown = view! {
        <Interactive
            @node_ref={&source}
            presses={drag_source.presses()}
            every_sample={drag_source.every_sample()}
            on_pointer={drag_source.on_pointer()}
            takes={drag_source.takes(move || match draggable.get() {
                true => FingerClaim::along(direction.get().across()),
                false => FingerClaim::none(),
            })}
            cursor
        >
            <CarryFace carried={drag_source.clone()}>{face}</CarryFace>
        </Interactive>
    };
    let entry = view! {
        <PartingEntry @node_ref={&row} parting item={key} api from={from} raised={raised}>
            {shown}
        </PartingEntry>
    };
    let glides = create_memo(move || api.get().gliding());
    let gliding = state.with(|state| state.gliding);
    create_effect(move || {
        if glides.get() {
            gliding.update(|gliding| *gliding += 1);
            on_cleanup(move || {
                if gliding.is_alive() {
                    gliding.update(|gliding| *gliding -= 1);
                }
            });
        }
    });
    entry
}
