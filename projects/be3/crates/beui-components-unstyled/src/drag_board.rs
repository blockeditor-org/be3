use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use be_lib_stable_hash::HashMap;
use beui_view::drag::{CarriedClip, CarryId, DragFrame};
use beui_view::drag::{DragPoint, Driver, EdgeScroller, Order, Space};
use beui_view::reactive::{
    Get, NodeId, NodeRef, OwnedSignal, OwnedTrigger, on_cleanup, tree_local,
};

mod sites;
use beui_view::types::input::PointerId;
use beui_view::types::{Rect, Vec2, WindowId};
pub(crate) use sites::{Erased, Site};

/// The drag board of the current tree: the carries held (one per pointer), the drop sites
/// they choose among, and the scrollers they scroll at an edge. Each core says where its
/// nodes are (`Space`) and drives the board with pointer points (`Driver`).
pub fn drag_board() -> Rc<Board> {
    tree_local(|| {
        let board = Rc::new(Board::new(beui_view::drag::space()));
        beui_view::drag::drive(Rc::clone(&board) as Rc<dyn Driver>);
        board
    })
}

/// A reader of one payload's carry: whether a payload is its own, and what wakes it.
struct Watch {
    matches: Box<dyn Fn(&dyn std::any::Any) -> bool>,
    woken: OwnedTrigger,
}

type Watches = Rc<RefCell<HashMap<TypeId, HashMap<u64, Watch>>>>;

/// The scroller a carry is scrolling: its id, how deep into its band, how to tell it, and
/// the pointer whose carry scrolls it (only that one moves or stops it).
type Scrolling = (u64, Vec2, Rc<dyn Fn(Option<Vec2>)>, PointerId);

/// A carry that can leave this program (`Carry::leaves_as`), as `Board::on_leave` hears it: what
/// it is outside, where it was lifted and its item's rect there, and where its pointer is now.
pub struct Leaving {
    pub id: CarryId,
    pub clip: Rc<CarriedClip>,
    pub lifted: DragPoint,
    pub home: Rect,
    pub at: DragPoint,
}

type OnLeave = Rc<dyn Fn(Leaving) -> bool>;

/// A list whose rows are carried from one to another.
struct List {
    id: u64,
    /// The node its rows are in.
    area: NodeRef,
    accepts: sites::Accepts,
}

pub struct Board {
    space: Rc<dyn Space>,
    orders: RefCell<HashMap<NodeId, (Vec<usize>, WindowId)>>,
    outside: Cell<bool>,
    scrollers: RefCell<Vec<EdgeScroller>>,
    scrolling: RefCell<Option<Scrolling>>,
    next: Cell<u64>,
    sites: RefCell<Vec<Site>>,
    lists: RefCell<Vec<List>>,
    /// The lists under the point being placed, found once for all that ask of it.
    under: RefCell<Option<(DragPoint, Vec<NodeRef>)>>,
    /// The carries held, one per pointer, in the order they were lifted.
    placing: RefCell<Vec<sites::Placing>>,
    /// The item a lift is lifting, while the sites give their places for it.
    lifting: Cell<Option<Rect>>,
    /// Each carry's payload, by the id its lift returned. It is no signal: readers track
    /// `watches` or `kinds`, so a lift wakes only the readers of its own payload.
    lifted: RefCell<Vec<(CarryId, Erased)>>,
    /// Each reader of one payload's carry (`carries`, `frame_of`), by the payload's type and
    /// an id of its own: a lift or put-down wakes only those whose payload equals its own.
    watches: Watches,
    next_watch: Cell<u64>,
    leave: RefCell<Option<OnLeave>>,
    /// Readers of every carried payload of a type (`carried`), by the type.
    kinds: RefCell<HashMap<TypeId, OwnedTrigger>>,
    /// The frame each carry shows.
    shown: OwnedSignal<Vec<(CarryId, DragFrame)>>,
    /// What the last carry said for a screen reader, and which carry said it.
    said: OwnedSignal<Option<(CarryId, String)>>,
}

impl Board {
    pub(crate) fn new(space: Rc<dyn Space>) -> Self {
        Self {
            space,
            orders: RefCell::default(),
            outside: Cell::default(),
            scrollers: RefCell::default(),
            scrolling: RefCell::default(),
            next: Cell::default(),
            sites: RefCell::default(),
            lists: RefCell::default(),
            under: RefCell::default(),
            placing: RefCell::default(),
            lifting: Cell::default(),
            lifted: RefCell::default(),
            watches: Rc::default(),
            next_watch: Cell::default(),
            leave: RefCell::default(),
            kinds: RefCell::default(),
            shown: OwnedSignal::new(Vec::new()),
            said: OwnedSignal::new(None),
        }
    }

    /// Notes the paint order and window of every node a carry's places and the scrollers
    /// are relative to, as the core knows them now.
    fn note_order(&self, order: Order) {
        if !self.carrying() {
            return;
        }
        let nodes: Vec<NodeId> = self
            .scrollers
            .borrow()
            .iter()
            .map(|scroller| scroller.node)
            .chain(self.placing_nodes())
            .filter_map(|node| node.try_get())
            .collect();
        *self.orders.borrow_mut() = nodes.into_iter().map(|node| (node, order(node))).collect();
    }

    fn window(&self, node: NodeId) -> WindowId {
        self.known_window(node).unwrap_or(WindowId::MAIN)
    }

    /// The window `node` was in at the last point the core tracked, if it was noted, else
    /// the one the core puts it in now (at a lift, before any point was tracked).
    fn known_window(&self, node: NodeId) -> Option<WindowId> {
        let noted = self.orders.borrow().get(&node).map(|(_, window)| *window);
        noted.or_else(|| self.space.window(node))
    }

    fn painted(&self, node: NodeId) -> Option<Vec<usize>> {
        self.orders
            .borrow()
            .get(&node)
            .map(|(order, _)| order.clone())
    }

    /// Counts the list with its rows in `area`, which takes the payloads it `accepts`, among those
    /// whose rows are carried from one to another, for as long as the current scope lives.
    pub(crate) fn add_list(self: &Rc<Self>, area: NodeRef, accepts: sites::Accepts) {
        let id = self.next.get();
        self.next.set(id + 1);
        self.lists.borrow_mut().push(List { id, area, accepts });
        let board = Rc::clone(self);
        on_cleanup(move || board.lists.borrow_mut().retain(|list| list.id != id));
    }

    /// Whether `point` is over a list and not over the one in `area`, whose places near by are not
    /// what the pointer is at.
    pub(crate) fn over_another_list(&self, area: NodeRef, point: DragPoint) -> bool {
        let mut under = self.under.borrow_mut();
        let (_, under) = match &mut *under {
            Some(found) if found.0 == point => found,
            found => found.insert((point, self.lists_under(point))),
        };
        !under.is_empty() && !under.contains(&area)
    }

    fn lists_under(&self, point: DragPoint) -> Vec<NodeRef> {
        let lists = self.lists.borrow();
        let lists = lists.iter().map(|list| list.area);
        lists.filter(|area| self.shows_at(*area, point)).collect()
    }

    fn shows_at(&self, area: NodeRef, point: DragPoint) -> bool {
        area.try_get().is_some_and(|area| {
            let shown = self.space.visible(area);
            self.window(area) == point.window
                && shown.is_some_and(|shown| shown.contains(point.pos))
        })
    }

    /// Whether `point` is over a list that takes `payload`.
    fn over_list_taking(&self, payload: &dyn Any, point: DragPoint) -> bool {
        let lists = self.lists.borrow();
        let mut takes = lists.iter().filter(|list| (list.accepts)(payload));
        takes.any(|list| self.shows_at(list.area, point))
    }

    /// Whether anything is carried.
    pub fn carrying(&self) -> bool {
        self.placing()
    }

    /// Offers each carry a pointer holds that can leave this program to `leave` as it moves,
    /// which answers whether it carries it from there on: then `PointerId::Relayed`'s points and
    /// release are what move it and put it down here, not the pointer that lifted it. While it is
    /// away its points are in `WindowId::NOWHERE`, and it is drawn out there
    /// (`DragFrame::drawn_elsewhere`).
    pub fn on_leave(&self, leave: impl Fn(Leaving) -> bool + 'static) {
        *self.leave.borrow_mut() = Some(Rc::new(leave));
    }

    pub fn set_outside(&self, outside: bool) {
        self.outside.set(outside);
    }

    /// Puts down every carry, dropping nothing: Escape, or a site whose own gesture ended
    /// under the carry (a canvas whose move an undo took back). Whether anything was.
    pub fn cancel(&self) -> bool {
        self.put_down_all()
    }

    /// Chooses again where each pointer last was: what is under it moved (a scroll, a
    /// canvas's camera), though the pointer did not. A keyboard carry a step left on a
    /// labelled place is aimed at that place again, wherever it moved to.
    pub fn retrack(&self) {
        for again in self.placing_again() {
            self.place(again, false);
        }
    }

    pub fn register_scroller(&self, mut scroller: EdgeScroller) -> u64 {
        let id = self.next.get();
        self.next.set(id + 1);
        scroller.id = id;
        self.scrollers.borrow_mut().push(scroller);
        id
    }

    pub fn unregister_scroller(&self, id: u64) {
        self.scrollers
            .borrow_mut()
            .retain(|scroller| scroller.id != id);
        let stopped = self
            .scrolling
            .borrow()
            .as_ref()
            .is_some_and(|(scrolling, ..)| *scrolling == id);
        if stopped {
            self.scrolling.borrow_mut().take();
        }
    }

    /// Scrolls the innermost scroller whose edge band holds `point`, for the carry of its
    /// pointer, unless that carry does not scroll there or another pointer's carry is scrolling.
    fn edge_scroll(&self, point: DragPoint) {
        if !self.carrying() || self.outside.get() || !self.placing_scrolls(point) {
            self.stop_edge_of(point.pointer);
            return;
        }
        let scrolling = self
            .scrolling
            .borrow()
            .as_ref()
            .map(|(.., pointer)| *pointer);
        if scrolling.is_some_and(|other| other != point.pointer && self.carried_by(other)) {
            return;
        }
        let found = self
            .scrollers
            .borrow()
            .iter()
            .filter_map(|scroller| {
                let node = scroller.node.try_get()?;
                if self.window(node) != point.window {
                    return None;
                }
                let rect = self.space.visible(node)?;
                if !rect.contains_half_open(point.pos) {
                    return None;
                }
                let depth = scroller.depth(rect, point.pos)?;
                Some((
                    (self.painted(node), Smaller(rect.width() * rect.height())),
                    (scroller.id, depth, Rc::clone(&scroller.scroll)),
                ))
            })
            .max_by(|(order, _), (other, _)| order.cmp(other))
            .map(|(_, found)| found);
        let previous = self
            .scrolling
            .borrow()
            .as_ref()
            .map(|(id, depth, ..)| (*id, *depth));
        match (previous, found) {
            (Some((was, depth)), Some((id, now, scroll))) if was == id => {
                if depth != now {
                    *self.scrolling.borrow_mut() =
                        Some((id, now, Rc::clone(&scroll), point.pointer));
                    scroll(Some(now));
                }
            }
            (_, Some((id, depth, scroll))) => {
                self.stop_edge();
                *self.scrolling.borrow_mut() = Some((id, depth, Rc::clone(&scroll), point.pointer));
                scroll(Some(depth));
            }
            (_, None) => self.stop_edge(),
        }
    }

    /// Stops the edge scrolling `pointer`'s carry is doing, if any.
    pub(crate) fn stop_edge_of(&self, pointer: PointerId) {
        let ours = self
            .scrolling
            .borrow()
            .as_ref()
            .is_some_and(|(.., scrolling)| *scrolling == pointer);
        if ours {
            self.stop_edge();
        }
    }

    pub fn stop_edge(&self) {
        let stopped = self.scrolling.borrow_mut().take();
        if let Some((_, _, scroll, _)) = stopped {
            scroll(None);
        }
    }
}

struct Smaller(f32);

impl PartialEq for Smaller {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Smaller {}

impl PartialOrd for Smaller {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Smaller {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.0.total_cmp(&self.0)
    }
}

impl Driver for Board {
    fn carrying(&self) -> bool {
        Board::carrying(self)
    }

    fn set_outside(&self, outside: bool) {
        Board::set_outside(self, outside);
    }

    fn track(&self, point: DragPoint, order: Order) {
        if self.carried_by(point.pointer) {
            self.note_order(order);
            if self.leaves(point) {
                self.stop_edge_of(point.pointer);
                let away = point.in_window(WindowId::NOWHERE);
                self.place(away.by(PointerId::Relayed), false);
                return;
            }
            match self.place(point, false) {
                Some(read) => self.edge_scroll(read),
                None => self.stop_edge_of(point.pointer),
            }
        }
    }

    fn release(&self, pointer: PointerId, cancelled: bool, _order: Order) {
        let end = match cancelled {
            true => sites::End::PutDown,
            false => sites::End::Dropped,
        };
        self.end(pointer, end);
    }

    fn cancel(&self) -> bool {
        Board::cancel(self)
    }

    fn forget(&self) {
        // Dropped once the board is free again: what a payload's drop does may ask it.
        drop((self.placing.take(), self.lifted.take()));
    }

    fn stop_edge(&self) {
        Board::stop_edge(self);
    }

    fn lifts(&self, pointer: PointerId) -> bool {
        Board::lifts(self, pointer)
    }

    fn lift(&self, carry: beui_view::drag::Carry, point: DragPoint) -> Option<CarryId> {
        Board::lift(self, carry, point)
    }

    fn put_down(&self, carry: CarryId) {
        let pointer = self
            .placing
            .borrow()
            .iter()
            .find(|placing| placing.id == carry)
            .map(|placing| placing.pointer);
        if let Some(pointer) = pointer {
            self.end(pointer, sites::End::PutDown);
        }
    }

    fn holds(&self, carry: CarryId) -> bool {
        self.lifted.borrow().iter().any(|(id, _)| *id == carry)
    }

    fn frame(&self, carry: CarryId) -> Option<DragFrame> {
        self.frame_by(carry)
    }

    fn step(&self, toward: beui_view::types::Vec2, past: bool) -> bool {
        Board::step(self, toward, past)
    }

    fn retrack(&self) {
        Board::retrack(self);
    }

    fn said(&self) -> Option<(CarryId, String)> {
        self.said.get()
    }
}

#[cfg(test)]
mod tests;
