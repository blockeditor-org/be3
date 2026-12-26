//! The reports of a host's data directory, each a directory of `reports/` by its id: `report.json`
//! (`About`), `text.txt`, `performance.txt`, `picture.png` and `small.png`, that picture as the
//! list shows it. `reports/recording` is there while the host is to record.

use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Cursor, Write as _},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use be_host_root::keeper::{Fault, Keeper, Moment, Shot};
use be_wasm_host::tape::{self, Answer, Call, Called, Loading, Tape};
use be_wasm_root_api::{Recording, Report, ReportPicture};
use image::{DynamicImage, ImageFormat, RgbaImage, imageops::FilterType};

/// The directory of the reports in a host's data directory.
const REPORTS: &str = "reports";
const RECORDING: &str = "recording";
const ABOUT: &str = "report.json";
const TEXT: &str = "text.txt";
const PERFORMANCE: &str = "performance.txt";
const PICTURE: &str = "picture.png";
const SMALL: &str = "small.png";
/// The one file reports are saved as.
const ZIP: &str = "reports.zip";

/// The most pixels a picture is high and wide in the list.
const SMALL_SIZE: u32 = 480;
/// The largest file of reports, which a chat still takes.
const LARGEST: usize = 25 * 1000 * 1000;
/// How long `finish` waits for the disk.
const PATIENCE: Duration = Duration::from_secs(2);

/// Keeps the reports of one host.
pub struct Reports {
    shared: Arc<Shared>,
    now: AtomicBool,
    next: AtomicBool,
    /// What its thread does, in order, once it was asked anything.
    jobs: Mutex<Option<mpsc::Sender<Job>>>,
}

type Job = Box<dyn FnOnce(&Shared) + Send>;

struct Shared {
    directory: PathBuf,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// The newest first.
    reports: Vec<Report>,
    /// Those whose text the disk does not hold yet.
    unwritten: BTreeSet<u64>,
    /// How many jobs its thread has yet to do.
    jobs: usize,
    /// The modules loaded in this run, each with its SHA-256.
    modules: BTreeMap<String, String>,
    faults: Vec<Fault>,
    /// The modules a fault was kept of in this run.
    faulted: BTreeSet<String>,
    changed: Option<Arc<dyn Fn() + Send + Sync>>,
}

/// What `report.json` holds.
#[derive(serde::Deserialize, serde::Serialize)]
struct About {
    /// In nanoseconds since the Unix epoch.
    marked: u64,
    fault: Option<String>,
    build: String,
    system: String,
    device: String,
    /// The SHA-256 of each module that ran.
    modules: BTreeMap<String, String>,
    root_memory: Option<MemoryCost>,
}

/// What keeping a copy of the root's memory would cost on this device.
#[derive(serde::Deserialize, serde::Serialize)]
struct MemoryCost {
    bytes: usize,
    copied_in_ms: f64,
    hashed_in_ms: f64,
    compressed_in_ms: f64,
    compressed_bytes: usize,
}

fn lock<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

fn nanos(time: Duration) -> u64 {
    u64::try_from(time.as_nanos()).unwrap_or(u64::MAX)
}

impl Reports {
    /// Those of the host whose data directory is `data`, which it records in if it was to.
    pub fn open(data: &Path) -> Arc<dyn Keeper> {
        let directory = data.join(REPORTS);
        let now = directory.join(RECORDING).exists();
        Arc::new(Self {
            shared: Arc::new(Shared {
                directory,
                state: Mutex::default(),
            }),
            now: AtomicBool::new(now),
            next: AtomicBool::new(now),
            jobs: Mutex::default(),
        })
    }

    /// Has its thread do `job` after what it was asked before.
    fn ask(&self, job: impl FnOnce(&Shared) + Send + 'static) {
        let mut jobs = lock(&self.jobs);
        if jobs.is_none() {
            let (sender, asked) = mpsc::channel::<Job>();
            let shared = Arc::clone(&self.shared);
            let started = std::thread::Builder::new()
                .name("reports".to_owned())
                .spawn(move || {
                    be_wasm_thread_priority::background();
                    for job in asked {
                        job(&shared);
                        shared.did_one();
                    }
                });
            match started {
                Ok(_) => *jobs = Some(sender),
                Err(why) => return eprintln!("be-host: the reports' thread did not start: {why}"),
            }
        }
        lock(&self.shared.state).jobs += 1;
        if let Some(jobs) = &*jobs {
            let _ = jobs.send(Box::new(job));
        }
    }
}

impl Keeper for Reports {
    fn recording(&self) -> Recording {
        Recording {
            now: self.now.load(Ordering::SeqCst),
            next: self.next.load(Ordering::SeqCst),
        }
    }

    fn record(&self, on: bool) {
        self.next.store(on, Ordering::SeqCst);
        self.now.fetch_and(on, Ordering::SeqCst);
        self.ask(move |shared| {
            let switch = shared.directory.join(RECORDING);
            let done = match on {
                true => shared.write(&switch, b""),
                false => std::fs::remove_file(&switch),
            };
            said("whether to record was not kept", done);
        });
    }

    fn recorder(&self) -> Option<Arc<dyn tape::Recorder>> {
        self.recording()
            .now
            .then(|| Arc::new(Hears(Arc::clone(&self.shared))) as Arc<dyn tape::Recorder>)
    }

    fn watch(&self, changed: Arc<dyn Fn() + Send + Sync>) {
        lock(&self.shared.state).changed = Some(changed);
        self.ask(Shared::load);
    }

    fn reports(&self) -> Vec<Report> {
        lock(&self.shared.state).reports.clone()
    }

    fn take_faults(&self) -> Vec<Fault> {
        std::mem::take(&mut lock(&self.shared.state).faults)
    }

    fn fault(&self, fault: Fault) {
        self.shared.fault(fault);
    }

    fn mark(&self, moment: Moment) -> u64 {
        let marked = nanos(moment.at);
        let fault = moment
            .fault
            .map(|fault| format!("{} stopped: {}", fault.guest, fault.why));
        let (id, modules) = self.shared.change(|state| {
            let mut id = marked / 1_000_000;
            while state.reports.iter().any(|report| report.id == id) {
                id += 1;
            }
            state.add(Report {
                id,
                marked,
                fault: fault.clone(),
                text: String::new(),
                pictured: false,
            });
            (id, state.modules.clone())
        });
        let (performance, memory) = (moment.performance, moment.memory);
        let device = format!("{:?} {}", moment.device.class, moment.device.name);
        self.ask(move |shared| {
            let about = About {
                marked,
                fault,
                build: be_lib_build_id::metadata()
                    .map_or_else(|_| "unknown".to_owned(), |build| build.id.clone()),
                system: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
                device,
                modules,
                root_memory: memory.map(|(memory, copied)| MemoryCost::of(&memory, copied)),
            };
            let directory = shared.of(id);
            let about = serde_json::to_vec_pretty(&about).unwrap_or_default();
            said(
                "a report was not kept",
                shared
                    .write(&directory.join(PERFORMANCE), performance.as_bytes())
                    .and_then(|()| shared.write(&directory.join(ABOUT), &about)),
            );
        });
        id
    }

    fn shot(&self, report: u64, shot: Shot) {
        self.ask(move |shared| {
            let Shot {
                width,
                height,
                pixels,
            } = shot;
            let Some(picture) = RgbaImage::from_raw(width, height, pixels) else {
                return;
            };
            let picture = DynamicImage::ImageRgba8(picture);
            let small = picture.resize(SMALL_SIZE, SMALL_SIZE, FilterType::Triangle);
            let directory = shared.of(report);
            // One deleted meanwhile stays so.
            if !directory.exists() {
                return;
            }
            for (name, picture) in [(PICTURE, picture), (SMALL, small)] {
                let mut encoded = Cursor::new(Vec::new());
                if let Err(why) = picture.to_rgb8().write_to(&mut encoded, ImageFormat::Png) {
                    return eprintln!("be-host: a report's picture was not made: {why}");
                }
                let kept = shared.write(&directory.join(name), encoded.get_ref());
                if kept.is_err() {
                    return said("a report's picture was not kept", kept);
                }
            }
            shared.change(|state| {
                if let Some(report) = state.report(report) {
                    report.pictured = true;
                }
            });
        });
    }

    fn picture(&self, report: u64, answer: Box<dyn FnOnce(Option<ReportPicture>) + Send>) {
        self.ask(move |shared| {
            let small = std::fs::read(shared.of(report).join(SMALL)).ok();
            let small = small.and_then(|small| image::load_from_memory(&small).ok());
            answer(small.map(|small| {
                let small = small.into_rgba8();
                ReportPicture {
                    width: small.width(),
                    height: small.height(),
                    pixels: small.into_raw(),
                }
            }));
        });
    }

    fn write(&self, report: u64, text: String) {
        let mut state = lock(&self.shared.state);
        let Some(kept) = state.report(report) else {
            return;
        };
        kept.text = text;
        let first = state.unwritten.insert(report);
        drop(state);
        if first {
            self.ask(move |shared| {
                let mut state = lock(&shared.state);
                state.unwritten.remove(&report);
                let text = state.report(report).map(|report| report.text.clone());
                drop(state);
                if let Some(text) = text {
                    let kept = shared.write(&shared.of(report).join(TEXT), text.as_bytes());
                    said("a report's text was not kept", kept);
                }
            });
        }
    }

    fn delete(&self, reports: Vec<u64>) {
        self.shared.change(|state| {
            state.reports.retain(|report| !reports.contains(&report.id));
        });
        self.ask(move |shared| {
            for report in reports {
                let gone = std::fs::remove_dir_all(shared.of(report));
                said("a report was not deleted", gone);
            }
        });
    }

    fn zip(&self, reports: Vec<u64>, answer: Box<dyn FnOnce(Result<Vec<u8>, String>) + Send>) {
        self.ask(move |shared| {
            let zipped = shared.zip(&reports, false).and_then(|whole| {
                // Pictures as large as the screen are what a file too large has.
                match whole.len() > LARGEST {
                    true => shared.zip(&reports, true),
                    false => Ok(whole),
                }
            });
            answer(zipped);
        });
    }

    fn keep(&self, zip: Vec<u8>) -> Result<PathBuf, String> {
        let path = self.shared.directory.join(ZIP);
        self.shared
            .write(&path, &zip)
            .map(|()| path)
            .map_err(|why| why.to_string())
    }

    fn busy(&self) -> bool {
        lock(&self.shared.state).jobs > 0
    }

    fn finish(&self) {
        if lock(&self.jobs).is_none() {
            return;
        }
        let (done, waits) = mpsc::channel();
        self.ask(move |_| {
            let _ = done.send(());
        });
        let _ = waits.recv_timeout(PATIENCE);
    }
}

fn said(what: &str, done: std::io::Result<()>) {
    if let Err(why) = done
        && why.kind() != std::io::ErrorKind::NotFound
    {
        eprintln!("be-host: {what}: {why}");
    }
}

impl State {
    fn report(&mut self, id: u64) -> Option<&mut Report> {
        self.reports.iter_mut().find(|report| report.id == id)
    }

    fn add(&mut self, report: Report) {
        let newer = |other: &Report| other.marked >= report.marked;
        let at = self.reports.partition_point(newer);
        self.reports.insert(at, report);
    }
}

impl Shared {
    fn of(&self, report: u64) -> PathBuf {
        self.directory.join(report.to_string())
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        if let Some(directory) = path.parent() {
            std::fs::create_dir_all(directory)?;
        }
        std::fs::write(path, bytes)
    }

    /// Changes what the host shows, and says so.
    fn change<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        let mut state = lock(&self.state);
        let answer = change(&mut state);
        let changed = state.changed.clone();
        drop(state);
        if let Some(changed) = changed {
            changed();
        }
        answer
    }

    fn did_one(&self) {
        let mut state = lock(&self.state);
        state.jobs -= 1;
        let changed = state.changed.clone().filter(|_| state.jobs == 0);
        drop(state);
        if let Some(changed) = changed {
            changed();
        }
    }

    fn fault(&self, fault: Fault) {
        if lock(&self.state).faulted.contains(&fault.guest) {
            return;
        }
        self.change(|state| {
            if state.faulted.insert(fault.guest.clone()) {
                state.faults.push(fault);
            }
        });
    }

    fn load(&self) {
        let entries = std::fs::read_dir(&self.directory).into_iter().flatten();
        let mut found = Vec::new();
        for entry in entries.flatten() {
            let Some(id) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse().ok())
            else {
                continue;
            };
            let directory = entry.path();
            let about = std::fs::read(directory.join(ABOUT)).ok();
            let Some(about) = about.and_then(|about| serde_json::from_slice::<About>(&about).ok())
            else {
                continue;
            };
            found.push(Report {
                id,
                marked: about.marked,
                fault: about.fault,
                text: std::fs::read_to_string(directory.join(TEXT)).unwrap_or_default(),
                pictured: directory.join(SMALL).exists(),
            });
        }
        if found.is_empty() {
            return;
        }
        self.change(|state| {
            for report in found {
                // One marked in this run is there already.
                if state.report(report.id).is_none() {
                    state.add(report);
                }
            }
        });
    }

    /// One file with every file of `reports`, with pictures as `small` as the list's or whole.
    fn zip(&self, reports: &[u64], small: bool) -> Result<Vec<u8>, String> {
        let told = |why: zip::result::ZipError| why.to_string();
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let packed = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        // A picture is packed already.
        let stored = packed.compression_method(zip::CompressionMethod::Stored);
        let picture = if small { SMALL } else { PICTURE };
        zip.set_comment(be_lib_build_id::RECORDER).map_err(told)?;
        for report in reports {
            let files = [ABOUT, TEXT, PERFORMANCE, picture];
            for name in files {
                let Ok(bytes) = std::fs::read(self.of(*report).join(name)) else {
                    continue;
                };
                let options = if name == picture { stored } else { packed };
                zip.start_file(format!("{report}/{name}"), options)
                    .map_err(told)?;
                zip.write_all(&bytes).map_err(|why| why.to_string())?;
            }
        }
        zip.finish().map(Cursor::into_inner).map_err(told)
    }
}

impl MemoryCost {
    fn of(memory: &[u8], copied: Duration) -> Self {
        let ms = |time: Duration| time.as_secs_f64() * 1000.0;
        let started = Instant::now();
        std::hint::black_box(xxhash_rust::xxh3::xxh3_64(memory));
        let hashed = started.elapsed();
        let started = Instant::now();
        let compressed = zstd::bulk::compress(memory, 1).map_or(0, |compressed| compressed.len());
        Self {
            bytes: memory.len(),
            copied_in_ms: ms(copied),
            hashed_in_ms: ms(hashed),
            compressed_in_ms: ms(started.elapsed()),
            compressed_bytes: compressed,
        }
    }
}

/// Hears which modules the guests are of, and why those that fail do.
struct Hears(Arc<Shared>);

impl tape::Recorder for Hears {
    fn tape(&self, loading: Loading<'_>) -> Option<Box<dyn Tape>> {
        let module = loading.module.iter().map(|byte| format!("{byte:02x}"));
        lock(&self.0.state)
            .modules
            .insert(loading.name.to_owned(), module.collect());
        Some(Box::new(Hearing {
            shared: Arc::clone(&self.0),
            name: loading.name.to_owned(),
        }))
    }
}

struct Hearing {
    shared: Arc<Shared>,
    name: String,
}

impl Tape for Hearing {
    fn delivered(&mut self, _frames: &[Vec<u8>]) {}

    fn began(&mut self, _call: Call) {}

    fn called(&mut self, _called: &Called<'_>) -> Option<Answer<'static>> {
        None
    }

    fn answered(&mut self, _answer: Answer<'_>) {}

    fn sent(&mut self, _frame: &[u8]) {}

    fn ended(&mut self, _returned: bool, failure: Option<&str>) {
        if let Some(why) = failure {
            self.shared.fault(Fault {
                guest: self.name.clone(),
                why: why.to_owned(),
            });
        }
    }
}
