use std::{
    future::Future,
    sync::{Arc, RwLock},
};

use be_sdk_manifest::AppManifest;

#[cfg(not(target_arch = "wasm32"))]
mod bundle;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
pub use bundle::use_assets;
#[cfg(not(target_arch = "wasm32"))]
pub use bundle::{AssetsForTesting, assets_for_testing};
#[cfg(not(target_arch = "wasm32"))]
use bundle::{fetch, scan};
#[cfg(not(target_arch = "wasm32"))]
pub use bundle::{open, runs_only, staged_module};
#[cfg(be_guest)]
pub use web::adopt;
#[cfg(all(target_arch = "wasm32", not(be_guest)))]
pub(crate) use web::fetched;
#[cfg(all(target_arch = "wasm32", not(be_guest)))]
pub use web::load;
#[cfg(target_arch = "wasm32")]
use web::{fetch, scan};

const INDEX: &str = "apps.json";

/// The apps staged, as their manifests read: each one that parses, once per app id, and why any
/// other was left out. What a manifest says beyond that (its block types and editors, which
/// another app's may take first) is the block stack's to settle (be-host-stack's `apps`).
#[derive(Default)]
pub struct Apps {
    manifests: Vec<Arc<AppManifest>>,
    errors: Vec<String>,
}

impl Apps {
    /// Each staged app's manifest, in the order the staged list names them.
    pub fn manifests(&self) -> &[Arc<AppManifest>] {
        &self.manifests
    }

    /// Why a manifest named was left out: it could not be read or parsed, or another app found
    /// first has its id.
    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    fn add(&mut self, source: &str, document: &str) {
        let manifest = match be_sdk_manifest::manifest_from_json(document) {
            Ok(manifest) => manifest,
            Err(error) => {
                self.errors.push(format!("{source}: {error}"));
                return;
            }
        };
        if self
            .manifests
            .iter()
            .any(|existing| existing.identity.id == manifest.identity.id)
        {
            self.errors.push(format!(
                "{source}: {} is already the id of an app that was found first",
                manifest.identity.id
            ));
            return;
        }
        self.manifests.push(Arc::new(manifest));
    }

    fn error(&mut self, source: &str, error: impl std::fmt::Display) {
        self.errors.push(format!("{source}: {error}"));
    }
}

static APPS: RwLock<Option<Arc<Apps>>> = RwLock::new(None);

pub fn apps() -> Arc<Apps> {
    if let Some(apps) = APPS
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
    {
        return Arc::clone(apps);
    }
    let mut held = APPS
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Arc::clone(held.get_or_insert_with(|| Arc::new(scan())))
}

#[cfg(target_arch = "wasm32")]
fn install(apps: Apps) {
    *APPS
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::new(apps));
}

/// Puts these manifests, `(source, document)`, in place of the apps found, for a test whose host
/// stages none, until the answer is dropped: the apps found are the process's, which other tests
/// in it share. Fails on one discovery would refuse.
#[cfg(not(target_arch = "wasm32"))]
#[must_use = "the manifests are in place only while this is held"]
pub fn install_for_testing(manifests: &[(&str, &str)]) -> InstalledForTesting {
    let mut apps = Apps::default();
    for (source, document) in manifests {
        apps.add(source, document);
    }
    assert!(apps.errors.is_empty(), "{:?}", apps.errors);
    let before = APPS
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .replace(Arc::new(apps));
    InstalledForTesting(before)
}

/// Manifests a test put in place (`install_for_testing`), until it is dropped.
#[cfg(not(target_arch = "wasm32"))]
pub struct InstalledForTesting(Option<Arc<Apps>>);

#[cfg(not(target_arch = "wasm32"))]
impl Drop for InstalledForTesting {
    fn drop(&mut self) {
        *APPS
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = self.0.take();
    }
}

/// What a start read to find its apps: the build's id, and each manifest the index names with
/// what reading it gave, or why the index could not be read. On the web the page reads it once,
/// and hands it to the root's stack instance it starts (`types::staged_for_instance`), since the
/// two share no memory.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Read {
    build_id: Option<String>,
    // Each manifest's name with its text or why it failed, or why the listing failed: as handed to
    // the worker.
    #[allow(clippy::type_complexity)]
    manifests: Result<Vec<(String, Result<String, String>)>, String>,
}

impl Read {
    /// The apps a host hands a stack it starts in a guest (`adopt`): each manifest's name with
    /// its text, and the build's metadata if the guest is to install it.
    pub fn new(build_id: Option<String>, manifests: Vec<(String, String)>) -> Self {
        Self {
            build_id,
            manifests: Ok(manifests
                .into_iter()
                .map(|(name, text)| (name, Ok(text)))
                .collect()),
        }
    }
}

/// What the bundle beside the executable stages, read afresh: the build's metadata and each
/// app's manifest, as discovery finds them.
#[cfg(not(target_arch = "wasm32"))]
pub fn bundle() -> Read {
    bundle::read_bundle()
}

impl Read {
    /// The build's metadata, and each manifest's name with its text, as a host hands them to a
    /// stack it starts in a guest (`Read::new`). One that could not be read is left out, and
    /// so is every one when the listing could not be.
    pub fn into_parts(self) -> (Option<String>, Vec<(String, String)>) {
        let manifests = self
            .manifests
            .map(|manifests| {
                manifests
                    .into_iter()
                    .filter_map(|(name, text)| Some((name, text.ok()?)))
                    .collect()
            })
            .unwrap_or_default();
        (self.build_id, manifests)
    }
}

#[cfg_attr(be_guest, allow(dead_code))]
async fn fetch_all<F>(read: impl Fn(String) -> F) -> Read
where
    F: Future<Output = Result<Vec<u8>, String>>,
{
    let (id, index) = futures_util::join!(
        read(be_lib_build_id::FILE.to_owned()),
        read(INDEX.to_owned())
    );
    let index = index.and_then(|document| {
        serde_json::from_slice::<Vec<String>>(&document).map_err(|error| error.to_string())
    });
    let manifests = match index {
        Ok(manifests) => {
            let documents = futures_util::future::join_all(
                manifests.iter().map(|manifest| read(manifest.clone())),
            )
            .await;
            Ok(manifests
                .into_iter()
                .zip(documents)
                .map(|(manifest, read)| {
                    let document = read.and_then(|bytes| {
                        String::from_utf8(bytes).map_err(|error| error.to_string())
                    });
                    (manifest, document)
                })
                .collect())
        }
        Err(error) => Err(error),
    };
    Read {
        build_id: id.ok().map(|id| String::from_utf8_lossy(&id).into_owned()),
        manifests,
    }
}

/// The apps `read` found, and the build's id installed.
fn settle(read: &Read) -> Apps {
    if let Some(id) = &read.build_id {
        let _ = be_lib_build_id::install_metadata(id);
    }
    let mut apps = Apps::default();
    match &read.manifests {
        Ok(manifests) => {
            for (manifest, document) in manifests {
                match document {
                    Ok(document) => apps.add(manifest, document),
                    Err(error) => apps.error(manifest, error),
                }
            }
        }
        Err(error) => apps.error(INDEX, error),
    }
    apps
}

pub fn manifests() -> Vec<Arc<AppManifest>> {
    apps().manifests.clone()
}

pub fn entry_point(app_id: &str, entry: &str) -> Option<String> {
    apps()
        .manifests
        .iter()
        .any(|manifest| manifest.identity.id == app_id)
        .then(|| entry.to_owned())
}

/// Where a worker module of the app `app_id` is staged (projects/be3/crates/be-tool-package's stage).
pub fn worker_path(app_id: &str, worker: &str) -> String {
    format!("workers/{app_id}/{worker}")
}

/// Where the worker `module` of the staged app with the id `app_id` is staged, relative to the
/// staged apps, if its manifest names it under `workers`: the one place that maps a worker's name
/// to a file on every platform, so any other name, a path or another app's module, is refused.
pub fn worker_file(app_id: &str, module: &str) -> Result<String, String> {
    let manifest = manifests()
        .into_iter()
        .find(|manifest| manifest.identity.id == app_id)
        .ok_or_else(|| format!("no staged app has the id {app_id}"))?;
    if manifest.workers.iter().any(|worker| worker == module) {
        return Ok(worker_path(app_id, module));
    }
    Err(format!("{app_id} stages no worker named {module:?}"))
}

const DATA: &str = "data";
const DATA_INDEX: &str = "index.json";
const DATA_FILES: &str = "files";

/// Reads the staged data of `app_id`: its listing (`data/APP/index.json`) for no `path`, else
/// the file `path` among its files, which must be a plain relative path.
pub fn read_data(
    app_id: &str,
    path: Option<&str>,
    deliver: impl FnOnce(Result<Vec<u8>, String>) + Send + 'static,
) {
    match path {
        None => staged(app_id, DATA_INDEX, deliver),
        Some(path) if !plain(path) => {
            deliver(Err(format!("{path:?} is not a plain relative path")))
        }
        Some(path) => staged(app_id, &format!("{DATA_FILES}/{path}"), deliver),
    }
}

fn staged(
    app_id: &str,
    path: &str,
    deliver: impl FnOnce(Result<Vec<u8>, String>) + Send + 'static,
) {
    let apps = apps();
    if !plain(app_id)
        || !apps
            .manifests
            .iter()
            .any(|manifest| manifest.identity.id == app_id)
    {
        return deliver(Err(format!("{app_id} is not an app this host found")));
    }
    let relative = format!("{DATA}/{app_id}/{path}");
    fetch(relative.clone(), move |read| {
        deliver(read.map_err(|error| format!("{relative}: {error}")));
    });
}

fn plain(path: &str) -> bool {
    !path.is_empty()
        && path.split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || "._-".contains(character))
        })
}
