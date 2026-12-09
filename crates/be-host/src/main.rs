// Android runs be-root alone (`android_main`): the host's own UI is built there but never run,
// until plans/host_as_platform_adapter.md's step 16 deletes it. Native and the web still run it,
// so dead code is still found there.
#![cfg_attr(target_os = "android", allow(dead_code))]

use beui_reactive::Set;
#[cfg(target_os = "android")]
mod android_activity;
#[cfg(target_os = "android")]
mod android_push;
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
mod arguments;
mod closing;
mod compositor;
mod debug;
mod display;
mod editors;
mod frame;
mod host_files;
mod hosting;
mod input;
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
mod instance;
mod local_settings;
#[cfg(target_os = "linux")]
mod login_session;
#[cfg(target_os = "linux")]
mod memory;
#[cfg(any(target_arch = "wasm32", target_os = "android"))]
mod pressed_notifications;
mod root;
#[cfg(target_os = "linux")]
mod sessions;
mod stack_views;
mod surfaces;
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
pub mod testing;
mod ui;
#[cfg(target_arch = "wasm32")]
mod web_push;

use std::{
    collections::{HashMap, HashSet},
    error::Error,
    path::PathBuf,
    rc::Rc,
};

#[cfg(not(target_arch = "wasm32"))]
use std::io;

use be_block::DisplaySettings;
use be_block_content::Root;
use be_block_graph::Access;
use be_block_input::InputSettings;
use be_block_protocol::OrganizationRole;
use be_host_base::{host, host_state, notices, panic_guard, performance, platform};
pub(crate) use be_host_blocks::transfers::name_of;
use be_host_core::root_settings;
use be_host_core::{Account, Joining, StackEvent, StackState, workspaces};
use be_host_desktop::desktop_host::{DesktopHost, Host};
use be_host_runtime::{BlockOpen, EditorAction};
#[cfg(target_os = "linux")]
use be_host_services::{battery, media, notifications, screenshot, tray, wifi};
use be_host_stack::offline_choice;
use be_sdk_api::{ArtifactAction, BlockCommand, HostPanel, ShellDialog};
use be_sdk_manifest::ShellRequest;
use beui::native::Document;
use editors::{AppEditor, ArtifactSettings, EditorRegistry, app::InstanceSource};
use host_state::{AccountStore, HostStateStore, SavedAccount, ServerLocation};
use local_settings::SettingsSync;
use surfaces::SurfaceId;
use ui::{ErrorAction, HostUi, HostUiStore, UiCommand};
use uuid::Uuid;

#[cfg(not(target_arch = "wasm32"))]
fn program_id() -> &'static str {
    be_lib_build_id::metadata()
        .map(|info| info.program_id.as_str())
        .unwrap_or("be-host-dev")
}

pub(crate) fn build() -> &'static str {
    be_lib_build_id::current().unwrap_or("no build id")
}

fn run_options() -> beui_host::native::RunOptions {
    beui_host::native::RunOptions {
        #[cfg(not(target_arch = "wasm32"))]
        program_id: Some(program_id().to_owned()),
        size: beui::vec2(1100.0, 720.0),
        ..Default::default()
    }
}

#[cfg(target_arch = "wasm32")]
const WEB_DATA_DIR: &str = "/be-host";
/// The variable holding the token `--dev-workspace=URL` signs in with
/// (`HostCore::open_dev_workspace`); `main` takes it out of the environment as it starts.
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
pub const DEV_TOKEN: &str = "BE_DEV_TOKEN";

#[cfg(not(target_arch = "wasm32"))]
fn storage_dir() -> Option<PathBuf> {
    directories_next::ProjectDirs::from("", "", program_id())
        .map(|dirs| dirs.data_dir().to_path_buf())
}

beui_host_window::main! {
    async fn main() -> Result<(), Box<dyn Error>> {
        be_host_base::ops::install_op_kinds();
        #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
        return run(take_dev_token()).await;
        #[cfg(target_os = "android")]
        return Err("on Android be-host starts from android_main".into());
        #[cfg(target_arch = "wasm32")]
        return run_web().await;
    }
}

/// Takes the dev workspace's token out of the environment, so the programs and terminals
/// be-host starts do not inherit it, and asks for backtraces. No other thread runs yet.
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
fn take_dev_token() -> Option<String> {
    let dev_token = std::env::var(DEV_TOKEN)
        .ok()
        .filter(|token| !token.is_empty());
    // unsafe(env)
    unsafe {
        std::env::set_var("RUST_BACKTRACE", "1");
        std::env::remove_var(DEV_TOKEN);
    };
    dev_token
}

#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
async fn run(dev_token: Option<String>) -> Result<(), Box<dyn Error>> {
    #[cfg(target_os = "linux")]
    if let Ok(path) = std::env::var(sessions::SESSIONS) {
        return sessions::serve(&path).await;
    }
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let platform = std::env::var(beui_host::native::environment::PLATFORM).ok();
    let arguments = arguments::parse(&arguments, platform.as_deref(), arguments::LINUX)?;
    #[cfg(target_os = "linux")]
    if let Some(setup) = &arguments.login_session {
        return match setup {
            arguments::LoginSessionSetup::Install(prefix) => {
                login_session::install(prefix.as_deref())
            }
            arguments::LoginSessionSetup::Uninstall(prefix) => {
                login_session::uninstall(prefix.as_deref())
            }
            arguments::LoginSessionSetup::ApplyChanges => login_session::apply_install_changes(),
        };
    }
    #[cfg(target_os = "linux")]
    if arguments.drm {
        let console = login_session::start_log();
        let ran = run_host(arguments, dev_token, true).await;
        if let (Err(error), Some(mut console)) = (&ran, console) {
            use std::io::Write;
            let _ = writeln!(console, "be-host: the login session ended: {error}");
        }
        return ran;
    }
    run_host(arguments, dev_token, true).await
}

#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
/// Runs be-host until its window closes. `claim` makes it the one be-host on its data, handing
/// over to one already running there; a session (`sessions`) runs on data of its own, unclaimed.
async fn run_host(
    arguments: arguments::Arguments,
    dev_token: Option<String>,
    claim: bool,
) -> Result<(), Box<dyn Error>> {
    panic_guard::install();
    let data_dir = storage_dir().ok_or("the application-data directory is unavailable")?;
    std::fs::create_dir_all(&data_dir)
        .map_err(|error| format!("could not make {}: {error}", data_dir.display()))?;
    let instance = match claim {
        true => match instance::claim(&data_dir)? {
            instance::Claim::First(instance) => Some(instance),
            instance::Claim::Running(running) => return hand_over(&running, &arguments),
        },
        false => None,
    };
    let mut core = HostCore::new(Some(data_dir)).map_err(|error| error.to_string())?;
    if let Some(instance) = instance {
        core.hear_handoffs(instance);
    }
    if let Some(app) = arguments.root {
        // The stack's instance the root spawns opens it, signed in with the token, else
        // be-host's own stack, which the root reaches then.
        let dev_workspace = match root::spawns_stack_instance() {
            true => arguments
                .dev_workspace
                .then(|| be_wasm_root_api::DevWorkspace {
                    server: arguments.dev_server.clone(),
                    token: dev_token,
                }),
            false => {
                if arguments.dev_workspace {
                    core.open_dev_workspace(arguments.dev_server.clone(), dev_token);
                }
                None
            }
        };
        core.login_session_mode = arguments.drm;
        #[cfg(target_os = "linux")]
        if arguments.drm {
            core.start_screen_lock();
        }
        // The root shows the desktop shell as its session's editor, with the desktop's OS
        // services (the screen lock, notifications, the tray, screenshots) as under be-host's
        // own UI.
        if arguments.desktop {
            core.run_as_desktop();
        }
        return root::run(app, core, dev_workspace, native_options()).await;
    }
    core.login_session_mode = arguments.drm;
    #[cfg(target_os = "linux")]
    if arguments.drm {
        core.start_screen_lock();
    }
    let options = native_options();
    if arguments.dev_workspace {
        core.open_dev_workspace(arguments.dev_server.clone(), dev_token);
    }
    if arguments.desktop {
        core.run_as_desktop();
    }
    core.warm_apps();
    beui_host_window::run_program(options, Shell::new(core)).await
}

/// How be-host opens its window natively: on the displays themselves too (`BEUI_PLATFORM=drm`),
/// on a device that shares textures with the programs and windows it shows.
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
fn native_options() -> beui_host::native::RunOptions {
    beui_host::native::RunOptions {
        #[cfg(target_os = "linux")]
        device_extensions: &be_lib_dmabuf::DEVICE_EXTENSIONS,
        #[cfg(target_os = "linux")]
        platforms: vec![Box::new(beui_platform_drm::Drm)],
        #[cfg(windows)]
        device_extensions: &be_host_win32_capture::DEVICE_EXTENSIONS,
        ..run_options()
    }
}

#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
fn hand_over(
    running: &instance::Running,
    arguments: &arguments::Arguments,
) -> Result<(), Box<dyn Error>> {
    let data = running.data_dir().display();
    if arguments.desktop || arguments.drm {
        return Err(format!(
            "another be-host is already running on {data}, and a second desktop cannot share its data; quit that one first"
        )
        .into());
    }
    running
        .hand_over(instance::Handoff {
            dev_workspace: arguments.dev_workspace,
        })
        .map_err(|error| {
            format!(
                "another be-host is already running on {data}, but {error}; quit that one first"
            )
        })?;
    eprintln!("be-host: already running on {data}; showed its window");
    Ok(())
}

/// In the host's worker (`web/be-worker.js`): runs the work the page started there under the
/// name `entry`, from the port and bytes it sent (`be_host_stack::start_in_worker`).
/// Every entry is named here.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn be_worker_run(
    entry: String,
    port: web_sys::MessagePort,
    bytes: Vec<u8>,
) -> web_sys::js_sys::Promise {
    be_wasm_threads::initialize_worker();
    let port = be_host_stack::Port::new(port);
    let work: std::pin::Pin<Box<dyn std::future::Future<Output = ()>>> = match entry.as_str() {
        be_host_stack::STACK_ENTRY => Box::pin(be_host_stack::run_stack(port, bytes)),
        host_files::ENTRY => Box::pin(host_files::keep(port, bytes)),
        _ => {
            // Dropped, so what waits on it on the page hears the worker stopped.
            drop(port);
            return web_sys::js_sys::Promise::reject(&wasm_bindgen::JsValue::from_str(&format!(
                "the host's worker has no entry named {entry}"
            )));
        }
    };
    wasm_bindgen_futures::future_to_promise(async move {
        work.await;
        Ok(wasm_bindgen::JsValue::UNDEFINED)
    })
}

/// A JavaScript value an error was thrown as, as an error.
#[cfg(target_arch = "wasm32")]
fn thrown(error: wasm_bindgen::JsValue) -> Box<dyn Error> {
    format!("{error:?}").into()
}

#[cfg(target_arch = "wasm32")]
async fn run_web() -> Result<(), Box<dyn Error>> {
    panic_guard::install();
    be_host_stack::discovery::load().await;
    // The page makes no file call: the host's worker reads its files and answers, while the
    // page's start-up look stays up (`#status`), then the host shows its first screen.
    // An error named `BeSavedData` tells the page (host.js) the saved data could not be read,
    // not that drawing failed.
    let (failures, report) = desk().mailbox(HostCore::host_files_failed);
    let (host_state, accounts, workspaces, jobs) =
        host_files::open(PathBuf::from(WEB_DATA_DIR), report)
            .await
            .map_err(|error| beui_host_window::web::NamedError::new("BeSavedData", error))?;
    let mut core = HostCore::new(host_state, accounts, workspaces, Some(jobs), Some(failures))
        .map_err(|error| error.to_string())?;
    if let Some(status) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("status"))
    {
        status.set_attribute("hidden", "").map_err(thrown)?;
    }
    let options = run_options();
    web_push::install();
    let location = web_sys::window()
        .map(|window| window.location())
        .ok_or("no browser window is available")?;
    let address = location.href().map_err(thrown)?;
    let page = web_sys::Url::new(&address).map_err(thrown)?;
    if page.search_params().has("dev-workspace") {
        core.open_dev_workspace(Some(location.origin().map_err(thrown)?), None);
    }
    let hash = location.hash().map_err(thrown)?;
    if hash.starts_with("#invite/") {
        core.stack.open_invite(&address);
    } else if hash.starts_with("#share/") {
        core.stack.share_links.open_from_address(&address);
    } else if hash.starts_with("#contact/") {
        core.stack.contacts.open_from_address(&address);
    }
    if ["#invite/", "#share/", "#contact/"]
        .iter()
        .any(|link| hash.starts_with(link))
    {
        page.set_hash("");
        location.replace(&page.href()).map_err(thrown)?;
    }
    // A root in place of the host's own UI: `?root=APP` names one, as `--root` natively, and
    // without it be-root runs, if the bundle stages it; `?root=none` shows the host's own UI.
    let root = match page.search_params().get("root") {
        Some(none) if none == "none" => None,
        Some(app) => Some(app),
        None => root::staged(root::BE_ROOT).then(|| root::BE_ROOT.to_owned()),
    };
    if let Some(app) = root {
        return root::run(app, core, options).await;
    }
    beui_host_window::run_program(options, Shell::new(core)).await
}

// unsafe(ffi)
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android: beui_host_window::AndroidApp) {
    be_host_base::ops::install_op_kinds();
    let assets = android.clone();
    be_host_stack::discovery::use_assets(move |path| {
        use std::io::Read;
        let name = std::ffi::CString::new(path)
            .map_err(|_| "the asset path is not a C string".to_owned())?;
        let mut asset = assets.asset_manager().open(&name).ok_or("no such asset")?;
        let mut bytes = Vec::new();
        asset
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        Ok(bytes)
    });
    panic_guard::install();
    let storage_root = android.internal_data_path();
    if let Some(files) = &storage_root {
        android_push::install(files.clone());
    }
    // be-root runs here as natively, from the apps the APK's assets stage beside it.
    let exit_code = match HostCore::new(storage_root)
        .map_err(|error| error.to_string())
        .and_then(|core| {
            // Android has no dev workspace for the stack's instance to open.
            beui_host_window::block_on(root::run(
                root::BE_ROOT.to_owned(),
                core,
                None,
                run_options(),
            ))
            .map_err(|error| error.to_string())
        }) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("be-host stopped: {error}");
            1
        }
    };

    std::process::exit(exit_code);
}

struct Shell {
    document: Document,
    view: HostUiStore,
    core: HostCore,
    /// Whether the last frame was hurried (`Drive::hurried`), which `busy` needs: only then
    /// does the host seal what its blocks owe at once.
    hurried: bool,
}

impl Shell {
    fn new(core: HostCore) -> Self {
        let mut view = None;
        let desktop = core.desktop;
        let mut document = beui_host::native::build(|| {
            compositor::install();
            if desktop {
                Host::create();
            }
            // Published with no desktop host too, empty, as every watch is once its service
            // runs (guides/desktop.md), so the shell's `windows` watch is answered.
            be_host_desktop::desktop_host::publish_windows();
            surfaces::create_handles();
            display::create_handle();
            let store = HostUiStore::new(HostUi::default());
            view = Some(store);
            beui::reactive::view! {
                <beui::styled::Root title="be-host">
                    <ui::Displays view={store} />
                </beui::styled::Root>
            }
        });
        document.on_interacted(|| {
            be_host_runtime::start_frames(beui::native::with_document(|document| {
                document.needs_layout()
            }));
        });
        document.on_laid_out(|| {
            let relaid = be_host_runtime::settle();
            compositor::notify_after_layout();
            if relaid {
                beui::native::with_document(beui::native::Document::run_laid_out_again);
            }
        });
        Self {
            document,
            view: view.expect("the view store is created while the document is built"),
            core,
            hurried: false,
        }
    }
}

impl beui::native::Program for Shell {
    fn setup(&mut self, setup: &beui::native::Setup) {
        let waker = setup.waker.clone();
        host::install_waker(move || waker.wake());
        host::install_clock(beui::reactive::now);
        be_host_runtime::install(setup, be_host_audio::open);
        if self.core.desktop {
            Host::start(setup);
        }
        self.core.start_platform(setup);
    }

    fn renderer_replaced(&mut self, setup: &beui::native::Setup) {
        be_host_runtime::replace_gpu(setup);
        Host::replace_gpu(setup);
    }

    fn update(&mut self, context: &beui::native::Context, rect: beui::Rect) {
        let started = std::time::Instant::now();
        be_host_runtime::begin_frame(
            context.pacing().next_present(),
            context.pacing().refresh_interval(),
            context.pacing().last_prepared(),
        );
        frame::begin(context);
        self.hurried = context.drive().hurried();
        if self.hurried {
            be_host_stack::lifecycle(be_wasm_root_api::Lifecycle::Hurried);
        }
        if context.input(|input| {
            input
                .events
                .iter()
                .any(|event| matches!(event, beui::Event::Focus(true)))
        }) {
            be_host_stack::lifecycle(be_wasm_root_api::Lifecycle::Foreground);
            self.core.stack.retry_organizations();
        }
        Host::before(context, rect, &mut self.document);
        self.core.frame();
        self.core.sync_ui_settings();
        if let Some(preferences) = self.core.preferences.take() {
            context.set_preference_layer(beui::PreferenceSource::Program, preferences);
        }
        if let Some(scale) = self.core.scale.take() {
            context.set_zoom_factor(scale);
        }
        if let Some(share) = self.core.keyboard_share.take() {
            context.software_keyboard().set_share(share);
        }
        if let Some(open) = self.core.inspector_requested.take()
            && open
        {
            self.document.open_inspector();
        }
        let view = self.core.view();
        let owned = self.core.desktop
            && view.screen == ui::Screen::Organization
            && self.core.shell.is_some();
        be_host_desktop::desktop_host::configure(|desktop| desktop.owned = owned);
        let store = self.view;
        compositor::notify();
        beui::native::enter(&mut self.document, || {
            // What the apps did in this frame's `poll` reaches its owners in the document.
            host::deliver();
            display::apply_shown();
            store.set(view);
        });
        #[cfg(target_arch = "wasm32")]
        be_host_runtime::place_screens(
            &be_host_runtime::shown_blits(),
            rect.size(),
            context.pixels_per_point(),
            context.pixels_per_point() / context.native_pixels_per_point(),
            beui::styled::Theme::of(self.document.preferences().theme).background,
        );
        self.document.show(context, rect);
        be_host_runtime::describe(context);
        #[cfg(target_os = "linux")]
        if let Some(lock) = &mut self.core.screen_lock {
            lock.note_drawn(self.document.locked());
        }
        Host::after(context, &mut self.document);
        let commands = ui::take_commands();
        if !commands.is_empty() {
            for command in commands {
                self.core.command(context, command);
            }
            context.request_repaint();
        }
        frame::end(context);
        let timings = self.document.performance().latest().timings;
        performance::record_update(
            started,
            &performance::UpdateTimings {
                interaction: timings.interaction,
                layout: timings.layout,
                paint: timings.paint,
                accessibility: timings.accessibility,
            },
        );
        be_host_runtime::record_pacing();
    }

    fn busy(&self) -> Vec<String> {
        if self.core.error.is_some() {
            return Vec::new();
        }
        let mut reasons = self.core.busy(self.hurried);
        reasons.extend(be_host_runtime::busy());
        reasons.extend(compositor::owes_frame());
        reasons.extend(Host::busy());
        reasons
    }

    fn out_of_step(&self) -> Option<Vec<String>> {
        Some(self.core.out_of_step())
    }

    fn connected(&self) -> Option<bool> {
        Some(be_host_stack::status().connected)
    }

    fn in_step_due(&self) -> Option<std::time::Instant> {
        be_host_stack::modules_due()
    }

    fn environment(&self) -> Vec<(String, String)> {
        Host::environment()
    }

    fn holdable(&self) -> Vec<String> {
        be_host_runtime::app_ids()
    }

    fn drawing(&self) -> bool {
        be_host_runtime::drawing()
    }

    fn request_painting(&mut self) {
        be_host_runtime::request_painting();
    }

    fn other_frames(&mut self) -> Vec<(String, beui::native::FrameTimes)> {
        be_host_runtime::take_steps()
    }

    fn close_requested(&mut self) -> bool {
        self.core.close_requested()
    }

    fn lifecycle(&mut self, change: beui::native::Lifecycle) {
        be_host_stack::lifecycle(match change {
            beui::native::Lifecycle::Background => be_wasm_root_api::Lifecycle::Background,
            beui::native::Lifecycle::Foreground
            | beui::native::Lifecycle::Focused
            | beui::native::Lifecycle::NetworkChanged => be_wasm_root_api::Lifecycle::Foreground,
        });
    }

    fn exiting(&mut self) {
        Host::exiting();
        be_host_runtime::exiting();
        self.core.stop_platform();
        be_host_stack::flush();
        be_host_stack::stop_and_wait();
    }
}

struct HostCore {
    /// The host's own state: the apps in use and the input and display settings (`host.sqlite3`).
    host_state: HostStateStore,
    /// The block stack as the person deals with it: their accounts, organizations, keys and
    /// what they share (be-host-core).
    stack: StackState,
    /// Where the web's host worker tells of a change to the host's files it could not keep.
    #[cfg(target_arch = "wasm32")]
    host_files_failed: Option<host::Mailbox>,
    /// Where the page sends the host's worker what to keep of the host's files.
    #[cfg(target_arch = "wasm32")]
    host_files: Option<host_files::Jobs>,

    #[cfg(not(target_arch = "wasm32"))]
    login_session_mode: bool,
    desktop: bool,
    /// Whether a root guest shows the host in place of its own UI (`--root=APP`): the host
    /// opens no editor of the session's own, which the root embeds (root.rs).
    under_root: bool,
    /// The host's writes to the display settings it applies itself under a root, until the
    /// root's shell takes them at its next frame (`take_display_writes`) and sends them to the
    /// stack the root reaches.
    display_writes: Vec<DisplayWrites>,
    /// Whether the organization's blocks are open under a root but the stack does not list the
    /// session's block yet: the host is busy until it does, so the root shows it.
    root_session_pending: bool,
    /// The blocks the root's editors asked to open (`open-block`), by the app and instance that
    /// asked, until the root's host routes them (root.rs, `open_blocks`).
    root_opens: Vec<(String, be_sdk_api::EditorInstanceId, BlockOpen)>,
    /// The blocks whose editors the root's editors asked to close (`close-editor`), by the app
    /// and instance that asked, until the root's host tells the root (`host.editor-asks`).
    root_closes: Vec<(String, be_sdk_api::EditorInstanceId, Uuid)>,
    /// The dialogs editors asked the shell for under a root (a share, an export), by the block
    /// each is for, until the root's host asks the shell it embeds.
    root_dialogs: Vec<(Uuid, ShellDialog)>,
    /// A local account was just made: its stack's start says so if the browser will not keep
    /// its storage.
    tell_unkept_storage: bool,
    warmed: bool,
    apps_in_use: Vec<String>,
    /// What the host stack changed since the last frame.
    stack_changes: be_host_stack::ChangeWatch,
    /// What a pressed notification's block last waited on (the open organization, how many
    /// there are, the changes unsaved), so it is tried again only when that or the graph
    /// changes.
    #[cfg(any(target_arch = "wasm32", target_os = "android"))]
    pressed_waiting_on: Option<(Option<Uuid>, usize, usize)>,
    /// The organization this device's push endpoint was last registered for.
    #[cfg(any(target_arch = "wasm32", target_os = "android"))]
    push_synced: Option<Uuid>,
    every_session_type: bool,
    shell: Option<Uuid>,
    focus_reports: HashMap<Uuid, editors::FocusReport>,
    /// The artifacts each editor watches (`InstanceEvent::ArtifactWatch`), by its app and
    /// instance: be-host's own, or one a root's app runs, which the root's host hands the
    /// states; with a session of each, and their states as `poll_artifacts` made them last.
    artifacts: be_host_blocks::artifacts::Artifacts<Box<dyn ArtifactSettings>>,
    /// What instances reported that the core acts on: focus, artifact watches, and their
    /// children's commits, dismissals and closes.
    instance_events: Vec<be_host_runtime::Heard>,
    _instance_events: host::Mailbox,
    ui_settings: Option<(beui::PreferenceLayer, u32, u32)>,
    preferences: Option<beui::PreferenceLayer>,
    scale: Option<f32>,
    keyboard_share: Option<f32>,
    input: SettingsSync<InputSettings>,
    display: SettingsSync<DisplaySettings>,
    display_round: Option<u64>,
    block_types: HashMap<Uuid, Uuid>,
    registry: Rc<EditorRegistry>,
    /// The host components this device runs (guides/blocks/hosted.md, "Hosting").
    hosts: hosting::Hosts,
    editors: compositor::OwnedEditors,

    dynamic_artifact_settings: HashMap<Uuid, Vec<u8>>,

    dynamic_artifact_settings_open: Option<Uuid>,

    /// The transfers of blocks between containers its editors asked for.
    transfers: be_host_blocks::transfers::Transfers,
    about_open: bool,
    unsent_open: bool,
    discarding_unsent: Option<Uuid>,
    programs: be_host_desktop::programs::Programs,
    /// Whether closing waits for the person to discard the changes not saved to this device yet,
    /// as be-host's own UI asks (`close_requested`); a root asks itself.
    close_discards: bool,
    /// Blocks opened at a place, which their editors are told once open (`reveal_opened`).
    reveals: be_host_blocks::reveals::Reveals,
    /// Whether the person answered closing already (discarding what is not saved, or nothing to
    /// discard): the next close asks them nothing more, and takes it, so a log out cancelled
    /// asks again. The login session's power, whose log out closes the session's programs
    /// first, is asked on every close all the same.
    discard_answered: bool,
    data_dir: PathBuf,
    #[cfg(not(target_arch = "wasm32"))]
    _handoffs: Option<host::Mailbox>,
    error: Option<String>,
    pending_error_action: Option<ErrorAction>,
    inspector_requested: Option<bool>,
    #[cfg(target_os = "linux")]
    login_session: Option<login_session::LoginSession>,
    #[cfg(target_os = "linux")]
    screen_lock: Option<login_session::ScreenLock>,
    #[cfg(target_os = "linux")]
    power: login_session::Power,
    #[cfg(target_os = "linux")]
    published_power: Option<be_sdk_api::PowerAvailability>,
    #[cfg(target_os = "linux")]
    media: Option<media::Media>,
    #[cfg(target_os = "linux")]
    notifications: Option<notifications::Notifications>,
    #[cfg(target_os = "linux")]
    screenshots: Option<screenshot::Screenshots>,
    #[cfg(target_os = "linux")]
    tray: Option<tray::Tray>,
    #[cfg(target_os = "linux")]
    wifi: Option<wifi::Wifi>,
    /// UPower's word on mains power, for a login session's `rest` (`run_rest`).
    #[cfg(target_os = "linux")]
    battery: Option<battery::Battery>,
    /// What a login session last told the stack of the device (`be_host_stack::set_rest`): not
    /// on power until UPower answers, which it does at once when it is not there.
    #[cfg(target_os = "linux")]
    rest: Rc<std::cell::Cell<be_host_stack::Rest>>,
}

thread_local! {
    static DESK: host::Desk<HostCore> = host::Desk::default();
}

fn desk() -> host::Desk<HostCore> {
    DESK.with(|desk| *desk)
}

/// Writes to the display settings, each to a layer.
type DisplayWrites = Vec<(
    be_block_content::SettingsLayer,
    be_host_core::held_settings::LayerWrite<DisplaySettings>,
)>;

/// What discarding the changes not saved to this device yet would be for, which be-host's own
/// UI asks the person to confirm.
enum PendingDestructiveAction {
    ChooseOrganization,
    Close,
}

/// be-host runs its transfers on the types it knows its blocks by, and shows an Unlink's copy
/// as it shows a block an editor opens.
impl be_host_blocks::transfers::TransferHost for HostCore {
    fn block_type_of(&self, block: Uuid) -> Option<Uuid> {
        HostCore::block_type_of(self, block)
    }

    fn remember_type(&mut self, block: Uuid, block_type: Uuid) {
        self.block_types.insert(block, block_type);
    }

    fn show_copy(&mut self, container: Uuid, copy: Uuid, block_type: Uuid) {
        self.show_block(
            Some(container),
            BlockOpen {
                id: copy,
                block_type,
                via: Some(container),
                editor: None,
                at: None,
            },
        );
    }
}

/// Does a `UiCommand` that only the block stack's state does, which `HostCore::command`
/// hands it: as a root's `StackState::core_command` does, with the same `StackState` methods.
fn stack_command(stack: &mut StackState, command: UiCommand) {
    match command {
        UiCommand::OpenAccount(key) => stack.open_account_by_key(&key, false),
        UiCommand::ChooseOrganization(key) => stack.open_account_by_key(&key, true),
        UiCommand::LogOut(key) => stack.log_out(&key),
        UiCommand::LogOutCurrent => stack.log_out_current(),
        UiCommand::ConfirmRemoveAccount => stack.confirm_remove_account(),
        UiCommand::CancelRemoveAccount => stack.removing_account = None,
        UiCommand::SwitchAccount | UiCommand::ManageAccounts => stack.choose_account(),
        UiCommand::OpenAddAccount => stack.open_add_account(),
        UiCommand::SubmitAccount(form) => stack.submit_account(form),
        UiCommand::CheckLoginNow => stack.book.check_sign_in(),
        UiCommand::CloseAddAccount => stack.close_add_account(),
        UiCommand::RetryAccount => stack.retry_account(),
        UiCommand::ReauthSubmit => stack.begin_reauth_request(),
        UiCommand::ReauthLogOut => stack.reauth_log_out(),
        UiCommand::ReauthClose => stack.close_reauth(),
        UiCommand::ReloadOrganizations => stack.reload_organizations(),
        UiCommand::OpenOrganization(id) => {
            stack.open_listed(id);
        }
        UiCommand::CreateOrganization(name) => stack.create_organization(name),
        UiCommand::OpenInvite(text) => stack.open_invite(&text),
        UiCommand::JoinInvited => stack.join_invited(),
        UiCommand::CancelJoin => stack.joining = None,
        UiCommand::InviteMember => stack.invite_member(),
        UiCommand::OpenInvitations => stack.invitations.show(),
        UiCommand::CloseInvitations => stack.invitations.close(),
        UiCommand::RevokeInvitation(link) => stack.invitations.revoke(link),
        UiCommand::CloseInvite => stack.invitations.close_invite(),
        UiCommand::OpenMembers => stack.members.show(),
        UiCommand::CloseMembers => stack.members.close(),
        UiCommand::SetMemberRole(account, role) => stack.members.set_role(account, role),
        UiCommand::RemoveMember(account) => stack.members.ask_remove(account),
        UiCommand::ConfirmRemoveMember => stack.members.confirm_remove(),
        UiCommand::CancelRemoveMember => stack.members.cancel_remove(),
        UiCommand::OpenAgents => stack.open_agents(),
        UiCommand::CloseAgents => stack.close_agents(),
        UiCommand::CreateAgent(name) => stack.create_agent(name),
        UiCommand::RemoveAgent(account) => stack.remove_agent(account),
        // A local account has no server, so no contacts and no share links.
        UiCommand::OpenContacts
        | UiCommand::OpenContactLink(_)
        | UiCommand::OpenShareLinks
        | UiCommand::OpenShareLink(_)
            if !stack.has_server() => {}
        UiCommand::OpenContacts => stack.contacts.show(),
        UiCommand::CloseContacts => stack.contacts.close(),
        UiCommand::NewContactLink => stack.contacts.new_link(),
        UiCommand::OpenContactLink(text) => stack.open_contact_link(&text),
        UiCommand::AcceptContact => stack.contacts.accept(),
        UiCommand::DeclineContact => stack.contacts.decline(),
        UiCommand::RemoveContact(account) => stack.contacts.ask_remove(account),
        UiCommand::ConfirmRemoveContact => stack.contacts.confirm_remove(),
        UiCommand::CancelRemoveContact => stack.contacts.cancel_remove(),
        UiCommand::OpenShareLinks => stack.share_links.show(),
        UiCommand::CloseShareLinks => stack.share_links.close(),
        UiCommand::OpenShareLink(text) => stack.open_share_link(&text),
        UiCommand::AcceptShareLink => stack.share_links.accept(),
        UiCommand::DeclineShareLink => stack.share_links.decline(),
        UiCommand::ConfirmLeave(shown) => stack.confirm_leave(shown),
        UiCommand::CancelLeave => stack.cancel_leave(),
        UiCommand::ConfirmRecovery(words) => stack.confirm_recovery(&words),
        UiCommand::NewRecoveryPhrase => stack.keys.replace_recovery(),
        UiCommand::CancelRecovery => stack.keys.cancel_replacing(),
        UiCommand::UnlockWithPhrase(phrase) => stack.unlock_with_phrase(&phrase),
        UiCommand::StartPairing => stack.start_pairing(),
        UiCommand::ApprovePairing(from, code) => stack.approve_pairing(from, code),
        UiCommand::CancelPairing => stack.keys.cancel_pairing(),
        UiCommand::DismissPairing(from) => stack.dismiss_pairing(from),
        _ => debug_assert!(false, "HostCore::command does the rest itself"),
    }
}

impl HostCore {
    /// The block stack's state's `resume_organization`, with what it asks of the host done.
    fn resume_organization(&mut self) {
        self.stack.resume_organization();
        self.hear_stack();
    }

    /// Delivers the letters that came: the block stack's state's first, the host doing what each
    /// asked of it before the next is taken, then the host's own. What the state asks outside a
    /// letter (a command, a call the host makes) the host hears right after that call
    /// (`hear_stack`), not here.
    fn deliver_letters(&mut self) {
        be_host_core::desk().deliver_within(self, |core| &mut core.stack, HostCore::hear_stack);
        desk().deliver(self);
    }

    /// Opens the browser sign-in's page at `url` in the person's browser, showing why it could
    /// not as adding the account's error. A login session's own sign-in shows the page itself,
    /// so it opens none.
    fn open_page(&mut self, url: &str) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.login_session_mode {
            return;
        }
        self.stack.book.error = platform::open_browser(url).err();
    }

    /// Opens the page the root asked to open (`host.open-page`): a browser sign-in's as its own
    /// Open browser does (`open_page`), any other as an app's link, which a notice offers where
    /// the browser blocked it, and why it could not open one a notice says.
    fn open_root_page(&mut self, url: &str, sign_in: bool) {
        if sign_in {
            self.open_page(url);
        } else if let Err(error) = platform::open_link(url) {
            notices::report(error);
        }
    }

    /// Does what the block stack's state asked of the host since it was last heard.
    fn hear_stack(&mut self) {
        for event in std::mem::take(&mut self.stack.events) {
            match event {
                StackEvent::OrganizationOpened => self.organization_opened(),
                StackEvent::AccountSwitched => self.account_switched(),
                StackEvent::LocalAccountAdded => self.tell_unkept_storage = true,
                #[cfg(not(target_arch = "wasm32"))]
                StackEvent::SignInPage(url) => self.open_page(&url),
                // The browser's page signs in on its own tab.
                #[cfg(target_arch = "wasm32")]
                StackEvent::SignInPage(url) => drop(url),
                StackEvent::SignedOut { url, token, last } => self.sign_out(url, token, last),
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn new(storage_root: Option<PathBuf>) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let data_dir = storage_root
            .or_else(storage_dir)
            .ok_or_else(|| io::Error::other("application-data directory is unavailable"))?;
        std::fs::create_dir_all(&data_dir)?;
        panic_guard::report_in(&data_dir);
        // V8's code cache is the process's: only its own be-host keeps it, not one a test runs
        // beside it (`be_host_base::shell`).
        if be_host_base::shell::current() == be_host_base::shell::PROCESS {
            be_host_runtime::cache_code_in(data_dir.join("code-cache"));
        }
        let host_state = HostStateStore::open(data_dir.join(host_state::HOST_STATE_FILE))?;
        let accounts = AccountStore::open(data_dir.join(host_state::ACCOUNTS_FILE))?;
        let mut core = Self::with_state(host_state, accounts)?;
        core.stack.workspaces =
            workspaces::WorkspaceCache::open(&data_dir, core.stack.book.accounts());
        core.programs.keep_files_in(data_dir.join("files"));
        core.data_dir = data_dir;
        Ok(core)
    }

    /// With what the host's worker read of its files (`host_files::open`), and the mailbox it
    /// tells of a change it could not keep.
    #[cfg(target_arch = "wasm32")]
    fn new(
        host_state: HostStateStore,
        accounts: AccountStore,
        workspaces: workspaces::WorkspaceCache,
        jobs: Option<host_files::Jobs>,
        failures: Option<host::Mailbox>,
    ) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let mut core = Self::with_state(host_state, accounts)?;
        core.host_files = jobs;
        core.host_files_failed = failures;
        core.stack.workspaces = workspaces;
        core.data_dir = PathBuf::from(WEB_DATA_DIR);
        Ok(core)
    }

    /// A change to the host's files the web's host worker could not keep (out of space, a
    /// failed write), shown as a host error, as a write that fails in place is.
    #[cfg(target_arch = "wasm32")]
    fn host_files_failed(&mut self, unkept: host_files::Unkept) {
        notices::report(format!(
            "This device could not save {}: the page will undo it when it reloads ({}).",
            unkept.what, unkept.error
        ));
    }

    fn with_state(
        host_state: HostStateStore,
        store: AccountStore,
    ) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let stack = StackState::open(store)?;
        let registry = Rc::new(EditorRegistry::new());
        let editors = compositor::OwnedEditors::install(Rc::clone(&registry), stack.client);
        let mut core = Self {
            host_state,
            stack,
            #[cfg(target_arch = "wasm32")]
            host_files_failed: None,
            #[cfg(target_arch = "wasm32")]
            host_files: None,
            #[cfg(not(target_arch = "wasm32"))]
            login_session_mode: false,
            desktop: false,
            under_root: false,
            display_writes: Vec::new(),
            root_session_pending: false,
            root_opens: Vec::new(),
            root_closes: Vec::new(),
            root_dialogs: Vec::new(),
            tell_unkept_storage: false,
            warmed: false,
            apps_in_use: Vec::new(),
            stack_changes: be_host_stack::ChangeWatch::new(),
            #[cfg(any(target_arch = "wasm32", target_os = "android"))]
            pressed_waiting_on: None,
            #[cfg(any(target_arch = "wasm32", target_os = "android"))]
            push_synced: None,
            every_session_type: false,
            shell: None,
            focus_reports: HashMap::new(),
            artifacts: Default::default(),
            instance_events: Vec::new(),
            _instance_events: {
                let (mailbox, post) = desk().mailbox(HostCore::instance_heard);
                be_host_runtime::listen(None, post);
                mailbox
            },
            ui_settings: None,
            preferences: None,
            scale: None,
            keyboard_share: None,
            input: SettingsSync::default(),
            display: SettingsSync::default(),
            display_round: None,
            block_types: HashMap::new(),
            registry,
            hosts: hosting::Hosts::default(),
            editors,
            dynamic_artifact_settings: HashMap::new(),
            dynamic_artifact_settings_open: None,
            transfers: Default::default(),
            about_open: false,
            unsent_open: false,
            discarding_unsent: None,
            programs: be_host_desktop::programs::Programs::default(),
            close_discards: false,
            reveals: be_host_blocks::reveals::Reveals::default(),
            discard_answered: false,
            data_dir: PathBuf::new(),
            #[cfg(not(target_arch = "wasm32"))]
            _handoffs: None,
            error: None,
            pending_error_action: None,
            inspector_requested: None,
            #[cfg(target_os = "linux")]
            login_session: None,
            #[cfg(target_os = "linux")]
            screen_lock: None,
            #[cfg(target_os = "linux")]
            power: login_session::Power::default(),
            #[cfg(target_os = "linux")]
            published_power: None,
            #[cfg(target_os = "linux")]
            media: None,
            #[cfg(target_os = "linux")]
            notifications: None,
            #[cfg(target_os = "linux")]
            screenshots: None,
            #[cfg(target_os = "linux")]
            tray: None,
            #[cfg(target_os = "linux")]
            wifi: None,
            #[cfg(target_os = "linux")]
            battery: None,
            #[cfg(target_os = "linux")]
            rest: Rc::new(std::cell::Cell::new(be_host_stack::Rest {
                away: false,
                on_power: false,
            })),
        };
        core.resume_organization();
        be_host_base::push_device::publish();
        Ok(core)
    }

    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
    fn run_as_desktop(&mut self) {
        self.run_desktop_shell();
        #[cfg(target_os = "linux")]
        {
            memory::start();
            self.start_screen_lock();
            if self.notifications.is_none() {
                self.notifications = Some(notifications::Notifications::start());
            }
            if self.tray.is_none() {
                self.tray = Some(tray::Tray::start());
            }
            if self.screenshots.is_none() {
                self.screenshots = Some(screenshot::Screenshots::start(
                    be_host_desktop::desktop_host::screenshot,
                ));
            }
        }
    }

    /// Makes the desktop shell the session's editor, its bars shown, without the desktop's OS
    /// services, which `run_as_desktop` starts too.
    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
    fn run_desktop_shell(&mut self) {
        self.desktop = true;
        be_host_runtime::run_as_desktop(true);
        self.stack.root_settings = root_settings::RootSettings::new(be_block::DESKTOP_EDITOR);
        be_host_base::watches::publish::<be_sdk_api::DesktopBarWatch>(&true);
        #[cfg(windows)]
        be_host_base::watches::publish::<be_sdk_api::SuperKeptWatch>(&true);
    }

    /// Starts what the host keeps of the platform once its window opened (the plan's What the
    /// host keeps), under be-host's own UI and under a root alike: the input devices and the
    /// displays, the login session on a seat it owns, and the settings each was left with.
    fn start_platform(&mut self, setup: &beui::native::Setup) {
        input::start(setup);
        #[cfg(target_os = "linux")]
        if let Some(problems) = setup.get::<beui_platform_drm::Problems>() {
            problems.listen(notices::report);
        }
        #[cfg(target_os = "linux")]
        if self.login_session.is_none() && login_session::owns_a_seat(setup) {
            self.login_session = Some(login_session::LoginSession::start(
                desk().mailbox(HostCore::logind_heard),
            ));
            self.power.log_in();
            login_session::export_environment(Host::environment());
        }
        display::start(setup);
        be_host_desktop::remap::load_cached(self.host_state.remapper().unwrap_or_else(|error| {
            eprintln!("be-host: the input remapper kept for this session was not read: {error}");
            None
        }));
        self.input.boot(&self.host_state);
        self.display.boot(&self.host_state);
        display::boot(&self.host_state);
    }

    /// Stops what `start_platform` and the desktop's OS services started, as the window closes.
    fn stop_platform(&mut self) {
        display::stop();
        #[cfg(target_os = "linux")]
        {
            self.media = None;
            self.notifications = None;
            self.tray = None;
            self.login_session = None;
        }
    }

    #[cfg(target_os = "linux")]
    fn start_screen_lock(&mut self) {
        if self.screen_lock.is_none() {
            self.screen_lock = Some(login_session::ScreenLock::start());
        }
    }

    #[cfg(target_os = "linux")]
    fn run_notifications(&mut self) {
        if let Some(notifications) = &mut self.notifications {
            notifications.frame();
        }
        if let Some(tray) = &mut self.tray {
            tray.frame();
        }
    }

    #[cfg(target_os = "linux")]
    fn take_power_request(&mut self) {
        self.run_media();
        self.run_wifi();
        display::run_epaper();
        display::run_screen_input();
        input::run_layout_requests();
    }

    #[cfg(target_os = "linux")]
    fn request_power(&mut self, action: be_sdk_api::PowerAction, trigger: login_session::Trigger) {
        match action {
            be_sdk_api::PowerAction::Lock => {
                if let Some(lock) = &mut self.screen_lock {
                    lock.lock(trigger);
                }
            }
            action => {
                self.power.request(
                    action,
                    &mut login_session::Live::of(self.login_session.as_ref()),
                );
                host::request_repaint();
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn run_power(&mut self, locked: bool) {
        let request = be_host_base::watches::take_calls(be_sdk_api::requested::power).pop();
        if let Some(action) = request
            && self
                .published_power
                .is_some_and(|power| power.allows(action))
        {
            self.request_power(action, login_session::Trigger::Menu);
        }
        for answer in be_host_base::watches::take_calls(be_sdk_api::requested::ending_answer) {
            self.power.answer(answer);
        }
        let mut availability = self.power.availability();
        availability.lock = !locked;
        if self.published_power != Some(availability) {
            self.published_power = Some(availability);
            be_host_base::watches::publish::<be_sdk_api::PowerWatch>(&availability);
        }
        self.power
            .frame(&mut login_session::Live::of(self.login_session.as_ref()));
    }

    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
    fn hear_handoffs(&mut self, instance: instance::Instance) {
        let (mailbox, post) = desk().mailbox(Self::handed_over);
        self._handoffs = Some(mailbox);
        instance.serve(move |handoff| post.send(handoff));
    }

    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
    fn handed_over(&mut self, handoff: instance::Handoff) {
        if handoff.dev_workspace {
            self.open_dev_workspace(None, None);
        }
        host::raise_window();
        host::request_repaint();
    }

    #[cfg(target_os = "linux")]
    fn logind_heard(&mut self, event: login_session::LogindEvent) {
        if let (Some(login_session), Some(lock)) = (&mut self.login_session, &mut self.screen_lock)
        {
            login_session.heard(event, lock, &mut self.power);
        }
        host::request_repaint();
    }

    #[cfg(target_os = "linux")]
    fn run_screen_lock(&mut self) {
        let Some(lock) = &mut self.screen_lock else {
            // Without its lock the session still ends as it was
            // asked to: its programs' windows closed first (`close_requested`).
            self.power
                .frame(&mut login_session::Live::of(self.login_session.as_ref()));
            return;
        };
        lock.frame();
        if Host::take_lock_due() {
            lock.lock(login_session::Trigger::Idle);
        }
        if let Some(login_session) = &mut self.login_session {
            login_session.frame(lock);
        }
        let locked = lock.locked();
        self.run_rest(locked);
        Host::set_locked(locked);
        be_host_desktop::remap::set_locked(locked);
        be_host_base::watches::publish::<be_sdk_api::ScreenLockedWatch>(&locked);
        self.run_power(locked);
    }

    /// Tells the stack whether the device is at rest (`be_host_stack::Rest`): a login session's
    /// person is away while its screen is locked or its screens are off for want of input, and
    /// its power is UPower's, told as it changes. A windowed host tells nothing, so that work
    /// waits on the stack's own idleness there.
    #[cfg(target_os = "linux")]
    fn run_rest(&mut self, locked: bool) {
        if self.login_session.is_none() {
            return;
        }
        let first = self.battery.is_none();
        if first {
            let rest = Rc::clone(&self.rest);
            self.battery = Some(battery::Battery::start(move |on_power| {
                let told = be_host_stack::Rest {
                    on_power,
                    ..rest.get()
                };
                rest.set(told);
                be_host_stack::set_rest(told);
            }));
        }
        let away = locked || Host::idle();
        if first || self.rest.get().away != away {
            let told = be_host_stack::Rest {
                away,
                ..self.rest.get()
            };
            self.rest.set(told);
            be_host_stack::set_rest(told);
        }
    }

    #[cfg(target_os = "linux")]
    fn lock_view(&self) -> ui::LockView {
        let Some(lock) = &self.screen_lock else {
            return ui::LockView::default();
        };
        let state = lock.state();
        let offered = self.power.availability();
        ui::LockView {
            available: true,
            locked: state.locked,
            busy: state.busy,
            error: state.error,
            user: lock.user().to_owned(),
            power: [
                be_sdk_api::PowerAction::Suspend,
                be_sdk_api::PowerAction::Restart,
                be_sdk_api::PowerAction::PowerOff,
            ]
            .into_iter()
            .filter(|action| offered.allows(*action))
            .collect(),
        }
    }

    #[cfg(target_os = "linux")]
    fn run_media(&mut self) {
        let requests = be_host_base::watches::take_calls(be_sdk_api::requested::media);
        if self.media.is_none()
            && (!requests.is_empty() || be_host_base::watches::watched::<be_sdk_api::MediaWatch>())
        {
            self.media = Some(media::Media::start());
        }
        let Some(media) = &mut self.media else {
            return;
        };
        for request in requests {
            media.request(request);
        }
    }

    #[cfg(target_os = "linux")]
    fn run_wifi(&mut self) {
        let requests = be_host_base::watches::take_calls(be_sdk_api::requested::wifi);
        if self.wifi.is_none()
            && (!requests.is_empty() || be_host_base::watches::watched::<be_sdk_api::WifiWatch>())
        {
            self.wifi = Some(wifi::Wifi::start());
        }
        let Some(wifi) = &mut self.wifi else {
            return;
        };
        for request in requests {
            wifi.request(request);
        }
    }

    /// Why a driver should wait: the host's own work and the block store's, nothing once an
    /// error screen waits for a person. `hurried` as for `be_host_stack::busy`.
    fn busy(&self, hurried: bool) -> Vec<String> {
        let mut reasons = self.own_busy();
        if self.error.is_none() {
            reasons.extend(be_host_stack::busy(hurried));
        }
        reasons
    }

    /// Why the open workspace is not in step with its server (drive's `synced`).
    fn out_of_step(&self) -> Vec<String> {
        if let Some(error) = &self.error {
            return vec![format!("the host shows an error: {error:?}")];
        }
        if self.stack.keys.needs_unlock(self.stack.identity) {
            return vec!["this device waits to be unlocked with the account's key".to_owned()];
        }
        if self.stack.organization.is_none() {
            return vec!["no workspace is open".to_owned()];
        }
        be_host_stack::unsynced()
    }

    /// The host's own reasons to be busy, apart from the block store's, which is shared by
    /// everything in the process and works on its own schedule.
    fn own_busy(&self) -> Vec<String> {
        if self.error.is_some() {
            return Vec::new();
        }
        let signing_in = self
            .stack
            .book
            .signing_in()
            .is_some_and(|signing_in| signing_in.browser.is_none());
        [
            (signing_in, "an account request is pending"),
            (
                self.stack.pending_organization_request.is_some(),
                "an organization request is pending",
            ),
            self.transfers.busy()[0],
            self.transfers.busy()[1],
            self.transfers.busy()[2],
            (
                // Its exporter's answer arrives as an event, which wakes the host for it.
                self.artifacts
                    .sessions()
                    .any(|session| session.regenerating()),
                "an artifact is being made again",
            ),
            (
                self.session_ending(),
                "the session waits for its programs' windows to close",
            ),
            (
                // A device of the account without its key waits on the unlock screen for a
                // person (or a test) to pair it, which is not work left to do.
                self.stack.dev_workspace
                    && self.stack.organization.is_none()
                    && !self.stack.keys.needs_unlock(self.stack.identity),
                "the dev workspace has yet to open",
            ),
        ]
        .into_iter()
        .filter_map(|(busy, reason)| busy.then_some(reason))
        .map(str::to_owned)
        .collect()
    }

    /// Whether the session is ending (be-host closing, logging out or powering off), which
    /// waits for its programs' windows to close first.
    fn session_ending(&self) -> bool {
        #[cfg(target_os = "linux")]
        return self.power.ending();
        #[cfg(not(target_os = "linux"))]
        false
    }

    /// Signs in to the dev workspace's account: a local account, made on this device if there is
    /// none, or at `remote_url` with `token` when given (a test's server issues one per device of
    /// an account, crates/be-host-tests), and otherwise through the browser.
    #[cfg(not(target_os = "android"))]
    fn open_dev_workspace(&mut self, remote_url: Option<String>, token: Option<String>) {
        self.stack.open_dev_workspace(remote_url, token);
        self.hear_stack();
    }

    /// Opens `organization`: the block stack's state opens it, and what the host held for the
    /// one open before goes.
    #[cfg(any(target_arch = "wasm32", target_os = "android"))]
    fn open_organization(&mut self, organization: be_block_protocol::Organization) {
        self.stack.open_organization(organization);
        self.hear_stack();
    }

    /// Signs out at `url` the account signed in with `token`, the `last` the device keeps.
    fn sign_out(&self, url: String, token: String, last: bool) {
        #[cfg(target_arch = "wasm32")]
        web_push::sign_out(url, token, last);
        #[cfg(target_os = "android")]
        android_push::sign_out(&self.stack.store, url, token, last);
        #[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
        {
            let _ = last;
            platform::spawn_request(async move {
                let _ = be_host_stack::accounts::logout(url, token, None).await;
            });
        }
    }

    /// Lets go of what the host held for the organization open before another opened.
    fn organization_opened(&mut self) {
        self.focus_reports.clear();
        self.artifacts.clear();
        be_host_stack::stop();
        self.block_types.clear();
        self.registry = Rc::new(EditorRegistry::new());
        self.editors.reset(Rc::clone(&self.registry));
        self.dynamic_artifact_settings.clear();
        self.dynamic_artifact_settings_open = None;
        offline_choice::forget();
        be_host_stack::unread::forget();
        self.shell = None;
        self.input.set_layers(Default::default());
        self.display.set_layers(Default::default());
    }

    /// Signs in to `account`: the block stack's state switches to it, and what the host held
    /// for the account before goes.
    fn switch_account(&mut self, account: Account) {
        self.stack.switch_account(account);
        self.hear_stack();
    }

    /// Lets go of what the host held for the account signed in before another was.
    fn account_switched(&mut self) {
        // What it held for the organization open goes, as when another opens.
        self.organization_opened();
        self.transfers.forget_moves();
        self.about_open = false;
        self.unsent_open = false;
        self.discarding_unsent = None;
        self.close_discards = false;
        self.discard_answered = false;
    }

    /// Whether the window may close as far as the login session's power says: in a login
    /// session its log out (or close) closes the session's programs first, and the window once
    /// they did.
    fn power_allows_close(&mut self) -> bool {
        #[cfg(target_os = "linux")]
        if !self
            .power
            .close(&mut login_session::Live::of(self.login_session.as_ref()))
        {
            host::request_repaint();
            return false;
        }
        true
    }

    /// Holds the session open while the person is asked about changes not saved yet.
    fn stay_open(&mut self) {
        #[cfg(target_os = "linux")]
        self.power.stay();
        host::request_repaint();
    }

    /// Whether be-host's own UI closes now, else asks the person to discard the changes not
    /// saved yet (`close_discards`). Under a root, the root asks (`RootShell::close_requested`).
    fn close_requested(&mut self) -> bool {
        let discard_answered = std::mem::take(&mut self.discard_answered);
        match closing::close_answer(
            || self.power_allows_close(),
            discard_answered,
            || be_host_stack::flush() != 0,
        ) {
            closing::CloseAnswer::Wait => false,
            closing::CloseAnswer::Close => true,
            closing::CloseAnswer::Ask => {
                eprintln!("be-host: closing waits on the person, as changes are unsaved");
                self.stay_open();
                self.close_discards = true;
                false
            }
        }
    }

    /// What discarding unsaved changes would be for, while be-host's own UI asks the person.
    fn pending_discard(&self) -> Option<PendingDestructiveAction> {
        match (self.close_discards, self.stack.switch_discards) {
            (true, _) => Some(PendingDestructiveAction::Close),
            (false, true) => Some(PendingDestructiveAction::ChooseOrganization),
            (false, false) => None,
        }
    }

    fn discard(&mut self) {
        if std::mem::take(&mut self.close_discards) {
            self.discard_answered = true;
            // Through the login session's power still: closing the window outright would exit
            // without logging out.
            ui::send(ui::UiCommand::CloseApp);
        } else {
            self.stack
                .core_command(be_wasm_root_api::CoreCommand::ConfirmDiscard);
        }
    }

    fn block_type_of(&self, id: Uuid) -> Option<Uuid> {
        self.block_types.get(&id).copied().or_else(|| {
            be_host_stack::node(id)
                .map(|node| node.content_type)
                .or_else(|| self.with_editor(id, |editor| editor.block_type()))
        })
    }

    /// Does `act` with its transfers, itself the host that runs them. They are taken out while
    /// `act` runs, so nothing it reaches (a `TransferHost` method) may read them, as `busy` does.
    fn transfer<R>(
        &mut self,
        act: impl FnOnce(&mut be_host_blocks::transfers::Transfers, &mut Self) -> R,
    ) -> R {
        let mut transfers = std::mem::take(&mut self.transfers);
        let done = act(&mut transfers, self);
        self.transfers = transfers;
        done
    }

    fn editor_access_ceiling(&self, id: Uuid) -> Access {
        editors::editor_access_ceiling(id)
    }

    fn editor_access(&self, id: Uuid) -> Access {
        let ceiling = self.editor_access_ceiling(id);
        be_host_stack::simulated_access(id).map_or(ceiling, |chosen| chosen.min(ceiling))
    }

    fn forget_dynamic_artifact_dialogs(&mut self, id: Uuid) {
        self.dynamic_artifact_settings.remove(&id);
        if self.dynamic_artifact_settings_open == Some(id) {
            self.dynamic_artifact_settings_open = None;
        }
    }

    /// The block of the session this device shows, made with what it needs (My files, Unfiled,
    /// this device's profile) if it has not been yet.
    fn ensure_session(&mut self) -> Option<Uuid> {
        let class = device_class();
        self.stack
            .ensure_session(class, be_host_core::root_settings::device_name(class))
    }

    /// The app and editor that show `shown`'s block in a root, and the block as it is opened:
    /// the editor and view block its placement names, else the session's own editor for the
    /// session's block, which it views (`view_block`), else its type's default editor. Why
    /// not, when the block is not listed, the person may neither view nor join it, or no app
    /// edits its type.
    fn editor_of(
        &self,
        shown: &be_wasm_root_api::ShownBlock,
    ) -> Result<
        (
            std::sync::Arc<be_sdk_manifest::AppManifest>,
            Uuid,
            editors::Opened,
        ),
        String,
    > {
        let block = Uuid::from_bytes(shown.block);
        let node = be_host_stack::node(block).ok_or("no block of that id is listed")?;
        // A block this account may only join opens its editor as a Join member, with no
        // content, as under be-host's own UI (guides/blocks/hosted.md).
        if !be_host_stack::access(block).can_join() {
            return Err("the person may neither view nor join the block".to_owned());
        }
        let shell = match self.stack.showing == Some(block) {
            true => self.stack.root_settings.session_editor(block),
            false => None,
        };
        let named = shown.editor.map(Uuid::from_bytes);
        let opened = editors::Opened {
            id: block,
            block_type: node.content_type,
            view_block: match shown.view_block {
                Some(view_block) => Some(Uuid::from_bytes(view_block)),
                None => shell.map(|_| block),
            },
        };
        let (app, editor) = self
            .registry
            .editor_app(opened, named.or(shell))
            .ok_or("no app edits the block's type")?;
        Ok((app, editor, opened))
    }

    fn ensure_shell(&mut self) -> Option<Uuid> {
        let id = self.ensure_session()?;
        if self.shell.is_some_and(|previous| previous != id) {
            self.stop_shell();
        }
        let shell_editor = self.stack.root_settings.session_editor(id)?;
        let view_type = be_host_stack::node(id)?.content_type;
        self.block_types.insert(id, view_type);
        let open_as = self
            .editors
            .with(|open| open.get(&id).and_then(AppEditor::editor_id));
        if open_as != Some(shell_editor) {
            let opened = editors::Opened {
                id,
                block_type: view_type,
                view_block: Some(id),
            };
            let editor = self.registry.open_with(opened, Some(shell_editor));
            if let Some(missing) = ShellRequest::ROUTED
                .into_iter()
                .find(|request| !editor.accepts(*request))
            {
                eprintln!("the shell editor does not accept {missing:?} requests");
            }
            let replaced = self.editors.with(|open| open.insert(id, editor));
            drop(replaced);
        }
        self.shell = Some(id);
        Some(id)
    }

    fn stop_shell(&mut self) {
        let Some(previous) = self.shell.take() else {
            return;
        };
        let open: Vec<Uuid> = self.editors.with(|open| open.keys().copied().collect());
        for editor in open {
            self.close_editor(editor);
        }
        self.block_types.remove(&previous);
        compositor::set_shell(None);
        be_host_runtime::set_shell(None);
    }

    fn watch_shell(&mut self) {
        let stopped = be_host_runtime::take_stopped();
        let Some(shell) = self.shell else {
            return;
        };
        let app = self
            .with_editor(shell, |editor| {
                editor.app().map(|app| app.identity.id.clone())
            })
            .flatten();
        let Some(app) = app.filter(|app| stopped.contains(app)) else {
            return;
        };
        self.stop_shell();
        be_host_runtime::kill(&app);
        self.stack.choosing_session = true;
    }

    fn handler_for(&self, from: Option<Uuid>, request: ShellRequest) -> Option<Uuid> {
        be_host_blocks::placing::handler(
            from,
            self.shell,
            |id| self.with_editor(*id, |editor| editor.accepts(request)) == Some(true),
            |id| self.editors.parent_of(*id),
        )
    }

    fn show_dialog(&mut self, from: Option<Uuid>, id: Uuid, dialog: ShellDialog) {
        // Under a root the shell is the session's editor the root embeds, which the root's host
        // asks (`serving::serve_editors`).
        if self.under_root {
            self.root_dialogs.push((id, dialog));
            return;
        }
        match self.handler_for(from, ShellRequest::Dialog) {
            Some(handler) => {
                self.with_editor(handler, |handler| handler.show_dialog(id, dialog));
            }
            None => eprintln!("be-host: no shell is open to show {dialog:?} for block {id}"),
        }
    }

    fn show_panel(&mut self, panel: HostPanel) {
        if let Some(shell) = self.shell {
            self.with_editor(shell, |shell| shell.show_panel(panel));
        }
    }

    /// Opens the blocks notifications named that were pressed, switching to their
    /// organization first. One that cannot open yet (the organization or the block is not
    /// loaded, or changes are unsaved) is held until the organizations, the graph or the
    /// unsaved changes change, and dropped after `pressed_notifications::OPENING_PATIENCE`.
    #[cfg(any(target_arch = "wasm32", target_os = "android"))]
    fn open_pressed_notifications(&mut self, changes: &be_host_stack::Changes) {
        let waiting = |host: &Self| {
            (
                host.stack
                    .organization
                    .as_ref()
                    .map(|organization| organization.id),
                host.stack.organizations.len(),
                be_host_stack::status().unsaved,
            )
        };
        if !pressed_notifications::has_openings()
            || (!changes.graph && self.pressed_waiting_on == Some(waiting(self)))
        {
            return;
        }
        self.pressed_waiting_on = None;
        for opening in pressed_notifications::take_openings() {
            if opening.pressed.elapsed() > pressed_notifications::OPENING_PATIENCE {
                continue;
            }
            let now = waiting(self);
            if now.0 != Some(opening.organization) {
                // A block of another organization opens it first, unless that would discard
                // changes not saved yet, which the organization menu asks about instead: it
                // waits for them to be saved.
                let other = self
                    .stack
                    .organizations
                    .iter()
                    .find(|organization| organization.id == opening.organization)
                    .cloned();
                match other {
                    Some(other) if now.2 == 0 => {
                        self.open_organization(other);
                        pressed_notifications::hold(opening);
                    }
                    // The organizations are listed and it is not among them: the person
                    // is not a member, so there is nothing to open.
                    None if !self.stack.organizations.is_empty() => {}
                    _ => {
                        pressed_notifications::hold(opening);
                        self.pressed_waiting_on = Some(now);
                    }
                }
                continue;
            }
            let Some(node) = be_host_stack::node(opening.block) else {
                pressed_notifications::hold(opening);
                self.pressed_waiting_on = Some(now);
                continue;
            };
            self.show_block(
                None,
                BlockOpen {
                    id: opening.block,
                    block_type: node.content_type,
                    via: None,
                    editor: None,
                    at: None,
                },
            );
        }
    }

    /// Registers this device's push endpoint for each organization as it is opened, once it
    /// connects (`bePush.sync` in a browser): the person turned pushes on in one, and an
    /// endpoint the push service replaced is found here. On Android, a new endpoint from the
    /// distributor registers again.
    #[cfg(any(target_arch = "wasm32", target_os = "android"))]
    fn sync_push_subscription(&mut self) {
        #[cfg(target_os = "android")]
        if android_push::changed() {
            self.push_synced = None;
        }
        let Some(organization) = self
            .stack
            .organization
            .as_ref()
            .map(|organization| organization.id)
        else {
            return;
        };
        if self.push_synced == Some(organization)
            || !be_host_stack::status().connected
            || be_host_base::push_device::state() != be_host_base::push_device::PushDevice::On
        {
            return;
        }
        self.push_synced = Some(organization);
        #[cfg(target_arch = "wasm32")]
        web_push::sync();
        #[cfg(target_os = "android")]
        android_push::sync(&self.stack.store);
    }

    fn show_block(&mut self, from: Option<Uuid>, open: BlockOpen) {
        self.block_types.insert(open.id, open.block_type);
        self.reveals.opened(open.id, open.at.clone(), host::now());
        if let Some(handler) = self.handler_for(from, ShellRequest::ShowBlock) {
            self.with_editor(handler, |handler| handler.show_block(open));
        }
    }

    fn close_editor(&mut self, id: Uuid) {
        if self.shell == Some(id) {
            return;
        }
        self.reveals.closed(id);
        be_host_desktop::programs::close(id);
        self.editors.forget_parent(id);
        self.focus_reports.remove(&id);
        let source = self.with_editor(id, |editor| editor.source()).flatten();
        if let Some(source) = source {
            self.forget_artifact_watch(source.app_id, source.instance);
        }
        be_host_stack::simulate_access(id, None);
        self.artifacts.close(id);
        self.forget_dynamic_artifact_dialogs(id);
        if let Some(mut editor) = self.editors.with(|open| open.remove(&id)) {
            editor.tab_closed();
        }
    }

    /// Forgets what the editor `instance` of the app `app_id` watched, once it closed.
    fn forget_artifact_watch(&mut self, app_id: String, instance: be_sdk_api::EditorInstanceId) {
        for gone in self.artifacts.closed((app_id, instance)) {
            self.forget_dynamic_artifact_dialogs(gone);
        }
    }

    /// Takes in the artifacts editors watch, as they reported them, which `poll_artifacts`
    /// keeps the states of; under a root, the only instance events the host acts on itself, the
    /// rest dropped. Answers the rest.
    fn hear_artifact_watches(&mut self) -> Vec<be_host_runtime::Heard> {
        let mut rest = Vec::new();
        let mut watches = Vec::new();
        for heard in std::mem::take(&mut self.instance_events) {
            match heard.event {
                be_host_runtime::InstanceEvent::ArtifactWatch(watch) => {
                    watches.push(((heard.app_id, heard.instance), watch));
                }
                _ => rest.push(heard),
            }
        }
        for gone in self.artifacts.hear(watches) {
            self.forget_dynamic_artifact_dialogs(gone);
        }
        rest
    }

    fn act_on_artifact(&mut self, id: Uuid, action: ArtifactAction) {
        match action {
            ArtifactAction::Regenerate => self.artifacts.regenerate::<EditorRegistry>(id),
            ArtifactAction::Unlink => self.unlink_artifact(id),
        }
    }

    fn with_editor<R>(&self, id: Uuid, act: impl FnOnce(&mut AppEditor) -> R) -> Option<R> {
        self.editors.with(|open| open.get_mut(&id).map(act))
    }

    fn show_shell(&mut self) {
        let Some(shell) = self.ensure_shell() else {
            return;
        };
        compositor::set_shell(Some(shell));
        if self
            .with_editor(shell, |editor| editor.claim_shell())
            .is_none()
        {
            return;
        }
        if let Some(profile) = self.stack.set_up_profile.take() {
            self.show_block(
                None,
                BlockOpen {
                    id: profile,
                    block_type:
                        <be_block::SettingsProfileContent as be_block_content::BlockContent>::CONTENT_TYPE,
                    via: None,
                    editor: None,
                    at: None,
                },
            );
        }
        let heard = self.hear_artifact_watches();
        let keys: HashMap<(String, be_sdk_api::EditorInstanceId), Uuid> = match heard.is_empty() {
            true => HashMap::new(),
            false => self.editors.with(|open| {
                open.iter()
                    .filter_map(|(key, editor)| {
                        let source = editor.source()?;
                        Some(((source.app_id, source.instance), *key))
                    })
                    .collect()
            }),
        };
        let mut refocused = false;
        let mut children = Vec::new();
        for heard in heard {
            let key = keys.get(&(heard.app_id.clone(), heard.instance)).copied();
            match (heard.event, key) {
                (be_host_runtime::InstanceEvent::Focused(focus), Some(id)) => {
                    self.focus_reports.insert(
                        id,
                        editors::FocusReport {
                            block: focus.block,
                            editor: focus.editor,
                            via: focus.via,
                        },
                    );
                    refocused = true;
                }
                (
                    event @ (be_host_runtime::InstanceEvent::ChildCommitted(_)
                    | be_host_runtime::InstanceEvent::ChildDismissed(_)
                    | be_host_runtime::InstanceEvent::ChildClosed(_)),
                    _,
                ) => children.push(be_host_runtime::Heard {
                    app_id: heard.app_id,
                    instance: heard.instance,
                    event,
                }),
                _ => {}
            }
        }
        if refocused && let Some(focus) = self.focus(shell) {
            be_host_runtime::set_focus(focus.block, focus.editor, focus.via);
        }
        self.forward_child_commits(children);
        self.editors.step_creations();
        for (from, action) in compositor::take_actions() {
            self.handle_editor_action(from, action);
        }
        self.reveal_opened();
    }

    /// Hands each block opened at a place (a search hit's) that place, once its editor is open.
    fn reveal_opened(&mut self) {
        if self.reveals.is_empty() {
            return;
        }
        let editors = self.editors.clone();
        self.reveals.deliver(host::now(), |block, at| {
            editors.with(|open| match open.get(&block) {
                Some(editor) if editor.reveal(at.clone()) => {
                    be_host_blocks::reveals::Delivery::Told
                }
                Some(_) => be_host_blocks::reveals::Delivery::Opening,
                None => be_host_blocks::reveals::Delivery::NoEditor,
            })
        });
    }

    fn focus(&self, shell: Uuid) -> Option<editors::FocusReport> {
        let mut report = self.focus_reports.get(&shell)?;
        let mut at = shell;
        let mut visited = HashSet::from([shell]);
        while let Some((block, _)) = report.block
            && let inside = self.placed_in(at, block)
            && visited.insert(inside)
            && let Some(inner) = self.focus_reports.get(&inside)
            && inner.block.is_some()
        {
            report = inner;
            at = inside;
        }
        Some(editors::FocusReport {
            block: report.block,
            editor: report.editor,
            via: report.via.clone(),
        })
    }

    /// The key of the editor showing `block` inside the editor keyed `parent`: a second
    /// placement of a block has a key of its own (`Editors::block`).
    fn placed_in(&self, parent: Uuid, block: Uuid) -> Uuid {
        self.focus_reports
            .keys()
            .copied()
            .find(|key| {
                *key != block
                    && self.editors.block(*key) == block
                    && self.editors.parent_of(*key) == Some(parent)
            })
            .unwrap_or(block)
    }

    /// Acts on what instances' children asked: commits, dismissals and closes.
    fn forward_child_commits(&mut self, heard: Vec<be_host_runtime::Heard>) {
        if heard.is_empty() {
            self.editors.forget_hidden_settings();
            return;
        }
        let editors: Vec<(Uuid, InstanceSource)> = self.editors.with(|open| {
            open.iter()
                .filter_map(|(key, editor)| Some((*key, editor.source()?)))
                .collect()
        });
        let hosted = self.editors.hosted_sources();
        for (id, source) in editors.iter().chain(&hosted) {
            let mut commits = Vec::new();
            let mut dismissed = Vec::new();
            let mut closed = Vec::new();
            for heard in heard
                .iter()
                .filter(|heard| heard.from(&source.app_id, source.instance))
            {
                match &heard.event {
                    be_host_runtime::InstanceEvent::ChildCommitted(commit) => {
                        commits.push(commit.clone());
                    }
                    be_host_runtime::InstanceEvent::ChildDismissed(child) => dismissed.push(*child),
                    be_host_runtime::InstanceEvent::ChildClosed(child) => closed.push(*child),
                    _ => {}
                }
            }
            let (settings, commits): (Vec<_>, Vec<_>) = commits
                .into_iter()
                .partition(|commit| self.editors.settings_block(*id, commit.child).is_some());
            for commit in settings {
                if let Some(block) = self.editors.settings_block(*id, commit.child) {
                    self.apply_artifact_settings(block);
                }
            }
            if !commits.is_empty() {
                self.editors.commit_creations(*id, commits);
            }
            let (settings, dismissed): (Vec<_>, Vec<_>) = dismissed
                .into_iter()
                .partition(|child| self.editors.settings_block(*id, *child).is_some());
            for child in settings {
                if let Some(session) = self
                    .editors
                    .settings_block(*id, child)
                    .and_then(|block| self.artifacts.session_mut(block))
                {
                    session.dismiss();
                }
            }
            if !dismissed.is_empty() {
                self.editors.dismiss_creations(*id, &dismissed);
            }
            if !closed.is_empty() {
                self.editors.close_children(*id, &closed);
            }
        }
        self.editors.forget_hidden_settings();
    }

    fn poll_artifacts(&mut self) {
        // The types of the blocks watched, which a session started for one is told.
        let block_types: HashMap<Uuid, Uuid> = self
            .artifacts
            .watched()
            .iter()
            .map(|id| (*id, self.block_type_of(*id).unwrap_or_default()))
            .collect();
        let registry = Rc::clone(&self.registry);
        let client = self.stack.client;
        let polled = self.artifacts.poll(&*registry, |id, descriptor| {
            let block_type = block_types.get(&id).copied().unwrap_or_default();
            registry.artifact_session(
                descriptor.source_type,
                *descriptor.source,
                &descriptor.exporter,
                id,
                block_type,
                client,
            )
        });
        for id in polled.unlinked {
            self.forget_dynamic_artifact_dialogs(id);
        }
        if let Some(open) = self.dynamic_artifact_settings_open
            && self
                .artifacts
                .states()
                .iter()
                .any(|state| state.block_id == open.into_bytes())
            && !polled.described.contains(&open)
        {
            self.dynamic_artifact_settings_open = None;
        }
        // be-host's own editors are told here; a root's by the root's host (root.rs), which
        // serves them.
        let states = self.artifacts.states().to_vec();
        for (app_id, instance) in self.artifacts.watchers() {
            be_host_runtime::set_artifact_states(app_id, *instance, states.clone());
        }
        self.show_artifact_settings();
    }

    fn show_artifact_settings(&mut self) {
        // Offered only where the account may change them (`store_settings` refuses the rest).
        let requested = self
            .editors
            .requested_settings()
            .filter(|id| be_host_blocks::artifacts::may_change(*id));
        if self.dynamic_artifact_settings_open != requested {
            self.cancel_artifact_settings();
            self.dynamic_artifact_settings_open = requested;
        }
        let Some(id) = self.dynamic_artifact_settings_open else {
            self.editors.set_settings_status(None);
            return;
        };
        let descriptor = artifact_of(id);
        let (Some(descriptor), Some(mut session)) = (descriptor, self.artifacts.take_session(id))
        else {
            self.dynamic_artifact_settings_open = None;
            return;
        };
        let draft = self
            .dynamic_artifact_settings
            .entry(id)
            .or_insert_with(|| descriptor.settings.clone());
        surfaces::host(
            SurfaceId::ArtifactSettings,
            Some(session.settings_region(&self.registry)),
        );
        if let Some(edited) = session.take_draft() {
            *draft = edited;
        }
        self.editors
            .set_settings_status(Some((id, session.settings_height(), session.dialog())));
        self.artifacts.put_session(id, session);
    }

    /// Applies the settings `data` a root's artifact settings child accepted to the artifact
    /// `id`, as `apply_artifact_settings` applies those of be-host's own dialog: kept as the
    /// artifact's, which its session makes it again with.
    /// Keeps `data` as the artifact `id`'s settings and makes it again with them, as both
    /// be-host's settings dialog and a root's artifact settings child apply them.
    fn store_artifact_settings(&mut self, id: Uuid, data: Vec<u8>) {
        self.artifacts.store_settings::<EditorRegistry>(id, data);
    }

    fn apply_artifact_settings(&mut self, id: Uuid) {
        if self.dynamic_artifact_settings_open != Some(id) {
            return;
        }
        if artifact_of(id).is_none() {
            self.dynamic_artifact_settings_open = None;
            return;
        }
        let Some(data) = self.dynamic_artifact_settings.remove(&id) else {
            return;
        };
        self.store_artifact_settings(id, data);
        if let Some(session) = self.artifacts.session_mut(id) {
            session.close_dialog();
        }
        self.dynamic_artifact_settings_open = None;
    }

    fn cancel_artifact_settings(&mut self) {
        let Some(id) = self.dynamic_artifact_settings_open.take() else {
            return;
        };
        self.dynamic_artifact_settings.remove(&id);
        if let Some(session) = self.artifacts.session_mut(id) {
            session.cancel_settings();
        }
    }

    fn unlink_artifact(&mut self, id: Uuid) {
        self.artifacts.unlink(id);
        self.forget_dynamic_artifact_dialogs(id);
    }

    fn handle_editor_action(&mut self, from: Option<Uuid>, action: EditorAction) {
        match action {
            EditorAction::OpenBlock(open) => self.show_block(from, open),
            EditorAction::Command { id, command } => self.handle_block_command(from, id, command),
        }
    }

    fn close_itself(&mut self, id: Uuid) {
        if self.shell != Some(id) {
            let parent = self.editors.parent_of(id);
            if let Some(handler) = self.handler_for(parent, ShellRequest::Dialog)
                && handler != id
            {
                self.with_editor(handler, |handler| {
                    handler.show_dialog(id, ShellDialog::Close)
                });
            }
            return;
        }
        #[cfg(target_os = "linux")]
        if self.login_session.is_some() {
            self.request_power(
                be_sdk_api::PowerAction::LogOut,
                login_session::Trigger::Menu,
            );
            return;
        }
        ui::send(ui::UiCommand::CloseApp);
    }

    fn handle_block_command(&mut self, from: Option<Uuid>, id: Uuid, command: BlockCommand) {
        match command {
            BlockCommand::Share => self.show_dialog(from, id, ShellDialog::Share),
            BlockCommand::Export(request) => {
                self.show_dialog(from, id, ShellDialog::Export(request));
            }
            // Only an editor of the block keeps hosting it.
            BlockCommand::KeepHosting(keep) if from == Some(id) => self.hosts.keep(id, keep),
            BlockCommand::KeepHosting(_) => {}
            BlockCommand::Leave => ask_to_leave(&mut self.stack.leaving, id),
            BlockCommand::CloseEditor if from == Some(id) => self.close_itself(id),
            BlockCommand::CloseEditor => {
                if may_close(from, self.shell, self.editors.parent_of(id)) {
                    self.close_editor(id);
                }
            }
            // The runtime does these itself (`Instances::act`).
            BlockCommand::Version(_) | BlockCommand::SetParent(_) | BlockCommand::Define { .. } => {
            }
            BlockCommand::Undo if self.editor_access(id).can_edit() => be_host_stack::undo(id),
            BlockCommand::Redo if self.editor_access(id).can_edit() => be_host_stack::redo(id),
            BlockCommand::Undo | BlockCommand::Redo => {}
            BlockCommand::History(commit) => {
                if let Some(shell) = self.shell {
                    self.with_editor(shell, |shell| shell.show_history(id, commit));
                }
            }
            BlockCommand::Artifact { action } => self.act_on_artifact(id, action),
            // The runtime answers them for a host component and a Join member
            // (`Instances::act_on`).
            BlockCommand::TellMember(_) | BlockCommand::TellHost(_) => {}
            // Delete, move, place, reorder, unlink and restore.
            command => self.transfer(|transfers, host| transfers.queue(host, id, command)),
        }
    }

    fn frame(&mut self) {
        if self.error.is_none()
            && let Some(report) = panic_guard::take_previous()
        {
            self.crashed_before(report);
        }
        if self.error.is_none()
            && let Some(report) = panic_guard::take()
        {
            self.crashed(report);
        }
        if self.error.is_none() {
            let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.run_frame();
            }));
            if caught.is_err() {
                self.crashed(
                    panic_guard::take().unwrap_or_else(|| "be-host stopped responding.".into()),
                );
            }
        }
        self.run_display_prompt();
        #[cfg(target_os = "linux")]
        self.run_screen_lock();
    }

    fn run_display_prompt(&mut self) {
        let now = host::now();
        let mut prompt = display::prompt(now);
        if prompt == display::Prompt::Expired {
            let edits = display::revert(&self.host_state, self.display.landing());
            self.write_display(edits);
            prompt = display::prompt(now);
        }
        self.display_round = match prompt {
            display::Prompt::Asking { round, left } => {
                host::request_repaint_after(left);
                Some(round)
            }
            display::Prompt::Settled | display::Prompt::Expired => None,
        };
    }

    /// Moves the theme setting on from the system's to light, dark and back, written to the
    /// layer the Settings app would write it to; `sync_ui_settings` applies it as it applies
    /// a change made there.
    fn cycle_theme(&mut self) {
        let setting = DisplaySettings::theme_setting();
        let mut landing = self.display.landing();
        let layer = setting.layer(&landing.this_device());
        let next = match self
            .display
            .applied()
            .and_then(|settings| setting.get(settings))
        {
            None => Some(beui::ThemeKind::Light),
            Some(beui::ThemeKind::Light) => Some(beui::ThemeKind::Dark),
            Some(_) => None,
        };
        let write = landing.write(layer, |own| setting.set(own, next));
        self.write_display(vec![write]);
    }

    fn answer_display(&mut self, round: u64, keep: bool) {
        let display::Prompt::Asking { round: asked, .. } = display::prompt(host::now()) else {
            return;
        };
        if asked != round {
            return;
        }
        let edits = match keep {
            true => display::keep(&self.host_state, self.display.landing()),
            false => display::revert(&self.host_state, self.display.landing()),
        };
        self.write_display(edits);
        self.display_round = None;
    }

    /// Writes `writes` to the display settings: under a root, at its shell's next frame, to the
    /// stack the root reaches (`drain_display_writes`); else to the host's own stack, applying
    /// them at once.
    fn write_display(&mut self, writes: DisplayWrites) {
        match self.under_root {
            true => {
                self.display_writes.push(writes);
                host::request_repaint();
            }
            false => self.display.commit(&self.host_state, writes),
        }
    }

    /// Applies the writes to the display settings queued under a root (`write_display`) at
    /// once, as the host's own stack takes them, and sends them on to `instance` too while the
    /// root reaches the stack's instance, which holds them in the account's layers and has the
    /// host apply what it holds (`apply-settings`): a layer with no block keeps them on the
    /// device alone.
    fn drain_display_writes(
        &mut self,
        mut instance: Option<&mut dyn FnMut(Vec<be_wasm_root_api::SettingsWrite>)>,
    ) {
        for writes in std::mem::take(&mut self.display_writes) {
            if let Some(instance) = instance.as_deref_mut() {
                instance(be_host_core::held_settings::encode_writes(writes.clone()));
            }
            self.display.commit(&self.host_state, writes);
        }
    }

    fn crashed(&mut self, report: String) {
        let _ = self.stack.store.clear_active_account();
        #[cfg(target_os = "linux")]
        if self.login_session.is_some() {
            panic_guard::persist(&report);
            std::panic::resume_unwind(Box::new(panic_guard::summary(&report).to_owned()));
        }
        panic_guard::forget();
        self.error = Some(report);
    }

    fn crashed_before(&mut self, report: String) {
        #[cfg(target_os = "linux")]
        if self.login_session.is_some() {
            let summary = panic_guard::summary(&report);
            let message = match summary.lines().skip(1).collect::<Vec<_>>().join(" ") {
                message if message.is_empty() => summary.to_owned(),
                message => message,
            };
            notices::report_with(
                format!("The last session ended after an error: {message}"),
                report,
            );
            return;
        }
        self.crashed(format!(
            "be-host closed after this error the last time it ran.\n\n{report}"
        ));
    }

    fn instance_heard(&mut self, heard: be_host_runtime::Heard) {
        use be_host_runtime::InstanceEvent::{
            ArtifactWatch, ChildClosed, ChildCommitted, ChildDismissed, Focused,
        };
        // Under a root the compositor that takes editors' actions does not run: the root's
        // host routes the blocks its editors open itself.
        if self.under_root
            && let be_host_runtime::InstanceEvent::Action(EditorAction::OpenBlock(open)) =
                &heard.event
        {
            self.root_opens
                .push((heard.app_id.clone(), heard.instance, open.clone()));
            return;
        }
        // Closing an editor, the root's to do: the session's closing itself closes the host as
        // the root's Close does, and another's the root lets go of the place of.
        if self.under_root
            && let be_host_runtime::InstanceEvent::Action(EditorAction::Command {
                id,
                command: BlockCommand::CloseEditor,
            }) = &heard.event
        {
            self.root_closes
                .push((heard.app_id.clone(), heard.instance, *id));
            return;
        }
        // The rest of what they ask (placing a block a picker made, moving, deleting, undoing,
        // leaving, which the root asks about in its own dialog) the host does as it does
        // be-host's own editors', for no editor of its own: what only be-host's shell shows
        // (a share or export dialog, history) waits on a shell the root has none of.
        if self.under_root
            && let be_host_runtime::InstanceEvent::Action(action) = &heard.event
        {
            self.handle_editor_action(None, action.clone());
            return;
        }
        if matches!(
            heard.event,
            Focused(_) | ArtifactWatch(_) | ChildCommitted(_) | ChildDismissed(_) | ChildClosed(_)
        ) {
            self.instance_events.push(heard);
        }
    }

    fn run_frame(&mut self) {
        performance::begin_frame();
        // A root shows the session's block only while the organization's blocks are open: a
        // frame that returns before they are (signed out, no organization, locked, choosing a
        // session) leaves it none.
        {
            self.stack.showing = None;
            self.root_session_pending = false;
        }
        be_host_runtime::poll();
        self.watch_shell();
        self.deliver_letters();
        #[cfg(target_os = "linux")]
        self.run_notifications();
        if !self.under_root {
            self.warm_apps();
        }
        if !self.stack.signed_in {
            be_host_stack::stop();
            performance::end_frame();
            return;
        }
        if self.stack.scheduled_organization_list {
            self.stack.scheduled_organization_list = false;
            let mut account = self.stack.account.clone();
            account.last_organization_id = None;
            let _ = self.stack.store.set_last_organization(&account, None);
            self.switch_account(account);
        }
        if self.stack.organization.is_none() {
            be_host_stack::stop();
            self.stack.load_organizations_if_needed();
            performance::end_frame();
            return;
        }
        if self.stack.locked() {
            be_host_stack::stop();
            if !self.stack.organizations_loaded {
                self.stack.load_organizations_if_needed();
            }
            performance::end_frame();
            return;
        }
        let changes = self.stack_changes.take();
        self.stack.root_settings.heard(&changes);
        self.input.heard(&changes);
        self.display.heard(&changes);
        self.sync_local_settings();
        // Before the stack starts, which reads what the settings keep offline it publishes.
        self.stack.serve_open(&changes);
        // What it asked of the host in that (an organization a share link opened).
        self.hear_stack();
        self.programs.frame();
        self.sync_be_stack();
        #[cfg(any(target_arch = "wasm32", target_os = "android"))]
        {
            self.open_pressed_notifications(&changes);
            self.sync_push_subscription();
        }
        self.stack.load_organizations_if_needed();
        if self.stack.choosing_session {
            self.stack.ensure_settings();
            performance::end_frame();
            return;
        }
        self.hosts.step(
            self.registry.hosted(),
            &mut hosting::Runtime {
                catalog: self.registry.app_block_types(),
                client_id: self.stack.client,
            },
            changes.graph,
        );
        self.transfer(|transfers, host| transfers.step(host));
        match self.under_root {
            // Once the stack lists it: before, the root could not open it.
            true => {
                self.hear_artifact_watches();
                self.stack.showing = self
                    .ensure_session()
                    .filter(|session| be_host_stack::node(*session).is_some());
                self.root_session_pending = self.stack.showing.is_none();
                // The desktop host runs under the root too (`RootShell`).
                if self.desktop {
                    Host::frame();
                }
            }
            _ => {
                self.show_shell();
                Host::frame();
            }
        }
        #[cfg(target_os = "linux")]
        {
            self.take_power_request();
            be_host_desktop::remap::frame(&self.host_state);
        }
        self.poll_artifacts();
        self.record_apps_in_use();
        be_host_runtime::flush();
        performance::end_frame();
    }

    fn warm_apps(&mut self) {
        let opening = self.stack.signed_in || self.stack.book.signing_in().is_some();
        if !opening || std::mem::replace(&mut self.warmed, true) {
            return;
        }
        let shell = self.stack.root_settings.shell().into_bytes();
        let in_use = self.host_state.warm_apps().unwrap_or_default();
        let manifests = be_host_stack::discovery::manifests();
        let opened: Vec<[u8; 16]> = manifests
            .iter()
            .flat_map(|manifest| manifest.editor(shell))
            .flat_map(|editor| editor.opens.iter().copied())
            .chain([shell])
            .collect();
        for manifest in manifests {
            let shown = manifest
                .editors
                .iter()
                .any(|editor| opened.contains(&editor.id));
            if shown || in_use.contains(&manifest.identity.id) {
                be_host_runtime::warm(&manifest);
            }
        }
        self.apps_in_use = in_use;
    }

    fn record_apps_in_use(&mut self) {
        let in_use = be_host_runtime::in_use();
        if in_use.is_empty() || in_use == self.apps_in_use {
            return;
        }
        if let Err(error) = self.host_state.set_warm_apps(&in_use) {
            eprintln!("be-host: the apps in use were not saved: {error}");
        }
        self.apps_in_use = in_use;
    }

    fn sync_be_stack(&mut self) {
        // A refusal goes with its request, however the request went (approved elsewhere, gone).
        if !self.stack.pairing_refused.is_empty() {
            let open: HashSet<u64> = be_host_stack::pairing_requests()
                .into_iter()
                .map(|request| request.from)
                .collect();
            self.stack
                .pairing_refused
                .retain(|from, _| open.contains(from));
        }
        let Some(config) = self.stack.stack_config(self.data_dir.clone()) else {
            return;
        };
        self.stack.publish_open();
        // On the web a local account lives only in this origin's storage, which the browser may
        // evict unless asked to keep it: asked each time it starts, and said so when it is made.
        let tell = std::mem::take(&mut self.tell_unkept_storage);
        #[cfg(target_arch = "wasm32")]
        if self.stack.account.server == ServerLocation::Local {
            platform::spawn_request(async move {
                if !platform::keep_storage().await && tell {
                    notices::refuse(STORAGE_NOT_KEPT.to_owned());
                }
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = tell;
        be_host_stack::start(config);
    }

    /// The layers of the settings the host applies itself, from the account's settings at the
    /// root, synced to the device.
    fn sync_local_settings(&mut self) {
        if self.stack.root_settings.loaded() {
            let settings = &self.stack.root_settings;
            self.input
                .set_layers(settings.layers(InputSettings::CONTENT_TYPE, self.stack.client));
            self.display
                .set_layers(settings.layers(DisplaySettings::CONTENT_TYPE, self.stack.client));
        }
        self.input.sync(&self.host_state);
        self.display.sync(&self.host_state);
    }

    fn sync_ui_settings(&mut self) {
        let Some(settings) = self.display.applied() else {
            return;
        };
        let shown = (
            settings.preferences(),
            settings.scale_percent(),
            settings.keyboard_percent(),
        );
        if self.ui_settings == Some(shown) {
            return;
        }
        self.ui_settings = Some(shown);
        self.preferences = Some(shown.0);
        self.scale = Some(settings.scale());
        self.keyboard_share = Some(settings.keyboard_share());
    }

    fn command(&mut self, context: &beui::native::Context, command: UiCommand) {
        match command {
            UiCommand::Restart => self.restart(),
            UiCommand::AskErrorAction(action) => self.pending_error_action = Some(action),
            UiCommand::CancelErrorAction => self.pending_error_action = None,
            UiCommand::ConfirmErrorAction => match self.pending_error_action.take() {
                Some(ErrorAction::DeleteClientDatabase) => self.delete_client_database(),
                None => {}
            },
            UiCommand::Exit => std::process::exit(1),
            UiCommand::CloseApp => {
                if self.close_requested() {
                    context.close_window();
                }
            }
            UiCommand::ChooseSession(id) => self.stack.choose_session_of(id),
            UiCommand::SwitchSession => self.stack.choosing_session = true,
            UiCommand::CloseSessions => self.stack.choosing_session = false,
            UiCommand::OpenSession(session) => self.stack.open_session(session),
            UiCommand::OpenNewSession(editor) => self.stack.open_new_session(editor),
            UiCommand::EverySessionType(every) => self.every_session_type = every,
            UiCommand::UseProfile(profile) => self.stack.use_profile(profile),
            UiCommand::NewProfile => self.stack.new_profile(),
            UiCommand::OpenInspector => self.inspector_requested = Some(true),
            UiCommand::OpenLoginBrowser => {
                let page = self
                    .stack
                    .book
                    .signing_in()
                    .and_then(|signing_in| signing_in.browser.as_ref())
                    .map(|browser| browser.url.clone());
                if let Some(page) = page {
                    self.open_page(&page);
                }
            }
            UiCommand::SwitchOrganization => self.stack.switch_organization(),
            UiCommand::About(open) => self.about_open = open,
            UiCommand::Unsent(open) => {
                self.unsent_open = open;
                self.discarding_unsent = None;
            }
            UiCommand::RestoreUnsent(block) => be_host_stack::restore_unsent(block),
            UiCommand::DiscardUnsent(block) => self.discarding_unsent = Some(block),
            UiCommand::ConfirmDiscardUnsent => {
                if let Some(block) = self.discarding_unsent.take() {
                    be_host_stack::discard_unsent(block);
                }
            }
            UiCommand::CancelDiscardUnsent => self.discarding_unsent = None,
            UiCommand::DismissToast(id) => self.stack.dismiss_notice(id),
            UiCommand::CycleTheme => self.cycle_theme(),
            UiCommand::KeepDisplay(round) => self.answer_display(round, true),
            UiCommand::RevertDisplay(round) => self.answer_display(round, false),
            #[cfg(target_os = "linux")]
            UiCommand::LockScreen => {
                if let Some(lock) = &mut self.screen_lock {
                    lock.lock(login_session::Trigger::Shortcut);
                }
            }
            #[cfg(target_os = "linux")]
            UiCommand::Unlock(password) => {
                if let Some(lock) = &mut self.screen_lock {
                    lock.submit(password);
                }
            }
            #[cfg(target_os = "linux")]
            UiCommand::LockPower(action) => {
                if self
                    .screen_lock
                    .as_ref()
                    .is_some_and(login_session::ScreenLock::locked)
                {
                    self.request_power(action, login_session::Trigger::Menu);
                }
            }
            #[cfg(not(target_os = "linux"))]
            UiCommand::LockScreen | UiCommand::Unlock(_) | UiCommand::LockPower(_) => {}
            UiCommand::StopHosting(block) => self.hosts.keep(block, false),
            UiCommand::Discard => self.discard(),
            UiCommand::CancelDiscard => {
                self.close_discards = false;
                self.stack
                    .core_command(be_wasm_root_api::CoreCommand::CancelDiscard);
            }
            UiCommand::Debug(command) => debug::command(command),
            UiCommand::ShowPanel(panel) => self.show_panel(panel),
            command @ (UiCommand::OpenAccount(_)
            | UiCommand::ChooseOrganization(_)
            | UiCommand::LogOut(_)
            | UiCommand::SubmitAccount(_)
            | UiCommand::RetryAccount
            | UiCommand::ReloadOrganizations
            | UiCommand::OpenOrganization(_)
            | UiCommand::OpenInvite(_)
            | UiCommand::JoinInvited
            | UiCommand::CreateOrganization(_)
            | UiCommand::SwitchAccount
            | UiCommand::ManageAccounts
            | UiCommand::LogOutCurrent
            | UiCommand::ReauthSubmit
            | UiCommand::ReauthLogOut
            | UiCommand::ReauthClose
            | UiCommand::ConfirmRemoveAccount
            | UiCommand::OpenAgents
            | UiCommand::CreateAgent(_)
            | UiCommand::RemoveAgent(_)
            | UiCommand::ConfirmLeave(_)
            | UiCommand::ConfirmRecovery(_)
            | UiCommand::UnlockWithPhrase(_)
            | UiCommand::StartPairing
            | UiCommand::ApprovePairing(..)
            | UiCommand::OpenAddAccount
            | UiCommand::CheckLoginNow
            | UiCommand::CloseAddAccount
            | UiCommand::CancelJoin
            | UiCommand::CancelRemoveAccount
            | UiCommand::InviteMember
            | UiCommand::OpenInvitations
            | UiCommand::CloseInvitations
            | UiCommand::RevokeInvitation(_)
            | UiCommand::CloseInvite
            | UiCommand::OpenContacts
            | UiCommand::OpenMembers
            | UiCommand::CloseMembers
            | UiCommand::SetMemberRole(..)
            | UiCommand::RemoveMember(_)
            | UiCommand::ConfirmRemoveMember
            | UiCommand::CancelRemoveMember
            | UiCommand::CloseContacts
            | UiCommand::NewContactLink
            | UiCommand::OpenContactLink(_)
            | UiCommand::AcceptContact
            | UiCommand::DeclineContact
            | UiCommand::OpenShareLinks
            | UiCommand::CloseShareLinks
            | UiCommand::OpenShareLink(_)
            | UiCommand::AcceptShareLink
            | UiCommand::DeclineShareLink
            | UiCommand::RemoveContact(_)
            | UiCommand::ConfirmRemoveContact
            | UiCommand::CancelRemoveContact
            | UiCommand::CloseAgents
            | UiCommand::CancelLeave
            | UiCommand::CancelPairing
            | UiCommand::NewRecoveryPhrase
            | UiCommand::CancelRecovery
            | UiCommand::DismissPairing(_)) => stack_command(&mut self.stack, command),
        }
        // What the block stack's state asked of the host in doing it.
        self.hear_stack();
    }

    fn view(&self) -> HostUi {
        use be_host_core::core_view::CoreWait;
        let screen = match (&self.error, self.stack.waits_for()) {
            (Some(_), _) => ui::Screen::Error,
            (None, Some(CoreWait::Account)) => ui::Screen::Accounts,
            (None, Some(CoreWait::Recovery)) => ui::Screen::Recovery,
            (None, Some(CoreWait::Unlock)) => ui::Screen::Unlock,
            (None, Some(CoreWait::Organization)) => ui::Screen::Organizations,
            (None, None) if self.stack.choosing_session => ui::Screen::Sessions,
            (None, None) => ui::Screen::Organization,
        };
        let be_status = be_host_stack::status();
        let sync = match screen {
            ui::Screen::Organization => sync_state(&be_status),
            _ => ui::SyncState::Saved,
        };
        let listed = matches!(screen, ui::Screen::Accounts | ui::Screen::Organizations);
        let companies = |account: &SavedAccount| -> Vec<String> {
            match listed {
                true => self.stack.companies(account),
                false => Vec::new(),
            }
        };
        let accounts: Vec<_> = self
            .stack
            .book
            .accounts()
            .iter()
            .map(|account| {
                ui::account_row(
                    account,
                    account.server == self.stack.account.server
                        && account.id == self.stack.account.id,
                    companies(account),
                )
            })
            .collect();
        let organization_name = self
            .stack
            .organization
            .as_ref()
            .map(|organization| organization.name.clone())
            .unwrap_or_default();
        HostUi {
            screen,
            error: ui::ErrorView {
                message: self.error.clone().unwrap_or_default(),
                pending: self.pending_error_action,
                unsaved: be_status.unsaved + be_status.kept,
            },
            accounts,
            account_error: self.stack.book.error.clone(),
            add_account: ui::AddAccountView {
                open: self.stack.add_account_open,
                generation: self.stack.add_account_generation,
                pending: self.stack.book.signing_in().is_some(),
                browser: self
                    .stack
                    .book
                    .signing_in()
                    .and_then(|signing_in| signing_in.browser.clone()),
                error: self
                    .stack
                    .add_account_open
                    .then(|| self.stack.book.error.clone())
                    .flatten(),
            },
            account: ui::account_row(&self.stack.account, true, companies(&self.stack.account)),
            recovery: self.stack.keys.recovery_view(),
            unlock: self.stack.keys.unlock_view(&self.stack.account.name),
            pairing: match screen {
                ui::Screen::Organization => be_host_stack::pairing_requests()
                    .into_iter()
                    .map(|request| ui::PairingRow {
                        from: request.from,
                        refused: self
                            .stack
                            .pairing_refused
                            .get(&request.from)
                            .cloned()
                            .unwrap_or_default(),
                        device: request.device,
                    })
                    .collect(),
                _ => Vec::new(),
            },
            organizations: ui::OrganizationsView {
                state: match (
                    self.stack.organizations_loaded,
                    self.stack.organizations_load_failed,
                ) {
                    (true, _) => ui::OrganizationsState::Loaded,
                    (false, true) => ui::OrganizationsState::Failed,
                    (false, false) => ui::OrganizationsState::Loading,
                },
                organizations: self
                    .stack
                    .organizations
                    .iter()
                    .map(|organization| (organization.id, organization.name.clone()))
                    .collect(),
                joining: self
                    .stack
                    .joining
                    .as_ref()
                    .and_then(Joining::invitation)
                    .map(|invitation| ui::JoiningRow {
                        organization: invitation.organization,
                        inviter: invitation.inviter,
                        problem: invitation.problem.unwrap_or_default(),
                        can_join: invitation.can_join,
                    }),
                busy: self.stack.pending_organization_request.is_some(),
                error: self.stack.organization_error.clone(),
                created: self.stack.organization_created,
            },
            removing_account: self
                .stack
                .removing_account
                .as_ref()
                .map(|account| account.name.clone()),
            reauth: self.stack.reauth.as_ref().map(|reauth| ui::ReauthView {
                name: reauth.account.name.clone(),
                busy: self.stack.book.signing_in().is_some(),
                error: reauth.error.clone(),
            }),
            status: ui::StatusView {
                hosting: hosting::kept(&self.hosts, &self.registry),
                sync,
                unsaved: be_status.unsaved > 0,
                unsent: be_status.unsent,
                saves: be_status.saves,
                organization: organization_name.clone(),
                signed_in_as: format!("Signed in as {}", self.stack.account.name),
                sessions: self
                    .stack
                    .root_settings
                    .sessions(self.stack.client, self.every_session_type)
                    .into_iter()
                    .map(|session| ui::SessionRow {
                        id: session.id,
                        name: session.name,
                        kind: (session.editor != self.stack.root_settings.shell())
                            .then(|| root_settings::session_type_name(session.editor).to_owned()),
                        current: session.current,
                    })
                    .collect(),
                profiles: self
                    .stack
                    .root_settings
                    .profiles(self.stack.client)
                    .into_iter()
                    .map(|profile| ui::ProfileRow {
                        id: profile.id,
                        name: profile.name,
                        current: profile.current,
                    })
                    .collect(),
                settings_loaded: self.stack.root_settings.loaded(),
                every_session_type: self.every_session_type,
                session_type: self.stack.root_settings.shell(),
                can_close: !cfg!(target_arch = "wasm32"),
                company: self
                    .stack
                    .organization
                    .as_ref()
                    .is_some_and(|organization| {
                        organization.kind == be_block_protocol::OrganizationKind::Company
                    }),
                local: self.stack.account.server == ServerLocation::Local,
                administrator: self
                    .stack
                    .organization
                    .as_ref()
                    .is_some_and(|organization| {
                        organization.kind == be_block_protocol::OrganizationKind::Company
                            && organization.role == OrganizationRole::Administrator
                    }),
                escrow_warning: be_host_stack::escrow_warning(),
            },
            agents: self.stack.agents_open.then(|| ui::AgentsView {
                organization: organization_name.clone(),
                busy: self.stack.pending_organization_request.is_some(),
                error: self.stack.organization_error.clone(),
                agents: self
                    .stack
                    .agents
                    .iter()
                    .map(|agent| ui::AgentRow {
                        account: agent.account,
                        name: agent.name.clone(),
                    })
                    .collect(),
                created: self
                    .stack
                    .agent_created
                    .as_ref()
                    .map(|(_, created)| created.clone()),
            }),
            contacts: stack_views::contacts::view(&self.stack.contacts),
            share_link: stack_views::share_links::view(&self.stack.share_links),
            members: stack_views::members::view(&self.stack.members, self.stack.account.id),
            invite: stack_views::invitations::invite_view(
                &self.stack.invitations,
                organization_name,
            ),
            invitations: stack_views::invitations::view(&self.stack.invitations),
            about: self.about_open,
            unsent: self.unsent_open.then(|| ui::UnsentView {
                rows: be_host_stack::unsent()
                    .into_iter()
                    .map(|unsent| ui::UnsentRow {
                        block: unsent.block,
                        name: unsent.name.unwrap_or_else(|| "Untitled".to_owned()),
                        offerable: unsent.offerable,
                        refused: unsent.refused,
                        kept_edits: unsent.kept_edits,
                    })
                    .collect(),
                discarding: self.discarding_unsent,
            }),
            discard: self.pending_discard().as_ref().map(discard_view),
            leaving: self.stack.leaving.map(leaving_view),
            leave_busy: self.stack.leave_answers.is_some(),
            leave_refused: self.stack.leave_refused.clone().unwrap_or_default(),
            presenting: self
                .editors
                .with(|open| open.values().any(AppEditor::presenting_now)),
            debug: debug::view(),
            toasts: ui::notice_toasts(),
            keep_display: self.display_round,
            #[cfg(target_os = "linux")]
            lock: self.lock_view(),
            #[cfg(not(target_os = "linux"))]
            lock: ui::LockView::default(),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn restart(&mut self) {
        be_host_stack::stop();
        match Self::new(Some(self.data_dir.clone())) {
            Ok(mut fresh) => {
                fresh.stack.root_settings =
                    root_settings::RootSettings::new(self.stack.root_settings.shell());
                #[cfg(target_os = "linux")]
                {
                    fresh.login_session = self.login_session.take();
                    fresh.screen_lock = self.screen_lock.take();
                    fresh.media = self.media.take();
                    fresh.wifi = self.wifi.take();
                    fresh.notifications = self.notifications.take();
                }
                *self = fresh;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// Starts again from the host state the page holds, which is what its worker keeps.
    #[cfg(target_arch = "wasm32")]
    fn restart(&mut self) {
        be_host_stack::stop();
        let host_state = std::mem::replace(&mut self.host_state, HostStateStore::placeholder());
        let accounts = std::mem::replace(&mut self.stack.store, AccountStore::placeholder());
        let workspaces = std::mem::take(&mut self.stack.workspaces);
        match Self::new(
            host_state,
            accounts,
            workspaces,
            self.host_files.take(),
            self.host_files_failed.take(),
        ) {
            Ok(fresh) => *self = fresh,
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// Has the host's worker delete the host state, and starts again without it.
    #[cfg(target_arch = "wasm32")]
    fn delete_client_database(&mut self) {
        match self
            .host_files
            .as_ref()
            .and_then(host_files::forget_host_state)
        {
            Some((host_state, accounts)) => {
                self.host_state = host_state;
                self.stack.store = accounts;
                self.restart();
            }
            None => self.error = Some("the host's worker is gone".to_owned()),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn delete_client_database(&mut self) {
        let _ = std::mem::replace(&mut self.host_state, HostStateStore::placeholder());
        let _ = std::mem::replace(&mut self.stack.store, AccountStore::placeholder());
        // Each is deleted whether or not the other could be; the host starts again either way,
        // on what is left.
        let mut failed = Vec::new();
        for file in [host_state::HOST_STATE_FILE, host_state::ACCOUNTS_FILE] {
            let path = self.data_dir.join(file);
            if let Err(error) = std::fs::remove_file(&path)
                && error.kind() != io::ErrorKind::NotFound
            {
                failed.push(format!("failed to delete {}: {error}", path.display()));
            }
        }
        self.restart();
        if !failed.is_empty() {
            self.error = Some(failed.join("; "));
        }
    }
}

fn sync_state(status: &be_host_stack::Status) -> ui::SyncState {
    use be_wasm_root_api::SyncState;
    match status.sync_state() {
        SyncState::Connecting => ui::SyncState::Connecting,
        SyncState::Offline(_) => ui::SyncState::Offline {
            waiting: status.waiting,
        },
        SyncState::Failed(error) => ui::SyncState::Error(error),
        SyncState::Syncing => ui::SyncState::Syncing,
        SyncState::Saved => ui::SyncState::Saved,
    }
}

fn discard_view(action: &PendingDestructiveAction) -> ui::DiscardView {
    let (message, button) = match action {
        PendingDestructiveAction::ChooseOrganization => (
            "Switching organizations will discard changes that are not saved on this device yet. Changes waiting to sync are kept."
                .to_owned(),
            "Discard and switch",
        ),
        PendingDestructiveAction::Close => (
            "Closing be-host will discard changes that are not saved on this device yet. Changes waiting to sync are kept."
                .to_owned(),
            "Discard and close",
        ),
    };
    ui::DiscardView {
        title: "Discard unsaved changes?".to_owned(),
        message,
        button: button.to_owned(),
    }
}

use be_host_blocks::artifacts::artifact_of;

/// An editor asked to leave `block`: the dialog asks about it, unless it already asks about
/// another, which a second ask never swaps out from under the person.
fn ask_to_leave(pending: &mut Option<Uuid>, block: Uuid) {
    if pending.is_none() {
        *pending = Some(block);
    }
}

/// The leave dialog's view of `block`, named from the host's graph.
fn leaving_view(block: Uuid) -> ui::LeavingView {
    let (name, within) = be_host_core::core_view::named_block(block);
    ui::LeavingView {
        block,
        name,
        within,
    }
}

/// Whether the editor showing `from` may close another editor, whose placer is `parent`: the
/// shell closes any (a tab), and an editor only a child it placed, never one elsewhere.
fn may_close(from: Option<Uuid>, shell: Option<Uuid>, parent: Option<Uuid>) -> bool {
    from.is_some() && (from == shell || parent == from)
}

#[cfg(test)]
mod tests;

/// What a new local account on the web says when the browser will not promise to keep its
/// storage.
#[cfg(target_arch = "wasm32")]
const STORAGE_NOT_KEPT: &str = "This browser did not agree to keep this site's data, so it may \
    delete your local account and everything in it when it runs short of space.";

/// This device's class, which a new device profile takes (`RootSettings::ensure_profile`): an
/// e-paper display's, a phone's, or a computer's.
fn device_class() -> be_block::DeviceClass {
    be_block::DeviceClass::detect(display::epaper(), cfg!(target_os = "android"))
}
