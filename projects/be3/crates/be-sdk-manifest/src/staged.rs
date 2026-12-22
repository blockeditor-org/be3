//! Where a program's apps are staged (projects/be3/crates/be-tool-package's stage), as whatever
//! runs them finds them: the root, among the files its host ships, and `be`. Each path is relative
//! to the program's directory, or on the web to the bundle's root.

use serde::{Deserialize, Serialize};

/// The file that lists the apps staged: a `Vec<StagedApp>`, as JSON.
pub const INDEX: &str = "apps.json";

/// An app staged, as `INDEX` lists it: its entry point lies under the name its manifest gives it,
/// as does its type module.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagedApp {
    pub id: String,
    /// Its manifest's text (`manifest_from_json`).
    pub manifest: String,
    /// The SHA-256 of its type module, if it has one: the tag of its sessions
    /// (projects/be3/guides/type_modules.md).
    pub type_module_tag: Option<[u8; 32]>,
}

/// The apps `index`, the contents of `INDEX`, lists.
pub fn read_index(index: &[u8]) -> Result<Vec<StagedApp>, String> {
    serde_json::from_slice(index).map_err(|error| format!("{INDEX}: {error}"))
}

/// Where the worker module `worker` of the app `app`, as its manifest names it, is staged.
pub fn worker_path(app: &str, worker: &str) -> String {
    format!("workers/{app}/{worker}")
}

/// Where the read-only data of the app `app` is staged: its listing for no `path`, else the file
/// `path` among its files.
pub fn data_file(app: &str, path: Option<&str>) -> String {
    match path {
        None => data_path(app, "index.json"),
        Some(path) => data_path(app, &format!("files/{path}")),
    }
}

/// Where `path` of the directory of the app `app`'s read-only data is staged (`data_file`).
pub fn data_path(app: &str, path: &str) -> String {
    format!("data/{app}/{path}")
}
