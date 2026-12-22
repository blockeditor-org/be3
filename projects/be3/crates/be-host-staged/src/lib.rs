//! The staged apps, as whatever runs their editors or reads their block types finds them: natively
//! from the index shipped beside the executable (be-sdk-manifest's `staged`), in a guest from what
//! its spawner handed it (`adopt`).

use std::sync::{Arc, PoisonError, RwLock};

use be_sdk_manifest::{AppManifest, staged::StagedApp};

/// The apps staged, as their manifests read: each one that parses, once per app id, and why any
/// other was left out. What a manifest says beyond that (its block types and editors, which
/// another app's may take first) is the block stack's to settle (be-host-stack's `apps`).
#[derive(Default)]
pub struct Apps {
    manifests: Vec<Arc<AppManifest>>,
    /// Each app's type module's session tag, in the order of `manifests`.
    tags: Vec<Option<[u8; 32]>>,
    errors: Vec<String>,
}

impl Apps {
    fn new(staged: impl IntoIterator<Item = StagedApp>) -> Self {
        let mut apps = Self::default();
        for app in staged {
            apps.add(app);
        }
        apps
    }

    /// Each staged app's manifest, in the order the index lists them.
    pub fn manifests(&self) -> &[Arc<AppManifest>] {
        &self.manifests
    }

    /// Why an app listed was left out: its manifest could not be parsed, or another app found
    /// first has its id.
    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    /// The session tag of the type module of the app `app` (projects/be3/guides/type_modules.md).
    pub fn type_module_tag(&self, app: &str) -> Result<[u8; 32], String> {
        self.manifests
            .iter()
            .zip(&self.tags)
            .find(|(manifest, _)| manifest.identity.id == app)
            .and_then(|(_, tag)| *tag)
            .ok_or_else(|| format!("no type module of {app} is staged"))
    }

    fn add(&mut self, app: StagedApp) {
        let manifest = match be_sdk_manifest::manifest_from_json(&app.manifest) {
            Ok(manifest) => manifest,
            Err(error) => {
                self.errors.push(format!("{}: {error}", app.id));
                return;
            }
        };
        if self
            .manifests
            .iter()
            .any(|existing| existing.identity.id == manifest.identity.id)
        {
            self.errors.push(format!(
                "{}: {} is already the id of an app that was found first",
                app.id, manifest.identity.id
            ));
            return;
        }
        self.manifests.push(Arc::new(manifest));
        self.tags.push(app.type_module_tag);
    }
}

static APPS: RwLock<Option<Arc<Apps>>> = RwLock::new(None);

pub fn apps() -> Arc<Apps> {
    if let Some(apps) = APPS.read().unwrap_or_else(PoisonError::into_inner).as_ref() {
        return Arc::clone(apps);
    }
    let mut held = APPS.write().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(held.get_or_insert_with(|| Arc::new(found())))
}

pub fn manifests() -> Vec<Arc<AppManifest>> {
    apps().manifests.clone()
}

#[cfg(not(target_arch = "wasm32"))]
fn found() -> Apps {
    let index = be_host_shipped::read(be_sdk_manifest::staged::INDEX)
        .and_then(|index| be_sdk_manifest::staged::read_index(&index));
    match index {
        Ok(staged) => Apps::new(staged),
        Err(error) => Apps {
            errors: vec![error],
            ..Apps::default()
        },
    }
}

/// A guest finds none itself: its spawner hands it those it knows (`adopt`).
#[cfg(target_arch = "wasm32")]
fn found() -> Apps {
    Apps::default()
}

/// Puts the apps a guest's spawner handed it in place of those before.
#[cfg(target_arch = "wasm32")]
pub fn adopt(staged: Vec<StagedApp>) {
    *APPS.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(Apps::new(staged)));
}

/// Puts these manifests, `(source, document)`, in place of the apps found, for a test whose host
/// stages none, until the answer is dropped: the apps found are the process's, which other tests
/// in it share. Fails on one discovery would refuse.
#[cfg(not(target_arch = "wasm32"))]
#[must_use = "the manifests are in place only while this is held"]
pub fn install_for_testing(manifests: &[(&str, &str)]) -> InstalledForTesting {
    let apps = Apps::new(manifests.iter().map(|(source, document)| StagedApp {
        id: (*source).to_owned(),
        manifest: (*document).to_owned(),
        type_module_tag: None,
    }));
    assert!(apps.errors.is_empty(), "{:?}", apps.errors);
    let before = APPS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .replace(Arc::new(apps));
    InstalledForTesting(before)
}

/// Manifests a test put in place (`install_for_testing`), until it is dropped.
#[cfg(not(target_arch = "wasm32"))]
pub struct InstalledForTesting(Option<Arc<Apps>>);

#[cfg(not(target_arch = "wasm32"))]
impl Drop for InstalledForTesting {
    fn drop(&mut self) {
        *APPS.write().unwrap_or_else(PoisonError::into_inner) = self.0.take();
    }
}

/// Reads the staged data of `app`: its listing for no `path`, else the file `path` among its
/// files, which must be a plain relative path (`shipped_path`).
#[cfg(not(target_arch = "wasm32"))]
pub fn read_data(app: &str, path: Option<&str>) -> Result<Vec<u8>, String> {
    let known = apps()
        .manifests
        .iter()
        .any(|manifest| manifest.identity.id == app);
    if !known {
        return Err(format!("{app} is not an app this host found"));
    }
    let path = be_sdk_manifest::staged::data_file(app, path);
    be_wasm_guest_host::shipped_path(&path)?;
    be_host_shipped::read(&path).map_err(|error| format!("{path}: {error}"))
}
