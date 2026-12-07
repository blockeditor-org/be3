use std::{
    sync::{Arc, Condvar, PoisonError},
    thread::{self, JoinHandle},
    time::Duration,
};

use std::sync::Mutex;

use be_block_store::FileStore;

use super::worker::{Inbox, Shared, Start, serve};

const FLUSH_TIMEOUT: Duration = Duration::from_secs(5);

/// What a test shortens `FLUSH_TIMEOUT` to while it flushes, or stops, with the server silent
/// (`tests::flushes_give_up_sooner`): such a flush seals at once, but its answer waits on the
/// server, so it would wait out the whole limit.
#[cfg(test)]
pub(super) static FLUSH_LIMIT: Mutex<Option<Duration>> = Mutex::new(None);

pub(super) struct Running(Option<JoinHandle<()>>);

fn stopping() -> std::sync::MutexGuard<'static, Vec<JoinHandle<()>>> {
    static STOPPING: std::sync::Mutex<Vec<JoinHandle<()>>> = std::sync::Mutex::new(Vec::new());
    STOPPING.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn wait_for_stopped() {
    let workers = std::mem::take(&mut *stopping());
    for worker in workers {
        let _ = worker.join();
    }
}

impl Running {
    pub(super) fn stop(&mut self) {
        if let Some(worker) = self.0.take() {
            stopping().push(worker);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn abandon(&mut self) {
        self.0 = None;
    }
}

pub(super) fn spawn(
    start: Start,
    inbox: Inbox,
    shared: Arc<Mutex<Shared>>,
    changed: Arc<Condvar>,
) -> Running {
    let previous = std::mem::take(&mut *stopping());
    let worker = thread::Builder::new()
        .name("be-host-be".into())
        .spawn(move || {
            for worker in previous {
                let _ = worker.join();
            }
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(error) => {
                    shared.lock().unwrap_or_else(PoisonError::into_inner).error =
                        Some(format!("the new block stack cannot start: {error}"));
                    return;
                }
            };
            let directory = start.config.data_dir.join("be-objects");
            let store = move || {
                FileStore::open(&directory)
                    .map_err(|error| format!("the local object store cannot open: {error}"))
            };
            tokio::task::LocalSet::new()
                .block_on(&runtime, serve(start, store, inbox, shared, changed));
        })
        .ok();
    Running(worker)
}

pub(super) fn spawn_local(task: impl Future<Output = ()> + 'static) {
    tokio::task::spawn_local(task);
}

/// Nothing runs first natively: the host keeps its files itself.
pub(super) fn first() {}

pub(super) fn await_flush(sealed: std::sync::mpsc::Receiver<usize>) -> Option<usize> {
    #[cfg(test)]
    let limit = FLUSH_LIMIT
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .unwrap_or(FLUSH_TIMEOUT);
    #[cfg(not(test))]
    let limit = FLUSH_TIMEOUT;
    crate::wait_for_answer(&sealed, limit)
}
