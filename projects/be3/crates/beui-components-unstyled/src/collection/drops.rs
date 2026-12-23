//! Dragging in a `Collection`, however it is arranged: each entry, a row here, lifts a carry onto
//! the drag board, and all of them together are a drop site where an item lands into a row or
//! among the rows, which part for it.

use std::hash::Hash;
use std::rc::Rc;

use be_lib_stable_hash::HashMap;
use beui_view::drag::{Carry, DragSpec, Stop, custom};
use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::types::input::PointerId;
use beui_view::types::{Direction, PointerPress, Pos2, Rect};

use crate::drag_board::drag_board;
use crate::drag_source::{CarryFace, DragSource};
use crate::drop_site::use_drop_site;
use crate::parting::{Parting, PartingGap};

/// How far into a row, from either end, a drop goes beside it rather than into it, where the
/// row takes a drop into it.
const EDGE_BAND: f32 = 0.25;

/// Where an item carried over rows would go: into a row, or among the children of `parent`
/// after `after` (first with `None`). `parent` is `None` at the top level of a tree; in a grid it is
/// always the grid's `container`.
#[derive(Clone, Debug, PartialEq)]
pub enum RowDrop<K> {
    Into(K),
    Among { parent: Option<K>, after: Option<K> },
}

type Allows<K> = Box<dyn Fn(&RowDrop<K>) -> bool>;

/// Where the item carried may go, as the rows are now.
type AllowsNow<K> = Rc<dyn Fn() -> Allows<K>>;

/// What a site needs of the rows: the places they give, and what to run around a commit.
struct Site<K: 'static> {
    spec: Func<AllowsNow<K>, DragSpec<RowDrop<K>>>,
    settling: StoredCell<bool>,
}

/// The items of one type a `Collection` takes: `allows` says of an item, as it is
/// lifted and as the rows change under it, where it may go, which is asked of each place the
/// pointer comes to; `commit` puts one there. A place that leaves everything as it is is no
/// place, so `allows` turns it down: once a place among the rows is committed, the gap parted
/// for the item stays open until the rows change to show it there.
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
        let (allows, commit) = (Rc::new(allows), Rc::new(commit));
        Self(Rc::new(move |site: Site<K>| {
            let (allows, commit) = (Rc::clone(&allows), Rc::clone(&commit));
            let Site { spec, settling } = site;
            let spec = move |carried: P| {
                let allows = Rc::clone(&allows);
                spec.call(Rc::new(move || Box::new(allows(&carried)) as Allows<K>))
            };
            let commit = move |(carried, drop): (P, RowDrop<K>)| {
                // Before the commit, which may change the rows at once.
                settling.set(matches!(drop, RowDrop::Among { .. }));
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
}

/// The rows of an arrangement, as a drop reads them.
pub(crate) struct DropRows<K: 'static> {
    pub(crate) list: NodeRef,
    pub(crate) keys: Memo<Vec<K>>,
    pub(crate) parting: Parting<K>,
    /// The way a row is split: down a tree's row, across a tile.
    pub(crate) along: Direction,
    /// The places at the start and end of each of the keys.
    pub(crate) ends: Func<Vec<K>, Vec<(RowDrop<K>, RowDrop<K>)>>,
    /// The row a place among the rows is before, or none for a place into one.
    pub(crate) gap: Func<RowDrop<K>, Option<Option<K>>>,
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
        let spec = Func::new(move |allows| self.spec(allows));
        let overs: Vec<_> = drops
            .into_iter()
            .map(|drops| (drops.0)(Site { spec, settling }))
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
        // A gap kept open for a drop closes once the keys change to show the row in it.
        create_effect(move || {
            self.keys.track();
            if settling.replace(false) {
                self.parting.shut();
            }
        });
        over
    }

    fn part(self, over: Option<RowDrop<K>>) {
        let gap = over.and_then(|drop| untrack(|| self.gap.call(drop)));
        self.parting.part(gap.map(|before| {
            let item = drag_board().carried_item().unwrap_or(Rect::ZERO);
            PartingGap {
                before,
                size: self.along.main(item.size()) + untrack(|| self.spacing()),
            }
        }));
    }

    /// How far apart the rows rest, in the window: between the first two that are beside each
    /// other, or in a grid one tile wide, beneath each other.
    fn spacing(self) -> f32 {
        let across = match self.along {
            Direction::Vertical => Direction::Horizontal,
            Direction::Horizontal => Direction::Vertical,
        };
        self.keys.with(|keys| {
            [self.along, across]
                .into_iter()
                .find_map(|way| {
                    keys.windows(2).find_map(|pair| {
                        let row = self.parting.resting(&pair[0])?;
                        let next = self.parting.resting(&pair[1])?;
                        let apart = way.main(next.min - row.max);
                        (apart >= 0.0).then_some(apart)
                    })
                })
                .unwrap_or_default()
        })
    }

    fn laid(self, allows: &AllowsNow<K>) -> Laid<K> {
        let keys = self.keys.get_untracked();
        let list = self
            .list
            .try_get()
            .and_then(|list| beui_view::drag::space().placed(list));
        let rows = list.map_or_else(Vec::new, |(list, scale)| {
            let spacing = untrack(|| self.spacing()) / scale;
            let local = |pos: Pos2| Pos2::ZERO + (pos - list.min) / scale;
            keys.iter()
                .enumerate()
                .filter_map(|(at, key)| {
                    let rect = self.parting.resting(key)?;
                    let rect = Rect::from_min_max(local(rect.min), local(rect.max));
                    Some((rect.expand(spacing / 2.0), at))
                })
                .collect()
        });
        let (ends, allows) = untrack(|| (self.ends.call(keys.clone()), allows()));
        Laid {
            keys,
            allows,
            rows,
            ends,
        }
    }

    fn spec(self, allows: AllowsNow<K>) -> DragSpec<RowDrop<K>> {
        let laid = Rc::new(std::cell::RefCell::new(self.laid(&allows)));
        let stepped = Rc::clone(&laid);
        let place = move |at: Pos2, _| {
            if self.keys.with_untracked(|keys| *keys != laid.borrow().keys) {
                *laid.borrow_mut() = self.laid(&allows);
            }
            let laid = laid.borrow();
            untrack(|| laid.at(at, self.along))
        };
        custom(self.list, place).stepping(move |_| untrack(|| self.stops(&stepped.borrow())))
    }

    /// The places a keyboard carry steps between, from the first row on.
    fn stops(self, laid: &Laid<K>) -> Vec<Stop> {
        let mut stops: Vec<(RowDrop<K>, Rect)> = Vec::new();
        for (rect, row) in &laid.rows {
            let (start, length) = (
                self.along.main(rect.min.to_vec2()),
                self.along.main(rect.size()),
            );
            let slice = |from: f32, to: f32| {
                let (from, to) = (start + from * length, start + to * length);
                match self.along {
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
                let band = slice(from, to);
                // A place a row's end and the next one's start both give is one stop.
                match stops.last_mut() {
                    Some((last, rect)) if *last == drop => *rect = rect.union(band),
                    _ => stops.push((drop, band)),
                }
            }
        }
        let mut named = HashMap::<String, usize>::default();
        stops
            .into_iter()
            .map(|(drop, rect)| {
                let label = match drop {
                    RowDrop::Into(key) => self.label.call(key),
                    RowDrop::Among {
                        after: Some(after), ..
                    } => {
                        format!("the place after {}", self.label.call(after))
                    }
                    RowDrop::Among {
                        parent: Some(parent),
                        ..
                    } => {
                        format!("the first place in {}", self.label.call(parent))
                    }
                    RowDrop::Among { .. } => "the first place".to_owned(),
                };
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
    /// The place at `at`: the one in the row there (`in_row`). Past the last tile, along its row
    /// or below it, it is after it.
    fn at(&self, at: Pos2, along: Direction) -> Option<RowDrop<K>> {
        let found = self.rows.iter().find(|(rect, _)| match along {
            Direction::Vertical => rect.top() <= at.y && at.y < rect.bottom(),
            Direction::Horizontal => rect.contains_half_open(at),
        });
        let Some((rect, row)) = found else {
            let (last, row) = self.rows.last()?;
            let past = along == Direction::Horizontal
                && (at.y >= last.bottom() || (at.y >= last.top() && at.x >= last.right()));
            let (_, end) = &self.ends[*row];
            return (past && (self.allows)(end)).then(|| end.clone());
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
        let into = Some(into).filter(|into| (self.allows)(into));
        let band = match into {
            Some(_) => EDGE_BAND,
            None => 0.5,
        };
        let beside = match fraction {
            fraction if fraction < band => Some(start),
            fraction if fraction >= 1.0 - band => Some(end),
            _ => None,
        };
        beside
            .filter(|beside| (self.allows)(beside))
            .cloned()
            .or(into)
    }
}

/// What a row lifts when it is dragged, by its key: `None` for a row that stays where it is.
pub type RowDrag<K> = Func<K, Option<Carry>>;

/// A row that lifts what `drag` gives, by the pointer or by the keyboard while the focus is in
/// it; with no `drag`, the row alone. `dragged` is whether the press under way dragged, so its
/// release is no click.
#[component]
pub(crate) fn DraggedRow<K>(
    row_key: K,
    drag: Option<RowDrag<K>>,
    dragged: StoredCell<bool>,
    children: NodeId,
) -> NodeId
where
    K: Clone + 'static,
{
    let Some(drag) = drag else {
        return children;
    };
    let lift = move |press: PointerPress| {
        dragged.set(press.pointer != PointerId::Keyboard);
        drag.call(row_key.clone())
    };
    let press = crate::Press::new().on_press(move |_: PointerPress| dragged.set(false));
    let source = DragSource::new(Func::new(lift))
        .drag(crate::Drag::new().press(press))
        .build();
    view! {
        <Interactive
            @node_ref={&source.node()}
            presses={source.presses()}
            takes={source.takes_none()}
            every_sample={source.every_sample()}
            on_pointer={source.on_pointer()}
        >
            <CarryFace carried={source}>{children}</CarryFace>
        </Interactive>
    }
}
