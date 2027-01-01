//! What a development host keeps of what went wrong in it (projects/be3/guides/apps/runtime.md,
//! Reports): whether it records, and the reports a person or a fault marked. be-host-recorder is
//! the one there is, which only a build made for finding faults has: a deployed be-host links none,
//! so it offers none of this.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, PoisonError, Weak},
    time::{Duration, Instant},
};

use be_lib_geometry::Rect;
use be_lib_layers::{Affine, LayerId, Surface};
use be_lib_ui_types::effect::EffectSlab;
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

/// What a window showed, or what a surface holds: its pixels as sRGB red, green, blue and alpha.
pub struct Shot {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// A surface of an app that a window showed.
pub struct AppShot {
    /// The op of the root's `Instance` the app runs in.
    pub instance: u64,
    pub surface: u32,
    pub places: Vec<Place>,
    /// Waits for the gpu to have copied what its texture held as the window was shown.
    pub read: Box<dyn FnOnce() -> Option<Shot> + Send>,
}

/// Where a window showed a surface.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct Place {
    /// From the surface's pixels to the window's, as CSS's `matrix()`.
    pub matrix: [f32; 6],
    /// The part of the surface shown, in its pixels: its left, top, right and bottom.
    pub clip: [f32; 4],
}

/// What one window showed in a frame, in its points: of the host's own, the part that is the root's.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowFrame {
    /// The root's id for it, none for the host's own.
    pub window: Option<u64>,
    /// Its width and height, and the pixels a point of it is drawn at.
    pub size: [f32; 2],
    pub pixels_per_point: f32,
    /// What is under its layers, as `Layer::fill`.
    pub background: [u8; 4],
    /// Bottom first.
    pub layers: Vec<Placed>,
}

/// A layer as a window drew it: what of a `be_lib_layers::Layer` is seen, and what its surface
/// showed.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub id: LayerId,
    pub surface: Surface,
    /// Which of its guest's presents, the first being 1. None for one that is no guest's, or
    /// that no present was seen of.
    pub present: Option<u64>,
    pub size: (u32, u32),
    pub transform: Affine,
    pub clip: Rect,
    pub corner_radii: [f32; 4],
    pub opacity: f32,
    pub fill: Option<[u8; 4]>,
    pub effect: Option<EffectSlab>,
    /// Whether it was held on to: its app had presented a newer picture or let go of this one, or
    /// the root showed an older picture or the place one was drawn for (`Layer::held`).
    pub held: bool,
}

/// One file with all there is of some reports.
pub struct Zip {
    pub bytes: Vec<u8>,
    /// The reports some of whose recordings did not fit in it, the newest first.
    pub without: Vec<u64>,
    /// Those whose pictures it would be too large with, so it has them as the list shows them, and
    /// without those of their apps.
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
    /// Hears what each window shows in the frame made `at`, which is `due` on the display then, if
    /// anyone knows: while it records.
    fn framed(&self, at: Instant, due: Option<Instant>, windows: Vec<WindowFrame>);
    /// The host's own window showed the frame made `of` then on the display `at`, where the
    /// platform says so.
    fn shown(&self, of: Instant, at: Instant);
    /// The host is in front on `device`, where only a fault ends it, or, with none, closes or is
    /// where its system may end it. A run that ended in front is a report at the next start.
    fn in_front(&self, device: Option<&Device>);
    /// Each guest that runs and is recorded no more, and why.
    fn left_out(&self) -> Vec<String>;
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
    /// Keeps what the window showed at `report`, and while it records, what the gpu held of the apps
    /// in it, which its own thread waits for. `apps` has the gpu copy that, so it is asked only for
    /// what may be kept.
    fn shot(&self, report: u64, shot: Shot, apps: &dyn Fn() -> Vec<AppShot>);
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
    /// Makes that file again, which could not be saved elsewhere, and keeps it beside the reports
    /// until the next one is asked for or the host starts again, and answers where. It is as large
    /// as a phone has room for, so nobody holds it meanwhile.
    fn keep(&self, reports: Vec<u64>, answer: Box<dyn FnOnce(Result<PathBuf, String>) + Send>);
    /// Whether it still does what it was asked.
    fn busy(&self) -> bool;
    /// Waits until everything asked is on the disk, but not for long.
    fn finish(&self);
}
