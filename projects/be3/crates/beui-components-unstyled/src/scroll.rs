use crate::registered::{Placed, Registered};
use be_lib_stable_hash::HashMap;
use beui_view::types::InertBelow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use accesskit::{Action, Node, Role};

use super::fling::Fling;
use super::watched::Watched;
use crate::drag_board::drag_board;
use crate::gestures::{self, AUTOSCROLL_DEAD_ZONE};
use crate::settle::{Settle, use_settle};
use crate::wheel_latch::WheelLatch;
use be_lib_motion::rubber_band::MINIMUM_VELOCITY;
use beui_view::components::overlay::Overlay;
use beui_view::drag::EdgeScroller;
use beui_view::escape::beui_html::{
    Event as HtmlEvent, Node as HtmlNode, attr, elements as html, on,
};
use beui_view::escape::html_escape;
use beui_view::layers;
use beui_view::primitives::*;
use beui_view::reactive::KeyAt;
use beui_view::reactive::NodeId;
use beui_view::reactive::OverlayAnchor;
use beui_view::reactive::*;
use beui_view::types::KeyPhase;
use beui_view::types::Placement;
use beui_view::types::Pos2;
use beui_view::types::insets::{CLEAR_LEFT, CLEAR_TOP};
use beui_view::types::{Area, Claim};
use beui_view::types::{
    AutoscrollGesture, CursorIcon, DragGesture, Key, KeyPress, PointerPress, ScrollGesture, Vec2,
    WheelInput,
};
use beui_view::types::{Direction, FingerClaim, ScrollPosition, Sides};
use beui_view::{CORE, Core};

const STEP: f32 = 40.0;
const EDGE_SLACK: f32 = 0.5;
/// How near a snap stop, and how slow, a scroll settling on it simply stops there.
const SNAP_SLACK: f32 = 0.5;
const END_SLACK: f32 = 1.0;
const AUTOSCROLL_GAIN: f32 = 6.0;
const AUTOSCROLL_ACCELERATION: f32 = 0.02;

/// How fast, in points a second, a finger let go is a flick, rather than one that put what it
/// drags down: slower than any swipe.
const FLICK_VELOCITY: f32 = 125.0;
/// How far it dragged by then, in points: a slip of the finger is no flick.
const FLICK_DISTANCE: f32 = 40.0;
/// How finely a fling is followed to where it has brought a pull back, in seconds.
const OVER_STEP: f32 = 1.0 / 240.0;

/// What a `Scroll` tells its face.
#[derive(Clone, Copy)]
pub struct ScrollHandle {
    pub position: Memo<ScrollPosition>,
    pub direction: Prop<Direction>,
    /// Whether the scroll itself holds the keyboard, for its focus ring.
    pub focused: ReadSignal<bool>,
}

/// What the parts of one `Scroll` share, found through context.
#[derive(Clone, Copy)]
pub(crate) struct ScrollRoot {
    motion: Stored<Motion>,
    reported: Signal<Option<ScrollPosition>>,
    pub(crate) position: Memo<ScrollPosition>,
    pub(crate) direction: Prop<Direction>,
    offset: Prop<f32>,
    fit: bool,
    follow_end: Prop<bool>,
    pub(crate) bar_from: Prop<f32>,
    on_change: Callback<ScrollPosition>,
    /// Whether it is the browser's own scroll (the HTML core's, without stops).
    pub(crate) browser: bool,
    focused: Signal<bool>,
    /// Where an autoscroll that is running started.
    origin: Signal<Option<Pos2>>,
    /// The bar, once one is placed.
    pub(crate) bar: Registered<NodeRef>,
    /// How far past an end it is pulled.
    pub(crate) pull: Memo<f32>,
    /// Whether a mouse is over the edge the bar lies along.
    pub(crate) near: Signal<bool>,
    wheel: StoredCell<Callback<WheelInput, bool>>,
}

impl ScrollRoot {
    pub(crate) fn of(part: &str) -> Self {
        use_context::<Self>().unwrap_or_else(|| panic!("a `{part}` is placed in a `Scroll`"))
    }

    /// Where it was last laid out, `None` until it is.
    pub(crate) fn reported(&self) -> ReadSignal<Option<ScrollPosition>> {
        self.reported.read_only()
    }

    /// Moves what is shown to `offset`, as the bar does, stopping whatever motion it had.
    pub(crate) fn scroll_to(&self, offset: f32) {
        let motion = self.motion.value();
        motion.momentum.borrow_mut().rest();
        motion.publish(offset);
    }

    /// The scroll's own wheel, for what lies over it: a wheel over the bar scrolls what it is
    /// the bar of.
    pub(crate) fn wheel(&self, input: WheelInput) -> bool {
        self.wheel.get().call(input)
    }

    fn near_bar(&self, press: PointerPress) -> bool {
        let across = self.direction.get_untracked().across();
        let bar = untrack(|| self.bar.last()).and_then(|bar| bar.try_get());
        !press.touch
            && self.position.get_untracked().max_offset() > self.bar_from.get_untracked().max(0.0)
            && bar
                .and_then(|bar| measure(bar).get_untracked())
                .is_some_and(|bar| {
                    across.main(press.size) - across.main(press.local.to_vec2())
                        <= across.main(bar.size())
                })
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
struct Watch {
    held: bool,
    coasting: bool,
    moving: bool,
    pull: f32,
    let_go: Option<f32>,
}

struct Momentum {
    /// How far past an end it was pulled, in points: before the start negative.
    pull: f32,
    /// The speed the pull was let go at, once it is the face's to bring back.
    let_go: Option<f32>,
    /// Whether a finger or a drag holds it.
    held: bool,
    dragging: bool,
    /// How far the drag that holds it moved.
    dragged: f32,
    velocity: f32,
    fling: Option<Fling>,
    autoscroll: f32,
    /// The offsets a fling and a release settle on; none settles anywhere.
    snaps: Vec<f32>,
    /// The snap stop being settled on.
    snap: Option<f32>,
    /// A stop a coast chose on its own, to tell `on_snap`.
    reached: Option<f32>,
    /// How low a coast goes: a wheel past the last stop scrolls only what lies past it.
    floor: Option<f32>,
    /// Whether a finger threw it, whose speed goes on into the scrolls around it.
    thrown: bool,
    /// Whether the stop it settles on was asked for (`ScrollApi::settle_to`) rather than
    /// chosen by a release: that motion takes no press, so what is under it can be pressed.
    asked: bool,
}

impl Momentum {
    fn new() -> Self {
        Self {
            pull: 0.0,
            let_go: None,
            held: false,
            dragging: false,
            dragged: 0.0,
            velocity: 0.0,
            fling: None,
            autoscroll: 0.0,
            snaps: Vec::new(),
            snap: None,
            reached: None,
            floor: None,
            thrown: false,
            asked: false,
        }
    }

    fn moving(&self) -> bool {
        self.pull != 0.0 || self.runs()
    }

    /// Whether the scroll moves it itself, rather than a finger or what brings its pull back.
    fn runs(&self) -> bool {
        self.velocity != 0.0
            || self.fling.is_some()
            || self.snap.is_some()
            || self.autoscroll != 0.0
    }

    fn flinging(&self) -> bool {
        self.fling.is_some() && self.pull == 0.0 && !self.held
    }

    /// What effects watch of it: whether it coasts, and whether it moves at all.
    fn watched(&self) -> Watch {
        Watch {
            held: self.held,
            coasting: self.coasting(),
            moving: self.moving(),
            pull: self.pull,
            let_go: self.let_go,
        }
    }

    fn coasting(&self) -> bool {
        (self.fling.is_some() || (self.snap.is_some() && !self.asked) || self.pull != 0.0)
            && !self.held
    }

    /// The snap stop nearest where a coast from `offset` at the current velocity would come to
    /// rest, within the scroll's reach. Past the last stop there is none: it coasts freely, and
    /// one coming back to the last stop settles there.
    fn aim(&self, offset: f32, max_offset: f32) -> Option<f32> {
        let carried = Fling::new(self.velocity).map_or(0.0, |fling| fling.distance());
        let landing = offset + carried;
        let last = self.snaps.last()?.clamp(0.0, max_offset);
        if offset > last + SNAP_SLACK {
            return None;
        }
        if landing > last + SNAP_SLACK {
            // Past the last stop it moves freely (a sheet's content, past its top stop), but a
            // coast from short of it stops there: a flick up raises a sheet, not its content.
            return (offset < last - SNAP_SLACK).then_some(last);
        }
        self.snaps
            .iter()
            .map(|stop| stop.clamp(0.0, max_offset))
            .min_by(|a, b| (a - landing).abs().total_cmp(&(b - landing).abs()))
    }

    /// The next stop from `offset` the way `forwards` says, while `offset` is within the stops'
    /// reach (at or short of the last).
    fn next_stop(&self, offset: f32, forwards: bool, max_offset: f32) -> Option<f32> {
        let mut stops = self.snaps.iter().map(|stop| stop.clamp(0.0, max_offset));
        let last = self.snaps.last()?.clamp(0.0, max_offset);
        if offset > last + SNAP_SLACK {
            return None;
        }
        match forwards {
            true => stops.find(|stop| *stop > offset + SNAP_SLACK),
            false => stops.rev().find(|stop| *stop < offset - SNAP_SLACK),
        }
    }

    fn stop_fling(&mut self) {
        if self.flinging() {
            self.fling = None;
            self.velocity = 0.0;
        }
    }

    fn rest(&mut self) {
        self.pull = 0.0;
        self.let_go = None;
        self.held = false;
        self.velocity = 0.0;
        self.fling = None;
        self.snap = None;
        self.asked = false;
        self.floor = None;
        self.thrown = false;
        self.autoscroll = 0.0;
    }

    fn grab(&mut self) {
        self.held = true;
        self.dragged = 0.0;
        self.let_go = None;
        self.velocity = 0.0;
        self.fling = None;
        self.snap = None;
        self.asked = false;
    }

    fn release(&mut self, velocity: f32, position: &ScrollPosition) {
        self.held = false;
        self.asked = false;
        self.velocity = velocity;
        if self.pull == 0.0 {
            self.coast(position);
            self.flick(position);
            return;
        }
        // Thrown back in hard enough to pass the end, it flings through it and on; else what
        // was pulled is the face's to bring back.
        self.fling = Fling::new(velocity).filter(|fling| {
            velocity * self.pull < 0.0 && fling.distance().abs() >= self.pull.abs()
        });
        if self.fling.is_none() {
            self.let_go();
        }
    }

    /// Let go at a flick's speed, it goes on to the next stop that way, however far: it never comes
    /// back against the finger.
    fn flick(&mut self, position: &ScrollPosition) {
        let comes_back = self
            .snap
            .is_some_and(|stop| (stop - position.offset) * self.velocity <= 0.0);
        if comes_back
            && self.velocity.abs() >= FLICK_VELOCITY
            && self.dragged.abs() >= FLICK_DISTANCE
        {
            let forwards = self.velocity > 0.0;
            let next = self.next_stop(position.offset, forwards, position.max_offset());
            self.snap = next.or(self.snap);
        }
    }

    /// Leaves the pull to the face, at the speed it has: the scroll itself does nothing until
    /// it is back.
    fn let_go(&mut self) {
        self.let_go = Some(std::mem::take(&mut self.velocity));
        self.fling = None;
    }

    /// Coasts on from `position`: towards the snap stop the coast would land nearest, given
    /// stops, or else in a fling.
    fn coast(&mut self, position: &ScrollPosition) {
        if let Some(stop) = self.aim(position.offset, position.max_offset()) {
            self.fling = None;
            self.snap = Some(stop);
            return;
        }
        self.fling = (self.velocity.abs() >= MINIMUM_VELOCITY)
            .then(|| Fling::new(self.velocity))
            .flatten();
        self.velocity = self.fling.map_or(0.0, |fling| fling.velocity());
    }

    /// Moves it on by `elapsed` seconds. A fling that reaches an end leaves how far it went past
    /// that, with the speed it still has.
    fn animate(
        &mut self,
        position: &mut ScrollPosition,
        elapsed: f32,
        settle: Settle,
    ) -> Option<f32> {
        if elapsed <= 0.0 {
            return None;
        }
        if self.autoscroll != 0.0 {
            let raw = position.offset + self.autoscroll * elapsed;
            position.offset = raw.clamp(0.0, position.max_offset());
            if raw != position.offset {
                self.autoscroll = 0.0;
            }
            return None;
        }
        if let Some(stop) = self.snap {
            // Within what it can reach now: content still being measured moves it.
            let stop = stop.clamp(0.0, position.max_offset());
            let mut distance = position.offset - stop;
            settle.land(&mut distance, &mut self.velocity, elapsed);
            if distance.abs() < SNAP_SLACK && self.velocity.abs() < MINIMUM_VELOCITY {
                distance = 0.0;
                self.velocity = 0.0;
            }
            position.offset = stop + distance;
            if distance == 0.0 && self.velocity == 0.0 {
                self.snap = None;
            }
            return None;
        }
        let Some(fling) = &mut self.fling else {
            self.velocity = 0.0;
            return None;
        };
        let from = position.offset;
        let pulled = std::mem::take(&mut self.pull);
        let raw = position.offset + pulled + fling.advance(elapsed);
        self.velocity = fling.velocity();
        if fling.done() {
            self.fling = None;
        }
        // A free coast coming back to the last stop settles there, dipping below it with the speed
        // it has left, or, held to its floor (a wheel's), stops.
        if let Some(last) = self
            .snaps
            .last()
            .map(|last| last.clamp(0.0, position.max_offset()))
            && from > last
            && raw <= last
        {
            position.offset = last;
            self.fling = None;
            if self.floor.is_some() {
                self.velocity = 0.0;
                return None;
            }
            self.snap = Some(last);
            self.reached = self.snap;
            return None;
        }
        position.offset = raw.clamp(0.0, position.max_offset());
        let past = raw - position.offset;
        if past == 0.0 {
            if pulled != 0.0 {
                self.coast(position);
                self.reached = self.snap;
            }
            return None;
        }
        if past * pulled > 0.0 && past * self.velocity < 0.0 {
            // Still on its way back in.
            self.pull = past;
            return None;
        }
        self.fling = None;
        Some(past)
    }
}

const EDGE_GAIN: f32 = 3.0;
const BACK_SLACK: f32 = 0.5;

/// A browser scroll's content box, as long as what it holds along the scroll and at least
/// as long as the scroll, clips what is painted past it: a lifted or gliding item's
/// translation would otherwise add to what the browser lets the scroll reach.
fn content_clip(direction: Direction) -> String {
    let (length, least) = match direction {
        Direction::Vertical => ("height", "min-height"),
        Direction::Horizontal => ("width", "min-width"),
    };
    format!(
        "display: grid; grid-template: minmax(0, 1fr) / minmax(0, 1fr); \
         {length}: max-content; {least}: 100%; overflow: clip"
    )
}

fn edge_scroll(
    node: NodeRef,
    direction: Prop<Direction>,
    position: impl Fn() -> Option<ScrollPosition> + 'static,
    scroll: impl Fn(Option<f32>) + 'static,
) {
    let board = drag_board();
    let edge = board.register_scroller(EdgeScroller {
        id: 0,
        node,
        edges: Rc::new(move || {
            let along = position().map_or([None; 2], |position| {
                let (start, end) = position.covered;
                [
                    (position.offset > 0.0).then_some(start),
                    (position.offset < position.max_offset()).then_some(end),
                ]
            });
            match direction.get_untracked() {
                Direction::Horizontal => [along, [None; 2]],
                Direction::Vertical => [[None; 2], along],
            }
        }),
        scroll: Rc::new(move |depth: Option<Vec2>| {
            scroll(
                depth
                    .map(|depth| direction.get_untracked().main(depth))
                    .map(|depth| (AUTOSCROLL_DEAD_ZONE + depth.abs() * EDGE_GAIN) * depth.signum()),
            );
        }),
    });
    on_cleanup(move || board.unregister_scroller(edge));
}

fn chaining(
    motion: Stored<Motion>,
    wheel: Callback<WheelInput, bool>,
) -> Callback<WheelInput, bool> {
    Callback::new(move |input: WheelInput| {
        // A wheel turned past the slop from the last lets the latch go, and is offered to what
        // is under the pointer first.
        if let WheelInput::Scroll(gesture) = &input
            && let Some(latch) = motion.value().latch
            && latch.held()
        {
            latch.moved(gesture.pos);
            if !latch.held() {
                return false;
            }
        }
        if let WheelInput::Scroll(gesture) = &input
            && motion.value().wheel_chains(gesture)
        {
            return false;
        }
        let taken = wheel.call(input);
        // A wheel that moves it, or fingers set down on a touchpad, latch the gesture to it; a
        // lift of the fingers keeps it latched a while longer.
        if taken
            && let WheelInput::Scroll(gesture) = input
            && let Some(latch) = motion.value().latch
            && (gesture.held
                || gesture.delta != Vec2::ZERO
                || gesture.fling != Vec2::ZERO
                || latch.held())
        {
            latch.latch(gesture.pos, gesture.held);
        }
        taken
    })
}

fn crosswise(
    direction: Prop<Direction>,
    wheel: Callback<WheelInput, bool>,
) -> Callback<WheelInput, bool> {
    Callback::new(move |input: WheelInput| match input {
        WheelInput::Scroll(gesture)
            if gesture.unclaimed
                && direction.get_untracked() == Direction::Horizontal
                && gesture.delta.x == 0.0
                && gesture.fling.x == 0.0 =>
        {
            wheel.call(WheelInput::Scroll(ScrollGesture {
                delta: Vec2::new(gesture.delta.y, 0.0),
                fling: Vec2::new(gesture.fling.y, 0.0),
                ..gesture
            }))
        }
        input => wheel.call(input),
    })
}

fn autoscroll_speed(distance: f32) -> f32 {
    let beyond = (distance.abs() - AUTOSCROLL_DEAD_ZONE).max(0.0);
    distance.signum() * (beyond * AUTOSCROLL_GAIN + beyond * beyond * AUTOSCROLL_ACCELERATION)
}

fn animates() -> bool {
    motion().animates()
}

/// To its end, and to an offset.
#[derive(Clone, Copy)]
struct BrowserMoves {
    end: Callback<()>,
    to: Callback<f32>,
}

/// The scrolls beui moves in this document, each by its `Offset`: how one finds those around it,
/// which are built after what they hold.
#[derive(Clone, Default)]
struct Scrolls(Rc<RefCell<HashMap<NodeId, Stored<Motion>>>>);

fn scrolls() -> Scrolls {
    tree_local(Scrolls::default)
}

struct Motion {
    node: Cell<Option<NodeId>>,
    /// How the browser's own scroll is moved, where it is that.
    browser: Cell<Option<BrowserMoves>>,
    reported: ReadSignal<Option<ScrollPosition>>,
    direction: Prop<Direction>,
    snaps: Prop<Vec<f32>>,
    keep_past_last_stop: bool,
    /// How it moves to a stop.
    settle: Settle,
    on_snap: Callback<f32>,
    /// A stop a release chose, told to `on_snap` once the momentum is let go.
    chosen: Cell<Option<f32>>,
    momentum: Watched<Momentum, Watch>,
    animation: Cell<Option<Animation>>,
    autoscrolling: Cell<Option<Timer>>,
    autoscrolled: Cell<Instant>,
    /// The wheel gesture latched to it, while one is (`None` for a browser's scroll, which
    /// latches its own).
    latch: Option<WheelLatch>,
    /// The [`ScrollOverscroll`] placed in it.
    overscroll: Placed,
    /// The offset it last drove the scroll to.
    driven: Cell<f32>,
    /// The scrolls that move as one with it, while a finger that began in it drags them.
    dragged: RefCell<Option<Joined>>,
}

/// How far one of the scrolls that move as one goes before the next takes over.
#[derive(Clone, Copy)]
enum Reach {
    LastStop,
    End,
}

/// The scrolls that move as one for a gesture that began in the first: it and those around it that
/// go its way, up to where an overlay begins.
struct Joined(Vec<Rc<Motion>>);

impl Joined {
    fn around(motion: Rc<Motion>) -> Self {
        let axis = motion.axis();
        let around = motion.node.get().map(|node| node.offsets_around());
        let scrolls = scrolls();
        let held = scrolls.0.borrow();
        let around = around.into_iter().flatten();
        let outer = around
            .filter_map(|node| held.get(&node)?.try_value())
            .filter(|outer| outer.axis() == axis);
        Self(std::iter::once(motion).chain(outer).collect())
    }

    /// Who moves for a finger going `forwards`, in turn. Forwards those short of their last stop
    /// are raised to it first, the outermost before the rest (a sheet, before what it holds); then,
    /// as always backwards, the innermost goes to its end and those around it after.
    fn turns(&self, forwards: bool) -> impl Iterator<Item = (&Rc<Motion>, Reach)> {
        let raised = self.0.iter().rev().filter(move |_| forwards);
        raised
            .map(|motion| (motion, Reach::LastStop))
            .chain(self.0.iter().map(|motion| (motion, Reach::End)))
    }

    fn first(&self, by: f32) -> Option<&Rc<Motion>> {
        let forwards = by > 0.0;
        self.turns(forwards)
            .find(|(motion, reach)| motion.room(forwards, *reach) > EDGE_SLACK)
            .map(|(motion, _)| motion)
    }

    /// The one that shows a pull past the end of them all: the outermost that can move at all.
    fn outermost(&self) -> Option<&Rc<Motion>> {
        self.0
            .iter()
            .rev()
            .find(|motion| motion.overscrolls() && motion.can_move())
    }

    /// Moves them `by` in all, for a finger. What a pull gives back comes before anything moves, and
    /// what is left once nothing can pulls the outermost.
    fn drag(&self, by: f32) {
        let mut left = self.unpulled(by);
        for (motion, reach) in self.turns(by > 0.0) {
            left -= motion.go(left, reach);
        }
        self.pull(left);
    }

    /// What is left of `by` with what is pulled taken in: a pull the other way is given back first,
    /// and one the same way is to go again, as there may be room for it by now (a list that loaded
    /// more).
    fn unpulled(&self, by: f32) -> f32 {
        self.0
            .iter()
            .fold(by, |left, motion| left - motion.unpull(left))
    }

    fn pull(&self, by: f32) {
        if by != 0.0
            && let Some(motion) = self.outermost()
        {
            motion.hold();
            motion.momentum.borrow_mut().pull += by;
        }
    }

    /// Lets go of those that are held at `velocity`: the one to move next that way goes on with it,
    /// and what is pulled goes back at it, handing on what is over.
    fn lift(&self, velocity: f32, finger: bool) {
        let next = match finger {
            true => self.first(velocity).filter(|_| velocity != 0.0),
            false => self.0.first(),
        };
        let mut held = self.0.iter().filter(|motion| motion.held());
        let taker = held
            .find(|motion| motion.pulled())
            .or(next.filter(|next| next.held()));
        // Asked while all are still held.
        let nudged = finger
            && taker.is_some_and(|taker| !taker.pulled() && self.barely_moved(taker, velocity));
        let mut handed = None;
        for motion in self.0.iter().filter(|motion| motion.held()) {
            let takes = taker.is_some_and(|taker| Rc::ptr_eq(taker, motion));
            // What is pulled goes back in only, unless it is also what moves next that way.
            let stays = takes && !next.is_some_and(|next| Rc::ptr_eq(next, motion));
            let over = motion.over(velocity);
            if takes && nudged {
                motion.let_go_nudged(velocity);
            } else {
                motion.let_go_at(if takes { velocity } else { 0.0 }, stays, finger);
            }
            if stays && finger && over.abs() >= MINIMUM_VELOCITY {
                handed = next.map(|next| (next, over));
            }
        }
        if let Some((next, over)) = handed
            && !next.nudge(over)
        {
            next.fling_on(over, 0.0);
        }
        if taker.is_none() && finger {
            self.hand_on(0, velocity, 0.0);
        }
        for motion in &self.0 {
            motion.report();
        }
    }

    /// Whether a finger that moved something in `motion` first then took it from its stop by less than
    /// a flick: its speed is that of the drag through the other.
    fn barely_moved(&self, motion: &Rc<Motion>, velocity: f32) -> bool {
        let mut inner = self.0.iter().take_while(|inner| !Rc::ptr_eq(inner, motion));
        inner.any(|inner| inner.dragged_by() != 0.0)
            && motion.dragged_by().abs() < FLICK_DISTANCE
            && motion.stands(velocity)
    }

    /// Hands a fling's `velocity`, `past` an end by as much, to the first from `from` on that can go
    /// on with it. One at a stop is only nudged, and comes back to that: a finger takes a sheet from
    /// its stop, and a fling through what it holds does not. Past the end of them all it pulls the
    /// outermost.
    fn hand_on(&self, from: usize, velocity: f32, past: f32) {
        if !animates() || velocity.abs() < MINIMUM_VELOCITY {
            return;
        }
        let forwards = velocity > 0.0;
        for motion in self.0.iter().skip(from) {
            if motion.nudge(velocity) {
                return;
            }
            if motion.room(forwards, Reach::End) > EDGE_SLACK {
                motion.fling_on(velocity, past);
                return;
            }
        }
        if let Some(motion) = self.outermost() {
            motion.bounce(velocity, past);
        }
    }
}

impl Motion {
    fn axis(&self) -> Direction {
        self.direction.get_untracked()
    }

    fn placed(&self) -> Option<ScrollPosition> {
        let reported = self.reported.get_untracked()?;
        let node = self.node.get()?;
        let offset = node.offset()?;
        let position = ScrollPosition { offset, ..reported };
        Some(ScrollPosition {
            offset: position.clamped(),
            ..position
        })
    }

    /// Whether it can be pulled past an end: with something placed to show it, and motion.
    fn overscrolls(&self) -> bool {
        animates() && untrack(|| self.overscroll.any())
    }

    /// Where the face has brought back the pull it was left, until a finger takes it again. Back
    /// at 0 the scroll settles on a stop, given any.
    fn bring_back(&self, pull: f32) {
        let Ok(mut momentum) = self.momentum.try_borrow_mut() else {
            return;
        };
        if momentum.let_go.is_none() {
            return;
        }
        // What is left under half a pixel shows as nothing, so a face's spring need not know when
        // to end; only on its way in, as a fling starts from nothing past the end it reaches.
        let back = pull == 0.0 || (pull.abs() < BACK_SLACK && pull.abs() < momentum.pull.abs());
        momentum.pull = match back {
            true => 0.0,
            false => pull,
        };
        if !back {
            return;
        }
        momentum.let_go = None;
        self.take_snaps(&mut momentum);
        if let Some(position) = self.placed() {
            momentum.coast(&position);
            self.animate(&mut momentum);
        }
        let chosen = momentum.snap;
        drop(momentum);
        if let Some(stop) = chosen {
            self.on_snap.call(stop);
        }
    }

    /// Moves what is shown, as a person does, to `offset`: what lands above it in the same frame
    /// moves it on by as much.
    fn publish(&self, offset: f32) {
        self.drive(offset, true);
    }

    /// Goes to `offset`, whatever is shown there once it is laid out.
    fn go_to(&self, offset: f32) {
        self.drive(offset, false);
    }

    fn drive(&self, offset: f32, holds: bool) {
        let Some(node) = self.node.get() else {
            return;
        };
        self.driven.set(offset);
        node.drive_offset(offset, holds);
    }

    fn settle(&self, position: ScrollPosition) -> bool {
        let Some(node) = self.node.get() else {
            return false;
        };
        let Ok(momentum) = self.momentum.try_borrow() else {
            return false;
        };
        let stray = position.overscroll() != 0.0 && !momentum.held && !momentum.runs();
        if stray {
            node.drive_offset(position.clamped(), false);
        }
        stray
    }

    /// A press stops a fling where it is, and a release's settle on a stop goes to the stop
    /// nearest where it is, without the speed it had.
    fn stop_fling(&self) {
        let mut momentum = self.momentum.borrow_mut();
        momentum.stop_fling();
        // A settle asked for (a sheet rising as it opens) takes no press, so it goes on.
        if momentum.snap.is_some()
            && !momentum.asked
            && !momentum.held
            && momentum.pull == 0.0
            && let Some(position) = self.placed()
        {
            momentum.velocity = 0.0;
            momentum.snap = momentum.aim(position.offset, position.max_offset());
        }
    }

    fn chains(&self, along: f32) -> bool {
        if along == 0.0 {
            return false;
        }
        let Some(position) = self.placed() else {
            return false;
        };
        match along < 0.0 {
            true => position.offset >= position.max_offset() - EDGE_SLACK,
            false => position.offset <= EDGE_SLACK,
        }
    }

    fn wheel_chains(&self, gesture: &ScrollGesture) -> bool {
        let along = self.axis().main(gesture.delta);
        if along == 0.0 {
            return false;
        }
        let latched = self.latch.is_some_and(|latch| latch.held());
        !latched && !gesture.unclaimed && self.chains(along)
    }

    fn can_move(&self) -> bool {
        self.placed()
            .is_some_and(|position| position.max_offset() > EDGE_SLACK)
    }

    fn last_stop(&self, position: &ScrollPosition) -> Option<f32> {
        let last = self.snaps.get_untracked().into_iter().reduce(f32::max)?;
        Some(last.clamp(0.0, position.max_offset()))
    }

    /// How far it can go `forwards` or back.
    fn room(&self, forwards: bool, reach: Reach) -> f32 {
        let Some(position) = self.placed() else {
            return 0.0;
        };
        let end = match reach {
            _ if !forwards => return position.offset,
            Reach::LastStop => self.last_stop(&position).unwrap_or(0.0),
            Reach::End => position.max_offset(),
        };
        (end - position.offset).max(0.0)
    }

    /// Takes hold of it, stopping whatever motion it had.
    fn hold(&self) {
        let mut momentum = self.momentum.borrow_mut();
        if !momentum.held {
            if let Some(animation) = self.animation.get() {
                animation.stop();
            }
            momentum.grab();
        }
    }

    fn held(&self) -> bool {
        self.momentum.borrow().held
    }

    fn pulled(&self) -> bool {
        self.momentum.borrow().pull != 0.0
    }

    /// Goes as much of `by` as it can, held, and says how much that was.
    fn go(&self, by: f32, reach: Reach) -> f32 {
        let part = by.signum() * by.abs().min(self.room(by > 0.0, reach));
        let Some(position) = self.placed().filter(|_| part != 0.0) else {
            return 0.0;
        };
        self.hold();
        self.momentum.borrow_mut().dragged += part;
        self.publish(position.offset + part);
        part
    }

    /// How far the drag that holds it has moved it.
    fn dragged_by(&self) -> f32 {
        let momentum = self.momentum.borrow();
        if momentum.held { momentum.dragged } else { 0.0 }
    }

    /// Gives back as much of its pull as `by` goes against, or all of it where `by` goes the same
    /// way, and says how much of `by` that was.
    fn unpull(&self, by: f32) -> f32 {
        let pull = self.momentum.borrow().pull;
        if pull * by == 0.0 {
            return 0.0;
        }
        self.hold();
        let part = match pull * by > 0.0 {
            true => -pull,
            false => by.signum() * by.abs().min(pull.abs()),
        };
        self.momentum.borrow_mut().pull += part;
        part
    }

    /// Lets go of it at `velocity`: its pull goes back, and no further if it `stays`.
    fn let_go_at(&self, velocity: f32, stays: bool, finger: bool) {
        let Some(position) = self.placed() else {
            self.momentum.borrow_mut().rest();
            return;
        };
        let mut momentum = self.momentum.borrow_mut();
        momentum.dragging = false;
        if stays && momentum.pull != 0.0 && self.overscrolls() {
            momentum.held = false;
            momentum.velocity = velocity;
            momentum.let_go();
            return;
        }
        self.release(&mut momentum, velocity, &position);
        momentum.thrown = finger;
        self.animate(&mut momentum);
    }

    /// What a fling at `velocity` has left of it once it brought the pull back, if it gets there.
    fn over(&self, velocity: f32) -> f32 {
        let pull = self.momentum.borrow().pull;
        let Some(mut fling) = Fling::new(velocity).filter(|_| pull * velocity < 0.0) else {
            return 0.0;
        };
        let mut back = 0.0;
        while back < pull.abs() && !fling.done() {
            back += fling.advance(OVER_STEP).abs();
        }
        fling.velocity()
    }

    /// Lets go of it to go back to the stop nearest where it is, however fast `velocity` is.
    fn let_go_nudged(&self, velocity: f32) {
        self.let_go_at(0.0, false, true);
        let mut momentum = self.momentum.borrow_mut();
        if momentum.snap.is_some() {
            momentum.velocity = velocity;
            self.animate(&mut momentum);
        }
    }

    /// Whether it is at or short of its last stop, with room to go the way `velocity` does.
    fn stands(&self, velocity: f32) -> bool {
        let Some(position) = self.placed() else {
            return false;
        };
        self.last_stop(&position)
            .is_some_and(|last| match velocity > 0.0 {
                true => position.offset < last - SNAP_SLACK,
                false => position.offset > 0.0 && position.offset <= last + SNAP_SLACK,
            })
    }

    /// At or short of its last stop, moves it at `velocity` and back to where it stands; whether it
    /// was there.
    fn nudge(&self, velocity: f32) -> bool {
        let Some(position) = self.placed().filter(|_| self.stands(velocity)) else {
            return false;
        };
        let mut momentum = self.momentum.borrow_mut();
        if !momentum.held && !momentum.runs() {
            self.take_snaps(&mut momentum);
            momentum.velocity = 0.0;
            momentum.snap = momentum.aim(position.offset, position.max_offset());
            momentum.velocity = velocity;
            self.animate(&mut momentum);
        }
        true
    }

    fn fling_on(&self, velocity: f32, past: f32) {
        let Some(position) = self.placed() else {
            return;
        };
        let mut momentum = self.momentum.borrow_mut();
        if momentum.held {
            return;
        }
        momentum.rest();
        self.take_snaps(&mut momentum);
        momentum.velocity = velocity;
        momentum.fling = Fling::new(velocity);
        momentum.thrown = true;
        self.publish((position.offset + past).clamp(0.0, position.max_offset()));
        self.animate(&mut momentum);
    }

    /// Pulled past its end by a fling, for its face to bring back.
    fn bounce(&self, velocity: f32, past: f32) {
        let mut momentum = self.momentum.borrow_mut();
        if momentum.held || momentum.runs() {
            return;
        }
        // Pulled at all, or its face would take it to be back.
        let least = velocity.signum() * BACK_SLACK;
        momentum.pull += if past.abs() > BACK_SLACK { past } else { least };
        momentum.velocity = velocity;
        momentum.let_go();
    }

    fn wheel(self: &Rc<Self>, gesture: ScrollGesture) {
        self.wheel_moves(gesture);
        self.report();
    }

    fn wheel_moves(self: &Rc<Self>, gesture: ScrollGesture) {
        let wheel = self.axis().main(gesture.delta);
        let fling = self.axis().main(gesture.fling);
        let Some(position) = self.placed() else {
            return;
        };
        let mut momentum = self.momentum.borrow_mut();
        if !gesture.held && !momentum.held && wheel == 0.0 && fling == 0.0 {
            return;
        }
        if let Some(animation) = self.animation.get() {
            animation.stop();
        }
        // A touchpad's fingers move only the scroll they are latched to, and what they pull past its
        // end shows where a finger's does.
        if gesture.held && animates() {
            drop(momentum);
            let joined = Joined::around(Rc::clone(self));
            self.hold();
            let left = joined.unpulled(-wheel);
            joined.pull(left - self.go(left, Reach::End));
            return;
        }
        if momentum.held && !momentum.dragging {
            drop(momentum);
            Joined::around(Rc::clone(self)).lift(-fling, false);
            return;
        }
        if wheel == 0.0 && fling == 0.0 {
            return;
        }
        momentum.rest();
        let mut offset = (position.offset - wheel).clamp(0.0, position.max_offset());
        self.take_snaps(&mut momentum);
        // Up to the last stop a wheel steps between stops; past it, it scrolls freely and comes
        // back no further than the last stop. Kept past the last stop, it never goes back below
        // it, and short of it only steps forwards.
        let last = momentum
            .snaps
            .last()
            .map(|last| last.clamp(0.0, position.max_offset()));
        if let Some(last) = last {
            let forwards = wheel < 0.0;
            let at_last = (position.offset - last).abs() <= SNAP_SLACK;
            let steps = match position.offset < last - SNAP_SLACK {
                true => forwards || !self.keep_past_last_stop,
                false => at_last && !forwards && !self.keep_past_last_stop,
            };
            if steps {
                if let Some(stop) =
                    momentum.next_stop(position.offset, forwards, position.max_offset())
                {
                    momentum.snap = Some(stop);
                    self.chosen.set(Some(stop));
                    self.animate(&mut momentum);
                }
                return;
            }
            if position.offset < last - SNAP_SLACK {
                return;
            }
            offset = offset.max(last);
        }
        self.publish(offset);
        if fling != 0.0 && animates() {
            let moved = ScrollPosition { offset, ..position };
            self.release(&mut momentum, -fling, &moved);
            momentum.floor = last;
            self.animate(&mut momentum);
        }
    }

    fn drag(self: &Rc<Self>, gesture: DragGesture) {
        let axis = self.axis();
        let joined = self.dragged.take();
        let joined = joined.unwrap_or_else(|| Joined::around(Rc::clone(self)));
        self.hold();
        self.momentum.borrow_mut().dragging = true;
        joined.drag(-axis.main(gesture.delta));
        match gesture.ended || gesture.cancelled {
            // Without motion the velocity still chooses a stop, but carries nothing on.
            true if gesture.ended => joined.lift(-axis.main(gesture.velocity), true),
            true => joined.lift(0.0, true),
            false => *self.dragged.borrow_mut() = Some(joined),
        }
    }

    /// Gone while a finger that began in it drags them, it lets go of those around it that stay.
    fn gone(&self) {
        let joined = self.dragged.take();
        for motion in joined.iter().flat_map(|joined| joined.0.iter().skip(1)) {
            if motion.held() && motion.node.get().is_some_and(layers::node_shown) {
                motion.let_go_at(0.0, false, true);
                motion.report();
            }
        }
    }

    fn autoscroll(&self, gesture: AutoscrollGesture) {
        if let Some(animation) = self.animation.get() {
            animation.stop();
        }
        let mut momentum = self.momentum.borrow_mut();
        if gesture.ended {
            momentum.autoscroll = 0.0;
            return;
        }
        if momentum.pull != 0.0
            && let Some(position) = self.placed()
        {
            momentum.rest();
            self.publish(position.offset);
        }
        momentum.held = false;
        momentum.velocity = 0.0;
        momentum.fling = None;
        momentum.autoscroll = autoscroll_speed(self.axis().main(gesture.pos - gesture.origin));
        drop(momentum);
        self.autoscrolled.set(now());
        self.autoscrolling.get().unwrap().start(Duration::ZERO);
    }

    /// Lets go at `velocity` from `position`, settling on a snap stop if the scroll has any.
    fn release(&self, momentum: &mut Momentum, velocity: f32, position: &ScrollPosition) {
        self.take_snaps(momentum);
        if !self.overscrolls() {
            momentum.pull = 0.0;
        }
        momentum.release(velocity, position);
        if !animates() && momentum.snap.is_none() {
            momentum.fling = None;
            momentum.velocity = 0.0;
        }
        self.chosen.set(momentum.snap);
    }

    fn take_snaps(&self, momentum: &mut Momentum) {
        let mut snaps = self.snaps.get_untracked();
        snaps.sort_by(f32::total_cmp);
        momentum.snaps = snaps;
    }

    /// Tells `on_snap` the stop a release chose, with the momentum let go.
    fn report(&self) {
        if let Some(stop) = self.chosen.take() {
            self.on_snap.call(stop);
        }
    }

    /// Settles on `offset` as on a snap stop, starting at `velocity`: as `provide_settle` says,
    /// or at once without motion.
    fn settle_to(&self, offset: f32, velocity: f32) {
        if self.placed().is_none() {
            return;
        }
        let mut momentum = self.momentum.borrow_mut();
        momentum.rest();
        // Clamped as it moves, to what it can reach then.
        momentum.snap = Some(offset.max(0.0));
        momentum.velocity = velocity;
        momentum.asked = true;
        self.animate(&mut momentum);
    }

    fn animate(&self, momentum: &mut Momentum) {
        if !animates() {
            // Without motion a scroll settling on a stop goes straight there.
            if let Some(stop) = momentum.snap.take()
                && let Some(position) = self.placed()
            {
                momentum.velocity = 0.0;
                self.go_to(stop.clamp(0.0, position.max_offset()));
            }
            return;
        }
        let Some(animation) = self.animation.get() else {
            return;
        };
        if momentum.runs() {
            animation.start();
        }
    }

    fn shift(&self, by: f32) {
        let Some(position) = self.placed() else {
            return;
        };
        let offset = (position.offset + by).clamp(0.0, position.max_offset());
        self.publish(offset);
    }

    fn scroll_to(&self, offset: f32) {
        let Some(position) = self.placed() else {
            return;
        };
        let mut momentum = self.momentum.borrow_mut();
        momentum.rest();
        self.go_to(offset.clamp(0.0, position.max_offset()));
    }

    fn to_end(&self) {
        let Some(node) = self.node.get() else {
            return;
        };
        if let Some(animation) = self.animation.get() {
            animation.stop();
        }
        self.momentum.borrow_mut().rest();
        node.offset_to_end();
    }

    fn key(&self, press: KeyPress) -> bool {
        if press.modifiers.ctrl || press.modifiers.alt {
            return false;
        }
        let Some(position) = self.placed().filter(|position| position.max_offset() > 0.0) else {
            return false;
        };
        let vertical = self.axis() == Direction::Vertical;
        let (forwards, backwards) = match vertical {
            false => (Key::ArrowRight, Key::ArrowLeft),
            true => (Key::ArrowDown, Key::ArrowUp),
        };
        let offset = match press.key {
            key if key == forwards => position.offset + STEP,
            key if key == backwards => position.offset - STEP,
            Key::PageDown | Key::Space if vertical && !press.modifiers.shift => {
                position.offset + position.clear()
            }
            Key::PageUp | Key::Space if vertical => position.offset - position.clear(),
            Key::Home => 0.0,
            Key::End => position.max_offset(),
            _ => return false,
        }
        .clamp(0.0, position.max_offset());
        let offset = self.keyed(&position, offset);
        if offset == position.offset {
            return false;
        }
        if press.pressed {
            let mut momentum = self.momentum.borrow_mut();
            momentum.rest();
            self.publish(offset);
        }
        true
    }

    /// Where a key that would go to `offset` goes, given stops: past the last stop it moves
    /// freely, coming back no further than the last stop; up to it, it steps to the next stop
    /// that way. Kept past the last stop, a key never takes it back below it.
    fn keyed(&self, position: &ScrollPosition, offset: f32) -> f32 {
        let mut momentum = self.momentum.borrow_mut();
        self.take_snaps(&mut momentum);
        let max_offset = position.max_offset();
        let Some(last) = momentum
            .snaps
            .last()
            .map(|last| last.clamp(0.0, max_offset))
        else {
            return offset;
        };
        let forwards = offset > position.offset;
        let at_last = (position.offset - last).abs() <= SNAP_SLACK;
        let past = position.offset > last + SNAP_SLACK;
        if past || (at_last && (forwards || self.keep_past_last_stop)) {
            return offset.max(last);
        }
        momentum
            .next_stop(position.offset, forwards, max_offset)
            .unwrap_or(position.offset)
    }

    /// Moved from outside (a reveal), it stops. A settle asked for goes on, as it does through
    /// a press, while the move took it towards its stop and not past it: what a scroll holds
    /// past its stops shows at least as well there (a sheet rising as it opens with focus on
    /// its first row).
    fn steer(&self) {
        let Ok(mut momentum) = self.momentum.try_borrow_mut() else {
            return;
        };
        let from = self.driven.get();
        let goes_on = momentum.asked
            && !momentum.held
            && momentum.pull == 0.0
            && momentum
                .snap
                .zip(self.placed())
                .is_some_and(|(stop, position)| {
                    let stop = stop.clamp(0.0, position.max_offset());
                    let (to, from) = (stop - position.offset, stop - from);
                    to * from > 0.0 && to.abs() <= from.abs()
                });
        if !goes_on {
            momentum.rest();
        }
    }

    fn finish(&self) {
        let Some(position) = self.placed() else {
            return;
        };
        let mut momentum = self.momentum.borrow_mut();
        let (autoscroll, pull, let_go) = (momentum.autoscroll, momentum.pull, momentum.let_go);
        let settled = momentum.snap.map_or(position.offset, |stop| {
            stop.clamp(0.0, position.max_offset())
        });
        momentum.rest();
        momentum.autoscroll = autoscroll;
        if let_go.is_some() {
            (momentum.pull, momentum.let_go) = (pull, let_go);
        }
        self.go_to(settled);
    }

    fn step(self: &Rc<Self>, elapsed: f32) -> Option<Duration> {
        let node = self.node.get()?;
        if !node.exists() {
            return None;
        }
        let mut momentum = self.momentum.borrow_mut();
        if std::mem::take(&mut momentum.dragging) {
            return Some(Duration::ZERO);
        }
        momentum.held = false;
        if !momentum.runs() {
            return None;
        }
        let mut position = self.placed()?;
        let settles = momentum.snap.is_some();
        let past = momentum.animate(&mut position, elapsed, self.settle);
        self.drive(position.offset, !settles);
        let left = past.map(|past| (past, std::mem::take(&mut momentum.velocity)));
        let thrown = momentum.thrown;
        let moving = momentum.runs();
        let reached = momentum.reached.take();
        drop(momentum);
        if let Some((past, velocity)) = left {
            let joined = Joined::around(Rc::clone(self));
            let from = if thrown { 1 } else { joined.0.len() };
            joined.hand_on(from, velocity, past);
        }
        if let Some(stop) = reached {
            self.on_snap.call(stop);
        }
        moving.then_some(Duration::ZERO)
    }
}

/// The root of a scroll along `direction` with wheel, touch drag, arrow keys and
/// momentum, over a base `Offset`. It lays out nothing itself: its parts, placed among
/// what it builds, are a [`ScrollViewport`] around what scrolls with a [`ScrollOverscroll`] in it and, for a scroll that shows
/// them, a [`Scrollbar`](crate::Scrollbar) with its thumb and a [`ScrollMarker`].
///
/// A gesture that starts with the scroll already at its edge that way is turned
/// down so an enclosing scroll takes it. For a finger the scrolls in one another that go the same
/// way are one: forwards those short of their last stop are raised to it first, the outermost
/// before the rest (a sheet, before the list it holds), then the innermost goes to its end and
/// those around it after; backwards the innermost goes to its start first. Its speed goes on
/// through them too, but only nudges one that stands at a stop, or that a drag through what it
/// holds took no further than a flick from there, which comes back to it. A wheel
/// stays with the scroll it began in. What is left over pulls the outermost that can move at all.
/// None of it leaves an overlay for what is under it. Unclaimed input is taken even at the edge,
/// so there is something to pull.
///
/// `fit` makes it as long as its content, up to what it is given; a `Frame` with
/// a maximum around a scroll does not, since such a frame fills up to its maximum.
///
/// On the HTML core one without `snaps` is a real `overflow: auto` element
/// (`BrowserScroll`): the browser scrolls and chains it, with none of the momentum,
/// band or drawn bar, and `ScrollApi::animating` is always false. One with `snaps`
/// (a sheet) runs beui's own motion there as natively.
///
/// Keys scroll it only while it can scroll that way, so one at its end leaves
/// the key to the scroll around it: the arrows along its axis move 40 points
/// and Home/End to the ends, and a vertical one also takes Page Up/Down and
/// Space/Shift+Space by a page. Keys the focused control inside leaves unused
/// bubble here. It is a Tab stop only while it overflows and nothing inside it
/// is one.
#[component]
pub fn Scroll(
    #[prop(default = ComponentRef::new())] api: ComponentRef<ScrollApi>,
    #[prop(default = 0.0)] offset: Prop<f32>,
    #[prop(default = Direction::Vertical)] direction: Prop<Direction>,
    /// Offsets along `direction` that a fling and a release settle on, the nearest to where
    /// they would have come to rest; a static empty list lets them rest anywhere. Past the last stop it moves
    /// freely, but a coast from short of it stops there. A wheel or a key steps between stops,
    /// scrolls freely past the last one and, coming back, stops at it before stepping on. A
    /// scroll given stops (anything but a static empty list) runs beui's own motion on the HTML
    /// core too, not the browser's.
    #[prop(default = Vec::new())]
    snaps: Prop<Vec<f32>>,
    /// Once at or past the last stop, a wheel or a key never takes it back below it, and short
    /// of it a wheel only steps forwards (a sheet: they scroll what it holds, never lower it).
    #[prop(default = false)]
    keep_past_last_stop: bool,
    /// Told the stop a release, a fling or a wheel's step chose, as it starts settling there, as
    /// `provide_settle` says but never past it.
    on_snap: Callback<f32>,
    /// The offset its bar starts at: the bar shows only the offsets past it, as the scroll of
    /// what lies past it, and nothing while the scroll is short of it (a sheet's bar, past its
    /// highest stop). Not for the browser's own scroll (the HTML core's, without stops), which
    /// draws its own bar.
    #[prop(default = 0.0)]
    bar_from: Prop<f32>,
    #[prop(default = false)] fit: bool,
    #[prop(default = false)] follow_end: Prop<bool>,
    on_change: Callback<ScrollPosition>,
    #[prop(children)] face: Render<ScrollHandle, NodeId>,
) -> NodeId {
    // A scroll with stops (a sheet) runs beui's own motion on both cores, so its springs, its
    // flings into a stop and a drag that starts beside it behave the same; any other is the
    // browser's own scroll on the HTML core.
    let snapping = !matches!(&snaps, Prop::Static(stops) if stops.is_empty());
    let browser = CORE == Core::Html && !snapping;
    let reported = create_signal(None::<ScrollPosition>);
    let motion = store(Motion {
        node: Cell::default(),
        browser: Cell::default(),
        reported: reported.read_only(),
        direction,
        snaps,
        keep_past_last_stop,
        settle: use_settle(),
        on_snap,
        chosen: Cell::new(None),
        momentum: Watched::new(Momentum::new(), Momentum::watched),
        animation: Cell::default(),
        autoscrolling: Cell::default(),
        autoscrolled: Cell::new(now()),
        latch: (!browser).then(WheelLatch::new),
        overscroll: Placed::new(),
        driven: Cell::new(0.0),
        dragged: RefCell::default(),
    });
    api.fill(ScrollApi(motion));
    on_handed_on(move || match follow_end.get_untracked() {
        true => ScrollApi(motion).scroll_to_end(),
        false => ScrollApi(motion).scroll_to(offset.get_untracked()),
    });
    let position = create_memo(move || reported.get().unwrap_or_default());
    let focused = create_signal(false);
    provide_context(ScrollRoot {
        motion,
        reported,
        position,
        direction,
        offset,
        fit,
        follow_end,
        bar_from,
        on_change,
        browser,
        focused,
        origin: create_signal(None),
        bar: Registered::new(),
        pull: create_memo(move || motion.with(|motion| motion.momentum.flag().get().pull)),
        near: create_signal(false),
        wheel: StoredCell::new(Callback::empty()),
    });
    face.call(ScrollHandle {
        position,
        direction,
        focused: focused.read_only(),
    })
}

/// What of a [`Scroll`] moves: it shows its child at the scroll's offset, and takes the
/// pointer, the wheel and the keys that scroll it. Given the `insets` a frame around it took, its
/// child rests clear of them, and so does what a reveal brings into view.
#[component]
pub fn ScrollViewport(
    #[prop(default = Sides::ZERO)] insets: Prop<Sides>,
    children: Child,
) -> NodeId {
    let root = ScrollRoot::of("ScrollViewport");
    component_accessibility(create_memo(move || {
        scroll_view(root.reported.get(), root.direction.get())
    }));
    let children = view! {
        <Frame padding={insets.clone()}>{children}</Frame>
    };
    match root.browser {
        true => view! {
            <BrowserScroll root insets>{children}</BrowserScroll>
        },
        false => view! {
            <Scrolling root insets>{children}</Scrolling>
        },
    }
}

/// What a [`ScrollOverscroll`] tells its face.
#[derive(Clone, Copy)]
pub struct ScrollOverscrollHandle {
    /// How far past an end the scroll is pulled, in points as the finger moved: negative before
    /// the start, and always 0 where the browser scrolls, whose own effect shows.
    pub pull: Memo<f32>,
    /// The speed the pull was let go at, in points a second, from then until it is back at 0;
    /// `None` while a finger holds it and at rest.
    pub let_go: Memo<Option<f32>>,
    /// Told the pull as the face brings it back; under half a point on its way in is back. Nothing changes while a finger holds it.
    pub bring_back: Callback<f32>,
}

/// What shows that its [`Scroll`] is pulled past an end, placed in its [`ScrollViewport`] around
/// what scrolls, or around the viewport to move that. The offset stays within its ends; the face draws the pull (moving, stretching or
/// lighting what scrolls, in paint alone) and, once let go, brings it back to 0 however it likes.
/// A finger taking hold again goes on from where the pull is then. Without one a scroll stops at
/// its ends, as it does without motion.
#[component]
pub fn ScrollOverscroll(#[prop(children)] face: Render<ScrollOverscrollHandle, NodeId>) -> NodeId {
    let ScrollRoot { motion, pull, .. } = ScrollRoot::of("ScrollOverscroll");
    motion.with(|motion| {
        assert!(
            !untrack(|| motion.overscroll.any()),
            "a Scroll takes one ScrollOverscroll: two would both bring its pull back"
        );
        motion.overscroll.add();
    });
    let bring_back = Callback::new(move |pull: f32| {
        if let Some(motion) = motion.try_value() {
            motion.bring_back(pull);
        }
    });
    on_cleanup(move || {
        // With nothing left to bring it back, it is back.
        if let Some(motion) = motion.try_value()
            && let Ok(mut momentum) = motion.momentum.try_borrow_mut()
            && momentum.let_go.take().is_some()
        {
            momentum.pull = 0.0;
        }
    });
    let watched = motion.with(|motion| motion.momentum.flag());
    face.call(ScrollOverscrollHandle {
        pull,
        let_go: create_memo(move || watched.get().let_go),
        bring_back,
    })
}

/// Shown where a middle-button autoscroll of its [`Scroll`] started, while it runs. Nothing
/// where the browser scrolls, which draws its own.
#[component]
pub fn ScrollMarker(#[prop(children)] content: BuildFn<NodeId>) -> NodeId {
    let ScrollRoot {
        origin, browser, ..
    } = ScrollRoot::of("ScrollMarker");
    if browser {
        return view! {
            <Frame />
        };
    }
    view! {
        <Overlay
            anchor={move || OverlayAnchor::Point(origin.get().unwrap_or(Pos2::ZERO))}
            placement=Placement::Around
            takes_input=false
            inert_below=InertBelow::Nothing
            contains_focus=false
            open={move || origin.with(Option::is_some)}
            content
        />
    }
}

#[component]
fn Scrolling(root: ScrollRoot, insets: Prop<Sides>, children: Child) -> NodeId {
    let ScrollRoot {
        motion,
        reported,
        position,
        direction,
        offset,
        fit,
        follow_end,
        on_change,
        focused,
        origin,
        near,
        ..
    } = root;
    let latch = motion
        .with(|motion| motion.latch)
        .expect("beui's own scroll latches the wheel");
    let node = view! {
        <Offset
            offset
            direction={direction}
            fit
            follow_end
            insets
            on_change={move |position: ScrollPosition| {
                if motion.value().settle(position) {
                    return;
                }
                reported.set(Some(position));
                on_change.call(position);
            }}
        >
            {children}
        </Offset>
    };
    motion.with(|motion| motion.node.set(Some(node)));
    let scrolls = scrolls();
    scrolls.0.borrow_mut().insert(node, motion);
    let held = motion.value();
    on_cleanup(move || {
        scrolls.0.borrow_mut().remove(&node);
        held.gone();
    });
    let animation = create_animation(
        move |frame| motion.value().step(frame.delta.as_secs_f32()).is_some(),
        move || motion.value().finish(),
    );
    let autoscrolling = create_timer(move || {
        let state = motion.value();
        if state.momentum.borrow().autoscroll == 0.0 {
            return None;
        }
        let elapsed = now().saturating_duration_since(state.autoscrolled.replace(now()));
        state.step(elapsed.as_secs_f32())
    });
    motion.with(|motion| motion.autoscrolling.set(Some(autoscrolling)));
    motion.with(|motion| motion.animation.set(Some(animation)));
    let preferences = use_preferences();
    let animates = create_memo(move || preferences.get().motion.animates());
    create_effect(move || {
        if !animates.get() {
            motion.value().finish();
        }
    });
    node.on_steer(move |()| motion.value().steer());

    let overflows = create_memo(move || position.get().max_offset() > 0.0);
    let axis = create_memo(move || Some(direction.get()));
    let catcher = NodeRef::new();
    on_key(
        KeyAt::Node(catcher),
        KeyPhase::Bubble,
        KeyReveal::Nothing,
        move |event| {
            event
                .press()
                .is_some_and(|press| navigates(press.key) && motion.value().key(press))
        },
    );
    let autoscroll = gestures::autoscroll(move |gesture: AutoscrollGesture| {
        let marking = (!gesture.ended).then_some(gesture.origin);
        origin.set(marking);
        motion.value().autoscroll(gesture);
    });
    edge_scroll(
        catcher,
        direction,
        move || Some(position.get_untracked()),
        move |reach: Option<f32>| {
            let pos = Pos2::ZERO + direction.get_untracked().axes(reach.unwrap_or(0.0), 0.0);
            motion.value().autoscroll(AutoscrollGesture {
                origin: Pos2::ZERO,
                pos,
                ended: reach.is_none(),
            });
        },
    );
    let pointer = gestures::first_of([
        autoscroll.pointer,
        gestures::chaining_scroll_drag(
            axis,
            move |movement: Vec2| {
                let along = direction.get_untracked().main(movement);
                let motion = motion.value();
                along != 0.0
                    && (!motion.can_move() || Joined::around(motion).first(-along).is_none())
            },
            move |gesture: DragGesture| motion.value().drag(gesture),
        ),
    ]);
    let wheel = crosswise(
        direction,
        gestures::first_of([
            autoscroll.wheel,
            chaining(
                motion,
                gestures::scroll_wheel(axis, move |gesture: ScrollGesture| {
                    motion.value().wheel(gesture)
                }),
            ),
        ]),
    );
    root.wheel.set(wheel);
    let cursor = create_memo(move || {
        autoscroll.active.get().then(|| match direction.get() {
            Direction::Vertical => CursorIcon::ResizeVertical,
            Direction::Horizontal => CursorIcon::ResizeHorizontal,
        })
    });
    let watched = motion.with(|motion| motion.momentum.flag());
    let coasting = create_memo(move || match watched.get().coasting {
        true => vec![Claim::always(true)],
        false => Vec::new(),
    });
    let (grow, shrink) = content_grow_and_shrink(fit);
    // On the HTML core (a scroll with stops) its fingers are its own: the browser pans nothing
    // under it (`touch-action: none`).
    let browser_touch = match CORE {
        Core::Html => FingerClaim::all(),
        Core::Native => FingerClaim::none(),
    };
    let press = crate::Press::new()
        .on_press(move |_: PointerPress| motion.value().stop_fling())
        .listening(pointer);
    view! {
        <Interactive
            focusable=true
            tab_stop={overflows}
            yields_tab_stop=true
            on_focus_change={focused}
            on_key={move |press: KeyPress| motion.value().key(press)}
            cursor={cursor}
            grabs_pointer={autoscroll.active}
            @node_ref=&catcher
            claims={coasting}
            touch_target={move || Area::when(coasting.with(|claims| !claims.is_empty()))}
            presses={press.presses()}
            on_pointer={press.on_pointer()}
            on_hover_move={move |press: PointerPress| {
                latch.moved(press.pos);
                near.set(root.near_bar(press));
            }}
            on_hover_change={move |inside: bool| {
                if !inside {
                    latch.let_go();
                    near.set(false);
                }
            }}
            on_wheel={wheel}
            takes_wheel={latch.takes_wheel()}
            takes={browser_touch}
        >
            <List direction spacing=0.0>
                <ListItem grow shrink>{node}</ListItem>
            </List>
        </Interactive>
    }
}

fn scroll_padding(insets: Sides) -> Option<String> {
    let Sides {
        left,
        top,
        right,
        bottom,
    } = insets;
    (insets != Sides::ZERO).then(|| format!("{top}px {right}px {bottom}px {left}px"))
}

#[component]
fn BrowserScroll(root: ScrollRoot, insets: Prop<Sides>, children: Child) -> NodeId {
    let ScrollRoot {
        motion,
        reported,
        direction,
        offset,
        fit,
        follow_end,
        on_change,
        focused,
        bar,
        ..
    } = root;
    let insets = insets.memo();
    let content = children;
    let scroller = store(RefCell::new(None::<HtmlNode>));
    let pinned = StoredCell::new(true);
    let placed = StoredCell::new(false);
    let horizontal = move || direction.get_untracked() == Direction::Horizontal;
    let names = move || match horizontal() {
        true => ("scrollLeft", "scrollWidth", "clientWidth"),
        false => ("scrollTop", "scrollHeight", "clientHeight"),
    };
    let scroll_to = move |value: f32| {
        scroller.with(|held| {
            if let Some(element) = held.borrow().as_ref() {
                element.set_number(names().0, f64::from(value));
            }
        });
    };
    let refresh = move || {
        let (offset_name, content_name, viewport_name) = names();
        let position = scroller.with(|held| {
            let held = held.borrow();
            let element = held.as_ref()?;
            Some(ScrollPosition {
                offset: element.number(offset_name)? as f32,
                content: element.number(content_name)? as f32,
                viewport: element.number(viewport_name)? as f32,
                covered: insets.get_untracked().along(direction.get_untracked()),
            })
        });
        let Some(position) = position else {
            return;
        };
        if reported.get_untracked() != Some(position) {
            reported.set(Some(position));
            on_change.call(position);
        }
    };
    let scrolled = move || {
        refresh();
        if let Some(position) = reported.get_untracked() {
            pinned.set(position.offset >= position.max_offset() - END_SLACK);
        }
    };
    let node = html_escape(move |escape| {
        escape.moves();
        escape.style("outline", "none".to_owned());
        escape.style("overflow-anchor", "auto".to_owned());
        // What is raised or sticks in it stays in it, as natively.
        escape.style("isolation", "isolate".to_owned());
        // The browser's own bar stands in for the one placed; its colours are inherited
        // (`scrollbar-color`).
        escape.style(
            "scrollbar-width",
            Prop::dynamic(move || {
                Some(
                    match bar.any() {
                        true => "thin",
                        false => "none",
                    }
                    .to_owned(),
                )
            }),
        );
        escape.style(
            "scroll-padding",
            Prop::dynamic(move || scroll_padding(insets.get())),
        );
        for (property, clear) in [
            (CLEAR_LEFT, create_memo(move || insets.get().left)),
            (CLEAR_TOP, create_memo(move || insets.get().top)),
        ] {
            escape.style(
                property,
                Prop::dynamic(move || Some(format!("{}px", clear.get()))),
            );
        }
        escape.style("display", "grid".to_owned());
        let track = "minmax(100%, max-content)";
        for (property, vertical, sideways) in [
            ("overflow-y", "auto", "hidden"),
            ("overflow-x", "hidden", "auto"),
            ("grid-template-columns", "minmax(0, 1fr)", "none"),
            ("grid-template-rows", "none", "minmax(0, 1fr)"),
            ("grid-auto-flow", "row", "column"),
            ("grid-auto-rows", track, "auto"),
            ("grid-auto-columns", "auto", track),
        ] {
            escape.style(
                property,
                Prop::dynamic(move || {
                    Some(
                        match direction.get() {
                            Direction::Vertical => vertical,
                            Direction::Horizontal => sideways,
                        }
                        .to_owned(),
                    )
                }),
            );
        }
        let content = escape.embed(content);
        let element = view! {
            <html::Div
                on_focus={move |_: HtmlEvent| focused.set(true)}
                on_blur={move |_: HtmlEvent| focused.set(false)}
                @on={("scroll", move |_: HtmlEvent| scrolled())}
            >
                <html::Div
                    @attr={("style", Prop::dynamic(move || Some(content_clip(direction.get()))))}
                >
                    {content}
                </html::Div>
            </html::Div>
        };
        scroller.with(|held| *held.borrow_mut() = Some(element.clone()));
        element
    });
    // An offset asked for (`ScrollApi::scroll_to`) the content is not yet long enough to reach:
    // the browser clamped it, so it is asked again as the content grows.
    let wanted = StoredCell::new(None::<f32>);
    let shown = measure(node);
    let laid = measure(content);
    create_effect(move || {
        shown.track();
        laid.track();
        if shown.get_untracked().is_none() {
            return;
        }
        if !placed.replace(true) {
            scroll_to(offset.get_untracked());
        }
        if let Some(target) = wanted.get() {
            scroll_to(target);
            refresh();
            if reported
                .get_untracked()
                .is_some_and(|position| (position.offset - target).abs() < 1.0)
            {
                wanted.set(None);
            }
        }
        if follow_end.get_untracked() && pinned.get() {
            scroll_to(f32::MAX);
        }
        refresh();
    });
    create_effect(move || {
        let offset = offset.get();
        if placed.get() {
            scroll_to(offset);
            refresh();
        }
    });
    let viewport = NodeRef::new();
    let speed = StoredCell::new(0.0_f32);
    let edge_offset = StoredCell::new(None::<f32>);
    let ticked = StoredCell::new(now());
    let edging = create_timer(move || {
        let speed = speed.get();
        let position = reported.get_untracked()?;
        if speed == 0.0 {
            return None;
        }
        let elapsed = now().saturating_duration_since(ticked.replace(now()));
        let from = edge_offset.get().unwrap_or(position.offset);
        let to = (from + speed * elapsed.as_secs_f32()).clamp(0.0, position.max_offset());
        edge_offset.set(Some(to));
        scroll_to(to);
        scrolled();
        drag_board().retrack();
        Some(Duration::ZERO)
    });
    edge_scroll(
        viewport,
        direction,
        move || reported.get_untracked(),
        move |reach: Option<f32>| {
            let now_speed = reach.map_or(0.0, autoscroll_speed);
            speed.set(now_speed);
            if now_speed == 0.0 {
                edging.stop();
                edge_offset.set(None);
            } else if !edging.running() {
                ticked.set(now());
                edge_offset.set(None);
                edging.start(Duration::ZERO);
            }
        },
    );
    let moves = BrowserMoves {
        end: Callback::new(move |()| {
            pinned.set(true);
            scroll_to(f32::MAX);
            refresh();
        }),
        to: Callback::new(move |offset: f32| {
            pinned.set(false);
            scroll_to(offset);
            refresh();
            let reached = reported
                .get_untracked()
                .is_some_and(|position| (position.offset - offset).abs() < 1.0);
            wanted.set((!reached).then_some(offset));
        }),
    };
    motion.with(|motion| motion.browser.set(Some(moves)));
    let overflows = create_memo(move || {
        reported
            .get()
            .is_some_and(|position| position.max_offset() > 0.0)
    });
    let (grow, shrink) = content_grow_and_shrink(fit);
    view! {
        <List direction={direction} spacing=0.0>
            <ListItem grow shrink>
                <Interactive
                    focusable=true
                    tab_stop={overflows}
                    yields_tab_stop=true
                    @node_ref=&viewport
                >
                    {node}
                </Interactive>
            </ListItem>
        </List>
    }
}

/// A scroll's content fills it, or with `fit` takes its own length and shrinks to the
/// scroll's.
fn content_grow_and_shrink(fit: bool) -> (f32, f32) {
    match fit {
        true => (0.0, 1.0),
        false => (1.0, 0.0),
    }
}

fn scroll_view(position: Option<ScrollPosition>, direction: Direction) -> Node {
    let mut node = Node::new(Role::ScrollView);
    if let Some(position) = position {
        let (offset, max) = (position.clamped().into(), position.max_offset().into());
        match direction {
            Direction::Horizontal => {
                node.set_scroll_x(offset);
                node.set_scroll_x_min(0.0);
                node.set_scroll_x_max(max);
                node.add_action(Action::ScrollLeft);
                node.add_action(Action::ScrollRight);
            }
            Direction::Vertical => {
                node.set_scroll_y(offset);
                node.set_scroll_y_min(0.0);
                node.set_scroll_y_max(max);
                node.add_action(Action::ScrollUp);
                node.add_action(Action::ScrollDown);
            }
        }
        node.add_action(Action::Focus);
        node.add_action(Action::SetScrollOffset);
    }
    node
}

fn navigates(key: Key) -> bool {
    matches!(
        key,
        Key::ArrowUp
            | Key::ArrowDown
            | Key::ArrowLeft
            | Key::ArrowRight
            | Key::Home
            | Key::End
            | Key::PageUp
            | Key::PageDown
    )
}

/// Moves a scroll from code, and says how it moves.
#[derive(Clone, Copy)]
pub struct ScrollApi(Stored<Motion>);

impl ScrollApi {
    /// Whether it is moving on its own (settling, coasting, springing back), read
    /// reactively.
    pub fn animating(&self) -> bool {
        self.0.with(|motion| motion.momentum.flag().get().moving)
    }

    /// Whether a finger or a drag holds it, read reactively.
    pub fn held(&self) -> bool {
        self.0.with(|motion| motion.momentum.flag().get().held)
    }

    /// How fast it is moving on its own, in offsets a second; 0 for the browser's own scroll.
    pub fn velocity(&self) -> f32 {
        self.0
            .try_value()
            .and_then(|motion| {
                motion
                    .momentum
                    .try_borrow()
                    .ok()
                    .map(|momentum| momentum.velocity)
            })
            .unwrap_or(0.0)
    }

    pub fn scroll_to_end(&self) {
        if let Some(motion) = self.0.try_value() {
            match motion.browser.get() {
                Some(browser) => browser.end.call(()),
                None => motion.to_end(),
            }
        }
    }

    /// Moves by `by` at once; a drag or a fling goes on from there.
    pub fn shift(&self, by: f32) {
        let Some(motion) = self.0.try_value() else {
            return;
        };
        match motion.browser.get() {
            Some(browser) => {
                let at = motion.reported.get_untracked().unwrap_or_default();
                browser.to.call(at.offset + by);
            }
            None => motion.shift(by),
        }
    }

    /// Moves to `offset` at once, stopping whatever motion it had.
    pub fn scroll_to(&self, offset: f32) {
        if let Some(motion) = self.0.try_value() {
            match motion.browser.get() {
                Some(browser) => browser.to.call(offset),
                None => motion.scroll_to(offset),
            }
        }
    }

    /// Moves to `offset` as it settles on a snap stop, starting at `velocity` (offsets a
    /// second, what a gesture let it go at): as `provide_settle` says, or at once without
    /// motion; the browser's own scroll (on the HTML core, without stops) goes at once.
    pub fn settle_to(&self, offset: f32, velocity: f32) {
        if let Some(motion) = self.0.try_value() {
            match motion.browser.get() {
                Some(browser) => browser.to.call(offset),
                None => motion.settle_to(offset, velocity),
            }
        }
    }

    /// Drags it as a drag on it would, for a drag that starts beside it (the space above a
    /// sheet).
    pub fn drag(&self, gesture: DragGesture) {
        if let Some(motion) = self.0.try_value() {
            motion.drag(gesture);
        }
    }
}
