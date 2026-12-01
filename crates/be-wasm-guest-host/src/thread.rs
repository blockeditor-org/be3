use std::{
    cell::RefCell,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use crate::{Channel, Event, Presented, Produced, Received, Wake, wakes};

pub trait Runnable {
    type Presented: Presented + Send + 'static;

    fn start(&mut self) -> Result<Produced<Self::Presented>, String>;

    fn step(&mut self, frames: Vec<Vec<u8>>) -> Result<Produced<Self::Presented>, String>;

    fn take_wake(&mut self) -> bool;

    fn on_wake(&self, wake: Wake);

    /// Hands the guest's own host a way to step it on its thread with nothing from the spawner,
    /// for answers that host gives it itself (a capability its spawner granted it, which the
    /// spawner never sees). Such a step's frames reach the spawner as `Event::Ran`.
    fn on_host_steps(&mut self, _steps: HostSteps) {}

    fn stop(&mut self);
}

/// Steps a guest on its own thread for its host's answers (`Runnable::on_host_steps`), with no
/// frames from the spawner: the guest's host puts its answers where the guest takes them in at its
/// next step, then asks for one.
#[derive(Clone)]
pub struct HostSteps(Sender<Order>);

impl HostSteps {
    /// Asks for a step, which runs as soon as the guest is free. False once the guest stopped.
    pub fn step(&self) -> bool {
        self.0.send(Order::Host).is_ok()
    }
}

/// What the guest's thread runs next: a step on the spawner's frames, or one its host asked for,
/// or nothing more, once the spawner let go of it (the guest's host may hold a sender still).
enum Order {
    Spawner(Vec<Vec<u8>>),
    Host,
    Stop,
}

pub struct Spawn {
    pub name: String,
    pub wake: Wake,
    pub waiting: Arc<AtomicBool>,
    pub interrupt: Box<dyn Fn() + Send>,
}

thread_local! {
    static STOPPING: RefCell<Vec<Stopping>> = const { RefCell::new(Vec::new()) };
}

struct Stopping {
    handle: thread::JoinHandle<()>,
    ended: Receiver<()>,
}

pub fn wait_for_workers(within: Duration) {
    let stopping = STOPPING.with(|stopping| std::mem::take(&mut *stopping.borrow_mut()));
    let deadline = Instant::now() + within;
    for thread in stopping {
        let left = deadline.saturating_duration_since(Instant::now());
        match thread.ended.recv_timeout(left) {
            Err(RecvTimeoutError::Disconnected) => {
                let _ = thread.handle.join();
            }
            Ok(()) | Err(RecvTimeoutError::Timeout) => {
                eprintln!("a guest's thread did not stop in time, so it is left running");
            }
        }
    }
}

pub struct Threaded<P> {
    steps: Sender<Order>,
    woken: Arc<AtomicBool>,
    events: Receiver<Event<P>>,
    interrupt: Box<dyn Fn() + Send>,
    thread: Option<Stopping>,
}

impl<P> Drop for Threaded<P> {
    fn drop(&mut self) {
        // The guest's own host holds a sender too (`HostSteps`), so the orders never end on
        // their own: an idle thread waiting for one hears it is done.
        let _ = self.steps.send(Order::Stop);
        (self.interrupt)();
        let Some(thread) = self.thread.take() else {
            return;
        };
        let _ = STOPPING.try_with(|stopping| {
            let mut stopping = stopping.borrow_mut();
            stopping.retain(|stopping| !stopping.handle.is_finished());
            stopping.push(thread);
        });
    }
}

impl<P: Presented> Channel for Threaded<P> {
    type Presented = P;

    fn step(&mut self, frames: Vec<Vec<u8>>) -> bool {
        self.steps.send(Order::Spawner(frames)).is_ok()
    }

    fn receive(&mut self) -> Received<P> {
        match self.events.try_recv() {
            Ok(event) => Received::Event(event),
            Err(TryRecvError::Empty) => Received::Empty,
            Err(TryRecvError::Disconnected) => Received::Stopped,
        }
    }

    fn take_woken(&mut self) -> bool {
        self.woken.swap(false, Ordering::AcqRel)
    }

    fn wait(&mut self, timeout: Duration) -> Option<Received<P>> {
        Some(match self.events.recv_timeout(timeout) {
            Ok(event) => Received::Event(event),
            Err(RecvTimeoutError::Timeout) => Received::Empty,
            Err(RecvTimeoutError::Disconnected) => Received::Stopped,
        })
    }
}

pub fn spawn<R: Runnable + 'static>(
    options: Spawn,
    load: impl FnOnce() -> Result<R, String> + Send + 'static,
) -> Result<Threaded<R::Presented>, String> {
    let Spawn {
        name,
        wake,
        waiting,
        interrupt,
    } = options;
    let (steps, orders) = mpsc::channel();
    let host_steps = HostSteps(steps.clone());
    let (reports, events) = mpsc::channel();
    let (ending, ended) = mpsc::channel();
    let woken = Arc::new(AtomicBool::new(false));
    let guest_wake: Wake = {
        let woken = Arc::clone(&woken);
        let wake = Arc::clone(&wake);
        Arc::new(move || {
            woken.store(true, Ordering::Release);
            wake();
        })
    };
    let handle = thread::Builder::new()
        .name(name)
        .spawn(move || {
            let _ending: Sender<()> = ending;
            let failed = reports.clone();
            let failing = Arc::clone(&wake);
            // Contained, so a host's panic hook hears it as the guest's failure, which it is
            // reported as, rather than a crash of the whole host.
            let ran = be_wasm_panic::contain(move || {
                run(load, guest_wake, host_steps, orders, reports, wake, waiting);
            });
            if let Err(panic) = ran {
                let _ = failed.send(Event::Failed(format!(
                    "be-host failed while running it: {panic}"
                )));
                crate::bell::ring();
                failing();
            }
        })
        .map_err(|error| format!("the guest's thread could not start: {error}"))?;
    Ok(Threaded {
        steps,
        woken,
        events,
        interrupt,
        thread: Some(Stopping { handle, ended }),
    })
}

fn run<R: Runnable>(
    load: impl FnOnce() -> Result<R, String>,
    guest_wake: Wake,
    host_steps: HostSteps,
    orders: Receiver<Order>,
    reports: Sender<Event<R::Presented>>,
    wake: Wake,
    waiting: Arc<AtomicBool>,
) {
    let report = |event: Event<R::Presented>, woken: bool| {
        let quiet = event.quiet(woken);
        let sent = reports.send(event).is_ok();
        crate::bell::ring();
        if wakes(quiet, &waiting) {
            wake();
        }
        sent
    };
    let mut guest = match load() {
        Ok(mut guest) => {
            guest.on_wake(guest_wake);
            guest.on_host_steps(host_steps);
            guest
        }
        Err(error) => {
            report(Event::Failed(error), true);
            return;
        }
    };
    match guest.start() {
        Ok(produced) => {
            if !report(Event::Ready(produced), true) {
                return;
            }
        }
        Err(error) => {
            report(Event::Failed(error), true);
            return;
        }
    }
    for order in orders {
        let event = match order {
            Order::Spawner(frames) => guest.step(frames).map(Event::Stepped),
            Order::Host => guest.step(Vec::new()).map(Event::Ran),
            Order::Stop => break,
        }
        .unwrap_or_else(Event::Failed);
        let woken = guest.take_wake();
        let failed = matches!(event, Event::Failed(_));
        if !report(event, woken) || failed {
            return;
        }
    }
    guest.stop();
}
