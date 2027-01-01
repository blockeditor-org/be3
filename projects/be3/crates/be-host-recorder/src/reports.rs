//! The reports of a host's data directory, each a directory of `reports/` by its id: `report.json`
//! (`About`), `text.txt`, `performance.txt`, `picture.png` and `small.png`, that picture as the
//! list shows it, and a picture of each app's surface in it (`InPicture`). `reports/deleted.json` names those the person deleted and may yet bring back,
//! `reports/recording` is there while the host is to record, and `reports/logs` holds the
//! recordings (`logs`), whose files each report names.

use std::{
    collections::{BTreeMap, BTreeSet},
    io::Cursor,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use be_host_root::keeper::{
    AppShot, Fault, Keeper, Moment, Place, Shot, Told, WindowFrame, ZIP, Zip,
};
use be_wasm_host::tape;
use be_wasm_root_api::{Device, Recording, Report, ReportPicture};
use image::{DynamicImage, ImageFormat, RgbaImage, imageops::FilterType};

use crate::{
    archive,
    large::{self, Key},
    log::Header,
    logs::{self, Ours},
    recorder::{Guest, Guests, LeftOut, Limits, Recorded, Recorder, Writes, hex, lock, nanos},
};

/// The directory of the reports in a host's data directory.
const REPORTS: &str = "reports";
const RECORDING: &str = "recording";
/// The file that holds the ids of the reports that go once nobody can bring them back.
const DELETED: &str = "deleted.json";
pub(crate) const ABOUT: &str = "report.json";
pub(crate) const TEXT: &str = "text.txt";
pub(crate) const PERFORMANCE: &str = "performance.txt";
pub(crate) const PICTURE: &str = "picture.png";
pub(crate) const SMALL: &str = "small.png";
/// What the names of the pictures of its apps begin with.
const APP: &str = "app-";
pub(crate) const LOGS: &str = "logs";
/// The extension of a file that is not whole yet.
const PART: &str = "tmp";

/// The most pixels a picture is high and wide in the list.
const SMALL_SIZE: u32 = 480;
/// Those of a person's host.
pub(crate) const LIMITS: Limits = Limits {
    due: 8 << 20,
    rests: Duration::from_secs(2),
    must: 16 << 20,
    long: 32 << 20,
    before: Duration::from_secs(60),
};
/// How many reports that a fault marked are kept while nobody wrote in them.
const FAULTS: usize = 10;
/// How long `finish` waits for the disk.
const PATIENCE: Duration = Duration::from_secs(2);

/// Keeps the reports of one host.
pub struct Reports {
    shared: Arc<Shared>,
    next: AtomicBool,
    /// Whether its thread was asked for the reports there are.
    read: AtomicBool,
    /// What its thread does, in order, once it was asked anything.
    asks: Mutex<Option<mpsc::Sender<Asked>>>,
}

type Job = Box<dyn FnOnce(&Shared) + Send>;

enum Asked {
    Job(Job),
    /// Everything recorded is to be written within this time.
    Write(Duration),
}

struct Shared {
    directory: PathBuf,
    guests: Arc<Guests>,
    limits: Limits,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// The newest first.
    reports: Vec<Report>,
    /// Whether those there were are among them.
    read: bool,
    /// What each holds of the recordings.
    recordings: BTreeMap<u64, Vec<Recorded>>,
    /// Those marked in this run, each with the guest whose fault did.
    marked: BTreeMap<u64, Option<String>>,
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
    tell: Option<Arc<dyn Fn(Told) + Send + Sync>>,
}

/// What `report.json` holds.
#[derive(serde::Deserialize, serde::Serialize)]
pub struct About {
    /// In nanoseconds since the Unix epoch.
    pub marked: u64,
    pub fault: Option<String>,
    pub on: Ran,
    pub recordings: Vec<Recorded>,
    /// The surfaces of apps that `picture.png` shows.
    pub apps: Vec<InPicture>,
}

/// A surface of an app that a report's picture shows, and the picture there is of its texture as the
/// gpu held it then.
#[derive(serde::Deserialize, serde::Serialize)]
pub struct InPicture {
    /// The guest's `Recorded::guest` and `path`.
    pub guest: String,
    pub path: Vec<u64>,
    pub surface: u32,
    pub file: String,
    /// Where `picture.png` shows it.
    pub places: Vec<Place>,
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

impl Reports {
    /// Those of the host whose data directory is `data`, which it records in if it was to.
    pub fn open(data: &Path) -> Arc<dyn Keeper> {
        Self::within(data, LIMITS)
    }

    /// The same, whose guests' memories are copied as `limits` say.
    pub fn within(data: &Path, limits: Limits) -> Arc<dyn Keeper> {
        let directory = data.join(REPORTS);
        let now = directory.join(RECORDING).exists();
        let run = std::time::SystemTime::UNIX_EPOCH.elapsed();
        let run = u64::try_from(run.unwrap_or_default().as_millis()).unwrap_or(u64::MAX);
        let left = directory.join(DELETED).exists();
        let reports = Arc::new(Self {
            shared: Arc::new(Shared {
                directory,
                guests: Arc::new(Guests::new(run, now)),
                limits,
                state: Mutex::default(),
            }),
            next: AtomicBool::new(now),
            read: AtomicBool::new(false),
            asks: Mutex::default(),
        });
        if left {
            reports.read();
        }
        reports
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

    fn set_deleted(&self, reports: &[u64], deleted: bool) {
        self.shared.change(|state| {
            for report in reports {
                if let Some(report) = state.report(*report) {
                    report.deleted = deleted;
                }
            }
        });
        self.ask(Shared::keep_deleted);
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
    fn write_soon(&self, within: Duration) {
        let _ = self.asks.send(Asked::Write(within));
    }

    fn left_out(&self) {
        self.shared.change(|_| ());
    }

    fn forget(&self, guests: Vec<Arc<Guest>>, larges: BTreeSet<Key>) {
        self.ask(move |shared| {
            let of = |guest: String| guests.iter().any(|forgotten| forgotten.id == guest);
            let found = logs::found(&shared.logs()).into_iter();
            let theirs = found.filter(|file| of(file.name.guest()));
            let run = shared.guests.run;
            // One given to another guest since is written again, or was by now.
            let larges = larges.into_iter();
            let larges = larges.filter(|key| !shared.guests.larges.written(*key));
            let larges = larges.map(|key| large::file(run, key));
            let gone: BTreeSet<String> =
                theirs.map(|file| file.name.file()).chain(larges).collect();
            for file in &gone {
                let path = shared.logs().join(file);
                let bytes = std::fs::metadata(&path).map_or(0, |about| about.len());
                match std::fs::remove_file(path) {
                    Ok(()) => {
                        let mut state = lock(&shared.state);
                        state.logs = state.logs.saturating_sub(bytes);
                    }
                    gone => said("a recording was not deleted", gone),
                }
            }
            // What the window showed since may show it too.
            let marked = shared.change(|state| {
                state.lose(|file| gone.contains(file));
                for fault in &mut state.faults {
                    shared.hide(fault);
                }
                for (id, guest) in state.marked.clone() {
                    if let Some(report) = state.report(id) {
                        report.pictured = false;
                        if let Some(guest) = guest.filter(|guest| shared.guests.hid(guest)) {
                            report.fault = Some(stopped(&guest, HID));
                        }
                    }
                }
                state.marked.keys().copied().collect::<Vec<_>>()
            });
            for report in marked {
                let directory = shared.of(report);
                let pictures = [PICTURE, SMALL].map(|name| directory.join(name));
                for picture in of_apps(&directory).into_iter().chain(pictures) {
                    said(
                        "a report's picture was not deleted",
                        std::fs::remove_file(picture),
                    );
                }
                let mut state = lock(&shared.state);
                let fault = state.report(report).and_then(|report| report.fault.clone());
                drop(state);
                let told = shared.retell(report, |about| {
                    about.fault = fault;
                    about.apps.clear();
                });
                said("a report was not told what is left out of it", told);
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
            now: self.shared.guests.on(),
            next: self.next.load(Ordering::SeqCst),
        }
    }

    fn record(&self, on: bool) {
        self.next.store(on, Ordering::SeqCst);
        if !on {
            self.shared.guests.end();
        }
        self.ask(move |shared| {
            let switch = shared.directory.join(RECORDING);
            let done = match on {
                true => shared.write(&switch, b""),
                false => std::fs::remove_file(&switch),
            };
            said("whether to record was not kept", done);
            if !on {
                let run = std::fs::remove_file(shared.logs().join(logs::run(shared.guests.run)));
                said("a run was not forgotten", run);
                shared.tidy();
                shared.change(|_| ());
            }
        });
    }

    fn recorder(&self) -> Option<Arc<dyn tape::Recorder>> {
        if !self.recording().now {
            return None;
        }
        Some(Arc::new(Recorder {
            guests: Arc::clone(&self.shared.guests),
            writes: Arc::new(self.hand()?),
        }))
    }

    fn framed(&self, at: Instant, due: Option<Instant>, windows: Vec<WindowFrame>) {
        if let Some(writes) = self.recording().now.then(|| self.hand()).flatten() {
            self.shared.guests.framed(at, due, windows, &writes);
        }
    }

    fn shown(&self, of: Instant, at: Instant) {
        if let Some(writes) = self.recording().now.then(|| self.hand()).flatten() {
            self.shared.guests.shown(of, at, &writes);
        }
    }

    fn in_front(&self, device: Option<&Device>) {
        if !self.recording().now {
            return;
        }
        let ran = device.map(Ran::on);
        self.ask(move |shared| {
            let run = shared.logs().join(logs::run(shared.guests.run));
            let done = match ran {
                Some(ran) => shared.write(&run, &serde_json::to_vec(&ran).unwrap_or_default()),
                None => {
                    shared.write_out(true);
                    std::fs::remove_file(&run)
                }
            };
            said("how the run ended was not kept", done);
        });
    }

    fn left_out(&self) -> Vec<String> {
        self.shared.guests.left_out()
    }

    fn cost(&self) -> String {
        if !self.recording().now {
            return String::new();
        }
        let (steps, most) = self.shared.guests.cost();
        let (frames, framed) = self.shared.guests.frames();
        let state = lock(&self.shared.state);
        let began = Duration::from_millis(self.shared.guests.run);
        let ran = std::time::SystemTime::UNIX_EPOCH.elapsed();
        let ran = ran.unwrap_or_default().saturating_sub(began);
        let megabytes = state.written as f64 / 1e6;
        format!(
            "recorder: {steps} steps, written in {:.0} us each on its thread; {megabytes:.1} MB on \
             the disk in {} s, {:.0} MB an hour; at most {} KB waited, and a step {:.1} ms for its \
             guest's memory; {frames} frames of its windows, {} B each\n",
            state.worked.as_secs_f64() * 1e6 / steps.max(1) as f64,
            ran.as_secs(),
            megabytes * 3600.0 / ran.as_secs_f64().max(1.0),
            most / 1000,
            self.shared.guests.held().as_secs_f64() * 1000.0,
            framed / frames.max(1),
        )
    }

    fn watch(&self, tell: Arc<dyn Fn(Told) + Send + Sync>) {
        lock(&self.shared.state).tell = Some(tell);
    }

    fn read(&self) {
        if !self.read.swap(true, Ordering::SeqCst) {
            self.ask(Shared::load);
        }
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
        let guest = moment.fault.as_ref().map(|fault| fault.guest.clone());
        let fault = moment.fault.map(|fault| stopped(&fault.guest, &fault.why));
        let recordings = self.shared.guests.mark(self.shared.limits.before);
        let (id, dropped) = self.shared.change(|state| {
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
                lost: false,
                deleted: false,
            });
            state.marked.insert(id, guest);
            state.recordings.insert(id, recordings.clone());
            (id, state.drop_faults())
        });
        let performance = moment.performance;
        let on = Ran::on(&moment.device);
        self.ask(move |shared| {
            let about = About {
                marked,
                fault,
                on,
                recordings,
                apps: Vec::new(),
            };
            let directory = shared.of(id);
            let about = serde_json::to_vec_pretty(&about).unwrap_or_default();
            // What makes it a report first: it is one whatever of the rest the disk gets.
            said(
                "a report was not kept",
                shared.write(&directory.join(ABOUT), &about).and_then(|()| {
                    shared.write(&directory.join(PERFORMANCE), performance.as_bytes())
                }),
            );
            shared.write_out(true);
            shared.delete(&dropped);
        });
        id
    }

    fn shot(&self, report: u64, shot: Shot, apps: &dyn Fn() -> Vec<AppShot>) {
        let guests = &self.shared.guests;
        if guests.private() {
            return;
        }
        let apps = if guests.on() { apps() } else { Vec::new() };
        self.ask(move |shared| {
            // One may have been given a secret since, and have had what there was deleted before this.
            if shared.guests.private() {
                return;
            }
            let Some(picture) = image_of(shot) else {
                return;
            };
            let small = picture.resize(SMALL_SIZE, SMALL_SIZE, FilterType::Triangle);
            let directory = shared.of(report);
            // One deleted meanwhile stays so.
            if !directory.exists() {
                return;
            }
            for (name, picture) in [(PICTURE, picture), (SMALL, small)] {
                let picture = DynamicImage::ImageRgb8(picture.to_rgb8());
                let kept = shared.write_picture(&directory.join(name), &picture);
                if kept.is_err() {
                    return said("a report's picture was not kept", kept);
                }
            }
            shared.change(|state| {
                if let Some(report) = state.report(report) {
                    report.pictured = true;
                }
            });
            let kept = shared.keep_apps(report, apps);
            let told = shared.retell(report, |about| about.apps = kept);
            said("the pictures of a report's apps were not told", told);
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
        self.set_deleted(&reports, true);
    }

    fn restore(&self, report: u64) {
        self.set_deleted(&[report], false);
    }

    fn forget_deleted(&self) {
        let gone = lock(&self.shared.state).deleted();
        if gone.is_empty() {
            return;
        }
        self.shared.change(|state| state.drop(&gone));
        self.ask(move |shared| {
            shared.delete(&gone);
            shared.drop_zip();
            shared.keep_deleted();
        });
    }

    fn zip(&self, reports: Vec<u64>, answer: Box<dyn FnOnce(Result<Zip, String>) + Send>) {
        self.ask(move |shared| {
            shared.write_out(true);
            shared.drop_zip();
            answer(shared.zip(&reports));
        });
    }

    fn keep(&self, reports: Vec<u64>, answer: Box<dyn FnOnce(Result<PathBuf, String>) + Send>) {
        self.ask(move |shared| {
            let path = shared.directory.join(ZIP);
            answer(shared.zip(&reports).and_then(|zip| {
                let kept = shared.write(&path, &zip.bytes);
                kept.map(|()| path).map_err(|why| why.to_string())
            }));
        });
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
            shared.write_out(true);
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

fn image_of(shot: Shot) -> Option<DynamicImage> {
    RgbaImage::from_raw(shot.width, shot.height, shot.pixels).map(DynamicImage::ImageRgba8)
}

/// The pictures of apps in a report's `directory`.
pub(crate) fn of_apps(directory: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(directory).into_iter().flatten().flatten();
    let mut apps: Vec<PathBuf> = entries
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.starts_with(APP) && name.ends_with(".png")
        })
        .map(|entry| entry.path())
        .collect();
    apps.sort();
    apps
}

/// What a report says of a fault.
fn stopped(guest: &str, why: &str) -> String {
    format!("{guest} stopped: {why}")
}

/// Why a guest that was given a secret stopped, as what it said may quote it.
const HID: &str = "what it said is left out, as it held a secret";

impl State {
    /// Takes out the oldest reports past `FAULTS` that a fault marked and nobody wrote in, and
    /// answers which.
    fn drop_faults(&mut self) -> Vec<u64> {
        let faults = self.reports.iter();
        let faults = faults.filter(|report| report.fault.is_some() && report.text.is_empty());
        let dropped: Vec<u64> = faults.skip(FAULTS).map(|report| report.id).collect();
        self.drop(&dropped);
        dropped
    }

    fn drop(&mut self, reports: &[u64]) {
        self.reports.retain(|report| !reports.contains(&report.id));
        for report in reports {
            self.recordings.remove(report);
            self.marked.remove(report);
        }
    }

    fn deleted(&self) -> Vec<u64> {
        let deleted = self.reports.iter().filter(|report| report.deleted);
        deleted.map(|report| report.id).collect()
    }

    /// Those of its reports that name one of `files` lost it.
    fn lose(&mut self, files: impl Fn(&str) -> bool) {
        for report in &mut self.reports {
            let recorded = self.recordings.get(&report.id).into_iter().flatten();
            report.lost |= recorded.flat_map(|of| &of.files).any(|file| files(file));
        }
    }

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
        // Whole or not at all, wherever the process ends.
        let whole = path.with_extension(PART);
        std::fs::write(&whole, bytes)?;
        std::fs::rename(whole, path)
    }

    fn write_picture(&self, path: &Path, picture: &DynamicImage) -> std::io::Result<()> {
        let mut encoded = Cursor::new(Vec::new());
        let made = picture.write_to(&mut encoded, ImageFormat::Png);
        made.map_err(std::io::Error::other)?;
        self.write(path, encoded.get_ref())
    }

    /// Keeps what the gpu held of `apps` as `report` was marked: of no guest that was given a secret
    /// or is not recorded.
    fn keep_apps(&self, report: u64, apps: Vec<AppShot>) -> Vec<InPicture> {
        let mut kept = Vec::new();
        for app in apps {
            let path = vec![app.instance];
            let Some(guest) = self.guests.open_at(&path) else {
                continue;
            };
            let Some(picture) = (app.read)().and_then(image_of) else {
                continue;
            };
            let name = guest.replace(|letter: char| !letter.is_ascii_alphanumeric(), "-");
            let file = format!("{APP}{name}-{}-{}.png", app.instance, app.surface);
            let written = self.write_picture(&self.of(report).join(&file), &picture);
            if written.is_err() {
                said("the picture of a report's app was not kept", written);
                continue;
            }
            kept.push(InPicture {
                guest,
                path,
                surface: app.surface,
                file,
                places: app.places,
            });
        }
        kept
    }

    /// Deletes what is kept of `reports`.
    fn delete(&self, reports: &[u64]) {
        for report in reports {
            let gone = std::fs::remove_dir_all(self.of(*report));
            said("a report was not deleted", gone);
        }
        if !reports.is_empty() {
            self.tidy();
        }
    }

    /// Has the disk hold which reports are deleted now, for a next start that finds them there.
    fn keep_deleted(&self) {
        let deleted = lock(&self.state).deleted();
        let path = self.directory.join(DELETED);
        let kept = match deleted.is_empty() {
            true => std::fs::remove_file(path),
            false => self.write(&path, &serde_json::to_vec(&deleted).unwrap_or_default()),
        };
        said("which reports were deleted was not kept", kept);
    }

    /// One file with all there is of `reports`.
    fn zip(&self, reports: &[u64]) -> Result<Zip, String> {
        let named = lock(&self.state).recordings.clone();
        archive::write(&self.directory, reports, &named, archive::FULL)
    }

    /// Deletes the file that could not be saved elsewhere (`Keeper::keep`).
    fn drop_zip(&self) {
        let gone = std::fs::remove_file(self.directory.join(ZIP));
        said("the last file of reports was not deleted", gone);
    }

    /// Deletes the files that were being written as the process ended (`write`).
    fn drop_parts(&self) {
        let directories = [self.directory.clone(), self.logs()].into_iter();
        let entries = directories.flat_map(std::fs::read_dir).flatten().flatten();
        for path in entries.map(|entry| entry.path()) {
            if path.extension().is_some_and(|extension| extension == PART) {
                let gone = std::fs::remove_file(path);
                said("part of a file was not deleted", gone);
            }
        }
    }

    /// Leaves out what a guest that was given a secret said as it stopped.
    fn hide(&self, fault: &mut Fault) {
        if self.guests.hid(&fault.guest) {
            HID.clone_into(&mut fault.why);
        }
    }

    /// Changes what the disk holds `report` to be of.
    fn retell(&self, report: u64, change: impl FnOnce(&mut About)) -> std::io::Result<()> {
        let path = self.of(report).join(ABOUT);
        let mut about: About = serde_json::from_slice(&std::fs::read(&path)?)?;
        change(&mut about);
        self.write(&path, &serde_json::to_vec_pretty(&about)?)
    }

    /// Changes what the host shows, and says so.
    fn change<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        let mut state = lock(&self.state);
        let answer = change(&mut state);
        let tell = state.tell.clone();
        drop(state);
        if let Some(tell) = tell {
            tell(Told::Changed);
        }
        answer
    }

    fn did_one(&self) {
        let mut state = lock(&self.state);
        state.jobs -= 1;
        let tell = state.tell.clone().filter(|_| state.jobs == 0);
        drop(state);
        if let Some(tell) = tell {
            tell(Told::Done);
        }
    }

    fn fault(&self, mut fault: Fault) {
        if !self.guests.on() || lock(&self.state).faulted.contains(&fault.guest) {
            return;
        }
        self.hide(&mut fault);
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
                    // One that panics said so, and keeps none after it from being done.
                    let _ = catch_unwind(AssertUnwindSafe(|| job(self)));
                    self.did_one();
                }
                Ok(Asked::Write(within)) => {
                    let at = Instant::now() + within;
                    writes = Some(writes.map_or(at, |before| before.min(at)));
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    self.write_out(false);
                    let again = self.guests.copy_due(self.limits);
                    writes = again.map(|again| Instant::now() + again);
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn logs(&self) -> PathBuf {
        self.directory.join(LOGS)
    }

    /// Writes what is recorded so far (`Guests::take`).
    fn write_out(&self, all: bool) {
        let started = Instant::now();
        let (mut added, mut changed, mut needless) = (0, false, false);
        if all {
            self.guests.settle_all();
        }
        let larges = &self.guests.larges;
        for (key, entry) in larges.take() {
            let path = self.logs().join(large::file(self.guests.run, key));
            match logs::append(&path, &entry) {
                Ok(kept) => {
                    added += kept;
                    larges.wrote(key, kept);
                }
                Err(why) => {
                    eprintln!("be-host: a large frame was not written: {why}");
                    changed |= self.guests.refused(key);
                    let part = std::fs::remove_file(&path);
                    said("what there is of a large frame was not deleted", part);
                }
            }
            self.guests.wrote_large(entry.len());
        }
        self.guests.take(|guest, part, bytes, copied| {
            needless |= copied;
            let path = self.logs().join(logs::file(&guest.id, part));
            let appended = logs::append(&path, bytes);
            changed |= match &appended {
                Ok(kept) => {
                    added += kept;
                    !copied
                        && guest.kept(part, *kept, larges) > self.limits.long
                        && guest.leave_out(LeftOut::Long)
                }
                Err(why) => {
                    eprintln!("be-host: a recording was not written: {why}");
                    guest.leave_out(LeftOut::Unwritten)
                }
            };
            appended.is_ok()
        });
        let mut state = lock(&self.state);
        state.worked += started.elapsed();
        state.written += added;
        state.logs += added;
        needless |= state.logs > logs::LARGEST;
        drop(state);
        if needless {
            self.tidy();
        }
        if changed {
            self.change(|_| ());
        }
    }

    /// Deletes the recordings nobody has a use for, and the oldest past what all may hold.
    fn tidy(&self) {
        // Until then nobody knows which are named.
        if !lock(&self.state).read {
            return;
        }
        let guests = self.guests.all();
        let run = self.guests.run;
        let ours = guests.iter().filter_map(|guest| {
            let larges = guest.larges().into_iter();
            let (runs, first) = guest.needs()?;
            let ours = Ours {
                runs,
                first,
                larges: larges.map(|key| large::file(run, key)).collect(),
            };
            Some((guest.id.clone(), ours))
        });
        let recordings = lock(&self.state).recordings.clone();
        let named = recordings.into_values().flatten();
        let named = named.flat_map(|recorded| recorded.files).collect();
        let tidied = logs::tidy(&self.logs(), &named, run, ours.collect());
        self.guests.crowd(&tidied.crowded);
        lock(&self.state).logs = tidied.left;
        if !tidied.lost.is_empty() || !tidied.crowded.is_empty() {
            self.change(|state| state.lose(|file| tidied.lost.contains(file)));
        }
    }

    /// Makes a report of each run before this that ended while it was in front, by no word of its
    /// own.
    fn report_ends(&self) {
        let mut files = None;
        for (run, ran) in logs::runs(&self.logs()) {
            if run == self.guests.run {
                continue;
            }
            let files = files.get_or_insert_with(|| logs::found(&self.logs()));
            let mut recordings = BTreeMap::<usize, Recorded>::new();
            // Nothing says which of them each guest was given.
            let larges = logs::larges(&self.logs()).into_iter();
            let larges: Vec<String> = larges
                .filter(|(of, ..)| *of == run)
                .map(|(_, large, _)| large)
                .collect();
            let mut last = Duration::from_millis(run);
            let mut parts = BTreeMap::<usize, Vec<&logs::Found>>::new();
            for file in files.iter().filter(|file| file.name.run == run) {
                last = last.max(file.at);
                let of = parts.entry(file.name.guest).or_default();
                // A part that an earlier report names stays when those after it go, as copies of
                // its guest's memory take their place: the recording begins past that gap.
                if of
                    .last()
                    .is_some_and(|last| last.name.part + 1 != file.name.part)
                {
                    of.clear();
                }
                of.push(file);
            }
            for file in parts.into_values().flatten() {
                let recorded = recordings.entry(file.name.guest).or_insert_with(|| {
                    let name = file.name.file();
                    let first = std::fs::read(self.logs().join(&name)).ok();
                    let first = logs::unpack(first.map(|first| (name, first)));
                    let header = Header::read(&first.recording).ok();
                    let header = header.map_or_else(Recorded::default, |header| Recorded {
                        guest: header.name,
                        path: header.path,
                        module: hex(&header.module),
                        began: nanos(header.at + header.from.unwrap_or_default()),
                        ..Recorded::default()
                    });
                    Recorded {
                        files: larges.clone(),
                        ..header
                    }
                });
                recorded.files.push(file.name.file());
                recorded.last = nanos(file.at);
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
                apps: Vec::new(),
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
        self.drop_zip();
        self.drop_parts();
        self.report_ends();
        let mut there: BTreeSet<String> = logs::found(&self.logs())
            .iter()
            .map(|file| file.name.file())
            .collect();
        there.extend(
            logs::larges(&self.logs())
                .into_iter()
                .map(|(_, file, _)| file),
        );
        // What a run deleted that ended before it all went.
        if let Ok(deleted) = std::fs::read(self.directory.join(DELETED)) {
            let deleted: Vec<u64> = serde_json::from_slice(&deleted).unwrap_or_default();
            for report in deleted {
                let gone = std::fs::remove_dir_all(self.of(report));
                said("a report was not deleted", gone);
            }
            self.keep_deleted();
        }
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
                // It was being written or deleted as the process ended.
                if !lock(&self.state).marked.contains_key(&id) {
                    let gone = std::fs::remove_dir_all(&directory);
                    said("what is no report was not deleted", gone);
                }
                continue;
            };
            let report = Report {
                id,
                marked: about.marked,
                fault: about.fault,
                text: std::fs::read_to_string(directory.join(TEXT)).unwrap_or_default(),
                pictured: directory.join(SMALL).exists(),
                lost: false,
                deleted: false,
            };
            found.push((report, about.recordings));
        }
        let dropped = self.change(|state| {
            let mut before = State::default();
            for (report, recordings) in found {
                // One marked in this run is there already.
                if state.report(report.id).is_none() {
                    before.recordings.insert(report.id, recordings);
                    before.add(report);
                }
            }
            before.lose(|file| !there.contains(file));
            for report in before.reports {
                state.add(report);
            }
            state.recordings.append(&mut before.recordings);
            state.read = true;
            state.drop_faults()
        });
        self.delete(&dropped);
        self.tidy();
    }
}
