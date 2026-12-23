//! The files shipped with the root's host, as the root reads them (`host.read-file`): the apps
//! staged there, by what be-sdk-manifest's `staged` says of where each lies, and the build. The
//! host knows no app: the root spawns each one's modules by their paths, and hands an app its
//! workers and the block stack the type modules (`Grant::Sandbox`).

use std::{cell::RefCell, collections::HashSet, rc::Rc};

use be_sdk_manifest::{
    AppManifest,
    staged::{self, StagedApp},
};
use be_wasm_root_api::host::guest as host;
use be_wasm_sandbox_api::sandbox::{Module, NamedModule};

#[derive(Default)]
struct Staged {
    /// Each app listed, once per id: the first.
    apps: Vec<StagedApp>,
    /// What those of `apps` say whose manifests parse: the stack's instance says what is wrong
    /// with the others.
    manifests: Vec<AppManifest>,
    build: Option<String>,
}

thread_local! {
    static STAGED: RefCell<Rc<Staged>> = RefCell::default();
}

/// Reads what is staged, before the root spawns anything, or says why it could not: it then knows
/// no app. A build that says nothing of itself is one nothing deployed.
pub async fn read() -> Result<(), String> {
    let index = file(staged::INDEX);
    let build = file(be_lib_build_id::FILE);
    let mut apps = staged::read_index(&index.await?)?;
    let mut ids = HashSet::new();
    apps.retain(|app| ids.insert(app.id.clone()));
    STAGED.set(Rc::new(Staged {
        manifests: apps
            .iter()
            .filter_map(|app| be_sdk_manifest::manifest_from_json(&app.manifest).ok())
            .collect(),
        apps,
        build: build
            .await
            .ok()
            .and_then(|build| String::from_utf8(build).ok()),
    }));
    Ok(())
}

async fn file(path: &str) -> Result<Vec<u8>, String> {
    match host::read_file(path.to_owned()).await {
        Ok(Ok(read)) => Ok(read),
        Ok(Err(why)) => Err(format!("{path}: {why}")),
        Err(error) => Err(format!("{path}: the host answered {error:?}")),
    }
}

/// The id of the build the shipped files are of.
pub fn build() -> String {
    staged()
        .build
        .as_deref()
        .and_then(|build| be_lib_build_id::Metadata::parse(build).ok())
        .map_or_else(|| "no build id".to_owned(), |build| build.id)
}

fn staged() -> Rc<Staged> {
    STAGED.with_borrow(Rc::clone)
}

/// Whether any app is staged.
pub fn any() -> bool {
    !staged().apps.is_empty()
}

/// The apps staged, as the block stack's instance is told of them, and the build.
pub(crate) fn told() -> (Vec<be_wasm_stack_api::StagedApp>, Option<String>) {
    let staged = staged();
    let apps = staged.apps.iter().map(|app| be_wasm_stack_api::StagedApp {
        id: app.id.clone(),
        manifest: app.manifest.clone(),
        type_module_tag: app.type_module_tag,
    });
    (apps.collect(), staged.build.clone())
}

/// The entry point of the app `app` and the platform extensions its manifest names, if it is
/// staged.
pub(crate) fn entry(app: &str) -> Option<(String, Vec<String>)> {
    let staged = staged();
    let manifest = staged
        .manifests
        .iter()
        .find(|manifest| manifest.identity.id == app)?;
    Some((manifest.entry_point.clone(), manifest.extensions.clone()))
}

/// The workers of the app `app`, by the names its manifest gives them, which its instance spawns.
pub(crate) fn workers(app: &str) -> Vec<NamedModule> {
    let staged = staged();
    let workers = staged
        .manifests
        .iter()
        .filter(|manifest| manifest.identity.id == app)
        .flat_map(|manifest| &manifest.workers);
    workers
        .map(|worker| NamedModule {
            name: worker.clone(),
            module: Module::Named(staged::worker_path(app, worker)),
        })
        .collect()
}

/// The staged apps' type modules, by the app's id, which the block stack's instance spawns.
pub(crate) fn type_modules() -> Vec<NamedModule> {
    let staged = staged();
    let modules = staged.manifests.iter().filter_map(|manifest| {
        Some(NamedModule {
            name: manifest.identity.id.clone(),
            module: Module::Named(manifest.type_module()?.to_owned()),
        })
    });
    modules.collect()
}

/// Reads the staged data of the app `app`: its listing for no `path`, else the file `path` among
/// its files, which must be a plain relative path.
pub(crate) async fn read_data(app: &str, path: Option<&str>) -> Result<Vec<u8>, String> {
    file(&staged::data_file(app, path)).await
}
