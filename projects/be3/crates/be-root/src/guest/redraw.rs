use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::SeqCst},
};

use be_wasm_guest_abi::Waker;

/// What wakes the root's host for another frame.
#[derive(Clone)]
pub(crate) struct Redraw {
    waker: Waker,
    /// Whether the root draws a frame.
    framing: Arc<AtomicBool>,
    /// Whether another was asked for while it did (`ask`).
    asked: Arc<AtomicBool>,
}

impl Redraw {
    pub(crate) fn new(waker: Waker) -> Self {
        Self {
            waker,
            framing: Arc::default(),
            asked: Arc::default(),
        }
    }

    /// Asks for a frame that begins from now on, to take in what one reads only as it begins:
    /// asked while a frame waits for its apps, that frame's end says it wants another at once, as
    /// its host sleeps through what wakes the root meanwhile.
    pub(crate) fn ask(&self) {
        if self.framing.load(SeqCst) {
            self.asked.store(true, SeqCst);
        } else {
            self.waker.wake();
        }
    }

    /// Wakes the host for what the end of a frame says for itself: what the root's surfaces and
    /// its apps want (`BeuiSurface::next`, `Embedding::wants`). A frame being drawn needs no more.
    pub(crate) fn heed(&self) {
        if !self.framing.load(SeqCst) {
            self.waker.wake();
        }
    }

    /// `heed`, for a surface or an app to call.
    pub(crate) fn heeds(&self) -> impl Fn() + Send + Sync + 'static + use<> {
        let redraw = self.clone();
        move || redraw.heed()
    }

    /// The root begins a frame, which reads all that was asked for until now.
    pub(crate) fn begin(&self) {
        self.framing.store(true, SeqCst);
        self.asked.store(false, SeqCst);
    }

    /// The frame ends: whether another is wanted at once.
    pub(crate) fn end(&self) -> bool {
        self.framing.store(false, SeqCst);
        self.asked.swap(false, SeqCst)
    }

    pub(crate) fn framing(&self) -> bool {
        self.framing.load(SeqCst)
    }
}
