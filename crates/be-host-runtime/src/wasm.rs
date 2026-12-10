use std::sync::{Arc, atomic::AtomicBool};

use be_host_stack::discovery;

use be_sdk_manifest::AppManifest;
use be_wasm_guest_host::thread::Threaded;
use be_wasm_host::{Host, PresentedTexture, Presenting, sandbox::Staged};

use super::{
    surface::SurfaceFrame,
    wire::Wire,
};

const NO_GPU: &str = "The app host has no graphics device.";

pub(super) type Frame = SurfaceFrame;

pub(super) type Channel = Threaded<PresentedTexture>;

/// A frame's presents, whose textures a headless runtime has no device to show.
pub(super) fn frame(_textures: Vec<PresentedTexture>, presents: u64) -> SurfaceFrame {
    SurfaceFrame {
        presents,
        damage: None,
    }
}

pub(super) fn spawn(
    app: &AppManifest,
    module: String,
) -> Result<(Channel, Arc<AtomicBool>), String> {
    // The runtime runs headless, with no device: an app that asks for one is told there is none.
    let host = Host::on_demand(|| Err(NO_GPU.to_owned()))?;
    start(app, &module, host)
}

/// The wire to `app`, which serves it the sandbox API for its workers: it may spawn only its own
/// app's workers (`be_wasm_sandbox_host::Server::for_app`), found by `staged_worker`.
pub(super) fn wire(app: &AppManifest) -> Wire {
    Wire::granting(app.extensions.clone())
        .offering(super::published::offered)
        .with_sandbox(super::backend::AppSandbox(
            be_wasm_sandbox_host::Server::for_app(
                Arc::new(be_host_base::host::wake),
                app.identity.id.clone(),
                Box::new(staged_worker),
            ),
        ))
}

/// One of the workers of the staged app with the id `app_id`, as the sandbox an app is served
/// finds it, since an app starts only its workers, never itself.
pub(super) fn staged_worker(app_id: &str, module: &str) -> Result<Staged, String> {
    discovery::worker_file(app_id, module).map(staged)
}

/// A staged module, which tells be-wasm-host what the staged apps that run import before its first
/// read (`discovery::staged_module`). A headless runtime runs only host components, so it reads
/// only the apps that have one: `be` stages the others' manifests alone, and a deployed `be` would
/// download each module it read.
fn staged(module: String) -> Staged {
    discovery::staged_module(module, |manifest| {
        !super::runtime::headless() || !manifest.hosts.is_empty()
    })
}

fn start(
    app: &AppManifest,
    module: &str,
    host: Host,
) -> Result<(Channel, Arc<AtomicBool>), String> {
    let staged = staged(module.to_owned());
    let waiting = Arc::<AtomicBool>::default();
    let channel = host.spawn(
        format!("app {}", app.identity.id),
        move |host| staged.load(host).map(Presenting),
        Arc::new(be_host_base::host::wake),
        Arc::clone(&waiting),
    )?;
    Ok((channel, waiting))
}

#[cfg(test)]
mod tests;
