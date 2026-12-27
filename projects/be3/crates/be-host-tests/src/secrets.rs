//! Which frames of a host's guests say they are secret (`Options::secrets`).

use std::sync::{Arc, Mutex, PoisonError};

use be_wasm_host::tape::{Answer, Call, Called, Loading, Recorder, Tape};
use be_wasm_ops::{Secrecy, secrecy};

/// A frame that says it is secret.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Secret {
    /// The name of the guest that sent it, or was given it.
    pub guest: String,
    pub sent: bool,
    pub secrecy: Secrecy,
}

/// Hears every guest of a host for such frames.
#[derive(Clone, Default)]
pub(crate) struct Secrets(Arc<Mutex<Vec<Secret>>>);

struct Heard {
    guest: String,
    secrets: Secrets,
}

impl Secrets {
    /// Those since this was last asked, oldest first.
    pub(crate) fn take(&self) -> Vec<Secret> {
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
    fn note(&self, frame: &[u8], sent: bool) {
        let secrecy = secrecy(frame);
        if secrecy != Secrecy::Open {
            let held = &self.secrets.0;
            held.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(Secret {
                    guest: self.guest.clone(),
                    sent,
                    secrecy,
                });
        }
    }
}

impl Tape for Heard {
    fn delivered(&mut self, frames: &[Vec<u8>]) {
        for frame in frames {
            self.note(frame, false);
        }
    }

    fn began(&mut self, _: Call) {}

    fn called(&mut self, _: &Called<'_>) -> Option<Answer<'static>> {
        None
    }

    fn answered(&mut self, _: Answer<'_>) {}

    fn sent(&mut self, frame: &[u8]) {
        self.note(frame, true);
    }

    fn ended(&mut self, _: bool, _: Option<&str>) {}
}
