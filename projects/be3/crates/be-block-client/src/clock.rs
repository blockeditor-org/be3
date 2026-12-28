use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
    task::{Context, Poll, Waker},
    time::Duration,
};

#[derive(Clone, Default)]
pub struct Clock(Kind);

#[derive(Clone, Default)]
enum Kind {
    #[default]
    Real,
    Manual(Arc<Mutex<Hand>>),
}

#[derive(Default)]
struct Hand {
    now: Duration,
    sleepers: Vec<Waker>,
    /// Whether a wait for something the clock's holder is not moving it for may move it on.
    driven: bool,
}

impl Clock {
    pub fn real() -> Self {
        Self(Kind::Real)
    }

    pub fn manual() -> Self {
        Self(Kind::Manual(Arc::default()))
    }

    /// A manual clock that a host test's waits may move on (`be_host_stack::wait_until`): to the
    /// moment the stack waits on to reconnect, which no one else would move it to. `manual` is
    /// for tests that move the clock themselves, where a wait must never do it.
    pub fn driven() -> Self {
        Self(Kind::Manual(Arc::new(Mutex::new(Hand {
            driven: true,
            ..Hand::default()
        }))))
    }

    /// Whether a wait on the stack may move this clock on.
    pub fn is_driven(&self) -> bool {
        match &self.0 {
            Kind::Real => false,
            Kind::Manual(hand) => hand.lock().unwrap_or_else(PoisonError::into_inner).driven,
        }
    }

    /// Whether this is the system's clock rather than one a test moves.
    pub fn is_real(&self) -> bool {
        matches!(self.0, Kind::Real)
    }

    pub fn same(&self, other: &Clock) -> bool {
        match (&self.0, &other.0) {
            (Kind::Real, Kind::Real) => true,
            (Kind::Manual(one), Kind::Manual(other)) => Arc::ptr_eq(one, other),
            _ => false,
        }
    }

    pub fn now(&self) -> Duration {
        match &self.0 {
            Kind::Real => real::now(),
            Kind::Manual(hand) => hand.lock().unwrap_or_else(PoisonError::into_inner).now,
        }
    }

    pub fn at(&self, instant: std::time::Instant) -> Duration {
        match &self.0 {
            Kind::Real => {
                // Both clocks read together once: read at each call, a pause between the two
                // would place the instant that much off.
                static READ: std::sync::OnceLock<(std::time::Instant, Duration)> =
                    std::sync::OnceLock::new();
                let (read, now) = *READ.get_or_init(|| (std::time::Instant::now(), real::now()));
                match instant.checked_duration_since(read) {
                    Some(after) => now + after,
                    None => now.saturating_sub(read - instant),
                }
            }
            Kind::Manual(_) => self.now(),
        }
    }

    pub fn advance(&self, by: Duration) {
        let Kind::Manual(hand) = &self.0 else {
            panic!("only a manual clock can be moved on");
        };
        let sleepers = {
            let mut hand = hand.lock().unwrap_or_else(PoisonError::into_inner);
            hand.now += by;
            std::mem::take(&mut hand.sleepers)
        };
        for sleeper in sleepers {
            sleeper.wake();
        }
    }

    pub fn sleep(&self, duration: Duration) -> Sleep {
        self.sleep_until(self.now() + duration)
    }

    pub fn sleep_until(&self, at: Duration) -> Sleep {
        match &self.0 {
            Kind::Real => Sleep(Wait::Real(real::sleep_until(at))),
            Kind::Manual(hand) => Sleep(Wait::Manual {
                hand: Arc::clone(hand),
                at,
            }),
        }
    }
}

pub struct Sleep(Wait);

enum Wait {
    Real(real::Sleep),
    Manual {
        hand: Arc<Mutex<Hand>>,
        at: Duration,
    },
}

impl Future for Sleep {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        match &mut self.get_mut().0 {
            Wait::Real(sleep) => Pin::new(sleep).poll(context),
            Wait::Manual { hand, at } => {
                let mut hand = hand.lock().unwrap_or_else(PoisonError::into_inner);
                if hand.now >= *at {
                    return Poll::Ready(());
                }
                if !hand
                    .sleepers
                    .iter()
                    .any(|sleeper| sleeper.will_wake(context.waker()))
                {
                    hand.sleepers.push(context.waker().clone());
                }
                Poll::Pending
            }
        }
    }
}

/// A sleep kept from one wait to the next, for a loop that works out its next deadline each pass:
/// most deadlines only move later (a quiet spell starts over at every message), and starting a
/// sleep and ending it costs a guest two calls to its host.
pub struct Alarm {
    clock: Clock,
    /// When the sleep under way ends, which may be before the deadline waited for now.
    set: Option<(Duration, Sleep)>,
}

impl Alarm {
    pub fn new(clock: Clock) -> Self {
        Self { clock, set: None }
    }

    /// Ready once `at` passed, and never with none.
    pub async fn passed(&mut self, at: Option<Duration>) {
        let Some(at) = at else {
            return std::future::pending().await;
        };
        loop {
            let (set, sleep) = match &mut self.set {
                Some(set) if set.0 <= at => set,
                set => set.insert((at, self.clock.sleep_until(at))),
            };
            sleep.await;
            let set = *set;
            self.set = None;
            if set == at {
                return;
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod real {
    use std::{sync::OnceLock, time::Duration};

    pub(super) type Sleep = std::pin::Pin<Box<tokio::time::Sleep>>;

    fn origin() -> std::time::Instant {
        static ORIGIN: OnceLock<std::time::Instant> = OnceLock::new();
        *ORIGIN.get_or_init(std::time::Instant::now)
    }

    pub(super) fn now() -> Duration {
        origin().elapsed()
    }

    pub(super) fn sleep_until(at: Duration) -> Sleep {
        Box::pin(tokio::time::sleep_until(tokio::time::Instant::from_std(
            origin() + at,
        )))
    }
}

/// In a guest (projects/be3/crates/be-block-client in the block stack's instance), sleeping is the
/// `timers` capability its spawner granted it, on the monotonic clock WASI reads to it.
#[cfg(be_guest)]
mod real {
    use std::{future::Future, pin::Pin, sync::OnceLock, time::Duration};

    pub(super) type Sleep = Pin<Box<dyn Future<Output = ()>>>;

    /// The monotonic clock in nanoseconds, as WASI reads it and `sleep-until` counts on.
    fn monotonic() -> u64 {
        // unsafe(ffi)
        #[link(wasm_import_module = "wasi_snapshot_preview1")]
        unsafe extern "C" {
            fn clock_time_get(clock: u32, precision: u64, time: *mut u64) -> u16;
        }
        const MONOTONIC: u32 = 1;
        let mut time = 0;
        // Writes the time into `time`, which outlives the call.
        // unsafe(ffi)
        unsafe { clock_time_get(MONOTONIC, 1, &mut time) };
        time
    }

    fn origin() -> u64 {
        static ORIGIN: OnceLock<u64> = OnceLock::new();
        *ORIGIN.get_or_init(monotonic)
    }

    pub(super) fn now() -> Duration {
        Duration::from_nanos(monotonic().saturating_sub(origin()))
    }

    pub(super) fn sleep_until(at: Duration) -> Sleep {
        let until = origin().saturating_add(u64::try_from(at.as_nanos()).unwrap_or(u64::MAX));
        let slept = be_wasm_capabilities_api::timers::guest::sleep_until(until);
        // A sleep its host refused (no timers were granted) never fires, rather than firing at
        // once and having whoever waits on it spin; it says so once.
        Box::pin(async move {
            if let Err(error) = slept.await {
                static TOLD: std::sync::Once = std::sync::Once::new();
                TOLD.call_once(|| {
                    eprintln!("this guest cannot sleep, its host answered {error:?}")
                });
                std::future::pending::<()>().await;
            }
        })
    }
}

#[cfg(all(target_arch = "wasm32", not(be_guest)))]
mod real {
    use std::{
        future::Future,
        pin::Pin,
        task::{Context, Poll},
        time::Duration,
    };

    use wasm_bindgen::{JsValue, prelude::wasm_bindgen};
    use wasm_bindgen_futures::JsFuture;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = setTimeout)]
        fn set_timeout(handler: &js_sys::Function, milliseconds: f64) -> JsValue;
        #[wasm_bindgen(js_name = clearTimeout)]
        fn clear_timeout(id: &JsValue);
        #[wasm_bindgen(js_namespace = performance, js_name = now)]
        fn performance_now() -> f64;
    }

    fn time_origin() -> f64 {
        thread_local! {
            static ORIGIN: f64 = js_sys::Reflect::get(&js_sys::global(), &"performance".into())
                .and_then(|performance| js_sys::Reflect::get(&performance, &"timeOrigin".into()))
                .ok()
                .and_then(|origin| origin.as_f64())
                .unwrap_or_default();
        }
        ORIGIN.with(|origin| *origin)
    }

    pub(super) struct Sleep {
        id: JsValue,
        fired: JsFuture,
    }

    pub(super) fn now() -> Duration {
        Duration::from_secs_f64((time_origin() + performance_now()).max(0.0) / 1000.0)
    }

    pub(super) fn sleep_until(at: Duration) -> Sleep {
        let wait = at.saturating_sub(now()).as_secs_f64() * 1000.0;
        let mut id = JsValue::UNDEFINED;
        let promise = js_sys::Promise::new(&mut |resolve, _| {
            id = set_timeout(&resolve, wait);
        });
        Sleep {
            id,
            fired: JsFuture::from(promise),
        }
    }

    impl Future for Sleep {
        type Output = ();

        fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
            Pin::new(&mut self.fired).poll(context).map(|_| ())
        }
    }

    impl Drop for Sleep {
        fn drop(&mut self) {
            clear_timeout(&self.id);
        }
    }
}

#[cfg(test)]
mod tests;
