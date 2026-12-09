use be_lib_stable_hash::HashSet;
use std::sync::{Arc, atomic::AtomicBool};

use be_sdk_api::ScreenDamage;
use be_sdk_manifest::AppManifest;

mod canvases;
mod overlay;
pub(super) mod presenter;
mod worker;

use super::backend::ShownFrame;
pub use canvases::{CanvasPlacement, Canvases, DrawsCanvases, offscreen};
pub(super) use canvases::{placements, set_background};
pub(super) use overlay::{Overlay, overlays};
use worker::WorkerChannel;
pub(super) use worker::{PresentedBitmap, WorkerChannel as Channel};

pub(super) type Picture = web_sys::ImageBitmap;

pub(super) type Mailbox = ();

pub(super) struct Frame {
    pictures: Vec<PresentedBitmap>,
}

impl ShownFrame for Frame {
    fn presents(&self) -> u64 {
        0
    }

    fn damage(&self) -> Option<&[ScreenDamage]> {
        None
    }

    fn set_damage(&mut self, _damage: Option<Vec<ScreenDamage>>) {}

    fn composited(&self) -> bool {
        false
    }
}

pub(super) fn prepare(_app: &AppManifest, _module: String) {}

pub(super) fn hand_over_device() {}

pub(super) fn discard_prepared() {}

/// The wire to `app`, which serves it the sandbox API for its workers, as natively: it may spawn
/// only its own app's workers (`be_wasm_sandbox_host::Server::for_app`), each in a web worker of
/// its own, started from where `worker_file` says it is staged.
pub(super) fn wire(app: &AppManifest) -> super::wire::Wire {
    super::wire::Wire::granting(app.extensions.clone())
        .offering(super::published::offered)
        .with_sandbox(super::backend::AppSandbox(
            be_wasm_sandbox_host::Server::for_app(
                Arc::new(be_host_base::host::wake),
                app.identity.id.clone(),
                Box::new(|app_id, module| {
                    super::backend::worker_file(app_id, module)
                        .map(be_wasm_sandbox_host::Staged::new)
                }),
            ),
        ))
}

/// The staged apps' type modules by the app's id, each staged beside the page under the name its
/// manifest gives it, which a guest granted the sandbox spawns (be-wasm-sandbox-host's
/// `TypeModules`), as natively.
pub fn staged_type_modules() -> be_wasm_sandbox_host::TypeModules {
    std::sync::Arc::new(
        be_host_stack::discovery::manifests()
            .into_iter()
            .filter_map(|manifest| {
                let module = manifest.type_module()?.to_owned();
                Some((
                    manifest.identity.id.clone(),
                    be_wasm_sandbox_host::Staged::new(module),
                ))
            })
            .collect(),
    )
}

/// The module `module` of the staged app with the id `app_id`, as a root's sandbox spawns it
/// (`be_wasm_sandbox_host::Loader`), as natively: the manifest's `entry_point`, staged beside the
/// page, or one of its `workers`, under `workers/<app id>/`. Any other name is refused.
pub fn staged_app(app_id: &str, module: &str) -> Result<be_wasm_sandbox_host::Staged, String> {
    let manifest = be_host_stack::discovery::manifests()
        .into_iter()
        .find(|manifest| manifest.identity.id == app_id)
        .ok_or_else(|| format!("no staged app has the id {app_id}"))?;
    if module == manifest.entry_point {
        return Ok(be_wasm_sandbox_host::Staged::new(
            manifest.entry_point.clone(),
        ));
    }
    super::backend::worker_file(app_id, module).map(be_wasm_sandbox_host::Staged::new)
}

pub(super) fn spawn(
    _app: &AppManifest,
    module: String,
) -> Result<(Channel, Mailbox, Arc<AtomicBool>), String> {
    let waiting = Arc::<AtomicBool>::default();
    WorkerChannel::start(&module, Arc::clone(&waiting)).map(|channel| (channel, (), waiting))
}

pub(super) fn frame(presented: Vec<PresentedBitmap>, _presents: u64) -> Frame {
    Frame {
        pictures: presented,
    }
}

pub(super) fn offer(_mailbox: &Mailbox, channel: &mut Channel, image: u64, picture: &Picture) {
    channel.offer(image, picture);
}

pub(super) fn withdraw(_mailbox: &Mailbox, channel: &mut Channel, image: u64) {
    channel.withdraw(image);
}

pub(super) fn export(channel: &mut Channel, surfaces: Vec<u32>) {
    channel.export(surfaces.into_iter().collect::<HashSet<u32>>());
}

pub(super) fn release(picture: &Picture) {
    picture.close();
}

pub(super) fn pictures(frame: &Frame, surfaces: &[u32]) -> Vec<(u32, Picture)> {
    frame
        .pictures
        .iter()
        .filter(|presented| surfaces.contains(&presented.surface))
        .map(|presented| (presented.surface, presented.bitmap.clone()))
        .collect()
}
