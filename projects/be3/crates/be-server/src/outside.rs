//! What the server takes from outside itself: randomness (ids, secrets, tokens, keys) and the
//! time of day. A deployed server takes both from the system; a server a test runs in process
//! (projects/be3/guides/test_host.md, The server inside) takes them from a seed and from
//! tokio's clock, which the test moves, so two runs send a client the same bytes.
//!
//! The store holds its server's (`ServerStore::outside`), and its jobs run with it as the
//! current one ([`current`]), which the functions they call read; async code reads the store's.

use std::{
    cell::{Cell, RefCell},
    sync::{Arc, Mutex, OnceLock, PoisonError},
};

use rand::{RngCore, SeedableRng, TryRngCore, rngs::StdRng};
use uuid::Uuid;

#[derive(Clone)]
pub struct Outside {
    random: Random,
    clock: Clock,
}

#[derive(Clone)]
enum Random {
    System,
    Seeded(Arc<Mutex<StdRng>>),
}

#[derive(Clone)]
enum Clock {
    /// `be_block_commit::now_milliseconds`: the system's, or a test's pinned or shifted one.
    System,
    /// `starts_at` when tokio's clock first read, and on with tokio's clock from then.
    Tokio {
        starts_at: i64,
        started: Arc<OnceLock<tokio::time::Instant>>,
    },
}

impl std::fmt::Debug for Outside {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self.random {
            Random::System => "Outside::SYSTEM",
            Random::Seeded(_) => "Outside::seeded",
        })
    }
}

impl Outside {
    /// The system's randomness and time of day.
    pub const SYSTEM: Self = Self {
        random: Random::System,
        clock: Clock::System,
    };

    /// Randomness drawn from `seed`, and a time of day that reads `starts_at` (milliseconds
    /// since the epoch) when first read and moves on with tokio's clock, for a server a test
    /// runs in process on a current-thread runtime whose time it moves. Such a server runs its
    /// file work in place, on that thread.
    pub fn seeded(seed: u64, starts_at: i64) -> Self {
        Self {
            random: Random::Seeded(Arc::new(Mutex::new(StdRng::seed_from_u64(seed)))),
            clock: Clock::Tokio {
                starts_at,
                started: Arc::default(),
            },
        }
    }

    /// Randomness drawn from `seed` on this one's clock: a store handle beside a seeded server
    /// (a test's, which makes accounts and signs devices in) keeps the server's time of day
    /// whenever each first reads it.
    pub fn with_seed(&self, seed: u64) -> Self {
        Self {
            random: Random::Seeded(Arc::new(Mutex::new(StdRng::seed_from_u64(seed)))),
            clock: self.clock.clone(),
        }
    }

    pub(crate) fn fill(&self, bytes: &mut [u8]) {
        match &self.random {
            Random::System => rand::rngs::OsRng
                .try_fill_bytes(bytes)
                .expect("the operating system has entropy"),
            Random::Seeded(seeded) => seeded
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .fill_bytes(bytes),
        }
    }

    /// 256 random bits. Every token, link, cookie and key the server makes comes from here;
    /// ids, and codes people type, which have their own alphabets, do not.
    pub(crate) fn secret_bytes(&self) -> [u8; 32] {
        let mut bytes = [0; 32];
        self.fill(&mut bytes);
        bytes
    }

    /// [`Outside::secret_bytes`] in lowercase hex, for tokens, links and cookies.
    pub(crate) fn secret(&self) -> String {
        be_block_store::Hash::from_bytes(self.secret_bytes()).to_hex()
    }

    /// A random (version 4) id.
    pub(crate) fn uuid(&self) -> Uuid {
        let mut bytes = [0; 16];
        self.fill(&mut bytes);
        uuid::Builder::from_random_bytes(bytes).into_uuid()
    }

    /// Whether the server runs its file work in place rather than on tokio's blocking pool: a
    /// seeded one runs in process, on the one thread a test polls (`store::blocking`).
    pub(crate) fn in_place(&self) -> bool {
        matches!(self.random, Random::Seeded(_))
    }

    /// The time commits are stamped with and retention reads, in milliseconds since the epoch:
    /// `be_block_commit::now_milliseconds` (the system's, or a test's pinned or shifted one).
    pub(crate) fn commit_milliseconds(&self) -> i64 {
        match &self.clock {
            Clock::System => be_block_commit::now_milliseconds(),
            Clock::Tokio { .. } => self.tokio_milliseconds(),
        }
    }

    /// The system's time of day, in milliseconds since the epoch, which sessions, codes and
    /// links expire by.
    pub(crate) fn system_milliseconds(&self) -> i64 {
        match &self.clock {
            Clock::System => std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| {
                    i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
                }),
            Clock::Tokio { .. } => self.tokio_milliseconds(),
        }
    }

    /// [`Outside::system_milliseconds`] in seconds.
    pub(crate) fn system_seconds(&self) -> i64 {
        self.system_milliseconds().div_euclid(1000)
    }

    fn tokio_milliseconds(&self) -> i64 {
        let Clock::Tokio { starts_at, started } = &self.clock else {
            unreachable!("only a seeded clock follows tokio's");
        };
        let now = tokio::time::Instant::now();
        let elapsed = now.duration_since(*started.get_or_init(|| now));
        starts_at.saturating_add(i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
    }
}

thread_local! {
    static CURRENT: RefCell<Option<Outside>> = const { RefCell::new(None) };
    /// How many seeded stores were opened on this thread and are still held ([`SeededHere`]).
    static SEEDED_HERE: Cell<usize> = const { Cell::new(0) };
}

/// Counts a seeded store opened on this thread while it is held: a seeded server runs on the
/// one thread a test polls, so a read of [`current`] outside a store job there would draw from
/// the system unnoticed.
pub(crate) struct SeededHere(bool);

impl SeededHere {
    pub(crate) fn of(outside: &Outside) -> Self {
        let seeded = matches!(outside.random, Random::Seeded(_));
        if seeded {
            SEEDED_HERE.with(|here| here.set(here.get() + 1));
        }
        Self(seeded)
    }
}

impl Drop for SeededHere {
    fn drop(&mut self) {
        if self.0 {
            SEEDED_HERE.with(|here| here.set(here.get().saturating_sub(1)));
        }
    }
}

/// The outside of the store job running on this thread ([`scoped`]), or the system's. Outside
/// a job on a thread that holds a seeded store, a read is a bug: async code reads the store's
/// (`ServerStore::outside`).
pub(crate) fn current() -> Outside {
    CURRENT
        .with(|current| current.borrow().clone())
        .unwrap_or_else(|| {
            debug_assert!(
                SEEDED_HERE.with(Cell::get) == 0,
                "the server read the outside outside a store job beside a seeded store, which \
                 would draw from the system: read the store's (`ServerStore::outside`)"
            );
            Outside::SYSTEM
        })
}

/// Runs `work` with `outside` as the [`current`] one.
pub(crate) fn scoped<R>(outside: &Outside, work: impl FnOnce() -> R) -> R {
    struct Restore(Option<Outside>);
    impl Drop for Restore {
        fn drop(&mut self) {
            CURRENT.with(|current| *current.borrow_mut() = self.0.take());
        }
    }
    let _restore = Restore(CURRENT.with(|current| current.replace(Some(outside.clone()))));
    work()
}
