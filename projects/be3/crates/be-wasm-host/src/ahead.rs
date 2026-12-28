//! A shipped module compiled before anything loads it: the one a host knows its root will spawn
//! first (the block stack's), compiled while the root itself is loaded, as the page does on the web
//! (`be_wasm_guest_host::web::ahead`).

use std::sync::Mutex;
use std::thread::JoinHandle;

use crate::Stored;
use crate::engine::{self, Module};

/// Each module being compiled, or compiled and yet to be loaded, by the name it is read by.
static AHEAD: Mutex<Vec<(String, JoinHandle<Result<Module, String>>)>> = Mutex::new(Vec::new());

/// Has the next load of the app `entry` (`Host::load_from`) find it compiled, from what `read`
/// reads. One that cannot be is loaded then as any other, which says why.
pub fn start(
    entry: &str,
    read: impl Fn(&str) -> Result<Stored, String> + Send + 'static,
) -> Result<(), String> {
    let mut ahead = AHEAD.lock().unwrap_or_else(|held| held.into_inner());
    if ahead.iter().any(|(held, _)| held == entry) {
        return Ok(());
    }
    let name = entry.to_owned();
    let compiling = std::thread::Builder::new()
        .name(name.clone())
        .spawn(move || {
            // The host waits for its root, not for this.
            be_wasm_thread_priority::normal();
            compile(read(&name)?.into_bytes()?)
        })
        .map_err(|error| format!("{entry} could not be compiled ahead: {error}"))?;
    ahead.push((entry.to_owned(), compiling));
    Ok(())
}

fn compile(bytes: Vec<u8>) -> Result<Module, String> {
    let source = engine::Source::whole(crate::source(bytes)?)?;
    // A memory of its own is held to the limit of whoever loads it (`engine::limited`), which is
    // not known here.
    if source.shape.memory_import().is_none() {
        return Err("it does not import its memory".to_owned());
    }
    engine::apart(|scope| engine::compile(scope, &source))
}

/// The module `entry`, once it is compiled, if it was started ahead: for one load.
pub(crate) fn take(entry: &str) -> Option<Module> {
    let compiling = {
        let mut ahead = AHEAD.lock().unwrap_or_else(|held| held.into_inner());
        let at = ahead.iter().position(|(held, _)| held == entry)?;
        ahead.swap_remove(at).1
    };
    compiling.join().ok()?.ok()
}
