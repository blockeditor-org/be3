//! What a host that relays frames between two instances knows of the ops they started: which
//! are open, and which of those are awaited (plans/a_deterministic_test_host.md, Settled, from
//! the executor). It reads each frame's head as it passes, never what the frame carries.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use crate::{FrameError, FrameHead, Method, MethodId, OpId, OpKind};

/// The kind of each method of the interfaces a host relays, from their `METHODS`. A method it
/// does not list is awaited, as an `#[interface]`'s methods are unless marked.
#[derive(Clone, Debug, Default)]
pub struct Kinds(HashMap<MethodId, OpKind>);

impl Kinds {
    /// The kinds of the methods of `interfaces`, each an interface's `METHODS`.
    pub fn of<'a>(interfaces: impl IntoIterator<Item = &'a [Method]>) -> Self {
        Self(
            interfaces
                .into_iter()
                .flatten()
                .map(|method| (method.id, method.op))
                .collect(),
        )
    }

    pub fn kind(&self, method: MethodId) -> OpKind {
        self.0.get(&method).copied().unwrap_or(OpKind::Awaited)
    }
}

/// An op started and not yet answered.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Open {
    pub method: MethodId,
    pub kind: OpKind,
}

/// The ops started on one channel between two instances, in either direction, and not yet
/// answered, read from the frames relayed along it. An op's id says which side started it
/// (`Side::started`), so one id is one op on a channel whichever way its frames go. An op is
/// open from its `Start` until its `Complete`: a `Cancel` only asks for that answer. When the
/// channel ends (an instance stopped), its ops end with it: drop this.
#[derive(Clone, Debug)]
pub struct OpenOps {
    kinds: Arc<Kinds>,
    open: BTreeMap<OpId, Open>,
}

impl OpenOps {
    pub fn new(kinds: Arc<Kinds>) -> Self {
        Self {
            kinds,
            open: BTreeMap::new(),
        }
    }

    /// Notes `frame`, relayed along the channel either way, before it is delivered.
    pub fn relayed(&mut self, frame: &[u8]) -> Result<(), FrameError> {
        match FrameHead::of_start(frame)? {
            FrameHead::Start { op, method, .. } => {
                let kind = self.kinds.kind(method);
                self.open.entry(op).or_insert(Open { method, kind });
            }
            FrameHead::Complete { op } => {
                self.open.remove(&op);
            }
            FrameHead::Yield { .. } | FrameHead::Cancel { .. } | FrameHead::Credit { .. } => {}
        }
        Ok(())
    }

    /// The ops open, by id.
    pub fn open(&self) -> impl Iterator<Item = (OpId, Open)> + '_ {
        self.open.iter().map(|(op, open)| (*op, *open))
    }

    /// The open ops that hold up settle.
    pub fn awaited(&self) -> impl Iterator<Item = (OpId, Open)> + '_ {
        self.open().filter(|(_, open)| open.kind == OpKind::Awaited)
    }
}
