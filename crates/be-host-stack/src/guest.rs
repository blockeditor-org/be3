//! The worker in a guest (plans/host_as_platform_adapter.md, step 5d2): the block stack's
//! instance runs its loop on the guest's executor, beside the reader, with its objects in the
//! directory its spawner granted it.

use std::{
    cell::RefCell,
    sync::{Arc, Condvar, Mutex},
};

use be_block_store::FileStore;

use super::worker::{Inbox, Shared, Start, serve};

thread_local! {
    /// The stacks stopped whose loop may not have ended yet: a new one waits for them before it
    /// opens the store they kept, as natively a new worker joins the previous one's thread.
    static STOPPING: RefCell<Vec<tokio::sync::oneshot::Receiver<()>>> =
        const { RefCell::new(Vec::new()) };
    /// Whether a stack's loop runs: one at a time, as two would share the store.
    static SERVING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A stack's loop on the executor, which says when it ended.
pub(super) struct Running(Option<tokio::sync::oneshot::Receiver<()>>);

/// Nothing here may wait: a stack that stopped is awaited by the next one to start instead.
pub(super) fn wait_for_stopped() {}

impl Running {
    pub(super) fn stop(&mut self) {
        if let Some(ended) = self.0.take() {
            STOPPING.with_borrow_mut(|stopping| stopping.push(ended));
        }
    }
}

pub(super) fn spawn(
    start: Start,
    inbox: Inbox,
    shared: Arc<Mutex<Shared>>,
    changed: Arc<Condvar>,
) -> Running {
    let previous = STOPPING.with_borrow_mut(std::mem::take);
    let (ending, ended) = tokio::sync::oneshot::channel();
    let directory = start.config.data_dir.join("be-objects");
    let store = move || {
        FileStore::open(&directory)
            .map_err(|error| format!("the local object store cannot open: {error}"))
    };
    spawn_local(async move {
        for previous in previous {
            let _ = previous.await;
        }
        assert!(
            !SERVING.replace(true),
            "a stack's loop started while the last one's still ran"
        );
        serve(start, store, inbox, shared, changed).await;
        SERVING.set(false);
        let _ = ending.send(());
    });
    Running(Some(ended))
}

/// Spawns `task` on the guest's executor in the scope of the task polled now
/// (`seen::scope`): the worker's tasks see the worker's mark, the reader's none.
pub(super) fn spawn_local(task: impl Future<Output = ()> + 'static) {
    be_wasm_ops::guest::spawn(super::seen::scope::scoped(task));
}

/// Nothing runs first in a guest: it keeps its files itself.
pub(super) fn first() {}

/// A guest waits on nothing: what is sealed is sealed as its worker takes the stop, and what is
/// not when its host drops the instance is lost (plans/host_as_platform_adapter.md, 5d2a).
pub(super) fn await_flush(_: std::sync::mpsc::Receiver<usize>) -> Option<usize> {
    None
}
