//! Starting a root guest, as every host does (be-host's window and page, `be BLOCK host` with no
//! UI, the deterministic test host's `SimHost`): its module among the files shipped with the
//! host, loaded as an app's is and stepped inline, the host's fonts told, and what it holds,
//! which it may grant the instances it spawns.

#[cfg(not(target_arch = "wasm32"))]
pub mod aside;
#[cfg(not(target_arch = "wasm32"))]
pub mod keeper;

#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;

use be_wasm_sandbox_host::{Extensions, Holds, Host, Modules};

/// The root every host runs: be-root, by its module among the files shipped
/// with the host (projects/be3/crates/be-root/BUCK).
pub const BE_ROOT: &str = "be_root.wasm";

/// The module of the instance be-root spawns first, and shows nothing until it answers: compiled while
/// the root is loaded (`be_wasm_host::ahead`), as `web/host.js` has the page do.
pub const BLOCK_STACK: &str = "stack.wasm";

/// The root that shows be-root's windows in space over it, under `BEUI_LAYERS=space`
/// (projects/be3/crates/be-space).
pub const BE_SPACE: &str = "be_space.wasm";

/// The root that draws the strip that marks a moment and the list of the reports, beside be-root in
/// a host that can record (projects/be3/crates/be-reports).
pub const BE_REPORTS: &str = "be_reports.wasm";

/// The directory under a host's data directory that holds the directories the root grants the
/// instances it spawns, one per name. On the web it is a directory of the origin private file
/// system beside be-host's own files.
pub const GRANTED_FILES: &str = "granted";

/// How many instances a root may have at once, those they spawn included, and the most bytes
/// their memories may hold together: more than any use, as an app's own are bounded by what its
/// spawner grants it.
const INSTANCES: u32 = 4096;
const MEMORY: u64 = 1 << 44;

/// The fonts the host bundles, as `be3:root` hands them to its root.
pub fn root_fonts() -> Vec<u8> {
    be_sdk_api::ops::encode(&beui_font_skrifa::FontSources::bundled().to_fonts())
}

/// What a root's `host.fallbacks` answers (`be3:root`): the system's faces for `missing`, as
/// `Fonts` encoded, or none. The root asks for each app on its own, which keeps what it asked.
#[cfg(not(target_arch = "wasm32"))]
fn root_fallbacks(missing: &[char]) -> Option<Vec<u8>> {
    beui_font_skrifa::system::fallback_fonts(missing, &mut Vec::new())
        .map(|fonts| be_sdk_api::ops::encode(&fonts))
}

/// What the root holds: every file shipped with the host as a module, and what `start` says of
/// the rest.
#[cfg(not(target_arch = "wasm32"))]
fn root_holds(start: &RootStart) -> Holds {
    Holds {
        host: Host {
            shipped: Arc::new(be_host_shipped::open),
            platform: start.platform.clone(),
            recorder: start.recorder.clone().map(Into::into),
        },
        modules: Modules::Shipped,
        instances: INSTANCES,
        memory: MEMORY,
        net: Some(start.net.clone()),
        audio: Some(start.audio.clone()),
        clock: start.clock.clone(),
        timers: true,
        files: Some(start.granted.clone()),
        display: Some(start.display.clone()),
        extensions: Extensions::All,
    }
}

/// What the root holds on the page, as natively: the page offers no platform extension yet, and
/// `granted` is a directory of the origin private file system.
#[cfg(target_arch = "wasm32")]
pub fn root_holds(granted: std::path::PathBuf) -> Holds {
    Holds {
        host: Host {
            shipped: be_wasm_sandbox_host::Shipped::beside_page(),
            sound: || Some(be_wasm_guest_host::web::Sound::Page),
            files: Default::default(),
        },
        modules: Modules::Shipped,
        instances: INSTANCES,
        memory: MEMORY,
        net: Some(()),
        audio: Some(()),
        clock: Default::default(),
        timers: true,
        files: Some(granted),
        display: Some(()),
        extensions: Extensions::All,
    }
}

/// What a host was started with that it does not know itself, which it hands its root unread.
#[derive(Clone, Default)]
pub struct Arguments {
    /// Its command line's arguments (`host.arguments`).
    pub given: Vec<String>,
    /// The secret for the root (`host.secret`).
    pub secret: Option<String>,
}

/// What a root may grant the instances it spawns, and what it draws on.
#[cfg(not(target_arch = "wasm32"))]
pub struct RootStart {
    /// The host's device, which the root and its apps draw on, connected once its window
    /// exists if not yet (`Display::pending`); `Display::none` for a host that draws nothing,
    /// whose root and apps only paint.
    pub display: be_wasm_host::Display,
    /// Where the directories it grants are kept, one per name.
    pub granted: std::path::PathBuf,
    /// The clock the root and what it spawns read and sleep on: one that follows the system's,
    /// or in a test's rounds one already held and pinned, since the root reads it as it starts.
    pub clock: be_wasm_host::Clock,
    /// The network it grants.
    pub net: Arc<dyn be_wasm_host::capabilities::Net>,
    /// The sound output it grants: `NoOutput` on a host that plays none.
    pub audio: Arc<dyn be_wasm_host::capabilities::Audio>,
    /// Makes the platform's published interfaces, which it grants an app whose manifest names
    /// them.
    pub platform: be_wasm_sandbox_host::Platform,
    /// What gives the root and its apps their tapes, if anything does.
    pub recorder: Option<Arc<dyn be_wasm_host::tape::Recorder>>,
    /// The device the host runs on (`host.device`).
    pub device: be_wasm_root_api::Device,
    /// What the host was started with that it does not know itself.
    pub arguments: Arguments,
    /// The apps it starts ahead of their first use (`host.warm-apps`): those in use last time.
    pub warm_apps: Vec<String>,
    /// What it last had its host keep on the device (`host.kept`).
    pub kept: Vec<u8>,
}

/// Starts the root guest whose module is `root` among the files shipped with the host, on the
/// calling thread: loaded as an app is, linked against the libraries it names, which every app on
/// this device shares one compile of, but stepped inline, never on a thread of its own; told the
/// host's fonts; and holding what `start` says, with timers on the frame clock.
#[cfg(not(target_arch = "wasm32"))]
pub fn start_root(root: &str, start: RootStart) -> Result<be_wasm_root_host::Root, String> {
    be_wasm_guest_host::shipped_path(root)?;
    let host = be_wasm_host::Host::drawing(start.display.clone())?;
    if root == BE_ROOT
        && let Err(error) = be_wasm_host::ahead::start(BLOCK_STACK, be_host_shipped::open)
    {
        eprintln!("{error}");
    }
    let holds = root_holds(&start);
    // The root's own sleeps and monotonic clock follow the host's frame clock, as the timers it
    // grants its instances do: one clock for all of them.
    let module = host
        .with_clock(holds.clock.clone())
        .with_recorder(start.recorder.clone().map(Into::into))
        .load_from(root, be_host_shipped::open)?;
    Ok(be_wasm_root_host::Root::start(module, holds)?
        .with_fonts(root_fonts())
        .with_fallbacks(root_fallbacks)
        .with_device(start.device)
        .with_arguments(
            start.arguments.given,
            start.arguments.secret.map(Into::into),
        )
        .with_warm_apps(start.warm_apps)
        .with_kept(start.kept))
}

/// Starts the root `app`, one of the files shipped with the host, beside the host's own: it draws
/// on `display`, reads and sleeps on `clock`, and holds nothing else, so it can spawn nothing.
#[cfg(not(target_arch = "wasm32"))]
fn start_alone(
    app: &str,
    device: be_wasm_root_api::Device,
    display: be_wasm_host::Display,
    clock: be_wasm_host::Clock,
) -> Result<be_wasm_root_host::Root, String> {
    be_wasm_guest_host::shipped_path(app)?;
    let module = be_wasm_host::Host::drawing(display.clone())?
        .with_clock(clock.clone())
        .load_from(app, be_host_shipped::open)?;
    let holds = Holds {
        display: Some(display),
        clock,
        ..Holds::nothing(Host {
            shipped: Arc::new(be_host_shipped::open),
            platform: Arc::new(|_, _, _| None),
            recorder: None,
        })
    };
    Ok(be_wasm_root_host::Root::start(module, holds)?
        .with_fonts(root_fonts())
        .with_fallbacks(root_fallbacks)
        .with_device(device))
}

#[cfg(test)]
mod tests;
