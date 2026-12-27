use std::{
    collections::BTreeSet,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use be_wasm_host::tape::{self, Answer, Call, Called, Loading, Tape};
use be_wasm_ops::{FrameHead, MethodId, OpId, Secrecy, method_id, secrecy};

use crate::{
    hash::Hash,
    large::{self, Key, Larges},
    log::{Entry, Given, Header},
    logs,
};

/// How long what waits to be written may, by how many bytes that is: the few of a guest that steps
/// by itself wait long, so the disk rests while nobody does anything.
const WAITS: [(usize, Duration); 3] = [
    (0, Duration::from_secs(20)),
    (4 * 1024, Duration::from_secs(1)),
    (256 * 1024, Duration::ZERO),
];
/// How many bytes may wait to be written, and how many a guest may be given without sending
/// anything (`Log::settled`), before one that adds more is recorded no more. Large frames are
/// counted apart (`Larges::keep`).
const BEHIND: usize = 4 << 20;
/// The name of the root, through which every other guest hears the person.
pub(crate) const ROOT: &str = "root";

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
    /// All it was given went, as the recordings held more than they may.
    Crowded,
}

impl LeftOut {
    pub(crate) fn why(self) -> &'static str {
        match self {
            Self::Secret => "a secret",
            Self::Long => "too long",
            Self::Behind => "too much at once",
            Self::Unwritten => "the disk refused it",
            Self::Crowded => "the others took its room",
        }
    }
}

/// What the recorder's guests ask of whoever writes what is recorded.
pub(crate) trait Writes: Send + Sync {
    /// Has everything recorded written `within` this time.
    fn write_soon(&self, within: Duration);
    /// Which guests are left out changed.
    fn left_out(&self);
    /// `guests` were given a secret as plain input: everything kept of them goes.
    /// `larges`, the frames given to none but them, with it.
    fn forget(&self, guests: Vec<Arc<Guest>>, larges: BTreeSet<Key>);
    /// `guest` failed.
    fn failed(&self, guest: &str, why: &str);
}

/// The guests recorded in this run, those that ended among them.
pub(crate) struct Guests {
    pub(crate) run: u64,
    all: Mutex<Vec<Arc<Guest>>>,
    /// Whether it records: once it does not, no guest joins them.
    on: AtomicBool,
    pub(crate) larges: Larges,
    /// How many were ever loaded, which numbers them.
    loaded: AtomicUsize,
    /// How many bytes are to be written and are not on the disk yet, those of the large frames
    /// apart, and the most that were.
    waiting: AtomicUsize,
    larges_waiting: AtomicUsize,
    most: AtomicUsize,
    steps: AtomicUsize,
    /// How many of `WAITS` the thread was asked for since it last wrote.
    asked: AtomicU8,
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
    /// How much of `written` came before the last step it sent something in had ended. What came
    /// since goes if the next it sends says that a secret may follow: the person may have typed
    /// some of it already.
    settled: usize,
    /// Where in `written` the files before the current one end.
    ends: Vec<usize>,
    /// The number of the file being written, and whether anything is of it.
    part: usize,
    begun: bool,
    /// The large frames it was given, those since `settled` apart.
    larges: BTreeSet<Key>,
    unsettled: BTreeSet<Key>,
    /// The imports called since the last entry, which answered nothing.
    passed: u64,
    steps: u64,
    /// When its last step began, by its wall clock.
    last: Duration,
    /// And when it was last handed input.
    input: Option<Duration>,
    /// How many bytes the disk holds of it.
    kept: u64,
    left_out: Option<LeftOut>,
    /// Nothing more is kept of it, and only what reports are of is still written.
    gone: bool,
    ended: bool,
}

/// What a report says of a guest.
#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
pub struct Recorded {
    pub guest: String,
    /// The SHA-256 of its module.
    pub module: String,
    /// When it began, in nanoseconds since the Unix epoch.
    pub began: u64,
    /// The files that hold it, each zstd frames: the large frames it was given, then its own in
    /// order. None where nothing is kept.
    pub files: Vec<String>,
    /// When it last began a step, as `began`.
    pub last: u64,
    /// When it last had the pointer or the keyboard, which only an app has: what is in front of the
    /// person did just now.
    pub input: Option<u64>,
    /// How many steps it had begun; none where only its files tell.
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
        log.settled = log.written.len();
        log.last = loading.at;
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

    /// Counts `bytes` more that the disk holds of it, and answers how many it does with its large
    /// frames, of `larges`.
    pub(crate) fn kept(&self, bytes: u64, larges: &Larges) -> u64 {
        let mut log = lock(&self.log);
        log.kept += bytes;
        log.kept + larges.bytes(&log.larges)
    }

    /// The large frames it was given, if anything is kept of it: another may have had one written
    /// already that this is yet to name on the disk.
    pub(crate) fn larges(&self) -> BTreeSet<Key> {
        let log = lock(&self.log);
        log.larges.union(&log.unsettled).copied().collect()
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
    pub(crate) fn new(run: u64, on: bool) -> Self {
        Self {
            run,
            all: Mutex::default(),
            on: AtomicBool::new(on),
            larges: Larges::default(),
            loaded: AtomicUsize::new(0),
            waiting: AtomicUsize::new(0),
            larges_waiting: AtomicUsize::new(0),
            most: AtomicUsize::new(0),
            steps: AtomicUsize::new(0),
            asked: AtomicU8::new(0),
        }
    }

    pub(crate) fn on(&self) -> bool {
        self.on.load(Ordering::SeqCst)
    }

    pub(crate) fn all(&self) -> Vec<Arc<Guest>> {
        lock(&self.all).clone()
    }

    /// Nothing more is recorded of them. What reports are of is still written.
    pub(crate) fn end(&self) {
        let held = lock(&self.all);
        self.on.store(false, Ordering::SeqCst);
        let all = held.clone();
        drop(held);
        for guest in &all {
            let mut log = lock(&guest.log);
            let marked = log.ends.last().copied();
            let unsettled = std::mem::take(&mut log.unsettled);
            self.cut(&mut log, marked.unwrap_or_default());
            self.let_go(unsettled);
        }
    }

    /// Keeps nothing of `guests` here, nor ever will, and answers which large frames go with them.
    fn forget(&self, guests: &[Arc<Guest>]) -> BTreeSet<Key> {
        let mut gone = BTreeSet::new();
        for guest in guests {
            let mut log = lock(&guest.log);
            log.ends.clear();
            let mut larges = std::mem::take(&mut log.larges);
            larges.append(&mut log.unsettled);
            self.cut(&mut log, 0);
            gone.append(&mut self.let_go(larges));
        }
        gone
    }

    /// The files of `guests` went, to make room.
    pub(crate) fn crowd(&self, guests: &BTreeSet<String>) {
        let mut all = self.all();
        all.retain(|guest| guests.contains(&guest.id));
        for guest in &all {
            guest.leave_out(LeftOut::Crowded);
        }
        self.forget(&all);
    }

    /// The disk refused the large frame `key`, so whoever was given it is recorded no more, and
    /// answers whether anyone was.
    pub(crate) fn refused(&self, key: Key) -> bool {
        let all = lock(&self.all);
        // All at once, so that whoever is given it from here on has it written again.
        let mut logs: Vec<_> = all.iter().map(|guest| lock(&guest.log)).collect();
        self.wrote_large(self.larges.forget(key));
        let given = |log: &mut Log| log.larges.remove(&key) | log.unsettled.remove(&key);
        let given: Vec<_> = logs.iter_mut().map(|log| given(log)).collect();
        drop(logs);
        let guests = all.iter().zip(given).filter(|(_, given)| *given);
        guests.fold(false, |changed, (guest, _)| {
            guest.leave_out(LeftOut::Unwritten) | changed
        })
    }

    /// Records no more in `log`, and keeps the first `left` bytes of what it has yet to write.
    fn cut(&self, log: &mut Log, left: usize) {
        log.gone = true;
        log.passed = 0;
        let dropped = log.settled - left;
        log.settled = left;
        log.written.truncate(left);
        self.wrote(dropped);
    }

    /// Has all of `log` written, whatever comes, and answers how many bytes wait for the disk with
    /// that.
    fn settle(&self, log: &mut Log) -> usize {
        let added = log.written.len() - log.settled;
        log.settled = log.written.len();
        self.waiting.fetch_add(added, Ordering::Relaxed);
        let larges = self.larges.settle(&log.unsettled);
        log.larges.append(&mut log.unsettled);
        self.larges_waiting.fetch_add(larges, Ordering::Relaxed);
        added + larges
    }

    /// A guest's log names `larges` no more: answers those that no other does, which are kept no more.
    fn let_go(&self, larges: BTreeSet<Key>) -> BTreeSet<Key> {
        let (gone, settled) = self.larges.let_go(larges);
        self.wrote_large(settled);
        gone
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

    /// Whether one of these guests named `guest` was given a secret.
    pub(crate) fn hid(&self, guest: &str) -> bool {
        let all = lock(&self.all);
        let mut named = all.iter().filter(|named| named.name == guest);
        named.any(|named| lock(&named.log).left_out == Some(LeftOut::Secret))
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
            log.pass();
            if log.begun {
                let end = log.written.len();
                log.ends.push(end);
                log.part += 1;
                log.begun = false;
            }
            self.settle(&mut log);
            let mut files = Vec::new();
            if !log.gone {
                files.extend(log.larges.iter().map(|key| large::file(self.run, *key)));
                files.extend((0..log.part).map(|part| logs::file(&guest.id, part)));
            }
            Recorded {
                guest: guest.name.clone(),
                module: guest.module.clone(),
                began: nanos(guest.at),
                files,
                last: nanos(log.last),
                input: log.input.map(nanos),
                steps: Some(log.steps),
                left_out: log.left_out.map(|why| why.why().to_owned()),
            }
        });
        marked.collect()
    }

    /// Hands `write` what waits to be written: each guest, the number of its file, and what is to
    /// be appended to that. Of a guest `write` answers false for, the rest is lost. What is not
    /// settled waits on.
    pub(crate) fn take(&self, mut write: impl FnMut(&Guest, usize, &[u8]) -> bool) {
        self.asked.store(0, Ordering::SeqCst);
        for guest in self.all() {
            let mut log = lock(&guest.log);
            let settled = std::mem::take(&mut log.settled);
            let left = log.written.split_off(settled);
            let written = std::mem::replace(&mut log.written, left);
            let ends = std::mem::take(&mut log.ends);
            let first = log.part - ends.len();
            drop(log);
            let mut from = 0;
            for (after, end) in ends.into_iter().chain([written.len()]).enumerate() {
                if end > from && !write(&guest, first + after, &written[from..end]) {
                    break;
                }
                from = end;
            }
            self.wrote(written.len());
        }
    }

    /// Has all written that is recorded so far, whatever comes.
    pub(crate) fn settle_all(&self) {
        for guest in self.all() {
            self.settle(&mut lock(&guest.log));
        }
    }

    /// `bytes` that waited are on the disk, or never will be.
    fn wrote(&self, bytes: usize) {
        self.waiting.fetch_sub(bytes, Ordering::Relaxed);
    }

    /// As `wrote`, of large frames.
    pub(crate) fn wrote_large(&self, bytes: usize) {
        self.larges_waiting.fetch_sub(bytes, Ordering::Relaxed);
    }

    /// Has what waits written in time.
    fn wait(&self, writes: &dyn Writes) {
        let waiting = self.waiting.load(Ordering::Relaxed);
        let waiting = waiting + self.larges_waiting.load(Ordering::Relaxed);
        self.most.fetch_max(waiting, Ordering::Relaxed);
        let reached = WAITS.iter().take_while(|(least, _)| waiting >= *least);
        let reached = reached.count();
        if usize::from(self.asked.load(Ordering::Relaxed)) < reached
            && usize::from(self.asked.fetch_max(reached as u8, Ordering::SeqCst)) < reached
        {
            writes.write_soon(WAITS[reached - 1].1);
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
    pub(crate) guests: Arc<Guests>,
    pub(crate) writes: Arc<dyn Writes>,
}

impl tape::Recorder for Recorder {
    fn tape(&self, loading: Loading<'_>) -> Option<Box<dyn Tape>> {
        let number = self.guests.loaded.fetch_add(1, Ordering::Relaxed);
        let guest = Arc::new(Guest::new(self.guests.run, number, &loading));
        let mut all = lock(&self.guests.all);
        if !self.guests.on() {
            return None;
        }
        let header = lock(&guest.log).settled;
        self.guests.waiting.fetch_add(header, Ordering::Relaxed);
        all.push(Arc::clone(&guest));
        drop(all);
        let began = Instant::now();
        self.guests.wait(&*self.writes);
        Some(Box::new(Recording {
            guest,
            guests: Arc::clone(&self.guests),
            writes: Arc::clone(&self.writes),
            private: false,
            sent: false,
            began,
            step: began,
            hash: Hash::default(),
            calling: None,
            input: None,
        }))
    }
}

struct Recording {
    guest: Arc<Guest>,
    guests: Arc<Guests>,
    writes: Arc<dyn Writes>,
    /// Whether it was left out for a secret, after which nothing of it is heard.
    private: bool,
    /// Whether its step sent anything yet.
    sent: bool,
    began: Instant,
    /// When its step began.
    step: Instant,
    hash: Hash,
    /// The import it called, until that is answered.
    calling: Option<MethodId>,
    /// The call in which it waits for input.
    input: Option<OpId>,
}

/// What an app calls for the input of its screens.
const INPUT: MethodId = method_id("be3:app/host#input.next");

impl Recording {
    fn write(&self, entry: &Entry<'_>) {
        let mut log = lock(&self.guest.log);
        if !log.records() {
            return;
        }
        let guests = &self.guests;
        let unsettled = log.written.len() - log.settled;
        if unsettled.max(guests.waiting.load(Ordering::Relaxed)) >= BEHIND {
            drop(log);
            return self.leave_out(LeftOut::Behind);
        }
        if let Entry::Began { at, .. } = entry {
            log.steps += 1;
            log.last = self.guest.at + *at;
            guests.steps.fetch_add(1, Ordering::Relaxed);
        }
        log.pass();
        log.write(entry);
    }

    /// Has all that is recorded of it so far written in time.
    fn settle(&self) {
        let added = self.guests.settle(&mut lock(&self.guest.log));
        if added > 0 {
            self.guests.wait(&*self.writes);
        }
    }

    /// `frame` as an entry holds it, kept apart if it is large.
    fn given<'a>(&self, frame: &'a [u8]) -> Given<'a> {
        if frame.len() < large::LEAST {
            return Given::Frame(frame.into());
        }
        let mut log = lock(&self.guest.log);
        if !log.records() {
            return Given::Frame(Default::default());
        }
        let key = large::key(frame);
        if !log.larges.contains(&key) && !log.unsettled.contains(&key) {
            if !self.guests.larges.keep(key, frame) {
                drop(log);
                self.leave_out(LeftOut::Behind);
                return Given::Frame(Default::default());
            }
            log.unsettled.insert(key);
        }
        Given::Large(key)
    }

    fn leave_out(&self, why: LeftOut) {
        if self.guest.leave_out(why) {
            self.writes.left_out();
        }
    }

    /// It holds a secret from here on, or may soon.
    fn hide(&mut self) {
        self.private = true;
        let mut log = lock(&self.guest.log);
        let settled = log.settled;
        log.written.truncate(settled);
        log.passed = 0;
        let larges = std::mem::take(&mut log.unsettled);
        drop(log);
        self.guests.let_go(larges);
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
        if let Some(input) = self.input
            && frames.iter().any(|frame| {
                let head = FrameHead::of(frame);
                matches!(head, Ok(FrameHead::Complete { op, error: None }) if op == input)
            })
        {
            self.input = None;
            lock(&self.guest.log).input = Some(self.guest.at + self.began.elapsed());
        }
        let given = frames.iter().map(|frame| self.given(frame));
        self.write(&Entry::Delivered(given.collect()));
    }

    fn began(&mut self, call: Call) {
        if self.private {
            return;
        }
        self.step = Instant::now();
        self.hash = Hash::default();
        self.sent = false;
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
        self.sent = true;
        if let Ok(FrameHead::Start { op, method, .. }) = FrameHead::of(frame)
            && method == INPUT
        {
            self.input = Some(op);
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
                let larges = self.guests.forget(&holds);
                self.writes.left_out();
                self.writes.forget(holds, larges);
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
        if self.sent {
            self.settle();
        }
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        // No secret follows any more.
        self.settle();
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
