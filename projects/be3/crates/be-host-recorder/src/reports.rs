//! The reports of a host's data directory, each a directory of `reports/` by its id: `report.json`
//! (`About`), `text.txt`, `performance.txt`, `picture.png` and `small.png`, that picture as the
//! list shows it. `reports/recording` is there while the host is to record, and `reports/logs`
//! holds the recordings (`logs`), whose files each report names.

use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Cursor, Write as _},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use be_host_root::keeper::{Fault, Keeper, Kept, Moment, Shot, Zip};
use be_wasm_host::tape;
use be_wasm_root_api::{Device, Recording, Report, ReportPicture};
use image::{DynamicImage, ImageFormat, RgbaImage, imageops::FilterType};

use crate::{
    log::Header,
    logs,
    recorder::{Guest, Guests, LeftOut, Recorded, Recorder, Writes, hex, lock, nanos},
};

/// The directory of the reports in a host's data directory.
const REPORTS: &str = "reports";
const RECORDING: &str = "recording";
pub(crate) const ABOUT: &str = "report.json";
pub(crate) const TEXT: &str = "text.txt";
const PERFORMANCE: &str = "performance.txt";
const PICTURE: &str = "picture.png";
const SMALL: &str = "small.png";
pub(crate) const LOGS: &str = "logs";
/// Where the one file reports are saved as says which have no recordings in it.
const WITHOUT: &str = "without-recordings.txt";
/// The one file reports are saved as.
const ZIP: &str = "reports.zip";

/// The most pixels a picture is high and wide in the list.
const SMALL_SIZE: u32 = 480;
/// The largest file of reports, which a chat still takes.
const LARGEST: u64 = 25 * 1000 * 1000;
/// The most bytes the disk holds of one guest from its start, past which it is recorded no more.
const LONG: u64 = 32 << 20;
/// How long what is recorded waits to be written.
const WAITS: Duration = Duration::from_secs(1);
/// How long `finish` waits for the disk.
const PATIENCE: Duration = Duration::from_secs(2);

/// Keeps the reports of one host.
pub struct Reports {
    shared: Arc<Shared>,
    now: AtomicBool,
    next: AtomicBool,
    /// What its thread does, in order, once it was asked anything.
    asks: Mutex<Option<mpsc::Sender<Asked>>>,
}

type Job = Box<dyn FnOnce(&Shared) + Send>;

enum Asked {
    Job(Job),
    /// Everything recorded is to be written, at once or in a while (`WAITS`).
    Write {
        now: bool,
    },
}

struct Shared {
    directory: PathBuf,
    /// This run, by when it began in milliseconds since the Unix epoch.
    run: u64,
    guests: Arc<Guests>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// The newest first.
    reports: Vec<Report>,
    /// What each holds of the recordings.
    recordings: BTreeMap<u64, Vec<Recorded>>,
    /// Those marked in this run.
    marked: Vec<u64>,
    /// Those whose text the disk does not hold yet.
    unwritten: BTreeSet<u64>,
    /// How many jobs its thread has yet to do.
    jobs: usize,
    /// How many bytes of recordings the disk holds.
    logs: u64,
    /// How many of them were written in this run, and how long that took.
    written: u64,
    worked: Duration,
    faults: Vec<Fault>,
    /// The modules a fault was kept of in this run.
    faulted: BTreeSet<String>,
    changed: Option<Arc<dyn Fn() + Send + Sync>>,
}

/// What `report.json` holds.
#[derive(serde::Deserialize, serde::Serialize)]
pub struct About {
    /// In nanoseconds since the Unix epoch.
    pub marked: u64,
    pub fault: Option<String>,
    pub on: Ran,
    pub recordings: Vec<Recorded>,
    pub(crate) root_memory: Option<MemoryCost>,
}

/// What a run is of.
#[derive(serde::Deserialize, serde::Serialize)]
pub struct Ran {
    /// Git's hash of the tree it was built from.
    pub build: String,
    pub system: String,
    pub device: String,
}

impl Ran {
    fn on(device: &Device) -> Self {
        Self {
            build: be_lib_build_id::metadata()
                .map_or_else(|_| "unknown".to_owned(), |build| build.id.clone()),
            system: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            device: format!("{:?} {}", device.class, device.name),
        }
    }
}

/// What keeping a copy of the root's memory would cost on this device.
#[derive(serde::Deserialize, serde::Serialize)]
pub(crate) struct MemoryCost {
    bytes: usize,
    copied_in_ms: f64,
    hashed_in_ms: f64,
    compressed_in_ms: f64,
    compressed_bytes: usize,
}

impl Reports {
    /// Those of the host whose data directory is `data`, which it records in if it was to.
    pub fn open(data: &Path) -> Arc<dyn Keeper> {
        let directory = data.join(REPORTS);
        let now = directory.join(RECORDING).exists();
        let run = std::time::SystemTime::UNIX_EPOCH.elapsed();
        Arc::new(Self {
            shared: Arc::new(Shared {
                directory,
                run: u64::try_from(run.unwrap_or_default().as_millis()).unwrap_or(u64::MAX),
                guests: Arc::default(),
                state: Mutex::default(),
            }),
            now: AtomicBool::new(now),
            next: AtomicBool::new(now),
            asks: Mutex::default(),
        })
    }

    /// What asks its thread, which starts with the first.
    fn hand(&self) -> Option<Hand> {
        let mut asks = lock(&self.asks);
        if asks.is_none() {
            let (sender, asked) = mpsc::channel();
            let shared = Arc::clone(&self.shared);
            let started = std::thread::Builder::new()
                .name("reports".to_owned())
                .spawn(move || {
                    be_wasm_thread_priority::background();
                    shared.work(&asked);
                });
            match started {
                Ok(_) => *asks = Some(sender),
                Err(why) => eprintln!("be-host: the reports' thread did not start: {why}"),
            }
        }
        Some(Hand {
            shared: Arc::clone(&self.shared),
            asks: asks.clone()?,
        })
    }

    /// Has its thread do `job` after what it was asked before.
    fn ask(&self, job: impl FnOnce(&Shared) + Send + 'static) {
        if let Some(hand) = self.hand() {
            hand.ask(job);
        }
    }
}

/// Asks the thread, for whoever it is given to.
struct Hand {
    shared: Arc<Shared>,
    asks: mpsc::Sender<Asked>,
}

impl Hand {
    fn ask(&self, job: impl FnOnce(&Shared) + Send + 'static) {
        lock(&self.shared.state).jobs += 1;
        let _ = self.asks.send(Asked::Job(Box::new(job)));
    }
}

impl Writes for Hand {
    fn write_soon(&self, now: bool) {
        let _ = self.asks.send(Asked::Write { now });
    }

    fn left_out(&self) {
        self.shared.change(|_| ());
    }

    fn forget(&self, guests: Vec<Arc<Guest>>) {
        self.ask(move |shared| {
            let of = |guest: String| guests.iter().any(|forgotten| forgotten.id == guest);
            for file in logs::found(&shared.logs()) {
                if of(file.name.guest()) {
                    let gone = std::fs::remove_file(shared.logs().join(file.name.file()));
                    said("a recording was not deleted", gone);
                }
            }
            // What the window showed since may show it too.
            let marked = shared.change(|state| {
                for id in state.marked.clone() {
                    if let Some(report) = state.report(id) {
                        report.pictured = false;
                    }
                }
                state.marked.clone()
            });
            for report in marked {
                for picture in [PICTURE, SMALL] {
                    let gone = std::fs::remove_file(shared.of(report).join(picture));
                    said("a report's picture was not deleted", gone);
                }
            }
        });
    }

    fn failed(&self, guest: &str, why: &str) {
        self.shared.fault(Fault {
            guest: guest.to_owned(),
            why: why.to_owned(),
        });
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
            if !on {
                shared.guests.end();
                let run = std::fs::remove_file(shared.logs().join(logs::run(shared.run)));
                said("a run was not forgotten", run);
                shared.tidy();
                shared.change(|_| ());
            }
            let switch = shared.directory.join(RECORDING);
            let done = match on {
                true => shared.write(&switch, b""),
                false => std::fs::remove_file(&switch),
            };
            said("whether to record was not kept", done);
        });
    }

    fn recorder(&self) -> Option<Arc<dyn tape::Recorder>> {
        let hand = self.hand().filter(|_| self.recording().now)?;
        Some(Arc::new(Recorder {
            run: self.shared.run,
            guests: Arc::clone(&self.shared.guests),
            writes: Arc::new(hand),
        }))
    }

    fn in_front(&self, device: Option<&Device>) {
        if !self.recording().now {
            return;
        }
        let ran = device.map(Ran::on);
        self.ask(move |shared| {
            let run = shared.logs().join(logs::run(shared.run));
            let done = match ran {
                Some(ran) => shared.write(&run, &serde_json::to_vec(&ran).unwrap_or_default()),
                None => {
                    shared.write_out();
                    std::fs::remove_file(&run)
                }
            };
            said("how the run ended was not kept", done);
        });
    }

    fn kept(&self) -> Kept {
        let state = lock(&self.shared.state);
        let recordings = state.recordings.values().flatten();
        let began = recordings.filter(|recorded| !recorded.files.is_empty());
        let since = began.map(|recorded| recorded.began).min();
        drop(state);
        let guests = &self.shared.guests;
        Kept {
            since: since.into_iter().chain(guests.since().map(nanos)).min(),
            left_out: guests.left_out(),
        }
    }

    fn cost(&self) -> String {
        if !self.recording().now {
            return String::new();
        }
        let (steps, most) = self.shared.guests.cost();
        let state = lock(&self.shared.state);
        let began = Duration::from_millis(self.shared.run);
        let ran = std::time::SystemTime::UNIX_EPOCH.elapsed();
        let ran = ran.unwrap_or_default().saturating_sub(began);
        let megabytes = state.written as f64 / 1e6;
        format!(
            "recorder: {steps} steps, written in {:.0} us each on its thread; {megabytes:.1} MB on \
             the disk in {} s, {:.0} MB an hour; at most {} KB waited\n",
            state.worked.as_secs_f64() * 1e6 / steps.max(1) as f64,
            ran.as_secs(),
            megabytes * 3600.0 / ran.as_secs_f64().max(1.0),
            most / 1000,
        )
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
        let recordings = self.shared.guests.mark();
        let id = self.shared.change(|state| {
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
            state.marked.push(id);
            state.recordings.insert(id, recordings.clone());
            id
        });
        let (performance, memory) = (moment.performance, moment.memory);
        let on = Ran::on(&moment.device);
        self.ask(move |shared| {
            shared.write_out();
            let about = About {
                marked,
                fault,
                on,
                recordings,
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
        if self.shared.guests.private() {
            return;
        }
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
            state
                .recordings
                .retain(|report, _| !reports.contains(report));
        });
        self.ask(move |shared| {
            for report in reports {
                let gone = std::fs::remove_dir_all(shared.of(report));
                said("a report was not deleted", gone);
            }
            shared.tidy();
        });
    }

    fn zip(&self, reports: Vec<u64>, answer: Box<dyn FnOnce(Result<Zip, String>) + Send>) {
        self.ask(move |shared| {
            shared.write_out();
            answer(shared.zip(&reports));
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
        if lock(&self.asks).is_none() {
            return;
        }
        let (done, waits) = mpsc::channel();
        self.ask(move |shared| {
            shared.write_out();
            let _ = done.send(());
        });
        let _ = waits.recv_timeout(PATIENCE);
    }
}

pub(crate) fn said(what: &str, done: std::io::Result<()>) {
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

    /// Does what it is asked, in order, and writes what is recorded in time, for as long as anyone
    /// may ask.
    fn work(&self, asked: &mpsc::Receiver<Asked>) {
        let mut writes: Option<Instant> = None;
        loop {
            let next = match writes {
                None => asked.recv().map_err(mpsc::RecvTimeoutError::from),
                Some(at) => asked.recv_timeout(at.saturating_duration_since(Instant::now())),
            };
            match next {
                Ok(Asked::Job(job)) => {
                    job(self);
                    self.did_one();
                }
                Ok(Asked::Write { now }) => {
                    let at = Instant::now() + if now { Duration::ZERO } else { WAITS };
                    writes = Some(writes.map_or(at, |before| before.min(at)));
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    writes = None;
                    self.write_out();
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn logs(&self) -> PathBuf {
        self.directory.join(LOGS)
    }

    /// Writes everything recorded so far.
    fn write_out(&self) {
        let started = Instant::now();
        let (mut added, mut changed) = (0, false);
        self.guests.take(|guest, part, bytes| {
            let path = self.logs().join(logs::file(&guest.id, part));
            changed |= match logs::append(&path, bytes) {
                Ok(kept) => {
                    added += kept;
                    guest.kept(kept) > LONG && guest.leave_out(LeftOut::Long)
                }
                Err(why) => {
                    eprintln!("be-host: a recording was not written: {why}");
                    guest.leave_out(LeftOut::Unwritten)
                }
            };
        });
        let mut state = lock(&self.state);
        state.worked += started.elapsed();
        state.written += added;
        state.logs += added;
        let too_many = logs::too_many(state.logs);
        drop(state);
        if too_many {
            self.tidy();
        }
        if changed {
            self.change(|_| ());
        }
    }

    /// Deletes the recordings nobody has a use for, and the oldest past what all may hold.
    fn tidy(&self) {
        let guests = self.guests.all();
        let ours = guests.iter();
        let ours = ours.filter_map(|guest| Some((guest.id.clone(), guest.runs()?)));
        let recordings = lock(&self.state).recordings.clone();
        let named = recordings.into_values().flatten();
        let named = named.flat_map(|recorded| recorded.files).collect();
        let left = logs::tidy(&self.logs(), &named, &ours.collect());
        lock(&self.state).logs = left;
    }

    /// Makes a report of each run before this that ended while it was in front, by no word of its
    /// own.
    fn report_ends(&self) {
        let mut files = None;
        for (run, ran) in logs::runs(&self.logs()) {
            if run == self.run {
                continue;
            }
            let files = files.get_or_insert_with(|| logs::found(&self.logs()));
            let mut recordings = BTreeMap::<usize, Recorded>::new();
            let mut last = Duration::from_millis(run);
            for file in files.iter().filter(|file| file.name.run == run) {
                last = last.max(file.at);
                let recorded = recordings.entry(file.name.guest).or_insert_with(|| {
                    let first = std::fs::read(self.logs().join(file.name.file())).ok();
                    let header = Header::read(logs::unpack(first)).ok();
                    header.map_or_else(Recorded::default, |header| Recorded {
                        guest: header.name,
                        module: hex(&header.module),
                        began: nanos(header.at),
                        ..Recorded::default()
                    })
                });
                recorded.files.push(file.name.file());
            }
            let about = About {
                marked: nanos(last),
                fault: Some("The app ended by itself.".to_owned()),
                on: serde_json::from_slice(&ran).unwrap_or(Ran {
                    build: String::new(),
                    system: String::new(),
                    device: String::new(),
                }),
                recordings: recordings.into_values().collect(),
                root_memory: None,
            };
            let about = serde_json::to_vec_pretty(&about).unwrap_or_default();
            let id = nanos(last) / 1_000_000;
            let kept = self
                .write(&self.of(id).join(ABOUT), &about)
                .and_then(|()| std::fs::remove_file(self.logs().join(logs::run(run))));
            said("a run that ended by itself was not kept", kept);
        }
    }

    fn load(&self) {
        self.report_ends();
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
            let report = Report {
                id,
                marked: about.marked,
                fault: about.fault,
                text: std::fs::read_to_string(directory.join(TEXT)).unwrap_or_default(),
                pictured: directory.join(SMALL).exists(),
            };
            found.push((report, about.recordings));
        }
        if !found.is_empty() {
            self.change(|state| {
                for (report, recordings) in found {
                    // One marked in this run is there already.
                    if state.report(report.id).is_none() {
                        state.recordings.insert(report.id, recordings);
                        state.add(report);
                    }
                }
            });
        }
        self.tidy();
    }

    /// One file with every file of `reports` and the recordings they name. Of one that would be
    /// larger than a chat takes, the recordings of the oldest are left out, then the pictures are
    /// those of the list.
    fn zip(&self, reports: &[u64]) -> Result<Zip, String> {
        let told = |why: zip::result::ZipError| why.to_string();
        let size = |path: PathBuf| std::fs::metadata(path).map_or(0, |about| about.len());
        let sizes = |picture| {
            let files = reports.iter().flat_map(|report| {
                [ABOUT, TEXT, PERFORMANCE, picture].map(|name| size(self.of(*report).join(name)))
            });
            files.sum::<u64>()
        };
        let picture = match sizes(PICTURE) > LARGEST {
            true => SMALL,
            false => PICTURE,
        };
        let mut bytes = sizes(picture);
        let (mut recordings, mut without) = (BTreeSet::new(), Vec::new());
        let mut newest = reports.to_vec();
        newest.sort_unstable_by(|one, other| other.cmp(one));
        let named = lock(&self.state).recordings.clone();
        for report in newest {
            let files = named.get(&report).into_iter().flatten();
            let files: BTreeSet<&String> = files.flat_map(|recorded| &recorded.files).collect();
            let more = files.difference(&recordings);
            let more: u64 = more.map(|file| size(self.logs().join(file))).sum();
            if !without.is_empty() || bytes + more > LARGEST {
                without.push(report);
            } else {
                bytes += more;
                recordings.extend(files);
            }
        }

        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let packed = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        // Pictures and recordings are packed already.
        let stored = packed.compression_method(zip::CompressionMethod::Stored);
        zip.set_comment(be_lib_build_id::RECORDER).map_err(told)?;
        let mut add = |name: String, path: PathBuf, options| {
            let Ok(bytes) = std::fs::read(path) else {
                return Ok(());
            };
            zip.start_file(name, options).map_err(told)?;
            zip.write_all(&bytes).map_err(|why| why.to_string())
        };
        for report in reports {
            for name in [ABOUT, TEXT, PERFORMANCE, picture] {
                let options = if name == picture { stored } else { packed };
                add(
                    format!("{report}/{name}"),
                    self.of(*report).join(name),
                    options,
                )?;
            }
        }
        for file in recordings {
            add(format!("{LOGS}/{file}"), self.logs().join(file), stored)?;
        }
        if !without.is_empty() {
            let said: Vec<String> = without.iter().map(u64::to_string).collect();
            zip.start_file(WITHOUT, packed).map_err(told)?;
            zip.write_all(said.join("\n").as_bytes())
                .map_err(|why| why.to_string())?;
        }
        let bytes = zip.finish().map(Cursor::into_inner).map_err(told)?;
        Ok(Zip { bytes, without })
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

/// The name of each guest of the last run of the host whose data directory is `data` and what is
/// kept of it, in the order they were loaded.
pub fn recordings(data: &Path) -> Vec<(String, Vec<u8>)> {
    let directory = data.join(REPORTS).join(LOGS);
    let found = logs::found(&directory);
    let run = found.last().map(|file| file.name.run);
    let mut guests = BTreeMap::<usize, Vec<Vec<u8>>>::new();
    for file in found.iter().filter(|file| Some(file.name.run) == run) {
        let bytes = std::fs::read(directory.join(file.name.file())).unwrap_or_default();
        guests.entry(file.name.guest).or_default().push(bytes);
    }
    let whole = guests.into_values().map(logs::unpack);
    whole
        .filter_map(|whole| Some((Header::read(whole.clone()).ok()?.name, whole)))
        .collect()
}
