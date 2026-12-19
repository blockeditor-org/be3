//! A tokio runtime the scheduler polls (projects/be3/guides/test_host.md, The server inside):
//! be-server, or anything else async, run on the test's own thread, polled until nothing in it
//! is ready, on a clock that moves only when the scheduler moves it.
//!
//! It is a current-thread runtime with its time paused. tokio moves a paused clock on by itself
//! when its thread would park with nothing ready (auto-advance), to the next timer due; here it
//! parks only while `advance_to` moves it: otherwise, just before it would, a hook wakes the
//! future `run` polls, which answers that nothing is ready. Its clock then moves only by
//! `advance_to`, from the scheduler's, from one timer to the next as tokio does.

use std::{
    future::Future,
    pin::pin,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    task::{Context, Poll, Wake, Waker},
    time::Duration,
};

/// The runtime, and its clock's time since it started.
pub struct Polled {
    runtime: tokio::runtime::Runtime,
    idle: Arc<Idle>,
    /// Threads the runtime started: none, as long as nothing in it asks tokio for a blocking
    /// thread (be-server runs its blocking work in place on a current-thread runtime).
    threads: Arc<AtomicUsize>,
    now: Duration,
    /// How many times it was polled until nothing was ready (`settle`): once a round, which a
    /// network in memory holds a late answer by (be-host-server's `Link`).
    ticks: tokio::sync::watch::Sender<u64>,
}

/// What the runtime's park hook tells the future `run` polls.
#[derive(Default)]
struct Idle {
    /// Whether the runtime came to park since `run`'s future last looked.
    parked: AtomicBool,
    /// Whether `advance_to` moves the clock, which a park then does (auto-advance).
    advancing: AtomicBool,
    /// The waker of `run`'s future, which the hook wakes so the runtime does not park.
    waker: Mutex<Option<Waker>>,
}

impl Idle {
    fn park(&self) {
        if self.advancing.load(Ordering::SeqCst) {
            return;
        }
        self.parked.store(true, Ordering::SeqCst);
        if let Some(waker) = self
            .waker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            waker.wake();
        }
    }
}

impl Default for Polled {
    fn default() -> Self {
        Self::new()
    }
}

impl Polled {
    pub fn new() -> Self {
        let idle = Arc::new(Idle::default());
        let threads = Arc::new(AtomicUsize::new(0));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .on_thread_park({
                let idle = Arc::clone(&idle);
                move || idle.park()
            })
            .on_thread_start({
                let threads = Arc::clone(&threads);
                move || {
                    threads.fetch_add(1, Ordering::SeqCst);
                }
            })
            .build()
            .expect("the polled runtime starts");
        Self {
            runtime,
            idle,
            threads,
            now: Duration::ZERO,
            ticks: tokio::sync::watch::channel(0).0,
        }
    }

    /// Starts `future` as a task of the runtime; it runs as `run`, `settle` and `advance_to`
    /// poll the runtime.
    pub fn spawn<F>(&self, future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.runtime.spawn(future)
    }

    /// Polls `future` and every task ready beside it until it is done, or until nothing is
    /// ready (None), with the clock where it is.
    pub fn run<F: Future>(&mut self, future: F) -> Option<F::Output> {
        let idle = Arc::clone(&self.idle);
        self.runtime.block_on(UntilIdle {
            future: pin!(future),
            idle,
            inner_woken: Arc::new(Woken::default()),
            first: true,
            yielded: false,
        })
    }

    /// Polls the runtime until nothing in it is ready.
    pub fn settle(&mut self) {
        self.ticks.send_modify(|ticks| *ticks += 1);
        self.run(std::future::pending::<()>());
    }

    /// Counts its polls until nothing is ready (`settle`), once a round.
    pub fn ticks(&self) -> tokio::sync::watch::Receiver<u64> {
        self.ticks.subscribe()
    }

    /// Moves the clock to `at` since the runtime started (never back), polling until nothing
    /// is ready at each timer due on the way, each at its own moment, and at `at`.
    pub fn advance_to(&mut self, at: Duration) {
        if at > self.now {
            let by = at - self.now;
            self.now = at;
            // A sleep until `at`, which the runtime parks for: each park moves the clock to the
            // next timer due, which runs what it wakes before the next.
            self.idle.advancing.store(true, Ordering::SeqCst);
            self.runtime.block_on(async move {
                tokio::time::sleep_until(tokio::time::Instant::now() + by).await;
            });
            self.idle.advancing.store(false, Ordering::SeqCst);
        }
        self.settle();
    }

    /// The clock's time since the runtime started.
    pub fn now(&self) -> Duration {
        self.now
    }

    /// How many threads the runtime started (`Polled::threads`).
    pub fn threads_started(&self) -> usize {
        self.threads.load(Ordering::SeqCst)
    }

    /// The runtime's handle, to enter it or spawn on it from elsewhere on this thread.
    pub fn handle(&self) -> &tokio::runtime::Handle {
        self.runtime.handle()
    }
}

/// Whether the future `run` polls was woken by its own wakers.
#[derive(Default)]
struct Woken(AtomicBool, Mutex<Option<Waker>>);

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.store(true, Ordering::SeqCst);
        if let Some(waker) = self
            .1
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
        {
            waker.wake_by_ref();
        }
    }
}

/// `future`, done with None once the runtime has nothing ready.
struct UntilIdle<'a, F: Future> {
    future: std::pin::Pin<&'a mut F>,
    idle: Arc<Idle>,
    inner_woken: Arc<Woken>,
    first: bool,
    /// Whether it yielded once since the runtime last came to park: a yield lets the runtime's
    /// drivers fire the timers already due, which a park it skips would have.
    yielded: bool,
}

impl<F: Future> Future for UntilIdle<'_, F> {
    type Output = Option<F::Output>;

    fn poll(mut self: std::pin::Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let this = &mut *self;
        *this
            .inner_woken
            .1
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(context.waker().clone());
        *this
            .idle
            .waker
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(context.waker().clone());
        if this.first || this.inner_woken.0.swap(false, Ordering::SeqCst) {
            this.first = false;
            let waker = Waker::from(Arc::clone(&this.inner_woken));
            if let Poll::Ready(output) = this.future.as_mut().poll(&mut Context::from_waker(&waker))
            {
                return Poll::Ready(Some(output));
            }
            // What it did may have readied tasks: only a park after this says nothing is.
            this.idle.parked.store(false, Ordering::SeqCst);
            this.yielded = false;
            return Poll::Pending;
        }
        if !this.idle.parked.swap(false, Ordering::SeqCst) {
            return Poll::Pending;
        }
        if !this.yielded {
            this.yielded = true;
            // Deferred to the runtime's next turn, which polls its drivers without parking.
            let mut yielding = pin!(tokio::task::yield_now());
            let _ = yielding.as_mut().poll(context);
            return Poll::Pending;
        }
        Poll::Ready(None)
    }
}
