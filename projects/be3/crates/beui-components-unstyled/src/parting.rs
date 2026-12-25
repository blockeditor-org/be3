//! Rows that part: a gap held open before one of them, its size settling, and the
//! rows it passes gliding aside. It carries nothing and takes no drop; whoever tracks a drag
//! over the rows says where the gap goes (`Parting::part`), as a collection does
//! for what they take (`RowDrops`). `Reorder` is built on it.

use be_lib_motion::SpringMotion;
use std::cell::Cell;
use std::cell::RefCell;
use std::hash::Hash;
use std::rc::Rc;

use be_lib_stable_hash::HashMap;

use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Direction, Extent, Pos2, Rect, Sides};

use crate::glide::{Glide, GlideApi};
use crate::settle::{Settle, use_settle};

/// A gap held open before the row `before` (after the last row with `None`), `size` long
/// along the rows: an item's length and the spacing.
#[derive(Clone, Debug, PartialEq)]
pub struct PartingGap<K> {
    pub before: Option<K>,
    pub size: f32,
}

pub(crate) struct PartingState<K: 'static> {
    settle: Settle,
    gap: Signal<Option<PartingGap<K>>>,
    aim: Cell<f32>,
    /// The gap's size against its aim.
    motion: Cell<SpringMotion>,
    frames: Cell<Option<Animation>>,
    /// A row folded out of the order, collapsed while its slot closes, or while the slot
    /// opens again for it to come back; and whether it keeps its spacing, shrunk to nothing
    /// rather than collapsed (it keeps the focus then).
    folded: Signal<Option<(K, bool)>>,
    /// Whether the folded row's slot is opening for it to come back.
    returning: Cell<bool>,
    /// Each shown row's glide, by the row's node: its inner glide's node and its outer
    /// glide's api.
    glides: RefCell<HashMap<NodeId, (NodeId, GlideApi)>>,
    /// Counts the gap's moves made through the parting: rows glide only for an order or gap
    /// changed by one, so an order changed for any other reason snaps, as any list does.
    moves: Signal<u64>,
    /// Counts the moves of rows the parting's owner makes (`Parting::new`'s `moved`).
    moved: Option<Memo<u64>>,
}

/// The handle of rows that part. Make one with `Parting::new` over the order the rows are
/// shown in, hand its `rows` to the `ForEach` or `VirtualList` that shows them, and wrap each
/// row in a `PartingEntry`.
pub struct Parting<K: 'static> {
    state: Stored<PartingState<K>>,
    /// Each key's place in `order`.
    places: Memo<Rc<HashMap<K, usize>>>,
    pub order: Memo<Vec<K>>,
    /// Hand this to the `ForEach` or `VirtualList` that shows the rows, as its `handle`: it
    /// is how the parting finds its rows.
    pub rows: ForEachRef<K, NodeId>,
    pub gap: Memo<Option<PartingGap<K>>>,
    pub direction: Prop<Direction>,
}

impl<K> Clone for Parting<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for Parting<K> {}

fn along(direction: Direction, pos: Pos2) -> f32 {
    direction.main(pos.to_vec2())
}

fn resting(glide: GlideApi, inner: NodeId) -> Option<Rect> {
    let rect = measure(inner).get_untracked()?.rect;
    Some(rect.translate(-glide.displacement()))
}

impl<K> Parting<K>
where
    K: Clone + Eq + Hash + 'static,
{
    /// Rows shown in `order`, along `direction`, whose gap and rows move as `provide_settle`
    /// says. Only rows among `order` part: a gap passes no other. An owner that moves rows itself (`Reorder`)
    /// gives `moved`, a count that changes with each move it makes, derived from what it
    /// derives `order` from: a row glides when its place changes with it.
    pub fn new(order: Memo<Vec<K>>, moved: Option<Memo<u64>>, direction: Prop<Direction>) -> Self {
        let gap = create_signal(None::<PartingGap<K>>);
        let rows = ForEachRef::new();
        let state = store(PartingState {
            settle: use_settle(),
            gap,
            aim: Cell::new(0.0),
            motion: Cell::new(SpringMotion::default()),
            frames: Cell::new(None),
            folded: create_signal(None),
            returning: Cell::new(false),
            glides: RefCell::new(HashMap::default()),
            moves: create_signal(0),
            moved,
        });
        let frames = create_animation(
            move |frame| step_gap(state, frame.delta.as_secs_f32()),
            move || settle_gap(state),
        );
        state.with(|state| state.frames.set(Some(frames)));
        // Each key's place in `order`, made once per order rather than by each row.
        let places = create_memo(move || {
            order.with(|order| {
                let mut places = HashMap::<K, usize>::default();
                for (at, key) in order.iter().enumerate() {
                    places.entry(key.clone()).or_insert(at);
                }
                Rc::new(places)
            })
        });
        // A row folded as it was carried off for good is no longer folded should it come back.
        let folded = state.with(|state| state.folded);
        create_effect(move || {
            let gone = places.with(|places| {
                folded.with_untracked(|folded| {
                    (folded.as_ref()).is_some_and(|(key, _)| !places.contains_key(key))
                })
            });
            if gone {
                folded.set(None);
            }
        });
        Parting {
            state,
            places,
            order,
            rows,
            gap: create_memo(move || gap.get()),
            direction,
        }
    }

    /// Opens the gap, or moves it, to `gap`, or closes it with `None`, on the spring.
    pub fn part(&self, gap: Option<PartingGap<K>>) {
        let frames = self.state.with(|state| {
            let aim = gap.as_ref().map_or(0.0, |gap| gap.size);
            match (gap, state.gap.get_untracked()) {
                (Some(gap), Some(shown)) if gap.before != shown.before => {
                    state.moves.update(|moves| *moves += 1);
                    state.gap.set(Some(PartingGap {
                        before: gap.before,
                        size: shown.size,
                    }));
                }
                (Some(gap), None) => state.gap.set(Some(PartingGap {
                    before: gap.before,
                    size: 0.0,
                })),
                _ => {}
            }
            if state.aim.replace(aim) != aim {
                let mut motion = state.motion.get();
                motion.retarget(motion.displacement);
                state.motion.set(motion);
            }
            let shown = state
                .gap
                .with_untracked(|shown| shown.as_ref().map_or(0.0, |shown| shown.size));
            (shown != aim).then(|| state.frames.get()).flatten()
        });
        if let Some(frames) = frames {
            frames.start();
        }
    }

    /// Closes the gap at once: the rows have moved into it, or it is no longer wanted.
    pub fn shut(&self) {
        self.state.with(shut);
    }

    /// Where the row of `key` rests, before any gap or glide moves it.
    pub fn resting(&self, key: &K) -> Option<Rect> {
        let (_, _, inner, glide) = self.glide_of(key)?;
        resting(glide, inner)
    }

    /// Each row built, in order: its place among the keys shown, where it rests with the gap where
    /// it is, and how much of the gap is open before it and after it.
    pub(crate) fn laid(&self) -> Vec<(usize, Rect, f32, f32)> {
        let length = |node: NodeId| {
            let rect = measure(node).get_untracked()?.rect;
            Some(self.direction.get_untracked().main(rect.size()))
        };
        let before = self
            .gap
            .with_untracked(|gap| gap.as_ref().and_then(|gap| gap.before.clone()));
        let rows = self.shown_glides().into_iter();
        let mut laid: Vec<_> = rows
            .filter_map(|(key, outer, inner, glide)| {
                let at = self.rows.index_of(&key)?;
                let open = length(outer)? - length(inner)?;
                let rect = resting(glide, inner)?;
                Some(match before.as_ref() == Some(&key) {
                    true => (at, rect, open, 0.0),
                    false => (at, rect, 0.0, open),
                })
            })
            .collect();
        laid.sort_unstable_by_key(|(at, ..)| *at);
        laid
    }

    /// The row folded out of the order, if any.
    pub(crate) fn folded(&self) -> Signal<Option<(K, bool)>> {
        self.state.with(|state| state.folded)
    }

    /// Each shown row's key, row node, inner glide node and glide api, in the order shown.
    /// Walks the rows the list built, not every key it has.
    pub(crate) fn shown_glides(&self) -> Vec<(K, NodeId, NodeId, GlideApi)> {
        self.state.with(|state| {
            let glides = state.glides.borrow();
            let mut shown = Vec::new();
            self.rows.for_each_row(|row| {
                for node in &row.nodes {
                    if let Some((inner, glide)) = glides.get(node) {
                        shown.push((row.key.clone(), *node, *inner, *glide));
                    }
                }
            });
            shown
        })
    }

    pub(crate) fn glide_of(&self, key: &K) -> Option<(K, NodeId, NodeId, GlideApi)> {
        self.state.with(|state| {
            let glides = state.glides.borrow();
            self.rows.nodes_of(key).into_iter().find_map(|node| {
                let (inner, glide) = glides.get(&node)?;
                Some((key.clone(), node, *inner, *glide))
            })
        })
    }

    fn spans(&self) -> Vec<(f32, f32)> {
        let direction = self.direction.get_untracked();
        let mut spans: Vec<(f32, f32)> = self
            .shown_glides()
            .iter()
            .filter_map(|(_, outer, ..)| {
                measure(*outer)
                    .get_untracked()
                    .map(|measured| measured.rect)
            })
            .map(|rect| (along(direction, rect.min), along(direction, rect.max)))
            .collect();
        spans.sort_by(|left, right| left.0.total_cmp(&right.0));
        spans
    }

    /// The space between two rows, the least of any pair shown.
    pub(crate) fn spacing(&self) -> f32 {
        self.spans()
            .windows(2)
            .map(|pair| pair[1].0 - pair[0].1)
            .filter(|between| *between >= 0.0)
            .reduce(f32::min)
            .unwrap_or(0.0)
    }

    /// How far the rows part for an item of `item`'s size: its length along the rows and
    /// the spacing between them.
    pub fn gap_for(&self, item: Rect) -> f32 {
        self.direction.get_untracked().main(item.size()) + self.spacing()
    }

    /// The row `key` is folded out (`away`) or comes back: it collapses (or, `spaced`, shrinks
    /// to nothing but keeps its spacing) and the slot it leaves, `size` long and before
    /// `before`, closes on the spring; coming back to a slot it `stays` in, the slot opens
    /// again before it grows back into it; else it is shown at once.
    pub(crate) fn fold(
        &self,
        key: K,
        before: Option<K>,
        away: bool,
        size: f32,
        spaced: bool,
        stays: bool,
    ) {
        let frames = self.state.with(|state| {
            match (away, stays) {
                (true, _) => {
                    state.returning.set(false);
                    state.folded.set(Some((key, spaced)));
                    state.gap.set(Some(PartingGap { before, size }));
                    state.aim.set(0.0);
                }
                (false, true) => {
                    state.returning.set(true);
                    let shown = state
                        .gap
                        .with_untracked(|gap| gap.as_ref().map_or(0.0, |gap| gap.size));
                    state.gap.set(Some(PartingGap {
                        before,
                        size: shown,
                    }));
                    state.aim.set(size);
                }
                (false, false) => {
                    state.returning.set(false);
                    state.folded.set(None);
                    shut(state);
                    return None;
                }
            }
            state.motion.set(SpringMotion::default());
            state.frames.get()
        });
        if let Some(frames) = frames {
            frames.start();
        }
    }
}

fn shut<K: Clone + PartialEq>(state: &PartingState<K>) {
    state.aim.set(0.0);
    state.motion.set(SpringMotion::default());
    if state.gap.with_untracked(Option::is_some) {
        state.gap.set(None);
    }
}

fn step_gap<K>(stored: Stored<PartingState<K>>, seconds: f32) -> bool
where
    K: Clone + PartialEq + 'static,
{
    stored
        .try_with(|state| {
            let Some(mut shown) = state.gap.get_untracked() else {
                return false;
            };
            let aim = state.aim.get();
            let mut motion = state.motion.get();
            // What the gap is drawn at may have changed since (a carry from elsewhere).
            motion.displacement = shown.size - aim;
            let moving = state.settle.advance(&mut motion, seconds);
            state.motion.set(motion);
            shown.size = (aim + motion.displacement).max(0.0);
            state.gap.set((moving || aim > 0.0).then_some(shown));
            moving
        })
        .unwrap_or(false)
}

fn settle_gap<K>(stored: Stored<PartingState<K>>)
where
    K: Clone + PartialEq + 'static,
{
    stored.try_with(|state| {
        state.motion.set(SpringMotion::default());
        let aim = state.aim.get();
        if let Some(mut shown) = state.gap.get_untracked()
            && shown.size != aim
        {
            shown.size = aim;
            state.gap.set((aim > 0.0).then_some(shown));
        }
        // The slot is open again: the row it was opened for takes it.
        if state.returning.replace(false) {
            state.folded.set(None);
            shut(state);
        }
    });
}

/// One row of a `Parting`: hand it to the list as its row (or a `ReorderEntry`, which is one),
/// the node the list reports for its key. It opens the gap before
/// itself (or after itself, the last row shown) and glides when a move through the parting
/// moves it. `api` holds it where a drag draws it; `from` glides it in from a window point;
/// `raised` paints it above its siblings. `on_glide` hears whether it is drawn off its place, by
/// either of those or as others pass it.
#[component]
pub fn PartingEntry<K>(
    parting: Parting<K>,
    item: Prop<K>,
    #[prop(default = ComponentRef::new())] api: ComponentRef<GlideApi>,
    #[prop(default = None)] from: Prop<Option<Pos2>>,
    #[prop(default = false)] raised: Prop<bool>,
    on_glide: Callback<bool>,
    children: NodeId,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let state = parting.state;
    let direction = parting.direction;
    let key = create_memo(move || item.get());
    let (gap, folded, moves, moved) =
        state.with(|state| (state.gap, state.folded, state.moves, state.moved));
    let lead = create_memo(move || {
        gap.with(|gap| match gap {
            Some(PartingGap {
                before: Some(before),
                size,
            }) if key.with(|key| key == before) => *size,
            _ => 0.0,
        })
    });
    let order = parting.order;
    let places = parting.places;
    // A row's glides arm when a move through the parting moves its key in the order, or
    // moves the gap it holds open past it: rows a gap passes shift with no change of place. A
    // row a `VirtualList` hands another key has not moved: it shows another row now.
    let place = create_memo(move || places.with(|places| key.with(|key| places.get(key).copied())));
    let below_gap = create_memo(move || {
        gap.with(|gap| match gap {
            Some(PartingGap {
                before: Some(before),
                ..
            }) => {
                let at = places.with(|places| places.get(before).copied());
                at.zip(place.get()).is_some_and(|(at, place)| at <= place)
            }
            _ => false,
        })
    });
    // The counts of moves ride with the place, pulled through the memos they derive from, so
    // a row arms only for a place changed together with a move, whichever is heard first.
    let shifted = create_trigger();
    create_effect_on_change(
        move || {
            let moves = (moves.get(), moved.map(|moved| moved.get()));
            (key.get(), place.get(), below_gap.get(), moves)
        },
        move |(key, place, gap, moved), (was_key, was_place, was_gap, was_moved)| {
            if moved != was_moved && key == was_key && (place != was_place || gap != was_gap) {
                shifted.notify();
            }
        },
    );
    let arm = Trackable::from(shifted);
    let folded_here = create_memo(move || {
        folded.with(|folded| key.with(|key| folded.as_ref().map(|(folded, _)| folded) == Some(key)))
    });
    let spaced = create_memo(move || {
        folded.with(|folded| folded.as_ref().is_some_and(|(_, spaced)| *spaced))
    });
    // A row folded out with the focus is not collapsed (which blurs it on HTML,
    // `display: none`, and leaves it unplaced natively) but drawn at no size and opacity 0,
    // its slot closing with the gap all the same.
    let collapsed = create_memo(move || folded_here.get() && !spaced.get());
    let shrunk = create_memo(move || folded_here.get() && spaced.get());
    // A gap at the end opens after the last row shown, not a folded one.
    let trail = create_memo(move || {
        gap.with(|gap| match gap {
            Some(PartingGap { before: None, size }) => {
                let last = folded.with(|folded| {
                    let folded = folded.as_ref().map(|(folded, _)| folded);
                    order.with(|order| {
                        order
                            .iter()
                            .rev()
                            .find(|shown| Some(*shown) != folded)
                            .cloned()
                    })
                });
                match last == Some(key.get()) {
                    true => *size,
                    false => 0.0,
                }
            }
            _ => 0.0,
        })
    });
    let padding = create_memo(move || match direction.get() {
        Direction::Horizontal => Sides {
            left: lead.get(),
            right: trail.get(),
            ..Sides::ZERO
        },
        Direction::Vertical => Sides {
            top: lead.get(),
            bottom: trail.get(),
            ..Sides::ZERO
        },
    });
    let passed = ComponentRef::new();
    let inner = view! {
        <Glide api={passed} on={arm} within={Some(api)}>{children}</Glide>
    };
    let row = view! {
        <Frame
            collapsed={collapsed}
            raised={raised}
            opacity={move || match shrunk.get() {
                true => 0.0,
                false => 1.0,
            }}
            width={move || match shrunk.get() {
                true => Extent::px(0.0),
                false => Extent::INTRINSIC,
            }}
            height={move || match shrunk.get() {
                true => Extent::px(0.0),
                false => Extent::INTRINSIC,
            }}
        >
            <Glide api on={arm} from={from}>
                <Frame padding={padding}>{inner}</Frame>
            </Glide>
        </Frame>
    };
    let glides = create_memo(move || [api, passed].iter().any(|api| api.get().gliding()));
    create_effect(move || {
        let glides = glides.get();
        untrack(|| on_glide.call(glides));
    });
    state.with(|state| state.glides.borrow_mut().insert(row, (inner, api.get())));
    // A row the list reports with other nodes than this one is wired wrong: the parting could
    // not find it to measure or glide it.
    #[cfg(debug_assertions)]
    {
        let rows = parting.rows;
        create_effect(move || {
            rows.keys();
            let key = key.get_untracked();
            let nodes = rows.nodes_of(&key);
            debug_assert!(
                nodes.is_empty() || nodes.contains(&row),
                "a PartingEntry is not the node its list reports for its key; hand the list the \
                 PartingEntry (or the ReorderEntry) as its row"
            );
        });
    }
    on_cleanup(move || {
        state.try_with(|state| state.glides.borrow_mut().remove(&row));
    });
    row
}
