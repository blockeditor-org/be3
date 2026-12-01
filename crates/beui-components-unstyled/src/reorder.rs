//! A list whose rows are carried to new places in it, or into another `Reorder` that accepts
//! them: a drop site over `slots_in` whose rows are drag sources. While a row is carried the
//! list shows it at the place chosen and the rows between glide aside; a carry from another
//! list opens a gap where it would land (its rows are a `Parting`'s). Only the release writes anything: `on_move` hears
//! the payload and where it goes, and the app makes the move
//! (decisions/beui_a_move_between_drop_sites_is_the_apps.md).

use std::cell::{Cell, RefCell};
use std::hash::Hash;
use std::rc::Rc;

use crate::drag_board::drag_board;
use crate::drop_site::{slots_in, use_drop_site};
use accesskit::{Live, Node, Role};
use beui_view::components::overlay::Overlay;
use beui_view::drag::{
    After, Carry, DragPoint, DragSpec, closest, fixed, floating, into, move_after,
};
use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::reactive::{KeyAt, NodeId, OverlayAnchor};
use beui_view::types::{
    CursorIcon, Direction, Key, KeyPhase, LayerLevel, LayerPolicy, Placement, PointerPress, Pos2,
    Rect, TouchDrags, input::PointerId,
};

use crate::glide::{GlideApi, GlideHold};
use crate::parting::{Parting, PartingGap, PartingItem};

#[derive(Clone, Debug, PartialEq)]
pub struct ReorderMove<K, P> {
    pub payload: P,
    pub key: Option<K>,
    pub after: Option<K>,
    pub index: usize,
}

#[derive(Clone, Copy)]
pub struct ReorderItemHandle {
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
    fixed: Prop<bool>,
    slot: Option<Func<P, Option<usize>>>,
    lifts_on_long_press: bool,
    text: Callback<K, String>,
    on_move: Callback<ReorderMove<K, P>>,
    on_drag_change: Callback<Option<K>>,
    on_outside: Callback<(P, DragPoint)>,
    /// The row of this list that is carried.
    carried: Signal<Option<K>>,
    /// The payload of that row's carry, which names it on the board.
    own: Signal<Option<P>>,
    /// Whether the carry is on a place in this list.
    over_here: Signal<bool>,
    /// The folded row's slot as it was laid out before it collapsed: its length and spacing.
    folded_length: Cell<f32>,
    visited: Signal<bool>,
    raised: Signal<Option<K>>,
    announcement: Signal<String>,
    arrival: RefCell<Option<Arrival<K>>>,
    /// The node the rows sit in, which their places are relative to.
    area: NodeRef,
}

pub struct ReorderHandle<K: 'static, P: 'static> {
    state: Stored<State<K, P>>,
    pub order: Memo<Vec<K>>,
    /// Hand this to the `ForEach` or `VirtualList` that shows `order`, as its `handle`: it is
    /// how the list finds its rows.
    pub rows: ForEachRef<K, NodeId>,
    pub dragging: Memo<Option<K>>,
    pub gap: Memo<Option<PartingGap<K>>>,
    pub visited: Memo<bool>,
    pub direction: Prop<Direction>,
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

    /// Opens a gap where an item at `point` would land, or closes it with `None`: for a
    /// caller that tracks a drag of its own over the list.
    pub fn hover(&self, point: Option<DragPoint>) {
        visit(self.state, point);
    }

    pub fn draggable(&self, key: K) -> bool {
        self.state.with(|state| can_drag(state, &key))
    }

    pub fn resting(&self, key: &K) -> Option<Rect> {
        self.state.with(|state| state.parting.resting(key))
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
    let Some(area) = state
        .area
        .try_get()
        .and_then(|area| measure(area).get_untracked())
        .map(|measured| measured.rect)
    else {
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

/// A drag the `Reorder` does not carry, at `point` over the list or gone with `None`: the
/// rows part where it would land.
fn visit<K, P>(stored: Stored<State<K, P>>, point: Option<DragPoint>)
where
    K: Clone + Eq + Hash + 'static,
    P: Clone + PartialEq + 'static,
{
    let gap = stored.with(|state| {
        let point = point?;
        let keys = state.keys.get_untracked();
        let item = point.item.translate(point.pos.to_vec2());
        let direction = state.direction.get_untracked();
        let index = state.parting.slot_at(
            &keys,
            (along(direction, item.min), along(direction, item.max)),
        );
        Some(PartingGap {
            before: keys.get(index).cloned(),
            size: state.parting.gap_for(point.item),
        })
    });
    open_gap(stored, gap);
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
            .carried
            .with_untracked(|carried| carried.as_ref() == Some(&key));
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
/// or, from elsewhere, one at each gap; a `fixed` list offers only where it sorts the item
/// (its own row's home, or the place `slot` names).
fn spec<K, P>(stored: Stored<State<K, P>>, payload: P) -> DragSpec<After<K>>
where
    K: Clone + Eq + Hash + 'static,
    P: Clone + PartialEq + 'static,
{
    stored.with(|state| {
        let own = state.carried.get_untracked();
        let keys = state.keys.get_untracked();
        let slots = slots_in(
            state.area,
            state.parting.rows,
            own.as_ref(),
            state.direction.get_untracked(),
        );
        let direction = state.direction.get_untracked();
        // A row of this list that no other site takes stays on this list's places however
        // far it is carried, as it has nowhere else to go; anything else floats when far.
        let far = match own.is_some() && drag_board().takers(&payload) <= 1 {
            true => None,
            false => Some(floating()),
        };
        let reach = move |spec: DragSpec<After<K>>| match far.clone() {
            Some(far) => spec.when_far(far),
            None => spec,
        };
        if !state.fixed.get_untracked() {
            // Sticky by the spacing between rows: a row trades places with its neighbour once
            // its leading edge passes the neighbour's middle, having covered half of it,
            // whatever their lengths.
            return reach(
                closest(slots)
                    .with_distance(state.parting.spacing())
                    .following(direction),
            );
        }
        // A fixed list sorts its rows itself: its own row floats at once, its slot kept
        // open, and let go over this list it lands home.
        if let Some(own) = &own {
            let home = keys.iter().position(|key| key == own).unwrap_or(0);
            return into(
                state.area,
                After(home.checked_sub(1).map(|at| keys[at].clone())),
            );
        }
        let index = match &own {
            Some(_) => None,
            None => state
                .slot
                .and_then(|slot| slot.call(payload))
                .map(|index| index.min(keys.len())),
        };
        let after = index.map(|index| After(index.checked_sub(1).map(|at| keys[at].clone())));
        match slots
            .into_iter()
            .find(|slot| Some(&slot.drop) == after.as_ref())
        {
            Some(slot) => reach(fixed(slot).following(direction)),
            None => floating(),
        }
    })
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
        let own = state.carried.get_untracked();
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
        state.parting.mark_move();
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
        if !can_drag(state, &key)
            || state.fixed.get_untracked()
            || state.carried.with_untracked(Option::is_some)
        {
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
        state.parting.mark_move();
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
        state.on_drag_change.call(Some(key.clone()));
        // The list draws the row's preview itself, at its root, while it floats: the row is
        // collapsed by then.
        let on_outside = state.on_outside;
        let outside = payload.clone();
        Some(
            Carry::new(payload)
                .drawn_by_site()
                .outside(move |point| on_outside.call((outside.clone(), point))),
        )
    })
}

#[component]
pub fn Reorder<K, P>(
    value: Prop<Vec<K>>,
    spring: Spring,
    #[prop(default = Direction::Vertical)] direction: Prop<Direction>,
    /// The payload a row's carry holds, which names it on the board: unique among the rows of
    /// every list it can move between (a row arriving from another list is found by it).
    payload: Func<K, Option<P>>,
    accepts: Option<Func<P, bool>>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] fixed: Prop<bool>,
    slot: Option<Func<P, Option<usize>>>,
    /// Whether a finger's long press lifts a row; off, the long press is the row's menu, and
    /// a finger lifts a row by dragging it across the list.
    #[prop(default = false)]
    lifts_on_long_press: bool,
    text: Callback<K, String>,
    on_move: Callback<ReorderMove<K, P>>,
    on_drag_change: Callback<Option<K>>,
    /// Heard when a carried row is let go outside every window (a dock floats a tab there).
    on_outside: Callback<(P, DragPoint)>,
    preview: RenderFn<P, NodeId>,
    #[prop(children)] content: Render<ReorderHandle<K, P>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
    P: Clone + PartialEq + 'static,
{
    let keys = create_memo(move || value.get());
    let carried = create_signal(None::<K>);
    let own = create_signal(None::<P>);
    // The payload of the carry this list's site gives places to (its own row's, or one from
    // elsewhere): a site serves one carry at a time.
    let serving = create_signal(None::<P>);
    let over_here = create_signal(false);
    let visited = create_signal(false);
    let announcement = create_signal(String::new());
    let area = NodeRef::new();
    // The list's state, once built: the site's places and drops, and the effects on its carry,
    // read it, which only a carry asks for, after the list is built. The effects come before
    // the order, so a move they mark arms the rows in the same flush as the order it changes.
    let built = StoredCell::new(None::<Stored<State<K, P>>>);
    let state = move || built.get().expect("a Reorder is carried over only once it is built");
    let site = use_drop_site(
        Func::new(move |payload: P| {
            carried.with_untracked(Option::is_some)
                || (!disabled.get_untracked()
                    && accepts.is_some_and(|accepts| accepts.call(payload)))
        }),
        Func::new(move |payload: P| {
            serving.set(Some(payload.clone()));
            spec(state(), payload)
        }),
        Callback::new(move |(payload, After(after)): (P, After<K>)| {
            commit(state(), payload, after);
        }),
    );
    // This list's row's carry ends when the board no longer carries its payload: whatever
    // it was dropped on has heard.
    create_effect(move || {
        let ended = own.with(|own| own.as_ref().is_some_and(|own| !drag_board().carries(own)));
        if ended {
            own.set(None);
            if carried.with_untracked(Option::is_some) {
                carried.set(None);
                state().with(|state| state.parting.mark_move());
                on_drag_change.call(None);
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
            let own = carried.with_untracked(Option::is_some);
            over_here.set(over.is_some());
            let state = state();
            let parting = state.with(|state| state.parting);
            parting.mark_move();
            if own {
                return;
            }
            let gap = over.clone().map(|After(after)| {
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
    let order = create_memo(move || {
        let mut order = keys.get();
        if let (Some(own), Some(After(after))) = (carried.get(), site.over.get())
            && order.contains(&own)
        {
            move_after(&mut order, own, after);
        }
        order
    });
    let parting = Parting::new(order, spring, direction);
    let state = store(State {
        parting,
        keys,
        direction,
        payload,
        disabled,
        fixed,
        slot,
        lifts_on_long_press,
        text,
        on_move,
        on_drag_change,
        on_outside,
        carried,
        own,
        over_here,
        folded_length: Cell::new(0.0),
        visited,
        raised: create_signal(None),
        announcement,
        arrival: RefCell::new(None),
        area,
    });
    built.set(Some(state));
    let handle = ReorderHandle {
        state,
        order,
        rows: parting.rows,
        dragging: create_memo(move || carried.get()),
        gap: parting.gap,
        visited: create_memo(move || visited.get()),
        direction,
    };
    let face = content.call(handle);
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
            <ReorderStatus announcement={announcement.read_only()} />
            <Overlay
                anchor={anchor}
                placement=Placement::At
                policy=LayerPolicy::Inert
                level=LayerLevel::Top
                traps_focus=false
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

#[component]
fn ReorderStatus(announcement: ReadSignal<String>) -> NodeId {
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Status);
        node.set_live(Live::Polite);
        let said = announcement.get();
        if !said.is_empty() {
            node.set_label(said);
        }
        node
    }));
    view! {
        <Frame />
    }
}

/// One row of a `Reorder`, which a pointer or the keyboard (Alt and an arrow) carries: a
/// `PartingItem` of the list's parting, so it parts and glides as the list's rows do.
#[component]
pub fn ReorderItem<K, P>(
    reorder: ReorderHandle<K, P>,
    item: Prop<K>,
    #[prop(default = false)] capture_presses: Prop<bool>,
    #[prop(default = CursorIcon::Default)] cursor: Prop<CursorIcon>,
    on_click: Callback<()>,
    #[prop(children)] content: Render<ReorderItemHandle, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
    P: Clone + PartialEq + 'static,
{
    let state = reorder.state;
    let direction = reorder.direction;
    let key = create_memo(move || item.get());
    let (parting, carried, over_here, raised_key) =
        state.with(|state| (state.parting, state.carried, state.over_here, state.raised));
    let own = state.with(|state| state.own);
    let mine =
        create_memo(move || carried.with(|carried| key.with(|key| carried.as_ref() == Some(key))));
    let fixed = state.with(|state| state.fixed);
    // Carried and on a place in this list: shown there, following the pointer along it; a
    // fixed list keeps the row's slot open instead, empty, while its preview floats.
    let lifted = create_memo(move || mine.get() && over_here.get());
    let held = create_memo(move || lifted.get() && !fixed.get());
    // Carried off this list (floating, or over another): the row folds away, and comes back
    // from where it was let go if it is not taken.
    let away = create_memo(move || mine.get() && !over_here.get());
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
    let face = content.call(ReorderItemHandle {
        lifted,
        raised,
        draggable,
    });
    let api = ComponentRef::<GlideApi>::new();
    // While on a place here the row is held where the carry draws it; let go, it springs
    // to its slot.
    let holding = Cell::new(false);
    create_effect(move || {
        let frame = held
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
    // A fixed list keeps its own row's slot open, empty, while the row's preview floats.
    let hidden = create_memo(move || lifted.get() && fixed.get());
    // The preview, at the list's root, is the row a screen reader finds then: the empty slot
    // leaves the accessibility tree, unless the keyboard carries the row or the focus is
    // within it, which a screen reader keeps reading where it is.
    let row = NodeRef::new();
    let focus_within = holds_focus(row);
    let unread = create_memo(move || {
        hidden.get()
            && !focus_within.get()
            && !untrack(|| drag_board().carried_by(PointerId::Keyboard))
    });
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
                .map_or(0.0, |measured| main.main(measured.rect.size()));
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
    let drag = Func::new(move |_: PointerPress| lift(state, key.get_untracked()));
    let lifts_on_long_press = state.with(|state| state.lifts_on_long_press);
    let shown = view! {
        <Frame
            opacity={move || match hidden.get() {
                true => 0.0,
                false => 1.0,
            }}
            accessibility_hidden={unread}
        >
            <Interactive
                cursor
                capture_presses
                touch_drags={move || match draggable.get() {
                    true => TouchDrags::Along(match direction.get() {
                        Direction::Horizontal => Direction::Vertical,
                        Direction::Vertical => Direction::Horizontal,
                    }),
                    false => TouchDrags::None,
                }}
                drag={Some(drag)}
                lifts_on_long_press
                on_click_at={clicked}
            >
                {face}
            </Interactive>
        </Frame>
    };
    let glide = view! {
        <PartingItem parting item={key} api from={from} raised={raised}>
            {shown}
        </PartingItem>
    };
    row.fill(glide);
    on_key(
        KeyAt::Node(row),
        KeyPhase::Bubble,
        KeyReveal::Focus,
        move |event| {
            let Some(press) = event.press() else {
                return false;
            };
            if !press.pressed
                || !press.modifiers.alt
                || press.modifiers.ctrl
                || press.modifiers.shift
            {
                return false;
            }
            let by = match (direction.get_untracked(), press.key) {
                (Direction::Vertical, Key::ArrowUp) | (Direction::Horizontal, Key::ArrowLeft) => -1,
                (Direction::Vertical, Key::ArrowDown)
                | (Direction::Horizontal, Key::ArrowRight) => 1,
                _ => return false,
            };
            step(state, key.get_untracked(), by)
        },
    );
    glide
}
