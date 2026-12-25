//! What a host that relays frames between two instances knows of the ops they started: which
//! are open, and which of those are awaited (projects/be3/guides/test_host.md, Settled, from
//! the executor). It reads each frame's head as it passes, never what the frame carries.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, OnceLock};

use crate::{FrameError, FrameHead, Method, MethodId, OpId, OpKind, Side};

/// The names of the methods of the interfaces a host relays, from their `METHODS`, by id: what
/// a report of an op names it by. An op's kind is its `Start` frame's own (`FrameHead::Start`'s
/// `standing`), never looked up here, so a host relays interfaces it has no names of.
#[derive(Clone, Debug, Default)]
pub struct MethodNames(HashMap<MethodId, &'static str>);

impl MethodNames {
    /// The names of the methods of `interfaces`, each an interface's `METHODS`, whose ids are
    /// all apart.
    pub fn of(interfaces: impl IntoIterator<Item = &'static [Method]>) -> Self {
        let mut names = HashMap::new();
        for method in interfaces.into_iter().flatten() {
            let other = names.insert(method.id, method.name);
            debug_assert!(
                other.is_none(),
                "{} and {} share the id {:#x}",
                method.name,
                other.unwrap_or(""),
                method.id
            );
        }
        Self(names)
    }

    /// The name of the method `id` names, if it is of an interface listed.
    pub fn name(&self, id: MethodId) -> Option<&'static str> {
        self.0.get(&id).copied()
    }

    /// What a busy reason calls the method `id` names: its name, or its id for one of an
    /// interface not listed.
    pub fn named(&self, id: MethodId) -> String {
        match self.name(id) {
            Some(name) => name.to_owned(),
            None => format!("method {id:#x}"),
        }
    }

    /// Makes `self` the process's names (`installed`): a host installs those of the interfaces
    /// it knows once, as it starts. Method ids are the repository's
    /// (`projects/be3/interfaces.lock`), apart across all its interfaces, so one table serves
    /// every channel. A second install is ignored.
    pub fn install(self) {
        let _ = INSTALLED.set(Arc::new(self));
    }

    /// The process's names (`install`), or none while none are installed: a channel opened
    /// before the install keeps none.
    pub fn installed() -> Arc<MethodNames> {
        INSTALLED.get().cloned().unwrap_or_default()
    }
}

static INSTALLED: OnceLock<Arc<MethodNames>> = OnceLock::new();

/// An op started and not yet answered.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Open {
    pub method: MethodId,
    /// Its kind, as its `Start` frame says.
    pub kind: OpKind,
    /// Its method's name, if it is of an interface the host knows the names of
    /// (`MethodNames::of`).
    pub name: Option<&'static str>,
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
    names: Arc<MethodNames>,
    open: BTreeMap<OpId, Open>,
}

impl OpenOps {
    pub fn new(names: Arc<MethodNames>) -> Self {
        Self {
            names,
            open: BTreeMap::new(),
        }
    }

    /// Notes `frame`, relayed along the channel either way, before it is delivered.
    pub fn relayed(&mut self, frame: &[u8]) -> Result<(), FrameError> {
        match FrameHead::of(frame)? {
            FrameHead::Start {
                op,
                method,
                standing,
                ..
            } => {
                let kind = match standing {
                    true => OpKind::Standing,
                    false => OpKind::Awaited,
                };
                let by = match Side::Guest.started(op) {
                    true => Side::Guest,
                    false => Side::Host,
                };
                self.open.entry(op).or_insert(Open {
                    method,
                    kind,
                    name: self.names.name(method),
                    by,
                });
            }
            FrameHead::Complete { op, .. } => {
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
    /// (`package/interface#method`, or its id for one of an interface the host has no names of):
    /// what a busy reason names.
    pub fn awaited_names(&self) -> Vec<(Side, String)> {
        self.awaited()
            .map(|(_, open)| (open.by, self.names.named(open.method)))
            .collect()
    }
}
