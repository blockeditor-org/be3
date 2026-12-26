//! Which frames of a host's guests say they carry a secret (`Options::secrets`).

use std::sync::{Arc, Mutex, PoisonError};

use be_wasm_host::tape::{Answer, Call, Called, Loading, Recorder, Tape};
use be_wasm_ops::{FrameHead, is_secret};

/// A frame that says it carries a secret, as one guest heard or sent it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Secret {
    Given(FrameHead),
    Sent(FrameHead),
}

/// Hears every guest of a host for such frames.
#[derive(Clone, Default)]
pub(crate) struct Secrets(Arc<Mutex<Vec<(String, Secret)>>>);

struct Heard {
    guest: String,
    secrets: Secrets,
}

impl Secrets {
    /// Those since this was last asked, oldest first, each with its guest's name.
    pub(crate) fn take(&self) -> Vec<(String, Secret)> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Recorder for Secrets {
    fn tape(&self, loading: Loading<'_>) -> Option<Box<dyn Tape>> {
        Some(Box::new(Heard {
            guest: loading.name.to_owned(),
            secrets: self.clone(),
        }))
    }
}

impl Heard {
    fn note(&self, frame: &[u8], of: fn(FrameHead) -> Secret) {
        if is_secret(frame) {
            let head = FrameHead::of(frame).expect("a guest's frames decode");
            let mut heard = self
                .secrets
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            heard.push((self.guest.clone(), of(head)));
        }
    }
}

impl Tape for Heard {
    fn delivered(&mut self, frames: &[Vec<u8>]) {
        for frame in frames {
            self.note(frame, Secret::Given);
        }
    }

    fn began(&mut self, _: Call) {}

    fn called(&mut self, _: &Called<'_>) -> Option<Answer<'static>> {
        None
    }

    fn answered(&mut self, _: Answer<'_>) {}

    fn sent(&mut self, frame: &[u8]) {
        self.note(frame, Secret::Sent);
    }

    fn ended(&mut self, _: bool, _: Option<&str>) {}
}
