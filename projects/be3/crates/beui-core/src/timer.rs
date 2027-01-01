use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::current::{try_with_document, with_document};
use ::beui_reactive::{Get as _, OwnedSignal, Set as _, Stored, on_cleanup, store};

pub struct TimerState {
    due: Cell<Option<Instant>>,
    work: Box<dyn Fn() -> Option<Duration>>,
    armed: Rc<RefCell<Timers>>,
    listed: Cell<bool>,
    /// The document frame it last fired in, so a frame fires it at most once.
    fired_in: Cell<u64>,
    /// The document frame it was last started in: one its input started waits for its layout.
    armed_in: Cell<u64>,
    frame: Rc<Cell<u64>>,
}

impl TimerState {
    pub fn due(&self) -> Option<Instant> {
        self.due.get()
    }

    pub(crate) fn unlist(&self) -> bool {
        self.listed.set(false);
        false
    }

    fn arm(self: &Rc<Self>, due: Instant) {
        self.due.set(Some(due));
        self.armed_in.set(self.frame.get());
        if !self.listed.replace(true) {
            self.armed.borrow_mut().push(Rc::downgrade(self));
        }
    }

    pub(crate) fn fired_in(&self) -> u64 {
        self.fired_in.get()
    }

    pub fn fire(&self, now: Instant, frame: u64) {
        if self.due.get().is_none_or(|due| due > now) {
            return;
        }
        self.due.set(None);
        self.fired_in.set(frame);
        if let Some(delay) = (self.work)() {
            self.due.set(Some(now + delay));
        }
    }
}

#[derive(Clone, Copy)]
pub struct Timer(Stored<TimerState>);

impl Timer {
    /// Fires `delay` after the input being handled happened, or after now with none.
    pub fn start(&self, delay: Duration) {
        let Some(state) = self.0.try_value() else {
            return;
        };
        let due = input_time() + delay;
        if state.due.get().is_some_and(|held| held <= due) {
            return;
        }
        state.arm(due);
        let wait = due.saturating_duration_since(now());
        try_with_document(|document| document.timer_started(&state.armed, wait));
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

thread_local! {
    static FRAME_CLOCK: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub(crate) fn set_frame_clock(now: Instant) {
    FRAME_CLOCK.with(|clock| clock.set(Some(now)));
}

pub(crate) fn frame_clock() -> Instant {
    FRAME_CLOCK.with(|clock| {
        let now = clock.get().unwrap_or_else(Instant::now);
        clock.set(Some(now));
        now
    })
}

pub fn now() -> Instant {
    try_with_document(|document| document.now()).unwrap_or_else(frame_clock)
}

/// When the input being handled happened, as its platform says, else the frame clock's `now`.
pub fn input_time() -> Instant {
    try_with_document(|document| document.input_at)
        .flatten()
        .unwrap_or_else(now)
}

pub const TEST_WALL_CLOCK: Duration = Duration::from_secs(1_772_444_460);

thread_local! {
    static PINNED_WALL_CLOCK: Cell<Option<(Instant, Duration)>> = const { Cell::new(None) };
}

pub fn pin_wall_clock(at: Option<(Instant, Duration)>) {
    PINNED_WALL_CLOCK.with(|held| held.set(at));
}

/// Whether `pin_wall_clock` pinned the wall clock, as a test does.
pub fn wall_clock_is_pinned() -> bool {
    PINNED_WALL_CLOCK.with(Cell::get).is_some()
}

thread_local! {
    /// Never dropped: the signals of a thread may go before its other thread locals.
    static UTC_OFFSET: ManuallyDrop<OwnedSignal<i32>> = ManuallyDrop::new(OwnedSignal::new(0));
}

/// How far the local time is ahead of UTC, in seconds, read tracked.
pub fn utc_offset() -> i32 {
    UTC_OFFSET.with(|offset| offset.get())
}

/// Says what `utc_offset` is, as the platform reports it.
pub fn set_utc_offset(seconds: i32) {
    UTC_OFFSET.with(|offset| offset.set(seconds));
}

pub fn wall_clock() -> Duration {
    match PINNED_WALL_CLOCK.with(Cell::get) {
        Some((at, since_epoch)) => since_epoch + now().saturating_duration_since(at),
        None => SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default(),
    }
}

pub fn create_timer(work: impl Fn() -> Option<Duration> + 'static) -> Timer {
    let (armed, frame) = with_document(|document| {
        let timers = &document.timers;
        (timers.list(), Rc::clone(&timers.frame))
    });
    let state = store(TimerState {
        due: Cell::new(None),
        work: Box::new(work),
        armed,
        listed: Cell::new(false),
        fired_in: Cell::new(0),
        armed_in: Cell::new(0),
        frame,
    });
    on_cleanup(move || {
        state.try_with(|state| state.due.set(None));
    });
    Timer(state)
}

pub(crate) type Timers = Vec<Weak<TimerState>>;

/// A document's timers: those armed, the frame each fires in at most once, and whether the frame
/// that runs them is still to ask for the next one due.
#[derive(Default)]
pub(crate) struct FrameTimers {
    list: Rc<RefCell<Timers>>,
    /// Counts the frames that ran timers, so a frame fires each timer at most once.
    frame: Rc<Cell<u64>>,
    /// From the frame's timers until it asks for a frame for the next one due: a timer started
    /// meanwhile needs no repaint of its own.
    open: Cell<bool>,
}

/// Fires `timers` in `frame`, whose time is `now`.
pub(crate) fn fire(timers: &[Rc<TimerState>], now: Instant, frame: u64) {
    for timer in timers {
        timer.fire(now, frame);
    }
}

impl FrameTimers {
    /// The list `create_timer` arms its timers in.
    pub(crate) fn list(&self) -> Rc<RefCell<Timers>> {
        Rc::clone(&self.list)
    }

    /// Whether a timer just started in `armed` needs to ask for a repaint itself: unless it is
    /// these timers' and the frame running them will still fire it or ask for it.
    pub(crate) fn asks_for_repaint(&self, armed: &Rc<RefCell<Timers>>) -> bool {
        !(self.open.get() && Rc::ptr_eq(armed, &self.list))
    }

    pub(crate) fn open_frame(&self) {
        self.frame.set(self.frame.get() + 1);
        self.open.set(true);
    }

    pub(crate) fn close_frame(&self) {
        self.open.set(false);
    }

    pub(crate) fn frame(&self) -> u64 {
        self.frame.get()
    }

    /// The timers due by `at` that were not started and have not fired in this frame.
    pub(crate) fn due(&self, at: Instant) -> Vec<Rc<TimerState>> {
        let frame = self.frame.get();
        self.unfired(|timer, due| due <= at && timer.armed_in.get() != frame)
    }

    /// The timers due by `now`, the frame's time, that have not fired in it.
    pub(crate) fn left(&self, now: Instant) -> Vec<Rc<TimerState>> {
        self.unfired(|_, due| due <= now)
    }

    fn unfired(&self, wanted: impl Fn(&TimerState, Instant) -> bool) -> Vec<Rc<TimerState>> {
        let frame = self.frame.get();
        let mut timers = self.list.borrow_mut();
        timers.retain(|timer| {
            timer
                .upgrade()
                .is_some_and(|timer| timer.due().is_some() || timer.unlist())
        });
        timers
            .iter()
            .filter_map(Weak::upgrade)
            .filter(|timer| timer.fired_in() != frame)
            .filter(|timer| timer.due().is_some_and(|due| wanted(timer, due)))
            .collect()
    }

    pub(crate) fn next_due(&self) -> Option<Instant> {
        self.list
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .filter_map(|timer| timer.due())
            .min()
    }
}
