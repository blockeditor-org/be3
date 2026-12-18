//! What a host that relays frames between two instances knows of the ops they started: which
//! are open, and which of those are awaited (projects/be3/guides/test_host.md, Settled, from
//! the executor). It reads each frame's head as it passes, never what the frame carries.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, OnceLock};

use crate::{FrameError, FrameHead, Method, MethodId, OpId, OpKind, Side};

/// The methods of the interfaces a host relays, from their `METHODS`, by id: each op's kind,
/// and its method's name for what reports it. A method it does not list is awaited, as an
/// `#[interface]`'s methods are unless marked.
#[derive(Clone, Debug, Default)]
pub struct Kinds(HashMap<MethodId, &'static Method>);

impl Kinds {
    /// The methods of `interfaces`, each an interface's `METHODS`, whose ids are all apart.
    pub fn of(interfaces: impl IntoIterator<Item = &'static [Method]>) -> Self {
        let mut methods = HashMap::new();
        for method in interfaces.into_iter().flatten() {
            let other = methods.insert(method.id, method);
            debug_assert!(
                other.is_none(),
                "{} and {} share the id {:#x}",
                method.name,
                other.map_or("", |other| other.name),
                method.id
            );
        }
        Self(methods)
    }

    /// The method `id` names, if it is of an interface listed.
    pub fn method(&self, id: MethodId) -> Option<&'static Method> {
        self.0.get(&id).copied()
    }

    pub fn kind(&self, id: MethodId) -> OpKind {
        self.method(id).map_or(OpKind::Awaited, |method| method.op)
    }

    /// Makes `self` the process's table (`installed`): a host installs every interface it relays
    /// once, as it starts. Method ids are the repository's (`projects/be3/interfaces.lock`), apart across all
    /// its interfaces, so one table serves every channel. A second install is ignored.
    pub fn install(self) {
        let _ = INSTALLED.set(Arc::new(self));
    }

    /// The process's table (`install`), or an empty one (every op awaited) while none is: a
    /// channel opened before the install keeps the empty one.
    pub fn installed() -> Arc<Kinds> {
        INSTALLED.get().cloned().unwrap_or_default()
    }
}

static INSTALLED: OnceLock<Arc<Kinds>> = OnceLock::new();

/// An op started and not yet answered.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Open {
    pub method: MethodId,
    pub kind: OpKind,
    /// Its method, if it is of an interface the host listed (`Kinds::of`).
    pub named: Option<&'static Method>,
    /// The side that started it, which waits on the other's answer (`Side::started`).
    pub by: Side,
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
                let named = self.kinds.method(method);
                let kind = named.map_or(OpKind::Awaited, |named| named.op);
                let by = match Side::Guest.started(op) {
                    true => Side::Guest,
                    false => Side::Host,
                };
                self.open.entry(op).or_insert(Open {
                    method,
                    kind,
                    named,
                    by,
                });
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

    /// The awaited ops, each by the side that waits on the other's answer and its method's name
    /// (`package/interface#method`, or its id for one of an interface the table does not list):
    /// what a busy reason names.
    pub fn awaited_names(&self) -> Vec<(Side, String)> {
        self.awaited()
            .map(|(_, open)| {
                let name = match open.named {
                    Some(method) => method.name.to_owned(),
                    None => format!("method {:#x}", open.method),
                };
                (open.by, name)
            })
            .collect()
    }
}
