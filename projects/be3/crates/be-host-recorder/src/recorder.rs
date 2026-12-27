use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use be_wasm_host::tape::{self, Answer, Call, Called, Loading, Memory, Tape};
use be_wasm_ops::{Carried, FrameHead, MethodId, OpId, OpKind, Secrecy, secrecy};

use crate::{
    hash::Hash,
    log::{Entry, Header, before_memory},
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
    /// Its recording is as long as one may be, and its memory could not be copied to go on from.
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
    /// The longest a guest waited for its memory to be copied, in microseconds.
    held: AtomicUsize,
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
    /// What its files begin with.
    header: Header,
    began: Instant,
    log: Mutex<Log>,
}

/// When a guest's memory is copied, for its recording to go on from there without what came before.
#[derive(Clone, Copy)]
pub struct Limits {
    /// How many bytes the disk holds of it since the last copy before the next is due,
    pub due: u64,
    /// which is made once it rested for this long.
    pub rests: Duration,
    /// Past how many bytes it is copied as the guest's next step ends, which waits for it.
    pub must: u64,
    /// Past how many the guest is recorded no more.
    pub long: u64,
}

/// Where a recording can begin: with the guest, or with a copy of its memory.
#[derive(Clone, Copy, Default)]
struct Span {
    /// Its first file.
    part: usize,
    /// How many steps came before.
    steps: u64,
    /// How long after the guest began.
    at: Duration,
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
    /// The first span the files hold, and the one being written.
    first: Span,
    last: Span,
    /// How many bytes the disk holds of `last`.
    kept: u64,
    memory: Option<Memory>,
    /// When its last step ended, if nothing was written since.
    rests: Option<Instant>,
    /// Asks for its memory as its next step ends, and has room for it.
    room: Option<Vec<u8>>,
    /// What `last` begins with, until that is written.
    copied: Option<Vec<u8>>,
    /// The standing calls it has open, each by the frame that started it, without what that carried.
    open: BTreeMap<OpId, Vec<u8>>,
    left_out: Option<LeftOut>,
    /// Nothing is kept of it, and nothing will be.
    gone: bool,
    ended: bool,
}

/// What a report says of a guest.
#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
pub struct Recorded {
    pub guest: String,
    /// The ops of the `Instance`s it runs in, from the root's: none for the root.
    #[serde(default)]
    pub path: Vec<u64>,
    /// The SHA-256 of its module.
    pub module: String,
    /// When what is kept of it begins, in nanoseconds since the Unix epoch.
    pub began: u64,
    /// The files that hold it, in order, each zstd frames; none where nothing is kept.
    pub files: Vec<String>,
    /// How many steps those hold; none where only its files tell.
    pub steps: Option<u64>,
    /// Why it is recorded no further, if it is not.
    pub left_out: Option<String>,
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
        self.rests = None;
    }

    /// Goes on in a new file, after `copied`, which holds the guest's memory as it is now.
    fn go_on(&mut self, mut copied: Vec<u8>, at: Duration) {
        Entry::Open(self.open.values().cloned().collect()).write(&mut copied);
        if self.begun {
            self.ends.push(self.written.len());
            self.part += 1;
        }
        self.begun = true;
        self.first = self.last;
        self.last = Span {
            part: self.part,
            steps: self.steps,
            at,
        };
        self.kept = 0;
        self.copied = Some(copied);
    }

    /// Keeps nothing of it, nor ever will.
    fn forget(&mut self) -> usize {
        self.gone = true;
        self.passed = 0;
        self.ends.clear();
        self.room = None;
        self.copied = None;
        std::mem::take(&mut self.written).len()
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
        let header = Header {
            name: loading.name.to_owned(),
            path: loading.path.to_vec(),
            module: loading.module,
            memory_limit: loading.memory_limit,
            at: loading.at,
            from: None,
        };
        header.write(&mut log.written);
        Self {
            id: logs::guest(run, number),
            name: loading.name.to_owned(),
            module: hex(&loading.module),
            header,
            began: Instant::now(),
            log: Mutex::new(log),
        }
    }

    /// Puts a copy of `memory` in `into`, as a file begins with it, and answers what `Memory::copy`
    /// does and when that was.
    fn copy(&self, memory: &Memory, into: &mut Vec<u8>) -> (Option<u64>, Duration) {
        let at = self.began.elapsed();
        let from = Some(at);
        let header = self.header.clone();
        into.clear();
        Header { from, ..header }.write(into);
        before_memory(into, memory.size());
        (memory.copy(into), at)
    }

    /// Copies its memory if `limits` say it is time, and answers whether it did, or when to look
    /// again.
    fn copy_if_due(&self, limits: Limits) -> Result<bool, Duration> {
        let mut log = lock(&self.log);
        if !log.records() || log.kept <= limits.due || log.copied.is_some() {
            return Ok(false);
        }
        let Some(memory) = log.memory.clone() else {
            return Ok(false);
        };
        let must = log.kept > limits.must;
        let mut room = log.room.take().unwrap_or_default();
        let rested = log.rests.map(|since| since.elapsed());
        if rested >= Some(limits.rests) {
            drop(log);
            let (calls, at) = self.copy(&memory, &mut room);
            log = lock(&self.log);
            let still = calls.is_some_and(|calls| memory.rests(calls));
            if still && log.rests.is_some() && log.records() {
                log.go_on(room, at);
                return Ok(true);
            }
        }
        if must {
            // Written once here, so that the guest's thread finds its pages there.
            room.resize(memory.size() + memory.size() / 8, 0);
            log.room = Some(room);
        }
        // One that runs has more to write as its step ends, after which this is asked again.
        match rested.filter(|rested| *rested < limits.rests) {
            Some(rested) => Err(limits.rests - rested),
            None => Ok(false),
        }
    }

    /// When what is kept of it begins, since the epoch.
    fn since(&self, log: &Log) -> Duration {
        self.header.at + log.first.at
    }

    /// Whether it still runs, and the first of its files it needs, if anything is kept of it.
    pub(crate) fn needs(&self) -> Option<(bool, usize)> {
        let log = lock(&self.log);
        (!log.gone).then_some((!log.ended, log.first.part))
    }

    /// Counts `bytes` more that the disk holds of it, and answers how many it does since its memory
    /// was copied.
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
            let waited = lock(&guest.log).forget();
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
        let kept = all.iter().filter_map(|guest| {
            let log = lock(&guest.log);
            (!log.gone).then(|| guest.since(&log))
        });
        kept.min()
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
                false => log.first.part..log.part,
            };
            Recorded {
                guest: guest.name.clone(),
                path: guest.header.path.clone(),
                module: guest.module.clone(),
                began: nanos(guest.since(&log)),
                files: files.map(|part| logs::file(&guest.id, part)).collect(),
                steps: Some(log.steps - log.first.steps),
                left_out: log.left_out.map(|why| why.why().to_owned()),
            }
        });
        marked.collect()
    }

    /// Hands `write` what waits to be written: each guest, the number of its file, and what is to
    /// be appended to that, and whether this is a copy of its memory.
    pub(crate) fn take(&self, mut write: impl FnMut(&Guest, usize, &[u8], bool)) {
        self.asked.store(false, Ordering::SeqCst);
        self.prompted.store(false, Ordering::SeqCst);
        for guest in self.all() {
            let mut log = lock(&guest.log);
            let written = std::mem::take(&mut log.written);
            let ends = std::mem::take(&mut log.ends);
            let first = log.part - ends.len();
            let begins = log.last.part;
            let mut copied = log.copied.take();
            drop(log);
            self.waiting.fetch_sub(written.len(), Ordering::Relaxed);
            let mut from = 0;
            for (after, end) in ends.into_iter().chain([written.len()]).enumerate() {
                if first + after == begins
                    && let Some(copied) = copied.take()
                {
                    write(&guest, begins, &copied, true);
                }
                if end > from {
                    write(&guest, first + after, &written[from..end], false);
                }
                from = end;
            }
        }
    }

    /// Copies the memory of each guest for which `limits` say it is time. Answers whether of any,
    /// and in how long to look again, if one is due and does not rest.
    pub(crate) fn copy_due(&self, limits: Limits) -> (bool, Option<Duration>) {
        let (mut copied, mut again) = (false, None::<Duration>);
        for guest in self.all() {
            match guest.copy_if_due(limits) {
                Ok(one) => copied |= one,
                Err(wait) => again = Some(again.map_or(wait, |before| before.min(wait))),
            }
        }
        (copied, again)
    }

    /// Steps begun, and the most bytes that waited.
    pub(crate) fn cost(&self) -> (usize, usize) {
        (
            self.steps.load(Ordering::Relaxed),
            self.most.load(Ordering::Relaxed),
        )
    }

    /// The longest a guest waited for its memory to be copied.
    pub(crate) fn held(&self) -> Duration {
        Duration::from_micros(self.held.load(Ordering::Relaxed) as u64)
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
        Some(Box::new(Recording {
            step: guest.began,
            guest,
            guests: Arc::clone(&self.guests),
            writes: Arc::clone(&self.writes),
            private: false,
            hash: Hash::default(),
            calling: None,
            opened: Vec::new(),
            closed: Vec::new(),
        }))
    }
}

struct Recording {
    guest: Arc<Guest>,
    guests: Arc<Guests>,
    writes: Arc<dyn Writes>,
    /// Whether it was left out for a secret, after which nothing of it is heard.
    private: bool,
    /// When its step began.
    step: Instant,
    hash: Hash,
    /// The import it called, until that is answered.
    calling: Option<MethodId>,
    /// The standing calls it opened in its step, and those over since its last ended (`Log::open`).
    opened: Vec<(OpId, Vec<u8>)>,
    closed: Vec<OpId>,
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
    fn loaded(&mut self, memory: Memory) {
        lock(&self.guest.log).memory = Some(memory);
    }

    fn delivered(&mut self, frames: &[Vec<u8>]) {
        if self.private {
            return;
        }
        if frames.iter().any(|frame| secrecy(frame) != Secrecy::Open) {
            return self.hide();
        }
        self.closed
            .extend(frames.iter().filter_map(|frame| over(frame)));
        let frames = frames.iter().map(|frame| frame.as_slice().into()).collect();
        self.write(&Entry::Delivered(frames));
    }

    fn began(&mut self, call: Call) {
        if self.private {
            return;
        }
        self.step = Instant::now();
        self.hash = Hash::default();
        let at = self.step - self.guest.began;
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
            Secrecy::Open => {
                self.hash.sent(frame);
                match FrameHead::of(frame) {
                    Ok(
                        head @ FrameHead::Start {
                            op,
                            kind: OpKind::Standing,
                            ..
                        },
                    ) => self.opened.push((op, head.frame(&Carried::default()))),
                    _ => self.closed.extend(over(frame)),
                }
            }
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
        if !returned || failure.is_some() {
            return;
        }
        let mut log = lock(&self.guest.log);
        log.open.extend(self.opened.drain(..));
        for op in self.closed.drain(..) {
            log.open.remove(&op);
        }
        log.rests = Some(Instant::now());
        if let Some(mut room) = log.room.take()
            && let Some(memory) = &log.memory
            && log.records()
        {
            let started = Instant::now();
            if let (Some(_), at) = self.guest.copy(memory, &mut room) {
                log.go_on(room, at);
                let took = started.elapsed().as_micros() as usize;
                self.guests.held.fetch_max(took, Ordering::Relaxed);
                self.writes.write_soon(true);
            }
        }
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        let mut log = lock(&self.guest.log);
        log.ended = true;
        log.memory = None;
        log.room = None;
        let said = log.left_out.is_some();
        drop(log);
        if said {
            self.writes.left_out();
        }
    }
}

/// The op that `frame` ends, if it ends one.
fn over(frame: &[u8]) -> Option<OpId> {
    match FrameHead::of(frame) {
        Ok(FrameHead::Complete { op, .. } | FrameHead::Cancel { op }) => Some(op),
        _ => None,
    }
}

pub(crate) fn nanos(time: Duration) -> u64 {
    u64::try_from(time.as_nanos()).unwrap_or(u64::MAX)
}
