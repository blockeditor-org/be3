#[cfg(target_os = "android")]
mod android_activity;
#[cfg(target_os = "android")]
mod android_push;
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
mod arguments;
mod display;
mod frame;
mod frame_threads;
mod host_files;
mod host_platform;
#[cfg(target_arch = "wasm32")]
mod host_worker;
mod input;
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
mod instance;
#[cfg(target_os = "linux")]
mod login_session;
#[cfg(target_os = "linux")]
mod memory;
#[cfg(any(target_os = "android", target_arch = "wasm32", test))]
mod notification_opens;
mod report;
mod root;
#[cfg(target_os = "linux")]
mod sessions;
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
mod stopping;
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
pub mod testing;
#[cfg(target_arch = "wasm32")]
mod web_push;

/// A frame's times as a root takes them, which the deterministic test host (be-sim-host) steps its
/// root with too.
pub use root::nanos;

use std::{error::Error, path::PathBuf};

use be_host_base::panic_guard;

#[cfg(not(target_arch = "wasm32"))]
fn program_id() -> &'static str {
    be_lib_build_id::metadata()
        .map(|info| info.program_id.as_str())
        .unwrap_or("be-host-dev")
}

fn run_options() -> beui_host_window::RunOptions {
    beui_host_window::RunOptions {
        #[cfg(not(target_arch = "wasm32"))]
        program_id: Some(program_id().to_owned()),
        size: beui::vec2(1100.0, 720.0),
        ..Default::default()
    }
}

#[cfg(target_arch = "wasm32")]
const WEB_DATA_DIR: &str = "/be-host";
/// The variable holding a secret for the root (`host.secret`), such as the token be-root's
/// `--dev-workspace=URL` signs in with; `main` takes it out of the environment as it starts.
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
pub const ROOT_SECRET: &str = "BE_ROOT_SECRET";

#[cfg(not(target_arch = "wasm32"))]
fn storage_dir() -> Option<PathBuf> {
    directories_next::ProjectDirs::from("", "", program_id())
        .map(|dirs| dirs.data_dir().to_path_buf())
}

beui_host_window::main! {
    async fn main() -> Result<(), Box<dyn Error>> {
        be_host_base::ops::install_method_names([]);
        #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
        return run(take_root_secret()).await;
        #[cfg(target_os = "android")]
        return Err("on Android be-host starts from android_main".into());
        #[cfg(target_arch = "wasm32")]
        return run_web().await;
    }
}

/// Takes the root's secret out of the environment, so the programs and terminals
/// be-host starts do not inherit it, and asks for backtraces. No other thread runs yet.
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
fn take_root_secret() -> Option<String> {
    let root_secret = std::env::var(ROOT_SECRET)
        .ok()
        .filter(|secret| !secret.is_empty());
    // unsafe(env)
    unsafe {
        std::env::set_var("RUST_BACKTRACE", "1");
        std::env::remove_var(ROOT_SECRET);
    };
    root_secret
}

#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
async fn run(root_secret: Option<String>) -> Result<(), Box<dyn Error>> {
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
        let ran = run_host(arguments, root_secret, true).await;
        if let (Err(error), Some(mut console)) = (&ran, console) {
            use std::io::Write;
            let _ = writeln!(console, "be-host: the login session ended: {error}");
        }
        return ran;
    }
    run_host(arguments, root_secret, true).await
}

#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
/// Runs be-host until its window closes. `claim` makes it the one be-host on its data, handing
/// over to one already running there; a session (`sessions`) runs on data of its own, unclaimed.
async fn run_host(
    arguments: arguments::Arguments,
    root_secret: Option<String>,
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
    let mut core = host_platform::Platform::open(data_dir).map_err(|error| error.to_string())?;
    if let Some(instance) = instance {
        core.hear_handoffs(instance);
        core.hear_stop();
    }
    core.login_session_mode = arguments.drm;
    #[cfg(target_os = "linux")]
    if arguments.drm {
        core.start_screen_lock();
    }
    // The root shows the desktop shell as its session's editor, with the desktop's OS services
    // (the screen lock, notifications, the tray, screenshots).
    if arguments.desktop {
        core.run_as_desktop();
    }
    let arguments = be_host_root::Arguments {
        given: arguments.unknown,
        secret: root_secret,
    };
    root::run(core, arguments, None, native_options()).await
}

/// How be-host opens its window natively: on the displays themselves too (`BEUI_PLATFORM=drm`),
/// on a device that shares textures with the programs and windows it shows.
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
fn native_options() -> beui_host_window::RunOptions {
    beui_host_window::RunOptions {
        #[cfg(target_os = "linux")]
        device_extensions: &be_lib_dmabuf::DEVICE_EXTENSIONS,
        #[cfg(target_os = "linux")]
        platforms: vec![displays()],
        #[cfg(windows)]
        device_extensions: &be_host_win32_capture::DEVICE_EXTENSIONS,
        ..run_options()
    }
}

/// The displays themselves as be-host's platform, drawn on the device `DisplayDevice` opens.
#[cfg(target_os = "linux")]
fn displays() -> beui_host_window::DrawnPlatform {
    let device = DisplayDevice::default();
    let renderer = std::rc::Rc::clone(&device.renderer);
    beui_host_window::DrawnPlatform {
        platform: Box::new(beui_platform_drm::Drm {
            opens: Box::new(device),
        }),
        load: Box::new(move |_surface| {
            let renderer = renderer.take();
            let loaded = renderer.map(|renderer| beui_runner::renderer::Loaded {
                renderer: Box::new(renderer),
                fonts: None,
            });
            let loaded = loaded.ok_or_else(|| "the displays' GPU was not opened".into());
            Box::pin(std::future::ready(loaded))
        }),
    }
}

/// The device be-host draws on under the login session, which it opens for the displays'
/// platform to scan out from (`beui_platform_drm::OpensDevice`): on the adapter driving the
/// displays, with the browser's features, every limit it has, and the extensions scanout asks.
/// Each display shows the picture its window's layer list was composited into on it.
#[cfg(target_os = "linux")]
#[derive(Default)]
struct DisplayDevice {
    /// What draws on the device, from when it is opened until be-host loads it.
    renderer:
        std::rc::Rc<std::cell::RefCell<Option<beui_renderer_wgpu::offscreen::OffscreenSurface>>>,
}

#[cfg(target_os = "linux")]
impl beui_platform_drm::OpensDevice for DisplayDevice {
    fn open(
        &self,
        adapter: (wgpu::Instance, wgpu::Adapter),
        extensions: &'static [&'static std::ffi::CStr],
        format: wgpu::TextureFormat,
        pictures: beui_platform_drm::Pictures,
    ) -> Result<beui_platform_drm::Opened, String> {
        use beui_renderer_wgpu::offscreen::{OffscreenSurface, Shows};
        let shows = Shows {
            picture: pictures,
            cursor: |gpu, icon, scale| {
                beui_host::native::cursor_pixels(&gpu.device, &gpu.queue, &gpu.lost, icon, scale)
            },
        };
        let renderer = OffscreenSurface::pictured(adapter, extensions, format, shows)
            .map_err(|error| format!("the displays' GPU could not be opened: {error}"))?;
        let gpu = renderer.setup();
        self.renderer.replace(Some(renderer));
        Ok(beui_platform_drm::Opened {
            device: gpu.device,
            queue: gpu.queue,
            lost: gpu.lost,
        })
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
    running.hand_over().map_err(|error| {
        format!("another be-host is already running on {data}, but {error}; quit that one first")
    })?;
    eprintln!("be-host: already running on {data}; showed its window");
    Ok(())
}

/// In the host's worker (`web/be-worker.js`): runs the work the page started there under the
/// name `entry`, from the port and bytes it sent (`host_worker::start`). Every entry is named
/// here.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn be_worker_run(
    entry: String,
    port: web_sys::MessagePort,
    bytes: Vec<u8>,
) -> web_sys::js_sys::Promise {
    be_wasm_threads::initialize_worker();
    let port = host_worker::Port::new(port);
    let work: std::pin::Pin<Box<dyn std::future::Future<Output = ()>>> = match entry.as_str() {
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
    // The page makes no file call: the host's worker reads its files and answers, while the
    // page's start-up look stays up (`#status`), then the host shows its first screen.
    // An error named `BeSavedData` tells the page (host.js) the saved data could not be read,
    // not that drawing failed.
    let (unkept, report) = host_platform::Platform::unkept();
    let host_state = host_files::open(PathBuf::from(WEB_DATA_DIR), report)
        .await
        .map_err(|error| beui_host_window::web::NamedError::new("BeSavedData", error))?;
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
    // A link the page was opened at (an invitation's, a share's or a contact's), a bearer secret:
    // taken out of the address so a reload does not open it again, and handed to the root.
    let hash = location.hash().map_err(thrown)?;
    let opened_link = ["#invite/", "#share/", "#contact/"]
        .iter()
        .any(|link| hash.starts_with(link))
        .then(|| address.clone());
    if opened_link.is_some() {
        page.set_hash("");
        location.replace(&page.href()).map_err(thrown)?;
    }
    let mut platform = host_platform::Platform::new(host_state);
    platform.data_dir = PathBuf::from(WEB_DATA_DIR);
    platform._unkept = Some(unkept);
    be_host_base::push_device::publish();
    // What the page's query says that the host does not know (`automation`) is the root's, as the
    // command line's is. None of it is logged, as an address may hold what is not meant for one.
    let mut given = Vec::new();
    let parameters = web_sys::js_sys::try_iter(&page.search_params()).map_err(thrown)?;
    for parameter in parameters.into_iter().flatten() {
        let parameter = web_sys::js_sys::Array::from(&parameter.map_err(thrown)?);
        let part = |at| parameter.get(at).as_string();
        let (Some(name), Some(value)) = (part(0), part(1)) else {
            continue;
        };
        match (name.as_str(), value.as_str()) {
            ("automation", _) => {}
            (name, "") => given.push(format!("--{name}")),
            (name, value) => given.push(format!("--{name}={value}")),
        }
    }
    let arguments = be_host_root::Arguments {
        given,
        secret: None,
    };
    root::run(platform, arguments, opened_link, options).await
}

/// Ends the process, which is done with whatever it kept. Android's threads (the activity's, the
/// GPU driver's) still run in it, so there nothing is torn down under them: its `exit` destroys
/// what they hold, and they abort.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn leave(code: i32) -> ! {
    // SAFETY: ends the process at once.
    // unsafe(ffi)
    #[cfg(target_os = "android")]
    unsafe {
        libc::_exit(code)
    };
    #[cfg(not(target_os = "android"))]
    std::process::exit(code)
}

// unsafe(ffi)
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android: beui_host_window::AndroidApp) {
    be_host_base::ops::install_method_names([]);
    let assets = android.clone();
    be_host_shipped::use_assets(move |path| {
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
    android_push::install();
    // be-root runs here as natively, from the apps the APK's assets stage beside it.
    let exit_code = match storage_root
        .or_else(storage_dir)
        .ok_or_else(|| "the application-data directory is unavailable".to_owned())
        .and_then(|data_dir| host_platform::Platform::open(data_dir).map_err(|e| e.to_string()))
        .map_err(|error| error.to_string())
        .and_then(|core| {
            beui_host_window::block_on(root::run(core, Default::default(), None, run_options()))
                .map_err(|error| error.to_string())
        }) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("be-host stopped: {error}");
            1
        }
    };

    leave(exit_code);
}

/// The name the host gives the device it runs on, as the root is told it (`host.device`): its
/// class's, or "Browser" on the page.
fn device_name(class: be_wasm_root_api::DeviceClass) -> &'static str {
    if cfg!(target_arch = "wasm32") {
        return "Browser";
    }
    match class {
        be_wasm_root_api::DeviceClass::Desktop => "Desktop",
        be_wasm_root_api::DeviceClass::Phone => "Phone",
        be_wasm_root_api::DeviceClass::Tablet => "Tablet",
        be_wasm_root_api::DeviceClass::EpaperTablet => "E-paper tablet",
    }
}

/// This device's class, which a new device profile takes (`RootSettings::ensure_profile`): an
/// e-paper display's, a phone's, or a computer's.
fn device_class() -> be_wasm_root_api::DeviceClass {
    match (display::epaper(), cfg!(target_os = "android")) {
        (true, _) => be_wasm_root_api::DeviceClass::EpaperTablet,
        (false, true) => be_wasm_root_api::DeviceClass::Phone,
        (false, false) => be_wasm_root_api::DeviceClass::Desktop,
    }
}
