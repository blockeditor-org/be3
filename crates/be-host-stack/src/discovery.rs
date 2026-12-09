use std::{
    collections::HashMap,
    future::Future,
    sync::{Arc, RwLock},
};

use be_sdk_api::BlockTypeDescriptor;
use be_sdk_manifest::AppManifest;
use uuid::Uuid;

#[cfg(not(target_arch = "wasm32"))]
mod bundle;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
pub use bundle::{open, staged_module};
#[cfg(not(target_arch = "wasm32"))]
pub use bundle::use_assets;
#[cfg(not(target_arch = "wasm32"))]
pub use bundle::{AssetsForTesting, assets_for_testing};
#[cfg(not(target_arch = "wasm32"))]
use bundle::{fetch, scan};
#[cfg(be_guest)]
pub use web::adopt;
#[cfg(all(target_arch = "wasm32", not(be_guest)))]
pub(crate) use web::adopt;
#[cfg(target_arch = "wasm32")]
pub(crate) use web::fetched;
#[cfg(all(target_arch = "wasm32", not(be_guest)))]
pub use web::load;
#[cfg(target_arch = "wasm32")]
use web::{fetch, scan};

const INDEX: &str = "apps.json";

pub struct Apps {
    manifests: Vec<Arc<AppManifest>>,
    types: HashMap<Uuid, BlockTypeDescriptor>,
    errors: Vec<String>,
}

impl Default for Apps {
    fn default() -> Self {
        Self {
            manifests: Vec::new(),
            types: block_types(&[]),
            errors: Vec::new(),
        }
    }
}

pub fn block_types(manifests: &[Arc<AppManifest>]) -> HashMap<Uuid, BlockTypeDescriptor> {
    crate::host_block_types()
        .into_iter()
        .chain(
            manifests
                .iter()
                .flat_map(|manifest| &manifest.block_types)
                .map(|block_type| block_type.descriptor.clone()),
        )
        .map(|descriptor| (Uuid::from_bytes(descriptor.block_type), descriptor))
        .collect()
}

impl Apps {
    pub fn manifests(&self) -> &[Arc<AppManifest>] {
        &self.manifests
    }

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
        if let Some(block_type) = manifest
            .block_types
            .iter()
            .map(|block_type| Uuid::from_bytes(block_type.content_type()))
            .find(|block_type| self.types.contains_key(block_type))
        {
            self.errors.push(format!(
                "{source}: {block_type} is a block type the host or an app found first already provides"
            ));
            return;
        }
        if let Some(editor) = manifest.editors.iter().find(|editor| {
            self.manifests
                .iter()
                .flat_map(|existing| &existing.editors)
                .any(|existing| existing.id == editor.id)
        }) {
            self.errors.push(format!(
                "{source}: {} is already the id of an editor that was found first",
                Uuid::from_bytes(editor.id)
            ));
            return;
        }
        // One host per type across every app, so what a type's share dialog offers never
        // depends on which app was found first.
        if let Some(host) = manifest.hosts.iter().find(|host| {
            self.manifests
                .iter()
                .flat_map(|existing| &existing.hosts)
                .any(|existing| existing.edits == host.edits)
        }) {
            self.errors.push(format!(
                "{source}: {} already has a host component in an app found first",
                Uuid::from_bytes(host.edits)
            ));
            return;
        }
        if let Some(existing) = self
            .manifests
            .iter()
            .find(|existing| existing.identity.id == manifest.identity.id)
        {
            self.errors.push(format!(
                "{source}: {} is already the id of an app that was found first",
                existing.identity.id
            ));
            return;
        }
        for block_type in &manifest.block_types {
            self.types.insert(
                Uuid::from_bytes(block_type.content_type()),
                block_type.descriptor.clone(),
            );
        }
        self.manifests.push(Arc::new(manifest));
    }

    fn settle(&mut self) {
        loop {
            let Some(index) = self.manifests.iter().position(|manifest| {
                Self::unprovided(manifest).any(|block_type| !self.types.contains_key(&block_type))
            }) else {
                return;
            };
            let manifest = self.manifests.remove(index);
            let missing = Self::unprovided(&manifest)
                .find(|block_type| !self.types.contains_key(block_type))
                .unwrap_or_default();
            self.errors.push(format!(
                "{}: {missing} is not a block type the host or any app provides",
                manifest.identity.id
            ));
            self.types = block_types(&self.manifests);
        }
    }

    fn unprovided(manifest: &AppManifest) -> impl Iterator<Item = Uuid> + '_ {
        manifest
            .editors
            .iter()
            .flat_map(|editor| {
                editor
                    .edits
                    .block_type()
                    .into_iter()
                    .chain(editor.templates.iter().map(|template| template.block_type))
            })
            .map(Uuid::from_bytes)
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

/// Whether `load` installed the apps in this memory.
#[cfg(target_arch = "wasm32")]
#[cfg_attr(be_guest, allow(dead_code))]
pub(crate) fn loaded() -> bool {
    APPS.read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some()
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
    apps.settle();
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

pub fn block_type(content_type: Uuid) -> Option<BlockTypeDescriptor> {
    apps().types.get(&content_type).cloned()
}

pub fn exported_whole(content_type: Uuid) -> bool {
    apps()
        .manifests
        .iter()
        .flat_map(|manifest| &manifest.block_types)
        .any(|block_type| {
            block_type.exported_whole && Uuid::from_bytes(block_type.content_type()) == content_type
        })
}

/// Whether an app's manifest says `content_type` counts what is unread (`counts_unread`), so the
/// stack starts its module to count it (`unread`).
pub fn counts_unread(content_type: Uuid) -> bool {
    apps()
        .manifests
        .iter()
        .flat_map(|manifest| &manifest.block_types)
        .any(|block_type| {
            block_type.counts_unread && Uuid::from_bytes(block_type.content_type()) == content_type
        })
}

/// What a start read to find its apps: the build's id, and each manifest the index names with
/// what reading it gave, or why the index could not be read. On the web the page reads it once
/// and hands it to its host's worker as a stack starts there (`web::fetched`), since the two
/// share no memory.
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
    apps.settle();
    apps
}

pub fn manifests() -> Vec<Arc<AppManifest>> {
    apps().manifests.clone()
}

/// The levels a block of `content_type` is shared at when it is hosted: an app's manifest names
/// a host component that runs on it (guides/apps/host_services.md, "Host components"), with the
/// levels it offers (guides/blocks/hosted.md, "The share dialog"). Empty for a type no host
/// component runs on.
pub fn offered_levels(content_type: Uuid) -> Vec<be_sdk_manifest::OfferedLevel> {
    apps()
        .manifests
        .iter()
        .flat_map(|manifest| &manifest.hosts)
        .find(|host| host.edits == content_type.into_bytes())
        .map(|host| host.levels.clone())
        .unwrap_or_default()
}

pub fn entry_point(app_id: &str, entry: &str) -> Option<String> {
    apps()
        .manifests
        .iter()
        .any(|manifest| manifest.identity.id == app_id)
        .then(|| entry.to_owned())
}

/// Where a worker module of the app `app_id` is staged (crates/be-tool-buck's stage).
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
