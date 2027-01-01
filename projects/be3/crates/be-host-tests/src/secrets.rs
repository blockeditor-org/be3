//! Which frames of a host's guests say they are secret (`Options::secrets`).

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
    time::Instant,
};

use be_host_root::keeper::{AppShot, Fault, Keeper, Moment, Shot, Told, WindowFrame, Zip};
use be_wasm_host::tape::{Answer, Call, Called, Loading, Recorder, Tape};
use be_wasm_ops::{Secrecy, secrecy};
use be_wasm_root_api::{Device, Recording, Report, ReportPicture};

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

    fn ended(&mut self, _: bool, _: Option<&str>) -> bool {
        false
    }
}

/// Shows nothing and keeps nothing: a host with it records nowhere.
impl Keeper for Secrets {
    fn recording(&self) -> Recording {
        Recording::default()
    }

    fn record(&self, _: bool) {}

    fn recorder(&self) -> Option<Arc<dyn Recorder>> {
        Some(Arc::new(self.clone()))
    }

    fn framed(&self, _: Instant, _: Option<Instant>, _: Vec<WindowFrame>) {}

    fn shown(&self, _: Instant, _: Instant) {}

    fn in_front(&self, _: Option<&Device>) {}

    fn left_out(&self) -> Vec<String> {
        Vec::new()
    }

    fn cost(&self) -> String {
        String::new()
    }

    fn watch(&self, _: Arc<dyn Fn(Told) + Send + Sync>) {}

    fn read(&self) {}

    fn reports(&self) -> Vec<Report> {
        Vec::new()
    }

    fn take_faults(&self) -> Vec<Fault> {
        Vec::new()
    }

    fn fault(&self, _: Fault) {}

    fn mark(&self, _: Moment) -> u64 {
        0
    }

    fn shot(&self, _: u64, _: Shot, _: &dyn Fn() -> Vec<AppShot>) {}

    fn picture(&self, _: u64, answer: Box<dyn FnOnce(Option<ReportPicture>) + Send>) {
        answer(None);
    }

    fn write(&self, _: u64, _: String) {}

    fn delete(&self, _: Vec<u64>) {}

    fn restore(&self, _: u64) {}

    fn forget_deleted(&self) {}

    fn zip(&self, _: Vec<u64>, answer: Box<dyn FnOnce(Result<Zip, String>) + Send>) {
        answer(Err("it keeps none".to_owned()));
    }

    fn keep(&self, _: Vec<u64>, answer: Box<dyn FnOnce(Result<PathBuf, String>) + Send>) {
        answer(Err("it keeps none".to_owned()));
    }

    fn busy(&self) -> bool {
        false
    }

    fn finish(&self) {}
}
