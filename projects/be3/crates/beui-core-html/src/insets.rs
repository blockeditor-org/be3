//! The insets the page's frames take (`beui_types::insets`), worked out over its elements. A
//! frame that takes them is made by `document::create_reaching`: it pulls itself past its slot
//! by what it takes.

use std::cell::{Cell, RefCell};
use std::hash::{Hash, Hasher};
use std::rc::{Rc, Weak};

use be_lib_stable_hash::HashMap;
use beui_html::Node;
use beui_reactive::{Get, ReadSignal, Set, Signal, create_signal, on_cleanup};
use beui_tree::callback::Callback;
use beui_types::insets::{FrameInsets, InsetTree, Offers, pass_along, pass_to_cells};
use beui_types::{Direction, InsetSides, Sides};

use crate::document::{Shared, element, shared_of, slot_holds};
use crate::node::NodeId;

/// What a node does with the insets it is offered.
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Role {
    /// Passes none.
    #[default]
    Stops,
    /// Shows elsewhere, as an overlay does: a list passes it by.
    Apart,
    /// Passes all of them to each child.
    Passes,
    Frame(FrameInsets),
    List(Direction),
    /// A list's rows, scrolled to: only the cross direction's reach them.
    Rows(Direction),
    /// A grid of this many columns.
    Grid(usize),
}

struct Taker {
    frame: NodeId,
    takes: Cell<InsetSides>,
    taken: Signal<Sides>,
    heard: Callback<Sides>,
}

thread_local! {
    static TAKERS: RefCell<Vec<Weak<Taker>>> = RefCell::default();
    static CHANGED: Cell<bool> = const { Cell::new(false) };
}

/// Has `frame` take the insets it is offered on the sides `takes` last named. `heard` hears how
/// much, which the signal holds too.
pub fn take(frame: NodeId, heard: Callback<Sides>) -> (ReadSignal<Sides>, impl Fn(InsetSides)) {
    let taker = Rc::new(Taker {
        frame,
        takes: Cell::default(),
        taken: create_signal(Sides::ZERO),
        heard,
    });
    TAKERS.with(|takers| takers.borrow_mut().push(Rc::downgrade(&taker)));
    let held = Rc::clone(&taker);
    on_cleanup(move || drop(held));
    let taken = taker.taken.read_only();
    let taker = Rc::downgrade(&taker);
    let set = move |takes| {
        if let Some(taker) = taker.upgrade() {
            taker.takes.set(takes);
            changed();
        }
    };
    (taken, set)
}

/// Something insets are worked out from changed: the next layout works them out again.
pub(crate) fn changed() {
    let taken = TAKERS.with(|takers| !takers.borrow().is_empty());
    if taken && !CHANGED.with(|changed| changed.replace(true)) {
        crate::frame::request_frame();
    }
}

/// Works out what each frame takes, and says whether any changed.
pub(crate) fn work_out() -> bool {
    if !CHANGED.with(|changed| changed.replace(false)) {
        return false;
    }
    let takers: Vec<Rc<Taker>> = TAKERS.with(|takers| {
        let mut takers = takers.borrow_mut();
        takers.retain(|taker| taker.strong_count() > 0);
        takers.iter().filter_map(Weak::upgrade).collect()
    });
    let page = Page::default();
    let mut offers = Offers::default();
    let mut moved = Vec::new();
    for taker in takers {
        let Some(element) = element(taker.frame) else {
            continue;
        };
        let taken = taker.takes.get().of(offers.offered(&page, At(element)));
        if taker.taken.get_untracked() != taken {
            moved.push((taker, taken));
        }
    }
    for (taker, taken) in &moved {
        taker.taken.set(*taken);
        taker.heard.call(*taken);
    }
    !moved.is_empty()
}

/// Works insets out until nothing hearing of them changes any.
pub(crate) fn settle() {
    for _ in 0..crate::frame::LAYOUTS_PER_FRAME {
        if !work_out() {
            return;
        }
        beui_reactive::flush();
    }
}

/// An element, by identity.
#[derive(Clone)]
struct At(Node);

impl PartialEq for At {
    fn eq(&self, other: &Self) -> bool {
        self.0.key() == other.0.key()
    }
}

impl Eq for At {}

impl Hash for At {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.key().hash(state);
    }
}

/// The page's elements, with which of them show something where they are placed, of those asked
/// about in this working out.
#[derive(Default)]
struct Page {
    shown: RefCell<HashMap<At, bool>>,
}

impl InsetTree for Page {
    type Node = At;

    fn parent(&self, node: &At) -> Option<At> {
        node.0.parent().map(At)
    }

    fn pass(&self, parent: &At, offered: Sides, offer: &mut dyn FnMut(At, Sides)) {
        let children = parent.0.children().into_iter().map(At);
        let Some(shared) = shared_of(&parent.0) else {
            // What is no node's own may be a slot.
            if slot_holds(&parent.0).is_some() {
                children.for_each(|child| offer(child, offered));
            }
            return;
        };
        match shared.borrow().insets {
            Role::Stops | Role::Apart => {}
            Role::Passes => children.for_each(|child| offer(child, offered)),
            Role::Frame(insets) => {
                let passed = insets.passed(offered);
                children.for_each(|child| offer(child, passed));
            }
            Role::List(direction) => {
                let shown = |child: At| {
                    let shows = self.shows(&child.0);
                    (child, shows)
                };
                pass_along(direction, offered, children.map(shown), offer);
            }
            Role::Rows(direction) => {
                let across = InsetSides::across(direction);
                children.for_each(|child| offer(child, across.of(offered)));
            }
            Role::Grid(columns) => {
                let spanned = |child: At| {
                    let span = placed(&child.0, |shared| shared.span).unwrap_or(1);
                    (child, span)
                };
                pass_to_cells(columns, offered, children.map(spanned), offer);
            }
        }
    }
}

impl Page {
    /// Whether anything is shown where `element` is placed, as nothing is of an overlay or of what
    /// holds only overlays.
    fn shows(&self, element: &Node) -> bool {
        let at = At(element.clone());
        if let Some(known) = self.shown.borrow().get(&at) {
            return *known;
        }
        let shows = self.works_out_shows(element);
        self.shown.borrow_mut().insert(at, shows);
        shows
    }

    fn works_out_shows(&self, element: &Node) -> bool {
        let any_child = || element.children().iter().any(|child| self.shows(child));
        let Some(shared) = shared_of(element) else {
            return slot_holds(element).is_none() || any_child();
        };
        let shared = shared.borrow();
        match shared.insets {
            _ if shared.collapsed() => false,
            Role::Apart => false,
            Role::Passes | Role::List(_) => any_child(),
            _ => true,
        }
    }
}

/// Reads the node that `element` stands for in its parent, by its own element or by its slot.
fn placed<R>(element: &Node, read: impl FnOnce(&Shared) -> R) -> Option<R> {
    let shared = shared_of(element).or_else(|| slot_holds(element))?;
    let shared = shared.borrow();
    Some(read(&shared))
}
