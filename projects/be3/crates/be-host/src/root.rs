//! be-host's root guest (be-root:
//! projects/be3/plans/host_as_platform_adapter.md, The root guest): it runs as the
//! root (be-wasm-root-host's `Root`) on the window's device, loaded and linked against the app
//! libraries as an app is (projects/be3/decisions/a_root_links_beui_as_an_app_does.md), with the fonts be-host
//! bundles (`be3:root`'s `host.fonts`). Each host frame hands it the
//! window's input since the last, asks it for a frame, and draws the frame's layer list: each
//! screen it names by handle (`Surface::Screen`) is the texture `Root::surface` resolves, drawn
//! as `beui::native::compose::quad` places it, and so is each surface of the root's own
//! (`Surface::Root`), which the root draws on the window's device as an app draws
//! (`Root::own_surface`); where it draws nothing the window shows its plain background. The host
//! draws on demand: when the root asks for its next frame (`frame-done`'s `next`) or has
//! something to step for (`Root::on_wake`). `drive paint` paints what the root's surfaces
//! painted (`be3:root`'s `paintings`) where its layer list shows them: its own, and the screens
//! of the apps it embeds, which it asks them for.
//!
//! A window with no GPU renderer (`BEUI_RENDERER=none`, as host tests run) has no device to
//! give: the root hears that its host does not draw (`host.draws`), it and the apps it spawns
//! are given none and draw nothing, and each layer is shown by its painting alone, which is
//! all `drive paint` reads (`window`'s `Shown::Painted`).
//!
//! It runs on be-host's startup path and window, through beui's runner; only what the window shows
//! comes from the root. The root takes the window's input as the platform delivered it, before beui
//! makes events of it (`Program::input`): beui's document hears none of it, so keys the root does
//! not route reach nothing in be-host. It is in the window contract's terms, the window's physical
//! pixels with their scale to the root's point, which the root reads it in (`be3:root`'s
//! `input.deliver`). What the root asks of the window, its input method's area,
//! cursor shape, pointer lock and every sample of the pointer's moves, are the window's requests
//! (`frame-done`); each input it is handed carries the frame clock's time it was sampled at, when
//! the platform said.
//!
//! The host's own notices (be-host-base's `notices`: what of its own failed, or why it refused
//! something) reach the root through `be3:root`'s `host.notices`, which shows them as toasts,
//! each with its report and link, which the root copies and opens with its own host;
//! dismissing one (`dismiss-notice`) dismisses it in be-host, and an account's notice on the server.
//!
//! Its documents' clipboard is the window's: what the root copies (`host.copy`) be-host puts on
//! it, and a paste it asks for (`host.paste`) be-host reads from it and answers with a later
//! frame. The platform's input method shows where the root says its focused field is, and what
//! it types reaches the root as input.
//!
//! While the root watches the host's statistics (`host.watch-statistics`), for its debug
//! panels, be-host measures its memory and hands the root its performance and memory rows
//! (`host.statistics`) as they change.
//!
//! It keeps the platform alone (`host_platform::Platform`): natively its data directory and the
//! lock that keeps a second be-host off it, stepped every frame before the root's; everything else
//! is the root's and its instances', natively and on the page. Of the platform it keeps
//! (`platform`): the input devices and displays, the login session (`BEUI_PLATFORM=drm`), and
//! under it or `--desktop` the screen lock with its password check and power actions, which the
//! root shows (`host.lock`); the displays' keep changes (`host.displays`); and under `--desktop`
//! the desktop's OS services (notifications, the tray, screenshots, media keys).
//!
//! The root is the app: one that fails to start or stops closes the window, and be-host exits
//! saying why, as it would on a panic.
//!
//! On the web be-root runs on the page (be-wasm-root-host's web
//! `Root`): linked through app.js as an app is, it draws its own
//! surfaces on the page's gpu shim, and each app it spawns draws in a worker of its own. The page
//! shows each layer of its frame in a canvas of its own in `#layers`, above the host's canvas,
//! placed by CSS (`page`); the host's canvas, which beui draws, shows only the background. A
//! frame the root answers after its children draws once it has, from a later host frame. The
//! native-only parts, the desktop, program windows and the login session, are left out.

#[cfg(not(target_arch = "wasm32"))]
mod between;
#[cfg(target_arch = "wasm32")]
mod canvases;
mod file_dialogs;
#[cfg(target_arch = "wasm32")]
mod page;
mod painting;
mod pictures;
mod platform;
#[cfg(target_arch = "wasm32")]
pub(crate) mod push;
#[cfg(not(target_arch = "wasm32"))]
mod reports;
#[cfg(not(target_arch = "wasm32"))]
mod space;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod window;

use std::{
    cell::RefCell,
    error::Error,
    rc::Rc,
    time::{Duration, Instant},
};

use be_host_base::host_state::Kept;
use be_host_desktop::desktop_host::{DesktopHost, Host};
use be_lib_layers::{Affine, LayerList};
use be_lib_ui_types::ClipItem;
use be_lib_ui_types::effect::HostEffects;
use be_lib_ui_types::input::Timed;
use be_lib_ui_types::window::{WindowReport, WindowRequest};
use be_lib_window_system::window::{Readiness, SystemBars};
use be_sdk_api::HostWindowId;
use be_sdk_app_host::pacing::FrameClock;
use be_wasm_root_api::FrameRequest;
use be_wasm_root_host::Root;
use beui::color::{Color, Color32};
use beui::reactive::*;
use beui::{CursorIcon, Input, ThemeKind, WindowId, primitives};
#[cfg(target_arch = "wasm32")]
use page::Surfaces;
use platform::*;
#[cfg(not(target_arch = "wasm32"))]
use window::Surfaces;

/// A time on the frame clock in nanoseconds, as `be3:root`'s frames take it.
pub fn nanos(time: Duration) -> u64 {
    u64::try_from(time.as_nanos()).unwrap_or(u64::MAX)
}

/// Steps `shell` with no window, beui's `Stepped`: a test's be-host in process
/// (`crate::testing`) and a root run without a UI (`run_background`) alike. `size` is the
/// window's in points, a pixel to a point; `clock` pins the frame clock's origin. `renderer`
/// draws it, at a pixel to a point; without one nothing is drawn.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn headless(
    shell: RootShell,
    window: be_lib_window_system::window::WindowSize,
    screen: Option<beui::Vec2>,
    clock: Option<Instant>,
    renderer: Option<beui_renderer_wgpu::offscreen::OffscreenSurface>,
) -> beui_host::native::testing::Stepped<RootShell> {
    use beui_host::native::testing::Stepped;
    let context = beui::native::Context::new(beui_host::native::SkrifaFonts::default());
    if let Some(origin) = clock {
        context.clock().set(origin);
    }
    match renderer {
        Some(renderer) => Stepped::drawn_by(Box::new(renderer), context, shell, window, screen),
        None => Stepped::new(context, shell, window, screen),
    }
}

/// Runs be-root without a UI on `core` (`host.background`: Android's push receiver), `begun` with
/// its shell before it starts, for as long as `goes_on` says before each frame, then stops it and has `ended`
/// what it answered as it stopped. Between frames it waits for an instance to end a step (the
/// process's bell).
#[cfg(target_os = "android")]
pub(crate) fn run_background(
    core: Platform,
    begun: impl FnOnce(&mut RootShell),
    goes_on: impl Fn() -> bool,
    ended: impl FnOnce(&mut RootShell),
) {
    use beui::native::Program;
    // The process stays when this root is done, and nothing should wake it then.
    be_wasm_host::rest_cache(true);
    let stopped: Rc<RefCell<Option<String>>> = Rc::default();
    let mut shell = RootShell::new(be_host_root::BE_ROOT.to_owned(), core, Rc::clone(&stopped));
    shell.background = true;
    begun(&mut shell);
    let window = be_lib_window_system::window::WindowSize {
        size: beui::vec2(1.0, 1.0),
        scale: 1.0,
    };
    let mut stepped = headless(shell, window, None, None, None);
    // Starting the root took a while.
    let mut heard = None;
    while stopped.borrow().is_none() && goes_on() {
        if let Some(rung) = heard {
            let deadline = be_wasm_guest_host::Deadline::at(Instant::now() + FRAME);
            be_wasm_guest_host::bell::wait(rung, deadline);
        }
        heard = Some(be_wasm_guest_host::bell::rung());
        stepped.frame(Vec::new());
    }
    stepped.program_mut().exiting(false);
    ended(stepped.program_mut());
}

/// How long a root run without a UI waits for an instance's step before its next frame.
#[cfg(target_os = "android")]
const FRAME: Duration = Duration::from_millis(16);

use crate::host_platform::Platform;

/// The id what the root shows has in the accessibility tree, `#root` to drive.
pub(crate) const SHOWN: &str = "root";

/// The most times one host frame steps the root (`RootShell::frame`): its frame, then again while
/// serving it left the root answers to take in, so an app that answers every answer with another
/// call cannot hold the frame.
///
/// As many as the longest chain of answers one input starts, a block made from the add menu's
/// picker: the picker takes the press; the session starts the block's app; the app connects to its
/// host and hears what it opens; it makes its block; the session hears of the block and opens its
/// tab; its store keeps the tab, and those that watch the block hear its name; the files list it;
/// and the stores take what the files and the session wrote for that.
const ROOT_PASSES: usize = 8;

/// How long the root and its apps have to save what they hold as the app goes where the system may
/// end it (`RootShell::leave`).
#[cfg(not(target_arch = "wasm32"))]
const LEAVING: Duration = Duration::from_secs(1);

/// Whether one host frame steps the root again after `passes` passes: while serving sent it
/// something to take in (`served`), up to `ROOT_PASSES`, and when another pass would end before
/// the frame's `deadline`, at `now` plus the longest pass so far without its wait on apps
/// (`work`): a pass that takes only what already arrived never waits, while the first spends
/// most of a frame waiting for its apps to draw, and counting that wait skipped the re-pass just
/// when it is wanted.
pub(crate) fn another_root_pass(
    served: bool,
    passes: usize,
    (now, work): (Instant, Duration),
    deadline: Instant,
) -> bool {
    served && passes < ROOT_PASSES && now + work < deadline
}

/// What runs be-host's root path under `sim` (projects/be3/guides/test_host.md, The test
/// host; `crate::testing`): the root's instances step in `pacer`'s rounds, which each host frame
/// runs until none is left before each pass of the root, in place of waiting on their threads
/// (`Root::finish_app_steps`); whether the root is passed again depends on what serving sent it
/// alone, never on wall time; the time zone is UTC; the clock it reads is `clock`, held and its
/// wall clock pinned before it starts, then as each frame says; and the network it grants is `net`,
/// streams in memory to a test's server, which `advance` moves to each frame's time.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct Sim {
    pub(crate) clock: be_wasm_host::Clock,
    pub(crate) net: be_lib_net::Native,
    pub(crate) pacer: std::sync::Arc<dyn be_wasm_guest_host::thread::Pacer>,
    pub(crate) advance: Box<dyn FnMut(Duration)>,
}

/// How many rounds may run between two passes of the root under `sim`, past which the frame
/// fails: a count, so the bound does not depend on how fast the machine runs them.
#[cfg(not(target_arch = "wasm32"))]
const SIM_ROUNDS: usize = 10_000;

#[cfg(not(target_arch = "wasm32"))]
impl Sim {
    /// Runs rounds until none is left to run, as natively the root's instances run on their
    /// threads between its passes: what they produced reaches the root as it steps next.
    pub(crate) fn run_rounds(&self) -> Result<(), String> {
        for _ in 0..SIM_ROUNDS {
            if !self.pacer.step_round()? {
                return Ok(());
            }
        }
        Err(format!(
            "the root's instances still had steps to run after {SIM_ROUNDS} rounds"
        ))
    }
}

/// Runs be-root in a window opened with `options`, until the window
/// closes or the root stops, which is an error. The root is started with `arguments`, and with
/// `opened_link`, the link the host was opened at.
pub(crate) async fn run(
    core: Platform,
    arguments: be_host_root::Arguments,
    opened_link: Option<String>,
    options: beui_host_window::RunOptions,
) -> Result<(), Box<dyn Error>> {
    let stopped: Rc<RefCell<Option<String>>> = Rc::default();
    let mut shell = RootShell::new(be_host_root::BE_ROOT.to_owned(), core, Rc::clone(&stopped));
    shell.arguments = arguments;
    shell.opened_links.extend(opened_link);
    #[cfg(not(target_arch = "wasm32"))]
    shell.keeps(be_host_root::keeper::open(&shell.core.data_dir));
    #[cfg(not(target_arch = "wasm32"))]
    let options = beui_host_window::RunOptions {
        shows_space: true,
        ..options
    };
    #[cfg(not(target_arch = "wasm32"))]
    if beui_host_window::asked_for_space() {
        shell.show_in(be_host_root::BE_SPACE);
    }
    #[cfg(not(target_arch = "wasm32"))]
    shell.start_before_window();
    beui_host_window::run_program(options, shell).await?;
    match stopped.take() {
        Some(why) => Err(why.into()),
        None => Ok(()),
    }
}

/// be-host's root path: the program its window runs (`run`), and a test steps in process
/// (`crate::testing`).
pub struct RootShell {
    /// The root's module, by its path among the files shipped with the host: be-root, or the one
    /// a test names (`crate::testing`).
    app: String,
    /// What runs it under `sim`, in a test.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) sim: Option<Sim>,
    /// Whether it runs the root without a UI (`host.background`): Android's push receiver.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) background: bool,
    /// What it shows of the reports a person marks, in a host that can record.
    #[cfg(not(target_arch = "wasm32"))]
    reports: Option<reports::Reports>,
    /// What the host's platform asks of the root for this device's pushes.
    push: PushRelay,
    /// The platform, which is all the host keeps.
    pub(crate) core: Platform,
    pub(crate) document: beui::native::Document,
    /// What the window shows of the root's frames.
    surfaces: Surfaces,
    /// What happened to the windows the root opened, for its next frame
    /// (`frame-request.reports`): on the page, each it asked open, which the page's one window
    /// closes again at once.
    window_reports: Vec<WindowReport>,
    /// The layers of the root's last frame in the host's own window, kept while drive automates
    /// the window, whose `hit` names the topmost layer under a point and its placers.
    layers: be_lib_layers::WindowLayers,
    /// The windows' input since the root was last handed it, each in its window's points, with
    /// when the platform sampled it, if it said, and the files dragged over the window from
    /// outside it, in order.
    input: Vec<Taken>,
    pub(crate) root: Option<Root>,
    /// The background of the host's own window it keeps for its next start (`Kept::Background`).
    background_kept: Option<[u8; 4]>,
    /// Whether it draws effects in its layers, once it knows its GPU (`effects`).
    #[cfg(not(target_arch = "wasm32"))]
    draws_effects: std::cell::OnceCell<HostEffects>,
    /// The root the window shows over it, which shows its windows in space, if any.
    #[cfg(not(target_arch = "wasm32"))]
    over: Option<space::Over>,
    /// The device the root and its apps draw on, which the window's setup connects once it has
    /// it (`window::connect`).
    #[cfg(not(target_arch = "wasm32"))]
    display: be_wasm_host::Display,
    /// Where the frame clock's time the root is asked for starts.
    pub(crate) time_origin: Option<Instant>,
    /// Where the real time the frame deadlines are kept in starts.
    origin: Option<Instant>,
    /// When the root wants its next frame, in its time, as its last frame said.
    next: Option<Duration>,
    /// Once the system stops it, when on the frame clock it closes whatever is still unsaved
    /// (`stopped_by_the_system`).
    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
    closes_by: Option<Duration>,
    /// What the root owes now, as its last frame said (`frame-done.owes`): be-host is busy
    /// while it names something.
    owes: Vec<String>,
    /// The deadline each frame waits for the root's children until (`FrameClock`): with
    /// drive's clock stopped, a long one, so which frame shows
    /// what a child drew does not depend on how fast the machine is.
    clock: FrameClock,
    /// The host's frames so far.
    pass: u64,
    /// Why the root stopped, once it did, for `run` to exit with.
    stopped: Rc<RefCell<Option<String>>>,
    /// What the root's last frame asked of the window beside its input method's area, which
    /// the window is asked again every frame.
    requests: Requests,
    /// Whether the window was last made fullscreen for the root (`Requests::fullscreen`).
    fullscreen: bool,
    /// The clipboard formats the root's focused surface takes a paste in, as its last frame
    /// said (`frame-done.pastes`): what a window that delivers the paste shortcut itself (a
    /// page's) reads the clipboard as.
    pastes: Vec<String>,
    /// Whether drive asked for a painting the root has not answered yet: be-host is busy until
    /// it has.
    painting: bool,
    /// Where drive asked what a press reaches (`hit`), until the root is asked it.
    hit_at: Option<beui::Pos2>,
    /// The hit the root was asked and has not answered yet: be-host is busy until it has.
    hitting: Option<beui::Pos2>,
    /// What a press reaches, as drive's `hit` says it, once the root answered.
    hit: Option<String>,
    /// Where the frame clock is held while drive's clock is stopped (`Root::hold_clock`): a
    /// granted instance's sleep counts as work once it is due by it.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    clock_held: Option<Instant>,
    /// What the root may still be stepped for before the display's next refresh (`woken`).
    #[cfg(not(target_arch = "wasm32"))]
    between: Option<between::Between>,
    /// How long the root usually steps in a frame, without its waits on its apps.
    #[cfg(not(target_arch = "wasm32"))]
    root_work: Duration,
    /// The times the root was stepped between two frames (`woken`) since drive last asked, which
    /// drive's `frames` lists as "root between frames".
    #[cfg(not(target_arch = "wasm32"))]
    stepped_between: beui::native::FrameTimes,
    /// The staged app a driver holds back (`drive hold`), whose instances count as settled.
    held: Option<String>,
    /// How many roots it started, which names the one it runs now.
    roots_started: u64,
    /// The file dialogs the root asked for its stack's instance's editors, answered to the
    /// root they were asked for (`roots_started`) alone (`relay_file_dialogs`).
    file_dialogs: file_dialogs::FileDialogs,
    /// The files dropped on the window or picked for an editor, by the id the root names each
    /// by, until it lets it go (`host.let-go-dropped`): where it is, or what it holds where the
    /// platform handed that over (a browser, a picker).
    dropped: std::collections::HashMap<u64, beui::DroppedFile>,
    /// The id the last file dropped or picked was given (`keep_file`).
    last_dropped: u64,
    /// The reads of dropped files the root asked for, once read off the frame's thread, each
    /// with the root it was asked for and its id (`relay_dropped_reads`).
    dropped_read: std::sync::Arc<std::sync::Mutex<Vec<(u64, u64, Result<Vec<u8>, String>)>>>,
    /// The switches of the device's notifications the root asked for, once the platform did
    /// them, each with the root it was asked for and its id (`relay_push_device`).
    push_set: Rc<RefCell<Vec<(u64, u64, Result<(), String>)>>>,
    /// Whether the root showed what it opened since the app last came to the front,
    /// which the log says once (`android_activity::shows`).
    #[cfg(target_os = "android")]
    shows: bool,
    /// The times the root was stepped (its passes, `RootShell::frame`) since drive last asked,
    /// which drive's `frames` lists as "root passes".
    passes: beui::native::FrameTimes,
    /// How often those asked its apps for frames, which `frames` lists as "app rounds".
    rounds: u64,
    /// The steps each app finished since drive last asked, which its `frames` lists by app.
    app_steps: std::collections::BTreeMap<String, beui::native::FrameTimes>,
    /// How its last frames went, for the report a person copies (`host.performance-report`).
    report: crate::report::Report,
    /// The threads its frames wait on, which the system is told of.
    threads: crate::frame_threads::FrameThreads,
    /// Wakes the window for a frame, which asks the root for what drive asked.
    waker: Option<be_lib_window_system::app::Waker>,
    /// The generation of the host's notices the root was last handed.
    notices: Option<u64>,
    /// What the window's clipboard answered the root's pastes with, by their ids, until the
    /// root is handed them.
    pasted: Rc<RefCell<Vec<(u64, Option<ClipItem>)>>>,
    /// The memory rows the root was last handed while it watches the host's statistics.
    memory: Option<MemoryRows>,
    /// The root's accessibility tree, grafted under the window's as an app's screen is, in a
    /// document of beui's the host reserves for it: what drive's `tree`, `find` and presses
    /// by name read under a root, and a screen reader hears.
    tree: be_sdk_app_host::accessibility::Graft,
    /// The trees of the root's own windows, as it described them, each grafted where its window
    /// shows, by its ids for them.
    #[cfg(not(target_arch = "wasm32"))]
    window_trees: std::collections::BTreeMap<WindowId, be_sdk_app_host::accessibility::Graft>,
    /// The document's windows showing the root's windows of their own whose input it wants
    /// every sample of.
    every_sample_in: Vec<WindowId>,
    /// What the root was last shown of the platform: the screen lock and the displays.
    platform: platform::Shown,
    /// Whether the person did anything (a key, the pointer, a touch) since the last frame:
    /// the desktop host counts the time to lock the screen and turn the displays off from it.
    active: bool,
    /// Whether the last frame was hurried (`Drive::hurried`): what the root runs saves at once,
    /// and `busy` waits for that.
    hurried: bool,
    /// Whether a driver holds the device's storage (`drive store hold`), as the root was last told
    /// (`Lifecycle::SavesHeld`).
    saves_held: bool,
    /// Whether a driver holds what the program reads of the clipboard (`drive pastes hold`):
    /// the root's paste waits on the platform, outside the program.
    pastes_held: bool,
    /// How the root said last what it runs stands (`status.in-step`), which drive's `busy`,
    /// `synced` and `offline` wait on. None until it first answers.
    in_step: Option<be_wasm_host_types::InStep>,
    /// Whether the root is asked how what it runs stands, which is only while a driver waits on it
    /// (`beui`'s `Drive::waits`) or the page has yet to settle: it changes with each edit, and
    /// each answer steps the root.
    asks_in_step: bool,
    /// Whether some change is not saved to this device yet, as the root's last frame said.
    #[cfg(target_arch = "wasm32")]
    unsaved: bool,
    /// Whether the page heard that the host settled (`page::settled`).
    #[cfg(target_arch = "wasm32")]
    settled: bool,
    /// What the host was started with that it does not know itself (`host.arguments`).
    pub(crate) arguments: be_host_root::Arguments,
    /// The links the host was opened at, until the root that runs first takes them
    /// (`host.opened-links`).
    opened_links: Vec<String>,
}

/// Takes in what the root's frame said of its tree (`frame-done.accessibility`), which the
/// host frame grafts once its passes are done (`publish_tree`). A tree AccessKit would reject
/// is refused, and stops the root, as any of its failures does.
fn take_tree(
    graft: &mut be_sdk_app_host::accessibility::Graft,
    tree: Option<&[u8]>,
) -> Result<(), String> {
    if let Some(described) =
        tree.and_then(be_sdk_api::ops::decode::<be_sdk_api::accessibility::Description>)
    {
        let tree = be_sdk_api::accesskit::TreeUpdate::from(described.tree);
        graft.update(tree, &described.kept).map_err(|invalid| {
            format!("it described its window in an accessibility tree that is not one: {invalid}")
        })?;
    }
    Ok(())
}

/// How the points of a window shown at `area` map to the window's showing it.
fn whole(area: beui::Rect) -> Affine {
    Affine {
        x: area.min.x,
        y: area.min.y,
        ..Affine::IDENTITY
    }
}

/// Grafts the root's tree, as its frames described it (`take_tree`), under the window's, where
/// the root is drawn (`area`, its points mapped there by `transform`), as be-host grafts an
/// app's screen: once a host frame, however many times it drew the root, as a document is one fragment of the window's tree and one
/// published twice would list its root twice, a duplicate child accesskit rejects. Actions
/// taken on its nodes (a screen reader's, drive's `a11y`) come back in the root's ids, for the
/// root to do (`input.act`).
///
/// Published every frame once the root described itself, whether or not it sent a change: a
/// frame whose tree no one took (no program read it) still counts as known, and a program that starts
/// to read is answered with the whole graft (`Runner::accessibility_requested`, `known`).
fn publish_tree(
    graft: &mut be_sdk_app_host::accessibility::Graft,
    context: &beui::native::Context,
    area: beui::Rect,
    transform: Affine,
) -> Vec<be_sdk_api::accessibility::ActionRequest> {
    let document = graft.document();
    // Actions on the root's nodes (a screen reader's, drive's `a11y`) go to the root, in its own
    // ids, as be-host hands an app's to the app (`input.act`); one on a node the graft no longer
    // holds is dropped.
    let acts = context
        .accessibility()
        .take_actions(document)
        .into_iter()
        .filter_map(|request| graft.app_request(request).map(Into::into))
        .collect();
    if !graft.described() {
        return acts;
    }
    let grafted = graft.grafted(
        be_sdk_app_host::accessibility::Placing {
            title: None,
            area,
            transform: be_sdk_api::accesskit::Affine::new(
                [
                    transform.xx,
                    transform.xy,
                    transform.yx,
                    transform.yy,
                    transform.x,
                    transform.y,
                ]
                .map(f64::from),
            ),
        },
        true,
        !context.accessibility().known(document),
    );
    context.accessibility().publish(
        document,
        beui::native::accessibility::Fragment::new(grafted.nodes, grafted.root, grafted.focus),
    );
    acts
}

/// Hands the root, in order with its input (`input`), the actions taken on its tree's nodes as
/// the window's tree was published, and asks for the frame that hands them over.
fn take_acts(
    input: &mut Vec<Taken>,
    window: WindowId,
    context: &beui::native::Context,
    acts: Vec<be_sdk_api::accessibility::ActionRequest>,
) {
    if acts.is_empty() {
        return;
    }
    input.extend(acts.into_iter().map(|act| Taken::Act(window, act)));
    context.request_repaint();
}

/// What a root's frame asks of its window (`frame-done`'s `cursor`, `pointer-locked`,
/// `every-sample`, `handles-back` and `fullscreen`).
#[derive(Clone, Copy, Default)]
struct Requests {
    cursor: CursorIcon,
    /// The program window the pointer is over, whose own cursor shows in place of `cursor`.
    cursor_window: Option<u64>,
    pointer_locked: bool,
    every_sample: bool,
    handles_back: bool,
    fullscreen: bool,
}

/// What a press reaching `layer` reaches, as drive's `hit` says it: that layer of the root's
/// last layer list and each that placed it, innermost first, where each shows in the window
/// and its surface.
fn reached_by_press(
    layers: &be_lib_layers::WindowLayers,
    layer: Option<be_lib_layers::LayerId>,
) -> String {
    let Some(layer) = layer.filter(|layer| layers.layer(*layer).is_some()) else {
        return "no layer of the root's takes a press there\n".to_owned();
    };
    layers
        .placers(layer)
        .map(|shown| {
            let bounds = shown.transform.bounds(shown.clip);
            format!(
                "layer at {:.0},{:.0} size {:.0}x{:.0} {:?}\n",
                bounds.min.x,
                bounds.min.y,
                bounds.width(),
                bounds.height(),
                shown.surface
            )
        })
        .collect()
}

/// The root of a document's window, over the colour the root asks for it (`background`): until the
/// root asked for one on this device, white or black, as the platform's theme is light or dark.
#[component]
fn WindowRoot(
    title: Option<Prop<String>>,
    background: Signal<Option<[u8; 4]>>,
    #[prop(default = Readiness::Ready)] ready: Prop<Readiness>,
    children: NodeId,
) -> primitives::Root {
    let preferences = use_preferences();
    let color = create_memo(move || match background.get() {
        Some([red, green, blue, alpha]) => Color32::from_rgba_unmultiplied(red, green, blue, alpha),
        None => match preferences.get().theme {
            ThemeKind::Light | ThemeKind::EPaper => Color32::WHITE,
            ThemeKind::Dark | ThemeKind::OledDark => Color32::BLACK,
        },
    });
    let clear_color = create_memo(move || Color::literal(color.get()));
    let system_bars = create_memo(move || SystemBars::over(color.get().into()));
    match title {
        Some(title) => view! {
            <primitives::Root clear_color title system_bars ready>{children}</primitives::Root>
        },
        None => view! {
            <primitives::Root clear_color system_bars ready>{children}</primitives::Root>
        },
    }
}

/// Shows the background `asked` of a window, if it asks one, as `shown`.
fn set_background(
    shown: Signal<Option<[u8; 4]>>,
    asked: &be_wasm_root_api::AskedOfWindow,
    document: &mut beui::native::Document,
) {
    if asked.background.is_some() && shown.get_untracked() != asked.background {
        beui::native::enter(document, || shown.set(asked.background));
    }
}

/// What a window has to see of a frame that `shows` so.
fn readiness(shows: be_wasm_root_api::Shows) -> Readiness {
    match shows {
        be_wasm_root_api::Shows::Nothing => Readiness::Nothing,
        be_wasm_root_api::Shows::Loading => Readiness::Loading,
        // The menu is there to press.
        be_wasm_root_api::Shows::Stuck | be_wasm_root_api::Shows::Opened => Readiness::Ready,
    }
}

/// Tells the host's own window what it has to see, as `ready`.
fn set_shows<T: Copy + PartialEq + 'static>(
    ready: Signal<T>,
    shows: T,
    document: &mut beui::native::Document,
) {
    if ready.get_untracked() != shows {
        beui::native::enter(document, || ready.set(shows));
    }
}

/// What `runs` hands on at once.
enum Run {
    /// Input, as `Root::input` takes it.
    Input {
        scale: f32,
        events: Vec<u8>,
    },
    Files(be_wasm_root_api::input::FileDrag),
    Act(be_sdk_api::accessibility::ActionRequest),
}

/// The windows' `input` in order, each run of one window's input as one, each input with the
/// frame clock's time it was sampled at, counted from `origin` as the frames' are. A sample's
/// time is the platform's real instant, so while drive's clock is stopped it can be later than
/// the frame's. The main window is the one the layer list names as none.
fn runs(input: Vec<Taken>, origin: Instant) -> impl Iterator<Item = (Option<u64>, Run)> {
    let mut input = input.into_iter().peekable();
    std::iter::from_fn(move || {
        let raw = |window: WindowId| (!window.is_main()).then(|| window.raw());
        let timed = |input, time: Option<Instant>| Timed {
            input,
            time: time.map(|at| nanos(at.saturating_duration_since(origin))),
        };
        Some(match input.next()? {
            Taken::Files(window, drag) => (raw(window), Run::Files(drag)),
            Taken::Act(window, request) => (raw(window), Run::Act(request)),
            Taken::Input(window, first, scale, time) => {
                let mut events = vec![timed(first, time)];
                while let Some(Taken::Input(_, next, _, time)) = input.next_if(|next| {
                    matches!(next, Taken::Input(to, _, at, _) if *to == window && *at == scale)
                }) {
                    events.push(timed(next, time));
                }
                let events = be_lib_ui_types::input::encode(&events);
                (raw(window), Run::Input { scale, events })
            }
        })
    })
}

/// Hands `root` its windows' `input` (`runs`).
fn hand(root: &mut Root, input: Vec<Taken>, origin: Instant) -> Result<(), String> {
    for (window, run) in runs(input, origin) {
        match run {
            Run::Input { scale, events } => root.input(window, scale, events)?,
            Run::Files(drag) => root.drag_files(window, drag)?,
            Run::Act(request) => root.act(window, be_sdk_api::ops::encode(&request))?,
        }
    }
    Ok(())
}

/// Moves `root`'s clocks as its host's: the frame clock, which the instances it granted timers
/// sleep on, to where it is `held`, so their sleeps fire only as it moves; and their wall clock,
/// which commits are stamped with, to the host's while a test pins it.
fn set_clocks(root: &mut Root, held: Option<Instant>) {
    root.hold_clock(held);
    #[cfg(not(target_arch = "wasm32"))]
    root.pin_wall_clock(pinned_wall_clock());
}

/// The wall clock, while a test pins it.
#[cfg(not(target_arch = "wasm32"))]
fn pinned_wall_clock() -> Option<Duration> {
    beui::reactive::wall_clock_is_pinned().then(beui::reactive::wall_clock)
}

/// The cursor the program window `window` asks for, which a layer list names by it.
fn program_cursor(window: u64) -> (CursorIcon, Option<beui::CursorImage>) {
    Host::cursor(HostWindowId(window))
}

impl RootShell {
    pub(crate) fn new(app: String, core: Platform, stopped: Rc<RefCell<Option<String>>>) -> Self {
        let background = core.host_state.kept(Kept::Background);
        let background = background.and_then(|kept| kept.try_into().ok());
        let (document, surfaces) = Surfaces::document(core.desktop, background);
        Self {
            background_kept: background,
            #[cfg(not(target_arch = "wasm32"))]
            draws_effects: std::cell::OnceCell::new(),
            app,
            #[cfg(not(target_arch = "wasm32"))]
            sim: None,
            #[cfg(not(target_arch = "wasm32"))]
            background: false,
            #[cfg(not(target_arch = "wasm32"))]
            reports: None,
            push: PushRelay::default(),
            core,
            document,
            surfaces,
            window_reports: Vec::new(),
            layers: be_lib_layers::WindowLayers::default(),
            input: Vec::new(),
            root: None,
            #[cfg(not(target_arch = "wasm32"))]
            over: None,
            #[cfg(not(target_arch = "wasm32"))]
            display: Default::default(),
            time_origin: None,
            origin: None,
            next: None,
            #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
            closes_by: None,
            owes: Vec::new(),
            clock_held: None,
            #[cfg(not(target_arch = "wasm32"))]
            between: None,
            #[cfg(not(target_arch = "wasm32"))]
            root_work: Duration::ZERO,
            #[cfg(not(target_arch = "wasm32"))]
            stepped_between: beui::native::FrameTimes::default(),
            held: None,
            clock: FrameClock::default(),
            pass: 0,
            stopped,
            requests: Requests::default(),
            fullscreen: false,
            pastes: Vec::new(),
            painting: false,
            hit_at: None,
            hitting: None,
            hit: None,
            roots_started: 0,
            file_dialogs: Default::default(),
            dropped: std::collections::HashMap::new(),
            last_dropped: 0,
            dropped_read: Default::default(),
            push_set: Default::default(),
            #[cfg(target_os = "android")]
            shows: false,
            passes: beui::native::FrameTimes::default(),
            rounds: 0,
            app_steps: Default::default(),
            report: crate::report::Report::new(Instant::now()),
            threads: Default::default(),
            waker: None,
            notices: None,
            pasted: Rc::default(),
            memory: None,
            tree: be_sdk_app_host::accessibility::Graft::new(
                beui::native::accessibility::next_document_id(),
            ),
            #[cfg(not(target_arch = "wasm32"))]
            window_trees: std::collections::BTreeMap::new(),
            every_sample_in: Vec::new(),
            platform: platform::Shown::default(),
            active: false,
            hurried: false,
            saves_held: false,
            pastes_held: false,
            in_step: None,
            asks_in_step: false,
            #[cfg(target_arch = "wasm32")]
            unsaved: false,
            #[cfg(target_arch = "wasm32")]
            settled: false,
            arguments: Default::default(),
            opened_links: Vec::new(),
        }
    }

    /// Asks the person for each file the root asked for an editor (`host.pick-file`,
    /// `host.save-file`), as be-host's own editors' are asked (`host::pick_file`,
    /// `host::save_file`), and answers the root those the person answered. Each is for the app
    /// the host runs in the root's instance it names (`FileAsk::app`), which the platforms'
    /// dialogs here take no title from yet; one for an instance the host runs no app in, or
    /// whose request does not decode, is refused.
    fn relay_file_dialogs(&mut self) {
        let Some(root) = self.root.as_mut() else {
            return;
        };
        for (id, answer) in self.file_dialogs.answered(self.roots_started) {
            match answer {
                file_dialogs::Answered::Save(saved) => root.answer_save(id, saved),
                // The file picked is kept as a dropped one is, where it is, which the root reads
                // by range.
                file_dialogs::Answered::Pick(picked) => {
                    let picked = picked.and_then(|picked| {
                        picked
                            .map(|file| match crate::dropped::size(&file.source) {
                                size @ Some(_) => Ok(keep_file(
                                    &mut self.dropped,
                                    &mut self.last_dropped,
                                    file,
                                    size,
                                )),
                                None => Err(format!("{} could not be read", file.name)),
                            })
                            .transpose()
                    });
                    root.answer_pick(id, picked);
                }
            }
        }
        self.file_dialogs.ask(
            self.roots_started,
            root.take_file_asks(),
            |filter, deliver| be_host_base::host::pick_file(filter, deliver),
            |file, deliver| be_host_base::host::save_file(file, deliver),
        );
    }

    /// Reads the ranges of dropped files the root asked for (`host.read-dropped`) off the frame's
    /// thread and answers the root that asked once read, and forgets those it let go of.
    fn relay_dropped_reads(&mut self) {
        let Some(root) = self.root.as_mut() else {
            return;
        };
        for file in root.take_dropped_let_go() {
            if let Some(file) = self.dropped.remove(&file) {
                crate::dropped::let_go(file.source);
            }
        }
        let started = self.roots_started;
        let read = std::mem::take(
            &mut *self
                .dropped_read
                .lock()
                .unwrap_or_else(|held| held.into_inner()),
        );
        for (asked_of, id, read) in read {
            if asked_of == started {
                root.answer_dropped_read(id, read);
            }
        }
        for ask in root.take_dropped_reads() {
            let dropped_read = std::sync::Arc::clone(&self.dropped_read);
            let deliver = move |read| {
                dropped_read
                    .lock()
                    .unwrap_or_else(|held| held.into_inner())
                    .push((started, ask.id, read));
                be_host_base::host::wake();
            };
            match self.dropped.get(&ask.file) {
                Some(file) => {
                    crate::dropped::read(file.source.clone(), ask.offset, ask.length, deliver)
                }
                None => deliver(Err("the dropped file was let go of".to_owned())),
            }
        }
    }

    /// Turns the device's notifications on or off as the root asked for its stack's instance's
    /// editors (`host.set-push-device`), with the handler the platform installed
    /// (`push_device::set`: none natively on Linux, which answers that it cannot), and answers
    /// the root that asked once done. Whether they are on the root hears as the platform tells it
    /// (`Lifecycle::PushDevice`).
    fn relay_push_device(&mut self) {
        let Some(root) = self.root.as_mut() else {
            return;
        };
        let started = self.roots_started;
        for (asked_of, id, set) in self.push_set.take() {
            if asked_of == started {
                root.answer_push_device(id, set);
            }
        }
        for (id, on) in root.take_push_device_asks() {
            let push_set = Rc::clone(&self.push_set);
            be_host_base::push_device::set(
                on,
                Box::new(move |set| {
                    push_set.borrow_mut().push((started, id, set));
                    be_host_base::host::wake();
                }),
            );
        }
    }

    /// Tells the root what happened to the app (`host.lifecycle`): none while no root runs.
    fn tell_lifecycle(&mut self, change: be_wasm_host_types::Lifecycle) {
        if let Some(root) = self.root.as_mut() {
            let _ = root.tell_lifecycle(change);
        }
    }

    /// The app went to the background, where the system may end it with no other frame: the root and
    /// its apps saved what they hold as this returns, or `LEAVING` passed.
    #[cfg(not(target_arch = "wasm32"))]
    fn leave(&mut self) {
        // What came since the last frame.
        if let Some(origin) = self.time_origin {
            self.deliver_input(origin);
        }
        if let Some(Err(why)) = self.root.as_mut().map(|root| root.leave(LEAVING)) {
            self.stopped(&why);
        }
        // What it answered meanwhile: a push it opened then counts as shown.
        if let Some(root) = &mut self.root {
            self.push.serve(root);
        }
    }

    /// Starts the root before its window opens, as be-host started a restored workspace's apps
    /// (projects/be3/decisions/host_startup_overlaps_app_loading.md), and steps it once: it spawns
    /// its instances, which load and link on their own threads while the window and its device are
    /// set up, and draw once the window's setup connects them.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn start_before_window(&mut self) {
        #[cfg(target_os = "android")]
        crate::android_activity::waits_for("the root to load");
        self.start_root();
        let prepared = self.root.as_mut().map(Root::prepare);
        if let Some(Err(why)) = prepared {
            self.stopped(&format!("it did not start: {why}"));
        }
        #[cfg(target_os = "android")]
        crate::android_activity::waits_for("the window's surface and its GPU");
    }

    /// Has the root `app` show the root's windows, in the host's one window (`space`): before the
    /// root starts.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn show_in(&mut self, app: &str) {
        self.over = Some(space::Over::new(app.to_owned()));
    }

    /// Starts the root on a display its window's setup
    /// connects (`connect_root`).
    #[cfg(not(target_arch = "wasm32"))]
    fn start_root(&mut self) {
        let device = self.device();
        let heard_by = self.reports.as_ref().and_then(reports::Reports::recorder);
        match window::start(
            &self.app,
            self.core.data_dir.join(be_host_root::GRANTED_FILES),
            device.clone(),
            self.arguments.clone(),
            self.warm_apps(),
            self.core.host_state.kept(Kept::Root).unwrap_or_default(),
            self.sim.as_ref(),
            self.background,
            heard_by,
        ) {
            Ok((mut root, display)) => {
                if let Some(reports) = &self.reports {
                    reports.tell(&mut root);
                }
                self.root = Some(root);
                self.report.draws_on(display.clone());
                self.display = display;
                self.roots_started += 1;
                self.core.tell_again();
            }
            Err(why) => self.stopped(&format!("it did not start: {why}")),
        }
        if let Some(reports) = &mut self.reports {
            if !self.background {
                reports.root_starts(&device);
            }
            reports.start(device.clone(), self.sim.as_ref());
        }
        if let Some(over) = &mut self.over
            && let Err(why) = over.start(device, self.sim.as_ref())
        {
            let why = format!(
                "{}, which shows its windows, did not start: {why}",
                over.app
            );
            self.stopped(&why);
        }
    }

    /// Connects the root it started to the window `setup` sets up: the device it and its apps
    /// draw on, and its wakes.
    #[cfg(not(target_arch = "wasm32"))]
    fn connect_root(&mut self, setup: &be_lib_window_system::app::Setup) {
        let simulated = self.sim.is_some();
        // The root's offscreen windows are drawn on the window's device too, and its windows open
        // on the platform's displays.
        self.surfaces.connect(setup, &self.display);
        self.draws_effects.take();
        if let Some(root) = &mut self.root {
            window::connect(root, &self.display, setup, simulated);
        }
        if let Some(over) = &mut self.over {
            over.connect(setup, &self.display, simulated);
        }
        if let Some(reports) = &mut self.reports {
            reports.connect(setup, &self.display, simulated);
        }
    }

    /// The root stopped, or never started, for `why`: it draws nothing again, and be-host exits
    /// saying so once the window closes, which it asks for at the end of the frame.
    fn stopped(&mut self, why: &str) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(reports) = &mut self.reports {
            reports.stopped(&self.app, why);
        }
        let why = format!("the root {} stopped: {why}", self.app);
        eprintln!("be-host: {why}");
        self.stopped.borrow_mut().get_or_insert(why);
        #[cfg(target_arch = "wasm32")]
        {
            self.surfaces.clear(self.root.as_ref());
        }
        self.root = None;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(over) = &mut self.over {
            over.space = None;
        }
        self.let_go_of_root();
    }

    /// Lets go of what the host kept for the root it ran (`root`, which is gone): what it asked
    /// of the window and the shell it named.
    fn let_go_of_root(&mut self) {
        self.push.stopped();
        self.next = None;
        self.owes.clear();
        self.requests = Requests::default();
    }

    /// Hands the root its windows' input since it was last handed it (`hand`). As the session is
    /// locked it waits for the root's lock screen.
    fn deliver_input(&mut self, origin: Instant) {
        if self.platform.holds_back(&self.core) {
            return;
        }
        let input = std::mem::take(&mut self.input);
        let Some(root) = &mut self.root else {
            return;
        };
        if let Err(why) = hand(root, input, origin) {
            return self.stopped(&why);
        }
        #[cfg(target_arch = "wasm32")]
        self.surfaces.handed(root);
    }

    /// The device the host runs on, as the root is told of it (`host.device`).
    fn device(&self) -> be_wasm_root_api::Device {
        let class = crate::device_class();
        be_wasm_root_api::Device {
            class,
            name: crate::device_name(class).to_owned(),
            desktop: self.core.desktop,
            #[cfg(target_arch = "wasm32")]
            origin: web_sys::window().and_then(|window| window.location().origin().ok()),
            #[cfg(not(target_arch = "wasm32"))]
            origin: None,
        }
    }

    /// The apps the root starts ahead of their first use (`host.warm-apps`): those it said were
    /// in use when it last ran (`frame-done.apps-in-use`), which a restored workspace most
    /// likely opens again.
    fn warm_apps(&self) -> Vec<String> {
        self.core.host_state.warm_apps().unwrap_or_else(|error| {
            eprintln!("the apps to start warm do not read, and are learnt again: {error}");
            Vec::new()
        })
    }

    /// The time zone's offset from UTC in seconds, which the root is told: the system's, or UTC's
    /// under `sim`.
    fn utc_offset(&self) -> i32 {
        #[cfg(not(target_arch = "wasm32"))]
        if self.sim.is_some() {
            return 0;
        }
        be_host_base::platform::utc_offset()
    }

    /// Asks the root `ask` of this device's pushes, as the platform asks (`host.push-asks`):
    /// answered by the id this answers with (`take_push_answers`), once the root runs and
    /// answered.
    pub fn ask_push(&mut self, ask: be_wasm_root_api::PushAskKind) -> u64 {
        let id = self.push.ask(ask);
        if let Some(waker) = &self.waker {
            waker.wake();
        }
        id
    }

    /// How the root answered the platform's push asks since this was last asked, by their ids.
    pub fn take_push_answers(&mut self) -> Vec<(u64, be_wasm_root_api::PushAnswer)> {
        self.push.take_answers()
    }

    /// What the root told the platform to do of its pushes since this was last asked
    /// (`host.sync-push`).
    #[cfg(target_arch = "wasm32")]
    pub fn take_push_syncs(&mut self) -> Vec<be_wasm_root_api::PushSync> {
        self.push.take_syncs()
    }

    /// Runs it under `sim` (`Sim`): before the window starts it (`setup`).
    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
    pub(crate) fn simulated(&mut self, sim: Sim) {
        self.sim = Some(sim);
    }

    /// Has it show the strip and the reports `keeper` keeps, if any does: before the root starts.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn keeps(
        &mut self,
        keeper: Option<std::sync::Arc<dyn be_host_root::keeper::Keeper>>,
    ) {
        self.reports = keeper.map(reports::Reports::new);
    }

    /// Whether the list of reports has the window.
    #[cfg(not(target_arch = "wasm32"))]
    fn covered(&self) -> bool {
        self.reports.as_ref().is_some_and(reports::Reports::covers)
    }

    /// What the window is asked: what the root asks of it, but for what is be-reports'.
    fn asks_window(&self) -> Requests {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(reports) = &self.reports
            && let Some(asked) = reports.requests(self.requests)
        {
            return asked;
        }
        self.requests
    }

    /// The input of the host's window, which the root shown in it takes.
    fn window_input(&mut self) -> &mut Vec<Taken> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(over) = &mut self.over {
            return &mut over.input;
        }
        &mut self.input
    }

    /// Asks the root for a frame for `time` and shows its layer list.
    fn frame(&mut self, context: &beui::native::Context, time: Duration, area: beui::Rect) {
        // On the page the root loads asynchronously, and is asked for frames once it has.
        // A root that loaded after the host stopped it (`stopped`) is let go.
        #[cfg(target_arch = "wasm32")]
        if self.root.is_none() && self.stopped.borrow().is_none() {
            match self.surfaces.loaded() {
                Some(Ok(root)) => {
                    self.root = Some(root);
                    self.roots_started += 1;
                    self.core.tell_again();
                }
                Some(Err(why)) => return self.stopped(&format!("it did not start: {why}")),
                None => {}
            }
        }
        #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
        if self.core.stopping && self.stopped_by_the_system(context, time) {
            context.windows().close();
            return;
        }
        let Some(root) = &mut self.root else {
            return;
        };
        // Whether the window has a share sheet, which the root asks before its first frame.
        root.set_share_sheet(context.requests().has_share_sheet());
        for link in self.opened_links.drain(..) {
            root.open_link(be_wasm_root_api::host::Password::from(link));
        }
        // Held where it stands while drive's clock is stopped. Under `sim` always: its frame clock
        // is a test's, which a running clock moves on by a frame each frame, never the system's.
        #[cfg(not(target_arch = "wasm32"))]
        let simulated = self.sim.is_some();
        #[cfg(target_arch = "wasm32")]
        let simulated = false;
        self.clock_held = (context.clock().stopped() || simulated).then(|| context.clock().now());
        self.held = context.drive().held();
        set_clocks(root, self.clock_held);
        let driver = context.drive().waits();
        #[cfg(not(target_arch = "wasm32"))]
        root.hear_apps_out(driver);
        let asks = driver;
        #[cfg(target_arch = "wasm32")]
        let asks = asks || !self.settled;
        let asked = std::mem::replace(&mut self.asks_in_step, asks);
        if asks {
            if !asked {
                // What it said before is not how it stands now.
                self.in_step = None;
            }
            if let Err(why) = root.watch_in_step() {
                return self.stopped(&why);
            }
        } else if asked {
            root.let_go_in_step();
        }
        let origin = *self.origin.get_or_insert_with(Instant::now);
        let since = |at: Instant| at.saturating_duration_since(origin);
        self.clock.begin_frame(
            context.pacing().next_present().map(since),
            context.pacing().refresh_interval(),
            context.pacing().last_prepared().map(since),
        );
        self.pass += 1;
        if let Err(why) = self.ask_shown() {
            return self.stopped(&why);
        }
        let Some(root) = &mut self.root else {
            return;
        };
        let deadline = origin
            + self
                .clock
                .deadline(self.pass, context.clock().stopped(), since(Instant::now()));
        show_notices(root, &mut self.notices);
        show_statistics(root, &mut self.memory);
        show_memory_pressure(root);
        for (id, item) in self.pasted.take() {
            root.answer_paste(id, item.as_ref().map(be_sdk_api::ops::encode));
        }
        // Under `sim` the test's server is polled up to the frame's time before the root runs.
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(sim) = &mut self.sim {
            (sim.advance)(time);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.over.is_some() && !context.clock().stopped() {
            let started = since(Instant::now());
            if let Some(window) = self.step_compositor(context, time, area, deadline) {
                if !self.edits(context, &window) {
                    return;
                }
                self.show_window(context, window);
            }
            self.publish_trees(context, area);
            if self.sim.is_none() {
                self.clock.settled(started, since(Instant::now()), false);
            }
        } else {
            let mut request = self.request(context, time, area);
            let started = since(Instant::now());
            let worked = be_wasm_host::thread_time();
            let mut passes = 0;
            let mut until = deadline;
            let mut longest_work = Duration::ZERO;
            let mut made_room = false;
            let window = loop {
                let pass_started = Instant::now();
                let Some(root) = &mut self.root else {
                    return;
                };
                // With the clock stopped, what the root's apps still do with what they were sent
                // (their answer to a key, or to what the last pass served them) is in before each
                // pass, so which pass takes it in does not depend on how fast their threads run.
                // Natively only: the page never waits. Under `sim` the rounds run until none is
                // left, whatever the clock.
                if let Some(sim) = &self.sim {
                    if let Err(why) = sim.run_rounds() {
                        return self.stopped(&why);
                    }
                } else if request.clock_stopped {
                    root.finish_app_steps(be_sdk_app_host::pacing::STOPPED_CLOCK_FRAME_BUDGET);
                }
                let done = match root.frame(request.clone(), until) {
                    Ok(done) => done,
                    Err(why) => return self.stopped(&why),
                };
                // Its windows' reports are told once, in the frame's first pass.
                request.reports.clear();
                // What waits for the root once its frame is done (the completion of a deadline
                // it dropped when its apps answered first), which serving did not send.
                let left = root.host_sent();
                let waited = root.waited();
                self.report.went_without(done.went_without);
                let Some(window) = self.served(context, time, done) else {
                    return;
                };
                if !self.edits(context, &window) {
                    return;
                }
                passes += 1;
                let took = pass_started.elapsed();
                self.passes.add(took);
                self.report.passed(took, waited);
                longest_work = longest_work.max(took.saturating_sub(waited));
                // What the host sent the root in serving this pass (a call's answer, frames
                // relayed to an app) is stepped through it again in this host frame, so it reaches
                // its app now rather than a frame later, and the app's own answer to it can follow
                // in the next frame instead of the one after. Never waiting on an app: the pass
                // takes only what already arrived (its deadline has passed), and passes stop at
                // ROOT_PASSES, or when another as long as the longest so far, less its wait on
                // apps, would end past the frame's deadline. Only the last pass's layer list and
                // input method area are shown. Each pass draws the root's own surface: a pass
                // cannot know it is the last until it has run, and its surface is drawn only where
                // that pass changed it (be-sdk-beui-root's `OwnRenderer`), so one left undrawn
                // would show an earlier pass's pixels under the last pass's layer list. Not while
                // drive has apps present late (`drive present late`): a pass is a frame of the
                // root's, which takes in what its apps presented, so a re-pass would show in this
                // host frame the present that frame is to hold for the next. With the clock
                // stopped, what the root's instances do with what the pass sent them counts too:
                // one may serve the others as the host does (`between-passes`), so its answer to
                // an app's call is stepped through the root in this frame, as the host's own is.
                let served = !request.presents_late
                    && self.root.as_mut().is_some_and(|root| {
                        root.host_sent() > left
                            || (request.clock_stopped && {
                                // Once they finished their steps, so whether they owe the root
                                // does not depend on how fast their threads ran.
                                if self.sim.is_none() {
                                    root.finish_app_steps(
                                        be_sdk_app_host::pacing::STOPPED_CLOCK_FRAME_BUDGET,
                                    );
                                }
                                root.instances_owe()
                            })
                    });
                let again = self.passes_again(served, passes, longest_work, deadline);
                // What the root edits now opened the on-screen keyboard or closed it: this frame
                // shows its windows in the room that leaves, so it is drawn again in it, apps
                // and all, as if the frame had begun with it. Once: a field that lets go of the
                // keyboard for the room it leaves is followed by the next frame.
                let windows = self.shown_windows(context, area);
                let changed = windows != request.windows;
                let moved = changed && !made_room;
                if moved {
                    made_room = true;
                    passes = 0;
                    request.windows = windows;
                } else if changed {
                    context.request_repaint();
                }
                if !again && !moved {
                    break window;
                }
                until = match moved {
                    true => deadline,
                    false => Instant::now(),
                };
            };
            self.root_work = (self.root_work * 3 + longest_work) / 4;
            self.report.root_ran(
                be_wasm_host::thread_time().saturating_sub(worked),
                be_wasm_host::thread_core(),
            );
            self.show_window(context, window);
            self.publish_trees(context, area);
            // The root's frame is the wait on its apps; what follows until the window's frame is
            // prepared is the host's own, which the clock measures to place the next deadline.
            let ended = since(Instant::now());
            if self.sim.is_none() {
                self.clock.settled(
                    started,
                    ended,
                    ended > deadline.saturating_duration_since(origin),
                );
            }
        }
        // On the page the root is stepped as far as it goes and answers once its children did,
        // which may be after this frame: what it answered then is shown from the next, which
        // its answer wakes the host for. A frame it is still drawing is left to finish.
        // What serving its answer sent the root is stepped through it again in this host frame,
        // as natively (`another_root_pass`): from the frame that shows an answer, whether it
        // answered inline or after the frame that asked, while the page's frame has time left.
        // A pass that does not answer at once answers later, and wakes the host as the first
        // does.
        #[cfg(target_arch = "wasm32")]
        {
            let request = self.request(context, time, area);
            let mut passes = 0;
            let mut until = deadline;
            let mut longest_work = Duration::ZERO;
            // What the last pass answered of the window, shown once the passes end: as natively,
            // the window's tree is published once a frame.
            let mut shown = None;
            let drawing = loop {
                let pass_started = Instant::now();
                let Some(root) = &self.root else {
                    return;
                };
                let Some(done) =
                    self.surfaces
                        .frame(root, request.clone(), until, self.waker.clone())
                else {
                    break true;
                };
                let done = match done {
                    Ok(done) => done,
                    Err(why) => return self.stopped(&why),
                };
                let left = root.host_sent();
                self.report.went_without(done.went_without);
                let Some(window) = self.served(context, time, done) else {
                    return;
                };
                shown = Some(window);
                passes += 1;
                let took = pass_started.elapsed();
                self.report.passed(took, Duration::ZERO);
                longest_work = longest_work.max(took);
                // Not while drive has apps present late, as natively.
                let served = !request.presents_late
                    && self
                        .root
                        .as_ref()
                        .is_some_and(|root| root.host_sent() > left);
                if !another_root_pass(served, passes, (Instant::now(), longest_work), deadline) {
                    break false;
                }
                until = Instant::now();
            };
            if let Some(window) = shown {
                if !self.edits(context, &window) {
                    return;
                }
                self.show_window(context, window);
            }
            // While a frame is still being drawn, the window's tree holds the root's as its last
            // frame described it: beui drops a document no frame publishes, and the next answer
            // would resend the whole tree.
            let acts = publish_tree(&mut self.tree, context, area, whole(area));
            if drawing {
                // Handed over with the frame after the one still being drawn, whose answer wakes
                // the host: no frame is asked for meanwhile.
                self.input
                    .extend(acts.into_iter().map(|act| Taken::Act(WindowId::MAIN, act)));
                // The frame its last answer wanted is this one, still being drawn: its answer
                // wakes the host, so the host asks for no other meanwhile, or it would draw
                // every frame while the root waits on its children.
                self.next = None;
            } else {
                take_acts(&mut self.input, WindowId::MAIN, context, acts);
            }
            if !self.settled && self.root.is_some() {
                let (rest, behind) = self.busy_parts();
                self.settled = rest.is_empty() && behind.is_empty();
                if self.settled {
                    page::settled();
                }
            }
        }
    }

    /// Takes in the steps its apps finished and what the guests did to the disk since the last
    /// frame, for drive's `frames` and the performance report.
    fn note_steps(&mut self, context: &beui::native::Context) {
        self.report
            .refreshes_every(context.pacing().refresh_interval());
        #[cfg(not(target_arch = "wasm32"))]
        self.report.disk(be_wasm_host::take_disk());
        let Self {
            root: Some(root),
            report,
            threads,
            app_steps,
            ..
        } = self
        else {
            return;
        };
        root.each_app_steps(|app, steps| {
            report.stepped(app, &steps);
            threads.stepped(&steps);
            let times = beui::native::FrameTimes {
                count: steps.count,
                longest: steps.longest,
                painted: steps.painted,
            };
            match app_steps.get_mut(app) {
                Some(held) => held.merge(times),
                None => {
                    app_steps.insert(app.to_owned(), times);
                }
            }
        });
    }

    /// Asks the root the window shows what it painted and what a press reaches, as drive does.
    fn ask_shown(&mut self) -> Result<(), String> {
        let hit = self.hit_at.take();
        self.hitting = hit.or(self.hitting);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(space) = self.over.as_ref().and_then(|over| over.space.as_ref()) {
            if self.painting {
                space.ask_paintings();
            }
            if let Some(at) = hit {
                space.ask_hit(at.x, at.y);
            }
            return Ok(());
        }
        let Some(root) = &mut self.root else {
            return Ok(());
        };
        if self.painting {
            root.ask_paintings()?;
        }
        hit.map_or(Ok(()), |at| root.ask_hit(None, at.x, at.y))
    }

    /// The host's own window, as a frame is drawn in it.
    fn host_window(
        &self,
        context: &beui::native::Context,
        area: beui::Rect,
    ) -> Vec<be_wasm_root_api::ShownWindow> {
        vec![be_wasm_root_api::ShownWindow {
            window: None,
            size: be_wasm_root_api::WindowSize {
                width: area.width(),
                height: area.height(),
                pixels_per_point: context.pixels_per_point(),
            },
            safe_area: safe_area(beui::Sides {
                top: (context.windows().safe_area().top - area.min.y).max(0.0),
                ..context.windows().safe_area()
            }),
        }]
    }

    /// Whether this frame steps the root again after `passes` passes (`another_root_pass`). Under
    /// `sim`, how long a pass took on the wall clock decides nothing.
    #[cfg(not(target_arch = "wasm32"))]
    fn passes_again(
        &self,
        served: bool,
        passes: usize,
        longest_work: Duration,
        deadline: Instant,
    ) -> bool {
        match self.sim {
            Some(_) => served && passes < ROOT_PASSES,
            None => another_root_pass(served, passes, (Instant::now(), longest_work), deadline),
        }
    }

    /// The windows the root's frame is drawn in while it is shown in the host's, the host's own
    /// first, each with the room the on-screen keyboard leaves of it.
    #[cfg(not(target_arch = "wasm32"))]
    fn shown_windows(
        &self,
        context: &beui::native::Context,
        area: beui::Rect,
    ) -> Vec<be_wasm_root_api::ShownWindow> {
        let main = self.host_window(context, area).remove(0);
        let mut windows = self.surfaces.windows(main);
        for shown in &mut windows {
            let whole = match shown.window {
                None => area,
                Some(_) => beui::Rect::from_min_size(
                    beui::Pos2::ZERO,
                    beui::vec2(shown.size.width, shown.size.height),
                ),
            };
            // The keyboard is in the document's windows, whose ids are not the root's.
            let Some(window) = self.surfaces.alone_in(shown.window) else {
                continue;
            };
            // It shows in what the platform keeps clear of the host's window.
            let clear = match shown.window {
                None => {
                    let window = beui::Rect::from_min_max(beui::Pos2::ZERO, area.max);
                    context.windows().safe_area().inside(window).intersect(area)
                }
                Some(_) => whole,
            };
            let room = context
                .software_keyboard()
                .room(&self.document, window, clear);
            if room != clear {
                shown.size.height = room.bottom() - whole.top();
                shown.safe_area.bottom = 0.0;
            }
        }
        windows
    }

    /// Whether it draws effects in its layers, once it knows its GPU. On the page each layer is a
    /// canvas of its own, with nothing to draw an effect over.
    fn effects(&self) -> HostEffects {
        #[cfg(target_arch = "wasm32")]
        return HostEffects::None;
        #[cfg(not(target_arch = "wasm32"))]
        self.draws_effects.get().copied().unwrap_or_else(|| {
            let Some((device, _)) = self.display.device() else {
                return HostEffects::None;
            };
            let effects = be_lib_glass::drawn_on(&device);
            *self.draws_effects.get_or_init(|| effects)
        })
    }

    /// A frame at `time` in `windows`, the host's own first.
    fn request_in(
        &self,
        context: &beui::native::Context,
        time: Duration,
        windows: Vec<be_wasm_root_api::ShownWindow>,
    ) -> FrameRequest {
        FrameRequest {
            time: nanos(time),
            wall_clock: nanos(beui::reactive::wall_clock()),
            utc_offset: self.utc_offset(),
            preferences: be_sdk_api::ops::encode(&crate::frame::preference_sources(
                context,
                self.effects(),
            )),
            windows,
            reports: Vec::new(),
            // What drive asks of the apps the root runs, as of be-host's own (`drive hold`,
            // `drive present late`).
            held: context.drive().held(),
            presents_late: context.drive().presents_late(),
            clock_stopped: context.clock().stopped(),
            // Program windows and displays are only natively.
            host_popups: Vec::new(),
            displays: Vec::new(),
        }
    }

    /// The root's next frame, at `time`.
    pub(crate) fn request(
        &mut self,
        context: &beui::native::Context,
        time: Duration,
        area: beui::Rect,
    ) -> FrameRequest {
        let mut request = self.request_in(context, time, self.host_window(context, area));
        // Natively in each window it opened too, with the popups of the program windows it placed,
        // which it shows over every window.
        #[cfg(not(target_arch = "wasm32"))]
        match self.over {
            Some(_) => self.windows_in_space(&mut request),
            None => {
                self.window_reports
                    .extend(self.surfaces.take_reports(&mut self.document));
                request.windows = self.shown_windows(context, area);
                request.host_popups = self.surfaces.host_popups();
                request.displays = self.surfaces.displays();
            }
        }
        request.reports = WindowReport::encode_all(&std::mem::take(&mut self.window_reports));
        request
    }

    /// Grafts the root's trees where each of its windows shows, and takes the actions on them.
    /// While its frame is held back there are none: a tree says what the session shows.
    #[cfg(not(target_arch = "wasm32"))]
    fn publish_trees(&mut self, context: &beui::native::Context, area: beui::Rect) {
        if self.platform.holds_back(&self.core) {
            return;
        }
        let covered = self.covered();
        let own = std::iter::once((&WindowId::MAIN, &mut self.tree));
        for (window, tree) in own.chain(&mut self.window_trees) {
            // Nor of what the list of reports covers.
            if covered && self.surfaces.showing(*window).is_main() {
                continue;
            }
            let shown = match &self.over {
                Some(over) => over.shown(*window).map(|(shown, transform)| {
                    let by = beui::vec2(0.0, area.min.y);
                    let y = transform.y + by.y;
                    (shown.translate(by), Affine { y, ..transform })
                }),
                None if window.is_main() => Some((area, whole(area))),
                None => self
                    .surfaces
                    .shown(*window)
                    .map(|shown| (shown, whole(shown))),
            };
            let Some((shown, transform)) = shown else {
                continue;
            };
            let acts = publish_tree(tree, context, shown, transform);
            take_acts(&mut self.input, *window, context, acts);
        }
    }

    /// Serves what the root's frame `done` asked of the host, and answers what it asks of the
    /// window (`show_window`), or None once the root stopped.
    pub(crate) fn served(
        &mut self,
        context: &beui::native::Context,
        time: Duration,
        done: be_wasm_root_api::FrameDone,
    ) -> Option<RootWindow> {
        self.root.as_ref()?;
        // What the root asked of the windows it opens.
        let requests = match WindowRequest::decode_all(&done.window_requests) {
            Ok(requests) => requests,
            Err(why) => {
                self.stopped(&why);
                return None;
            }
        };
        #[cfg(not(target_arch = "wasm32"))]
        match &mut self.over {
            Some(over) => over.asked(requests),
            None => self.surfaces.request(requests, &mut self.document),
        }
        // The page shows one window: each the root asks open is closed again at once.
        #[cfg(target_arch = "wasm32")]
        self.window_reports.extend(
            requests
                .iter()
                .filter(|request| matches!(request, WindowRequest::Open { .. }))
                .map(|request| WindowReport::Closed(request.window())),
        );
        // What the root's router delivered to the program windows it placed.
        if self.core.desktop {
            let clock = self.time_origin.unwrap_or_else(|| context.clock().now());
            for delivered in &done.host_input {
                let events = match be_lib_ui_types::input::decode(&delivered.events) {
                    Ok(events) => events,
                    Err(why) => {
                        self.stopped(&format!("its input for a window cannot be read: {why}"));
                        return None;
                    }
                };
                let input = events
                    .into_iter()
                    .map(|timed| {
                        let at = timed.time.map_or_else(
                            || context.clock().now(),
                            |at| clock + Duration::from_nanos(at),
                        );
                        (timed.input, at)
                    })
                    .collect();
                Host::deliver(
                    HostWindowId(delivered.surface),
                    input,
                    delivered.over.map(HostWindowId),
                );
                if let Some(drag) = &delivered.files {
                    let drags = given(&mut self.dropped, drag);
                    Host::drag_files(HostWindowId(delivered.surface), drags);
                }
            }
        }
        // What the frame asks of each window. The platform shows the cursor and pointer lock of the
        // window the pointer is over, and the input method and pastes of the window last pressed
        // in; every window's tree is grafted where it shows.
        #[cfg(not(target_arch = "wasm32"))]
        let (pointer, focus) = match &self.over {
            // Each window's cursor is its picture's.
            Some(over) => (WindowId::MAIN, over.focused()),
            None => (self.surfaces.hovered(), self.surfaces.focused()),
        };
        #[cfg(target_arch = "wasm32")]
        let (pointer, focus) = (WindowId::MAIN, WindowId::MAIN);
        let asked_of = |window: WindowId| {
            let id = (!window.is_main()).then(|| window.raw());
            done.windows
                .iter()
                .find(|asked| asked.window == id)
                .cloned()
                .unwrap_or_else(|| be_wasm_root_api::AskedOfWindow::nothing(id))
        };
        let main = asked_of(WindowId::MAIN);
        self.surfaces
            .set_backgrounds(&done.windows, &mut self.document);
        self.surfaces.set_shows(done.shows, &mut self.document);
        if let Some(background) = main.background
            && self.background_kept.replace(background) != Some(background)
            && let Err(why) = self
                .core
                .host_state
                .keep(Kept::Background, background.to_vec())
        {
            eprintln!("be-host: the window's background was not kept on this device: {why}");
        }
        let pointed = asked_of(pointer);
        let focused = asked_of(focus);
        if let Err(why) = take_tree(&mut self.tree, main.accessibility.as_deref()) {
            self.stopped(&why);
            return None;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let open = match &self.over {
                Some(over) => over.open_windows(),
                None => self.surfaces.open_windows(),
            };
            self.window_trees.retain(|window, _| open.contains(window));
            for window in open {
                let tree = self.window_trees.entry(window).or_insert_with(|| {
                    be_sdk_app_host::accessibility::Graft::new(
                        beui::native::accessibility::next_document_id(),
                    )
                });
                if let Err(why) = take_tree(tree, asked_of(window).accessibility.as_deref()) {
                    self.stopped(&why);
                    return None;
                }
            }
            // A window of its own the platform opened hands over every sample itself; one shown
            // in the host's window, through the host's.
            let hosted = self.surfaces.hosted();
            self.every_sample_in = hosted
                .iter()
                .filter(|(window, _)| asked_of(*window).every_sample)
                .map(|(_, shown)| *shown)
                .collect();
        }
        // Input in a window shown in the host's comes through the host's window.
        let every_sample = done.windows.iter().any(|asked| asked.every_sample);
        #[cfg(not(target_arch = "wasm32"))]
        let ime_in = match &self.over {
            Some(over) => over
                .shown(focus)
                .map_or(Affine::IDENTITY, |(_, transform)| transform),
            None => self
                .surfaces
                .overlay(focus)
                .filter(|_| !focus.is_main())
                .map_or(
                    Affine {
                        y: self.surfaces.top,
                        ..Affine::IDENTITY
                    },
                    whole,
                ),
        };
        #[cfg(target_arch = "wasm32")]
        let ime_in = Affine::IDENTITY;
        let root = self.root.as_mut()?;
        Clipped::take(root).serve(context, &self.pasted);
        // What the root asked of the host itself in this frame, done at once, before it is shown
        // the host as it now stands: a restart's failure gone, the theme a cycle chose.
        if let Some(why) = serve_host(&mut self.core, root, context) {
            self.stopped(&why);
            return None;
        }
        root.answer_reports(|| {
            let threads = self.threads.line();
            #[cfg(not(target_arch = "wasm32"))]
            let threads = threads
                + &self
                    .reports
                    .as_ref()
                    .map(reports::Reports::cost)
                    .unwrap_or_default();
            self.report.text(Instant::now(), &threads)
        });
        root.show_core(host_view(&self.core));
        // The screen lock and the displays' keep changes, what the host keeps of the platform.
        self.platform.serve(&mut self.core, root, time, done.locked);
        #[cfg(target_arch = "wasm32")]
        {
            self.unsaved = done.unsaved;
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.platform.serve_idle(root, context.clock().now());
        pictures::serve_pictures(root);
        self.push.serve(root);
        let dismissed = root.take_dismissed_notices();
        if !dismissed.is_empty() {
            for id in dismissed {
                self.core.dismiss_notice(id);
            }
            // Dismissing one changes them: the root hears it with its next frame, which this
            // wakes the host for.
            show_notices(root, &mut self.notices);
        }
        if let Some(painted) = root.take_paintings() {
            self.painting = false;
            self.surfaces.painted(&self.app, painted);
        }
        if let Some(reached) = root.take_hit() {
            self.hitting = None;
            self.hit = Some(reached_by_press(
                &self.layers,
                reached.map(be_lib_layers::LayerId),
            ));
        }
        match root.take_in_step() {
            Some(Ok(answer)) => self.in_step = Some(answer),
            Some(Err(why)) => {
                self.stopped(&format!(
                    "what it said of what it runs cannot be read: {why}"
                ));
                return None;
            }
            None => {}
        }
        if let Some(apps) = &done.apps_in_use
            && let Err(why) = self.core.host_state.set_warm_apps(apps)
        {
            eprintln!("be-host: the apps in use were not saved: {why:?}");
        }
        if let Some(asked) = root.take_window_scale() {
            // A platform that sets up its displays scales those, its programs' windows with them;
            // several displays it does not set up (headless) keep their own scales.
            if !crate::display::zoom(asked.scale) && self.surfaces.displays().len() < 2 {
                context.set_zoom_factor(asked.scale);
            }
            context.software_keyboard().set_share(asked.keyboard_share);
        }
        if let Some(kept) = root.take_kept()
            && let Err(why) = self.core.host_state.keep(Kept::Root, kept)
        {
            eprintln!("be-host: what the root keeps was not saved: {why}");
        }
        self.next = done.next.map(Duration::from_nanos);
        self.owes = done.owes;
        self.rounds += u64::from(done.rounds);
        #[cfg(not(target_arch = "wasm32"))]
        let shown_over = self.over.is_some();
        #[cfg(target_arch = "wasm32")]
        let shown_over = false;
        self.requests = match shown_over {
            // The rest is what the root over it asks (`frame_over`).
            true => Requests {
                fullscreen: main.fullscreen,
                ..self.requests
            },
            false => Requests {
                cursor: CursorIcon::from_name(&pointed.cursor).unwrap_or_default(),
                cursor_window: pointed.cursor_window,
                pointer_locked: pointed.pointer_locked,
                every_sample,
                handles_back: main.handles_back,
                fullscreen: main.fullscreen,
            },
        };
        self.pastes = focused.pastes;
        // be-wasm-root-host fills in what the root left out as its last frame's.
        Some(RootWindow {
            ime: match focused.ime {
                be_wasm_root_api::ImeShown::At(area) => Some(area),
                be_wasm_root_api::ImeShown::Hidden | be_wasm_root_api::ImeShown::Unchanged => None,
            },
            ime_in,
            layers: done.layers.unwrap_or_default(),
            #[cfg(not(target_arch = "wasm32"))]
            asked: done.windows,
            #[cfg(target_os = "android")]
            shows: done.shows,
        })
    }

    /// Has the platform's input method, or the on-screen keyboard, follow what the root's focused
    /// surface edits, and answers whether the root still runs.
    fn edits(&mut self, context: &beui::native::Context, window: &RootWindow) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        let covered = (self.reports.as_ref()).is_some_and(reports::Reports::has_keyboard);
        #[cfg(target_arch = "wasm32")]
        let covered = false;
        if self.platform.holds_back(&self.core) || covered {
            return true;
        }
        let ime = match window.ime.as_deref().map(beui::ImeArea::decode).transpose() {
            Ok(ime) => ime.map(|area| beui::ImeArea {
                rect: window.ime_in.bounds(area.rect),
                cursor: window.ime_in.bounds(area.cursor),
                ..area
            }),
            Err(why) => {
                self.stopped(&why);
                return false;
            }
        };
        context.text_input().set_ime_area(ime);
        context.software_keyboard().follow();
        true
    }

    /// Shows the layer list of the root's frame.
    fn show_window(&mut self, context: &beui::native::Context, window: RootWindow) {
        if self.platform.holds_back(&self.core) {
            return;
        }
        let Some(root) = &mut self.root else {
            return;
        };
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
        let mut list = match LayerList::decode(&window.layers) {
            Ok(list) => list,
            Err(why) => return self.stopped(&format!("its layer list cannot be read: {why}")),
        };
        #[cfg(not(target_arch = "wasm32"))]
        if self.over.is_some() {
            return self.show_pictures(list, window.asked);
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.surfaces.move_under(&mut list);
        // The host has one window, which the list names as none.
        if context.drive().automated()
            && let Some(main) = list.windows.iter().find(|window| window.window.is_none())
        {
            self.layers.clone_from(main);
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.surfaces.show(
            self.core.desktop,
            window::textures(root, &list),
            list,
            &mut self.document,
        );
        #[cfg(target_os = "android")]
        if !self.shows {
            if window.shows == be_wasm_root_api::Shows::Opened {
                self.shows = true;
                crate::android_activity::shows();
            } else {
                let (busy, behind) = self.busy_parts();
                let why = [busy, behind].concat().join("; ");
                crate::android_activity::waits_for(&format!(
                    "the root to show what it opened: {why}"
                ));
            }
        }
        #[cfg(target_arch = "wasm32")]
        if let Err(why) = self.surfaces.show(root, list, context, &mut self.document) {
            self.stopped(&why);
        }
    }
}

fn safe_area(sides: beui::Sides) -> be_wasm_root_api::SafeArea {
    let beui::Sides {
        left,
        top,
        right,
        bottom,
    } = sides;
    be_wasm_root_api::SafeArea {
        left,
        top,
        right,
        bottom,
    }
}

/// What a root's frame asks of the window (`frame-done`'s `ime` and `layers`), shown after its
/// host frame's last pass.
pub(crate) struct RootWindow {
    /// The input method's area, in the window holding the keyboard, and how that window's points
    /// map to the host's.
    ime: Option<Vec<u8>>,
    ime_in: Affine,
    layers: Vec<u8>,
    #[cfg(not(target_arch = "wasm32"))]
    asked: Vec<be_wasm_root_api::AskedOfWindow>,
    #[cfg(target_os = "android")]
    shows: be_wasm_root_api::Shows,
}

impl RootShell {
    /// Whether what the root runs has changes not saved yet, as its last frame said
    /// (`FrameDone::unsaved`), which the page answers a tab's close with, as that cannot wait on
    /// the root.
    #[cfg(target_arch = "wasm32")]
    fn unsaved_here(&self) -> bool {
        self.unsaved
    }
}

impl RootShell {
    /// Whether the window closes at `time`, as the system stops be-host: the root, told so once,
    /// closes it once everything is saved (`host-command.close`), and has `stopping::WAIT` to.
    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
    fn stopped_by_the_system(&mut self, context: &beui::native::Context, time: Duration) -> bool {
        let Some(root) = &mut self.root else {
            return true;
        };
        let by = *self.closes_by.get_or_insert_with(|| {
            root.stopping();
            time + crate::stopping::WAIT
        });
        context.request_repaint_after(by.saturating_sub(time));
        time >= by
    }

    /// What `busy` names, in two parts: the rest, and what the root said and the ops awaited
    /// between its guests name, which may all wait behind a server (`InStep::on_server`).
    fn busy_parts(&self) -> (Vec<String>, Vec<String>) {
        let (mut busy, mut behind) = (Vec::new(), Vec::new());
        if self.core.error.is_none() {
            if self.core.session_ending() {
                busy.push("the session waits for its programs' windows to close".to_owned());
            }
            if let Some(said) = &self.in_step {
                behind.clone_from(&said.busy);
            }
        }
        if self.root.is_some() && self.asks_in_step && self.in_step.is_none() {
            busy.push("the root has yet to say how what it runs stands".to_owned());
        }
        busy.extend(Host::busy());
        if let Some(root) = &self.root {
            if let Some(why) = root.apps_unsettled() {
                busy.push(format!("the root's apps are not settled: {why}"));
            }
            behind.extend(root.awaited(self.held.as_deref()));
            // A sleep counts once it is due on the frame clock: until then it is a timer, which
            // only time passing ends. On the page each worker keeps its own.
            #[cfg(not(target_arch = "wasm32"))]
            let now = self.clock_held.unwrap_or_else(Instant::now);
            #[cfg(not(target_arch = "wasm32"))]
            let due = root
                .pending_sleeps()
                .into_iter()
                .filter(|at| *at <= now)
                .count();
            #[cfg(not(target_arch = "wasm32"))]
            if due > 0 {
                busy.push(format!(
                    "{due} sleep(s) of the root's instances are due on the frame clock"
                ));
            }
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(why) = self.surfaces.busy(self.root.as_ref()) {
            busy.push(format!("the root {}: {why}", self.app));
        }
        // An action taken on the root's tree (drive's reveal, a screen reader's) is handed over
        // with the next frame: what it does is to come.
        if self
            .input
            .iter()
            .any(|taken| matches!(taken, Taken::Act(..)))
        {
            busy.push("the root has yet to take an action on its tree".to_owned());
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.over.is_some() && self.root.as_ref().is_some_and(Root::drawing) {
            busy.push(format!("the root {} draws a frame", self.app));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(over) = &self.over
            && over.space.as_ref().is_some_and(|space| space.busy())
        {
            busy.push(format!("the root {} has a frame to draw", over.app));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(why) = self.reports.as_ref().and_then(reports::Reports::busy) {
            busy.push(why.to_owned());
        }
        for why in &self.owes {
            busy.push(format!("the root {} owes a frame: {why}", self.app));
        }
        if !self.push.answered() && self.stopped.borrow().is_none() {
            busy.push("the root has yet to answer the platform's push asks".to_owned());
        }
        if self.painting && self.root.is_some() {
            busy.push(format!("the root {} owes a painting", self.app));
        }
        if self.hitting.or(self.hit_at).is_some() && self.root.is_some() {
            busy.push(format!("the root {} owes what a press reaches", self.app));
        }
        (busy, behind)
    }
}

impl beui::native::Program for RootShell {
    fn setup(&mut self, setup: &be_lib_window_system::app::Setup) {
        self.waker = Some(setup.waker.clone());
        // A notice shown wakes the window, whose next frame hands it to the root.
        let waker = setup.waker.clone();
        be_host_base::host::install_waker(move || waker.wake());
        be_host_base::host::install_clock(beui::reactive::now);
        if self.core.desktop {
            Host::start(setup);
        }
        self.core.start_platform(setup);
        // Started before the window opened, unless it runs in a test or without a window.
        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.roots_started == 0 && self.stopped.borrow().is_none() {
                self.start_root();
            }
            self.connect_root(setup);
        }
        #[cfg(target_os = "android")]
        crate::android_activity::waits_for("the root's first frame");
        #[cfg(target_arch = "wasm32")]
        self.surfaces.load(
            self.app.clone(),
            self.core.data_dir.join(be_host_root::GRANTED_FILES),
            self.device(),
            self.arguments.clone(),
            self.warm_apps(),
            self.core.host_state.kept(Kept::Root).unwrap_or_default(),
            setup.waker.clone(),
        );
    }

    fn renderer_replaced(&mut self, setup: &be_lib_window_system::app::Setup) {
        if self.core.desktop {
            Host::replace_gpu(setup);
        }
        // What the root and its instances drew, and the objects they drew with, are on the device
        // that is gone: the root is let go of, which stops its instances, and started again on the
        // new device.
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(reports) = &mut self.reports {
            reports.let_go(self.sim.is_some());
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.root.take().is_some() {
            eprintln!(
                "be-host: the window's device was replaced: the root {} starts again on the new one",
                self.app
            );
            self.let_go_of_root();
            self.start_root();
            self.connect_root(setup);
        } else if self.reports.is_some() {
            let (device, simulated) = (self.device(), self.sim.is_some());
            if let Some(reports) = &mut self.reports {
                reports.start(device, self.sim.as_ref());
                reports.connect(setup, &Default::default(), simulated);
            }
        }
    }

    fn update(&mut self, context: &beui::native::Context, rect: beui::Rect) {
        // The frame clock's time, which stands still while drive's clock is stopped.
        let now = context.clock().now();
        let origin = *self.time_origin.get_or_insert(now);
        let time = now.saturating_duration_since(origin);
        // The host's frame begins: its clock, which the screen lock and the displays' question
        // count on. What the core asks of the window is read below.
        crate::frame::begin(context);
        self.report.begins();
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.between = None;
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.surfaces.glaze(&mut self.document);
        // What Android's push receiver asks of the root.
        #[cfg(target_os = "android")]
        crate::android_push::serve(self);
        // What the page's push notifications ask of the root.
        #[cfg(target_arch = "wasm32")]
        push::serve(self);
        if std::mem::take(&mut self.active) && self.core.desktop {
            Host::used();
        }
        let was_hurried = std::mem::replace(&mut self.hurried, context.drive().hurried());
        if self.hurried {
            // The root is told once as a hurried stretch begins, since telling it each frame would
            // leave it something to hear every frame, so it never settles.
            if !was_hurried {
                self.tell_lifecycle(be_wasm_host_types::Lifecycle::Hurried);
            }
        } else if was_hurried {
            self.tell_lifecycle(be_wasm_host_types::Lifecycle::Unhurried);
        }
        self.pastes_held = context.drive().pastes_held();
        let held = context.drive().store_held();
        if std::mem::replace(&mut self.saves_held, held) != held {
            self.tell_lifecycle(be_wasm_host_types::Lifecycle::SavesHeld(held));
        }
        // The desktop host before the core: a window it took in this frame is in the list the
        // core publishes in it.
        if self.core.desktop {
            Host::before(context, rect, &mut self.document);
        }
        // What the root's editors called and watch on the published interfaces, before the
        // platform's parts take it in the core's frame.
        self.relay_file_dialogs();
        self.relay_dropped_reads();
        self.relay_push_device();
        self.core.frame();
        // What the platform told of the device. Only to a root that runs, which hears the device
        // as it is now once it starts (`tell_again`): told to none, it would never hear it.
        let told = match self.root.is_some() {
            true => self.core.take_told(),
            false => Vec::new(),
        };
        for change in told {
            self.tell_lifecycle(change);
        }
        // Programs own their windows' input while the session's editor shows: while an instance
        // the root granted holds the shell (`ExtensionGrant::shell`), which it does only while
        // that editor is open, and no longer once the instance stops.
        let owned = self.core.desktop && be_host_grants::platform_grant::shell_held();
        be_host_desktop::desktop_host::configure(|desktop| desktop.owned = owned);
        // What the host did in this frame reaches whoever waits on it.
        beui::native::enter(&mut self.document, be_host_base::host::deliver);
        self.deliver_input(origin);
        #[cfg(not(target_arch = "wasm32"))]
        let area = self.area_under(context, rect);
        #[cfg(target_arch = "wasm32")]
        let area = rect;
        self.frame(context, time, area);
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.frame_over(context, time, area);
            self.frame_reports(context, time, rect);
        }
        self.note_steps(context);
        // What the root asked of its host in its frame starts with this host frame: the file
        // dialogs open as its end opens them (`be_host_base::host::finish`), and the reads start
        // off its thread, each waking the host once read. Left for the next, nothing would say
        // that one is owed: a settle would answer before the dialog opened, and a dropped file's
        // reads would wait a chunk at a time for whatever frame came next.
        self.relay_file_dialogs();
        self.relay_dropped_reads();
        self.document.show(context, rect);
        if self.core.desktop {
            Host::after(context);
        }
        // After the document, whose own requests (it hears no input, so the default cursor) the
        // root's replace.
        let Requests {
            cursor,
            cursor_window,
            pointer_locked,
            every_sample,
            handles_back,
            fullscreen,
        } = self.asks_window();
        // Over a program window, the cursor its program asks for.
        let (cursor, image) = match cursor_window.filter(|_| self.core.desktop) {
            Some(window) => program_cursor(window),
            None => (cursor, None),
        };
        context.cursor().set_icon(cursor);
        context.cursor().set_image(image);
        context.cursor().set_locked(pointer_locked);
        #[cfg(not(target_arch = "wasm32"))]
        context.windows().direct(
            self.surfaces.showing(self.surfaces.hovered()),
            self.surfaces.showing(self.surfaces.focused()),
        );
        // Only once it changed: the window's own fullscreen (a person's F11) stays theirs.
        if self.fullscreen != fullscreen {
            self.fullscreen = fullscreen;
            context.windows().set_fullscreen(fullscreen);
        }
        if every_sample {
            context.windows().want_every_sample(WindowId::MAIN);
        }
        if handles_back {
            context.requests().handle_back();
        }
        for window in &self.every_sample_in {
            context.windows().want_every_sample(*window);
        }
        // What a page's browser reads its paste event as, which reaches the root as input that it
        // routes to the focus when it arrives. A native window delivers no paste of its own: the
        // root reads its pastes itself (`host.paste`).
        context.requests().accept_pastes(&self.pastes);
        // The core asks to close the window once the programs' windows of the session it was asked
        // to end have closed, and for frames of its own: what the root had it do in its frame, such
        // as ending the session, the core goes on with only in the next, which nothing else may
        // ask for.
        let output = be_host_base::host::finish();
        if output.repaint {
            context.request_repaint();
        }
        if let Some(after) = output.repaint_after {
            context.request_repaint_after(after);
        }
        // The file dialogs its editors and the root asked for.
        crate::frame::open_file_dialogs(context, output.file_picks);
        // The window brought forward, as a program window asking for the focus brings it.
        if output.raise {
            context.windows().raise();
        }
        let ended = self.stopped.borrow().is_some();
        #[cfg(not(target_arch = "wasm32"))]
        let ended = ended
            && !self
                .reports
                .as_ref()
                .is_some_and(reports::Reports::outlives);
        if ended || output.close && self.close_requested() {
            context.windows().close();
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let next = [
            self.next,
            self.over.as_ref().and_then(space::Over::next),
            self.reports.as_ref().and_then(reports::Reports::next),
        ];
        #[cfg(target_arch = "wasm32")]
        let next = [self.next];
        match next.into_iter().flatten().min() {
            Some(at) if at <= time => context.request_repaint(),
            Some(at) => context.request_repaint_after(at - time),
            None => {}
        }
        // On the page what arrived for the root between its frames (an app's answer to drive's
        // `paintings` among them) waits for a step of its next frame.
        #[cfg(target_arch = "wasm32")]
        if self.root.is_some() && self.surfaces.rung()
            || self.surfaces.owes_step(self.root.as_ref())
        {
            context.request_repaint();
        }
        // The frames the screen lock and the displays' question need of their own.
        if let Some(due) = self.platform.due() {
            context.request_repaint_after(due);
        }
    }

    /// The root takes all of its windows' input, which it routes to its surfaces itself; beui's
    /// document, which only shows what the root drew, hears none of it. What lands on beui's
    /// on-screen keyboard, over the root's window, is not offered here.
    fn input(
        &mut self,
        window: WindowId,
        input: &Input,
        scale: f32,
        time: Option<Instant>,
    ) -> bool {
        self.active |= activity(input);
        self.report.heard(input, time);
        #[cfg(not(target_arch = "wasm32"))]
        if self.core.desktop && matches!(input, Input::Focus(true)) {
            Host::refocused();
        }
        // Natively the root's own windows show in the document too: what lands in one is that
        // window's, in its pixels.
        #[cfg(not(target_arch = "wasm32"))]
        let (window, input) = {
            let shown = (scale, self.surfaces.top);
            let locked = self.requests.pointer_locked;
            let input = match &mut self.reports {
                Some(reports) => reports.hear(window, input, shown, time, locked),
                None => Some(input.clone()),
            };
            let Some(input) = input else {
                return true;
            };
            self.surfaces.retarget(window, input, scale)
        };
        #[cfg(target_arch = "wasm32")]
        let input = input.clone();
        self.window_input()
            .push(Taken::Input(window, input, scale, time));
        true
    }

    /// The root takes files dragged over a window from outside it too, which it carries to
    /// the view under the pointer: dropped, each by an id the root reads it by off the frame's
    /// thread (`relay_dropped_reads`), so a large file costs no frame its deadline; those
    /// dropped together reach it together.
    fn file_drag(
        &mut self,
        window: WindowId,
        drag: &be_lib_window_system::event::FileDrag,
    ) -> bool {
        use be_wasm_root_api::input::FileDrag;
        #[cfg(not(target_arch = "wasm32"))]
        if window.is_main() && self.covered() {
            return true;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let window = self.surfaces.dragged_over(window);
        let drag = match drag {
            be_lib_window_system::event::FileDrag::Hovered => FileDrag::Hovered,
            be_lib_window_system::event::FileDrag::Cancelled => FileDrag::Cancelled,
            be_lib_window_system::event::FileDrag::Dropped(file) => {
                let dropped = keep_file(
                    &mut self.dropped,
                    &mut self.last_dropped,
                    file.clone(),
                    crate::dropped::size(&file.source),
                );
                if let Some(Taken::Files(_, FileDrag::Dropped(held))) =
                    self.window_input().last_mut()
                {
                    held.push(dropped);
                    return true;
                }
                FileDrag::Dropped(vec![dropped])
            }
        };
        self.window_input().push(Taken::Files(window, drag));
        true
    }

    /// Only what the root owes now: a frame it wants later, or for an animation, is the repaint
    /// it asked for, which drive tells apart itself. A painting drive asked for is owed until
    /// the root answers it.
    fn busy(&self) -> Vec<String> {
        let (mut busy, behind) = self.busy_parts();
        busy.extend(behind);
        busy
    }

    /// While all the root said it is busy with waits behind a server (`InStep::on_server`):
    /// every other reason is an op awaited between the root and its guests, which once none of
    /// them has a step to run (`apps_unsettled`, among the rest) waits on the server in turn. Or while a driver holds the clipboard's reads
    /// (`drive pastes hold`), which the root's paste awaits.
    fn waits_on_outside(&self) -> bool {
        let (rest, behind) = self.busy_parts();
        let on_server = self.in_step.as_ref().is_some_and(|said| said.on_server);
        rest.is_empty() && !behind.is_empty() && (on_server || self.pastes_held)
    }

    /// Whether what the root runs is in step with its server, as it said last.
    fn out_of_step(&self) -> Option<Vec<String>> {
        Some(match &self.core.error {
            Some(error) => vec![format!("the host shows an error: {error:?}")],
            None => match &self.in_step {
                Some(said) => said.unsynced.clone(),
                None => vec!["the root has yet to say how what it runs stands".to_owned()],
            },
        })
    }

    fn running(&self) -> Option<Vec<String>> {
        Some(
            self.in_step
                .as_ref()
                .map(|said| said.running.clone())
                .unwrap_or_default(),
        )
    }

    fn opened(&self) -> Option<Vec<String>> {
        be_host_base::platform::opened_pages()
    }

    /// Read from Linux's `/proc` alone.
    #[cfg(target_os = "linux")]
    fn memory(&self) -> Option<Vec<String>> {
        let mut lines = crate::memory::lines();
        lines.push(format!("pictures {}", window::pictures(&self.layers)));
        lines.push(format!("glass {}", self.surfaces.glass_bytes()));
        Some(lines)
    }

    /// Asks the root which of its layers a press at `at` reaches, as its router routes it: its
    /// answer comes with a later frame (`take_hit`).
    fn ask_hit(&mut self, at: beui::Pos2) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if self.covered() || at.y < self.surfaces.top {
            self.hit = Some("be-reports\n".to_owned());
            return true;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let at = at - beui::vec2(0.0, self.surfaces.top);
        if self.root.is_none() {
            return false;
        }
        self.hit = None;
        self.hit_at = Some(at);
        if let Some(waker) = &self.waker {
            waker.wake();
        }
        true
    }

    fn take_hit(&mut self) -> Option<String> {
        self.hit.take()
    }

    fn offline(&self) -> Option<bool> {
        Some(self.in_step.as_ref().is_some_and(|said| said.offline))
    }

    /// The soonest sleep of the instances the root spawned to serve it between its passes, their
    /// own next due work, which a stopped clock reaches only as it is moved there: `synced` moves
    /// it only that far, not to an editor's timer. On the web each guest's worker keeps its own
    /// timers.
    fn in_step_due(&self) -> Option<Instant> {
        #[cfg(not(target_arch = "wasm32"))]
        return self.root.as_ref().and_then(Root::guests_due);
        #[cfg(target_arch = "wasm32")]
        None
    }

    /// The root has its apps send what they hold back, asks the person about what is not saved
    /// yet, if anything, and closes the host (`host.close-asked`, `host-command.close`). With none
    /// running that hears it, or once the session ends whatever is asked, the platform decides
    /// (`Platform::close_requested`). The page, whose tab's close must answer at once, asks the
    /// root only while changes are not saved yet (`unsaved_here`).
    fn close_requested(&mut self) -> bool {
        let asks = !self.core.leaving();
        // What the root asks shows in the window.
        #[cfg(not(target_arch = "wasm32"))]
        if asks {
            self.close_reports();
        }
        #[cfg(target_arch = "wasm32")]
        let asks = asks && self.unsaved_here();
        match &mut self.root {
            Some(root) if asks && root.hears_close() => {
                eprintln!("be-host: closing asks the root");
                root.ask_close();
                // Asked between frames as well as in one.
                be_host_base::host::wake();
                false
            }
            _ => self.core.close_requested(),
        }
    }

    /// The root goes on with what its apps told it, so what it passes on reaches them before the next
    /// frame: only until the display refreshes after the last, however often it is woken at rest.
    /// While the clock is stopped, a frame takes in all that came before it.
    #[cfg(not(target_arch = "wasm32"))]
    fn woken(&mut self) {
        let now = Instant::now();
        let (Some(between), Some(root)) = (&mut self.between, &mut self.root) else {
            return;
        };
        let Some(until) = between.until(now) else {
            return;
        };
        let went = root.go_on(until);
        let took = now.elapsed();
        between.spend(took);
        self.stepped_between.add(took);
        if let Err(why) = went {
            self.stopped(&why);
        }
    }

    /// The root hears it.
    fn lifecycle(&mut self, change: be_lib_window_system::app::Lifecycle) {
        use be_wasm_host_types::Lifecycle;
        #[cfg(not(target_arch = "wasm32"))]
        match change {
            be_lib_window_system::app::Lifecycle::Background { may_end } => {
                self.between = None;
                be_wasm_host::rest_cache(true);
                self.surfaces.hide();
                self.threads.rest();
                if may_end {
                    self.leave();
                    if let Some(reports) = &mut self.reports {
                        reports.leave();
                    }
                    return;
                }
            }
            be_lib_window_system::app::Lifecycle::Foreground
            | be_lib_window_system::app::Lifecycle::Focused => be_wasm_host::rest_cache(false),
            be_lib_window_system::app::Lifecycle::NetworkChanged => {}
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let be_lib_window_system::app::Lifecycle::Foreground = change {
            let device = self.device();
            if let Some(reports) = &mut self.reports {
                reports.in_front(Some(&device));
            }
        }
        #[cfg(target_os = "android")]
        if let be_lib_window_system::app::Lifecycle::Foreground = change {
            self.shows = false;
        }
        self.tell_lifecycle(match change {
            be_lib_window_system::app::Lifecycle::Background { .. } => Lifecycle::Background,
            be_lib_window_system::app::Lifecycle::Foreground
            | be_lib_window_system::app::Lifecycle::Focused
            | be_lib_window_system::app::Lifecycle::NetworkChanged => Lifecycle::Foreground,
        });
    }

    /// drive asks what the window shows: the root is asked what its own surfaces painted with
    /// the next frame, which this wakes the window for.
    fn request_painting(&mut self) {
        self.painting = true;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(reports) = &mut self.reports {
            reports.ask_painting();
        }
        if let Some(waker) = &self.waker {
            waker.wake();
        }
    }

    fn painting_pending(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if self
            .reports
            .as_ref()
            .is_some_and(|reports| reports.painting)
        {
            return true;
        }
        self.painting && self.root.is_some()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn wants_capture(&self) -> bool {
        self.reports
            .as_ref()
            .is_some_and(reports::Reports::wants_shot)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn captured(&mut self, capture: Option<beui::native::Capture>) {
        if let Some(reports) = &mut self.reports {
            reports.shot(capture);
        }
    }

    /// What a program `drive exec` starts is given to reach the desktop host's compositor:
    /// nothing without `--desktop`.
    fn environment(&self) -> Vec<(String, String)> {
        match self.core.desktop {
            true => Host::environment(),
            false => Vec::new(),
        }
    }

    /// The apps the root runs, which `drive hold` may name.
    fn holdable(&self) -> Vec<String> {
        let mut apps = self.root.as_ref().map(Root::apps).unwrap_or_default();
        apps.sort();
        apps.dedup();
        apps
    }

    /// Holds back one call of the root's apps', under a test's rounds alone (`Sim`).
    fn hold_call(&mut self, hold: &str) -> Result<(), String> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(sim) = &self.sim {
            return sim.pacer.hold(hold.parse()?);
        }
        Err(format!(
            "hold {hold}: be-host steps its apps in rounds only in process, under a test"
        ))
    }

    /// Has what the root's apps' calls are held back by land within the frame, under a test's
    /// rounds alone (`Sim`).
    fn hold_within_frame(&mut self, within: bool) -> Result<(), String> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(sim) = &self.sim {
            return sim.pacer.hold_within_frame(within);
        }
        let _ = within;
        Err("holds: be-host steps its apps in rounds only in process, under a test".to_owned())
    }

    fn framed(&mut self, frame: &beui::native::FrameTiming) {
        self.report.framed(frame);
        self.threads.framed(frame, self.report.refresh());
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(refresh) = self.report.refresh()
            && self.clock_held.is_none()
        {
            self.between = Some(between::Between::after(frame, refresh, self.root_work));
        }
    }

    fn performance(&self) -> Option<String> {
        let threads = self.threads.line();
        #[cfg(not(target_arch = "wasm32"))]
        let threads = threads
            + &self
                .reports
                .as_ref()
                .map(reports::Reports::cost)
                .unwrap_or_default();
        Some(self.report.text(Instant::now(), &threads))
    }

    /// The frames the root's apps ran since last asked, by app, which `drive frames` reports
    /// beside the window's, and how often a host frame stepped the root.
    fn other_frames(&mut self) -> Vec<(String, beui::native::FrameTimes)> {
        let mut steps: Vec<_> = std::mem::take(&mut self.app_steps).into_iter().collect();
        steps.push(("root passes".to_owned(), std::mem::take(&mut self.passes)));
        let rounds = beui::native::FrameTimes {
            count: std::mem::take(&mut self.rounds),
            ..Default::default()
        };
        steps.push(("app rounds".to_owned(), rounds));
        #[cfg(not(target_arch = "wasm32"))]
        steps.push((
            "root between frames".to_owned(),
            std::mem::take(&mut self.stepped_between),
        ));
        steps
    }

    fn exiting(&mut self, #[cfg_attr(target_arch = "wasm32", expect(unused))] failed: bool) {
        // Its window went, or its frame panicked, with nobody asking the root. One that ran no
        // frame yet holds nothing to save: a push's root ends so for the activity, which waits.
        #[cfg(not(target_arch = "wasm32"))]
        if !self.core.root_closes && self.time_origin.is_some() {
            self.leave();
        }
        // Stops the root and every instance it spawned first, which draw on the window's device
        // and are served by the host; then the desktop host, and what V8 compiled is kept.
        #[cfg(target_arch = "wasm32")]
        self.surfaces.clear(self.root.as_ref());
        self.root = None;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(over) = &mut self.over {
            over.space = None;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(mut reports) = self.reports.take() {
            match failed {
                true => reports.finish(),
                false => reports.leave(),
            }
        }
        if self.core.desktop {
            Host::exiting();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            // The root's instances' threads end, and what V8 compiled is kept for the next start.
            be_wasm_guest_host::thread::wait_for_workers(std::time::Duration::from_secs(2));
            // A root without a UI leaves that to who ran it, once another may run.
            if !self.background {
                be_wasm_host::persist();
            }
        }
        self.core.stop_platform();
    }
}

/// Whether `input` is the person using the session. A pointer that rested is left out on purpose:
/// it says a view appeared under a pointer that did not move.
fn activity(input: &Input) -> bool {
    matches!(
        input,
        Input::Key(_)
            | Input::Text(_)
            | Input::Paste(_)
            | Input::PointerMoved(_)
            | Input::PointerMotion(_)
            | Input::PointerButton { .. }
            | Input::Scroll(_)
            | Input::Zoom(_)
            | Input::Touchpad(_)
            | Input::Touch { .. }
            | Input::Pen { .. }
    )
}

/// What `RootShell` hands the root in order: an input in a window, files dragged over one from
/// outside it, or an assistive technology's action on a node of its tree.
enum Taken {
    /// An input in a window's physical pixels, at the scale after it to the root's point.
    Input(WindowId, Input, f32, Option<Instant>),
    Files(WindowId, be_wasm_root_api::input::FileDrag),
    /// An assistive technology's action on a node of the root's tree for a window, in the root's
    /// ids.
    Act(WindowId, be_sdk_api::accessibility::ActionRequest),
}

/// Keeps `file`, of `size` bytes, dropped on the window or picked for an editor, in `files`
/// under the next id after `last`, by which the root reads it (`host.read-dropped`) until it
/// lets it go: what the root is told of it.
fn keep_file(
    files: &mut std::collections::HashMap<u64, beui::DroppedFile>,
    last: &mut u64,
    file: beui::DroppedFile,
    size: Option<u64>,
) -> be_wasm_root_api::input::DroppedFile {
    *last += 1;
    let name = Some(file.name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "File".to_owned());
    files.insert(*last, file);
    be_wasm_root_api::input::DroppedFile {
        id: *last,
        name,
        size,
    }
}

/// What the files the root gave a program by id (`host-input.files`) do over it, as the platform
/// said: one is let go of here, the program's own from now on. A drop of none a program can open
/// is called off.
fn given(
    files: &mut std::collections::HashMap<u64, beui::DroppedFile>,
    drag: &be_wasm_root_api::input::FileDrag,
) -> Vec<be_lib_window_system::event::FileDrag> {
    use be_lib_window_system::event::FileDrag as Said;
    use be_wasm_root_api::input::FileDrag;
    match drag {
        FileDrag::Hovered => vec![Said::Hovered],
        FileDrag::Cancelled => vec![Said::Cancelled],
        FileDrag::Dropped(dropped) => {
            let mut said: Vec<Said> = (dropped.iter())
                .filter_map(|file| files.remove(&file.id))
                .filter(|file| matches!(file.source, beui::FileSource::Path(_)))
                .map(Said::Dropped)
                .collect();
            if said.is_empty() {
                said.push(Said::Cancelled);
            }
            said
        }
    }
}
