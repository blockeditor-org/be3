//! be-host's memory statistics, on Linux under `--desktop`: a sample every ten seconds, kept as a
//! point a minute (the peak of each measurement through it) for two days, drawn in the
//! Performance panel and written to `memory.tsv` in the state directory, beside the login
//! session's log. The previous run's file is kept as `memory.previous.tsv`. Under a root it
//! samples only while the root watches the host's statistics, and writes no file.
//!
//! Each tick, watched or not, it also reads whether the system is short of memory (`pressed`),
//! which the root hears (`host.memory-pressure`) and stops its idle apps at once for.

use std::collections::{BTreeMap, VecDeque};
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use be_host_base::performance::PerformanceRow;

/// be-host's memory at one moment, or the peak of each through a minute, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct MemoryUsage {
    /// Resident in all: the three below summed.
    pub(crate) resident: u64,
    /// Heaps, wasm memories and stacks.
    pub(crate) anonymous: u64,
    /// Mapped files: the program, its libraries and fonts.
    pub(crate) file: u64,
    /// Shared memory: mostly the buffers of programs' windows, which count for them too.
    pub(crate) shared: u64,
    /// What malloc has taken from the system.
    pub(crate) heap: u64,
    /// Of that, what is free and not handed back.
    pub(crate) heap_free: u64,
    /// The linear memories of every running app and type module.
    pub(crate) wasm: u64,
}

impl MemoryUsage {
    pub(crate) fn peak(self, other: Self) -> Self {
        Self {
            resident: self.resident.max(other.resident),
            anonymous: self.anonymous.max(other.anonymous),
            file: self.file.max(other.file),
            shared: self.shared.max(other.shared),
            heap: self.heap.max(other.heap),
            heap_free: self.heap_free.max(other.heap_free),
            wasm: self.wasm.max(other.wasm),
        }
    }
}

/// A minute of memory statistics: when it began, in seconds since the Unix epoch, and the peak
/// of each measurement through it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MemoryPoint {
    pub(crate) at: u64,
    pub(crate) usage: MemoryUsage,
}

/// What the root's Performance panel shows of the memory statistics: the minutes its graph
/// draws, the latest sample's time, its rows, and the file the samples are written to.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MemoryView {
    pub(crate) generation: u64,
    pub(crate) points: Arc<[MemoryPoint]>,
    pub(crate) now: u64,
    pub(crate) rows: Vec<PerformanceRow>,
    pub(crate) file: Option<String>,
}

const INTERVAL: Duration = Duration::from_secs(10);
/// Two days of minutes.
const MINUTES: usize = 48 * 60;
const FILE: &str = "memory.tsv";
const PREVIOUS: &str = "memory.previous.tsv";
const HEADER: &str = "time\tresident_kib\tanonymous_kib\tfile_kib\tshared_kib\theap_kib\theap_free_kib\twasm_kib\twasm_by_guest_kib";

/// One sample: when, in seconds since the Unix epoch, the process's memory, and each wasm
/// guest's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Sample {
    pub(crate) at: u64,
    pub(crate) usage: MemoryUsage,
    pub(crate) guests: Vec<(String, u64)>,
}

/// A minute that has ended, with the peak of each guest through it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Minute {
    pub(crate) point: MemoryPoint,
    pub(crate) guests: BTreeMap<String, u64>,
}

#[derive(Default)]
pub(crate) struct History {
    minutes: VecDeque<MemoryPoint>,
    open: Option<Minute>,
    latest: Option<Sample>,
    guest_peaks: BTreeMap<String, u64>,
    generation: u64,
    file: Option<PathBuf>,
}

impl History {
    /// Takes a sample in, and gives back the minute it ended, if it began another.
    pub(crate) fn record(&mut self, sample: Sample) -> Option<Minute> {
        let minute = sample.at / 60 * 60;
        let ended = match self.open.take() {
            Some(mut open) if open.point.at == minute => {
                open.point.usage = open.point.usage.peak(sample.usage);
                peak_guests(&mut open.guests, &sample.guests);
                self.open = Some(open);
                None
            }
            ended => {
                let mut guests = BTreeMap::new();
                peak_guests(&mut guests, &sample.guests);
                self.open = Some(Minute {
                    point: MemoryPoint {
                        at: minute,
                        usage: sample.usage,
                    },
                    guests,
                });
                ended
            }
        };
        if let Some(ended) = &ended {
            if self.minutes.len() == MINUTES {
                self.minutes.pop_front();
            }
            self.minutes.push_back(ended.point);
        }
        peak_guests(&mut self.guest_peaks, &sample.guests);
        self.latest = Some(sample);
        self.generation += 1;
        ended
    }

    pub(crate) fn view(&self) -> Option<MemoryView> {
        let latest = self.latest.as_ref()?;
        let points: Arc<[MemoryPoint]> = self
            .minutes
            .iter()
            .copied()
            .chain(self.open.as_ref().map(|open| open.point))
            .collect();
        let mut rows = vec![heading("Memory")];
        let measurements: [(&str, fn(&MemoryUsage) -> u64); 7] = [
            ("Resident", |usage| usage.resident),
            ("Anonymous", |usage| usage.anonymous),
            ("File-backed", |usage| usage.file),
            ("Shared (window buffers)", |usage| usage.shared),
            ("malloc heap", |usage| usage.heap),
            ("malloc heap, free", |usage| usage.heap_free),
            ("wasm memories", |usage| usage.wasm),
        ];
        for (name, read) in measurements {
            let total: u64 = points.iter().map(|point| read(&point.usage)).sum();
            let average = total / points.len().max(1) as u64;
            let peak = points
                .iter()
                .map(|point| read(&point.usage))
                .max()
                .unwrap_or_default();
            rows.push(PerformanceRow {
                heading: false,
                name: name.to_owned(),
                current: bytes(read(&latest.usage)),
                average: bytes(average),
                peak: bytes(peak),
            });
        }
        if !latest.guests.is_empty() {
            rows.push(heading("wasm memory by guest"));
        }
        for (name, current) in &latest.guests {
            rows.push(PerformanceRow {
                heading: false,
                name: name.clone(),
                current: bytes(*current),
                average: "-".to_owned(),
                peak: bytes(self.guest_peaks.get(name).copied().unwrap_or(*current)),
            });
        }
        Some(MemoryView {
            generation: self.generation,
            points,
            now: latest.at,
            rows,
            file: self.file.as_ref().map(|file| file.display().to_string()),
        })
    }
}

fn peak_guests(peaks: &mut BTreeMap<String, u64>, guests: &[(String, u64)]) {
    for (name, bytes) in guests {
        let peak = peaks.entry(name.clone()).or_default();
        *peak = (*peak).max(*bytes);
    }
}

fn heading(name: &str) -> PerformanceRow {
    PerformanceRow {
        heading: true,
        name: name.to_owned(),
        current: String::new(),
        average: String::new(),
        peak: String::new(),
    }
}

pub(crate) fn bytes(count: u64) -> String {
    format!("{:7.1} MiB", count as f64 / f64::from(1 << 20))
}

fn history() -> MutexGuard<'static, History> {
    static HISTORY: OnceLock<Mutex<History>> = OnceLock::new();
    HISTORY
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|held| held.into_inner())
}

/// Whether a Performance panel is open, which each sample then wakes the host to redraw, and
/// what a sampler that samples only while watched parks on.
/// The system is short of memory while less than this share of it is available
/// (`MemAvailable` of `MemTotal`).
const PRESSED_BELOW: f64 = 0.1;

/// Whether the system was short of memory at the last tick (`pressed`).
static PRESSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

thread_local! {
    /// What a test says of the pressure in place of the system, on the host's thread
    /// (`press_for_test`).
    static PRESSED_FOR_TEST: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Whether the system is short of memory, as the last tick read it, or as a test said.
pub(crate) fn pressed() -> bool {
    PRESSED_FOR_TEST
        .get()
        .unwrap_or_else(|| PRESSED.load(std::sync::atomic::Ordering::Relaxed))
}

/// Has the host on this thread take the system to be short of memory, or not, whatever it is:
/// a test's seam (`testing::press_memory`). None reads the system again.
pub(crate) fn press_for_test(pressed: Option<bool>) {
    PRESSED_FOR_TEST.set(pressed);
}

/// Whether less than `PRESSED_BELOW` of the system's memory is available, from
/// `/proc/meminfo`; never, where it cannot be read.
fn system_pressed() -> bool {
    let Ok(info) = std::fs::read_to_string("/proc/meminfo") else {
        return false;
    };
    let field = |name: &str| {
        info.lines()
            .find_map(|line| line.strip_prefix(name))
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|kib| kib.parse::<u64>().ok())
    };
    match (field("MemTotal:"), field("MemAvailable:")) {
        (Some(total), Some(available)) if total > 0 => {
            (available as f64) < (total as f64) * PRESSED_BELOW
        }
        _ => false,
    }
}

static WATCHED: Mutex<bool> = Mutex::new(false);
static WATCHING: Condvar = Condvar::new();

fn watched() -> MutexGuard<'static, bool> {
    WATCHED.lock().unwrap_or_else(|held| held.into_inner())
}

/// Whether a Performance panel is open, which each sample then wakes the host to redraw. A
/// sampler started by `start_watched` samples only while one is.
pub(crate) fn watch(watched_now: bool) {
    let mut watching = watched();
    if *watching != watched_now {
        *watching = watched_now;
        WATCHING.notify_all();
    }
}

/// Counts the samples taken: the view changes only when it does.
pub(crate) fn generation() -> u64 {
    history().generation
}

pub(crate) fn view() -> Option<MemoryView> {
    history().view()
}

/// Starts sampling for good, once a process, written to `memory.tsv` in the state directory:
/// the desktop's, whose file outlives a run.
pub(crate) fn start() {
    let log = match crate::login_session::state_directory() {
        Some(directory) => match Log::open(&directory) {
            Ok(log) => Some(log),
            Err(error) => {
                eprintln!("be-host: memory statistics are not written to a file: {error}");
                None
            }
        },
        None => None,
    };
    begin(log, true);
}

/// Starts sampling only while a Performance panel is open (`watch`), once a process, written
/// nowhere: a root's, which keeps no data directory and must not touch a desktop
/// session's file. While nothing watches it only reads the pressure each tick.
pub(crate) fn start_watched() {
    begin(None, false);
}

/// Starts the sampling thread, once a process: sampling `always`, or only while watched.
fn begin(log: Option<Log>, always: bool) {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    history().file = log.as_ref().map(|log| log.path.clone());
    let started = std::thread::Builder::new()
        .name("memory statistics".to_owned())
        .spawn(move || run(log, always));
    if let Err(error) = started {
        eprintln!("be-host: memory statistics did not start: {error}");
    }
}

fn run(mut log: Option<Log>, always: bool) {
    be_wasm_thread_priority::background();
    loop {
        let pressed = system_pressed();
        let changed = PRESSED.swap(pressed, std::sync::atomic::Ordering::Relaxed) != pressed;
        let watching = *watched();
        if always || watching {
            let ended = history().record(sample());
            if let (Some(ended), Some(writing)) = (ended, log.as_mut())
                && let Err(error) = writing.write(&ended)
            {
                eprintln!("be-host: memory statistics stopped being written: {error}");
                log = None;
            }
        }
        if watching || changed {
            be_host_base::host::wake();
        }
        // Until the next tick; one that samples only while watched samples at once when
        // watching starts.
        let _ = WATCHING
            .wait_timeout_while(watched(), INTERVAL, |now| always || *now == watching)
            .unwrap_or_else(|held| held.into_inner());
    }
}

/// The process's resident memory and each wasm guest's linear memory, as `NAME BYTES` lines,
/// which drive's `memory` lists.
pub(crate) fn lines() -> Vec<String> {
    let Sample { usage, guests, .. } = sample();
    std::iter::once(format!("resident {}", usage.resident))
        .chain(
            guests
                .into_iter()
                .map(|(name, bytes)| format!("{name} {bytes}")),
        )
        .collect()
}

fn sample() -> Sample {
    let guests = be_wasm_host::memories();
    let mut usage = std::fs::read_to_string("/proc/self/status")
        .map(|status| from_status(&status))
        .unwrap_or_default();
    usage.wasm = guests.iter().map(|(_, bytes)| bytes).sum();
    (usage.heap, usage.heap_free) = heap();
    Sample {
        at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        usage,
        guests,
    }
}

/// Reads resident memory from `/proc/self/status`, whose `RssAnon`, `RssFile` and `RssShmem`
/// sum to `VmRSS`.
pub(crate) fn from_status(status: &str) -> MemoryUsage {
    let mut usage = MemoryUsage::default();
    for line in status.lines() {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let field = match name {
            "VmRSS" => &mut usage.resident,
            "RssAnon" => &mut usage.anonymous,
            "RssFile" => &mut usage.file,
            "RssShmem" => &mut usage.shared,
            _ => continue,
        };
        let kib = value.trim().trim_end_matches("kB").trim();
        *field = kib.parse::<u64>().unwrap_or_default() * 1024;
    }
    usage
}

#[cfg(target_env = "gnu")]
fn heap() -> (u64, u64) {
    // mallinfo2 takes nothing and returns a struct by value.
    // unsafe(ffi)
    let info = unsafe { libc::mallinfo2() };
    ((info.arena + info.hblkhd) as u64, info.fordblks as u64)
}

#[cfg(not(target_env = "gnu"))]
fn heap() -> (u64, u64) {
    (0, 0)
}

struct Log {
    path: PathBuf,
    file: File,
    lines: usize,
}

impl Log {
    fn open(directory: &Path) -> io::Result<Self> {
        std::fs::create_dir_all(directory)?;
        let path = directory.join(FILE);
        let _ = std::fs::rename(&path, directory.join(PREVIOUS));
        let file = create(&path)?;
        let mut log = Self {
            path,
            file,
            lines: 0,
        };
        writeln!(log.file, "{HEADER}")?;
        Ok(log)
    }

    fn write(&mut self, minute: &Minute) -> io::Result<()> {
        writeln!(self.file, "{}", line(minute))?;
        self.lines += 1;
        if self.lines >= 2 * MINUTES {
            self.trim()?;
        }
        Ok(())
    }

    /// Keeps the file to the last two days, rewriting it once it holds four.
    fn trim(&mut self) -> io::Result<()> {
        let mut kept: Vec<String> = BufReader::new(File::open(&self.path)?)
            .lines()
            .skip(1)
            .collect::<io::Result<_>>()?;
        let kept = kept.split_off(kept.len().saturating_sub(MINUTES));
        let fresh = self.path.with_extension("tsv.new");
        let mut file = create(&fresh)?;
        writeln!(file, "{HEADER}")?;
        for line in &kept {
            writeln!(file, "{line}")?;
        }
        std::fs::rename(&fresh, &self.path)?;
        self.file = file;
        self.lines = kept.len();
        Ok(())
    }
}

fn create(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
}

/// A minute as a line of `memory.tsv`: sizes in KiB, and each guest as `name=KiB`, split by `;`.
pub(crate) fn line(minute: &Minute) -> String {
    let usage = minute.point.usage;
    let guests: Vec<String> = minute
        .guests
        .iter()
        .map(|(name, bytes)| format!("{name}={}", bytes / 1024))
        .collect();
    format!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        minute.point.at,
        usage.resident / 1024,
        usage.anonymous / 1024,
        usage.file / 1024,
        usage.shared / 1024,
        usage.heap / 1024,
        usage.heap_free / 1024,
        usage.wasm / 1024,
        guests.join(";")
    )
}

#[cfg(test)]
mod tests;
