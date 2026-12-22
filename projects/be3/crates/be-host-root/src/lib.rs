//! Starting a root guest, as every host does (be-host's window and page, `be BLOCK host` with no
//! UI, the deterministic test host's `SimHost`): the staged app that says it is a root, loaded as an app is and stepped
//! inline, its apps found as the host stages them (`staged_app`), the host's fonts told, and what
//! it may grant the instances it spawns.

use std::{collections::BTreeMap, sync::Arc};

use be_sdk_manifest::AppManifest;

mod data_reads;

pub use data_reads::DataReads;

/// The root a host runs when it names no other: be-root, by its manifest's id
/// (projects/be3/crates/be-root/manifest.json).
pub const BE_ROOT: &str = "be3.root";

/// The directory under a host's data directory that holds the directories the root grants the
/// instances it spawns, one per name: the block stack's instance's own (`stack`) among them. On
/// the web it is a directory of the origin private file system beside be-host's own files.
pub const GRANTED_FILES: &str = "granted";

/// The manifest of the staged app `app`, which must say it is a root.
pub fn root_manifest(app: &str) -> Result<Arc<AppManifest>, String> {
    let apps = be_host_staged::discovery::apps();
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

/// The module `module` of the staged app with the id `app_id`, as a root's sandbox spawns it
/// (`be_wasm_sandbox_host::Loader`): the manifest's `entry_point`, or one of its `workers`, staged
/// under `workers/<app id>/` (`be_host_staged::discovery::worker_file`). It is the one place that
/// maps a module's name to a file, so any other name, a path or another app's module, is refused.
pub fn staged_app(app_id: &str, module: &str) -> Result<be_wasm_sandbox_host::Staged, String> {
    let manifest = be_host_staged::discovery::manifests()
        .into_iter()
        .find(|manifest| manifest.identity.id == app_id)
        .ok_or_else(|| format!("no staged app has the id {app_id}"))?;
    let file = match module == manifest.entry_point {
        true => manifest.entry_point.clone(),
        false => be_host_staged::discovery::worker_file(app_id, module)?,
    };
    Ok(staged(file))
}

/// The staged apps' type modules by the app's id, which the block stack spawns
/// (be-wasm-sandbox-host's `Capabilities::type_modules`): natively read as `staged_app` reads a module, on the
/// web each staged beside the page under the name its manifest gives it.
pub fn staged_type_modules() -> be_wasm_sandbox_host::StagedModules {
    Arc::new(
        be_host_staged::discovery::manifests()
            .into_iter()
            .filter_map(|manifest| {
                let module = manifest.type_module()?.to_owned();
                Some((manifest.identity.id.clone(), staged(module)))
            })
            .collect(),
    )
}

/// Each staged app's workers by the app's id, which its instance spawns
/// (be-wasm-sandbox-host's `Capabilities::workers`), by the names its manifest gives them.
pub fn staged_workers() -> Arc<BTreeMap<String, be_wasm_sandbox_host::StagedModules>> {
    Arc::new(
        be_host_staged::discovery::manifests()
            .into_iter()
            .filter(|manifest| !manifest.workers.is_empty())
            .map(|manifest| {
                let app = &manifest.identity.id;
                let workers = manifest.workers.iter().map(|worker| {
                    let file = be_host_staged::discovery::worker_path(app, worker);
                    (worker.clone(), staged(file))
                });
                (app.clone(), Arc::new(workers.collect()))
            })
            .collect(),
    )
}

/// The staged module `file`: natively read from the staged apps, which every staged app's imports
/// trim the libraries it links to (`be_host_staged::discovery::staged_module`); on the web fetched
/// from beside the page.
fn staged(file: String) -> be_wasm_sandbox_host::Staged {
    #[cfg(not(target_arch = "wasm32"))]
    return be_host_staged::discovery::staged_module(file);
    #[cfg(target_arch = "wasm32")]
    return be_wasm_sandbox_host::Staged::new(file);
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
    /// The device's sound output it grants, on a host that plays any.
    pub audio: Option<Arc<dyn be_wasm_host::capabilities::Audio>>,
    /// The platform's published interfaces it grants an app whose manifest names them.
    pub platform: Option<be_wasm_root_host::Platform>,
    /// How the block stack's instance it spawns starts, if the host says.
    pub stack_start: Option<be_wasm_root_api::StackStart>,
    /// The apps it starts ahead of their first use (`host.warm-apps`): those in use last time.
    pub warm_apps: Vec<be_wasm_root_api::WarmApp>,
    /// What it last had its host keep on the device (`host.kept`).
    pub kept: Vec<u8>,
}

/// What a root guest's own work is told when the host draws nothing.
#[cfg(not(target_arch = "wasm32"))]
const NO_DEVICE: &str = "the window has no GPU renderer (BEUI_RENDERER=none)";

/// Starts the staged app `app`, which says it is a root, on the calling thread: loaded as an app
/// is, linked against the libraries it names, which every app on this device shares one compile
/// of, but stepped inline, never on a thread of its own; its staged apps found as the host finds
/// every app's; told the host's fonts; and granting what `start` says, with timers on the frame
/// clock, and the sandbox for the staged apps' type modules and each app's workers.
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
    let module = staged_app(app, &manifest.entry_point)?.load(&host.with_clock(clock.clone()))?;
    let mut root =
        be_wasm_root_host::Root::start(module, Box::new(staged_app), start.display, clock)?
            .with_fonts(root_fonts())
            .with_fallbacks(root_fallbacks);
    if let Some(stack_start) = start.stack_start {
        root = root.with_stack_start(stack_start);
    }
    Ok(root
        .with_warm_apps(start.warm_apps)
        .with_kept(start.kept)
        .with_capabilities(be_wasm_root_host::Capabilities {
            net: Some(start.net),
            audio: start.audio,
            files: Some(start.granted),
            type_modules: staged_type_modules(),
            workers: staged_workers(),
            platform: start.platform,
        }))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
