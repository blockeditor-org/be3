use std::sync::{Arc, Mutex, PoisonError};

use be_wasm_root_host::Root;

/// One read, by its id, and what it read.
type Read = (u64, Result<Vec<u8>, String>);

/// The reads of apps' staged data one root asks of its host for its stack's instance's editors
/// (`host.read-data`). A root started in its place is given one of its own, so it hears no
/// answer meant for the last.
#[derive(Default)]
pub struct DataReads(Arc<Mutex<Vec<Read>>>);

impl DataReads {
    /// Answers `root` what was read since the last call, and starts the reads it asked for
    /// since, as `be_host_staged` finds an app's data. `wake` has the host call this again, from
    /// any thread, once one is read.
    pub fn relay(&self, root: &mut Root, wake: impl Fn() + Clone + Send + 'static) {
        let read = std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner));
        for (id, read) in read {
            root.answer_data_read(id, read);
        }
        for ask in root.take_data_reads() {
            let (answers, wake) = (Arc::clone(&self.0), wake.clone());
            be_host_staged::discovery::read_data(&ask.app, ask.path.as_deref(), move |read| {
                answers
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push((ask.id, read));
                wake();
            });
        }
    }
}
