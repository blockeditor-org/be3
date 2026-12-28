//! The worker in a guest: the block stack's
//! instance runs its loop on the guest's executor, beside the reader, with its objects in the
//! directory its spawner granted it.

use std::{
    cell::RefCell,
    sync::{Arc, Condvar, Mutex},
};

use be_block_store::FileStore;
use futures_util::future::FutureExt;

use super::worker::{Inbox, Shared, Start, serve};

thread_local! {
    /// The stacks stopped whose loop may not have ended yet: a new one waits for them before it
    /// opens the store they kept, as natively a new worker joins the previous one's thread.
    static STOPPING: RefCell<Vec<Ended>> = const { RefCell::new(Vec::new()) };
    /// Whether a stack's loop runs: one at a time, as two would share the store.
    static SERVING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Answers once a stack's loop ended.
type Ended = futures_util::future::Shared<tokio::sync::oneshot::Receiver<()>>;

/// A stack's loop on the executor, which says when it ended.
pub(super) struct Running(Option<Ended>);

/// Answers once every stack stopped in this guest ended its loop, having kept what its open
/// replicas held: `stop_and_tell`, which nothing here may block for. A stack started
/// meanwhile waits for them too.
pub(super) async fn stopped() {
    let stopping = STOPPING.with_borrow(Clone::clone);
    for ended in stopping {
        let _ = ended.await;
    }
    STOPPING.with_borrow_mut(|stopping| stopping.retain(|ended| ended.peek().is_none()));
}

impl Running {
    pub(super) fn ended(&self) -> bool {
        use futures_util::FutureExt;
        let ended = |ended: &Ended| ended.clone().now_or_never().is_some();
        self.0.as_ref().is_none_or(ended)
    }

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
    // Taken: this loop ends after them, so whoever waits for it (`stopped`) waits for them too.
    let previous = STOPPING.with_borrow_mut(std::mem::take);
    let (ending, ended) = tokio::sync::oneshot::channel();
    let directory = start.config.data_dir.join("be-objects");
    let store = move || {
        FileStore::open(&directory)
            .map_err(|error| format!("the local object store cannot open: {error}"))
    };
    // It tells the reader what it did (`seen::publish`), which then looks (`instance::Stack`).
    be_wasm_ops::guest::spawn_beside(super::seen::scope::scoped(async move {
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
    }));
    Running(Some(ended.shared()))
}

/// Spawns `task` on the guest's executor in the scope of the task polled now
/// (`seen::scope`): the worker's tasks see the worker's mark, the reader's none.
pub(super) fn spawn_local(task: impl Future<Output = ()> + 'static) {
    be_wasm_ops::guest::spawn(super::seen::scope::scoped(task));
}

/// Lets the guest's step end and goes on in its next, which it asks its host for: so work that
/// would hold one step for as long as it takes (resealing a large part) runs a piece a step.
pub(super) async fn next_step() {
    be_wasm_ops::guest::next_step().await;
}

/// A guest waits on nothing where it cannot await: what it must see kept, it stops with
/// `crate::stop_and_tell`.
pub(super) fn await_flush(_: std::sync::mpsc::Receiver<usize>) -> Option<usize> {
    None
}

/// A request the page side waits on.
pub trait Request<T>: Future<Output = T> + 'static {}

impl<T, F: Future<Output = T> + 'static> Request<T> for F {}

/// Runs `request` on the guest's executor.
pub fn spawn_request(request: impl Request<()>) {
    be_wasm_ops::guest::spawn(request);
}
