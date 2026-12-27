//! be-host's root path in process under `sim`, for tests (projects/be3/guides/test_host.md,
//! The test host): `RootShell` stepped by beui's `Stepped` on the test's thread, which drive's
//! commands reach through beui-layer-drive as they reach a window, with the seams a test builds
//! (be-sim-host): the rounds its instances step in, the network to a server in process, and a
//! fresh data directory, on a virtual clock. Each is a be-host of its own
//! (`be_host_base::shell`), apart from every other in the process, a thread each: several run at
//! once, each on its own thread.

use std::{
    cell::{Cell, RefCell},
    ops::{Deref, DerefMut},
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

pub use be_lib_window_system::app::SafeArea;
pub use be_lib_window_system::window::WindowSize;
pub use beui_host::native::testing::Stepped;

pub use crate::root::RootShell;

/// What a test runs be-host's root path with.
pub struct Seams {
    /// The module the root is.
    pub app: String,
    /// The module of the root that shows the root's windows in the host's (`BEUI_LAYERS=space`), if
    /// any.
    pub over: Option<String>,
    /// be-host's data directory, which it makes if it is not there.
    pub data_dir: PathBuf,
    /// The network the root grants its instances.
    pub net: be_lib_net::Native,
    /// The rounds the root's instances step in.
    pub pacer: Arc<dyn be_wasm_guest_host::thread::Pacer>,
    /// Moves what the rounds poll (a test's server) on to each frame's time since the host's
    /// first frame.
    pub advance: Box<dyn FnMut(Duration)>,
    /// What the wall clock reads, since the epoch, as the virtual clock starts.
    pub wall: Duration,
    /// The window's size in points and its scale.
    pub window: WindowSize,
    /// How far in from each side the system's bars cover it, in pixels.
    pub safe_area: SafeArea,
    /// The screen's size in points, which a window that goes fullscreen takes; none for a
    /// screen the size of the window.
    pub screen: Option<beui::Vec2>,
    /// Whether the window has a share sheet, which the root asks as it starts.
    pub share_sheet: bool,
    /// Where drive records its window from its start on, with what its apps present a frame late.
    pub recorded: Option<PathBuf>,
    /// Whether it is pointed at by finger, with no mouse (`Simulation::be_touched`).
    pub touched: bool,
    /// Whether it is an e-paper tablet with no keyboard (`Simulation::be_epaper`).
    pub epaper: bool,
    /// Whether the window is drawn, on the machine's GPU (lavapipe, where a test gives it no
    /// other), whose device the root and its apps draw on; else they are given a stand-in for
    /// one, which draws nothing. Each guest's gpu is paced (`be_wasm_gpu_host::Gpu::pace`), so
    /// drawing changes nothing of when a guest hears what.
    pub gpu: bool,
    /// What the root is started with, as be-host's process hands it on.
    pub arguments: be_host_root::Arguments,
    /// What records the root and its apps, if anything does.
    pub recorder: Option<Arc<dyn be_wasm_host::tape::Recorder>>,
    /// What keeps reports, if anything does.
    pub keeper: Option<Arc<dyn be_host_root::keeper::Keeper>>,
}

/// be-host stepped in process (`root`), which drive's commands reach (`Stepped::drive`).
pub struct InProcess {
    // The host goes first, then what is kept of it as its be-host (`Gone`).
    stepped: Stepped<RootShell>,
    /// Why its root stopped, once it did: what be-host's process says as it exits.
    stopped: Rc<RefCell<Option<String>>>,
    _gone: Gone,
}

impl InProcess {
    /// Why its root stopped, once it did, as be-host's process says as it exits.
    pub fn why_stopped(&self) -> Option<String> {
        self.stopped.borrow().clone()
    }

    /// Gives the session a screen lock, as a login session's has, which its root locks. Only
    /// Linux has one, so elsewhere nothing changes.
    pub fn start_screen_lock(&mut self) {
        #[cfg(target_os = "linux")]
        self.stepped.program_mut().core.start_screen_lock();
    }

    /// Stops it as the system does (`crate::stopping`), from its next frame on.
    pub fn stop(&mut self) {
        self.stepped.program_mut().core.stopped(());
    }

    /// Types `text` and asks its window to close before its next frame hands the root what was
    /// typed, as the last key and the click on the close button may come between two frames:
    /// fails if it would close at once, without it.
    pub fn type_and_close(&mut self, text: &str) -> Result<(), String> {
        use beui::native::Program as _;
        let shell = self.stepped.program_mut();
        let typed = beui::Input::Text(text.to_owned());
        shell.input(beui::WindowId::MAIN, &typed, 1.0, None);
        match shell.close_requested() {
            true => Err("it closes at once, before the root heard what was typed".to_owned()),
            false => Ok(()),
        }
    }

    /// Types `text` key by key and puts it in the background with no frame between, nor any after,
    /// as Android leaves an app, whose window loses the keyboard first: the system may end it from
    /// then on.
    pub fn type_and_leave(&mut self, text: &str) {
        use beui::native::Program as _;
        let shell = self.stepped.program_mut();
        for letter in text.chars() {
            for pressed in [true, false] {
                let key = beui::Input::Key(beui::Keystroke {
                    key: None,
                    pressed,
                    repeat: false,
                    evdev: None,
                    text: pressed.then(|| letter.to_string()),
                });
                shell.input(beui::WindowId::MAIN, &key, 1.0, None);
            }
        }
        // The keyboard goes with the first of what follows.
        shell.input(beui::WindowId::MAIN, &beui::Input::Focus(false), 1.0, None);
        shell.lifecycle(be_lib_window_system::app::Lifecycle::Background { may_end: true });
    }

    /// Fails if the root, at rest, shows what it would not show if it made it anew: something
    /// changed that its layers go by without marking it (be-sdk-root's `changed`). Told of a popup
    /// of a program window no root places, it makes all of it anew; the frame that does is held
    /// against the one before it, at the same time.
    pub fn check_marked(&mut self) -> Result<(), String> {
        let context = self.stepped.context().clone();
        self.stepped.program_mut().check_marked(&context)
    }

    /// Locks the session with it, as logind does: its next frame shows the lock.
    pub fn lock(&mut self) {
        self.start_screen_lock();
        #[cfg(target_os = "linux")]
        if let Some(lock) = &mut self.stepped.program_mut().core.screen_lock {
            lock.lock(crate::login_session::Trigger::Logind);
        }
    }
}

/// Lets go of what the process keeps of a be-host in process once it went: its wakers and the
/// saves it asked for (`be_host_base::host::forget`), what its thread published
/// (`be_host_base::watches::forget`), and its thread, which works for the process's own be-host
/// again.
struct Gone(u64);

impl Drop for Gone {
    fn drop(&mut self) {
        be_host_base::host::forget(self.0);
        be_host_base::platform::forget_opened_pages(self.0);
        be_host_base::watches::forget();
        be_host_base::shell::enter(be_host_base::shell::PROCESS);
        RUNNING.with(|running| running.set(false));
    }
}

thread_local! {
    /// Whether a be-host in process runs on this thread: one at a time.
    static RUNNING: Cell<bool> = const { Cell::new(false) };
}

impl Deref for InProcess {
    type Target = Stepped<RootShell>;

    fn deref(&self) -> &Self::Target {
        &self.stepped
    }
}

impl DerefMut for InProcess {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.stepped
    }
}

/// Starts be-host on `seams` with the root it names, as a be-host of its own on this thread, which
/// runs no other meanwhile, stepped a frame at a time, its clock
/// stopped and moved only by drive (`pause`, `synced`): the clock the root and its instances
/// read starts where the monotonic clock WASI reads them counts from
/// (`be_wasm_host::Clock::origin`), so what they read is the virtual clock's time, and the wall
/// clock is pinned to `seams.wall` there.
pub fn root(seams: Seams) -> Result<InProcess, String> {
    start(seams, None)
}

/// Starts be-host's root path on `seams` as `root` does, the root run without a UI
/// (`host.background`: Android's push receiver) and handed `asks`, whose answers its frames bring
/// (`RootShell::take_push_answers`).
pub fn background(
    seams: Seams,
    asks: Vec<be_wasm_root_api::PushAskKind>,
) -> Result<InProcess, String> {
    start(seams, Some(asks))
}

/// Has the be-host this thread runs take its system to be short of memory, or not, whatever it
/// is, as its memory sampler reads it (`host.memory-pressure`); None reads the system again.
/// Only Linux reads it, so elsewhere nothing changes.
pub fn press_memory(pressed: Option<bool>) {
    #[cfg(target_os = "linux")]
    crate::memory::press_for_test(pressed);
    #[cfg(not(target_os = "linux"))]
    let _ = pressed;
}

/// What draws `window` offscreen, as be-host's headless window is drawn.
fn offscreen(
    window: WindowSize,
) -> Result<beui_renderer_wgpu::offscreen::OffscreenSurface, String> {
    beui_host_window::block_on(beui_renderer_wgpu::offscreen::OffscreenSurface::new(
        (window.size.x * window.scale) as u32,
        (window.size.y * window.scale) as u32,
        beui_renderer_wgpu::present::OpenDevice::default(),
    ))
    .map_err(|why| format!("no GPU draws the window: {why}"))
}

fn start(
    seams: Seams,
    background: Option<Vec<be_wasm_root_api::PushAskKind>>,
) -> Result<InProcess, String> {
    if RUNNING.with(|running| running.replace(true)) {
        return Err(
            "a be-host already runs in process on this thread: run another on its own".into(),
        );
    }
    // A test process starts the same apps host after host: each compiles once.
    be_wasm_host::keep_compiled();
    // Its memory is never short unless the test says (`press_memory`): the machine's would
    // stop idle apps by how busy it is.
    press_memory(Some(false));
    let shell = be_host_base::shell::fresh();
    be_host_base::shell::enter(shell);
    let gone = Gone(shell);
    // The pages it is asked to open are kept for drive's `opened`, not opened in a browser.
    be_host_base::platform::keep_opened_pages();
    // As be-host's `main` does: the ops it relays are named by their methods.
    be_host_base::ops::install_method_names([]);
    let core =
        crate::host_platform::Platform::open(seams.data_dir).map_err(|why| why.to_string())?;
    let stopped: Rc<RefCell<Option<String>>> = Rc::default();
    let mut shell = RootShell::new(seams.app, core, Rc::clone(&stopped));
    shell.arguments = seams.arguments;
    shell.recorder = seams.recorder;
    shell.keeps(seams.keeper);
    if let Some(over) = &seams.over {
        shell.show_in(over);
    }
    if let Some(asks) = background {
        shell.background = true;
        for ask in asks {
            shell.ask_push(ask);
        }
    }
    let origin = be_wasm_host::Clock::origin();
    let clock = be_wasm_host::Clock::default();
    clock.hold(Some(origin));
    clock.pin_wall(Some(seams.wall));
    shell.simulated(crate::root::Sim {
        clock,
        net: seams.net,
        pacer: seams.pacer,
        advance: seams.advance,
    });
    beui::reactive::pin_wall_clock(Some((origin, seams.wall)));
    // As be-host's window does, before the window's setup (`root::run`).
    shell.start_before_window();
    let renderer = seams.gpu.then(|| offscreen(seams.window)).transpose()?;
    let mut stepped =
        crate::root::headless(shell, seams.window, seams.screen, Some(origin), renderer);
    stepped.safe_area = seams.safe_area;
    if let Some(window) = stepped.simulation() {
        window.share_sheet = seams.share_sheet;
        if seams.touched {
            window.be_touched();
        }
        if seams.epaper {
            window.be_epaper();
        }
    }
    stepped.frames_between_commands();
    if let Some(into) = &seams.recorded {
        let into = into.to_str().ok_or("the recording's path is not UTF-8")?;
        for words in [&["present", "late"][..], &["record", "start", into]] {
            stepped.request(&[&["--no-settle"], words].concat(), 1)?;
        }
    }
    // A recorded start may have an app that never settles.
    stepped.clock_moved_by_drive_alone(seams.recorded.is_none());
    Ok(InProcess {
        stepped,
        stopped,
        _gone: gone,
    })
}

impl RootShell {
    fn check_marked(&mut self, context: &beui::native::Context) -> Result<(), String> {
        let now = context.clock().now();
        let time = now.saturating_duration_since(self.time_origin.unwrap_or(now));
        let area = self.document.viewport_rect();
        let mut request = self.request(context, time, area);
        let kept = self.pass(context, time, &request)?;
        request.reports.clear();
        request.host_popups.push(be_wasm_root_api::HostPopup {
            surface: u64::MAX,
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        });
        let anew = self.pass(context, time, &request)?;
        match kept == anew {
            true => Ok(()),
            false => Err(format!(
                "the root shows layers that changed without being marked (be-sdk-root's \
                 `changed`): it shows\n{kept:#?}\nand made anew they are\n{anew:#?}"
            )),
        }
    }

    /// The layers a frame of the root for `request` shows, once its instances did what it had
    /// them do.
    fn pass(
        &mut self,
        context: &beui::native::Context,
        time: Duration,
        request: &be_wasm_root_api::FrameRequest,
    ) -> Result<be_lib_layers::LayerList, String> {
        if let Some(sim) = &self.sim {
            sim.run_rounds()?;
        }
        let root = self.root.as_mut().ok_or("its root stopped")?;
        let done = root.frame(request.clone(), Instant::now())?;
        let layers = done.layers.clone().unwrap_or_default();
        self.served(context, time, done).ok_or("its root stopped")?;
        be_lib_layers::LayerList::decode(&layers)
    }
}
