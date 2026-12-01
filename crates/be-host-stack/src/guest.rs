//! The worker in a guest (plans/host_as_platform_adapter.md, step 5d2): the block stack's
//! instance runs its loop on the guest's executor, beside the reader, with its objects in the
//! directory its spawner granted it.

use std::sync::{Arc, Condvar, Mutex};

use be_block_store::FileStore;

use super::worker::{Inbox, Shared, Start, serve};

pub(super) struct Running;

pub(super) fn wait_for_stopped() {}

impl Running {
    pub(super) fn stop(&mut self) {}
}

pub(super) fn spawn(
    start: Start,
    inbox: Inbox,
    shared: Arc<Mutex<Shared>>,
    changed: Arc<Condvar>,
) -> Running {
    let directory = start.config.data_dir.join("be-objects");
    let store = move || {
        FileStore::open(&directory)
            .map_err(|error| format!("the local object store cannot open: {error}"))
    };
    spawn_local(serve(start, store, inbox, shared, changed));
    Running
}

/// Spawns `task` on the guest's executor in the scope of the task polled now
/// (`seen::scope`): the worker's tasks see the worker's mark, the reader's none.
pub(super) fn spawn_local(task: impl Future<Output = ()> + 'static) {
    be_wasm_ops::guest::spawn(super::seen::scope::scoped(task));
}

/// Nothing runs first in a guest: it keeps its files itself.
pub(super) fn first() {}

/// A guest waits on nothing: what is sealed is sealed when its host stops it.
pub(super) fn await_flush(_: std::sync::mpsc::Receiver<usize>) -> Option<usize> {
    None
}
