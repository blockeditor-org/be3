//! Dragging in a `Collection`, however it is arranged: each entry, a row here, lifts a carry onto
//! the drag board, and all of them together are a drop site where an item lands into a row or
//! among the rows, which part for it.

use std::hash::Hash;
use std::rc::Rc;
use std::time::Duration;

use be_lib_stable_hash::{HashMap, HashSet};
use beui_view::drag::{Carry, DragSpec, Stop, custom};
use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::types::input::PointerId;
use beui_view::types::{Direction, FingerClaim, PointerPress, Pos2, Rect, Vec2};

use crate::drag_board::drag_board;
use crate::drag_source::{CarryFace, DragSource};
use crate::drop_site::use_drop_site;
use crate::parting::{Parting, PartingGap};

/// How far into a row, from either end, a drop goes beside it rather than into it, where the
/// row takes a drop into it.
const EDGE_BAND: f32 = 0.25;

/// How long the gap parted for something dropped waits for the rows to show it there.
const SETTLED: Duration = Duration::from_secs(1);

/// Where an item carried over rows would go: into a row, or among the children of `parent`
/// after `after` (first with `None`). `parent` is `None` at the top level of a tree; in a grid it is
/// always the grid's `container`.
#[derive(Clone, Debug, PartialEq)]
pub enum RowDrop<K> {
    Into(K),
    Among { parent: Option<K>, after: Option<K> },
}

type Allows<K> = Box<dyn Fn(&RowDrop<K>) -> Option<RowDrop<K>>>;

/// Where an item carried may go, as the rows are now: what it does at each place, if anything.
type AllowsNow<K> = Rc<dyn Fn() -> Allows<K>>;

/// Where an item goes, asked again as the rows change under it.
pub enum RowPlaces<K> {
    /// The place under the pointer, where it may go there (`RowPlaces::pointed`).
    Pointed(AllowsNow<K>),
    /// The one place a collection that sorts its entries has for it, wherever over the collection
    /// it is (`RowPlaces::sorted`).
    Sorted(Rc<dyn Fn() -> Option<RowDrop<K>>>),
}

impl<K> RowPlaces<K> {
    /// `allows` gives the place taken for one pointed at: itself, or one that stands for it, as
    /// into the parent whose children keep no order.
    pub fn pointed<A: Fn(&RowDrop<K>) -> Option<RowDrop<K>> + 'static>(
        allows: impl Fn() -> A + 'static,
    ) -> Self {
        Self::Pointed(Rc::new(move || Box::new(allows()) as Allows<K>))
    }

    pub fn sorted(place: impl Fn() -> Option<RowDrop<K>> + 'static) -> Self {
        Self::Sorted(Rc::new(place))
    }
}

/// What a site needs of the rows: the places they give, and what to run around a commit.
struct Site<K: 'static> {
    spec: Func<RowPlaces<K>, DragSpec<RowDrop<K>>>,
    settle: Callback<()>,
}

/// The items of one type a `Collection` takes: `allows` says of an item, as it is
/// lifted and as the rows change under it, where it may go, which is asked of each place the
/// pointer comes to; `commit` puts one there. A place that leaves everything as it is is no
/// place, so `allows` turns it down: once a place among the rows is committed, the gap parted
/// for the item stays open until the rows change to show it there, or `SETTLED` has passed.
pub struct RowDrops<K: 'static>(Rc<dyn Fn(Site<K>) -> ReadSignal<Option<RowDrop<K>>>>);

impl<K> Clone for RowDrops<K> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<K: Clone + PartialEq + 'static> RowDrops<K> {
    pub fn new<P: Clone + 'static, A: Fn(&RowDrop<K>) -> bool + 'static>(
        allows: impl Fn(&P) -> A + 'static,
        commit: impl Fn(P, RowDrop<K>) + 'static,
    ) -> Self {
        let allows = Rc::new(allows);
        Self::placed(
            move |carried: P| {
                let allows = Rc::clone(&allows);
                RowPlaces::pointed(move || {
                    let allows = allows(&carried);
                    move |drop: &RowDrop<K>| allows(drop).then(|| drop.clone())
                })
            },
            commit,
        )
    }

    /// The items of one type a `Collection` that may sort its entries takes: `places` says, as one
    /// is lifted, whether it goes where it is pointed or where the sort has it.
    pub fn placed<P: Clone + 'static>(
        places: impl Fn(P) -> RowPlaces<K> + 'static,
        commit: impl Fn(P, RowDrop<K>) + 'static,
    ) -> Self {
        let (places, commit) = (Rc::new(places), Rc::new(commit));
        Self(Rc::new(move |site: Site<K>| {
            let (places, commit) = (Rc::clone(&places), Rc::clone(&commit));
            let Site { spec, settle } = site;
            let spec = move |carried: P| spec.call(places(carried));
            let commit = move |(carried, drop): (P, RowDrop<K>)| {
                // Before the commit, which may change the rows at once.
                settle.call(());
                commit(carried, drop);
            };
            use_drop_site(
                Func::new(|_: P| true),
                Func::new(spec),
                Callback::new(commit),
            )
            .over
        }))
    }
}

/// The rows as they were laid out when a carry was lifted, or once the keys changed under it:
/// where each rests in the list's own points, spread over half the spacing around it, and the
/// places at its start and end. The gap the rows part for the carry moves none of them.
struct Laid<K> {
    keys: Vec<K>,
    allows: Allows<K>,
    rows: Vec<(Rect, usize)>,
    ends: Vec<(RowDrop<K>, RowDrop<K>)>,
    last: RowDrop<K>,
}

/// The rows of an arrangement, as a drop reads them.
pub(crate) struct DropRows<K: 'static> {
    /// The collection, all of which takes what is carried.
    pub(crate) area: NodeRef,
    pub(crate) list: NodeRef,
    pub(crate) keys: Memo<Vec<K>>,
    pub(crate) parting: Parting<K>,
    /// The way a row is split: down a tree's row, across a tile.
    pub(crate) along: Memo<Direction>,
    /// Whether they are tiles that wrap, not one after the other.
    pub(crate) wraps: bool,
    /// The places at the start and end of each of the keys.
    pub(crate) ends: Func<Vec<K>, Vec<(RowDrop<K>, RowDrop<K>)>>,
    /// The row a place among the rows is before, or none for a place into one.
    pub(crate) gap: Func<RowDrop<K>, Option<Option<K>>>,
    /// The last place that is beneath no row, which is what is past them all.
    pub(crate) last: Func<Vec<K>, RowDrop<K>>,
    pub(crate) label: Func<K, String>,
}

impl<K> Clone for DropRows<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for DropRows<K> {}

impl<K: Clone + Eq + Hash + 'static> DropRows<K> {
    /// Makes the rows a drop site of each of `drops`: the place chosen in them.
    pub(crate) fn take(self, drops: Vec<RowDrops<K>>) -> Memo<Option<RowDrop<K>>> {
        let settling = StoredCell::new(false);
        // Nothing came of it: what it asked for was refused, or takes longer.
        let settled = create_timer(move || {
            if settling.replace(false) {
                self.part(None);
            }
            None
        });
        let settle = Callback::new(move |()| {
            settling.set(true);
            settled.restart(SETTLED);
        });
        let spec = Func::new(move |places| match places {
            RowPlaces::Pointed(allows) => self.spec(allows),
            RowPlaces::Sorted(place) => self.sorted_spec(place),
        });
        let overs: Vec<_> = drops
            .into_iter()
            .map(|drops| (drops.0)(Site { spec, settle }))
            .collect();
        let over = create_memo(move || overs.iter().find_map(|over| over.get()));
        create_effect(move || {
            let over = over.get();
            if over.is_some() {
                settling.set(false);
            }
            if !settling.get() {
                self.part(over);
            }
        });
        // What is carried over rows that change goes where they are now: once their keys change, and
        // once that is laid out. The gap for the carry itself changes the list's size, so this
        // relies on the list's start staying put as it grows: in one centred in its area, the
        // place found again could be another one each time.
        let held = create_memo(move || over.with(Option::is_some));
        create_effect_on_change(
            move || {
                held.get().then(|| {
                    self.keys.track();
                    let list = self.list.try_get()?;
                    measure(list).with(|laid| laid.map(|laid| laid.size()))
                })
            },
            move |now, before| {
                if now.is_some()
                    && before.is_some_and(|before| before.is_some())
                    && !settling.get()
                    && let Some(driver) = beui_view::drag::driver()
                {
                    driver.retrack();
                }
            },
        );
        // What is open of a gap once something is dropped, kept open for it or still closing as it
        // went into a row, goes at once as the keys change to show the row: it takes that room.
        create_effect(move || {
            self.keys.track();
            if settling.replace(false) {
                self.parting.shut();
            }
        });
        over
    }

    fn along(self) -> Direction {
        self.along.get_untracked()
    }

    fn part(self, over: Option<RowDrop<K>>) {
        let gap = over.and_then(|drop| untrack(|| self.gap.call(drop)));
        self.parting.part(gap.map(|before| {
            let rows = self.parting.laid();
            // What another program carries has no size here: it takes a row's room.
            let item = (drag_board().carried_item())
                .filter(|item| item.is_positive())
                .or_else(|| rows.first().map(|(_, row, ..)| *row))
                .unwrap_or(Rect::ZERO);
            PartingGap {
                before,
                size: self.along().main(item.size()) + self.spacing(&rows),
            }
        }));
    }

    /// How far apart the rows that are built (`Parting::laid`) rest, in the window: between the
    /// first two that are beside each other, or in a grid one tile wide, beneath each other. What
    /// is open of a gap between them is none of it.
    fn spacing(self, built: &[(usize, Rect, f32, f32)]) -> f32 {
        [self.along(), self.along().across()]
            .into_iter()
            .find_map(|way| {
                built.windows(2).find_map(|pair| {
                    let ((at, row, _, after), (next_at, next, before, _)) = (&pair[0], &pair[1]);
                    let open = match way == self.along() {
                        true => after + before,
                        false => 0.0,
                    };
                    let apart = way.main(next.min - row.max) - open;
                    (at + 1 == *next_at && apart >= 0.0).then_some(apart)
                })
            })
            .unwrap_or_default()
    }

    fn laid(self, allows: &AllowsNow<K>) -> Laid<K> {
        let keys = self.keys.get_untracked();
        let (ends, last, allows) = untrack(|| {
            let ends = self.ends.call(keys.clone());
            (ends, self.last.call(keys.clone()), allows())
        });
        Laid {
            rows: self.rows(),
            keys,
            allows,
            ends,
            last,
        }
    }

    /// Where each row that is built rests in the list, and its place among the keys, in order.
    fn rows(self) -> Vec<(Rect, usize)> {
        let list = self
            .list
            .try_get()
            .and_then(|list| beui_view::drag::space().placed(list));
        let Some((list, scale)) = list else {
            return Vec::new();
        };
        let built = self.parting.laid();
        let spacing = self.spacing(&built) / scale;
        let local = |pos: Pos2| Pos2::ZERO + (pos - list.min) / scale;
        // Along a line, what is past the gap parted for the carry rests that much nearer.
        let opens = |gap: f32| match (self.wraps, self.along()) {
            (true, _) => Vec2::ZERO,
            (false, Direction::Vertical) => Vec2::new(0.0, gap),
            (false, Direction::Horizontal) => Vec2::new(gap, 0.0),
        };
        let mut opened = Vec2::ZERO;
        built
            .into_iter()
            .map(|(at, rect, before, after)| {
                opened += opens(before);
                let rect = rect.translate(-opened);
                opened += opens(after);
                let rect = Rect::from_min_max(local(rect.min), local(rect.max));
                (rect.expand(spacing / 2.0), at)
            })
            .collect()
    }

    fn spec(self, allows: AllowsNow<K>) -> DragSpec<RowDrop<K>> {
        let laid = Rc::new(std::cell::RefCell::new(self.laid(&allows)));
        let stepped = Rc::clone(&laid);
        let place = move |at: Pos2, _| {
            if self.keys.with_untracked(|keys| *keys != laid.borrow().keys) {
                *laid.borrow_mut() = self.laid(&allows);
            } else if !self.wraps || self.parting.gap.with_untracked(Option::is_none) {
                // They move as rows come and go, as they are measured, and as a scroll builds them.
                // Tiles that wrap can't be read while a gap is open among them.
                laid.borrow_mut().rows = self.rows();
            }
            let at = self.in_list(at)?;
            untrack(|| laid.borrow().at(at, self.along()))
        };
        let stops = move |size| untrack(|| self.stops(&stepped.borrow(), size));
        custom(self.area, place).stepping(stops)
    }

    /// The one place `place` gives, wherever over the area an item is.
    fn sorted_spec(self, place: Rc<dyn Fn() -> Option<RowDrop<K>>>) -> DragSpec<RowDrop<K>> {
        let stepped = Rc::clone(&place);
        let stops = move |size| {
            let stop = untrack(|| stepped()).map(|drop| {
                let label = untrack(|| self.place_label(drop));
                Stop::new(Rect::from_min_size(Pos2::ZERO, size), label)
            });
            stop.into_iter().collect()
        };
        custom(self.area, move |at, _| {
            let (size, _) = self.offset()?;
            let within = Rect::from_min_size(Pos2::ZERO, size).contains(at);
            within.then(|| untrack(|| place())).flatten()
        })
        .stepping(stops)
    }

    /// What a place is called for a screen reader.
    fn place_label(self, drop: RowDrop<K>) -> String {
        match drop {
            RowDrop::Into(key) => self.label.call(key),
            RowDrop::Among {
                after: Some(after), ..
            } => format!("the place after {}", self.label.call(after)),
            RowDrop::Among {
                parent: Some(parent),
                ..
            } => format!("the first place in {}", self.label.call(parent)),
            RowDrop::Among { .. } => "the first place".to_owned(),
        }
    }

    /// `at`, a point of the area, as one of the list, which may be scrolled in it; none for one
    /// outside the area.
    fn in_list(self, at: Pos2) -> Option<Pos2> {
        let (size, offset) = self.offset()?;
        let within = Rect::from_min_size(Pos2::ZERO, size).contains(at);
        within.then(|| at - offset)
    }

    /// How large the area is and where the list starts in it, in the area's points.
    fn offset(self) -> Option<(Vec2, Vec2)> {
        let space = beui_view::drag::space();
        let (area, scale) = space.placed(self.area.try_get()?)?;
        let (list, _) = space.placed(self.list.try_get()?)?;
        Some((area.size() / scale, (list.min - area.min) / scale))
    }

    /// The places a keyboard carry steps between, from the first row on.
    fn stops(self, laid: &Laid<K>, size: Vec2) -> Vec<Stop> {
        if laid.keys.is_empty() {
            let empty = Stop::new(Rect::from_min_size(Pos2::ZERO, size), "the empty list");
            return match (laid.allows)(&laid.last) {
                Some(_) => vec![empty],
                None => Vec::new(),
            };
        }
        let mut stops: Vec<(RowDrop<K>, Rect)> = Vec::new();
        let mut entered = HashSet::default();
        let Some((_, offset)) = self.offset() else {
            return Vec::new();
        };
        for (rect, row) in &laid.rows {
            let (start, length) = (
                self.along().main(rect.min.to_vec2()),
                self.along().main(rect.size()),
            );
            let slice = |from: f32, to: f32| {
                let (from, to) = (start + from * length, start + to * length);
                match self.along() {
                    Direction::Vertical => Rect::from_min_max(
                        Pos2::new(rect.left(), from),
                        Pos2::new(rect.right(), to),
                    ),
                    Direction::Horizontal => Rect::from_min_max(
                        Pos2::new(from, rect.top()),
                        Pos2::new(to, rect.bottom()),
                    ),
                }
            };
            let bands = [
                (0.0, EDGE_BAND),
                (EDGE_BAND, 1.0 - EDGE_BAND),
                (1.0 - EDGE_BAND, 1.0),
            ];
            for (from, to) in bands {
                let Some(drop) = laid.in_row(*row, (from + to) / 2.0) else {
                    continue;
                };
                let band = slice(from, to).translate(offset);
                // A place a row's end and the next one's start both give is one stop.
                match stops.last_mut() {
                    Some((last, rect)) if *last == drop => *rect = rect.union(band),
                    // One a place elsewhere stands for too is stepped to once.
                    _ if matches!(&drop, RowDrop::Into(key) if !entered.insert(key.clone())) => {}
                    _ => stops.push((drop, band)),
                }
            }
        }
        let mut named = HashMap::<String, usize>::default();
        stops
            .into_iter()
            .map(|(drop, rect)| {
                let label = self.place_label(drop);
                // Each stop has a label of its own.
                let shown = named.entry(label.clone()).or_insert(0);
                *shown += 1;
                match *shown {
                    1 => Stop::new(rect, label),
                    shown => Stop::new(rect, format!("{label} ({shown})")),
                }
            })
            .collect()
    }
}

impl<K: Clone> Laid<K> {
    /// The place at `at`: the one in the row there (`in_row`), or past the rows, the last one.
    fn at(&self, at: Pos2, along: Direction) -> Option<RowDrop<K>> {
        let found = self.rows.iter().find(|(rect, _)| match along {
            Direction::Vertical => rect.top() <= at.y && at.y < rect.bottom(),
            Direction::Horizontal => rect.contains_half_open(at),
        });
        let Some((rect, row)) = found else {
            let past = match self.rows.last() {
                None => self.keys.is_empty(),
                Some((last, row)) => {
                    let beside = along == Direction::Horizontal
                        && at.y >= last.top()
                        && at.x >= last.right();
                    row + 1 == self.keys.len() && (at.y >= last.bottom() || beside)
                }
            };
            return past.then(|| (self.allows)(&self.last)).flatten();
        };
        self.in_row(
            *row,
            along.main(at - rect.min) / along.main(rect.size()).max(1.0),
        )
    }

    /// The place `fraction` of the way along the row of the key at `row`: into it from its middle
    /// (all of it but `EDGE_BAND` at each end), where it takes the item, else beside it on the
    /// nearer side.
    fn in_row(&self, row: usize, fraction: f32) -> Option<RowDrop<K>> {
        let (start, end) = &self.ends[row];
        let into = RowDrop::Into(self.keys[row].clone());
        let into = (self.allows)(&into);
        let band = match into {
            Some(_) => EDGE_BAND,
            None => 0.5,
        };
        let beside = match fraction {
            fraction if fraction < band => Some(start),
            fraction if fraction >= 1.0 - band => Some(end),
            _ => None,
        };
        beside.and_then(|beside| (self.allows)(beside)).or(into)
    }
}

/// What a drag of the rows of these keys lifts, in their order: `None` where they stay where they
/// are.
pub type RowDrag<K> = Func<Vec<K>, Option<Carry>>;

/// What a finger held still on a row does.
#[derive(Clone, Copy)]
pub(crate) enum Held {
    Lifts,
    /// Its context menu, which hears the hold itself.
    OpensMenu,
    /// Calls `held` while it `can`, and lifts the row if it moves on from there.
    Selects {
        can: Memo<bool>,
        held: Callback<()>,
    },
}

/// A row that lifts what `lift` gives, by the pointer or by the keyboard while the focus is in
/// it; with no `lift`, the row alone. A finger lifts it by holding it still, or where that is for
/// something else, by moving `across` the way the rows scroll. `dragged` is whether the press under
/// way dragged, so its release is no click.
#[component]
pub(crate) fn DraggedRow(
    lift: Option<Func<(), Option<Carry>>>,
    held: Held,
    across: Memo<Direction>,
    dragged: StoredCell<bool>,
    children: NodeId,
) -> NodeId {
    let gesture = match held {
        Held::Selects { held, .. } => {
            crate::Drag::new().on_held(move |_: PointerPress| held.call(()))
        }
        Held::Lifts | Held::OpensMenu => crate::Drag::new(),
    };
    let holding = |can: bool, claim: FingerClaim| match can {
        true => claim.held(),
        false => claim,
    };
    let Some(lift) = lift else {
        let Held::Selects { can, .. } = held else {
            return children;
        };
        return view! {
            <Interactive
                presses={gesture.presses()}
                takes={move || holding(can.get(), FingerClaim::none())}
                on_pointer={gesture.on_pointer()}
                leaves_controls=true
            >
                {children}
            </Interactive>
        };
    };
    let lift = move |press: PointerPress| {
        dragged.set(press.pointer != PointerId::Keyboard);
        lift.call(())
    };
    let press = crate::Press::new().on_press(move |_: PointerPress| dragged.set(false));
    let source = DragSource::new(Func::new(lift))
        .drag(gesture.press(press))
        .lifts_on_long_press(matches!(held, Held::Lifts))
        .build();
    let takes = match held {
        Held::Lifts => source.takes_none(),
        Held::OpensMenu => source.takes(move || FingerClaim::along(across.get())),
        Held::Selects { can, .. } => {
            source.takes(move || holding(can.get(), FingerClaim::along(across.get())))
        }
    };
    view! {
        <Interactive
            @node_ref={&source.node()}
            presses={source.presses()}
            takes
            every_sample={source.every_sample()}
            on_pointer={source.on_pointer()}
            leaves_controls=true
        >
            <CarryFace carried={source}>{children}</CarryFace>
        </Interactive>
    }
}
