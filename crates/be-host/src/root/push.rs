//! The page's pushes under a root: what `bePush` asks of the block stack (`web_push`: the server's
//! key, registering and forgetting the browser's subscription, opening a push the service worker
//! received, a pressed notification) goes through the root to the stack's instance it reaches
//! (`RootShell::ask_push`, `host.push-asks`), as Android's receiver does (`android_push::serve`);
//! what the root says to do of the subscription (`host.sync-push`) the page does. The asks wait
//! here, where `web_push`'s page entries reach them, until the root's shell takes them in its
//! next frame (`serve`).

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use be_wasm_root_api::{PushAnswer, PushAskKind, PushSync};
use tokio::sync::oneshot;

thread_local! {
    /// Whether a root runs on this page, which its pushes then go through.
    static UNDER_ROOT: Cell<bool> = const { Cell::new(false) };
    /// What `bePush` asked, until the shell takes it.
    static ASKED: RefCell<Vec<(PushAskKind, oneshot::Sender<PushAnswer>)>> =
        const { RefCell::new(Vec::new()) };
    /// What the shell was asked and has yet to answer, by the id it answers by.
    static WAITING: RefCell<BTreeMap<u64, oneshot::Sender<PushAnswer>>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// A root runs on this page from now on: its pushes go through it.
pub(crate) fn run_under_root() {
    UNDER_ROOT.set(true);
}

/// Whether the page's pushes go through a root.
pub(crate) fn under_root() -> bool {
    UNDER_ROOT.get()
}

/// Asks the stack the root reaches `ask`, waking the page for the frame that hands it over: its
/// answer, or none once nothing will answer it.
pub(crate) async fn ask(ask: PushAskKind) -> Option<PushAnswer> {
    let (reply, answer) = oneshot::channel();
    ASKED.with_borrow_mut(|asked| asked.push((ask, reply)));
    be_host_base::host::wake();
    answer.await.ok()
}

/// Hands `shell` what was asked since its last frame, and the asks it answered their answers;
/// does what the root said to do of the browser's subscription.
pub(super) fn serve(shell: &mut super::RootShell) {
    for (ask, reply) in ASKED.take() {
        let id = shell.ask_push(ask);
        WAITING.with_borrow_mut(|waiting| waiting.insert(id, reply));
    }
    for (id, answer) in shell.take_push_answers() {
        if let Some(reply) = WAITING.with_borrow_mut(|waiting| waiting.remove(&id)) {
            let _ = reply.send(answer);
        }
    }
    for sync in shell.take_push_syncs() {
        match sync {
            PushSync::Again => {
                if be_host_base::push_device::state() == be_host_base::push_device::PushDevice::On {
                    crate::web_push::sync();
                }
            }
            PushSync::NoAccounts => crate::web_push::unsubscribe(),
        }
    }
}
