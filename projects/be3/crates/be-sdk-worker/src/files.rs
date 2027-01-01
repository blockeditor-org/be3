//! Files a worker holds open between jobs, so that an app sends one's bytes once and not with each
//! job about it.

use be_wasm_schema::Schema;

/// How many files a worker holds open, for every client.
pub const HELD_FILES: usize = 4;

/// A file a worker may hold: a revision of it, as one client sent it. A client holds one at a time,
/// so sending another lets the one it held before go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Schema)]
#[schema(unfrozen)]
pub struct HeldFile {
    /// The client that sent it, unique among the app's clients of the worker.
    pub client: u64,
    pub revision: u64,
}

/// The files a worker holds, each opened as a `T`: the `HELD_FILES` used last.
pub struct HeldFiles<T> {
    /// The least recently used first.
    open: Vec<(HeldFile, T)>,
}

impl<T> Default for HeldFiles<T> {
    fn default() -> Self {
        Self { open: Vec::new() }
    }
}

impl<T> HeldFiles<T> {
    /// What `file` is, opened by `open` when its bytes came with the job. None is a file that is not
    /// held, as the worker started anew or let it go for others: the app sends it again.
    pub fn get<E>(
        &mut self,
        file: HeldFile,
        data: Option<Vec<u8>>,
        open: impl FnOnce(Vec<u8>) -> Result<T, E>,
    ) -> Result<Option<&mut T>, E> {
        if let Some(data) = data {
            self.open.retain(|(held, _)| held.client != file.client);
            let opened = open(data)?;
            if self.open.len() >= HELD_FILES {
                self.open.remove(0);
            }
            self.open.push((file, opened));
        } else {
            let Some(at) = self.open.iter().position(|(held, _)| *held == file) else {
                return Ok(None);
            };
            let used = self.open.remove(at);
            self.open.push(used);
        }
        Ok(self.open.last_mut().map(|(_, opened)| opened))
    }
}
