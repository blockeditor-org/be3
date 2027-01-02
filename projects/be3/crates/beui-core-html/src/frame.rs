use be_lib_stable_hash::HashMap;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use beui_reactive::{Get, OwnedSignal, ReadSignal, Set, Signal, Stored, on_cleanup, store};

use crate::node::NodeId;

pub const LAYOUTS_PER_FRAME: usize = 8;
/// How many times a frame fires the timers that came due during it, laying out after each.
const LATE_TIMER_ROUNDS: usize = 4;

thread_local! {
    static CLOCK: Cell<Option<Instant>> = const { Cell::new(None) };
    static FROZEN: Cell<bool> = const { Cell::new(false) };
    static PINNED_WALL_CLOCK: Cell<Option<(Instant, Duration)>> = const { Cell::new(None) };
    static STARTED: Cell<bool> = const { Cell::new(false) };
    static PENDING: Cell<bool> = const { Cell::new(false) };
    static WANTED_NOW: Cell<bool> = const { Cell::new(false) };
    static IN_FRAME: Cell<bool> = const { Cell::new(false) };
    static WOKEN_IN_FRAME: Cell<bool> = const { Cell::new(false) };
    static FIRING: Cell<bool> = const { Cell::new(false) };
    /// Counts the frames, so a frame fires each timer at most once.
    static FRAMES: Cell<u64> = const { Cell::new(0) };
    static TIMERS: RefCell<Vec<Weak<TimerState>>> = RefCell::default();
    static LAYOUT: RefCell<Vec<Weak<dyn Fn() -> bool>>> = RefCell::default();
    static PLACED: RefCell<HashMap<NodeId, OwnedSignal<bool>>> = RefCell::default();
    static ANIMATIONS: Rc<Cell<usize>> = Rc::default();
    static AFTER_INPUT: RefCell<Vec<Box<dyn FnOnce()>>> = RefCell::default();
}

pub fn after_input(after: impl FnOnce() + 'static) {
    AFTER_INPUT.with(|queued| queued.borrow_mut().push(Box::new(after)));
    request_frame();
}

fn run_after_input() {
    let queued = AFTER_INPUT.with(|queued| std::mem::take(&mut *queued.borrow_mut()));
    for after in queued {
        after();
    }
}

pub fn animations() -> Rc<Cell<usize>> {
    ANIMATIONS.with(Rc::clone)
}

pub fn now() -> Instant {
    CLOCK.with(Cell::get).unwrap_or_else(Instant::now)
}

/// When the input being handled happened: now, as the page hears each as it comes.
pub fn input_time() -> Instant {
    now()
}

pub fn freeze_clock(frozen: bool) {
    FROZEN.with(|held| held.set(frozen));
    if frozen {
        CLOCK.with(|clock| clock.set(Some(clock.get().unwrap_or_else(Instant::now))));
    }
}

pub fn advance_clock(by: Duration) {
    CLOCK.with(|clock| clock.set(Some(clock.get().unwrap_or_else(Instant::now) + by)));
    request_frame();
}

pub fn pin_wall_clock(at: Option<(Instant, Duration)>) {
    PINNED_WALL_CLOCK.with(|held| held.set(at));
}

/// Whether `pin_wall_clock` pinned the wall clock, as a test does.
pub fn wall_clock_is_pinned() -> bool {
    PINNED_WALL_CLOCK.with(Cell::get).is_some()
}

pub fn wall_clock() -> Duration {
    match PINNED_WALL_CLOCK.with(Cell::get) {
        Some((at, since_epoch)) => since_epoch + now().saturating_duration_since(at),
        None => SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default(),
    }
}

pub struct TimerState {
    due: Cell<Option<Instant>>,
    work: Box<dyn Fn() -> Option<Duration>>,
    listed: Cell<bool>,
    /// The frame it last fired in, so a frame fires it at most once.
    fired_in: Cell<u64>,
}

impl TimerState {
    fn unlist(&self) -> bool {
        self.listed.set(false);
        false
    }

    fn arm(self: &Rc<Self>, due: Instant) {
        self.due.set(Some(due));
        if !self.listed.replace(true) {
            TIMERS.with(|timers| timers.borrow_mut().push(Rc::downgrade(self)));
        }
    }

    fn fire(&self, now: Instant, frame: u64) {
        if self.due.get().is_none_or(|due| due > now) {
            return;
        }
        self.due.set(None);
        self.fired_in.set(frame);
        if let Some(delay) = (self.work)() {
            self.due.set(Some(now + delay));
            schedule_after(delay);
        }
    }
}

#[derive(Clone, Copy)]
pub struct Timer(Stored<TimerState>);

impl Timer {
    pub fn start(&self, delay: Duration) {
        let Some(state) = self.0.try_value() else {
            return;
        };
        let due = now() + delay;
        if state.due.get().is_some_and(|held| held <= due) {
            return;
        }
        state.arm(due);
        // Started during a frame and due already: the frame fires it once laid out, or asks
        // for the next frame if it runs out of rounds (`frame`).
        if !(delay.is_zero() && IN_FRAME.with(Cell::get)) {
            schedule_after(delay);
        }
    }

    pub fn restart(&self, delay: Duration) {
        self.stop();
        self.start(delay);
    }

    pub fn stop(&self) {
        self.0.try_with(|state| state.due.set(None));
    }

    pub fn due(&self) -> Option<Instant> {
        self.0.try_with(|state| state.due.get()).flatten()
    }
}

pub fn create_timer(work: impl Fn() -> Option<Duration> + 'static) -> Timer {
    let state = store(TimerState {
        due: Cell::new(None),
        work: Box::new(work),
        listed: Cell::new(false),
        fired_in: Cell::new(0),
    });
    on_cleanup(move || {
        state.try_with(|state| state.due.set(None));
    });
    Timer(state)
}

/// Fires the timers due by `now` that have not fired in this frame, and says whether any did.
fn run_timers(now: Instant) -> bool {
    let frame = FRAMES.with(Cell::get);
    let due: Vec<Rc<TimerState>> = TIMERS.with(|timers| {
        let mut timers = timers.borrow_mut();
        timers.retain(|timer| {
            timer
                .upgrade()
                .is_some_and(|timer| timer.due.get().is_some() || timer.unlist())
        });
        timers
            .iter()
            .filter_map(Weak::upgrade)
            .filter(|timer| {
                timer.due.get().is_some_and(|due| due <= now) && timer.fired_in.get() != frame
            })
            .collect()
    });
    FIRING.with(|firing| firing.set(true));
    for timer in &due {
        timer.fire(now, frame);
    }
    FIRING.with(|firing| firing.set(false));
    !due.is_empty()
}

/// Whether a timer is due by `now` for the next frame: one the frame left, or one that started
/// itself again at zero from its own work (as an animation steps). With the clock stopped, one
/// that fired in this frame waits for the clock to move instead, as a timer that re-arms at
/// zero while firing does (`schedule_after`), so a stopped page settles.
fn timer_left(now: Instant) -> bool {
    let frame = FRAMES.with(Cell::get);
    let frozen = frozen();
    TIMERS.with(|timers| {
        timers
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .any(|timer| {
                timer.due.get().is_some_and(|due| due <= now)
                    && !(frozen && timer.fired_in.get() == frame)
            })
    })
}

pub fn on_layout(pass: Rc<dyn Fn() -> bool>) {
    LAYOUT.with(|passes| passes.borrow_mut().push(Rc::downgrade(&pass)));
    on_cleanup(move || drop(pass));
    request_frame();
}

pub(crate) fn hold_layout(pass: &Rc<dyn Fn() -> bool>) {
    LAYOUT.with(|passes| passes.borrow_mut().push(Rc::downgrade(pass)));
    request_frame();
}

pub fn watch_placed(node: NodeId) -> ReadSignal<bool> {
    let held = PLACED.with(|placed| placed.borrow().get(&node).map(|signal| signal.handle()));
    let signal = match held {
        Some(signal) => signal,
        None => {
            let owned = OwnedSignal::new(false);
            let signal = owned.handle();
            PLACED.with(|placed| placed.borrow_mut().insert(node, owned));
            request_frame();
            signal
        }
    };
    signal.read_only()
}

fn layout_pass() -> bool {
    let passes: Vec<Rc<dyn Fn() -> bool>> = LAYOUT.with(|passes| {
        let mut passes = passes.borrow_mut();
        passes.retain(|pass| pass.strong_count() > 0);
        passes.iter().filter_map(Weak::upgrade).collect()
    });
    crate::raise::work_out();
    let mut changed = crate::insets::work_out();
    changed |= crate::scroll::tell_wanted();
    changed |= crate::measure::pass();
    for pass in passes {
        changed |= pass();
    }
    let placed: Vec<(NodeId, Signal<bool>)> = PLACED.with(|placed| {
        placed
            .borrow()
            .iter()
            .map(|(node, signal)| (*node, signal.handle()))
            .collect()
    });
    for (node, signal) in placed {
        if !crate::document::contains(node) {
            let removed = PLACED.with(|placed| placed.borrow_mut().remove(&node));
            drop(removed);
            continue;
        }
        let connected = crate::dom::connected(node);
        if signal.get_untracked() != connected {
            signal.set(connected);
            changed = true;
        }
    }
    changed
}

pub fn frame() {
    crate::overlay::forget_stacked();
    PENDING.with(|pending| pending.set(false));
    WANTED_NOW.with(|wanted| wanted.set(false));
    if !FROZEN.with(Cell::get) {
        CLOCK.with(|clock| clock.set(Some(Instant::now())));
    }
    let now = now();
    crate::page::follow_time_zone();
    crate::page::hear_opened();
    IN_FRAME.with(|held| held.set(true));
    FRAMES.with(|frames| frames.set(frames.get() + 1));
    run_after_input();
    run_timers(now);
    flush_in_frame();
    lay_out();
    // A timer started during the frame and due already (a zero-delay one, started by what the
    // frame's input, timers or layout changed) is work due now: the frame fires it once laid
    // out and lays out what it changed, rather than leaving it to a frame that asks for no
    // time and so, with the clock stopped, to whatever else draws one.
    for _ in 0..LATE_TIMER_ROUNDS {
        if !run_timers(now) {
            break;
        }
        flush_in_frame();
        lay_out();
    }
    #[cfg(target_arch = "wasm32")]
    let jumps = crate::jump::step();
    #[cfg(not(target_arch = "wasm32"))]
    let jumps = false;
    IN_FRAME.with(|held| held.set(false));
    if timer_left(now) || (jumps && !frozen()) {
        request_frame();
    }
    if !FROZEN.with(Cell::get) {
        CLOCK.with(|clock| clock.set(None));
    }
}

fn lay_out() {
    for _ in 0..LAYOUTS_PER_FRAME {
        if !layout_pass() {
            break;
        }
        flush_in_frame();
    }
    crate::focus::apply_wanted();
    if WOKEN_IN_FRAME.with(|woken| woken.replace(false)) {
        request_frame();
    }
}

fn flush_in_frame() {
    WOKEN_IN_FRAME.with(|woken| woken.set(false));
    beui_reactive::flush();
}

fn wake() {
    if IN_FRAME.with(Cell::get) {
        WOKEN_IN_FRAME.with(|woken| woken.set(true));
    } else {
        request_frame();
    }
}

pub fn relayout() {
    if !started() || IN_FRAME.with(Cell::get) {
        request_frame();
        return;
    }
    IN_FRAME.with(|held| held.set(true));
    flush_in_frame();
    lay_out();
    IN_FRAME.with(|held| held.set(false));
    // A zero-delay timer it started waits for the next frame, which fires it.
    if timer_left(now()) {
        request_frame();
    }
}

pub fn busy() -> bool {
    PENDING.with(Cell::get) && WANTED_NOW.with(Cell::get)
}

pub fn frozen() -> bool {
    FROZEN.with(Cell::get)
}

pub fn started() -> bool {
    STARTED.with(Cell::get)
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn start() {
    STARTED.with(|started| started.set(true));
    beui_reactive::wake_with(wake);
    #[cfg(target_arch = "wasm32")]
    crate::back::start();
    request_frame();
}

pub fn request_frame() {
    WANTED_NOW.with(|wanted| wanted.set(true));
    ask_frame();
}

fn timed_frame() {
    ask_frame();
}

fn ask_frame() {
    if !started() || PENDING.with(|pending| pending.replace(true)) {
        return;
    }
    crate::dom::request_animation_frame(frame);
}

fn schedule_after(delay: Duration) {
    if !started() {
        return;
    }
    let rearmed_while_frozen = frozen() && FIRING.with(Cell::get);
    if delay.is_zero() && rearmed_while_frozen {
        return;
    }
    if delay.is_zero() {
        request_frame();
    } else {
        crate::dom::set_timeout(delay, timed_frame);
    }
}

#[cfg(test)]
mod tests;
