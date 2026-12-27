use std::{
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use be_wasm_host::tape::{self, Answer, Call, Called, Loading, Tape};
use be_wasm_ops::{MethodId, Secrecy, secrecy};

use crate::{
    hash::Hash,
    log::{Entry, Header},
    logs,
};

/// How many bytes wait for the thread before it is asked to write them at once.
const PROMPT: usize = 256 * 1024;
/// How many may, before the guests that add more are recorded no more.
const BEHIND: usize = 32 << 20;
/// The name of the root, through which every other guest hears the person.
const ROOT: &str = "root";

pub(crate) fn lock<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Why a guest is recorded no more until it starts again. What came before is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LeftOut {
    /// It was given a secret, or shows where one is typed.
    Secret,
    /// Its recording is as long as one may be.
    Long,
    /// It was given more than the thread could write.
    Behind,
    /// The disk did not take it.
    Unwritten,
}

impl LeftOut {
    pub(crate) fn why(self) -> &'static str {
        match self {
            Self::Secret => "a secret",
            Self::Long => "too long",
            Self::Behind => "too much at once",
            Self::Unwritten => "the disk refused it",
        }
    }
}

/// What the recorder's guests ask of whoever writes what is recorded.
pub(crate) trait Writes: Send + Sync {
    /// Has everything recorded written within a second, or `now`.
    fn write_soon(&self, now: bool);
    /// Which guests are left out changed.
    fn left_out(&self);
    /// `guests` were given a secret as plain input: everything kept of them goes.
    fn forget(&self, guests: Vec<Arc<Guest>>);
    /// `guest` failed.
    fn failed(&self, guest: &str, why: &str);
}

/// The guests recorded in this run, those that ended among them.
#[derive(Default)]
pub(crate) struct Guests {
    all: Mutex<Vec<Arc<Guest>>>,
    /// Whether recording was turned off, after which no guest joins them.
    over: AtomicBool,
    /// How many were ever loaded, which numbers them.
    loaded: AtomicUsize,
    /// How many bytes wait to be written, and the most that did.
    waiting: AtomicUsize,
    most: AtomicUsize,
    steps: AtomicUsize,
    /// Whether the thread was asked to write, and at once.
    asked: AtomicBool,
    prompted: AtomicBool,
}

/// One guest, from its start.
pub(crate) struct Guest {
    /// What its files' names begin with (`logs`).
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) module: String,
    /// When it began, by its wall clock.
    pub(crate) at: Duration,
    log: Mutex<Log>,
}

#[derive(Default)]
struct Log {
    written: Vec<u8>,
    /// Where in `written` the files before the current one end.
    ends: Vec<usize>,
    /// The number of the file being written, and whether anything is of it.
    part: usize,
    begun: bool,
    /// The imports called since the last entry, which answered nothing.
    passed: u64,
    steps: u64,
    /// How many bytes the disk holds of it.
    kept: u64,
    left_out: Option<LeftOut>,
    /// Nothing is kept of it, and nothing will be.
    gone: bool,
    ended: bool,
}

/// What a report says of a guest.
#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
pub(crate) struct Recorded {
    pub(crate) guest: String,
    /// The SHA-256 of its module.
    pub(crate) module: String,
    /// When it began, in nanoseconds since the Unix epoch.
    pub(crate) began: u64,
    /// The files that hold it, in order, each zstd frames; none where nothing is kept.
    pub(crate) files: Vec<String>,
    /// How many steps it had begun; none where only its files tell.
    pub(crate) steps: Option<u64>,
    /// Why it is recorded no further, if it is not.
    pub(crate) left_out: Option<String>,
}

impl Log {
    fn pass(&mut self) {
        if self.passed > 0 {
            let passed = std::mem::take(&mut self.passed);
            self.write(&Entry::Passed(passed));
        }
    }

    fn write(&mut self, entry: &Entry<'_>) {
        entry.write(&mut self.written);
        self.begun = true;
    }

    fn records(&self) -> bool {
        self.left_out.is_none() && !self.gone
    }
}

impl Guest {
    fn new(run: u64, number: usize, loading: &Loading<'_>) -> Self {
        let mut log = Log {
            begun: true,
            ..Log::default()
        };
        Header {
            name: loading.name.to_owned(),
            module: loading.module,
            memory_limit: loading.memory_limit,
            at: loading.at,
        }
        .write(&mut log.written);
        Self {
            id: logs::guest(run, number),
            name: loading.name.to_owned(),
            module: hex(&loading.module),
            at: loading.at,
            log: Mutex::new(log),
        }
    }

    /// Whether it still runs, if anything is kept of it.
    pub(crate) fn runs(&self) -> Option<bool> {
        let log = lock(&self.log);
        (!log.gone).then_some(!log.ended)
    }

    /// Counts `bytes` more that the disk holds of it, and answers how many it does.
    pub(crate) fn kept(&self, bytes: u64) -> u64 {
        let mut log = lock(&self.log);
        log.kept += bytes;
        log.kept
    }

    /// Records it no more, unless that is so already, and answers whether this changed why.
    pub(crate) fn leave_out(&self, why: LeftOut) -> bool {
        let mut log = lock(&self.log);
        if log.left_out == Some(LeftOut::Secret) || log.left_out == Some(why) {
            return false;
        }
        log.left_out = Some(why);
        true
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl Guests {
    pub(crate) fn all(&self) -> Vec<Arc<Guest>> {
        lock(&self.all).clone()
    }

    /// Nothing more is recorded of them.
    pub(crate) fn end(&self) {
        let all = lock(&self.all);
        self.over.store(true, Ordering::SeqCst);
        self.forget(&all);
    }

    /// Keeps nothing of `guests` here, nor ever will.
    fn forget(&self, guests: &[Arc<Guest>]) {
        for guest in guests {
            let mut log = lock(&guest.log);
            log.gone = true;
            log.passed = 0;
            log.ends.clear();
            let waited = std::mem::take(&mut log.written).len();
            self.waiting.fetch_sub(waited, Ordering::Relaxed);
        }
    }

    /// Each guest that runs and is recorded no more, and why.
    pub(crate) fn left_out(&self) -> Vec<String> {
        let mut said = Vec::new();
        for guest in self.all() {
            let log = lock(&guest.log);
            if let (false, Some(why)) = (log.ended, log.left_out) {
                said.push(format!("{} ({})", guest.name, why.why()));
            }
        }
        said
    }

    /// Whether a guest that runs may show or hold a secret.
    pub(crate) fn private(&self) -> bool {
        self.all().iter().any(|guest| {
            let log = lock(&guest.log);
            !log.ended && log.left_out == Some(LeftOut::Secret)
        })
    }

    /// When the first of what is kept began, since the epoch.
    pub(crate) fn since(&self) -> Option<Duration> {
        let all = lock(&self.all);
        let kept = all.iter().filter(|guest| !lock(&guest.log).gone);
        kept.map(|guest| guest.at).min()
    }

    /// Ends each guest's file here, and says what is of each up to now.
    pub(crate) fn mark(&self) -> Vec<Recorded> {
        let all = self.all();
        let marked = all.iter().map(|guest| {
            let mut log = lock(&guest.log);
            let before = log.written.len();
            log.pass();
            self.waiting
                .fetch_add(log.written.len() - before, Ordering::Relaxed);
            if log.begun {
                let end = log.written.len();
                log.ends.push(end);
                log.part += 1;
                log.begun = false;
            }
            let files = match log.gone {
                true => 0..0,
                false => 0..log.part,
            };
            Recorded {
                guest: guest.name.clone(),
                module: guest.module.clone(),
                began: nanos(guest.at),
                files: files.map(|part| logs::file(&guest.id, part)).collect(),
                steps: Some(log.steps),
                left_out: log.left_out.map(|why| why.why().to_owned()),
            }
        });
        marked.collect()
    }

    /// Hands `write` what waits to be written: each guest, the number of its file, and what is to
    /// be appended to that.
    pub(crate) fn take(&self, mut write: impl FnMut(&Guest, usize, &[u8])) {
        self.asked.store(false, Ordering::SeqCst);
        self.prompted.store(false, Ordering::SeqCst);
        for guest in self.all() {
            let mut log = lock(&guest.log);
            let written = std::mem::take(&mut log.written);
            let ends = std::mem::take(&mut log.ends);
            let first = log.part - ends.len();
            drop(log);
            self.waiting.fetch_sub(written.len(), Ordering::Relaxed);
            let mut from = 0;
            for (after, end) in ends.into_iter().chain([written.len()]).enumerate() {
                if end > from {
                    write(&guest, first + after, &written[from..end]);
                }
                from = end;
            }
        }
    }

    /// Steps begun, and the most bytes that waited.
    pub(crate) fn cost(&self) -> (usize, usize) {
        (
            self.steps.load(Ordering::Relaxed),
            self.most.load(Ordering::Relaxed),
        )
    }
}

/// Records the guests of the host it is given to (`be_wasm_host::Host::with_recorder`).
pub(crate) struct Recorder {
    pub(crate) run: u64,
    pub(crate) guests: Arc<Guests>,
    pub(crate) writes: Arc<dyn Writes>,
}

impl tape::Recorder for Recorder {
    fn tape(&self, loading: Loading<'_>) -> Option<Box<dyn Tape>> {
        let number = self.guests.loaded.fetch_add(1, Ordering::Relaxed);
        let guest = Arc::new(Guest::new(self.run, number, &loading));
        let mut all = lock(&self.guests.all);
        if self.guests.over.load(Ordering::SeqCst) {
            return None;
        }
        let header = lock(&guest.log).written.len();
        self.guests.waiting.fetch_add(header, Ordering::Relaxed);
        all.push(Arc::clone(&guest));
        drop(all);
        let began = Instant::now();
        Some(Box::new(Recording {
            guest,
            guests: Arc::clone(&self.guests),
            writes: Arc::clone(&self.writes),
            private: false,
            began,
            step: began,
            hash: Hash::default(),
            calling: None,
        }))
    }
}

struct Recording {
    guest: Arc<Guest>,
    guests: Arc<Guests>,
    writes: Arc<dyn Writes>,
    /// Whether it was left out for a secret, after which nothing of it is heard.
    private: bool,
    began: Instant,
    /// When its step began.
    step: Instant,
    hash: Hash,
    /// The import it called, until that is answered.
    calling: Option<MethodId>,
}

impl Recording {
    fn write(&self, entry: &Entry<'_>) {
        let mut log = lock(&self.guest.log);
        if !log.records() {
            return;
        }
        let guests = &self.guests;
        if guests.waiting.load(Ordering::Relaxed) >= BEHIND {
            drop(log);
            return self.leave_out(LeftOut::Behind);
        }
        if let Entry::Began { .. } = entry {
            log.steps += 1;
            guests.steps.fetch_add(1, Ordering::Relaxed);
        }
        let before = log.written.len();
        log.pass();
        log.write(entry);
        let added = log.written.len() - before;
        let waiting = guests.waiting.fetch_add(added, Ordering::Relaxed) + added;
        drop(log);
        guests.most.fetch_max(waiting, Ordering::Relaxed);
        if !guests.asked.swap(true, Ordering::SeqCst) {
            self.writes.write_soon(false);
        }
        if waiting >= PROMPT && !guests.prompted.swap(true, Ordering::SeqCst) {
            self.writes.write_soon(true);
        }
    }

    fn leave_out(&self, why: LeftOut) {
        if self.guest.leave_out(why) {
            self.writes.left_out();
        }
    }

    /// It holds a secret from here on, or may soon.
    fn hide(&mut self) {
        self.private = true;
        self.leave_out(LeftOut::Secret);
    }
}

impl Tape for Recording {
    fn delivered(&mut self, frames: &[Vec<u8>]) {
        if self.private {
            return;
        }
        if frames.iter().any(|frame| secrecy(frame) != Secrecy::Open) {
            return self.hide();
        }
        let frames = frames.iter().map(|frame| frame.as_slice().into()).collect();
        self.write(&Entry::Delivered(frames));
    }

    fn began(&mut self, call: Call) {
        if self.private {
            return;
        }
        self.step = Instant::now();
        self.hash = Hash::default();
        let at = self.step - self.began;
        self.write(&Entry::Began { call, at });
    }

    fn called(&mut self, called: &Called<'_>) -> Option<Answer<'static>> {
        if !self.private {
            self.hash.called(called);
            self.calling = Some(called.import);
        }
        None
    }

    fn answered(&mut self, answer: Answer<'_>) {
        // What it wrote is heard first, then that it returned nothing.
        let Some(import) = self.calling.take() else {
            return;
        };
        match answer {
            Answer::Nothing => {
                let mut log = lock(&self.guest.log);
                log.passed += u64::from(log.records());
            }
            answer => self.write(&Entry::Answered {
                import,
                tag: self.hash.tag(),
                answer,
            }),
        }
    }

    fn sent(&mut self, frame: &[u8]) {
        if self.private {
            return;
        }
        match secrecy(frame) {
            Secrecy::Open => self.hash.sent(frame),
            Secrecy::Ahead => self.hide(),
            Secrecy::Held => {
                // Nothing said that one would come: it was typed or pasted as anything else is,
                // and what the person does reaches every guest through the root.
                self.hide();
                let mut holds = self.guests.all();
                holds.retain(|guest| guest.name == ROOT || Arc::ptr_eq(guest, &self.guest));
                for guest in &holds {
                    guest.leave_out(LeftOut::Secret);
                }
                self.guests.forget(&holds);
                self.writes.left_out();
                self.writes.forget(holds);
            }
        }
    }

    fn ended(&mut self, returned: bool, failure: Option<&str>) {
        if let Some(why) = failure {
            self.writes.failed(&self.guest.name, why);
        }
        if self.private {
            return;
        }
        self.write(&Entry::Ended {
            hash: self.hash.whole(),
            took: self.step.elapsed(),
            returned,
            failure: failure.map(Into::into),
        });
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        let mut log = lock(&self.guest.log);
        log.ended = true;
        let said = log.left_out.is_some();
        drop(log);
        if said {
            self.writes.left_out();
        }
    }
}

pub(crate) fn nanos(time: Duration) -> u64 {
    u64::try_from(time.as_nanos()).unwrap_or(u64::MAX)
}
