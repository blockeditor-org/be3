//! Starting a root guest, as every native host does (be-host's window, the deterministic test
//! host's `SimHost`): the staged app that says it is a root, loaded
//! as an app is and stepped inline, its apps found as the host stages them, the host's fonts
//! told, and what it may grant the instances it spawns.

use std::{sync::Arc, time::Duration};

use be_sdk_manifest::AppManifest;

/// What a root guest's own work is told when the host draws nothing.
#[cfg(not(target_arch = "wasm32"))]
const NO_DEVICE: &str = "the window has no GPU renderer (BEUI_RENDERER=none)";

/// The manifest of the staged app `app`, which must say it is a root.
pub fn root_manifest(app: &str) -> Result<Arc<AppManifest>, String> {
    let apps = be_host_stack::discovery::apps();
    let manifest = apps
        .manifests()
        .iter()
        .find(|manifest| manifest.identity.id == app)
        .cloned()
        .ok_or_else(|| {
            let mut why = format!("no staged app has the id {app}");
            for error in apps.errors() {
                why.push_str(&format!("; {error}"));
            }
            why
        })?;
    if !manifest.root {
        return Err(format!(
            "{app} is an app, not a root: its manifest does not say \"root\": true"
        ));
    }
    Ok(manifest)
}

/// The fonts the host bundles, which it tells its apps, as `be3:root` hands them to its root.
pub fn root_fonts() -> Vec<u8> {
    be_sdk_api::ops::encode(&crate::bundled_fonts())
}

/// A time on the frame clock in nanoseconds, as `be3:root`'s frames take it.
pub fn nanos(time: Duration) -> u64 {
    u64::try_from(time.as_nanos()).unwrap_or(u64::MAX)
}

/// What a root may grant the instances it spawns, and what it draws on.
#[cfg(not(target_arch = "wasm32"))]
pub struct RootStart {
    /// The host's device, which the root and its apps draw on, connected once its window
    /// exists if not yet (`Display::pending`); none for a host that draws nothing, whose root
    /// and apps only paint.
    pub display: Option<be_wasm_host::Display>,
    /// Where the directories it grants are kept, one per name.
    pub granted: std::path::PathBuf,
    /// The network it grants.
    pub net: Arc<dyn be_wasm_host::capabilities::Net>,
    /// The platform's published interfaces it grants an app whose manifest names them.
    pub platform: Option<be_wasm_root_host::Platform>,
    /// How the block stack's instance it spawns starts, if the host says.
    pub stack_start: Option<be_wasm_root_api::StartConfig>,
    /// The apps it starts ahead of their first use (`host.warm-apps`): those in use last time.
    pub warm_apps: Vec<be_wasm_root_api::WarmApp>,
}

/// Starts the staged app `app`, which says it is a root, on the calling thread: loaded as an app
/// is, linked against the libraries it names, which every app on this device shares one compile
/// of, but stepped inline, never on a thread of its own; its staged apps found as the host finds
/// every app's; told the host's fonts; and granting what `start` says, with timers on the frame
/// clock and the staged apps' type modules.
#[cfg(not(target_arch = "wasm32"))]
pub fn start_root(app: &str, start: RootStart) -> Result<be_wasm_root_host::Root, String> {
    let manifest = root_manifest(app)?;
    let host = match start.display.clone() {
        Some(display) => be_wasm_host::Host::drawing(display)?,
        None => be_wasm_host::Host::on_demand(|| Err(NO_DEVICE.to_owned()))?,
    };
    // The root's own sleeps and monotonic clock follow the host's frame clock, as the timers it
    // grants its instances do: one clock for all of them.
    let clock = be_wasm_host::Clock::default();
    let module =
        crate::staged_app(app, &manifest.entry_point)?.load(&host.with_clock(clock.clone()))?;
    let mut root =
        be_wasm_root_host::Root::start(module, Box::new(crate::staged_app), start.display, clock)?
            .with_fonts(root_fonts())
            .with_fallbacks(crate::fonts::root_fallbacks);
    if let Some(stack_start) = start.stack_start {
        root = root.with_stack_start(stack_start);
    }
    Ok(root
        .with_warm_apps(start.warm_apps)
        .with_capabilities(be_wasm_root_host::Capabilities {
            net: Some(start.net),
            files: Some(start.granted),
            type_modules: Some(crate::staged_type_modules()),
            platform: start.platform,
        }))
}
