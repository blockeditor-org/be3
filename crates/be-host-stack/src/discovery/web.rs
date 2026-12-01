use std::sync::{Mutex, PoisonError};

use super::{Apps, Read};

/// What `load` read, kept for the host's worker (`fetched`).
static READ: Mutex<Option<Read>> = Mutex::new(None);

/// Reads the app list and installs the apps it names in this memory. A guest is handed it
/// (`adopt`).
#[cfg(all(target_arch = "wasm32", not(be_guest)))]
pub async fn load() {
    adopt(super::fetch_all(|path| be_host_base::platform::http::get(path, Vec::new())).await);
}

/// Installs the apps another context read (`fetched`), without reading them again.
pub fn adopt(read: Read) {
    super::install(super::settle(&read));
    *READ.lock().unwrap_or_else(PoisonError::into_inner) = Some(read);
}

/// What `load` or `adopt` read in this memory, for a stack the page starts in its host's worker.
pub(crate) fn fetched() -> Option<Read> {
    READ.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

pub(super) fn scan() -> Apps {
    Apps::default()
}

#[cfg(all(target_arch = "wasm32", not(be_guest)))]
pub(super) fn fetch(path: String, deliver: impl FnOnce(Result<Vec<u8>, String>) + Send + 'static) {
    be_host_base::platform::http::fetch(path, Vec::new(), Default::default(), deliver);
}

/// A guest fetches no app: its spawner hands it what it knows (`adopt`).
#[cfg(be_guest)]
pub(super) fn fetch(path: String, deliver: impl FnOnce(Result<Vec<u8>, String>) + Send + 'static) {
    deliver(Err(format!(
        "a guest fetches no app, and {path} was asked for"
    )));
}
