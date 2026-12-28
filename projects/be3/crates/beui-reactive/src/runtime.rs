use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

use crate::computation::{Computation, Dependency, no_computation, only_constants};
use crate::scope::Owner;

type Wake = Rc<dyn Fn()>;

pub(crate) struct Runtime {
    pub(crate) observer: RefCell<Weak<Computation>>,
    pub(crate) owner: RefCell<Weak<Owner>>,
    pub(crate) pending: RefCell<Weak<Computation>>,
    pub(crate) probe: RefCell<Option<Probe>>,
    pub(crate) queue: RefCell<VecDeque<Weak<Computation>>>,
    pub(crate) late: RefCell<VecDeque<Weak<Computation>>>,
    pub(crate) depth: Cell<usize>,
    pub(crate) flushing: Cell<bool>,
    pub(crate) memo_depth: Cell<usize>,
    pub(crate) zone: Cell<u64>,
    pub(crate) parked: RefCell<Vec<(u64, Vec<Weak<Computation>>)>>,
    pub(crate) wakes: RefCell<Vec<(u64, Wake)>>,
    pub(crate) waker: RefCell<Option<Wake>>,
    pub(crate) woken: Cell<bool>,
    pub(crate) sequence: Cell<u64>,
    pub(crate) flushes: Cell<u64>,
    pub(crate) removals: Cell<u64>,
    pub(crate) endings: RefCell<Vec<Box<dyn FnOnce()>>>,
    pub(crate) runs: Cell<u64>,
    pub(crate) wakes_counted: Cell<u64>,
    #[cfg(debug_assertions)]
    pub(crate) component_body: Cell<bool>,
}

impl Runtime {
    const fn new() -> Self {
        Self {
            observer: RefCell::new(Weak::<Computation<fn() -> bool>>::new()),
            owner: RefCell::new(Weak::new()),
            pending: RefCell::new(Weak::<Computation<fn() -> bool>>::new()),
            probe: RefCell::new(None),
            queue: RefCell::new(VecDeque::new()),
            late: RefCell::new(VecDeque::new()),
            depth: Cell::new(0),
            flushing: Cell::new(false),
            memo_depth: Cell::new(0),
            zone: Cell::new(0),
            parked: RefCell::new(Vec::new()),
            wakes: RefCell::new(Vec::new()),
            waker: RefCell::new(None),
            woken: Cell::new(false),
            sequence: Cell::new(0),
            flushes: Cell::new(0),
            removals: Cell::new(0),
            endings: RefCell::new(Vec::new()),
            runs: Cell::new(0),
            wakes_counted: Cell::new(0),
            #[cfg(debug_assertions)]
            component_body: Cell::new(false),
        }
    }

    fn take_parked(&self, zone: u64) -> Option<Vec<Weak<Computation>>> {
        let mut parked = self.parked.borrow_mut();
        let at = parked.iter().position(|(held, _)| *held == zone)?;
        Some(parked.swap_remove(at).1)
    }
}

thread_local! {
    pub(crate) static RUNTIME: Runtime = const { Runtime::new() };
}

/// How many times an effect or a memo has run on this thread, first runs among them: what a change
/// made run is the difference across it.
pub fn computations_run() -> u64 {
    RUNTIME.with(|runtime| runtime.runs.get())
}

/// How many times an effect or a memo has been woken on this thread, by what it reads or by what
/// that reads in turn: each is gone through as effects run, also where it finds that nothing it
/// reads is another and doesn't run.
pub fn computations_woken() -> u64 {
    RUNTIME.with(|runtime| runtime.wakes_counted.get())
}

pub(crate) struct Reset<T: Copy + 'static> {
    cell: &'static std::thread::LocalKey<Runtime>,
    field: fn(&Runtime) -> &Cell<T>,
    previous: T,
}

impl<T: Copy> Reset<T> {
    pub(crate) fn set(field: fn(&Runtime) -> &Cell<T>, value: T) -> Self {
        Self {
            cell: &RUNTIME,
            field,
            previous: RUNTIME.with(|runtime| field(runtime).replace(value)),
        }
    }
}

impl<T: Copy> Drop for Reset<T> {
    fn drop(&mut self) {
        self.cell
            .with(|runtime| (self.field)(runtime).set(self.previous));
    }
}

pub(crate) struct Probe {
    /// What it read, in no slot of theirs yet (`Computation::watch`).
    pub(crate) read: Vec<Dependency>,
    pub(crate) parent: Weak<Owner>,
    pub(crate) owner: Option<Rc<Owner>>,
}

pub(crate) struct Probed<T> {
    pub(crate) value: T,
    pub(crate) read: Vec<Dependency>,
    pub(crate) owner: Option<Rc<Owner>>,
}

impl<T> Probed<T> {
    /// Whether it would never run again, and left nothing to clean up.
    pub(crate) fn constant(&self) -> bool {
        only_constants(&self.read) && self.owner.as_ref().is_none_or(|owner| owner.is_inert())
    }
}

pub(crate) struct Context {
    observer: Weak<Computation>,
    owner: Weak<Owner>,
    pending: Weak<Computation>,
    probe: Option<Probe>,
}

impl Context {
    pub(crate) fn enter(observer: Weak<Computation>, owner: Weak<Owner>) -> Self {
        Self::enter_pending(observer, owner, no_computation())
    }

    pub(crate) fn enter_pending(
        observer: Weak<Computation>,
        owner: Weak<Owner>,
        pending: Weak<Computation>,
    ) -> Self {
        RUNTIME.with(|runtime| Self {
            observer: runtime.observer.replace(observer),
            owner: runtime.owner.replace(owner),
            pending: runtime.pending.replace(pending),
            probe: runtime.probe.take(),
        })
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        RUNTIME.with(|runtime| {
            std::mem::swap(&mut *runtime.observer.borrow_mut(), &mut self.observer);
            std::mem::swap(&mut *runtime.owner.borrow_mut(), &mut self.owner);
            std::mem::swap(&mut *runtime.pending.borrow_mut(), &mut self.pending);
            std::mem::swap(&mut *runtime.probe.borrow_mut(), &mut self.probe);
        });
    }
}

/// Runs `f` without subscribing to what it reads, keeping the current cleanup scope. Also
/// lifts the component-body mark, so it is how a body takes a one-time snapshot.
pub fn untrack<T>(f: impl FnOnce() -> T) -> T {
    let (owner, pending) = RUNTIME.with(|runtime| {
        (
            runtime.owner.borrow().clone(),
            runtime.pending.borrow().clone(),
        )
    });
    let _context = Context::enter_pending(no_computation(), owner, pending);
    let _body = leave_component_body();
    f()
}

/// Marks `f` as a component body: a body runs once with nothing observing it, so a
/// tracked read there would never update. In debug builds `check_tracked_read` panics on
/// one, naming the type. Effects, memos, bindings and `untrack` lift the mark.
pub fn component_body<T>(f: impl FnOnce() -> T) -> T {
    #[cfg(debug_assertions)]
    let _body = Reset::set(|runtime| &runtime.component_body, true);
    f()
}

pub(crate) struct LeaveBody {
    #[cfg(debug_assertions)]
    _reset: Reset<bool>,
}

pub(crate) fn leave_component_body() -> LeaveBody {
    LeaveBody {
        #[cfg(debug_assertions)]
        _reset: Reset::set(|runtime| &runtime.component_body, false),
    }
}

#[cfg(debug_assertions)]
fn short_type_name(name: &str) -> String {
    let mut short = String::new();
    let mut word = String::new();
    for character in name.chars() {
        if character.is_alphanumeric() || character == '_' {
            word.push(character);
        } else if character == ':' {
            word.clear();
        } else {
            short.push_str(&word);
            word.clear();
            short.push(character);
        }
    }
    short + &word
}

#[track_caller]
pub fn check_tracked_read<T: ?Sized>() {
    #[cfg(debug_assertions)]
    if RUNTIME.with(|runtime| runtime.component_body.get()) {
        let name = short_type_name(std::any::type_name::<T>());
        panic!(
            "a component body read `{name}` with `get` or `with`, which subscribes nothing \
             because a component body runs once. Move the read into a closure, memo or effect \
             so it updates; or pass the signal or memo itself as the prop; or, if a one-time \
             snapshot is intended, use `get_untracked()` or `with_untracked()`"
        );
    }
}

pub(crate) fn probe<T>(memo: bool, f: impl FnOnce() -> T) -> Probed<T> {
    let mut f = Some(f);
    let mut value = None;
    let probe = probe_erased(memo, &mut || {
        value = Some(f.take().expect("a probe runs its function once")());
    });
    Probed {
        value: value.expect("the probe ran its function"),
        read: probe.read,
        owner: probe.owner,
    }
}

fn probe_erased(memo: bool, f: &mut dyn FnMut()) -> Probe {
    let parent = Rc::downgrade(&crate::scope::current_owner());
    let memo_depth = RUNTIME.with(|runtime| runtime.memo_depth.get());
    let _memo_depth = Reset::set(
        |runtime| &runtime.memo_depth,
        match memo {
            true => memo_depth + 1,
            false => 0,
        },
    );
    defer(|| {
        let _context = Context::enter(no_computation(), Weak::new());
        let _body = leave_component_body();
        RUNTIME.with(|runtime| {
            runtime.probe.replace(Some(Probe {
                read: Vec::new(),
                parent,
                owner: None,
            }))
        });
        if let Err(panic) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
            let owner = RUNTIME.with(|runtime| runtime.probe.take()?.owner);
            if let Some(owner) = owner {
                owner.dispose();
            }
            std::panic::resume_unwind(panic);
        }
        RUNTIME
            .with(|runtime| runtime.probe.take())
            .expect("the probe is still running")
    })
}

pub(crate) fn in_memo() -> bool {
    RUNTIME.with(|runtime| runtime.memo_depth.get() > 0)
}

/// Whether a read now subscribes the running computation: one is running and has not been
/// disposed, and the read is not `untrack`ed. For a source that keeps a subscriber list of
/// its own (`Selector`, a drag board's carries) and registers only a reader that will hear it.
pub fn tracking() -> bool {
    RUNTIME.with(|runtime| {
        runtime.probe.borrow().is_some()
            || runtime
                .observer
                .borrow()
                .upgrade()
                .is_some_and(|observer| !observer.is_disposed())
    })
}

pub(crate) fn batch<T>(f: impl FnOnce() -> T) -> T {
    let result = nested(f);
    settle();
    result
}

pub(crate) fn defer<T>(f: impl FnOnce() -> T) -> T {
    let result = nested(f);
    wake_if_pending();
    result
}

fn nested<T>(f: impl FnOnce() -> T) -> T {
    let depth = RUNTIME.with(|runtime| runtime.depth.get());
    let _depth = Reset::set(|runtime| &runtime.depth, depth + 1);
    f()
}

/// Registers the callback run when effects are queued outside any entry (a write from a
/// future or a host callback), once until the next flush, so a burst asks for one frame.
/// beui's `Context::set_waker` registers it.
pub fn wake_with(wake: impl Fn() + 'static) {
    RUNTIME.with(|runtime| runtime.waker.replace(Some(Rc::new(wake))));
}

pub(crate) fn wake_if_pending() {
    let wake = RUNTIME.with(|runtime| {
        if runtime.depth.get() != 0
            || runtime.flushing.get()
            || runtime.woken.get()
            || runtime.queue.borrow().is_empty()
        {
            return None;
        }
        let wake = runtime.waker.borrow().clone()?;
        runtime.woken.set(true);
        Some(wake)
    });
    if let Some(wake) = wake {
        wake();
    }
}

pub(crate) fn next_sequence() -> u64 {
    RUNTIME.with(|runtime| {
        let next = runtime.sequence.get() + 1;
        runtime.sequence.set(next);
        next
    })
}

pub(crate) fn enqueue(computation: &Rc<Computation>) {
    if !computation.queued.replace(true) {
        computation.queued_at.set(next_sequence());
        RUNTIME.with(|runtime| {
            runtime
                .queue
                .borrow_mut()
                .push_back(Rc::downgrade(computation))
        });
        wake_if_pending();
    }
}

pub(crate) fn settle() {
    if RUNTIME.with(|runtime| runtime.depth.get() == 0) {
        flush();
    }
}

/// Runs every queued effect now. Does nothing inside an effect, whose flush is already
/// running. Most code never calls it: entries flush when they end, and beui runs every
/// event and frame step inside one. Tests call it after a write to check what an effect
/// did.
pub fn flush() {
    if RUNTIME.with(|runtime| runtime.flushing.get()) {
        return;
    }
    let _guard = Reset::set(|runtime| &runtime.flushing, true);
    RUNTIME.with(|runtime| runtime.woken.set(false));
    let flush = next_flush();
    loop {
        let next = RUNTIME.with(|runtime| {
            runtime.removals.set(runtime.removals.get() + 1);
            let next = runtime.queue.borrow_mut().pop_front();
            match next {
                Some(next) => Some((next, true)),
                None => runtime
                    .late
                    .borrow_mut()
                    .pop_front()
                    .map(|late| (late, false)),
            }
        });
        let Some((next, may_defer)) = next else {
            let endings = RUNTIME.with(|runtime| runtime.endings.take());
            if endings.is_empty() {
                break;
            }
            endings.into_iter().for_each(|ending| ending());
            continue;
        };
        run_queued(next, flush, may_defer);
    }
}

/// Runs `ending` as the flush under way ends, or the next one, once nothing is left to run.
pub(crate) fn as_flush_ends(ending: impl FnOnce() + 'static) {
    RUNTIME.with(|runtime| runtime.endings.borrow_mut().push(Box::new(ending)));
}

pub(crate) fn flush_within(root: &Owner) {
    nested(|| run_within(root));
    let requeued = RUNTIME.with(|runtime| {
        if runtime.flushing.get() || runtime.late.borrow().is_empty() {
            return false;
        }
        let late = std::mem::take(&mut *runtime.late.borrow_mut());
        runtime.queue.borrow_mut().extend(late);
        true
    });
    if requeued {
        wake_if_pending();
    }
}

fn run_within(root: &Owner) {
    let flush = next_flush();
    let mut checked = 0;
    let mut seen = RUNTIME.with(|runtime| runtime.removals.get());
    let owned = |queued: &Weak<Computation>| {
        queued
            .upgrade()
            .is_some_and(|computation| computation.owned_within(root))
    };
    loop {
        let next = RUNTIME.with(|runtime| {
            if runtime.removals.get() != seen {
                checked = 0;
            }
            let mut queue = runtime.queue.borrow_mut();
            let found = queue.iter().skip(checked).position(owned);
            runtime.removals.set(runtime.removals.get() + 1);
            seen = runtime.removals.get();
            if let Some(at) = found {
                checked += at;
                return queue.remove(checked).map(|next| (next, true));
            }
            checked = queue.len();
            let mut late = runtime.late.borrow_mut();
            let at = late.iter().position(owned)?;
            late.remove(at).map(|late| (late, false))
        });
        let Some((next, may_defer)) = next else { break };
        run_queued(next, flush, may_defer);
    }
}

fn next_flush() -> u64 {
    RUNTIME.with(|runtime| {
        let flush = runtime.flushes.get() + 1;
        runtime.flushes.set(flush);
        flush
    })
}

fn run_queued(next: Weak<Computation>, flush: u64, may_defer: bool) {
    let Some(computation) = next.upgrade() else {
        return;
    };
    if let Some(gate) = computation.closed_gate() {
        gate.park(next);
        return;
    }
    let current = RUNTIME.with(|runtime| runtime.zone.get());
    if computation.zone != current {
        let wake = RUNTIME.with(|runtime| {
            let mut parked = runtime.parked.borrow_mut();
            if let Some((_, waiting)) = parked
                .iter_mut()
                .find(|(zone, _)| *zone == computation.zone)
            {
                waiting.push(next);
                return None;
            }
            parked.push((computation.zone, vec![next]));
            let wakes = runtime.wakes.borrow();
            let wake = wakes.iter().find(|(zone, _)| *zone == computation.zone);
            wake.map(|(_, wake)| Rc::clone(wake))
        });
        if let Some(wake) = wake {
            wake();
        }
        return;
    }
    if may_defer && computation.reads_freed() {
        RUNTIME.with(|runtime| runtime.late.borrow_mut().push_back(next));
        return;
    }
    computation.queued.set(false);
    if computation.count_run(flush) > 10_000 {
        computation.dispose();
        panic!("reactive effects did not settle after 10000 executions");
    }
    computation.refresh();
}

pub struct ZoneGuard {
    previous: u64,
}

impl Drop for ZoneGuard {
    fn drop(&mut self) {
        RUNTIME.with(|runtime| runtime.zone.set(self.previous));
        if !std::thread::panicking() {
            run_parked(self.previous);
        }
    }
}

/// Enters `zone` until the guard drops; with none entered, zone 0 is. An effect keeps the
/// zone it was created in (and passes it to effects it creates) and, when woken outside
/// it, is parked until that zone is entered again. beui gives each `Document` a zone, so a
/// signal written while another document is installed never runs this document's effects
/// outside its frame.
pub fn enter_zone(zone: u64) -> ZoneGuard {
    let previous = RUNTIME.with(|runtime| runtime.zone.replace(zone));
    run_parked(zone);
    ZoneGuard { previous }
}

fn run_parked(zone: u64) {
    let parked = RUNTIME.with(|runtime| runtime.take_parked(zone));
    if let Some(parked) = parked {
        RUNTIME.with(|runtime| runtime.queue.borrow_mut().extend(parked));
        settle();
    }
}

pub fn zone_pending(zone: u64) -> bool {
    RUNTIME.with(|runtime| {
        runtime.parked.borrow().iter().any(|(held, parked)| {
            *held == zone
                && parked
                    .iter()
                    .any(|computation| computation.strong_count() > 0)
        })
    })
}

/// Registers a callback run when `zone` parks its first effect, so a burst of writes wakes
/// it once.
pub fn wake_zone_with(zone: u64, wake: impl Fn() + 'static) {
    RUNTIME.with(|runtime| {
        let mut wakes = runtime.wakes.borrow_mut();
        wakes.retain(|(held, _)| *held != zone);
        wakes.push((zone, Rc::new(wake)));
    });
}

pub fn forget_zone(zone: u64) {
    RUNTIME.with(|runtime| {
        runtime.take_parked(zone);
        runtime.wakes.borrow_mut().retain(|(held, _)| *held != zone);
    });
}

pub(crate) fn current_zone() -> u64 {
    RUNTIME.with(|runtime| runtime.zone.get())
}
