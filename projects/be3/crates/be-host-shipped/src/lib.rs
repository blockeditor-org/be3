//! The files shipped with a host natively, by their paths (`open`): the modules a root's sandbox
//! runs, the libraries they link and what the root reads as data. On the web they are the
//! bundle's, which the page and its workers fetch by URL.
#![cfg(not(target_arch = "wasm32"))]

use std::sync::OnceLock;

use be_wasm_host::Stored;

type Assets = Box<dyn Fn(&str) -> Result<Vec<u8>, String> + Send + Sync>;

static ASSETS: OnceLock<Assets> = OnceLock::new();

/// Reads the files through `read_asset` rather than from beside the executable: Android's
/// assets, or a deployed `be`'s release, downloaded as it is read (be-tool-cli's `release`).
/// Called before anything reads one.
pub fn use_assets(read_asset: impl Fn(&str) -> Result<Vec<u8>, String> + Send + Sync + 'static) {
    let _ = ASSETS.set(Box::new(read_asset));
    if let Ok(id) = read(be_lib_build_id::FILE) {
        let _ = be_lib_build_id::install_metadata(&String::from_utf8_lossy(&id));
    }
}

/// The file at `path`, to be read once.
pub fn open(path: &str) -> Result<Stored, String> {
    match ASSETS.get() {
        Some(read_asset) => read_asset(path).map(Stored::Bytes),
        #[cfg(target_os = "android")]
        None => Err("the host's assets were not given".to_owned()),
        #[cfg(not(target_os = "android"))]
        None => Stored::file(be_lib_build_id::bundle_file(path)?),
    }
}

pub fn read(path: &str) -> Result<Vec<u8>, String> {
    open(path)?.into_bytes()
}
