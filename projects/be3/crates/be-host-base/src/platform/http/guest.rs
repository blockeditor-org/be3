//! A guest's `send`, which sends nothing: an editor the block stack's instance serves that asks
//! for a request hears it failed, until the instance reaches the network for its editors.

use std::{cell::Cell, rc::Rc};

/// Whether a request was aborted. Clones share it.
#[derive(Clone, Default)]
pub struct Flow(Rc<Cell<bool>>);

impl Flow {
    /// Stops the request: nothing more is delivered.
    pub fn abort(&self) {
        self.0.set(true);
    }

    pub fn aborted(&self) -> bool {
        self.0.get()
    }

    /// The caller passed one delivered chunk on; a guest delivers none.
    pub fn release(&self) {}
}

/// Fails `request` at once: a guest sends no request of this kind.
pub fn send(_: super::Request, flow: Flow, mut deliver: impl FnMut(super::Event) + 'static) {
    if !flow.aborted() {
        deliver(super::Event::Failed(
            "the block stack's instance sends no requests for its editors yet".to_owned(),
        ));
    }
}
