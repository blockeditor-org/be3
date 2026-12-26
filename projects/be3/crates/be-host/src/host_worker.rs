//! The host's worker on the web (`web/be-worker.js`): a worker with a memory of its own, which
//! does what the page may not, such as reading files (projects/be3/decisions/the_web_page_never_waits.md).
//! The page starts work in it by name (`start`), which be-host's `be_worker_run` runs, and talks
//! to it through a `Port`. The host's files are kept this way (`host_files`).

use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{MessageEvent, MessagePort};

#[wasm_bindgen]
extern "C" {
    /// `web/threads.js`'s: posts `entry`, a copy of `bytes` and one end of a new message
    /// channel to the host's worker, which starts it (`be_worker_run`), and answers the other
    /// end.
    #[wasm_bindgen(js_name = beWorkerStart)]
    fn be_worker_start(entry: &str, bytes: &[u8]) -> MessagePort;
}

/// Starts the work named `entry` in the host's worker, as a future on its event loop, from
/// `bytes`: what it needs, as a worker whose memory the page does not share is sent it. Answers
/// the page's end of the port the two talk through after.
pub(crate) fn start(entry: &str, bytes: Vec<u8>) -> Port {
    Port::new(be_worker_start(entry, &bytes))
}

/// One end of a message channel between the page and an entry in the host's worker (`start`):
/// each message is bytes, copied out of the memory of the side that posts it. A port never posts
/// empty bytes but as it is dropped, which tells the other end it went (`listen`'s `ended`): an
/// entry the worker does not know drops its port, so what the page waits on hears the worker
/// stopped. A worker that fails (a trap) drops nothing, so `web/threads.js` tells each of the
/// page's ends instead, as it hears the worker's `error`.
pub(crate) struct Port {
    port: MessagePort,
    heard: Option<Closure<dyn FnMut(MessageEvent)>>,
}

impl Port {
    /// An end of a channel to the other side: the page's that `start` answers, or the worker's
    /// that came with the entry.
    pub(crate) fn new(port: MessagePort) -> Self {
        Self { port, heard: None }
    }

    pub(crate) fn post(&self, bytes: &[u8]) {
        debug_assert!(
            !bytes.is_empty(),
            "a port posts no empty message but its end"
        );
        self.post_bytes(bytes);
    }

    fn post_bytes(&self, bytes: &[u8]) {
        let array = web_sys::js_sys::Uint8Array::from(bytes);
        let _ = self
            .port
            .post_message_with_transferable(&array, &web_sys::js_sys::Array::of1(&array.buffer()));
    }

    /// Hands each message that arrives to `heard`, in the order posted, and calls `ended` once
    /// the other end is dropped. Messages arrive as tasks of this thread's event loop.
    pub(crate) fn listen(
        &mut self,
        mut heard: impl FnMut(Vec<u8>) + 'static,
        ended: impl FnOnce() + 'static,
    ) {
        let mut ended = Some(ended);
        let closure = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
            let bytes = web_sys::js_sys::Uint8Array::new(&event.data()).to_vec();
            match bytes.is_empty() {
                true => {
                    if let Some(ended) = ended.take() {
                        ended();
                    }
                }
                false => heard(bytes),
            }
        });
        self.port
            .set_onmessage(Some(closure.as_ref().unchecked_ref()));
        self.heard = Some(closure);
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        self.post_bytes(&[]);
        self.port.set_onmessage(None);
        self.port.close();
    }
}
