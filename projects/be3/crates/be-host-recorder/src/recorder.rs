use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Instant, SystemTime},
};

use be_wasm_host::tape::{Answer, Call, Called, Loading, Tape};
use be_wasm_ops::MethodId;

use crate::{
    hash::Hash,
    log::{Entry, Header},
};

/// Records the guests of the host it is given to (`be_wasm_host::Host::with_recorder`), each from
/// its start.
#[derive(Default)]
pub struct Recorder {
    guests: Mutex<Vec<(String, Arc<Mutex<Log>>)>>,
}

impl Recorder {
    /// Each guest's name and its recording so far, a step under way as far as it got, in the order
    /// they were loaded.
    pub fn recordings(&self) -> Vec<(String, Vec<u8>)> {
        lock(&self.guests)
            .iter()
            .map(|(name, log)| {
                let mut log = lock(log);
                log.pass();
                (name.clone(), log.written.clone())
            })
            .collect()
    }
}

fn lock<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

impl be_wasm_host::tape::Recorder for Recorder {
    fn tape(&self, loading: Loading<'_>) -> Option<Box<dyn Tape>> {
        let mut log = Log::default();
        Header {
            name: loading.name.to_owned(),
            module: loading.module,
            memory_limit: loading.memory_limit,
            at: SystemTime::UNIX_EPOCH.elapsed().unwrap_or_default(),
        }
        .write(&mut log.written);
        let log = Arc::new(Mutex::new(log));
        lock(&self.guests).push((loading.name.to_owned(), Arc::clone(&log)));
        let began = Instant::now();
        Some(Box::new(Recording {
            log,
            began,
            step: began,
            hash: Hash::default(),
            calling: None,
        }))
    }
}

/// What is written of a guest, which its thread adds to and another may read.
#[derive(Default)]
struct Log {
    written: Vec<u8>,
    /// The imports called since the last entry, which answered nothing.
    passed: u64,
}

impl Log {
    fn pass(&mut self) {
        if self.passed > 0 {
            Entry::Passed(std::mem::take(&mut self.passed)).write(&mut self.written);
        }
    }

    fn write(&mut self, entry: Entry<'_>) {
        self.pass();
        entry.write(&mut self.written);
    }
}

struct Recording {
    log: Arc<Mutex<Log>>,
    began: Instant,
    /// When its step began.
    step: Instant,
    hash: Hash,
    /// Whether its step sent anything yet.
    sent: bool,
    /// The import it called, until that is answered.
    calling: Option<MethodId>,
}

impl Tape for Recording {
    fn delivered(&mut self, frames: &[Vec<u8>]) {
        let frames = frames.iter().map(|frame| frame.as_slice().into()).collect();
        lock(&self.log).write(Entry::Delivered(frames));
    }

    fn began(&mut self, call: Call) {
        self.step = Instant::now();
        self.hash = Hash::default();
        let at = self.step - self.began;
        lock(&self.log).write(Entry::Began { call, at });
    }

    fn called(&mut self, called: &Called<'_>) -> Option<Answer<'static>> {
        self.hash.called(called);
        self.calling = Some(called.import);
        None
    }

    fn answered(&mut self, answer: Answer<'_>) {
        // What it wrote is heard first, then that it returned nothing.
        let Some(import) = self.calling.take() else {
            return;
        };
        let mut log = lock(&self.log);
        match answer {
            Answer::Nothing => log.passed += 1,
            answer => log.write(Entry::Answered {
                import,
                tag: self.hash.tag(),
                answer,
            }),
        }
    }

    fn sent(&mut self, frame: &[u8]) {
        self.hash.sent(frame);
    }

    fn ended(&mut self, returned: bool, failure: Option<&str>) {
        lock(&self.log).write(Entry::Ended {
            hash: self.hash.whole(),
            took: self.step.elapsed(),
            returned,
            failure: failure.map(Into::into),
        });
    }
}
