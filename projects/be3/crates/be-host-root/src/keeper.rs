//! What a development host keeps of what went wrong in it (projects/be3/guides/apps/runtime.md,
//! Reports): whether it records, and the reports a person or a fault marked. be-host-recorder is
//! the one there is, which only a build made for finding faults has: a deployed be-host links none,
//! so it offers none of this.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, PoisonError, Weak},
    time::Duration,
};

use be_wasm_host::tape::Recorder;
use be_wasm_root_api::{Device, Recording, Report, ReportPicture};

/// Opens the keeper of the host whose data directory this is.
pub type Open = fn(&Path) -> Arc<dyn Keeper>;

/// What opens this process's (`keep_with`).
static OPENS: OnceLock<Open> = OnceLock::new();

/// The one file reports are saved as.
pub const ZIP: &str = "reports.zip";

/// Those this process opened.
static OPENED: Mutex<Vec<Weak<dyn Keeper>>> = Mutex::new(Vec::new());

/// Has every host of this process keep reports, from before it starts.
pub fn keep_with(open: Open) {
    OPENS.get_or_init(|| open);
}

/// The keeper of the host whose data directory is `data_dir`, if the process has one.
pub fn open(data_dir: &Path) -> Option<Arc<dyn Keeper>> {
    let keeper = OPENS.get()?(data_dir);
    let mut opened = OPENED.lock().unwrap_or_else(PoisonError::into_inner);
    opened.retain(|opened| opened.strong_count() > 0);
    opened.push(Arc::downgrade(&keeper));
    Some(keeper)
}

/// The system ends this process, from any thread: no run of it ends by a fault any more.
pub fn closes() {
    let opened = OPENED.lock().unwrap_or_else(PoisonError::into_inner);
    for keeper in opened.iter().filter_map(Weak::upgrade) {
        keeper.in_front(None);
        keeper.finish();
    }
}

/// A moment to keep.
pub struct Moment {
    /// When it was, since the Unix epoch.
    pub at: Duration,
    /// The fault that marks it, if no person does.
    pub fault: Option<Fault>,
    /// How the host's last frames went (`host.performance-report`).
    pub performance: String,
    pub device: Device,
}

/// A guest that stopped by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub guest: String,
    pub why: String,
}

/// What a window showed: its pixels as sRGB red, green, blue and alpha.
pub struct Shot {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// What there is of the recordings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    /// How far back they reach, in nanoseconds since the Unix epoch.
    pub since: Option<u64>,
    /// Each guest that runs and is recorded no more, and why.
    pub left_out: Vec<String>,
}

/// One file with all there is of some reports.
pub struct Zip {
    pub bytes: Vec<u8>,
    /// The reports whose recordings it would be too large with, so it has not all of them.
    pub without: Vec<u64>,
    /// Those whose pictures it would be too large with, so it has them as the list shows them.
    pub small: Vec<u64>,
}

/// What `Keeper::watch` is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    /// What there is to show changed (`Keeper::reports`, `kept`), or a guest stopped
    /// (`take_faults`).
    Changed,
    /// It did all it was asked (`Keeper::busy`).
    Done,
}

/// It reads and writes on a thread of its own: only `finish` waits for that. What it is asked for
/// is answered there.
pub trait Keeper: Send + Sync {
    fn recording(&self) -> Recording;
    /// Records from the next start on, or no more from now on.
    fn record(&self, on: bool);
    /// What hears the guests, while it records.
    fn recorder(&self) -> Option<Arc<dyn Recorder>>;
    /// The host is in front on `device`, where only a fault ends it, or, with none, closes or is
    /// where its system may end it. A run that ended in front is a report at the next start.
    fn in_front(&self, device: Option<&Device>);
    fn kept(&self) -> Kept;
    /// What recording costs, as lines of the performance report: none while it does not.
    fn cost(&self) -> String;
    /// Has `tell` hear what becomes of it, on whichever thread that happens.
    fn watch(&self, tell: Arc<dyn Fn(Told) + Send + Sync>);
    /// Reads the reports there are, once: `reports` has none of before until then.
    fn read(&self);
    /// The newest first.
    fn reports(&self) -> Vec<Report>;
    /// The guests that stopped since the last call, of each module one a run: none while it does not
    /// record.
    fn take_faults(&self) -> Vec<Fault>;
    /// Keeps `fault` for `take_faults`, as it does those its recorder hears.
    fn fault(&self, fault: Fault);
    /// Keeps `moment` as a report, by the id it answers.
    fn mark(&self, moment: Moment) -> u64;
    /// Keeps what the window showed at `report`.
    fn shot(&self, report: u64, shot: Shot);
    /// Answers `report`'s picture, small enough for a list.
    fn picture(&self, report: u64, answer: Box<dyn FnOnce(Option<ReportPicture>) + Send>);
    /// Keeps `text` as what the person wrote of `report`.
    fn write(&self, report: u64, text: String);
    /// Deletes `reports`, which `restore` brings back until `forget_deleted`, or the next start.
    fn delete(&self, reports: Vec<u64>);
    fn restore(&self, report: u64);
    /// Nobody can bring back what was deleted any more: it goes.
    fn forget_deleted(&self);
    /// Answers one file with all there is of `reports`.
    fn zip(&self, reports: Vec<u64>, answer: Box<dyn FnOnce(Result<Zip, String>) + Send>);
    /// Keeps such a file, which could not be saved elsewhere, beside the reports until the next one
    /// is asked for or the host starts again, and answers where.
    fn keep(&self, zip: Vec<u8>, answer: Box<dyn FnOnce(Result<PathBuf, String>) + Send>);
    /// Whether it still does what it was asked.
    fn busy(&self) -> bool;
    /// Waits until everything asked is on the disk, but not for long.
    fn finish(&self);
}
