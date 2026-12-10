//! The page's platform (wasm32, not a guest), which runs no block stack: be-host's page reaches
//! the one its root's instance runs, and links this crate for what needs none (`discovery`,
//! `types`, `device_class`). What the rest of the crate asks of a platform is here so it builds.

use std::future::Future;

pub(super) fn spawn_local(task: impl Future<Output = ()> + 'static) {
    wasm_bindgen_futures::spawn_local(task);
}

/// Lets the executor run its other tasks before going on.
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
    let _ = sealed;
    None
}
