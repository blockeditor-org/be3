use std::{
    sync::{Arc, Condvar, PoisonError},
    thread::{self, JoinHandle},
};

use std::sync::Mutex;

use be_block_store::FileStore;

use super::worker::{Inbox, Shared, Start, serve};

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

/// Answers once every stack stopped ended (`guest::stopped`), which a thread may block for.
pub(super) async fn stopped() {
    wait_for_stopped();
}

impl Running {
    pub(super) fn ended(&self) -> bool {
        self.0.as_ref().is_none_or(JoinHandle::is_finished)
    }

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

/// The worker thread's stack: 8 MiB, as a main thread's. `serve`'s future is a few hundred
/// kilobytes in a debug build, and each frame it is handed through holds a copy.
const WORKER_STACK: usize = 8 << 20;

pub(super) fn spawn(
    start: Start,
    inbox: Inbox,
    shared: Arc<Mutex<Shared>>,
    changed: Arc<Condvar>,
) -> Running {
    let previous = std::mem::take(&mut *stopping());
    // What the worker reports (its notices) is its be-host's (`be_host_base::shell`).
    let shell = be_host_base::shell::current();
    let worker = thread::Builder::new()
        .name("be-host-be".into())
        .stack_size(WORKER_STACK)
        .spawn(move || {
            be_host_base::shell::enter(shell);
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

/// Lets the executor run its other tasks before going on: what a guest does a step at a time
/// (`guest::next_step`) needs no more on its own thread.
pub(super) async fn next_step() {
    let mut yielded = false;
    std::future::poll_fn(|context| match std::mem::replace(&mut yielded, true) {
        true => std::task::Poll::Ready(()),
        false => {
            context.waker().wake_by_ref();
            std::task::Poll::Pending
        }
    })
    .await;
}

pub(super) fn await_flush(sealed: std::sync::mpsc::Receiver<usize>) -> Option<usize> {
    crate::wait_for_answer(&sealed, crate::FLUSH_TIMEOUT)
}

/// A request the page side waits on: its future may run on any thread.
pub trait Request<T>: Future<Output = T> + Send + 'static {}

impl<T, F: Future<Output = T> + Send + 'static> Request<T> for F {}

/// Runs `request` on a thread of its own.
pub fn spawn_request(request: impl Request<()>) {
    thread::Builder::new()
        .name("be-host-request".into())
        .spawn(move || match tokio::runtime::Runtime::new() {
            Ok(runtime) => runtime.block_on(request),
            Err(error) => panic!("failed to start a request runtime: {error}"),
        })
        .unwrap_or_else(|error| panic!("failed to start request: {error}"));
}
