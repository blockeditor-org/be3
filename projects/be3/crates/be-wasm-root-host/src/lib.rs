//! The host's half of the root guest's entry (projects/be3/plans/host_as_platform_adapter.md, The root
//! guest): `Root` runs be-host's own module inline on the host's frame thread, and serves it the
//! sandbox (be-wasm-sandbox-host) and `be3:root`'s `host` (projects/be3/crates/be-wasm-root-api).
//!
//! Input is the root's `input.deliver`, an op the host starts and steps the root through with the
//! frame being drawn, or else the next one, so the root routes it by the layers it drew last.
//!
//! A frame is the root's `frames.frame`, an op the root serves, which the host starts and steps
//! the root through until it answers. A step that leaves the frame unanswered is the root's
//! `Pending`: what it waits on is the ops it left open, its children's frames (`instance.next`)
//! and `deadline`. The host steps the root again once one of them has something for it, and
//! answers `deadline` once the frame's deadline passes. So the root writes ordinary async code
//! that awaits its children, and answers within one host frame without ever blocking its own
//! thread. `Core` is that stepping, the same on every platform; how the host waits between steps
//! is not:
//!
//! - natively (`native`), `Root::frame` waits on a bell its instances, compiles and own wakes
//!   ring, up to the deadline, so it returns the drawn frame;
//! - in the browser (`web`), the page may never wait (projects/be3/decisions/the_web_page_never_waits.md), so
//!   `Root::frame`, called from `requestAnimationFrame`, steps the root for a slice of the page's
//!   thread at most and returns; a task resumes it whenever its workers answer, a compile
//!   finishes, it wakes itself, its slice ran out or the deadline passes, and the frame is handed
//!   over once the root answers.

use be_lib_ui_types::KeptStorage;
use std::time::{Duration, Instant};

use be_wasm_guest_host::STEP_TIMEOUT;
use be_wasm_ops::{Connection, Incoming, OpError, OpId, Outcome, Reply, Side, Ticket};
pub use be_wasm_password::Password;

use be_wasm_host_types::{Notice, ShownNotices};
use be_wasm_root_api::{
    FrameDone, FrameRequest, ImeShown, frames, host, host::HostStatistics, host::LockState,
    host::MemoryPressure, host::PowerAction, host::StatisticRow, input, paintings, status,
};
use be_wasm_sandbox_host::Server;

#[cfg(not(target_arch = "wasm32"))]
mod compositor;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
mod reports;
#[cfg(not(target_arch = "wasm32"))]
pub use compositor::Asked;
#[cfg(not(target_arch = "wasm32"))]
pub use native::{Polled, Root};
#[cfg(not(target_arch = "wasm32"))]
pub use reports::AskedOfReports;
#[cfg(not(target_arch = "wasm32"))]
mod watch;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
pub use web::Root;

/// A file dialog the root asked of the host for an editor (`host.pick-file`, `host.save-file`),
/// which the host answers (`Root::answer_save`, `Root::answer_pick`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileAsk {
    /// What `answer_save` or `answer_pick` names it by.
    pub id: u64,
    /// The app the host runs in the root's instance the editor runs in, as the host knows it,
    /// which the dialog is for: none for an instance it runs no app in, which it refuses.
    pub app: Option<String>,
    pub kind: FileAskKind,
}

/// A read of a file dropped on the host's window the root asked of the host
/// (`host.read-dropped`), which the host answers off its frame thread
/// (`Root::answer_dropped_read`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DroppedRead {
    /// What `answer_dropped_read` names it by.
    pub id: u64,
    /// The file, by the id the host gave it (`input.drag-files`).
    pub file: u64,
    pub offset: u64,
    pub length: u32,
}

/// What the root asked of a host that can record (`Root::take_asked_of_recording`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskedOfRecording {
    /// `host.record`.
    Record(bool),
    /// `host.show-reports`.
    ShowReports,
}

/// What the host answers a pick with (`host.pick-file`): the file it keeps for the root by id,
/// none for a pick the person cancelled, or why it failed.
pub type PickAnswer = Result<Option<be_wasm_root_api::input::DroppedFile>, String>;

/// What a `FileAsk` asks, in the app protocol's encoding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileAskKind {
    /// Pick a file, filtered by be-sdk-api's `FileFilter`; answered with the file the host
    /// keeps (`Root::answer_pick`).
    Pick(Vec<u8>),
    /// Save be-sdk-api's `SavedFile`; answered with its `FileSave`.
    Save(Vec<u8>),
}

/// The root guest as its host steps it, inline on the host's thread.
trait Inline {
    /// Queues `frames` for the root's next step.
    fn deliver(&mut self, frames: Vec<Vec<u8>>);
    /// Steps the root once, or says why it trapped or panicked.
    fn step(&mut self) -> Result<(), String>;
    /// The frames the root sent.
    fn take_outbound(&mut self) -> Vec<Vec<u8>>;
    /// Whether the root woke itself since the last call.
    fn take_wake(&mut self) -> bool;
    /// Whether it did, without taking that.
    fn woken(&self) -> bool;
    /// Answers `reply` with the file shipped with the host at `path`, a path checked already
    /// (`host.read-file`).
    fn read_file(core: &mut Core<Self>, path: &str, reply: FileReply)
    where
        Self: Sized;
    /// Answers `reply` with whether what the host keeps on this device stays kept, asking for that
    /// first if `ask` (`host.keep-storage`).
    fn keep_storage(core: &mut Core<Self>, ask: bool, reply: Reply<KeptStorage>)
    where
        Self: Sized;
    /// Answers `reply` with how many bytes more this device may keep (`host.free-storage`).
    fn free_storage(core: &mut Core<Self>, reply: Reply<Option<u64>>)
    where
        Self: Sized;
}

type FileReply = Reply<Result<Vec<u8>, String>>;

/// Where a frame got to.
enum Progress {
    /// The root answered the frame, or why it never will: it trapped, panicked or took longer
    /// than its patience.
    Drawn(Result<FrameDone, String>),
    /// The root waits for what its host has not had yet: step it again once something it waits
    /// on rings, or at `until` at the latest.
    Pending { until: Instant },
    /// The root used its slice of the thread while it still had work: step it again soon, after
    /// whatever else the thread has to do.
    Yielded,
}

/// How often a root is stepped past its frame's deadline, at least, before it counts as one that
/// wakes itself for ever: far more often than a frame takes, as a slow device's few steps may
/// each outlast its patience.
const STEPS: usize = 1000;

/// The frame being drawn.
struct Drawing {
    ticket: Ticket<FrameDone>,
    deadline: Instant,
    /// Its patience past the deadline, when a root stepped `STEPS` times past it counts as
    /// stopped.
    give_up: Instant,
    /// How often it was stepped past the deadline, and when it was last.
    steps: usize,
    stepped: Instant,
    /// Whether the deadline passed.
    passed: bool,
}

/// The answer to the root's `host.paste`: a clip item in be-wasm-ops' encoding, or none.
type PasteReply = Reply<Option<Vec<u8>>>;

/// The name the root's bytes are counted under by a test's pacer, which counts each guest
/// it paces by its name (`be_sim::Rounds::sent`).
pub const ROOT_GUEST: &str = "root";

/// The stepping both platforms share: the root, its connection, its sandbox and the frame it
/// draws.
struct Core<G> {
    guest: G,
    /// The layer list and input method area of the root's last frame, which a frame that
    /// leaves them out keeps (`FrameDone::layers`, each window's `AskedOfWindow::ime`).
    last_layers: Option<Vec<u8>>,
    last_ime: std::collections::BTreeMap<Option<u64>, ImeShown>,
    /// What the root sends, which a test's pacer counts under `ROOT_GUEST`
    /// (`be_wasm_guest_host::tally::sent_inline`).
    tally: be_wasm_guest_host::tally::Tally,
    connection: Connection,
    /// The ops the root and its host started of each other and have had no answer to, read
    /// from the frames between them (`awaited`).
    ops: be_wasm_ops::open::OpenOps,
    sandbox: Server,
    /// The other root whose windows this one shows, if it was given one
    /// (`Root::showing_compositor`).
    #[cfg(not(target_arch = "wasm32"))]
    compositor: Option<compositor::Compositor>,
    /// The reports it shows, if it is the root that does (`Root::showing_reports`).
    #[cfg(not(target_arch = "wasm32"))]
    reports: Option<reports::Reports>,
    /// The `deadline` calls of the frame being drawn, answered once its deadline passes.
    deadlines: Vec<Reply<()>>,
    drawing: Option<Drawing>,
    /// How the frame being drawn ended, once it did.
    drawn: Option<Outcome>,
    /// Why the root stopped, once it did: it never runs again.
    failure: Option<String>,
    /// How long past a frame's deadline the root itself may take before it counts as stopped.
    patience: Duration,
    /// The fonts the host bundles, which `host.fonts` answers: be-sdk-api's `Fonts`, encoded.
    fonts: Vec<u8>,
    /// What `host.fallbacks` answers: the system's faces for characters, as `Fonts` encoded.
    fallbacks: fn(&[char]) -> Option<Vec<u8>>,
    /// The paintings asked of the root and not answered yet.
    painting: Option<Ticket<Vec<u8>>>,
    /// The hit asked of the root (`paintings.hit`) and not answered yet.
    hitting: Option<Ticket<Option<u64>>>,
    /// What the root answered the hit asked of it, until taken (`take_hit`): the layer a press
    /// reaches, or none.
    hit: Option<Option<u64>>,
    /// What the root answered it painted, until the host takes it.
    painted: Option<Vec<u8>>,
    /// The root's `status.in-step` under way while the host watches it (`Core::watch_in_step`).
    in_step: Option<Ticket<be_wasm_host_types::InStep>>,
    /// What the root answered it, or why it could not be read, until the host takes it.
    in_step_answered: Option<Result<be_wasm_host_types::InStep, String>>,
    /// Whether the host's system is short of memory, which `host.memory-pressure` answers: the
    /// generation counts each change.
    memory_pressure: MemoryPressure,
    /// The root's `host.memory-pressure` calls waiting for it to change from what it saw.
    memory_pressure_watchers: Vec<Reply<MemoryPressure>>,
    /// The host's notices, which `host.notices` answers: the generation counts each change.
    notices: ShownNotices,
    /// The root's `host.notices` calls waiting for the notices to change from those it saw.
    watching: Vec<Reply<ShownNotices>>,
    /// The notices the root dismissed (`host.dismiss-notice`), until the host takes them.
    dismissed_notices: Vec<u64>,
    /// What the root copied (`host.copy`), each copy's items, until the host takes them.
    copies: Vec<Vec<Vec<u8>>>,
    /// The pastes the root asked for (`host.paste`), by id with the formats each takes, until
    /// the host takes them to read its clipboard.
    pastes: Vec<(u64, Vec<String>)>,
    /// The root's `host.paste` calls waiting for the host to answer them, by id.
    pasting: Vec<(u64, PasteReply)>,
    /// The id the next paste asked for is given.
    next_paste: u64,
    /// Whether the host delivers the paste shortcut as a paste itself (`host.paste-shortcut`).
    paste_shortcut: bool,
    /// Whether the host has the platform's share sheet (`host.share-sheet`).
    share_sheet: bool,
    /// What the root shared (`host.share`), each clip's items, until the host takes them.
    shares: Vec<Vec<Vec<u8>>>,
    /// Whether the host draws: whether the root and its apps have a display (`host.draws`).
    draws: bool,
    /// Whether the host runs the root without a UI (`host.background`).
    background: bool,
    /// The device the host runs on (`host.device`).
    device: be_wasm_root_api::Device,
    /// What the host was started with that it does not know itself (`host.arguments`).
    arguments: Vec<String>,
    /// The secret it was started with for the root (`host.secret`).
    secret: Option<Password>,
    /// The apps the root starts ahead of their first use (`host.warm-apps`).
    warm_apps: Vec<String>,
    /// Whether the root watches the host's statistics (`host.watch-statistics`).
    watching_statistics: bool,
    /// The host's statistics, which `host.statistics` answers: the generation counts each change.
    statistics: HostStatistics,
    /// The root's `host.statistics` calls waiting for them to change from those it saw.
    statistics_watchers: Vec<Reply<HostStatistics>>,
    /// The host's memory over time, which `host.memory-history` answers.
    memory_history: be_wasm_root_api::MemoryMinutes,
    /// The root's `host.memory-history` calls waiting for it to change from what they saw.
    memory_watchers: Vec<Reply<be_wasm_root_api::MemoryMinutes>>,
    /// The session's screen lock, which `host.lock` answers: the generation counts each change.
    lock: LockState,
    /// The root's `host.lock` calls waiting for it to change from what they saw.
    lock_watchers: Vec<Reply<LockState>>,
    /// Whether the root asked to lock the session (`host.lock-session`) since the host last took
    /// it.
    lock_asked: bool,
    /// The password the root handed over (`host.unlock`), until the host takes it to check.
    unlock: Option<Password>,
    /// Whether the host took a password to check and has not shown the lock since: until it
    /// does, it says nothing of `checking`, so another is dropped meanwhile.
    taken: bool,
    /// What the root chose on its lock screen besides unlocking (`host.lock-power`), until the
    /// host takes it.
    lock_powers: Vec<PowerAction>,
    /// The program windows the host shows, which `host.windows` answers: the generation counts
    /// each change.
    windows: be_wasm_root_api::ProgramWindows,
    /// The root's `host.windows` calls waiting for them to change from what they saw.
    window_watchers: Vec<Reply<be_wasm_root_api::ProgramWindows>>,
    /// The windows the root asked to close (`host.close-window`), until the host takes them.
    window_closes: Vec<u64>,
    /// How the host was asked to close, which `host.close-asked` answers.
    close_asked: be_wasm_root_api::host::CloseAsked,
    /// The root's `host.close-asked` calls waiting for it to change from what they saw.
    close_watchers: Vec<Reply<be_wasm_root_api::host::CloseAsked>>,
    /// Whether the root ever waited to hear the host asked to close.
    hears_close: bool,
    /// Whether the host asks to keep display settings, which `host.displays` answers.
    displays: be_wasm_root_api::DisplayState,
    /// The root's `host.displays` calls waiting for it to change from what they saw.
    display_watchers: Vec<Reply<be_wasm_root_api::DisplayState>>,
    /// What happened at the walls and regions the root watches, which `host.screen-input`
    /// answers: none where the host does not move the pointer itself.
    screen_input: Option<be_wasm_root_api::ScreenInput>,
    /// The root's `host.screen-input` calls waiting for it to change from what they saw.
    screen_input_watchers: Vec<Reply<be_wasm_root_api::ScreenInput>>,
    /// The walls and regions the root last asked to watch (`host.watch-screen`), until the host
    /// takes them.
    watched_screen: Option<be_lib_ui_types::WatchedScreen>,
    /// How the root answered the display question asked (`host.answer-display`), each round
    /// and whether kept, until the host takes them: only answers to the round asked when the
    /// answer came.
    display_answers: Vec<(u64, bool)>,
    /// What the host shows the person of itself, which `host.core` answers.
    core: be_wasm_root_api::HostView,
    /// The root's `host.core` calls waiting for it to change from what they saw.
    core_watchers: Vec<Reply<be_wasm_root_api::HostView>>,
    /// What the root asked of the host itself (`host.ask-host`), until the host takes it.
    host_commands: Vec<be_wasm_root_api::HostCommand>,
    /// The pages the root asked to open (`host.open-page`), until the host takes them.
    pages: Vec<String>,
    /// How the root last asked the displays to be set up (`host.configure-displays`), and its
    /// calls the host has yet to answer whether it does.
    #[cfg(not(target_arch = "wasm32"))]
    displays_configured: Configuring<be_lib_ui_types::DisplayConfig>,
    /// How the root last asked the input devices to be read (`host.configure-input`), as
    /// `displays_configured`.
    #[cfg(not(target_arch = "wasm32"))]
    input_configured: Configuring<be_lib_ui_types::InputConfig>,
    /// How the host stands with recording (`host.recording`): none for one that cannot.
    recording: Option<be_wasm_root_api::Recording>,
    /// What the root asked of recording since the host last took it.
    asked_of_recording: Vec<AskedOfRecording>,
    /// The root's `host.performance-report` calls the host has yet to answer.
    report_replies: Vec<Reply<String>>,
    /// The host's changes to the displays' setup the root has not heard yet
    /// (`host.display-changes`), oldest first.
    display_changes: Vec<be_wasm_host_types::DisplayChange>,
    /// The root's `host.display-changes` call waiting for some, while one does.
    display_changes_watcher: Option<Reply<Vec<be_wasm_host_types::DisplayChange>>>,
    /// The root's `host.idle` calls waiting for the session to idle.
    idling: Vec<Idling>,
    /// How large the root asked the windows and the on-screen keyboard drawn
    /// (`host.scale-windows`), until the host takes it.
    window_scale: Option<WindowScale>,
    /// Whether the root asked for the displays off (`host.displays-off`), until the host takes it.
    displays_off: bool,
    /// What the host kept for the root (`host.kept`).
    kept: Vec<u8>,
    /// What the root asked the host to keep for it (`host.keep`), until the host takes it.
    keep: Option<Vec<u8>>,
    /// The file dialogs the root asked for that the host has not taken yet.
    file_asks: Vec<FileAsk>,
    /// The root's file dialog calls the host has yet to answer, by the id it answers them by:
    /// its saves, and its picks (`pick_replies`).
    file_replies: std::collections::BTreeMap<u64, Reply<Vec<u8>>>,
    pick_replies: std::collections::BTreeMap<u64, Reply<PickAnswer>>,
    /// The id the next file dialog is asked by.
    next_file: u64,
    /// The reads of dropped files the root asked for that the host has not taken yet.
    dropped_reads: Vec<DroppedRead>,
    /// The root's `host.read-dropped` calls the host has yet to answer, by the id it answers
    /// them by, which counts on from the file dialogs' (`next_file`).
    dropped_replies: std::collections::BTreeMap<u64, Reply<Result<Vec<u8>, String>>>,
    /// The dropped files the root let go of that the host has not taken yet.
    dropped_let_go: Vec<u64>,
    /// The switches of the device's notifications the root asked for that the host has not
    /// taken yet, each by the id it answers it by (which counts on from `next_file`) and on.
    push_device_asks: Vec<(u64, bool)>,
    /// The root's `host.set-push-device` calls the host has yet to answer, by their id.
    push_device_replies: std::collections::BTreeMap<u64, Reply<Result<(), String>>>,
    /// What happened to the app that the root has not heard yet (`host.lifecycle`), in order.
    lifecycle: Vec<be_wasm_host_types::Lifecycle>,
    /// The root's `host.lifecycle` call waiting for some, while one does.
    lifecycle_watcher: Option<Reply<Vec<be_wasm_host_types::Lifecycle>>>,
    /// Whether the root said it kept what was made in the app before it last went to the
    /// background (`host.left`).
    left: bool,
    /// What the host's platform asked for its pushes that the root has not taken yet
    /// (`host.push-asks`), in order, and the id the next is asked by.
    push_asks: Vec<be_wasm_root_api::PushAsk>,
    next_push: u64,
    /// The root's `host.push-asks` call waiting for one, while none is queued.
    push_asks_watcher: Option<Reply<Vec<be_wasm_root_api::PushAsk>>>,
    /// How the root answered them (`host.answer-push`), until the host takes them.
    push_answers: Vec<(u64, be_wasm_root_api::PushAnswer)>,
    /// What the program running the root has it do (`host.task`).
    task: Option<be_wasm_password::Password>,
    /// What the root said of its task that the host has not taken (`host.task-said`).
    task_said: Vec<be_wasm_root_api::TaskSaid>,
    /// Whether the program has the root end its task (`end_task`), and the root's
    /// `host.task-ends` waiting for it to.
    task_ends: bool,
    task_ends_watcher: Option<Reply<()>>,
    /// What the root told the host to do of its pushes (`host.sync-push`), until it takes it.
    push_syncs: Vec<be_wasm_root_api::PushSync>,
    /// The links the host was opened at that the root has not heard yet (`host.opened-links`).
    opened_links: Vec<be_wasm_root_api::host::Password>,
    /// The root's `host.opened-links` call waiting for some, while one does.
    links_watcher: Option<Reply<Vec<be_wasm_root_api::host::Password>>>,
    /// The pictures the root asked to offer and to keep (`host.offer-png`, `host.keep-picture`),
    /// until the host takes them, and the root's calls, by their id, until it answers them.
    png_offers: Vec<PngOffer>,
    picture_keeps: Vec<PictureKeep>,
    picture_replies: Vec<(u64, PictureReply)>,
    /// The id the next picture to keep or to offer is answered by.
    next_editor: u64,
    /// On the page, the pictures of what its apps presented to the surfaces the page shows,
    /// once the root was stepped with the frames that carry each present, the latest of each
    /// surface, until the host takes them to draw at its present (`Root::take_pictures`).
    #[cfg(target_arch = "wasm32")]
    pictures: Vec<(OpId, be_wasm_sandbox_host::SurfaceBitmap)>,
    /// Whether its sandbox answered the root (as it polled, or in a call it took) since it was
    /// last stepped: what it has yet to take in.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    unstepped: bool,
    /// Whether the root takes in what its apps present only as its next frame starts
    /// (`frame-request.presents-late`), so it shows from then on.
    presents_late: bool,
    /// The pictures the root withdrew (`host.withdraw-picture`), until its host takes them to
    /// forget what it holds of them: by its placer instance and the image.
    withdrawn_pictures: Vec<(u64, u64)>,
}

/// A PNG picture the root asked the host to offer (`host.offer-png`), which the host answers by
/// `id` with its size (`Root::answer_png_offer`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PngOffer {
    pub id: u64,
    /// The op of the sandbox `instance` resource of the app placing the preview, which the
    /// picture is offered to.
    pub placer: u64,
    /// The image the placer imports it as.
    pub image: u64,
    pub png: Vec<u8>,
}

/// A picture the root asked to read back and offer for it to keep (`host.keep-picture`), which the
/// host answers by `id` (`Root::answer_keep`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureKeep {
    pub id: u64,
    /// The op of the sandbox `instance` resource of the app placing the preview, which the
    /// picture is offered to as `image`.
    pub placer: u64,
    /// The op of the sandbox `instance` resource whose surface shows the picture.
    pub instance: u64,
    pub surface: u32,
    /// The pixels at the surface's top left the preview view was painted in: a surface may be
    /// larger than what was painted on it.
    pub width: u32,
    pub height: u32,
    pub image: u64,
}

/// A root's call about pictures, waiting for the host's answer.
enum PictureReply {
    Picture(Reply<Result<be_wasm_root_api::KeptPicture, String>>),
    /// `offer-picture` or `offer-png`, answered with the picture's size, or none.
    Offer(Reply<Option<be_wasm_host_types::PictureSize>>),
}

impl PictureReply {
    fn op(&self) -> OpId {
        match self {
            Self::Picture(reply) => reply.op(),
            Self::Offer(reply) => reply.op(),
        }
    }

    fn fail(self, connection: &mut Connection, error: OpError) {
        match self {
            Self::Picture(reply) => reply.fail(connection, error),
            Self::Offer(reply) => reply.fail(connection, error),
        }
    }
}

/// A configuration the root asks for, and its calls until the host answers whether the platform
/// takes it.
#[cfg(not(target_arch = "wasm32"))]
struct Configuring<T> {
    config: Option<T>,
    replies: Vec<Reply<bool>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl<T> Default for Configuring<T> {
    fn default() -> Self {
        Self {
            config: None,
            replies: Vec::new(),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<T> Configuring<T> {
    /// Only the latest configuration counts: the calls before it are answered with it.
    fn ask(&mut self, config: T, reply: Reply<bool>) {
        self.config = Some(config);
        self.replies.push(reply);
    }

    fn answer(&mut self, connection: &mut Connection, apply: impl FnOnce(T) -> bool) {
        let Some(config) = self.config.take() else {
            return;
        };
        let taken = apply(config);
        for reply in self.replies.drain(..) {
            reply.send(connection, &taken);
        }
    }
}

/// How large the root asked the host to draw (`host.scale-windows`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowScale {
    /// The host's windows, times the size their displays draw them at.
    pub scale: f32,
    /// The on-screen keyboard, in parts of the height of the window it opens in.
    pub keyboard_share: f32,
}

/// A `host.idle` call waiting for the session to idle.
#[cfg_attr(
    target_arch = "wasm32",
    expect(dead_code, reason = "a page cannot tell, so none is answered")
)]
struct Idling {
    after: Duration,
    /// The last use the root acted on already, in a frame's `time`.
    past: Option<u64>,
    reply: Reply<u64>,
}

impl<G: Inline> Core<G> {
    /// Takes over `guest`, the root, which has started, and what it sent while it started; the
    /// root and its apps draw if `draws`, as they have a display.
    fn new(guest: G, sandbox: Server, draws: bool) -> Result<Self, String> {
        let mut core = Self {
            guest,
            tally: be_wasm_guest_host::tally::Tally::default(),
            last_layers: None,
            last_ime: std::collections::BTreeMap::new(),
            connection: Connection::new(Side::Host),
            ops: be_wasm_ops::open::OpenOps::new(be_wasm_ops::open::MethodNames::installed()),
            sandbox,
            #[cfg(not(target_arch = "wasm32"))]
            compositor: None,
            #[cfg(not(target_arch = "wasm32"))]
            reports: None,
            deadlines: Vec::new(),
            drawing: None,
            drawn: None,
            failure: None,
            patience: STEP_TIMEOUT,
            fonts: Vec::new(),
            fallbacks: |_| None,
            painting: None,
            hitting: None,
            hit: None,
            painted: None,
            in_step: None,
            in_step_answered: None,
            memory_pressure: MemoryPressure {
                generation: 1,
                pressed: false,
            },
            memory_pressure_watchers: Vec::new(),
            notices: ShownNotices {
                generation: 1,
                shown: Vec::new(),
            },
            watching: Vec::new(),
            dismissed_notices: Vec::new(),
            copies: Vec::new(),
            pastes: Vec::new(),
            pasting: Vec::new(),
            next_paste: 0,
            paste_shortcut: false,
            share_sheet: false,
            shares: Vec::new(),
            draws,
            background: false,
            device: Default::default(),
            arguments: Vec::new(),
            secret: None,
            warm_apps: Vec::new(),
            watching_statistics: false,
            statistics: HostStatistics {
                generation: 1,
                performance: Vec::new(),
                memory: Vec::new(),
                memory_file: None,
            },
            statistics_watchers: Vec::new(),
            memory_history: be_wasm_root_api::MemoryMinutes {
                generation: 1,
                ..be_wasm_root_api::MemoryMinutes::default()
            },
            memory_watchers: Vec::new(),
            lock: LockState {
                generation: 1,
                available: false,
                locked: false,
                checking: false,
                refused: None,
                user: String::new(),
                power: Vec::new(),
                retry_at: None,
            },
            lock_watchers: Vec::new(),
            lock_asked: false,
            unlock: None,
            taken: false,
            lock_powers: Vec::new(),
            windows: be_wasm_root_api::ProgramWindows {
                generation: 1,
                windows: Vec::new(),
            },
            window_watchers: Vec::new(),
            window_closes: Vec::new(),
            close_asked: be_wasm_root_api::host::CloseAsked::default(),
            close_watchers: Vec::new(),
            hears_close: false,
            displays: be_wasm_root_api::DisplayState {
                generation: 1,
                asking: None,
            },
            display_watchers: Vec::new(),
            screen_input: None,
            screen_input_watchers: Vec::new(),
            watched_screen: None,
            display_answers: Vec::new(),
            core: be_wasm_root_api::HostView {
                generation: 1,
                ..be_wasm_root_api::HostView::default()
            },
            core_watchers: Vec::new(),
            host_commands: Vec::new(),
            pages: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            displays_configured: Configuring::default(),
            #[cfg(not(target_arch = "wasm32"))]
            input_configured: Configuring::default(),
            recording: None,
            asked_of_recording: Vec::new(),
            report_replies: Vec::new(),
            display_changes: Vec::new(),
            display_changes_watcher: None,
            idling: Vec::new(),
            window_scale: None,
            displays_off: false,
            kept: Vec::new(),
            keep: None,
            file_asks: Vec::new(),
            file_replies: std::collections::BTreeMap::new(),
            pick_replies: std::collections::BTreeMap::new(),
            next_file: 0,
            dropped_reads: Vec::new(),
            dropped_replies: std::collections::BTreeMap::new(),
            dropped_let_go: Vec::new(),
            push_device_asks: Vec::new(),
            push_device_replies: std::collections::BTreeMap::new(),
            lifecycle: Vec::new(),
            lifecycle_watcher: None,
            left: false,
            push_asks: Vec::new(),
            next_push: 0,
            push_asks_watcher: None,
            push_answers: Vec::new(),
            task: None,
            task_said: Vec::new(),
            task_ends: false,
            task_ends_watcher: None,
            push_syncs: Vec::new(),
            opened_links: Vec::new(),
            links_watcher: None,
            png_offers: Vec::new(),
            picture_keeps: Vec::new(),
            picture_replies: Vec::new(),
            next_editor: 1,
            #[cfg(target_arch = "wasm32")]
            pictures: Vec::new(),
            unstepped: false,
            presents_late: false,
            withdrawn_pictures: Vec::new(),
        };
        core.received()?;
        Ok(core)
    }

    /// Whether a frame is being drawn, which on the web may wait between calls.
    #[cfg(target_arch = "wasm32")]
    fn drawing(&self) -> bool {
        self.drawing.is_some()
    }

    /// Hands the root `window`'s input, which it takes in with the steps of the frame being
    /// drawn, or else of the next one, ahead of drawing it, so the root routes it by the layers
    /// it drew last. Its answer, which the root gives once it has routed, is not waited for. A root that stopped hears nothing, and says why.
    fn input(&mut self, window: Option<u64>, scale: f32, events: Vec<u8>) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        let _answered = input::embed::deliver(&mut self.connection, window, scale, events);
        Ok(())
    }

    /// Hands the root an assistive technology's action on a node of its accessibility tree for
    /// `window` (`input.act`): be-sdk-api's `accessibility::ActionRequest`, encoded, in order with
    /// its input.
    /// A root that stopped hears nothing, and says why.
    fn act(&mut self, window: Option<u64>, request: Vec<u8>) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        let _answered = input::embed::act(&mut self.connection, window, request);
        Ok(())
    }

    /// Hands the root files dragged over `window` from outside it (`input.drag-files`), in order
    /// with its input, which it takes in as it does that. A root that stopped hears nothing,
    /// and says why.
    fn drag_files(
        &mut self,
        window: Option<u64>,
        drag: be_wasm_root_api::input::FileDrag,
    ) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        let _answered = input::embed::drag_files(&mut self.connection, window, drag);
        Ok(())
    }

    /// Asks the root what its own surfaces painted, which it answers as it steps through the
    /// next frame (`take_paintings`). A root that stopped says why.
    fn ask_paintings(&mut self) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        if self.painting.is_none() {
            self.painting = Some(paintings::embed::paintings(&mut self.connection));
        }
        Ok(())
    }

    /// What the root answered `ask_paintings` with, once it did.
    fn take_paintings(&mut self) -> Option<Vec<u8>> {
        self.painted.take()
    }

    /// Asks the root which layer a mouse press at `x`, `y` in `window` would reach now
    /// (`paintings.hit`), which it answers as it steps (`take_hit`), unless a hit asked waits
    /// for its answer. A root that stopped says why.
    fn ask_hit(&mut self, window: Option<u64>, x: f32, y: f32) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        if self.hitting.is_none() {
            self.hitting = Some(paintings::embed::hit(&mut self.connection, window, x, y));
        }
        Ok(())
    }

    /// What the root answered `ask_hit` with, once it did: the layer's id, or none.
    fn take_hit(&mut self) -> Option<Option<u64>> {
        self.hit.take()
    }

    /// Watches how what the root runs stands (`status.in-step`): `take_in_step` takes each
    /// answer, and it is asked for the next as one comes, until `let_go_in_step`, if it is not
    /// watched yet. A root that stopped says why.
    fn watch_in_step(&mut self) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        if self.in_step.is_none() {
            self.in_step = Some(status::embed::in_step(&mut self.connection, 0));
        }
        Ok(())
    }

    /// Ends `watch_in_step`, so what the root runs no longer tells of each change of it: the
    /// call always under way while it lasts is what the root hears that by.
    fn let_go_in_step(&mut self) {
        self.in_step_answered = None;
        if let Some(asked) = self.in_step.take() {
            self.connection.cancel(asked.op());
        }
    }

    /// What `watch_in_step` last heard since this was called, or why it could not be read.
    fn take_in_step(&mut self) -> Option<Result<be_wasm_host_types::InStep, String>> {
        self.in_step_answered.take()
    }

    /// Tells the root whether the host's system is short of memory (`host.memory-pressure`).
    /// Answers whether a root's call waited for it.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn set_memory_pressure(&mut self, pressed: bool) -> bool {
        if pressed == self.memory_pressure.pressed {
            return false;
        }
        self.memory_pressure = MemoryPressure {
            generation: self.memory_pressure.generation + 1,
            pressed,
        };
        let watching = std::mem::take(&mut self.memory_pressure_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.memory_pressure);
        }
        answered
    }

    /// Shows the person `shown`, the host's notices, oldest first, in place of those shown
    /// before: the root's `host.notices` calls waiting for a change answer, which its next
    /// step hears. Answers whether any did, so the host steps the root for them.
    fn show_notices(&mut self, shown: Vec<Notice>) -> bool {
        if shown == self.notices.shown {
            return false;
        }
        self.notices = ShownNotices {
            generation: self.notices.generation + 1,
            shown,
        };
        let watching = std::mem::take(&mut self.watching);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.notices);
        }
        answered
    }

    /// The host's notices the root dismissed since the last call, in order.
    fn take_dismissed_notices(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.dismissed_notices)
    }

    /// What the root copied since the last call (`host.copy`), oldest first: each copy's items,
    /// richest first, each be-lib-ui-types' `ClipItem` in be-wasm-ops' encoding. The host puts
    /// each on its clipboard in turn, so the last stays.
    fn take_copies(&mut self) -> Vec<Vec<Vec<u8>>> {
        std::mem::take(&mut self.copies)
    }

    /// What the root shared since the last call (`host.share`), oldest first, each clip's items
    /// as `take_copies`' are, for the host to hand its platform's share sheet.
    fn take_shares(&mut self) -> Vec<Vec<Vec<u8>>> {
        std::mem::take(&mut self.shares)
    }

    /// The pastes the root asked for since the last call (`host.paste`), oldest first: each its
    /// id, which `answer_paste` names, and the formats it takes, preferred first.
    fn take_pastes(&mut self) -> Vec<(u64, Vec<String>)> {
        std::mem::take(&mut self.pastes)
    }

    /// Answers the paste `id` with what the host's clipboard held of the formats it takes: a
    /// `ClipItem` in be-wasm-ops' encoding, or none. Answers whether the root waited for it, so
    /// the host steps the root for it; a paste the root gave up on, or answered already, changes
    /// nothing.
    fn answer_paste(&mut self, id: u64, item: Option<Vec<u8>>) -> bool {
        let Some(at) = self.pasting.iter().position(|(asked, _)| *asked == id) else {
            return false;
        };
        let (_, reply) = self.pasting.remove(at);
        reply.send(&mut self.connection, &item);
        true
    }

    /// Shows the root the host's statistics, in place of those shown before: its
    /// `host.statistics` calls waiting for a change answer. Answers whether any did, so the host
    /// steps the root for them.
    fn show_statistics(
        &mut self,
        performance: Vec<StatisticRow>,
        memory: Vec<StatisticRow>,
        memory_file: Option<String>,
    ) -> bool {
        let shown = &self.statistics;
        if shown.performance == performance
            && shown.memory == memory
            && shown.memory_file == memory_file
        {
            return false;
        }
        self.statistics = HostStatistics {
            generation: self.statistics.generation + 1,
            performance,
            memory,
            memory_file,
        };
        let watching = std::mem::take(&mut self.statistics_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.statistics);
        }
        answered
    }

    /// Shows the root the host's memory over time (`host.memory-history`), in place of what it
    /// showed. Answers whether a root's call waited for it, so the host steps the root.
    fn show_memory_history(
        &mut self,
        points: Vec<be_wasm_root_api::MemoryPoint>,
        now: u64,
    ) -> bool {
        if self.memory_history.points == points && self.memory_history.now == now {
            return false;
        }
        self.memory_history = be_wasm_root_api::MemoryMinutes {
            generation: self.memory_history.generation + 1,
            points,
            now,
        };
        let watching = std::mem::take(&mut self.memory_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.memory_history);
        }
        answered
    }

    /// Shows the root the session's screen lock (`host.lock`), in place of what it showed:
    /// `shown`'s generation is the host's own counting. Answers whether a root's call waited for
    /// it, so the host steps the root.
    fn show_lock(&mut self, shown: LockState) -> bool {
        let LockState { generation, .. } = self.lock;
        let changed = LockState {
            generation,
            ..shown.clone()
        } != self.lock;
        // The host has said how the password it took stands.
        self.taken = false;
        if !changed {
            return false;
        }
        self.lock = LockState {
            generation: generation + 1,
            ..shown
        };
        let watching = std::mem::take(&mut self.lock_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.lock);
        }
        answered
    }

    /// Tells the root the host was asked to close (`host.close-asked`), which it answers by
    /// asking the person about unsaved changes, unless the system stops the host (`stopping`),
    /// and closing it. Answers whether a root's call waited for it.
    fn ask_close(&mut self, stopping: bool) -> bool {
        self.close_asked.times += 1;
        self.close_asked.stopping |= stopping;
        let watching = std::mem::take(&mut self.close_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.close_asked);
        }
        answered
    }

    /// Shows the root the program windows the host shows (`host.windows`), in place of those it
    /// showed. Answers whether a root's call waited for them.
    #[cfg(not(target_arch = "wasm32"))]
    fn show_windows(&mut self, windows: Vec<be_wasm_root_api::ProgramWindow>) -> bool {
        if windows == self.windows.windows {
            return false;
        }
        self.windows = be_wasm_root_api::ProgramWindows {
            generation: self.windows.generation + 1,
            windows,
        };
        let watching = std::mem::take(&mut self.window_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.windows);
        }
        answered
    }

    /// The windows the root asked to close since the last call (`host.close-window`).
    #[cfg(not(target_arch = "wasm32"))]
    fn take_window_closes(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.window_closes)
    }

    /// Shows the root whether the host asks to keep display settings (`host.displays`), in
    /// place of what it showed. Answers whether a root's call waited for it.
    fn show_displays(&mut self, asking: Option<be_wasm_root_api::DisplayQuestion>) -> bool {
        if asking == self.displays.asking {
            return false;
        }
        self.displays = be_wasm_root_api::DisplayState {
            generation: self.displays.generation + 1,
            asking,
        };
        let watching = std::mem::take(&mut self.display_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.displays);
        }
        answered
    }

    /// Shows the root what happened at the walls and regions it watches (`host.screen-input`),
    /// in place of what it showed. Answers whether a root's call waited for it.
    #[cfg(not(target_arch = "wasm32"))]
    fn show_screen_input(&mut self, state: be_lib_ui_types::ScreenInputState) -> bool {
        let generation = match &self.screen_input {
            Some(shown) if shown.state == state => return false,
            Some(shown) => shown.generation + 1,
            None => 1,
        };
        let input = be_wasm_root_api::ScreenInput { generation, state };
        let watching = std::mem::take(&mut self.screen_input_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &input);
        }
        self.screen_input = Some(input);
        answered
    }

    /// The walls and regions the root last asked to watch, if it asked since the last call.
    #[cfg(not(target_arch = "wasm32"))]
    fn take_watched_screen(&mut self) -> Option<be_lib_ui_types::WatchedScreen> {
        self.watched_screen.take()
    }

    /// Shows the root what the host shows the person of itself (`host.core`), in place of what it
    /// showed: `shown`'s generation is the host's to count, so it is ignored. Answers whether a
    /// root's call waited for it.
    fn show_core(&mut self, shown: be_wasm_root_api::HostView) -> bool {
        let generation = self.core.generation;
        if (be_wasm_root_api::HostView {
            generation,
            ..shown.clone()
        }) == self.core
        {
            return false;
        }
        self.core = be_wasm_root_api::HostView {
            generation: generation + 1,
            ..shown
        };
        let watching = std::mem::take(&mut self.core_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.core);
        }
        answered
    }

    /// What the root asked of the host itself since the last call, oldest first.
    fn take_host_commands(&mut self) -> Vec<be_wasm_root_api::HostCommand> {
        std::mem::take(&mut self.host_commands)
    }

    /// Answers the root's `host.performance-report` calls with `report`, made only if any waits.
    fn answer_reports(&mut self, report: impl FnOnce() -> String) {
        if self.report_replies.is_empty() {
            return;
        }
        let report = report();
        for reply in std::mem::take(&mut self.report_replies) {
            reply.send(&mut self.connection, &report);
        }
    }

    /// Keeps what the root asked of recording for the host, which one that cannot refuses.
    fn ask_of_recording(&mut self, asked: AskedOfRecording, reply: Reply<()>) {
        let Some(recording) = &mut self.recording else {
            reply.fail(&mut self.connection, OpError::Denied);
            return;
        };
        if let AskedOfRecording::Record(on) = asked {
            recording.next = on;
        }
        self.asked_of_recording.push(asked);
        reply.send(&mut self.connection, &());
    }

    /// The pages the root asked to open since the last call, oldest first.
    fn take_pages(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pages)
    }

    /// Sets the displays up as the root last asked, if it asked since the last call, telling it
    /// whether `apply` does.
    #[cfg(not(target_arch = "wasm32"))]
    fn configure_displays(&mut self, apply: impl FnOnce(be_lib_ui_types::DisplayConfig) -> bool) {
        self.displays_configured.answer(&mut self.connection, apply);
    }

    /// Reads the input devices as the root last asked, as `configure_displays` does.
    #[cfg(not(target_arch = "wasm32"))]
    fn configure_input(&mut self, apply: impl FnOnce(be_lib_ui_types::InputConfig) -> bool) {
        self.input_configured.answer(&mut self.connection, apply);
    }

    /// Hands the root the host's `change` to the displays' setup, after those it has not heard
    /// yet (`host.display-changes`). Answers whether a root's call waited for it.
    #[cfg(not(target_arch = "wasm32"))]
    fn change_displays(&mut self, change: be_wasm_host_types::DisplayChange) -> bool {
        self.display_changes.push(change);
        let Some(reply) = self.display_changes_watcher.take() else {
            return false;
        };
        reply.send(
            &mut self.connection,
            &std::mem::take(&mut self.display_changes),
        );
        true
    }

    /// Answers the root's `host.idle` calls that are due at `now`, the session last used at
    /// `used`. Answers whether any was, and how long until the next is.
    #[cfg(not(target_arch = "wasm32"))]
    fn show_idle(&mut self, now: Instant, used: Instant) -> (bool, Option<Duration>) {
        let mut next: Option<Duration> = None;
        let mut answered = false;
        let idle = now.saturating_duration_since(used);
        let used = used.saturating_duration_since(be_wasm_host::Clock::origin());
        let used = u64::try_from(used.as_nanos()).unwrap_or(u64::MAX);
        for idling in std::mem::take(&mut self.idling) {
            if idling.past.is_some_and(|past| used <= past) {
                self.idling.push(idling);
                continue;
            }
            let left = idling.after.saturating_sub(idle);
            match Some(left).filter(|left| !left.is_zero()) {
                Some(left) => {
                    next = Some(next.map_or(left, |next| next.min(left)));
                    self.idling.push(idling);
                }
                None => {
                    answered = true;
                    idling.reply.send(&mut self.connection, &used);
                }
            }
        }
        (answered, next)
    }

    /// Whether the root asked for the displays off since the last call.
    #[cfg(not(target_arch = "wasm32"))]
    fn take_displays_off(&mut self) -> bool {
        std::mem::take(&mut self.displays_off)
    }

    /// How large the root last asked the windows and the on-screen keyboard drawn, if it asked
    /// since the last call.
    fn take_window_scale(&mut self) -> Option<WindowScale> {
        self.window_scale.take()
    }

    /// What the root last asked the host to keep for it, if it asked since the last call.
    fn take_kept(&mut self) -> Option<Vec<u8>> {
        self.keep.take()
    }

    /// Keeps a file dialog the root asked for, for the host to take (`take_file_asks`): the app
    /// it is for is the one the host runs in `instance`. Answers the id it is answered by.
    fn ask_file(&mut self, instance: u64, kind: FileAskKind) -> u64 {
        self.next_file += 1;
        let id = self.next_file;
        let app = self.app_of(instance);
        self.file_asks.push(FileAsk { id, app, kind });
        id
    }

    /// The file dialogs the root asked for since the last call, oldest first.
    fn take_file_asks(&mut self) -> Vec<FileAsk> {
        std::mem::take(&mut self.file_asks)
    }

    /// Answers the save dialog `id` with `answer`, its `FileSave` encoded. Whether the root
    /// still waited for it.
    fn answer_save(&mut self, id: u64, answer: Vec<u8>) -> bool {
        let Some(reply) = self.file_replies.remove(&id) else {
            return false;
        };
        reply.send(&mut self.connection, &answer);
        true
    }

    /// Answers the pick `id` with the file the host keeps for it, or why not. Whether the root
    /// still waited for it.
    fn answer_pick(&mut self, id: u64, answer: PickAnswer) -> bool {
        let Some(reply) = self.pick_replies.remove(&id) else {
            return false;
        };
        reply.send(&mut self.connection, &answer);
        true
    }

    /// The reads of dropped files the root asked for since the last call, oldest first.
    fn take_dropped_reads(&mut self) -> Vec<DroppedRead> {
        std::mem::take(&mut self.dropped_reads)
    }

    /// Answers the read of a dropped file `id` with `read`. Whether the root still waited for
    /// it.
    fn answer_dropped_read(&mut self, id: u64, read: Result<Vec<u8>, String>) -> bool {
        let Some(reply) = self.dropped_replies.remove(&id) else {
            return false;
        };
        reply.send(&mut self.connection, &read);
        true
    }

    /// The dropped files the root let go of since the last call.
    fn take_dropped_let_go(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.dropped_let_go)
    }

    /// The switches of the device's notifications the root asked for since the last call, by
    /// the id each is answered by, oldest first.
    fn take_push_device_asks(&mut self) -> Vec<(u64, bool)> {
        std::mem::take(&mut self.push_device_asks)
    }

    /// Answers the switch `id` with how the host did it. Whether the root still waited for it.
    fn answer_push_device(&mut self, id: u64, set: Result<(), String>) -> bool {
        let Some(reply) = self.push_device_replies.remove(&id) else {
            return false;
        };
        reply.send(&mut self.connection, &set);
        true
    }

    /// Hands the root what happened to the app (`host.lifecycle`), after what it has not heard
    /// yet: one the same as the last it has not heard is told once. Answers whether a root's
    /// call waited for it.
    fn ask_push(&mut self, ask: be_wasm_root_api::PushAskKind) -> (u64, bool) {
        self.next_push += 1;
        let id = self.next_push;
        self.push_asks.push(be_wasm_root_api::PushAsk { id, ask });
        let Some(reply) = self.push_asks_watcher.take() else {
            return (id, false);
        };
        reply.send(&mut self.connection, &std::mem::take(&mut self.push_asks));
        (id, true)
    }

    fn take_push_answers(&mut self) -> Vec<(u64, be_wasm_root_api::PushAnswer)> {
        std::mem::take(&mut self.push_answers)
    }

    fn take_push_syncs(&mut self) -> Vec<be_wasm_root_api::PushSync> {
        std::mem::take(&mut self.push_syncs)
    }

    fn tell_lifecycle(&mut self, change: be_wasm_host_types::Lifecycle) -> bool {
        queue_lifecycle(&mut self.lifecycle, change);
        let Some(reply) = self.lifecycle_watcher.take() else {
            return false;
        };
        reply.send(&mut self.connection, &std::mem::take(&mut self.lifecycle));
        true
    }

    /// Hands the root a link the host was opened at (`host.opened-links`), after those it has
    /// not heard yet. Answers whether a root's call waited for it.
    fn open_link(&mut self, link: be_wasm_root_api::host::Password) -> bool {
        self.opened_links.push(link);
        let Some(reply) = self.links_watcher.take() else {
            return false;
        };
        reply.send(
            &mut self.connection,
            &std::mem::take(&mut self.opened_links),
        );
        true
    }

    /// The PNG pictures the root asked to offer since the last call (`host.offer-png`).
    fn take_png_offers(&mut self) -> Vec<PngOffer> {
        std::mem::take(&mut self.png_offers)
    }

    /// The pictures the root asked to keep that were read back since the last call, each with its
    /// pixels, or none if they could not be.
    fn take_picture_keeps(&mut self) -> Vec<(PictureKeep, Option<be_wasm_gpu_host::Pixels>)> {
        let mut read = Vec::new();
        for (id, pixels) in self.sandbox.take_read() {
            // One the root canceled meanwhile is kept no more.
            if let Some(at) = self.picture_keeps.iter().position(|keep| keep.id == id) {
                read.push((self.picture_keeps.remove(at), pixels));
            }
        }
        read
    }

    /// Answers the root's `host.keep-picture` of `id` with the picture read back and offered, or
    /// why not. Answers whether the root waited for it.
    fn answer_keep(
        &mut self,
        id: u64,
        kept: Result<be_wasm_root_api::KeptPicture, String>,
    ) -> bool {
        let Some(PictureReply::Picture(reply)) = self.take_picture_reply(id) else {
            return false;
        };
        reply.send(&mut self.connection, &kept);
        true
    }

    fn take_picture_reply(&mut self, id: u64) -> Option<PictureReply> {
        let at = self
            .picture_replies
            .iter()
            .position(|(asked, _)| *asked == id)?;
        Some(self.picture_replies.remove(at).1)
    }

    /// The pictures the root withdrew since the last call (`host.withdraw-picture`): by its
    /// placer instance and the image.
    fn take_withdrawn_pictures(&mut self) -> Vec<(u64, u64)> {
        std::mem::take(&mut self.withdrawn_pictures)
    }

    /// Answers the root's `host.offer-picture` or `host.offer-png` of `id` with the picture's
    /// size, or none. Answers whether the root waited for it.
    fn answer_picture_offer(
        &mut self,
        id: u64,
        offered: Option<be_wasm_host_types::PictureSize>,
    ) -> bool {
        let Some(PictureReply::Offer(reply)) = self.take_picture_reply(id) else {
            return false;
        };
        reply.send(&mut self.connection, &offered);
        true
    }

    /// The name the root gave its sandbox's instance `instance`, while it runs: none once it
    /// stopped or the root let go of it.
    fn app_of(&self, instance: u64) -> Option<String> {
        self.sandbox.name_of(instance).map(str::to_owned)
    }

    /// The names of the root's instances (`Server::names`).
    fn apps(&self) -> Vec<String> {
        self.sandbox.names()
    }

    /// Tells `each` the steps the root's apps finished since last asked (`Server::each_steps`).
    fn each_app_steps(&mut self, each: impl FnMut(&str, be_wasm_guest_host::Steps)) {
        self.sandbox.each_steps(each);
    }

    /// The awaited ops open between the root and its host, and between the root and the
    /// instances it spawned, each named by who it is between and its method: work one owes
    /// another (projects/be3/guides/test_host.md, Settled, from the executor).
    /// `held` names instances a driver holds back, which count as settled.
    fn awaited(&self, held: Option<&str>) -> Vec<String> {
        self.ops
            .awaited_names()
            .into_iter()
            .map(|(by, method)| match by {
                be_wasm_ops::Side::Guest => {
                    format!("the root awaits its host's answer to {method}")
                }
                be_wasm_ops::Side::Host => format!("the host awaits the root's answer to {method}"),
            })
            .chain(self.sandbox.awaited(held))
            .collect()
    }

    /// Why the apps the root spawned have something in flight, if they do: the root has yet to
    /// be stepped with what its sandbox's `poll` answered it, or an instance has frames to step
    /// through or a step under way (`Server::unsettled`).
    fn apps_unsettled(&self) -> Option<&'static str> {
        if self.unstepped {
            return Some("the root has yet to be stepped with what its apps or the host sent it");
        }
        // On the page too: a step on the frames the root sent an app counts (a press it has yet
        // to react to), while one it woke itself for (an animation) does not.
        self.sandbox.unsettled()
    }

    /// Takes in what its instances and compiles have for the root, for its next step.
    fn take_in(&mut self) {
        self.unstepped |= self.sandbox.poll(&mut self.connection);
    }

    /// Whether what its apps or its host sent, or what it woke itself for, waits for the root to be
    /// stepped with it: the frame that just ended stepped it before the last of that came, or
    /// leaves it to the next (`Server::holds_back`).
    fn owes_step(&self) -> bool {
        self.unstepped || self.guest.woken() || self.sandbox.holds_back()
    }

    /// How many frames wait to go to the root: what the host sent it since it was last stepped
    /// (the answer to one of its calls) grows it.
    fn host_sent(&self) -> usize {
        self.connection.outbound_len()
    }

    /// How the root answered the display questions since the last call, oldest first.
    fn take_display_answers(&mut self) -> Vec<(u64, bool)> {
        std::mem::take(&mut self.display_answers)
    }

    /// Whether the root asked to lock the session since the last call.
    fn take_lock_asked(&mut self) -> bool {
        std::mem::take(&mut self.lock_asked)
    }

    /// The password the root handed over since the last call, if it did, which the host checks
    /// and then shows the lock as it stands (`show_lock`).
    fn take_unlock(&mut self) -> Option<Password> {
        let unlock = self.unlock.take();
        self.taken |= unlock.is_some();
        unlock
    }

    /// What the root chose on its lock screen besides unlocking since the last call.
    fn take_lock_powers(&mut self) -> Vec<PowerAction> {
        std::mem::take(&mut self.lock_powers)
    }

    /// Steps the root, and serves what it asks, until it waits on what has not come: what it
    /// does as it starts goes out with no frame asked, as before its host's window exists.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn prepare(&mut self) -> Result<(), String> {
        self.guest.step()?;
        self.received()?;
        self.settle(None)
    }

    /// Steps the root, outside a frame, until it waits on what has not come, or `until`.
    fn settle(&mut self, until: Option<Instant>) -> Result<(), String> {
        loop {
            self.serve();
            if until.is_some_and(|until| Instant::now() >= until) || !self.step()? {
                return Ok(());
            }
        }
    }

    /// Asks the root for a frame for `request`, drawn by `deadline`, or says why the root drew
    /// nothing since it stopped.
    fn begin(&mut self, request: FrameRequest, deadline: Instant) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        // What came before the frame the root hears before it, so the frame asks an app that said
        // it needs one, and not the next.
        self.take_in();
        // What the root took in late it hears with this frame, whose layers show it (`step`).
        self.show_heard();
        self.presents_late = request.presents_late;
        let ticket = frames::embed::frame(&mut self.connection, request);
        self.drawing = Some(Drawing {
            ticket,
            deadline,
            give_up: deadline.max(Instant::now()) + self.patience,
            steps: 0,
            stepped: Instant::now(),
            passed: false,
        });
        Ok(())
    }

    /// Steps the root as far as it goes without waiting: until it answers the frame, or waits
    /// for something its host has not had yet, or, given a `slice`, until it stepped that long.
    fn advance(&mut self, slice: Option<Duration>) -> Progress {
        let yield_at = slice.map(|slice| Instant::now() + slice);
        loop {
            let Some(drawing) = &self.drawing else {
                return Progress::Drawn(Err("no frame is being drawn".to_owned()));
            };
            let now = Instant::now();
            if now >= drawing.deadline {
                self.pass_deadline();
            }
            self.serve();
            let Some(drawing) = &self.drawing else {
                continue;
            };
            let (ticket, spins) = (
                drawing.ticket,
                now >= drawing.give_up && drawing.steps >= STEPS,
            );
            if let Some(outcome) = self.drawn.take() {
                let drawn = ticket
                    .decode(outcome)
                    .map_err(|error| format!("the root did not draw its frame: {error}"));
                return self.finish(drawn);
            }
            // A root that keeps waking itself, or children that keep sending, cannot hold the
            // frame for ever, while one whose steps are only slow (a phone's first frames) is
            // stepped until it answers: a frame drawn late, not a root that stopped.
            if spins {
                return self.give_up("without an answer");
            }
            let stepped = self.step();
            if let (Ok(true), Some(drawing)) = (&stepped, &mut self.drawing) {
                drawing.steps += usize::from(drawing.passed);
                drawing.stepped = Instant::now();
            }
            match stepped {
                Ok(true) if yield_at.is_some_and(|at| Instant::now() >= at) => {
                    return Progress::Yielded;
                }
                Ok(true) => {}
                Ok(false) => match self.waits_until() {
                    Some(until) => return Progress::Pending { until },
                    None => return self.give_up("and waits"),
                },
                Err(failure) => return self.finish(Err(failure)),
            }
        }
    }

    /// Until when the root, which has nothing to step with, may wait: the frame's deadline, or
    /// past it its patience after what it did last. None once that passed.
    fn waits_until(&self) -> Option<Instant> {
        let drawing = self.drawing.as_ref()?;
        let until = match drawing.passed {
            true => drawing.stepped.max(drawing.deadline) + self.patience,
            false => return Some(drawing.deadline),
        };
        (Instant::now() < until).then_some(until)
    }

    /// Ends the frame of a root that counts as stopped, saying what it still awaits.
    fn give_up(&mut self, how: &str) -> Progress {
        let steps = self.drawing.as_ref().map_or(0, |drawing| drawing.steps);
        let failure = format!(
            "the root's frame took {steps} steps and over {}ms past its deadline {how}, still \
            awaiting {:?}",
            self.patience.as_millis(),
            self.awaited(None)
        );
        self.finish(Err(failure))
    }

    /// Whether the frame being drawn passed its deadline (`pass_deadline`).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn deadline_passed(&self) -> bool {
        self.drawing.as_ref().is_none_or(|drawing| drawing.passed)
    }

    /// Ends the frame being drawn with `why` it cannot be (`finish`), as the frame's answer.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn fail_frame(&mut self, why: String) -> Result<FrameDone, String> {
        match self.finish(Err(why)) {
            Progress::Drawn(drawn) => drawn,
            _ => unreachable!("finishing a frame draws it"),
        }
    }

    /// Ends the frame being drawn with `drawn`: every `deadline` call of it answers, and a root
    /// that failed draws nothing again.
    fn finish(&mut self, mut drawn: Result<FrameDone, String>) -> Progress {
        // What the root leaves out as the last frame's, filled in from it.
        if let Ok(done) = &mut drawn {
            match &done.layers {
                Some(layers) => self.last_layers = Some(layers.clone()),
                None => done.layers.clone_from(&self.last_layers),
            }
            for asked in &mut done.windows {
                match &asked.ime {
                    ImeShown::Unchanged => {
                        asked.ime = self
                            .last_ime
                            .get(&asked.window)
                            .cloned()
                            .unwrap_or(ImeShown::Hidden);
                    }
                    shown => {
                        self.last_ime.insert(asked.window, shown.clone());
                    }
                }
            }
            // A window the frame leaves out shows no input method of its own when it next asks.
            let asked: Vec<Option<u64>> = done.windows.iter().map(|asked| asked.window).collect();
            self.last_ime.retain(|window, _| asked.contains(window));
        }
        self.drawing = None;
        self.drawn = None;
        // These owe the root no step, unlike a call's answer (`serve`): a deadline is the frame's,
        // which is drawn, so what still awaits one hears it with the next frame, which is what
        // the deadline means; stepping the root for them would step it again after every frame
        // that raced its apps against one.
        for reply in std::mem::take(&mut self.deadlines) {
            reply.send(&mut self.connection, &());
        }
        if let Err(failure) = &drawn {
            self.failure = Some(failure.clone());
        }
        Progress::Drawn(drawn)
    }

    /// The frame's deadline passed: the root hears it, and every later `deadline` call of the
    /// frame answers at once. The frame steps the root with it unless it is drawn already, when
    /// it owes the root no step, as `finish`'s answers do not.
    fn pass_deadline(&mut self) {
        if let Some(drawing) = &mut self.drawing {
            drawing.passed = true;
        }
        for reply in std::mem::take(&mut self.deadlines) {
            reply.send(&mut self.connection, &());
        }
    }

    /// Steps the root with what the host has for it, if anything, and takes what it sent.
    /// Answers whether it stepped.
    fn step(&mut self) -> Result<bool, String> {
        let frames = self.connection.take_outbound();
        let woken = self.guest.take_wake();
        if frames.is_empty() && !woken {
            return Ok(false);
        }
        self.unstepped = false;
        // What the apps presented, the root now hears of, so its next layers are for that. What
        // came since waits: the frame the root just drew places the pictures before.
        if !self.presents_late {
            self.show_heard();
        }
        for frame in &frames {
            let _ = self.ops.relayed(frame);
        }
        be_wasm_guest_host::tally::delivered_inline(&mut self.tally, &frames);
        self.guest.deliver(frames);
        self.guest.step()?;
        self.received()?;
        Ok(true)
    }

    /// The apps' surfaces show what they presented with the frames the root was sent.
    fn show_heard(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.sandbox.show_heard();
        #[cfg(target_arch = "wasm32")]
        for (op, picture) in self.sandbox.take_pictures() {
            self.pictures
                .retain(|(held, kept)| (*held, kept.surface) != (op, picture.surface));
            self.pictures.push((op, picture));
        }
    }

    /// Takes the frames the root sent.
    fn received(&mut self) -> Result<(), String> {
        // Every frame is zeroed, those after one that did not decode too.
        let mut frames = be_wasm_ops::ZeroedFrames(self.guest.take_outbound());
        be_wasm_guest_host::tally::sent_inline(ROOT_GUEST, &mut self.tally, &frames.0);
        for frame in &mut frames.0 {
            let _ = self.ops.relayed(frame);
            let received = self.connection.receive(frame);
            // What it carried (a password) lives on only in what it was decoded into, whether
            // it decoded or not.
            be_wasm_ops::scrub(frame);
            received
                .map_err(|error| format!("the root sent a frame the host cannot read: {error}"))?;
        }
        Ok(())
    }

    /// Answers the root's calls, and whatever its instances and compiles have for it.
    fn serve(&mut self) {
        while let Some(event) = self.connection.next_event() {
            match event {
                Incoming::Started(started) => {
                    if be_wasm_sandbox_api::sandbox::embed::Call::accepts(&started) {
                        if let Some(call) = be_wasm_sandbox_api::sandbox::embed::Call::accept(
                            &mut self.connection,
                            started,
                        ) {
                            self.unstepped |= self.sandbox.call(call, &mut self.connection);
                        }
                        continue;
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    if be_wasm_root_api::compositor::embed::Call::accepts(&started)
                        && let Some(compositor) = &mut self.compositor
                    {
                        if let Some(call) = be_wasm_root_api::compositor::embed::Call::accept(
                            &mut self.connection,
                            started,
                        ) {
                            let before = self.connection.outbound_len();
                            compositor.call(call, &mut self.connection);
                            self.unstepped |= self.connection.outbound_len() > before;
                        }
                        continue;
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    if be_wasm_root_api::reports::embed::Call::accepts(&started)
                        && let Some(reports) = &mut self.reports
                    {
                        if let Some(call) = be_wasm_root_api::reports::embed::Call::accept(
                            &mut self.connection,
                            started,
                        ) {
                            let before = self.connection.outbound_len();
                            reports.call(call, &mut self.connection);
                            self.unstepped |= self.connection.outbound_len() > before;
                        }
                        continue;
                    }
                    if let Some(call) = host::embed::Call::accept(&mut self.connection, started) {
                        // A call answered at once (`open-page`, `dismiss-notice`, a watch whose
                        // answer changed) waits for the root to be stepped with its answer: one
                        // the root made in the step that drew its frame would otherwise wait for
                        // whatever stepped it next.
                        let before = self.connection.outbound_len();
                        self.call(call);
                        self.unstepped |= self.connection.outbound_len() > before;
                    }
                }
                Incoming::Canceled { op } => {
                    if self.sandbox.canceled(op, &mut self.connection) {
                        continue;
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    if let Some(compositor) = &mut self.compositor
                        && compositor.canceled(op, &mut self.connection)
                    {
                        continue;
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    if let Some(reports) = &mut self.reports
                        && reports.canceled(op, &mut self.connection)
                    {
                        continue;
                    }
                    if let Some(at) = self.deadlines.iter().position(|reply| reply.op() == op) {
                        self.deadlines
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self.watching.iter().position(|reply| reply.op() == op)
                    {
                        self.watching
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) =
                        self.core_watchers.iter().position(|reply| reply.op() == op)
                    {
                        self.core_watchers
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self
                        .picture_replies
                        .iter()
                        .position(|(_, reply)| reply.op() == op)
                    {
                        let (id, reply) = self.picture_replies.remove(at);
                        self.png_offers.retain(|asked| asked.id != id);
                        self.picture_keeps.retain(|asked| asked.id != id);
                        reply.fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self
                        .display_watchers
                        .iter()
                        .position(|reply| reply.op() == op)
                    {
                        self.display_watchers
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self
                        .screen_input_watchers
                        .iter()
                        .position(|reply| reply.op() == op)
                    {
                        self.screen_input_watchers
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self
                        .idling
                        .iter()
                        .position(|idling| idling.reply.op() == op)
                    {
                        self.idling
                            .remove(at)
                            .reply
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self
                        .close_watchers
                        .iter()
                        .position(|reply| reply.op() == op)
                    {
                        self.close_watchers
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self
                        .window_watchers
                        .iter()
                        .position(|reply| reply.op() == op)
                    {
                        self.window_watchers
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) =
                        self.lock_watchers.iter().position(|reply| reply.op() == op)
                    {
                        self.lock_watchers
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self
                        .statistics_watchers
                        .iter()
                        .position(|reply| reply.op() == op)
                    {
                        self.statistics_watchers
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self
                        .memory_watchers
                        .iter()
                        .position(|reply| reply.op() == op)
                    {
                        self.memory_watchers
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) =
                        self.pasting.iter().position(|(_, reply)| reply.op() == op)
                    {
                        let (id, reply) = self.pasting.remove(at);
                        self.pastes.retain(|(asked, _)| *asked != id);
                        reply.fail(&mut self.connection, OpError::Canceled);
                    }
                }
                Incoming::Completed { op, outcome } if self.drawing_op() == Some(op) => {
                    self.drawn = Some(outcome);
                }
                Incoming::Completed { op, outcome }
                    if self.in_step.is_some_and(|ticket| ticket.op() == op) =>
                {
                    if let Some(ticket) = self.in_step.take() {
                        let said = ticket.decode(outcome).map_err(|error| format!("{error:?}"));
                        if let Ok(said) = &said {
                            let next =
                                status::embed::in_step(&mut self.connection, said.generation);
                            self.in_step = Some(next);
                        }
                        self.in_step_answered = Some(said);
                    }
                }
                Incoming::Completed { op, outcome }
                    if self.hitting.is_some_and(|ticket| ticket.op() == op) =>
                {
                    if let Some(ticket) = self.hitting.take() {
                        // A root that cannot answer reaches no layer.
                        self.hit = Some(ticket.decode(outcome).unwrap_or_default());
                    }
                }
                Incoming::Completed { op, outcome }
                    if self.painting.is_some_and(|ticket| ticket.op() == op) =>
                {
                    if let Some(ticket) = self.painting.take() {
                        // A root that cannot answer paints nothing the host can show.
                        self.painted = Some(ticket.decode(outcome).unwrap_or_default());
                    }
                }
                // Includes a frame answered after the host gave up on it: no one waits for it.
                Incoming::Completed { .. }
                | Incoming::Yielded { .. }
                | Incoming::Credited { .. } => {}
            }
        }
        self.unstepped |= self.sandbox.poll(&mut self.connection);
        for (id, offered) in self.sandbox.take_offered() {
            let size =
                |[width, height]: [u32; 2]| be_wasm_host_types::PictureSize { width, height };
            self.unstepped |= self.answer_picture_offer(id, offered.map(size));
        }
    }

    fn drawing_op(&self) -> Option<OpId> {
        self.drawing.as_ref().map(|drawing| drawing.ticket.op())
    }

    fn call(&mut self, call: host::embed::Call) {
        match call {
            host::embed::Call::Deadline { reply } => match &self.drawing {
                Some(drawing) if !drawing.passed => self.deadlines.push(reply),
                Some(_) | None => reply.send(&mut self.connection, &()),
            },
            host::embed::Call::Fonts { reply } => {
                reply.send(&mut self.connection, &self.fonts);
            }
            host::embed::Call::Fallbacks { characters, reply } => {
                reply.send(&mut self.connection, &(self.fallbacks)(&characters));
            }
            host::embed::Call::MemoryPressure { seen, reply } => {
                match seen == self.memory_pressure.generation {
                    true => self.memory_pressure_watchers.push(reply),
                    false => reply.send(&mut self.connection, &self.memory_pressure),
                }
            }
            host::embed::Call::Notices { seen, reply } => match seen == self.notices.generation {
                true => self.watching.push(reply),
                false => reply.send(&mut self.connection, &self.notices),
            },
            host::embed::Call::DismissNotice { id, reply } => {
                self.dismissed_notices.push(id);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::Copy { items, reply } => {
                self.copies.push(items);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::WatchStatistics { watching, reply } => {
                self.watching_statistics = watching;
                reply.send(&mut self.connection, &());
                // No change comes while nothing watches: a call still waiting for one hears
                // the statistics as they are, so the root's task waiting on it ends.
                if !watching {
                    for reply in std::mem::take(&mut self.statistics_watchers) {
                        reply.send(&mut self.connection, &self.statistics);
                    }
                    for reply in std::mem::take(&mut self.memory_watchers) {
                        reply.send(&mut self.connection, &self.memory_history);
                    }
                }
            }
            host::embed::Call::MemoryHistory { seen, reply } => {
                match seen == self.memory_history.generation {
                    true => self.memory_watchers.push(reply),
                    false => reply.send(&mut self.connection, &self.memory_history),
                }
            }
            host::embed::Call::Statistics { seen, reply } => {
                match seen == self.statistics.generation {
                    true => self.statistics_watchers.push(reply),
                    false => reply.send(&mut self.connection, &self.statistics),
                }
            }
            host::embed::Call::Lock { seen, reply } => match seen == self.lock.generation {
                true => self.lock_watchers.push(reply),
                false => reply.send(&mut self.connection, &self.lock),
            },
            host::embed::Call::Displays { seen, reply } => match seen == self.displays.generation {
                true => self.display_watchers.push(reply),
                false => reply.send(&mut self.connection, &self.displays),
            },
            host::embed::Call::ScreenInput { seen, reply } => match &self.screen_input {
                Some(input) if input.generation != seen => {
                    reply.send(&mut self.connection, input);
                }
                _ => self.screen_input_watchers.push(reply),
            },
            host::embed::Call::WatchScreen { watched, reply } => {
                self.watched_screen = Some(watched);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::Core { seen, reply } => match seen == self.core.generation {
                true => self.core_watchers.push(reply),
                false => reply.send(&mut self.connection, &self.core),
            },
            host::embed::Call::AskHost { command, reply } => {
                self.host_commands.push(command);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::PerformanceReport { reply } => self.report_replies.push(reply),
            host::embed::Call::Recording { reply } => {
                reply.send(&mut self.connection, &self.recording);
            }
            host::embed::Call::Record { on, reply } => {
                self.ask_of_recording(AskedOfRecording::Record(on), reply);
            }
            host::embed::Call::ShowReports { reply } => {
                self.ask_of_recording(AskedOfRecording::ShowReports, reply);
            }
            host::embed::Call::OpenPage { url, reply } => {
                self.pages.push(url);
                reply.send(&mut self.connection, &());
            }
            #[cfg(not(target_arch = "wasm32"))]
            host::embed::Call::ConfigureDisplays { config, reply } => {
                self.displays_configured.ask(config, reply);
            }
            #[cfg(not(target_arch = "wasm32"))]
            host::embed::Call::ConfigureInput { config, reply } => {
                self.input_configured.ask(config, reply);
            }
            // A page sets up neither.
            #[cfg(target_arch = "wasm32")]
            host::embed::Call::ConfigureDisplays { reply, .. }
            | host::embed::Call::ConfigureInput { reply, .. } => {
                reply.send(&mut self.connection, &false);
            }
            // One call waits at a time: a later one takes the place of the one before, which
            // the root gave up on.
            host::embed::Call::DisplayChanges { reply } => match self.display_changes.is_empty() {
                true => self.display_changes_watcher = Some(reply),
                false => reply.send(
                    &mut self.connection,
                    &std::mem::take(&mut self.display_changes),
                ),
            },
            host::embed::Call::Idle { after, past, reply } => self.idling.push(Idling {
                after: Duration::from_secs(after),
                past,
                reply,
            }),
            host::embed::Call::ScaleWindows {
                scale,
                keyboard_share,
                reply,
            } => {
                self.window_scale = Some(WindowScale {
                    scale,
                    keyboard_share,
                });
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::DisplaysOff { reply } => {
                self.displays_off = true;
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::Kept { reply } => reply.send(&mut self.connection, &self.kept),
            host::embed::Call::Keep { kept, reply } => {
                self.keep = Some(kept);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::PickFile {
                instance,
                filter,
                reply,
            } => {
                let id = self.ask_file(instance, FileAskKind::Pick(filter));
                self.pick_replies.insert(id, reply);
            }
            host::embed::Call::SaveFile {
                instance,
                file,
                reply,
            } => {
                let id = self.ask_file(instance, FileAskKind::Save(file));
                self.file_replies.insert(id, reply);
            }
            host::embed::Call::KeepStorage { ask, reply } => G::keep_storage(self, ask, reply),
            host::embed::Call::FreeStorage { reply } => G::free_storage(self, reply),
            host::embed::Call::ReadFile { path, reply } => {
                match be_wasm_guest_host::shipped_path(&path) {
                    Ok(()) => G::read_file(self, &path, reply),
                    Err(why) => reply.send(&mut self.connection, &Err(why)),
                }
            }
            host::embed::Call::ReadDropped {
                file,
                offset,
                length,
                reply,
            } => {
                self.next_file += 1;
                let id = self.next_file;
                self.dropped_reads.push(DroppedRead {
                    id,
                    file,
                    offset,
                    length,
                });
                self.dropped_replies.insert(id, reply);
            }
            host::embed::Call::LetGoDropped { file, reply } => {
                self.dropped_let_go.push(file);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::SetPushDevice {
                instance,
                on,
                reply,
            } => match self.app_of(instance) {
                Some(_) => {
                    self.next_file += 1;
                    let id = self.next_file;
                    self.push_device_asks.push((id, on));
                    self.push_device_replies.insert(id, reply);
                }
                None => reply.send(
                    &mut self.connection,
                    &Err(format!("the host runs no app in the instance {instance}")),
                ),
            },
            // One call waits at a time, as `lifecycle`.
            host::embed::Call::PushAsks { reply } => match self.push_asks.is_empty() {
                true => self.push_asks_watcher = Some(reply),
                false => reply.send(&mut self.connection, &std::mem::take(&mut self.push_asks)),
            },
            host::embed::Call::Task { reply } => {
                reply.send(&mut self.connection, &self.task);
            }
            host::embed::Call::TaskSaid { said, reply } => {
                self.task_said.push(said);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::TaskEnds { reply } => match self.task_ends {
                true => reply.send(&mut self.connection, &()),
                false => self.task_ends_watcher = Some(reply),
            },
            host::embed::Call::AnswerPush { id, answer, reply } => {
                self.push_answers.push((id, answer));
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::SyncPush { sync, reply } => {
                self.push_syncs.push(sync);
                reply.send(&mut self.connection, &());
            }
            // One call waits at a time, as `display-changes`.
            host::embed::Call::Lifecycle { reply } => match self.lifecycle.is_empty() {
                true => self.lifecycle_watcher = Some(reply),
                false => reply.send(&mut self.connection, &std::mem::take(&mut self.lifecycle)),
            },
            host::embed::Call::Left { reply } => {
                self.left = true;
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::OpenedLinks { reply } => match self.opened_links.is_empty() {
                true => self.links_watcher = Some(reply),
                false => reply.send(
                    &mut self.connection,
                    &std::mem::take(&mut self.opened_links),
                ),
            },
            host::embed::Call::AnswerDisplay { round, keep, reply } => {
                // An answer to a round no longer asked (answered, withdrawn, or one the root
                // never saw) is dropped here, so the host hears only answers to its question.
                let asked = self.displays.asking.as_ref().map(|asking| asking.round);
                if asked == Some(round) {
                    self.display_answers.push((round, keep));
                }
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::CloseAsked { seen, reply } => {
                self.hears_close = true;
                match seen == self.close_asked.times {
                    true => self.close_watchers.push(reply),
                    false => reply.send(&mut self.connection, &self.close_asked),
                }
            }
            host::embed::Call::Windows { seen, reply } => match seen == self.windows.generation {
                true => self.window_watchers.push(reply),
                false => reply.send(&mut self.connection, &self.windows),
            },
            host::embed::Call::CloseWindow { window, reply } => {
                self.window_closes.push(window);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::LockSession { reply } => {
                self.lock_asked = true;
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::Unlock { password, reply } => {
                reply.send(&mut self.connection, &());
                // One at a time, and only into a locked session the host is not making wait: any
                // other is dropped unchecked, which zeroes it. The host's wait after failed
                // checks (`retry-at`) it keeps itself.
                let busy = self.unlock.is_some() || self.taken || self.lock.checking;
                if self.lock.locked && !busy && self.lock.retry_at.is_none() {
                    self.unlock = Some(password);
                }
            }
            host::embed::Call::LockPower { action, reply } => {
                self.lock_powers.push(action);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::OfferPng {
                placer,
                image,
                png,
                reply,
            } => {
                let id = self.next_editor;
                self.next_editor += 1;
                self.png_offers.push(PngOffer {
                    id,
                    placer,
                    image,
                    png,
                });
                self.picture_replies.push((id, PictureReply::Offer(reply)));
            }
            host::embed::Call::KeepPicture {
                placer,
                instance,
                surface,
                width,
                height,
                image,
                reply,
            } => {
                let id = self.next_editor;
                self.next_editor += 1;
                self.sandbox
                    .read_surface(id, instance, surface, width, height);
                self.picture_keeps.push(PictureKeep {
                    id,
                    placer,
                    instance,
                    surface,
                    width,
                    height,
                    image,
                });
                self.picture_replies
                    .push((id, PictureReply::Picture(reply)));
            }
            host::embed::Call::WithdrawPicture {
                placer,
                image,
                reply,
            } => {
                self.sandbox.withdraw(placer, image);
                self.withdrawn_pictures.push((placer, image));
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::OfferPicture {
                instance,
                surface,
                placer,
                image,
                reply,
            } => {
                let id = self.next_editor;
                self.next_editor += 1;
                self.sandbox
                    .offer_surface(id, instance, surface, placer, image);
                self.picture_replies.push((id, PictureReply::Offer(reply)));
            }
            host::embed::Call::PasteShortcut { reply } => {
                reply.send(&mut self.connection, &self.paste_shortcut);
            }
            host::embed::Call::ShareSheet { reply } => {
                reply.send(&mut self.connection, &self.share_sheet);
            }
            host::embed::Call::Share { items, reply } => {
                self.shares.push(items);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::Draws { reply } => {
                reply.send(&mut self.connection, &self.draws);
            }
            host::embed::Call::Background { reply } => {
                reply.send(&mut self.connection, &self.background);
            }
            host::embed::Call::Device { reply } => {
                reply.send(&mut self.connection, &self.device);
            }
            host::embed::Call::Arguments { reply } => {
                reply.send(&mut self.connection, &self.arguments);
            }
            host::embed::Call::Secret { reply } => {
                reply.send(&mut self.connection, &self.secret);
            }
            host::embed::Call::WarmApps { reply } => {
                reply.send(&mut self.connection, &self.warm_apps);
            }
            host::embed::Call::Paste { formats, reply } => {
                let id = self.next_paste;
                self.next_paste += 1;
                self.pastes.push((id, formats));
                self.pasting.push((id, reply));
            }
        }
    }
}

/// How many changes of the app's the root has yet to hear, at most: past it the oldest go,
/// as only how things stand now matters.
const MAX_LIFECYCLE: usize = 16;

/// Queues `change` for the root (`host.lifecycle`): one the same as the last queued is told
/// once, and at most `MAX_LIFECYCLE` wait, the oldest dropped first.
fn queue_lifecycle(
    queue: &mut Vec<be_wasm_host_types::Lifecycle>,
    change: be_wasm_host_types::Lifecycle,
) {
    if queue.last() == Some(&change) {
        return;
    }
    queue.push(change);
    if queue.len() > MAX_LIFECYCLE {
        queue.remove(0);
    }
}

#[cfg(test)]
mod tests;
