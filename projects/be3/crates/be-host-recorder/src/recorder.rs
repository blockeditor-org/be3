use std::{
    collections::BTreeSet,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use be_host_root::keeper::WindowFrame;
use be_sdk_api::{
    AppInput, Input, ScreenId,
    host::__args::{HOST_INPUT, HOST_LAYOUT, HostLayoutArgs},
};
use be_wasm_host::tape::{self, Answer, Call, Called, Loading, Tape, Wake};
use be_wasm_ops::{FrameHead, MethodId, OpId, Secrecy, method_id, secrecy};

use crate::{
    frames::{self, Windows},
    hash::Hash,
    large::{self, Key, Larges},
    log::{Entry, Given, Header, before_memory},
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
/// What a guest calls for each picture it presents.
pub(crate) const PRESENT: MethodId = method_id("be3:gpu/host@0.1.0#present");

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
    /// When the run began, in milliseconds since the epoch.
    pub(crate) run: u64,
    began: Instant,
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
    /// How many frames of the host's windows were written, and the bytes they took.
    frames: AtomicUsize,
    framed: AtomicUsize,
    /// The longest a guest waited for its memory to be copied, in microseconds.
    held: AtomicUsize,
    /// How many of `WAITS` the thread was asked for since it last wrote.
    asked: AtomicU8,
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

/// When a guest's memory is copied, for its recording to go on from there without what came before,
/// and which copy a report's begins with.
#[derive(Clone, Copy)]
pub struct Limits {
    /// How many bytes the disk holds of it since the last copy before the next is due,
    pub due: u64,
    /// which is made once it rested for this long.
    pub rests: Duration,
    /// Past how many bytes it is made whether the guest rests or not.
    pub must: u64,
    /// Past how many the guest is recorded no more.
    pub long: u64,
    /// A report begins with the last copy that was made this long before its mark, or the one before:
    /// the last may be of when the person reached for the strip, after what went wrong.
    pub before: Duration,
}

/// Where a recording can begin: with the guest, or with a copy of its memory.
#[derive(Default)]
struct Span {
    /// Its first file.
    part: usize,
    /// The large frames the guest was given in it.
    larges: BTreeSet<Key>,
    /// How many steps came before.
    steps: u64,
    /// How long after the guest began.
    at: Duration,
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
    /// The large frames it was given since `settled`.
    unsettled: BTreeSet<Key>,
    /// The imports called since the last entry, which answered nothing.
    passed: u64,
    steps: u64,
    /// Of the root, what its host's windows show.
    windows: Windows,
    /// When its last step began, by its wall clock.
    stepped: Duration,
    /// And when it was last in front (`Recorded::front`).
    front: Option<Duration>,
    /// The first span the files hold, and the one being written.
    first: Span,
    last: Span,
    /// How many bytes the disk holds of `last`, its large frames apart.
    kept: u64,
    /// Has it step, while it runs.
    wake: Option<Wake>,
    /// When its last step ended, if nothing was written since.
    rests: Option<Instant>,
    /// Whether its memory is copied as its next step ends.
    asked: bool,
    /// What `last` begins with, until that is written.
    copied: Option<Vec<u8>>,
    left_out: Option<LeftOut>,
    /// Nothing more is kept of it, and only what reports are of is still written.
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
    /// The files that hold it, each zstd frames: the large frames it was given, then its own in
    /// order. None where nothing is kept.
    pub files: Vec<String>,
    /// When it last began a step, as `began`.
    pub last: u64,
    /// When the person last pressed, scrolled or typed in it, or it was given another screen to
    /// show, as only an app is: the one in front of them was just now. No pointer that only goes
    /// over it counts.
    pub front: Option<u64>,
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

    /// Goes on in a new file, after `copied`, which holds the guest's memory as it is now, and
    /// answers the large frames its files name no more.
    fn go_on(&mut self, mut copied: Vec<u8>, at: Duration) -> BTreeSet<Key> {
        // What they go on from.
        for (times, frame) in self.windows.values() {
            if let Some(whole) = frames::written(*times, frame, None) {
                Entry::Framed(whole.into()).write(&mut copied);
            }
        }
        if self.begun {
            self.ends.push(self.written.len());
            self.part += 1;
        }
        self.begun = true;
        let next = Span {
            part: self.part,
            larges: BTreeSet::new(),
            steps: self.steps,
            at,
        };
        let last = std::mem::replace(&mut self.last, next);
        let gone = std::mem::replace(&mut self.first, last);
        self.kept = 0;
        self.copied = Some(copied);
        self.asked = false;
        self.let_go(gone.larges)
    }

    /// The large frames it was given in the spans its files hold.
    fn larges(&self) -> impl Iterator<Item = Key> {
        self.first.larges.union(&self.last.larges).copied()
    }

    fn holds(&self, key: &Key) -> bool {
        [&self.first.larges, &self.last.larges, &self.unsettled]
            .iter()
            .any(|larges| larges.contains(key))
    }

    /// Those of `larges`, which it named in one place, that it names in none any more.
    fn let_go(&self, mut larges: BTreeSet<Key>) -> BTreeSet<Key> {
        larges.retain(|key| !self.holds(key));
        larges
    }

    /// How many bytes the disk holds of `last`, with its large frames, of `larges`.
    fn since_copied(&self, larges: &Larges) -> u64 {
        self.kept + larges.bytes(&self.last.larges)
    }

    /// Whether all of it is kept whatever comes, and so may be a copy of the guest's memory, which
    /// has all it was given.
    fn is_settled(&self) -> bool {
        self.settled == self.written.len()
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
            presents: 0,
        };
        header.write(&mut log.written);
        log.settled = log.written.len();
        log.stepped = loading.at;
        Self {
            id: logs::guest(run, number),
            name: loading.name.to_owned(),
            module: hex(&loading.module),
            header,
            began: Instant::now(),
            log: Mutex::new(log),
        }
    }

    /// Has its memory copied if `limits` say it is time, and answers whether it did, or when to look
    /// again.
    fn copy_if_due(&self, limits: Limits, larges: &Larges) -> Result<bool, Duration> {
        let mut log = lock(&self.log);
        let kept = log.since_copied(larges);
        if !log.records() || kept <= limits.due || log.copied.is_some() || log.asked {
            return Ok(false);
        }
        let Some(wake) = log.wake.clone() else {
            return Ok(false);
        };
        if kept <= limits.must {
            // One that runs has more to write as its step ends, after which this is asked again.
            let Some(since) = log.rests.filter(|_| log.is_settled()) else {
                return Ok(false);
            };
            let left = limits.rests.saturating_sub(since.elapsed());
            if !left.is_zero() {
                return Err(left);
            }
        }
        log.asked = true;
        drop(log);
        wake();
        Ok(true)
    }

    /// Whether it still runs, and the first of its files it needs, if anything is kept of it.
    pub(crate) fn needs(&self) -> Option<(bool, usize)> {
        let log = lock(&self.log);
        (!log.gone).then_some((!log.ended, log.first.part))
    }

    /// Counts `bytes` more that the disk holds of it, in its file `part`, and answers how many it does since its memory
    /// was copied, with its large frames, of `larges`.
    pub(crate) fn kept(&self, part: usize, bytes: u64, larges: &Larges) -> u64 {
        let mut log = lock(&self.log);
        log.kept += if part < log.last.part { 0 } else { bytes };
        log.since_copied(larges)
    }

    /// The large frames it was given, if anything is kept of it: another may have had one written
    /// already that this is yet to name on the disk.
    pub(crate) fn larges(&self) -> BTreeSet<Key> {
        let log = lock(&self.log);
        log.larges().chain(log.unsettled.iter().copied()).collect()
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
            began: Instant::now(),
            all: Mutex::default(),
            on: AtomicBool::new(on),
            larges: Larges::default(),
            loaded: AtomicUsize::new(0),
            waiting: AtomicUsize::new(0),
            larges_waiting: AtomicUsize::new(0),
            most: AtomicUsize::new(0),
            steps: AtomicUsize::new(0),
            frames: AtomicUsize::new(0),
            framed: AtomicUsize::new(0),
            held: AtomicUsize::new(0),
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
            let unsettled = log.let_go(unsettled);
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
            let mut larges = std::mem::take(&mut log.first.larges);
            larges.append(&mut log.last.larges);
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
        let given = |log: &mut Log| {
            log.first.larges.remove(&key)
                | log.last.larges.remove(&key)
                | log.unsettled.remove(&key)
        };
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
        if log.last.part == log.part || left == 0 {
            log.copied = None;
        }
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
        log.last.larges.append(&mut log.unsettled);
        self.larges_waiting.fetch_add(larges, Ordering::Relaxed);
        added + larges
    }

    /// A guest's log names `larges` no more: answers those that no other does, which are kept no more.
    fn let_go(&self, larges: BTreeSet<Key>) -> BTreeSet<Key> {
        let (gone, settled) = self.larges.let_go(larges);
        self.wrote_large(settled);
        gone
    }

    /// The root that runs, if it is recorded, between two of its steps, where `write` writes so
    /// many frames, settled with what came before.
    fn beside_root(&self, writes: &dyn Writes, write: impl FnOnce(&Guest, &mut Log) -> usize) {
        let guests = self.all();
        let root = guests.iter().rfind(|guest| guest.header.path.is_empty());
        let Some(root) = root.filter(|root| root.name == ROOT) else {
            return;
        };
        let mut log = lock(&root.log);
        if !log.records() || log.ended {
            return;
        }
        if self.waiting.load(Ordering::Relaxed) >= BEHIND {
            // The next frame says what changed since the last that was written.
            return;
        }
        let (settled, rested) = (log.is_settled(), log.rests.is_some());
        let before = log.written.len();
        let frames = write(root, &mut log);
        let added = log.written.len() - before;
        if added == 0 {
            return;
        }
        // Nothing is copied while a window changes.
        log.rests = rested.then(Instant::now);
        if settled {
            self.settle(&mut log);
        }
        drop(log);
        self.frames.fetch_add(frames, Ordering::Relaxed);
        self.framed.fetch_add(added, Ordering::Relaxed);
        self.wait(writes);
    }

    /// The host's `windows` show this in the frame made `at` and `due` then.
    pub(crate) fn framed(
        &self,
        at: Instant,
        due: Option<Instant>,
        windows: Vec<WindowFrame>,
        writes: &dyn Writes,
    ) {
        self.beside_root(writes, |root, log| {
            let since = |at: Instant| at.saturating_duration_since(root.began);
            let times = (since(at), due.map(since));
            let mut before = std::mem::take(&mut log.windows);
            let mut wrote = 0;
            for frame in windows {
                let held = before.remove(&frame.window);
                let written = frames::written(times, &frame, held.as_ref().map(|(_, frame)| frame));
                let times = match (&written, held) {
                    (None, Some((held, _))) => held,
                    _ => times,
                };
                if let Some(written) = written {
                    log.write(&Entry::Framed(written.into()));
                    wrote += 1;
                }
                log.windows.insert(frame.window, (times, frame));
            }
            for window in before.into_keys() {
                log.write(&Entry::Framed(frames::closed(window, times.0).into()));
            }
            wrote
        });
    }

    /// The display showed `at` the frame made `of` then.
    pub(crate) fn shown(&self, of: Instant, at: Instant, writes: &dyn Writes) {
        self.beside_root(writes, |root, log| {
            let since = |at: Instant| at.saturating_duration_since(root.began);
            let (of, at) = (since(of), since(at));
            // One that changed nothing was not written.
            let own = log.windows.get(&None);
            if own.is_some_and(|((made, _), _)| *made >= of) {
                log.write(&Entry::Shown { of, at });
            }
            0
        });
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

    /// The name of the last guest that ran at `path`, unless it was given a secret.
    pub(crate) fn open_at(&self, path: &[u64]) -> Option<String> {
        let all = lock(&self.all);
        let guest = all.iter().rfind(|guest| guest.header.path == path)?;
        let secret = lock(&guest.log).left_out == Some(LeftOut::Secret);
        (!secret).then(|| guest.name.clone())
    }

    /// Whether a guest that runs may show or hold a secret.
    pub(crate) fn private(&self) -> bool {
        self.all().iter().any(|guest| {
            let log = lock(&guest.log);
            !log.ended && log.left_out == Some(LeftOut::Secret)
        })
    }

    /// Ends each guest's file here, and says what is of each up to now, from the last copy of its
    /// memory made `before` now (`Limits`).
    pub(crate) fn mark(&self, before: Duration) -> Vec<Recorded> {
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
            let late = guest.began.elapsed().saturating_sub(log.last.at) < before;
            let from = if late { &log.first } else { &log.last };
            if !log.gone {
                let larges = log.larges().filter(|key| late || from.larges.contains(key));
                files.extend(larges.map(|key| large::file(self.run, key)));
                let parts = from.part..log.part;
                files.extend(parts.map(|part| logs::file(&guest.id, part)));
            }
            Recorded {
                guest: guest.name.clone(),
                path: guest.header.path.clone(),
                module: guest.module.clone(),
                began: nanos(guest.header.at + from.at),
                files,
                last: nanos(log.stepped),
                front: log.front.map(nanos),
                steps: Some(log.steps - from.steps),
                left_out: log.left_out.map(|why| why.why().to_owned()),
            }
        });
        marked.collect()
    }

    /// Hands `write` what waits to be written: each guest, the number of its file, and what is to
    /// be appended to that, and whether this is a copy of its memory. Of a guest `write` answers
    /// false for, the rest is lost. What is not settled waits on.
    pub(crate) fn take(&self, mut write: impl FnMut(&Guest, usize, &[u8], bool) -> bool) {
        self.asked.store(0, Ordering::SeqCst);
        for guest in self.all() {
            let mut log = lock(&guest.log);
            let settled = std::mem::take(&mut log.settled);
            let left = log.written.split_off(settled);
            let written = std::mem::replace(&mut log.written, left);
            let ends = std::mem::take(&mut log.ends);
            let first = log.part - ends.len();
            let begins = log.last.part;
            let mut copied = log.copied.take();
            drop(log);
            let mut from = 0;
            for (after, end) in ends.into_iter().chain([written.len()]).enumerate() {
                if first + after == begins
                    && let Some(copied) = copied.take()
                    && !write(&guest, begins, &copied, true)
                {
                    break;
                }
                if end > from && !write(&guest, first + after, &written[from..end], false) {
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

    /// Asks one guest more, for which `limits` say it is time, for a copy of its memory. The rest
    /// are looked at the next time this is called, as it is once a copy is written: they are large,
    /// though two are held at once if one asked before steps only now. Answers in how long to look
    /// again, if one before it is due and did not rest for long enough.
    pub(crate) fn copy_due(&self, limits: Limits) -> Option<Duration> {
        let mut again = None::<Duration>;
        for guest in self.all() {
            match guest.copy_if_due(limits, &self.larges) {
                Ok(false) => {}
                Ok(true) => return again,
                Err(wait) => again = Some(again.map_or(wait, |before| before.min(wait))),
            }
        }
        again
    }

    /// Steps begun, and the most bytes that waited.
    pub(crate) fn cost(&self) -> (usize, usize) {
        (
            self.steps.load(Ordering::Relaxed),
            self.most.load(Ordering::Relaxed),
        )
    }

    /// Frames of the host's windows written, and the bytes those took.
    pub(crate) fn frames(&self) -> (usize, usize) {
        (
            self.frames.load(Ordering::Relaxed),
            self.framed.load(Ordering::Relaxed),
        )
    }

    /// The longest a guest waited for its memory to be copied.
    pub(crate) fn held(&self) -> Duration {
        Duration::from_micros(self.held.load(Ordering::Relaxed) as u64)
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
        self.guests.wait(&*self.writes);
        Some(Box::new(Recording {
            step: guest.began,
            guest,
            guests: Arc::clone(&self.guests),
            writes: Arc::clone(&self.writes),
            private: false,
            sent: false,
            given: false,
            hash: Hash::default(),
            calling: None,
            input: None,
            screens: BTreeSet::new(),
            presents: 0,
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
    /// Whether it began its step with something it was given since it last sent anything.
    given: bool,
    /// When its step began.
    step: Instant,
    hash: Hash,
    /// The import it called, until that is answered.
    calling: Option<MethodId>,
    /// The call in which it waits for input.
    input: Option<OpId>,
    /// The screens it laid out last.
    screens: BTreeSet<ScreenId>,
    /// How many times it presented.
    presents: u64,
}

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
            log.stepped = self.guest.header.at + *at;
            guests.steps.fetch_add(1, Ordering::Relaxed);
        }
        log.pass();
        log.write(entry);
    }

    fn records(&self) -> bool {
        lock(&self.guest.log).records()
    }

    /// It is in front now, by the one clock of all guests of the run.
    fn in_front(&self) {
        let at = Duration::from_millis(self.guests.run) + self.guests.began.elapsed();
        lock(&self.guest.log).front = Some(at);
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
        if !log.holds(&key) && !self.guests.larges.keep(key, frame) {
            drop(log);
            self.leave_out(LeftOut::Behind);
            return Given::Frame(Default::default());
        }
        if !log.last.larges.contains(&key) {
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
        let larges = log.let_go(larges);
        drop(log);
        self.guests.let_go(larges);
        self.leave_out(LeftOut::Secret);
    }
}

impl Tape for Recording {
    fn loaded(&mut self, wake: Wake) {
        lock(&self.guest.log).wake = Some(wake);
    }

    fn delivered(&mut self, frames: &[Vec<u8>]) {
        if self.private {
            return;
        }
        if frames.iter().any(|frame| secrecy(frame) != Secrecy::Open) {
            return self.hide();
        }
        if let Some(input) = self.input.filter(|_| self.records()) {
            let item = frames
                .iter()
                .find_map(|frame| match FrameHead::split(frame) {
                    Ok((FrameHead::Yield { op }, item)) if op == input => Some(item),
                    _ => None,
                });
            let did = item.and_then(be_wasm_ops::decode::<Vec<AppInput>>);
            if did.iter().flatten().any(|input| match input {
                AppInput::Batch(batch) => {
                    let mut events = batch.events.iter();
                    events.any(|event| is_of_the_person(&event.input))
                }
                AppInput::RunAction { .. }
                | AppInput::NodeAction { .. }
                | AppInput::Surface { .. } => false,
            }) {
                self.in_front();
            }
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
        self.given = !lock(&self.guest.log).is_settled();
        let at = self.step - self.guest.began;
        self.write(&Entry::Began { call, at });
    }

    fn called(&mut self, called: &Called<'_>) -> Option<Answer<'static>> {
        if !self.private {
            self.hash.called(called);
            self.calling = Some(called.import);
            self.presents += u64::from(called.import == PRESENT);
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
        match FrameHead::split(frame) {
            Ok((FrameHead::Start { op, method, .. }, _)) if method == HOST_INPUT => {
                self.input = Some(op);
            }
            Ok((FrameHead::Start { method, .. }, args))
                if method == HOST_LAYOUT && self.records() =>
            {
                if let Some(HostLayoutArgs { layout }) = be_wasm_ops::decode(args) {
                    let screens = layout.screens.iter().map(|placed| placed.screen).collect();
                    let before = std::mem::replace(&mut self.screens, screens);
                    if !self.screens.is_subset(&before) {
                        self.in_front();
                    }
                }
            }
            _ => {}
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

    fn ended(&mut self, returned: bool, failure: Option<&str>) -> bool {
        if let Some(why) = failure {
            self.writes.failed(&self.guest.name, why);
        }
        if self.private {
            return false;
        }
        self.write(&Entry::Ended {
            hash: self.hash.whole(),
            took: self.step.elapsed(),
            returned,
            failure: failure.map(Into::into),
        });
        if self.sent || !self.given {
            self.settle();
        }
        if !returned || failure.is_some() {
            return false;
        }
        let mut log = lock(&self.guest.log);
        log.rests = Some(Instant::now());
        log.asked && log.is_settled() && log.records()
    }

    fn copied(&mut self, memory: &[u8]) {
        let started = Instant::now();
        let at = started - self.guest.began;
        let from = Some(at);
        let header = self.guest.header.clone();
        // With room for its header and the windows' frames (`Log::go_on`), so that it is not moved to
        // add them.
        let mut copied = Vec::with_capacity(memory.len() + (64 << 10));
        let presents = self.presents;
        Header {
            from,
            presents,
            ..header
        }
        .write(&mut copied);
        before_memory(&mut copied, memory.len());
        copied.extend_from_slice(memory);
        let mut log = lock(&self.guest.log);
        // A secret may have gone through it meanwhile, as another guest says.
        if !log.records() {
            return;
        }
        let larges = log.go_on(copied, at);
        drop(log);
        let took = started.elapsed().as_micros() as usize;
        self.guests.held.fetch_max(took, Ordering::Relaxed);
        self.guests.let_go(larges);
        self.writes.write_soon(Duration::ZERO);
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        // No secret follows any more.
        self.settle();
        let mut log = lock(&self.guest.log);
        log.ended = true;
        log.wake = None;
        let said = log.left_out.is_some();
        drop(log);
        if said {
            self.writes.left_out();
        }
    }
}

/// Whether the person did `input` to the app that hears it: a press, a scroll, a touch or a key,
/// and no pointer going over it, nor what it hears of what is done to another.
fn is_of_the_person(input: &Input) -> bool {
    !matches!(
        input,
        Input::Focus(_)
            | Input::FocusVisible(_)
            | Input::Modifiers(_)
            | Input::PointerMoved(_)
            | Input::PointerMotion(_)
            | Input::PointerLeft
            | Input::PointerRested(_)
            | Input::PointerUnlocked
            | Input::Predicted(_)
            | Input::PointersCancelled
    )
}

pub(crate) fn nanos(time: Duration) -> u64 {
    u64::try_from(time.as_nanos()).unwrap_or(u64::MAX)
}
