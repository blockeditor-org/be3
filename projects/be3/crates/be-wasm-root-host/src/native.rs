//! The root entry natively: the root is a `be_wasm_host::App` stepped on the calling thread, and
//! between steps the frame waits on a bell, up to the deadline and then up to the root's patience
//! past it.

use std::{
    collections::BTreeMap,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use be_wasm_guest_host::STEP_TIMEOUT;
use be_wasm_host::{App, Display, PresentedTexture};
use be_wasm_host_types::Notice;
use be_wasm_ops::Connection;
use be_wasm_root_api::{
    FrameDone, FrameRequest, Picture, ReportPicture, Reporting, SavedReports, host::LockState,
    host::PowerAction, host::StatisticRow,
};
use be_wasm_sandbox_host::{Holds, Server};

use be_lib_ui_types::KeptStorage;

use crate::{
    Asked, AskedOfRecording, AskedOfReports, Core, FileReply, Inline, Password, Progress,
    WindowScale, compositor::Compositor, reports::Reports, watch::Watch,
};

/// How many rounds a frame under `sim` may run at most, past which it fails: a count, so a
/// frame's bound does not depend on how fast the machine runs it.
const SIM_ROUNDS: usize = 10_000;

/// The root guest, run inline on the thread that holds it. Dropping it stops the root and every
/// instance it spawned.
pub struct Root {
    pub(crate) core: Core<Guest>,
    bell: Arc<Bell>,
    /// What each of the root's own surfaces showed when it last presented it, kept until the
    /// root lets the surface go: one it configured afresh (a new size) shows its last frame
    /// until it presents again.
    own: BTreeMap<u32, PresentedTexture>,
    imports: be_wasm_host::Imports,
    /// How long the last frame waited on what the root waits on (`frame`).
    waited: Duration,
    /// Whether the last poll (`poll_frame`) under `sim` left nothing to run, its frame undrawn.
    ran_dry: bool,
    /// The rounds the instances it spawns step in, under `sim` (`start`); none natively. The
    /// root steps, and so spawns, only in `prepare` and `frame`, which run paced by it: every
    /// other call only leaves the root something to take in with its next frame.
    pacer: Option<Arc<dyn be_wasm_guest_host::thread::Pacer>>,
}

/// The root itself, whose every step is watched.
pub(crate) struct Guest {
    pub(crate) app: App,
    pub(crate) watch: Watch,
}

impl Inline for Guest {
    fn deliver(&mut self, frames: Vec<Vec<u8>>) {
        self.app.deliver(frames);
    }

    fn step(&mut self) -> Result<(), String> {
        self.watch.step(|| self.app.step())
    }

    fn take_outbound(&mut self) -> Vec<Vec<u8>> {
        self.app.take_outbound()
    }

    fn take_wake(&mut self) -> bool {
        self.app.take_wake()
    }

    fn woken(&self) -> bool {
        self.app.woken()
    }

    fn read_file(core: &mut Core<Self>, path: &str, reply: FileReply) {
        let read = (core.sandbox.host().shipped)(path).and_then(be_wasm_host::Stored::into_bytes);
        reply.send(&mut core.connection, &read);
    }

    fn keep_storage(core: &mut Core<Self>, _ask: bool, reply: crate::Reply<KeptStorage>) {
        reply.send(&mut core.connection, &KeptStorage::InFiles);
    }

    fn free_storage(core: &mut Core<Self>, reply: crate::Reply<Option<u64>>) {
        let free = core.sandbox.directory().and_then(be_wasm_host::free_space);
        reply.send(&mut core.connection, &free);
    }
}

/// How far a frame got without waiting (`Root::poll_frame`).
pub enum Polled {
    Drawn(Result<FrameDone, String>),
    /// The root waits for its children, until this at most.
    Pending {
        until: Instant,
    },
}

/// Rung whenever something the root waits on may have arrived: an instance it spawned sent
/// frames or stopped, a compile finished, or the root woke itself.
#[derive(Default)]
struct Bell {
    rung: Mutex<u64>,
    ringing: Condvar,
    /// Whether a frame is drawn (`Root::frame`), which takes in what it rings for itself.
    framing: AtomicBool,
    /// Also told of every ring: the host, which draws a frame for it (`Root::on_wake`).
    host: Mutex<Option<Wake>>,
}

/// What the host is told when the root has something to step for.
type Wake = Arc<dyn Fn() + Send + Sync>;

impl Bell {
    fn rung(&self) -> u64 {
        *self.rung.lock().unwrap_or_else(|held| held.into_inner())
    }

    fn ring(&self) {
        let mut rung = self.rung.lock().unwrap_or_else(|held| held.into_inner());
        *rung = rung.wrapping_add(1);
        self.ringing.notify_all();
        drop(rung);
        if self.framing.load(Ordering::SeqCst) {
            return;
        }
        let host = self
            .host
            .lock()
            .unwrap_or_else(|held| held.into_inner())
            .clone();
        if let Some(wake) = host {
            wake();
        }
    }

    /// Waits until it rings after `since` or `until` passes.
    fn wait(&self, since: u64, until: Instant) {
        let rung = self.rung.lock().unwrap_or_else(|held| held.into_inner());
        let left = until.saturating_duration_since(Instant::now());
        drop(
            self.ringing
                .wait_timeout_while(rung, left, |rung| *rung == since)
                .unwrap_or_else(|held| held.into_inner()),
        );
    }
}

impl Root {
    /// Starts `app`, the root guest, loaded on the calling thread, which holds `holds`: what it
    /// may grant the instances it spawns (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md).
    /// They draw on the host's device, its `display`, which may be connected only once the
    /// host's window exists: what they spawn meanwhile loads and links, and waits for it once it
    /// reaches the gpu (`Display::pending`). A root that draws surfaces of its own is loaded on
    /// a host given that device too (`Host::with_display`). With one that has no device
    /// (`Display::none`), as under a host that draws nothing (`BEUI_RENDERER=none`), the root and the apps it spawns are told they
    /// have no device, and draw nothing: what they paint is still asked of them
    /// (`ask_paintings`, `Embedded::paintings`). Its `clock` is the one `app` was loaded on
    /// (`Host::with_clock`): its own sleeps and monotonic clock follow the host's frame clock as
    /// those of the instances it spawns do (`hold_clock`, `pin_wall_clock`).
    pub fn start(mut app: App, holds: Holds) -> Result<Self, String> {
        let bell = Arc::new(Bell::default());
        let ringer = Arc::clone(&bell);
        app.on_wake(move || ringer.ring());
        let ringer = Arc::clone(&bell);
        let draws = holds.display.as_ref().is_some_and(Display::draws);
        let sandbox = Server::new(Arc::new(move || ringer.ring()), holds);
        let interrupter = app.interrupter();
        let watch = Watch::start(STEP_TIMEOUT, move || interrupter.interrupt())?;
        watch.step(|| app.start())?;
        let imports = app.imports();
        Ok(Self {
            imports,
            core: Core::new(Guest { app, watch }, sandbox, draws)?,
            bell,
            own: BTreeMap::new(),
            waited: Duration::ZERO,
            ran_dry: false,
            pacer: be_wasm_guest_host::thread::pacer(),
        })
    }

    /// Steps the root before its first frame, until it waits on what has not come: what it does as
    /// it starts (it spawns instances, which load and link on their own threads) goes out while
    /// the host still opens its window, whose device its `display` is connected to once it exists.
    pub fn prepare(&mut self) -> Result<(), String> {
        // Under `sim` the instances it spawns step in the rounds, as in a frame.
        match self.pacer.clone() {
            Some(pacer) => be_wasm_guest_host::thread::paced(pacer, || self.core.prepare()),
            None => self.core.prepare(),
        }
    }

    /// Runs the root without a UI (`host.background`): it answers what the host asks of it, and
    /// makes no surface.
    pub fn in_background(mut self) -> Self {
        self.core.background = true;
        self
    }

    /// Whether its host waits for the apps it runs to be done with what they were sent
    /// (`apps_unsettled`), and so is woken as each is (`Server::hear_out`): otherwise it is only
    /// for what the root is to be stepped with.
    pub fn hear_apps_out(&mut self, hears: bool) {
        self.core.sandbox.hear_out(hears);
    }

    /// Whether the root and its apps draw: whether it was started with a display
    /// (`host.draws`).
    pub fn draws(&self) -> bool {
        self.core.draws
    }

    /// With the host's clock stopped, waits until every app the root spawned finished its steps,
    /// steps it woke itself for included (`Server::unfinished_steps`), up to `limit`: what one
    /// sent the root meanwhile (its calls on a key it heard, a rename) is then in before the
    /// root's next frame, so which frame takes it in does not depend on how fast the app's thread
    /// ran, as be-host's own runtime waits for its apps' steps (`finish_steps`). It waits on the
    /// process's bell, which every worker rings as a step ends, a quiet one too, as
    /// `finish_steps` does. False, with the apps it waited on logged, when it gave up.
    pub fn finish_app_steps(&mut self, limit: Duration) -> bool {
        let deadline = be_wasm_guest_host::Deadline::at(Instant::now() + limit);
        // A compile the root asked for runs on a thread of its own, and is answered as the
        // root's frame polls: finished before it, so which frame spawns the app does not
        // depend on how fast the compile ran.
        if !self.core.sandbox.finish_compiles(limit) {
            eprintln!(
                "be-wasm-root-host: a stopped clock's frame went on after {} s with a compile the root asked for still under way",
                limit.as_secs()
            );
            return false;
        }
        loop {
            let rung = be_wasm_guest_host::bell::rung();
            let stepping = self.core.sandbox.unfinished_steps();
            if stepping.is_empty() {
                return true;
            }
            if !be_wasm_guest_host::bell::wait(rung, deadline) {
                eprintln!(
                    "be-wasm-root-host: a stopped clock's frame went on after {} s with the root's apps still stepping: {}",
                    limit.as_secs(),
                    stepping.join(", ")
                );
                return false;
            }
        }
    }

    /// Holds the clock the root and the instances it spawns read and sleep on at `at`, the host's
    /// frame clock while it is stopped, or lets it follow the monotonic clock
    /// (`Server::hold_clock`).
    pub fn hold_clock(&mut self, at: Option<std::time::Instant>) {
        self.core.sandbox.hold_clock(at);
    }

    /// Has the wall clock of the root and the instances it spawns follow `wall`, the
    /// host's while a test pins it (`Server::pin_wall_clock`).
    pub fn pin_wall_clock(&mut self, wall: Option<std::time::Duration>) {
        self.core.sandbox.pin_wall_clock(wall);
    }

    /// When each sleep of the root and the instances it granted timers falls due, soonest first:
    /// they share one clock (`start`, `Server::pending_sleeps`).
    pub fn pending_sleeps(&self) -> Vec<std::time::Instant> {
        self.core.sandbox.pending_sleeps()
    }

    /// When the soonest sleep of the instances the root spawned to serve it between its passes
    /// falls due (`Server::pending_sleeps_between_passes`): their own next due work, which drive's
    /// `synced` moves a stopped clock to, not to an editor's timer.
    pub fn guests_due(&self) -> Option<std::time::Instant> {
        self.core
            .sandbox
            .pending_sleeps_between_passes()
            .first()
            .copied()
    }

    /// How long past a frame's deadline the root itself may take, `STEP_TIMEOUT` unless set.
    pub fn with_patience(mut self, patience: Duration) -> Self {
        self.core.patience = patience;
        self
    }

    /// The fonts the host bundles, which the root's `host.fonts` answers: be-sdk-api's `Fonts`
    /// in be-wasm-ops' encoding (`be_wasm_ops::encode`), as be-wasm crates use only be-wasm ones;
    /// none unless set.
    pub fn with_fonts(mut self, fonts: Vec<u8>) -> Self {
        self.core.fonts = fonts;
        self
    }

    /// What the root's `host.fallbacks` answers for characters no face it has draws: faces
    /// from the system's fonts as be-sdk-api's `Fonts` in be-wasm-ops' encoding, as
    /// `with_fonts`'; none unless set.
    pub fn with_fallbacks(mut self, fallbacks: fn(&[char]) -> Option<Vec<u8>>) -> Self {
        self.core.fallbacks = fallbacks;
        self
    }

    /// Whether the host delivers the paste shortcut as a paste itself, as input
    /// (`host.paste-shortcut`): false unless set, as a native window's platform asks for pastes.
    pub fn with_paste_shortcut(mut self, delivers: bool) -> Self {
        self.core.paste_shortcut = delivers;
        self
    }

    /// Whether the host has the platform's share sheet (`host.share-sheet`), as its window's
    /// runner finds before each frame: false until set, as a native window has none.
    pub fn set_share_sheet(&mut self, sheet: bool) {
        self.core.share_sheet = sheet;
    }

    /// The device the host runs on (`host.device`): an unnamed desktop at UTC unless set.
    pub fn with_device(mut self, device: be_wasm_root_api::Device) -> Self {
        self.core.device = device;
        self
    }

    /// What the host was started with that it does not know itself (`host.arguments`,
    /// `host.secret`): nothing unless set.
    pub fn with_arguments(mut self, arguments: Vec<String>, secret: Option<Password>) -> Self {
        self.core.arguments = arguments;
        self.core.secret = secret;
        self
    }

    /// What the root last had the host keep on the device for it (`Root::take_kept`), which it
    /// starts from (`host.kept`): nothing unless set.
    pub fn with_kept(mut self, kept: Vec<u8>) -> Self {
        self.core.kept = kept;
        self
    }

    /// Has the root do `task` (`host.task`), which the root and whoever encoded it understand:
    /// nothing unless set. How it stands is `take_task_said`'s.
    pub fn with_task(mut self, task: Password) -> Self {
        self.core.task = Some(task);
        self
    }

    /// The apps the root starts ahead of their first use (`host.warm-apps`): none unless set.
    pub fn with_warm_apps(mut self, apps: Vec<String>) -> Self {
        self.core.warm_apps = apps;
        self
    }

    /// Asks the root what its own surfaces painted, which it answers as it steps through the
    /// next frame (`take_paintings`). A root that stopped says why.
    pub fn ask_paintings(&mut self) -> Result<(), String> {
        self.core.ask_paintings()
    }

    /// Watches how what the root runs stands (`status.in-step`), each answer taken with
    /// `take_in_step`, until `let_go_in_step`, if it is not yet. A root that stopped says why.
    pub fn watch_in_step(&mut self) -> Result<(), String> {
        self.core.watch_in_step()
    }

    /// Ends `watch_in_step`: what the root runs then steps it for none of it.
    pub fn let_go_in_step(&mut self) {
        self.core.let_go_in_step();
    }

    /// What `watch_in_step` last heard since this was called, or why it could not be read.
    pub fn take_in_step(&mut self) -> Option<Result<be_wasm_host_types::InStep, String>> {
        self.core.take_in_step()
    }

    /// What the root answered `ask_paintings` with, once it did: `be3:root`'s `paintings`,
    /// beui-paint-format's `ScreenPaintings` keyed by its own surfaces' ids, or no bytes.
    pub fn take_paintings(&mut self) -> Option<Vec<u8>> {
        self.core.take_paintings()
    }

    /// Asks the root which layer a mouse press at `x`, `y` in `window` would reach now
    /// (`paintings.hit`), which it answers as it steps (`take_hit`). A root that stopped says
    /// why.
    pub fn ask_hit(&mut self, window: Option<u64>, x: f32, y: f32) -> Result<(), String> {
        self.core.ask_hit(window, x, y)
    }

    /// What the root answered `ask_hit` with, once it did: the layer's id, or none.
    pub fn take_hit(&mut self) -> Option<Option<u64>> {
        self.core.take_hit()
    }

    /// Calls `wake` on whatever thread it happens on whenever the root has something to step
    /// for between frames: an instance it spawned sent frames or stopped, a compile finished, or
    /// it woke itself. A host that draws only on demand draws a frame for it, which steps the
    /// root with what arrived. What comes while `frame` draws one, that frame takes in: `wake` is
    /// called as it ends only for what it did not.
    pub fn on_wake(&self, wake: impl Fn() + Send + Sync + 'static) {
        *self
            .bell
            .host
            .lock()
            .unwrap_or_else(|held| held.into_inner()) = Some(Arc::new(wake));
    }

    /// Tells the root whether the host's system is short of memory (`host.memory-pressure`):
    /// while it is, the root stops the apps it idles at once. If the root waits on it, its bell
    /// rings, which wakes the host to step it.
    pub fn set_memory_pressure(&mut self, pressed: bool) {
        if self.core.set_memory_pressure(pressed) {
            self.bell.ring();
        }
    }

    /// Shows the person `shown`, the host's notices, oldest first, in place of those shown
    /// before: the root hears them from its `host.notices`, and if it waits on that, its bell
    /// rings, which wakes the host (`on_wake`) to step it.
    pub fn show_notices(&mut self, shown: Vec<Notice>) {
        if self.core.show_notices(shown) {
            self.bell.ring();
        }
    }

    /// Whether the root watches the host's statistics now (`host.watch-statistics`): while it
    /// does, the host measures them and shows them to it (`show_statistics`) as they change.
    pub fn watching_statistics(&self) -> bool {
        self.core.watching_statistics
    }

    /// Shows the root the host's statistics (`host.statistics`), in place of those shown before:
    /// its debug panels' rows of the host's frames and steps (`performance`) and memory
    /// (`memory`), and the file the memory statistics are written to. If the root waits on them
    /// and they changed, it is stepped for them.
    pub fn show_statistics(
        &mut self,
        performance: Vec<StatisticRow>,
        memory: Vec<StatisticRow>,
        memory_file: Option<String>,
    ) {
        let answered = self.core.show_statistics(performance, memory, memory_file);
        if answered {
            self.bell.ring();
        }
    }

    /// Whether the root answers `ask_close`: it waited for it once. One that never does, or has
    /// yet to, leaves a close to its host.
    pub fn hears_close(&self) -> bool {
        self.core.hears_close
    }

    /// Tells the root the host was asked to close (`host.close-asked`): it asks the person about
    /// the changes not saved yet and closes the host (`host-command.close`). If the root waits
    /// on it, it is stepped for it.
    pub fn ask_close(&mut self) {
        self.closes(false);
    }

    /// Tells the root the system stops the host (`close-asked.stopping`), as `ask_close` tells it
    /// the host was asked to close: it closes the host once everything is saved, asking nobody.
    pub fn stopping(&mut self) {
        self.closes(true);
    }

    fn closes(&mut self, stopping: bool) {
        if self.core.ask_close(stopping) {
            self.bell.ring();
        }
    }

    /// Shows the root the program windows the host shows (`host.windows`), each by its id with
    /// what it says of itself, in place of those it showed: the root hears only a change.
    pub fn show_windows(&mut self, windows: Vec<be_wasm_root_api::ProgramWindow>) {
        if self.core.show_windows(windows) {
            self.bell.ring();
        }
    }

    /// The windows the root asked to close since the last call (`host.close-window`), which
    /// the host asks their programs to close.
    pub fn take_window_closes(&mut self) -> Vec<u64> {
        self.core.take_window_closes()
    }

    /// Shows the root what the host shows the person of itself (`host.core`), its generation the
    /// host's to count. If the root waits on it and it changed, it is stepped for it.
    pub fn show_core(&mut self, shown: be_wasm_root_api::HostView) {
        let answered = self.core.show_core(shown);
        if answered {
            self.bell.ring();
        }
    }

    /// Shows the root the host's memory over time (`host.memory-history`): the minutes'
    /// points, oldest first, and when the latest sample was taken, in seconds since the Unix
    /// epoch. If the root waits on it and it changed, it is stepped for it.
    pub fn show_memory_history(&mut self, points: Vec<be_wasm_root_api::MemoryPoint>, now: u64) {
        if self.core.show_memory_history(points, now) {
            self.bell.ring();
        }
    }

    /// What the root asked of the host itself since the last call (`host.ask-host`), oldest
    /// first, which the host does.
    pub fn take_host_commands(&mut self) -> Vec<be_wasm_root_api::HostCommand> {
        self.core.take_host_commands()
    }

    /// Answers the root's calls for the host's performance report (`host.performance-report`)
    /// with `report`, which is made only if one waits.
    pub fn answer_reports(&mut self, report: impl FnOnce() -> String) {
        self.core.answer_reports(report);
    }

    /// The pages the root asked to open since the last call (`host.open-page`), oldest first,
    /// which the host opens with its own capability.
    pub fn take_pages(&mut self) -> Vec<String> {
        self.core.take_pages()
    }

    /// Sets the platform's displays up as the root last asked, if it asked since the last call
    /// (`host.configure-displays`): `apply` answers
    /// whether the platform sets up displays.
    pub fn configure_displays(
        &mut self,
        apply: impl FnOnce(be_lib_ui_types::DisplayConfig) -> bool,
    ) {
        self.core.configure_displays(apply);
    }

    /// Reads the platform's input devices as the root last asked, if it asked since the last
    /// call (`host.configure-input`): `apply` answers whether the platform takes any of it.
    pub fn configure_input(&mut self, apply: impl FnOnce(be_lib_ui_types::InputConfig) -> bool) {
        self.core.configure_input(apply);
    }

    /// Hands the root the host's `change` to the displays' setup (`host.display-changes`). If
    /// the root waits on it, it is stepped for it.
    pub fn change_displays(&mut self, change: be_wasm_host_types::DisplayChange) {
        if self.core.change_displays(change) {
            self.bell.ring();
        }
    }

    /// Tells the root at `now` that the session was last used, or showed what keeps it awake, at
    /// `used`, both on the frame clock, which answers its `host.idle` calls that are due. Answers
    /// how long until the next is, when the host tells it again. A host that cannot tell never
    /// calls it.
    pub fn show_idle(&mut self, now: Instant, used: Instant) -> Option<Duration> {
        let (answered, next) = self.core.show_idle(now, used);
        if answered {
            self.bell.ring();
        }
        next
    }

    /// Whether the root asked for the displays off since the last call (`host.displays-off`).
    pub fn take_displays_off(&mut self) -> bool {
        self.core.take_displays_off()
    }

    /// How large the root last asked the host's windows and its on-screen keyboard drawn, if it
    /// asked since the last call (`host.scale-windows`).
    pub fn take_window_scale(&mut self) -> Option<WindowScale> {
        self.core.take_window_scale()
    }

    /// What the root last asked the host to keep on the device for it, if it asked since the
    /// last call (`host.keep`), which a host starts it with again (`with_kept`).
    pub fn take_kept(&mut self) -> Option<Vec<u8>> {
        self.core.take_kept()
    }

    /// The file dialogs the root asked for an editor since the last call (`host.pick-file`,
    /// `host.save-file`), oldest first, each with the app it is for, which the host answers
    /// (`answer_save`, `answer_pick`).
    pub fn take_file_asks(&mut self) -> Vec<crate::FileAsk> {
        self.core.take_file_asks()
    }

    /// Answers the pick `id` with the file the host keeps for it (`crate::PickAnswer`). If the
    /// root waits on it, it is stepped for it.
    pub fn answer_pick(&mut self, id: u64, answer: crate::PickAnswer) {
        if self.core.answer_pick(id, answer) {
            self.bell.ring();
        }
    }

    /// Answers the save dialog `id` with `answer`, its `FileSave` as the app
    /// protocol encodes it. If the root waits on it, it is stepped for it.
    pub fn answer_save(&mut self, id: u64, answer: Vec<u8>) {
        if self.core.answer_save(id, answer) {
            self.bell.ring();
        }
    }

    /// The reads of files dropped on the window the root asked for since the last call
    /// (`host.read-dropped`), oldest first, which the host answers off its frame thread
    /// (`answer_dropped_read`).
    pub fn take_dropped_reads(&mut self) -> Vec<crate::DroppedRead> {
        self.core.take_dropped_reads()
    }

    /// Answers the read of a dropped file `id` with `read`. If the root waits on it, it is
    /// stepped for it.
    pub fn answer_dropped_read(&mut self, id: u64, read: Result<Vec<u8>, String>) {
        if self.core.answer_dropped_read(id, read) {
            self.bell.ring();
        }
    }

    /// The files dropped on the window the root let go of since the last call
    /// (`host.let-go-dropped`), which the host forgets.
    pub fn take_dropped_let_go(&mut self) -> Vec<u64> {
        self.core.take_dropped_let_go()
    }

    /// Asks the root `ask` of this device's pushes (`host.push-asks`), as the host's platform
    /// asks: answered by the id this answers with (`take_push_answers`). If the root waits on it,
    /// it is stepped for it.
    pub fn ask_push(&mut self, ask: be_wasm_root_api::PushAskKind) -> u64 {
        let (id, waited) = self.core.ask_push(ask);
        if waited {
            self.bell.ring();
        }
        id
    }

    /// What the root said of the task its host has it do (`with_task`) since the last
    /// call (`host.task-said`), oldest first.
    pub fn take_task_said(&mut self) -> Vec<be_wasm_root_api::TaskSaid> {
        std::mem::take(&mut self.core.task_said)
    }

    /// Has the root end the task its host has it do (`host.task-ends`), which it says once it did
    /// (`TaskSaid::Ended`).
    pub fn end_task(&mut self) {
        self.core.task_ends = true;
        if let Some(watcher) = self.core.task_ends_watcher.take() {
            watcher.send(&mut self.core.connection, &());
            self.bell.ring();
        }
    }

    /// How the root answered the host's push asks since the last call (`host.answer-push`), by
    /// their ids, oldest first.
    pub fn take_push_answers(&mut self) -> Vec<(u64, be_wasm_root_api::PushAnswer)> {
        self.core.take_push_answers()
    }

    /// What the root told the host to do of its pushes since the last call (`host.sync-push`),
    /// oldest first.
    pub fn take_push_syncs(&mut self) -> Vec<be_wasm_root_api::PushSync> {
        self.core.take_push_syncs()
    }

    /// The switches of the device's notifications the root asked for since the last call
    /// (`host.set-push-device`), each by its id and on, oldest first, which the host answers
    /// (`answer_push_device`).
    pub fn take_push_device_asks(&mut self) -> Vec<(u64, bool)> {
        self.core.take_push_device_asks()
    }

    /// Answers the switch `id` with how the host did it. If the root waits on it, it is stepped
    /// for it.
    pub fn answer_push_device(&mut self, id: u64, set: Result<(), String>) {
        if self.core.answer_push_device(id, set) {
            self.bell.ring();
        }
    }

    /// Whether the root waits to hear what happens to the app next (`host.lifecycle`), having
    /// heard all there was.
    pub fn lifecycle_waits(&self) -> bool {
        self.core.lifecycle_watcher.is_some()
    }

    /// Tells the root what happened to the app (`host.lifecycle`), as the platform said. If the
    /// root waits on it, it is stepped for it. Answers whether it waited.
    pub fn tell_lifecycle(&mut self, change: be_wasm_host_types::Lifecycle) -> bool {
        let waited = self.core.tell_lifecycle(change);
        if waited {
            self.bell.ring();
        }
        waited
    }

    /// Tells the root that the app went to the background, where the system may end it with no
    /// further word, and no window draws the frames that step the root otherwise: steps it and its
    /// instances until it says that the device holds what was made in the app (`host.left`), or
    /// for `limit`.
    pub fn leave(&mut self, limit: Duration) -> Result<(), String> {
        self.core.left = false;
        self.tell_lifecycle(be_wasm_host_types::Lifecycle::Background);
        let until = Instant::now() + limit;
        loop {
            let rung = be_wasm_guest_host::bell::rung();
            self.core.settle(Some(until))?;
            if self.core.left || Instant::now() >= until {
                return Ok(());
            }
            let goes_on = match &self.pacer {
                Some(pacer) => pacer.step_round()?,
                None => {
                    let deadline = be_wasm_guest_host::Deadline::at(until);
                    be_wasm_guest_host::bell::wait(rung, deadline)
                }
            };
            if !goes_on {
                return Ok(());
            }
        }
    }

    /// Hands the root a link the host was opened at (`host.opened-links`).
    pub fn open_link(&mut self, link: be_wasm_root_api::host::Password) {
        if self.core.open_link(link) {
            self.bell.ring();
        }
    }

    /// The PNG pictures the root asked to offer since the last call (`host.offer-png`), each
    /// answered by its id with `answer_picture_offer`.
    pub fn take_png_offers(&mut self) -> Vec<crate::PngOffer> {
        self.core.take_png_offers()
    }

    /// The pictures the root asked to keep (`host.keep-picture`) that were read back since the last
    /// call, each with its pixels, or none if they could not be, answered by its id with `answer_keep`.
    pub fn take_picture_keeps(
        &mut self,
    ) -> Vec<(crate::PictureKeep, Option<be_wasm_gpu_host::Pixels>)> {
        self.core.take_picture_keeps()
    }

    /// Answers the root's `host.keep-picture` of `id` with the picture read back and offered, or
    /// why not.
    pub fn answer_keep(&mut self, id: u64, kept: Result<be_wasm_root_api::KeptPicture, String>) {
        if self.core.answer_keep(id, kept) {
            self.bell.ring();
        }
    }

    /// The pictures the root withdrew since the last call (`host.withdraw-picture`), by its
    /// placer instance and the image, which the host withdraws (`withdraw`).
    pub fn take_withdrawn_pictures(&mut self) -> Vec<(u64, u64)> {
        self.core.take_withdrawn_pictures()
    }

    /// Answers the root's `host.offer-png` of `id` with the picture's size, or none.
    pub fn answer_picture_offer(
        &mut self,
        id: u64,
        offered: Option<be_wasm_host_types::PictureSize>,
    ) {
        if self.core.answer_picture_offer(id, offered) {
            self.bell.ring();
        }
    }

    /// The name the root gave its sandbox's instance `instance`, while it runs.
    pub fn app_of(&self, instance: u64) -> Option<String> {
        self.core.app_of(instance)
    }

    /// The names of the root's instances: what `drive hold` may name.
    pub fn apps(&self) -> Vec<String> {
        self.core.apps()
    }

    /// Tells `each` the steps the root's apps finished since last asked, by the name each app was
    /// spawned with: an app of several instances is told once an instance.
    pub fn each_app_steps(&mut self, each: impl FnMut(&str, be_wasm_guest_host::Steps)) {
        self.core.each_app_steps(each);
    }

    /// The awaited ops open between the root, its host and the instances it spawned
    /// (`Core::awaited`).
    pub fn awaited(&self, held: Option<&str>) -> Vec<String> {
        self.core.awaited(held)
    }

    /// Why the apps the root spawned have something in flight, if they do
    /// (`Core::apps_unsettled`).
    pub fn apps_unsettled(&self) -> Option<&'static str> {
        self.core.apps_unsettled()
    }

    /// Shows the root whether the host asks the person to keep display settings that just
    /// changed (`host.displays`): the question, or none. If the root waits on it and it changed,
    /// it is stepped for it.
    pub fn show_displays(&mut self, asking: Option<be_wasm_root_api::DisplayQuestion>) {
        let answered = self.core.show_displays(asking);
        if answered {
            self.bell.ring();
        }
    }

    /// Shows the root what happened at the walls and regions it watches (`host.screen-input`),
    /// which a host that does not move the pointer itself never calls. If the root waits on it
    /// and it changed, it is stepped for it.
    pub fn show_screen_input(&mut self, state: be_lib_ui_types::ScreenInputState) {
        let answered = self.core.show_screen_input(state);
        if answered {
            self.bell.ring();
        }
    }

    /// The walls and regions the root last asked to watch, if it asked since the last call
    /// (`host.watch-screen`).
    pub fn take_watched_screen(&mut self) -> Option<be_lib_ui_types::WatchedScreen> {
        self.core.take_watched_screen()
    }

    /// How the root answered the display questions since the last call (`host.answer-display`),
    /// oldest first: each round and whether it was kept, which the host does if it still asks
    /// that round.
    pub fn take_display_answers(&mut self) -> Vec<(u64, bool)> {
        self.core.take_display_answers()
    }

    /// Shows the root the session's screen lock (`host.lock`), in place of what it showed (its
    /// `generation` is ignored: the root counts the changes). If the root waits on it and it
    /// changed, it is stepped for it.
    pub fn show_lock(&mut self, shown: LockState) {
        let answered = self.core.show_lock(shown);
        if answered {
            self.bell.ring();
        }
    }

    /// Whether the root asked to lock the session (`host.lock-session`) since the last call,
    /// which the host does if it can.
    pub fn take_lock_asked(&mut self) -> bool {
        self.core.take_lock_asked()
    }

    /// The password the root handed over to unlock the session (`host.unlock`) since the last
    /// call, if it did: one at a time, only while the session is locked, nothing is being
    /// checked and the host makes no one wait (`retry-at`). The host checks it against the
    /// platform, drops it, which zeroes it, and shows the lock as it then stands
    /// (`show_lock`): unlocked, or refused with why, and the wait it imposes after a failure.
    /// That is all the root hears of it.
    pub fn take_unlock(&mut self) -> Option<Password> {
        self.core.take_unlock()
    }

    /// What the root chose on its lock screen besides unlocking (`host.lock-power`) since the
    /// last call, which the host does if the session is locked and offers it.
    pub fn take_lock_powers(&mut self) -> Vec<PowerAction> {
        self.core.take_lock_powers()
    }

    /// The host's notices the root dismissed since the last call (`host.dismiss-notice`), in
    /// order, having done what it offered where the person chose that, which the host lets go
    /// of.
    pub fn take_dismissed_notices(&mut self) -> Vec<u64> {
        self.core.take_dismissed_notices()
    }

    /// What the root copied since the last call (`host.copy`), oldest first: each copy's items,
    /// richest first, each be-lib-ui-types' `ClipItem` in be-wasm-ops' encoding. The host puts
    /// each on its clipboard in turn, so the last stays.
    pub fn take_copies(&mut self) -> Vec<Vec<Vec<u8>>> {
        self.core.take_copies()
    }

    /// What the root shared since the last call (`host.share`), oldest first: each clip's items
    /// as `take_copies`' are, for the platform's share sheet.
    pub fn take_shares(&mut self) -> Vec<Vec<Vec<u8>>> {
        self.core.take_shares()
    }

    /// The pastes the root asked for since the last call (`host.paste`), oldest first: each its
    /// id and the formats it takes, preferred first. The host reads its clipboard for each and
    /// answers it (`answer_paste`), in a later frame if its platform is slow to.
    pub fn take_pastes(&mut self) -> Vec<(u64, Vec<String>)> {
        self.core.take_pastes()
    }

    /// Answers the paste `id` with the first of its formats the host's clipboard held, a
    /// `ClipItem` in be-wasm-ops' encoding, or none: the root hears it as it steps, and if it
    /// waits on it, its bell rings, which wakes the host (`on_wake`) to step it.
    pub fn answer_paste(&mut self, id: u64, item: Option<Vec<u8>>) {
        if self.core.answer_paste(id, item) {
            self.bell.ring();
        }
    }

    /// Hands the root `window`'s input since the last call, in the window's physical pixels at
    /// `scale` to the root's point (be3:root's `input.deliver`): `events` is be-lib-ui-types'
    /// `input::encode`, and `window` the layer list's `WindowId`, by its number
    /// (`None`: the host's one window). The root takes it in with the next `frame`, ahead of
    /// drawing it, and routes it by the layers it drew last. A root that stopped says why.
    pub fn input(
        &mut self,
        window: Option<u64>,
        scale: f32,
        events: Vec<u8>,
    ) -> Result<(), String> {
        self.core.input(window, scale, events)
    }

    /// Hands the root an assistive technology's action on a node of its accessibility tree for
    /// `window` (`input.act`), be-sdk-api's `accessibility::ActionRequest` encoded, in order with
    /// `input`. A
    /// root that stopped says why.
    pub fn act(&mut self, window: Option<u64>, request: Vec<u8>) -> Result<(), String> {
        self.core.act(window, request)
    }

    /// Hands the root files dragged over `window` from outside it, in order with `input`: the
    /// root carries them to the view under the pointer that takes a drag. A root that stopped
    /// says why.
    pub fn drag_files(
        &mut self,
        window: Option<u64>,
        drag: be_wasm_root_api::input::FileDrag,
    ) -> Result<(), String> {
        self.core.drag_files(window, drag)
    }

    /// Draws a frame for `request`, waiting for the root's children until `deadline` and for the
    /// root itself as long as it takes, up to its patience past the deadline. A root that
    /// trapped, panicked or took longer says why, and draws nothing again.
    pub fn frame(&mut self, request: FrameRequest, deadline: Instant) -> Result<FrameDone, String> {
        self.bell.framing.store(true, Ordering::SeqCst);
        let drawn = self.draw(request, deadline);
        // What comes from here on rings for itself.
        self.bell.framing.store(false, Ordering::SeqCst);
        self.ring_if_owed();
        drawn
    }

    fn draw(&mut self, request: FrameRequest, deadline: Instant) -> Result<FrameDone, String> {
        if let Some(pacer) = self.pacer.clone() {
            return be_wasm_guest_host::thread::paced(Arc::clone(&pacer), || {
                self.frame_in_rounds(&*pacer, request)
            });
        }
        let clock_stopped = request.clock_stopped;
        self.begin_frame(request, deadline)?;
        self.waited = Duration::ZERO;
        loop {
            let since = self.bell.rung();
            match self.core.advance(None) {
                Progress::Drawn(drawn) => return self.drawn(drawn),
                // Pending: wait until what the root waits on has something for it.
                Progress::Pending { until } => {
                    let waiting = Instant::now();
                    if !(clock_stopped && self.hear_held(since, until)) {
                        self.bell.wait(since, until);
                    }
                    self.waited += waiting.elapsed();
                }
                // Natively the frame thread is the root's alone: it never yields.
                Progress::Yielded => {}
            }
        }
    }

    /// With the host's clock stopped, a frame that waits for what an instance serving the root
    /// between its passes answers (the block stack opening an editor) hears it once every
    /// instance finished its steps, however fast each ran: whether there is something for the
    /// root to go on with, else nothing it runs has anything more for it by itself. `since` is the
    /// root's bell before it was stepped last.
    fn hear_held(&mut self, since: u64, until: Instant) -> bool {
        self.finish_app_steps(until.saturating_duration_since(Instant::now()));
        // What came of those steps for the root is taken in first.
        self.bell.rung() != since || self.pass_starts(true)
    }

    /// Takes in what the instances serving the root between its passes sent, and, while `hold`,
    /// has what they send from now on wait (`Server::pass_starts`). Whether there was any.
    fn pass_starts(&mut self, hold: bool) -> bool {
        let core = &mut self.core;
        let answered = core.sandbox.pass_starts(hold, &mut core.connection);
        core.unstepped |= answered;
        answered
    }

    /// Asks the root for a frame for `request` without waiting for it: `poll_frame` draws it. As
    /// `frame`, but the root's children have until `deadline` while the host goes on drawing.
    /// Under `sim` its deadline passes at the poll after one that left nothing to run.
    pub fn begin_frame(&mut self, request: FrameRequest, deadline: Instant) -> Result<(), String> {
        if let Some(pacer) = self.pacer.clone() {
            return be_wasm_guest_host::thread::paced(pacer, || self.begin_in_rounds(request));
        }
        let clock_stopped = request.clock_stopped;
        // With the clock stopped, what an instance that serves the root between its passes sent
        // before this one is taken in as it starts, and what it sends during the pass waits for the
        // next, or for the frame to wait for it (`hear_held`), as be-host served the root between
        // passes: so an answer of such an instance's never reaches an app part way through its
        // frame, by how fast it ran.
        self.pass_starts(clock_stopped);
        self.core.begin(request, deadline)
    }

    /// Whether a frame begun (`begin_frame`) is still being drawn.
    pub fn drawing(&self) -> bool {
        self.core.drawing.is_some()
    }

    /// Steps the root as far as the frame begun (`begin_frame`) goes without waiting. The host
    /// calls it again once woken (`on_wake`), or at the time a pending frame says.
    pub fn poll_frame(&mut self) -> Polled {
        if let Some(pacer) = self.pacer.clone() {
            if std::mem::take(&mut self.ran_dry) {
                self.core.pass_deadline();
            }
            let drawn = be_wasm_guest_host::thread::paced(Arc::clone(&pacer), || {
                self.poll_in_rounds(&*pacer)
            });
            self.ran_dry = drawn.is_none();
            return match drawn {
                Some(drawn) => {
                    self.ring_if_owed();
                    Polled::Drawn(drawn)
                }
                None => Polled::Pending {
                    until: Instant::now(),
                },
            };
        }
        loop {
            match self.core.advance(None) {
                Progress::Drawn(drawn) => {
                    let drawn = self.drawn(drawn);
                    self.ring_if_owed();
                    return Polled::Drawn(drawn);
                }
                Progress::Pending { until } => return Polled::Pending { until },
                Progress::Yielded => {}
            }
        }
    }

    /// Serves the root `be3:root/compositor`, as it shows the windows of another root: what the
    /// host shows it of them (`show_pictures`), and what it asks of them
    /// (`take_asked_of_compositor`).
    pub fn showing_compositor(mut self) -> Self {
        self.core.compositor = Some(Default::default());
        self
    }

    /// Has the root import `texture` as `image`, as it names a picture of a window
    /// (`show_pictures`), until none is given for it.
    pub fn offer_image(&self, image: u64, texture: Option<wgpu::Texture>) {
        let mut imports = self.imports.lock().unwrap_or_else(|held| held.into_inner());
        match texture {
            Some(texture) => imports.insert(image, texture),
            None => imports.remove(&image),
        };
    }

    /// Shows the root the compositor's windows as they are now, and what the compositor's frame
    /// asked of them (be-lib-ui-types' `WindowRequest`s, encoded), if anything.
    pub fn show_pictures(&mut self, windows: Vec<Picture>, requests: Option<Vec<u8>>) {
        let core = &mut self.core;
        if let Some(compositor) = &mut core.compositor
            && compositor.show(windows, requests, &mut core.connection)
        {
            self.bell.ring();
        }
    }

    /// What the root asked of the compositor's windows since the last call, in order.
    pub fn take_asked_of_compositor(&mut self) -> Vec<Asked> {
        self.core
            .compositor
            .as_mut()
            .map(Compositor::take_asked)
            .unwrap_or_default()
    }

    /// Serves the root `be3:root/reports`, as it shows the person's reports: what the host has it
    /// show (`show_reports`), and what it asks (`take_asked_of_reports`).
    pub fn showing_reports(mut self) -> Self {
        self.core.reports = Some(Default::default());
        self
    }

    /// Has the root show `reporting`, whose generation is this one's to count.
    pub fn show_reports(&mut self, reporting: Reporting) {
        self.of_reports(|reports, connection| reports.show(reporting, connection));
    }

    /// Answers the root's calls for `report`'s picture (`AskedOfReports::Picture`).
    pub fn answer_picture(&mut self, report: u64, picture: &Option<ReportPicture>) {
        self.of_reports(|reports, connection| {
            reports.answer_picture(report, picture, connection);
            true
        });
    }

    /// Answers the root's calls to save reports (`AskedOfReports::Save`).
    pub fn answer_saved(&mut self, saved: &Result<Option<SavedReports>, String>) {
        self.of_reports(|reports, connection| {
            reports.answer_saved(saved, connection);
            true
        });
    }

    fn of_reports(&mut self, tell: impl FnOnce(&mut Reports, &mut Connection) -> bool) {
        let core = &mut self.core;
        if let Some(reports) = &mut core.reports
            && tell(reports, &mut core.connection)
        {
            self.bell.ring();
        }
    }

    /// What the root asked of the reports it shows since the last call, in order.
    pub fn take_asked_of_reports(&mut self) -> Vec<AskedOfReports> {
        self.core
            .reports
            .as_mut()
            .map(Reports::take_asked)
            .unwrap_or_default()
    }

    /// Says how the host stands with recording (`host.recording`), as one that can record does.
    pub fn can_record(&mut self, recording: be_wasm_root_api::Recording) {
        self.core.recording = Some(recording);
    }

    /// What the root asked of recording since the last call, in order.
    pub fn take_asked_of_recording(&mut self) -> Vec<AskedOfRecording> {
        std::mem::take(&mut self.core.asked_of_recording)
    }

    /// A frame under `sim` (`start`): the root steps until it waits on its instances, which then
    /// step a round, and so on. A compile the root asked for runs on a thread of its own, outside
    /// the rounds, so the frame waits for it before each time the root steps: the root takes in
    /// its answer at the first step after it asked, however fast it compiled. Once a round runs nothing and none is left to run, the frame's
    /// deadline passes, as nothing more could arrive before it, or sooner, once as many rounds
    /// ran as a seed gave the frame (`Pacer::frame_rounds`); once that too leaves the root
    /// waiting, nothing can answer it, and the frame fails naming what it waits on. A frame
    /// drawn lets the pacer keep its holds within it (`Pacer::frame_done`) before it answers.
    fn frame_in_rounds(
        &mut self,
        pacer: &dyn be_wasm_guest_host::thread::Pacer,
        request: FrameRequest,
    ) -> Result<FrameDone, String> {
        self.begin_in_rounds(request)?;
        loop {
            match self.poll_in_rounds(pacer) {
                Some(drawn) => return drawn,
                None => self.core.pass_deadline(),
            }
        }
    }

    fn begin_in_rounds(&mut self, request: FrameRequest) -> Result<(), String> {
        // Its deadline passes once nothing is left to run, and its bound is a count of rounds:
        // the wall clock never ends it, short of the root's own patience past a far deadline.
        let far = Instant::now() + Duration::from_secs(24 * 60 * 60);
        self.core.begin(request, far)?;
        self.waited = Duration::ZERO;
        self.ran_dry = false;
        Ok(())
    }

    /// Steps the frame begun until it is drawn, or None once nothing is left to run while its
    /// deadline has not passed.
    fn poll_in_rounds(
        &mut self,
        pacer: &dyn be_wasm_guest_host::thread::Pacer,
    ) -> Option<Result<FrameDone, String>> {
        // A seed may give it a deadline in rounds, past which what lands waits for the next
        // frame, as a slow thread's answer does natively.
        let deadline = pacer.frame_rounds();
        let mut rounds = 0;
        loop {
            if !self.core.sandbox.finish_compiles(STEP_TIMEOUT) {
                return Some(
                    self.core
                        .fail_frame("a compile the root asked for ran past its time".to_owned()),
                );
            }
            match self.core.advance(None) {
                Progress::Drawn(drawn) => {
                    let drawn = pacer.frame_done().and(drawn);
                    return Some(self.drawn(drawn));
                }
                Progress::Pending { .. } => {
                    if deadline.is_some_and(|deadline| rounds >= deadline)
                        && !self.core.deadline_passed()
                    {
                        self.core.pass_deadline();
                        continue;
                    }
                    rounds += 1;
                    if rounds > SIM_ROUNDS {
                        return Some(self.core.fail_frame(format!(
                            "the root's frame ran {SIM_ROUNDS} rounds without an answer"
                        )));
                    }
                    let ran = match pacer.step_round() {
                        Ok(ran) => ran,
                        Err(why) => return Some(self.core.fail_frame(why)),
                    };
                    if ran {
                        continue;
                    }
                    if !self.core.deadline_passed() {
                        return None;
                    }
                    let waits = self.core.awaited(None);
                    let unsettled = self.core.apps_unsettled();
                    return Some(self.core.fail_frame(format!(
                        "nothing in the rounds can answer the root's frame: it waits on {waits:?}, its apps {unsettled:?}"
                    )));
                }
                Progress::Yielded => {}
            }
        }
    }

    /// A frame drawn, natively or under `sim`. What arrived after the frame last stepped the
    /// root (an app's frames polled as it ended, the answer to a page it opened as it drew)
    /// waits for the next frame, which the host is woken for (`ring_if_owed`).
    fn drawn(&mut self, drawn: Result<FrameDone, String>) -> Result<FrameDone, String> {
        self.presented();
        drawn
    }

    /// Rings for what the frame that just ended left the root to be stepped with, as the bell
    /// that rang for it rang while that was drawn.
    fn ring_if_owed(&mut self) {
        self.core.take_in();
        if self.core.owes_step() {
            self.bell.ring();
        }
    }

    /// Whether an instance the root spawned owes it something after its frame: still stepping on
    /// what the frame sent it, or with frames the root has yet to take in (`Server::owes_guest`)
    /// or to be stepped with, as the frame's end took them in (`ring_if_owed`).
    /// With a stopped clock, be-host steps the root again in the same host frame then
    /// (`RootShell::frame`), as for what it served the root itself, so one instance's answer to
    /// another reaches the app in the frame the app asked.
    pub fn instances_owe(&mut self) -> bool {
        self.core.unstepped || self.core.sandbox.owes_guest()
    }

    /// How long the last frame (`frame`) waited on what the root waits on, its apps among them:
    /// the rest of its time was the root's own work, which a host that steps the root again in
    /// the same frame expects again, while a pass taking only what already arrived never waits.
    pub fn waited(&self) -> Duration {
        self.waited
    }

    /// How many frames wait to go to the root. Read after the root's frame and again after the
    /// host served it, it grew by what serving sent (answers), which be-host
    /// steps the root with again in the same host frame (`RootShell::frame`), so the answer to
    /// an app's call reaches the app in the frame it asked. What the root's frame itself left
    /// (the completion of a deadline the root dropped once its apps answered) is not counted.
    pub fn host_sent(&self) -> usize {
        self.core.host_sent()
    }

    /// What the surface `surface` of the instance the root spawned with the op `instance` shows,
    /// as the root's layer list names it (be-lib-layers' `Surface::Screen` or `Anchored`, whose
    /// `instance` is that instance's `instance` resource's op): the texture it presented last to
    /// that surface, on the host's device. The root never sees it: it names it only by handle,
    /// and only the host draws it. None for a surface never presented.
    ///
    /// ```ignore
    /// // The root, which spawned `child` (a `be3:sandbox` instance), lists its screen:
    /// let surface = Surface::Screen { instance: child.op(), surface: 7 };
    /// // The host, given the root's frame, finds what that names:
    /// if let Surface::Screen { instance, surface } = layer.surface {
    ///     let texture = root.surface(instance, surface).map(|shown| &shown.texture);
    /// }
    /// ```
    ///
    /// The tests' root does exactly this (be-wasm-root-testing's `PAINTS`).
    pub fn surface(&self, instance: u64, surface: u32) -> Option<&PresentedTexture> {
        self.core.sandbox.surface(instance, surface)
    }

    /// Whether what `surface` answers is not the app's latest: it presented again since, which the
    /// root did not hear of yet, or let the surface go, which `retain` keeps.
    pub fn is_behind(&self, instance: u64, surface: u32) -> bool {
        self.core.sandbox.is_behind(instance, surface)
    }

    /// Offers the instance with the op `to` a picture from pixels, as the image `image`
    /// (be-wasm-sandbox-host's `Sandbox::offer_pixels`).
    pub fn offer_pixels(&self, to: u64, image: u64, rgba: &[u8], width: u32, height: u32) -> bool {
        self.core
            .sandbox
            .offer_pixels(to, image, rgba, width, height)
    }

    /// Keeps what each surface an app the root spawned let go of showed while `keeps` holds it
    /// (by the instance's op and the surface), and lets go of the rest: the host calls it after
    /// each frame with the surfaces the frame's layer list names, shown or not, so a surface the
    /// root still names (the last frame of a view hidden while its app draws it anew,
    /// be-sdk-root's `Embedded::kept_layers`) still shows what it did (`surface`). Between calls a
    /// surface let go of shows what it did; a host that never calls it has each go at once.
    pub fn retain(&mut self, keeps: impl Fn(u64, u32) -> bool) {
        self.core.sandbox.retain(keeps);
    }
}

impl Root {
    /// What the root's own surface `surface` shows, as its layer list names it
    /// (be-lib-layers' `Surface::Root`): the texture it presented last to that surface of its
    /// gpu (`be3:gpu`'s `surface`), on the host's device, which the root drew on as an app
    /// draws, until it lets the surface go. One it configured afresh shows that texture still,
    /// until it presents again. None for a surface it never presented or let go of, or a root
    /// loaded with no device (`be_wasm_host::Host::with_display`).
    pub fn own_surface(&self, surface: u32) -> Option<&PresentedTexture> {
        self.own.get(&surface)
    }

    /// Forgets what the root's own surfaces show: each shows nothing until it presents again.
    pub fn forget_own_surfaces(&mut self) {
        self.own.clear();
    }

    /// Takes what the root let go of and presented during the frame drawn, as the sandbox
    /// keeps what its instances present: the texture each showed when presented, even if the
    /// root configured it afresh later in the frame. A surface let go of and presented again is
    /// presented after, so it is kept.
    fn presented(&mut self) {
        let guest = &mut self.core.guest.app;
        for surface in guest.take_released() {
            self.own.remove(&surface);
        }
        for surface in guest.take_presented() {
            if let Some(shown) = guest.presented_surface(surface) {
                self.own.insert(surface, shown);
            }
        }
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let Guest { app, watch } = &mut self.core.guest;
        let _ = watch.step(|| {
            app.stop();
            Ok(())
        });
    }
}
