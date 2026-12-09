//! The root entry natively: the root is a `be_wasm_host::App` stepped on the calling thread, and
//! between steps the frame waits on a bell, up to the deadline and then up to the root's patience
//! past it.

use std::{
    collections::BTreeMap,
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

use be_wasm_host::{App, PresentedTexture};
use be_wasm_root_api::{
    FrameDone, FrameRequest, Notice, host::LockState, host::PowerAction, host::StatisticRow,
};
use be_wasm_sandbox_host::{Loader, Server};

use crate::{Core, Inline, Password, Progress};

/// How many rounds a frame under `sim` may run at most, past which it fails: a count, so a
/// frame's bound does not depend on how fast the machine runs it.
const SIM_ROUNDS: usize = 10_000;

/// The root guest, run inline on the thread that holds it. Dropping it stops the root and every
/// instance it spawned.
pub struct Root {
    core: Core<App>,
    bell: Arc<Bell>,
    /// What each of the root's own surfaces showed when it last presented it, kept until the
    /// root lets the surface go: one it configured afresh (a new size) shows its last frame
    /// until it presents again.
    own: BTreeMap<u32, PresentedTexture>,
    /// How long the last frame waited on what the root waits on (`frame`).
    waited: Duration,
    /// The rounds the instances it spawns step in, under `sim` (`paced`); none natively.
    pacer: Option<Arc<dyn be_wasm_guest_host::thread::Pacer>>,
}

impl Inline for App {
    fn deliver(&mut self, frames: Vec<Vec<u8>>) {
        App::deliver(self, frames);
    }

    fn step(&mut self) -> Result<(), String> {
        App::step(self)
    }

    fn take_outbound(&mut self) -> Vec<Vec<u8>> {
        App::take_outbound(self)
    }

    fn take_wake(&mut self) -> bool {
        App::take_wake(self)
    }
}

/// Rung whenever something the root waits on may have arrived: an instance it spawned sent
/// frames or stopped, a compile finished, or the root woke itself.
#[derive(Default)]
struct Bell {
    rung: Mutex<u64>,
    ringing: Condvar,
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
    /// Starts `app`, the root guest, loaded on the calling thread, whose staged apps it spawns
    /// by id are found by `apps` and draw on the host's device, its `display`. A root that draws
    /// surfaces of its own is loaded on a host given that device too (`Host::with_display`).
    /// With no display, as under a host that draws nothing (`BEUI_RENDERER=none`), the apps it
    /// spawns are told they have no device, as the root is, and draw nothing: what they and the
    /// root paint is still asked of them (`ask_paintings`, `Embedded::paintings`). `clock` is
    /// the one `app` was loaded on (`Host::with_clock`), which the instances it grants timers
    /// share: its own sleeps and monotonic clock follow the host's frame clock as theirs do
    /// (`hold_clock`, `pin_wall_clock`).
    pub fn start(
        mut app: App,
        apps: Loader,
        display: Option<(wgpu::Device, wgpu::Queue)>,
        clock: be_wasm_host::Clock,
    ) -> Result<Self, String> {
        let bell = Arc::new(Bell::default());
        let ringer = Arc::clone(&bell);
        app.on_wake(move || ringer.ring());
        let ringer = Arc::clone(&bell);
        let draws = display.is_some();
        let sandbox = Server::new(Arc::new(move || ringer.ring()), apps).with_clock(clock);
        let sandbox = match display {
            Some((device, queue)) => sandbox.with_display(device, queue),
            None => sandbox,
        };
        app.start()?;
        Ok(Self {
            core: Core::new(app, sandbox, draws)?,
            bell,
            own: BTreeMap::new(),
            waited: Duration::ZERO,
            pacer: None,
        })
    }

    /// Runs the root without a UI (`host.background`): it starts the block stack's instance and
    /// relays what the host asks of it, and makes no surface.
    pub fn in_background(mut self) -> Self {
        self.core.background = true;
        self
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

    /// Holds the clock the root and the instances it granted timers sleep on at `at`, the host's
    /// frame clock while it is stopped, or lets it follow the monotonic clock
    /// (`Server::hold_clock`).
    pub fn hold_clock(&mut self, at: Option<std::time::Instant>) {
        self.core.sandbox.hold_clock(at);
    }

    /// Has the wall clock of the root and the instances it granted timers follow `wall`, the
    /// host's while a test pins it (`Server::pin_wall_clock`).
    pub fn pin_wall_clock(&mut self, wall: Option<std::time::Duration>) {
        self.core.sandbox.pin_wall_clock(wall);
    }

    /// When each sleep of the root and the instances it granted timers falls due, soonest first:
    /// they share one clock (`start`, `Server::pending_sleeps`).
    pub fn pending_sleeps(&self) -> Vec<std::time::Instant> {
        self.core.sandbox.pending_sleeps()
    }

    /// Lets the root grant the instances it spawns `capabilities` (the block stack's instance its
    /// directory, the network and the sandbox for its type modules): nothing unless set.
    pub fn with_capabilities(mut self, capabilities: be_wasm_sandbox_host::Capabilities) -> Self {
        self.core.sandbox.set_capabilities(capabilities);
        self
    }

    /// Runs the root under `sim` (plans/a_deterministic_test_host.md, The root under rounds): the
    /// instances it spawns step in `pacer`'s rounds, which its frames run between its own steps
    /// rather than waiting on wall time; a frame's deadline passes once nothing is left to run,
    /// whenever that is on the wall clock; and a frame nothing can answer fails, naming what the
    /// root waits on, as does one that runs past `SIM_ROUNDS`. The root's own gpu is paced as its
    /// instances' are (`be_wasm_host::App::pace`). Only tests ask for it.
    pub fn paced(mut self, pacer: Arc<dyn be_wasm_guest_host::thread::Pacer>) -> Self {
        // The root was loaded before it was paced, outside the pacer's threads.
        self.core.guest.pace();
        self.pacer = Some(pacer);
        self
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

    /// Whether the host delivers the paste shortcut as a paste itself, as input
    /// (`host.paste-shortcut`): false unless set, as a native window's platform asks for pastes.
    pub fn with_paste_shortcut(mut self, delivers: bool) -> Self {
        self.core.paste_shortcut = delivers;
        self
    }

    /// What the block stack's instance starts with, on a host that grants it what it needs
    /// (`host.stack-start`): none unless set, so the root reaches its host's stack.
    pub fn with_stack_start(mut self, config: be_wasm_root_api::StartConfig) -> Self {
        self.core.stack_start = Some(config);
        self
    }

    /// Asks the root what its own surfaces painted, which it answers as it steps through the
    /// next frame (`take_paintings`). A root that stopped says why.
    pub fn ask_paintings(&mut self) -> Result<(), String> {
        self.core.ask_paintings()
    }

    /// Asks the root what drive waits on of the block stack it reaches (`stack-state.in-step`)
    /// once it differs from the generation `seen`, which it answers as it steps
    /// (`take_in_step`), unless an ask waits for its answer. A root that stopped says why.
    pub fn ask_in_step(&mut self, seen: u64) -> Result<(), String> {
        self.core.ask_in_step(seen)
    }

    /// What the root answered `ask_in_step` with, once it did, or why it could not be read.
    pub fn take_in_step(&mut self) -> Option<Result<be_wasm_root_api::StackInStep, String>> {
        self.core.take_in_step()
    }

    /// What the root answered `ask_paintings` with, once it did: `be3:root`'s `paintings`,
    /// beui-paint-format's `ScreenPaintings` keyed by its own surfaces' ids, or no bytes.
    pub fn take_paintings(&mut self) -> Option<Vec<u8>> {
        self.core.take_paintings()
    }

    /// Calls `wake` on whatever thread it happens on whenever the root has something to step
    /// for between frames: an instance it spawned sent frames or stopped, a compile finished, or
    /// it woke itself. A host that draws only on demand draws a frame for it, which steps the
    /// root with what arrived; it is also called while a frame is drawn, which costs a host
    /// that draws on demand one more frame at most.
    pub fn on_wake(&self, wake: impl Fn() + Send + Sync + 'static) {
        *self
            .bell
            .host
            .lock()
            .unwrap_or_else(|held| held.into_inner()) = Some(Arc::new(wake));
    }

    /// Hands the root the editors of the programs the host lists (`host.program-editors`):
    /// be-sdk-api's `list<editor-descriptor>`, encoded, in place of those handed before. If the
    /// root waits on them, its bell rings, which wakes the host to step it.
    pub fn show_program_editors(&mut self, editors: Vec<u8>) {
        if self.core.show_program_editors(editors) {
            self.bell.ring();
        }
    }

    /// Hands the root the host's catalog (`host.block-types`): `catalog`, be-sdk-api's `Catalog`,
    /// and `debug_templates`, its debug templates, each encoded, and `apps`, the apps it found
    /// staged, in place of the one handed before. If the root waits on it, its bell rings, which
    /// wakes the host to step it.
    pub fn show_block_types(
        &mut self,
        catalog: Vec<u8>,
        debug_templates: Vec<u8>,
        apps: Vec<be_wasm_root_api::FoundApp>,
    ) {
        if self.core.show_block_types(catalog, debug_templates, apps) {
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

    /// Shows the root what the editors the host opened asked to close (`host.editor-asks`), in
    /// place of what it showed. If the root waits on it and it changed, it is stepped for it.
    pub fn show_editor_asks(&mut self, shown: be_wasm_root_api::EditorAsks) {
        if self.core.show_editor_asks(shown) {
            self.bell.ring();
        }
    }

    /// Tells the root the host was asked to close (`host.close-asked`): it asks the person about
    /// the changes not saved yet and closes the host (`host-command.close`). If the root waits
    /// on it, it is stepped for it.
    pub fn ask_close(&mut self) {
        if self.core.ask_close() {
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

    /// Shows the root whether the person's changes are saved (`host.saving`), in place of what
    /// it showed (its `generation` is ignored: the root counts the changes). If the root waits on
    /// it and it changed, it is stepped for it.
    pub fn show_saving(&mut self, shown: be_wasm_root_api::SavingState) {
        let answered = self.core.show_saving(shown);
        if answered {
            self.bell.ring();
        }
    }

    /// Shows the root what the host and its block stack show the person (`host.core`), its
    /// generation the host's to count. If the root waits on it and it changed, it is stepped for it.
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

    /// What the root asked of the block stack since the last call (`host.ask-core`), oldest
    /// first, which the host does.
    pub fn take_core_commands(&mut self) -> Vec<be_wasm_root_api::CoreCommand> {
        self.core.take_core_commands()
    }

    /// What the root asked of the host itself since the last call (`host.ask-host`), oldest
    /// first, which the host does after what it asked of the block stack in the same frame
    /// (`take_core_commands`), as `ask-host` says.
    pub fn take_host_commands(&mut self) -> Vec<be_wasm_root_api::HostCommand> {
        self.core.take_host_commands()
    }

    /// The pages the root asked to open since the last call (`host.open-page`), oldest first,
    /// each with whether it is a browser sign-in's, which the host opens with its own
    /// capability.
    pub fn take_pages(&mut self) -> Vec<(String, bool)> {
        self.core.take_pages()
    }

    /// The settings the root asked the host to apply since the last call
    /// (`host.apply-settings`), oldest first, each with its kind: each layer's settings as the
    /// stack's instance holds them, which the host layers, applies and keeps on the device.
    pub fn take_applied_settings(
        &mut self,
    ) -> Vec<(
        be_wasm_root_api::SettingsKind,
        be_wasm_root_api::LayerSettings,
    )> {
        self.core.take_applied_settings()
    }

    /// Hands the root the host's `writes` to its settings of `kind` (`host.settings-writes`),
    /// which it sends to the stack's instance. If the root waits on them, it is stepped for
    /// them.
    pub fn write_settings(
        &mut self,
        kind: be_wasm_root_api::SettingsKind,
        writes: Vec<be_wasm_root_api::SettingsWrite>,
    ) {
        if self.core.write_settings(kind, writes) {
            self.bell.ring();
        }
    }

    /// The instance the root named its session's editor's since the last call
    /// (`host.set-shell`): none named, `Some(None)`; nothing named since, `None`.
    pub fn take_shell(&mut self) -> Option<Option<u64>> {
        self.core.take_shell()
    }

    /// The file dialogs the root asked for an editor since the last call (`host.pick-file`,
    /// `host.save-file`), oldest first, each with the app it is for, which the host answers
    /// (`answer_file`).
    pub fn take_file_asks(&mut self) -> Vec<crate::FileAsk> {
        self.core.take_file_asks()
    }

    /// Answers the file dialog `id` with `answer`, its `FilePick` or `FileSave` as the app
    /// protocol encodes it. If the root waits on it, it is stepped for it.
    pub fn answer_file(&mut self, id: u64, answer: Vec<u8>) {
        if self.core.answer_file(id, answer) {
            self.bell.ring();
        }
    }

    /// The reads of an app's staged data the root asked for since the last call
    /// (`host.read-data`), oldest first, which the host answers (`answer_data_read`).
    pub fn take_data_reads(&mut self) -> Vec<crate::DataRead> {
        self.core.take_data_reads()
    }

    /// Answers the read of staged data `id` with `read`. If the root waits on it, it is stepped
    /// for it.
    pub fn answer_data_read(&mut self, id: u64, read: Result<Vec<u8>, String>) {
        if self.core.answer_data_read(id, read) {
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

    /// The switches of the device's notifications the root asked for since the last call
    /// (`host.set-push-device`), each by its id and on, oldest first, which the host answers
    /// Asks the block stack the root reaches for this device's pushes (`host.push-asks`), as the
    /// host's platform asks: answered by the id this answers with (`take_push_answers`). If the
    /// root waits on it, it is stepped for it.
    pub fn ask_push(&mut self, ask: be_wasm_root_api::PushAskKind) -> u64 {
        let (id, waited) = self.core.ask_push(ask);
        if waited {
            self.bell.ring();
        }
        id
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

    /// Tells the root what happened to the app (`host.lifecycle`), as the platform said, which
    /// it tells the stack's instance it reaches. If the root waits on it, it is stepped for it.
    /// Answers whether it waited.
    pub fn tell_lifecycle(&mut self, change: be_wasm_root_api::Lifecycle) -> bool {
        let waited = self.core.tell_lifecycle(change);
        if waited {
            self.bell.ring();
        }
        waited
    }

    /// Hands the root a link the host was opened at (`host.opened-links`), which it asks the
    /// stack's instance it reaches to open.
    pub fn open_link(&mut self, link: be_wasm_root_api::host::Password) {
        if self.core.open_link(link) {
            self.bell.ring();
        }
    }

    /// What the root asked to make a secret since the last call (`host.make-secret`), oldest
    /// first, each by the id `answer_secret` answers it by.
    pub fn take_secret_requests(&mut self) -> Vec<(u64, be_wasm_root_api::SecretCommand)> {
        self.core.take_secret_requests()
    }

    /// Answers the request of `id` with the secret it made, handed over once, or with nothing
    /// if making it failed; one the root no longer waits for drops the secret. If the root
    /// waited for it, it is stepped for the answer. Answers whether it waited: a secret that
    /// cannot be had again and that nobody waited for, the host undoes.
    pub fn answer_secret(&mut self, id: u64, secret: Option<be_wasm_root_api::CoreSecret>) -> bool {
        let waited = self.core.answer_secret(id, secret);
        if waited {
            self.bell.ring();
        }
        waited
    }

    /// The thumbnails the root asked to show since the last call (`host.thumbnail`,
    /// `host.offer-thumbnail`), each answered by its id with `answer_thumbnail`.
    pub fn take_thumbnail_asks(&mut self) -> Vec<crate::ThumbnailAsk> {
        self.core.take_thumbnail_asks()
    }

    /// The pictures the root asked to keep as thumbnails since the last call
    /// (`host.keep-thumbnail`, `host.keep-picture`), each answered by its id with `answer_keep`.
    pub fn take_thumbnail_keeps(&mut self) -> Vec<crate::ThumbnailKeep> {
        self.core.take_thumbnail_keeps()
    }

    /// Answers the root's `host.thumbnail` of `id`.
    pub fn answer_thumbnail(&mut self, id: u64, answer: be_wasm_root_api::ThumbnailAnswer) {
        if self.core.answer_thumbnail(id, answer) {
            self.bell.ring();
        }
    }

    /// Answers the root's `host.keep-thumbnail` or `host.keep-picture` of `id` with the picture
    /// read back and offered, or why not.
    pub fn answer_keep(&mut self, id: u64, kept: Result<be_wasm_root_api::KeptPicture, String>) {
        if self.core.answer_keep(id, kept) {
            self.bell.ring();
        }
    }

    /// The blocks the root asked the editor of since the last call (`host.editor-of`), each by
    /// the id `answer_editor` answers it by.
    pub fn take_editor_of_asks(&mut self) -> Vec<(u64, be_wasm_root_api::Shown)> {
        self.core.take_editor_of_asks()
    }

    /// Answers the root's `host.editor-of` of `id`. If the root waited for it, it is stepped for
    /// the answer.
    pub fn answer_editor(&mut self, id: u64, editor: Result<be_wasm_root_api::EditorApp, String>) {
        if self.core.answer_editor(id, editor) {
            self.bell.ring();
        }
    }

    /// The blocks the root asked the names of since the last call (`host.block-names`), each
    /// by the id `answer_names` answers it by.
    pub fn take_name_asks(&mut self) -> Vec<(u64, Vec<[u8; 16]>)> {
        self.core.take_name_asks()
    }

    /// Answers the root's `host.block-names` of `id`.
    pub fn answer_names(&mut self, id: u64, names: Vec<Option<String>>) {
        if self.core.answer_names(id, names) {
            self.bell.ring();
        }
    }

    /// The finds taken that the root cancelled since the last call, which need no answer.
    pub fn take_cancelled_finds(&mut self) -> Vec<u64> {
        self.core.take_cancelled_finds()
    }

    /// What the root asked quick open to find since the last call (`host.find-blocks`), each by
    /// the id `answer_block_find` answers it by.
    pub fn take_block_finds(&mut self) -> Vec<(u64, String)> {
        self.core.take_block_finds()
    }

    /// Answers the root's `host.find-blocks` of `id`. If the root waited for it, it is stepped
    /// for the answer.
    pub fn answer_block_find(&mut self, id: u64, blocks: Vec<be_wasm_root_api::OpenableBlock>) {
        if self.core.answer_block_find(id, blocks) {
            self.bell.ring();
        }
    }

    /// The blocks the root asked to open since the last call (`host.open-block`), each with
    /// the editor it asked as.
    pub fn take_block_opens(
        &mut self,
    ) -> Vec<(
        Option<be_wasm_root_api::OpenedIn>,
        be_wasm_root_api::OpenableBlock,
    )> {
        self.core.take_block_opens()
    }

    /// The editors the root asked to open since the last call (`host.open-editor`), each
    /// answered by its id (`answer_opening`).
    pub fn take_openings(&mut self) -> Vec<crate::EditorOpening> {
        self.core.take_openings()
    }

    /// Answers the root's `host.open-editor` of `id`. If the root waited for it, it is stepped
    /// for the answer.
    pub fn answer_opening(
        &mut self,
        id: u64,
        opened: Result<be_wasm_root_api::OpenedEditor, String>,
    ) {
        if self.core.answer_opening(id, opened) {
            self.bell.ring();
        }
    }

    /// What the root forwarded of the apps it spawned since the last call (`host.forward`):
    /// each app's frames, by its instance, in order.
    pub fn take_forwarded(&mut self) -> Vec<(u64, Vec<Vec<u8>>)> {
        self.core.take_forwarded()
    }

    /// Sends the app the root spawned as `instance` `frames` through the root
    /// (`host.forwarded`). If the root waited for them, it is stepped for them.
    pub fn relay(&mut self, instance: u64, frames: Vec<Vec<u8>>) {
        if self.core.relay(instance, frames, None) {
            self.bell.ring();
        }
    }

    /// Tells the root that the editors in the app it spawned as `instance` broke the app
    /// protocol, for `why` (`host.forwarded`'s `broke`): it stops the app. If the root waited for
    /// what its host relays, it is stepped for it.
    pub fn relay_broken(&mut self, instance: u64, why: String) {
        if self.core.relay(instance, Vec::new(), Some(why)) {
            self.bell.ring();
        }
    }

    /// The children the root showed of the editors the host opened since the last call
    /// (`host.show-children`), the latest of each editor's view.
    pub fn take_shown_children(&mut self) -> Vec<crate::ShownChildren> {
        self.core.take_shown_children()
    }

    /// What the root told the host's editors (`host.tell-editor`): by the root's instance and
    /// the editor, each encoded, in order.
    pub fn take_editor_events(&mut self) -> Vec<(u64, u64, Vec<u8>)> {
        self.core.take_editor_events()
    }

    /// The panels the root asked the host's editors to show (`host.show-panel`): by the root's
    /// instance and the editor, each encoded, in order.
    pub fn take_panel_shows(&mut self) -> Vec<(u64, u64, Vec<u8>)> {
        self.core.take_panel_shows()
    }

    /// The dock updates the root made for the host's editors since the last call
    /// (`host.dock`): by the root's instance and the editor, each encoded, in order.
    pub fn take_dock_updates(&mut self) -> Vec<(u64, u64, Vec<u8>)> {
        self.core.take_dock_updates()
    }

    /// What the dialogs the root opened told the shell since the last call
    /// (`host.tell-shell`): by the root's instance and the editor, each encoded, in order.
    pub fn take_shell_tells(&mut self) -> Vec<(u64, u64, Vec<u8>)> {
        self.core.take_shell_tells()
    }

    /// The editors the root closed since the last call (`host.close-editor`): by the root's
    /// instance and the editor, in order.
    pub fn take_closed_editors(&mut self) -> Vec<(u64, u64)> {
        self.core.take_closed_editors()
    }

    /// The pictures the root withdrew since the last call (`host.withdraw-picture`), by its
    /// placer instance and the image, which the host withdraws (`withdraw`).
    pub fn take_withdrawn_pictures(&mut self) -> Vec<(u64, u64)> {
        self.core.take_withdrawn_pictures()
    }

    /// The pictures the root asked to offer since the last call (`host.offer-picture`), each
    /// answered by its id with `answer_picture_offer`.
    pub fn take_picture_offers(&mut self) -> Vec<crate::PictureOffer> {
        self.core.take_picture_offers()
    }

    /// Answers the root's `host.offer-picture` of `id` with the picture's size, or none.
    pub fn answer_picture_offer(
        &mut self,
        id: u64,
        offered: Option<be_wasm_root_api::PictureSize>,
    ) {
        if self.core.answer_picture_offer(id, offered) {
            self.bell.ring();
        }
    }

    /// The sizes the root assigned the host's editors it lays out at an intrinsic size since the
    /// last call (`host.assign-size`): by the root's instance and the editor, in order.
    pub fn take_assigned_sizes(&mut self) -> Vec<(u64, u64, be_wasm_root_api::ViewSize)> {
        self.core.take_assigned_sizes()
    }

    /// Stops the root's sandbox instance `instance` for `why`, as an app that broke what its
    /// host asks of it: the root hears it stopped, and is stepped for that.
    pub fn stop_instance(&mut self, instance: u64, why: &str) {
        self.core.stop_instance(instance, why);
        self.bell.ring();
    }

    /// The staged app the root's sandbox instance `instance` runs, while it runs.
    pub fn app_of(&self, instance: u64) -> Option<String> {
        self.core.app_of(instance)
    }

    /// The staged apps the root's instances run: what `drive hold` may name.
    pub fn apps(&self) -> Vec<String> {
        self.core.apps()
    }

    /// The steps the root's apps finished since last asked, and the longest's wall time, by
    /// app: what `drive frames` counts for each.
    pub fn take_app_steps(&mut self) -> Vec<(String, u64, Duration)> {
        self.core.take_app_steps()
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

    /// Hands the root `window`'s input since the last call, in the window's points: `events` is
    /// be-lib-ui-types' `input::encode`, and `window` the layer list's `WindowId`, by its number
    /// (`None`: the host's one window). The root takes it in with the next `frame`, ahead of
    /// drawing it, and routes it by the layers it drew last. A root that stopped says why.
    pub fn input(&mut self, window: Option<u64>, events: Vec<u8>) -> Result<(), String> {
        self.core.input(window, events)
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
        if let Some(pacer) = self.pacer.clone() {
            return be_wasm_guest_host::thread::paced(Arc::clone(&pacer), || {
                self.frame_in_rounds(&*pacer, request)
            });
        }
        let clock_stopped = request.clock_stopped;
        self.core.begin(request, deadline)?;
        // With the clock stopped, what the block stack's instance sent before this pass is taken
        // in as it starts, and what it sends during the pass waits for the next
        // (`Server::pass_starts`), as be-host served the root between passes: so an answer of
        // the stack's never reaches an app part way through its frame, by how fast the stack ran.
        let core = &mut self.core;
        core.unstepped |= core
            .sandbox
            .pass_starts(clock_stopped, &mut core.connection);
        self.waited = Duration::ZERO;
        loop {
            let since = self.bell.rung();
            match self.core.advance(None) {
                Progress::Drawn(drawn) => return self.drawn(drawn),
                // Pending: wait until what the root waits on has something for it.
                Progress::Pending { until } => {
                    let waiting = Instant::now();
                    self.bell.wait(since, until);
                    self.waited += waiting.elapsed();
                }
                // Natively the frame thread is the root's alone: it never yields.
                Progress::Yielded => {}
            }
        }
    }

    /// A frame under `sim` (`paced`): the root steps until it waits on its instances, which then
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
        // Its deadline passes once nothing is left to run, and its bound is a count of rounds:
        // the wall clock never ends it, short of the root's own patience past a far deadline.
        let far = Instant::now() + Duration::from_secs(24 * 60 * 60);
        self.core.begin(request, far)?;
        self.waited = Duration::ZERO;
        // A seed may give it a deadline in rounds, past which what lands waits for the next
        // frame, as a slow thread's answer does natively.
        let deadline = pacer.frame_rounds();
        let mut rounds = 0;
        loop {
            if !self
                .core
                .sandbox
                .finish_compiles(be_wasm_guest_host::STEP_TIMEOUT)
            {
                return self
                    .core
                    .fail_frame("a compile the root asked for ran past its time".to_owned());
            }
            match self.core.advance(None) {
                Progress::Drawn(drawn) => {
                    let drawn = pacer.frame_done().and(drawn);
                    return self.drawn(drawn);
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
                        return self.core.fail_frame(format!(
                            "the root's frame ran {SIM_ROUNDS} rounds without an answer"
                        ));
                    }
                    let ran = match pacer.round() {
                        Ok(ran) => ran,
                        Err(why) => return self.core.fail_frame(why),
                    };
                    if ran {
                        continue;
                    }
                    if !self.core.deadline_passed() {
                        self.core.pass_deadline();
                        continue;
                    }
                    let waits = self.core.awaited(None);
                    let unsettled = self.core.apps_unsettled();
                    return self.core.fail_frame(format!(
                        "nothing in the rounds can answer the root's frame: it waits on {waits:?}, its apps {unsettled:?}"
                    ));
                }
                Progress::Yielded => {}
            }
        }
    }

    /// A frame drawn, natively or under `sim`. What arrived after the frame last stepped the
    /// root (an app's frames polled as it ended, the answer to a page it opened as it drew)
    /// waits for the next frame: the host is woken for it, since the bell that rang for it may
    /// have rung while this frame was drawn.
    fn drawn(&mut self, drawn: Result<FrameDone, String>) -> Result<FrameDone, String> {
        self.presented();
        if self.core.owes_step() {
            self.bell.ring();
        }
        drawn
    }

    /// Whether an instance the root spawned owes it something after its frame: still stepping on
    /// what the frame sent it, or with frames the root has yet to take in
    /// (`Server::owes_guest`). With a stopped clock, be-host steps the root again in the same
    /// host frame then (`RootShell::frame`), as for what it served the root itself, so the
    /// block stack's instance's answer to an app reaches the app in the frame the app asked.
    pub fn instances_owe(&mut self) -> bool {
        self.core.sandbox.owes_guest()
    }

    /// How long the last frame (`frame`) waited on what the root waits on, its apps among them:
    /// the rest of its time was the root's own work, which a host that steps the root again in
    /// the same frame expects again, while a pass taking only what already arrived never waits.
    pub fn waited(&self) -> Duration {
        self.waited
    }

    /// Whether something waits for the root to be stepped with it, which the host is woken
    /// for: a test asks it directly, where a wake might be another's.
    #[cfg(test)]
    pub(crate) fn owes_step(&self) -> bool {
        self.core.owes_step()
    }

    /// How many frames wait to go to the root. Read after the root's frame and again after the
    /// host served it, it grew by what serving sent (answers, relayed frames), which be-host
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

    /// Offers the instance the root spawned with the op `to` a copy of what the surface `surface`
    /// of its instance `from` shows now, as the image `image` (be-wasm-sandbox-host's
    /// `Sandbox::offer_surface`): the picture of a preview the host tells its placer of. Answers
    /// its size in pixels, or None when there was nothing to copy.
    pub fn offer_surface(&self, from: u64, surface: u32, to: u64, image: u64) -> Option<[u32; 2]> {
        self.core.sandbox.offer_surface(from, surface, to, image)
    }

    /// Whether pictures pass between instances here, so a preview may be drawn from a kept
    /// thumbnail: always natively.
    pub fn passes_pictures(&self) -> bool {
        true
    }

    /// Offers the instance with the op `to` a picture from pixels, as the image `image`
    /// (be-wasm-sandbox-host's `Sandbox::offer_pixels`): a block's kept thumbnail.
    pub fn offer_pixels(&self, to: u64, image: u64, rgba: &[u8], width: u32, height: u32) -> bool {
        self.core
            .sandbox
            .offer_pixels(to, image, rgba, width, height)
    }

    /// What the surface `surface` of the instance with the op `from` shows, read back as RGBA
    /// (`Sandbox::read_surface`): a picture to keep as a thumbnail.
    pub fn read_surface(
        &self,
        from: u64,
        surface: u32,
        width: u32,
        height: u32,
    ) -> Option<(Vec<u8>, u32, u32)> {
        self.core.sandbox.read_surface(from, surface, width, height)
    }

    /// Withdraws the image `image` offered to the instance with the op `to`.
    pub fn withdraw(&self, to: u64, image: u64) {
        self.core.sandbox.withdraw(to, image);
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

    /// Takes what the root let go of and presented during the frame drawn, as the sandbox
    /// keeps what its instances present: the texture each showed when presented, even if the
    /// root configured it afresh later in the frame. A surface let go of and presented again is
    /// presented after, so it is kept.
    fn presented(&mut self) {
        let guest = &mut self.core.guest;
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
        self.core.guest.stop();
    }
}
