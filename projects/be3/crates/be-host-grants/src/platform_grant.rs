//! The platform's published interfaces of an extension, granted to an app's instance as it is
//! spawned (`be3:sandbox`'s `grant.extension`) and answered at the instance's end of its channel,
//! on its thread, never through its spawner
//! (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md): its watches are set from what
//! the host publishes (be-host-base's `watches`), and its calls queued for the platform's parts to
//! take, through its own `GrantedPart`.

use std::sync::{
    Arc, Mutex, PoisonError,
    atomic::{AtomicBool, Ordering},
};

use be_lib_stable_hash::HashMap;
use be_sdk_api::{Encoded, Watch};
use be_sdk_manifest::{AppManifest, extension_of};
use be_wasm_capabilities_host::{Interface, MakeInterface};
use be_wasm_ops::{Connection, MethodId, OpError, OpId, Outcome, Started, wire};

use be_host_base::watches::GrantedPart;

/// Each granted instance's standing as the session's shell, by the root that spawned it (the
/// host's count of the roots it started: a root's handles start afresh) and its handle as that
/// root names it: one flag for every extension it holds, the steps and parts that answer its
/// interfaces, and whether its app may be the shell at all (`published::can_be_shell`).
struct Shell {
    flag: Arc<AtomicBool>,
    steps: Vec<Arc<dyn Fn() + Send + Sync>>,
    parts: Vec<std::sync::Weak<Mutex<GrantedPart>>>,
    can_be: bool,
}

/// A granted instance, by the be-host whose root spawned it (`be_host_base::shell`), the root
/// and its handle there: the instances of be-hosts in one process are apart.
type Granted = (u64, u64, u64);

static SHELLS: Mutex<Option<HashMap<Granted, Shell>>> = Mutex::new(None);

fn with_shells<R>(act: impl FnOnce(&mut HashMap<Granted, Shell>) -> R) -> R {
    let mut shells = SHELLS.lock().unwrap_or_else(PoisonError::into_inner);
    let shells = shells.get_or_insert_with(HashMap::default);
    // An instance whose interfaces all went holds its flag here alone.
    shells.retain(|_, shell| Arc::strong_count(&shell.flag) > 1);
    act(shells)
}

/// Names `instance` of the root `root` the one whose editor is the session's shell
/// (`be3:root`'s `set-shell`, the root's word), or none: it alone hears and makes the shell's
/// watches and calls, and only if its app may be the shell. Every other granted instance,
/// whichever root spawned it, loses them: its shell-only calls not taken yet are dropped now, and
/// it is asked for a step to end the shell-only watches it holds.
pub fn set_shell(root: u64, instance: Option<u64>) {
    name_shell(instance.map(|instance| (be_host_base::shell::current(), root, instance)));
}

/// Clears the shell: no root runs, or the one that named it stopped.
pub fn clear_shell() {
    name_shell(None);
}

/// Names `named` the session's shell among the instances of the be-host this thread works for.
fn name_shell(named: Option<Granted>) {
    let host = be_host_base::shell::current();
    let (steps, lost) = with_shells(|shells| {
        let mut steps = Vec::new();
        let mut lost = Vec::new();
        for (key, shell) in shells.iter().filter(|((of, ..), _)| *of == host) {
            let is = Some(*key) == named && shell.can_be;
            if shell.flag.swap(is, Ordering::SeqCst) == is {
                continue;
            }
            steps.extend(shell.steps.iter().cloned());
            if !is {
                lost.extend(shell.parts.iter().filter_map(std::sync::Weak::upgrade));
            }
        }
        (steps, lost)
    });
    for part in lost {
        part.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drop_calls(crate::published::shell_only_call);
    }
    for step in steps {
        step();
    }
}

/// Makes the interface of `extension` for the instance `instance` (its handle, as the root
/// `root` names it) of `app`, or says why it may not have it: its manifest does not name it. None
/// where this host offers none of its interfaces, which the instance is granted nothing of: it
/// runs without them, as an app's calls of an interface its host does not offer are refused.
pub fn grant(
    app: &AppManifest,
    extension: &str,
    root: u64,
    instance: u64,
) -> Result<Option<MakeInterface>, String> {
    let Some(extension) = extension_of(&format!("{extension}/")) else {
        return Err(format!("{extension} is no extension"));
    };
    if !app.extensions.iter().any(|named| named == extension) {
        return Err(format!(
            "{} does not name {extension} among its extensions",
            app.identity.id
        ));
    }
    if !offers_any(extension) {
        return Ok(None);
    }
    let can_be = crate::published::can_be_shell(app);
    let key = (be_host_base::shell::current(), root, instance);
    let shell = with_shells(|shells| {
        let held = shells.entry(key).or_insert_with(|| Shell {
            flag: Arc::new(AtomicBool::new(false)),
            steps: Vec::new(),
            parts: Vec::new(),
            can_be,
        });
        // Every grant of an instance is its one app's: one that says otherwise may not be the
        // shell.
        held.can_be &= can_be;
        Arc::clone(&held.flag)
    });
    // Granted on the host's thread, whose published values the part reads, though the instance's
    // own thread makes it.
    let scope = be_host_base::watches::publishing_scope();
    Ok(Some(Arc::new(move |step: Arc<dyn Fn() + Send + Sync>| {
        let part = be_host_base::watches::granted_part(scope);
        part.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .wake_with(Arc::clone(&step));
        with_shells(|shells| {
            if let Some(held) = shells.get_mut(&key) {
                held.steps.push(step);
                held.parts.push(Arc::downgrade(&part));
            }
        });
        Box::new(PlatformInterface {
            extension,
            shell: Arc::clone(&shell),
            part,
            watches: HashMap::default(),
            nexts: HashMap::default(),
        }) as Box<dyn Interface>
    })))
}

/// Whether this host offers any interface of `extension` (`published::offered`), as one of its
/// watches says: every interface a host offers of `be3:desktop` has one.
fn offers_any(extension: &str) -> bool {
    be_sdk_api::editor_app::watches()
        .map(|watching| watching.interface)
        .any(|interface| {
            extension_of(interface) == Some(extension) && crate::published::offered(interface)
        })
}

/// The most watches an instance holds open of one extension at once: one more is refused.
pub const MAX_WATCHES: usize = 256;

/// An instance's watches and calls of one extension.
struct PlatformInterface {
    extension: &'static str,
    /// Whether the instance holds the session's shell, which alone hears and makes the shell's
    /// watches and calls.
    shell: Arc<AtomicBool>,
    part: Arc<Mutex<GrantedPart>>,
    /// Each watch it opened, by its op: which watch, its answers, and the value it was last set
    /// to.
    watches: HashMap<OpId, (MethodId, Watch<Encoded>, Option<Arc<Vec<u8>>>)>,
    /// Each `next` waiting, by its op, with its watch's.
    nexts: HashMap<OpId, OpId>,
}

impl PlatformInterface {
    /// Whether `interface` is one of its extension's the host offers.
    fn ours(&self, interface: &str) -> bool {
        extension_of(interface) == Some(self.extension) && crate::published::offered(interface)
    }

    fn shell(&self) -> bool {
        self.shell.load(Ordering::SeqCst)
    }

    fn open(&mut self, started: &Started, open: MethodId, connection: &mut Connection) {
        if self.watches.len() >= MAX_WATCHES
            || (!self.shell() && crate::published::shell_only(open))
        {
            connection.complete(started.op, Outcome::Err(OpError::Denied));
            return;
        }
        let mut watch = Watch::default();
        watch.opened(started.op);
        let current = self.part().value(open);
        // A watch that starts anew is told only what is published after it opens.
        let set = match be_sdk_api::starts_anew(open) {
            true => current,
            false => {
                if let Some(value) = &current {
                    watch.set(connection, value.to_vec());
                }
                current
            }
        };
        self.part().open(open);
        self.watches.insert(started.op, (open, watch, set));
    }

    fn part(&self) -> std::sync::MutexGuard<'_, GrantedPart> {
        self.part.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Interface for PlatformInterface {
    fn accepts(&self, started: &Started) -> bool {
        match be_sdk_app_host::published::watching(started.method) {
            Some(watching) => self.ours(watching.interface),
            None => be_sdk_app_host::published::interface_of(started)
                .is_some_and(|interface| self.ours(interface)),
        }
    }

    fn serves(&self, op: OpId) -> bool {
        self.watches.contains_key(&op) || self.nexts.contains_key(&op)
    }

    fn call(&mut self, started: Started, connection: &mut Connection) {
        if let Some(watching) = be_sdk_app_host::published::watching(started.method) {
            if watching.next == started.method {
                match started
                    .parent
                    .and_then(|parent| Some(parent).zip(self.watches.get_mut(&parent)))
                {
                    Some((parent, (_, watch, _))) => {
                        // A watch holds one `next` waiting, the one before answered `Canceled`
                        // (`Watch::next_encoded`), so it is told apart alone: `nexts` holds at
                        // most one per watch, and the watches are at most `MAX_WATCHES`.
                        watch.next_encoded(connection, started.op);
                        self.nexts.retain(|_, watch| *watch != parent);
                        self.nexts.insert(started.op, parent);
                    }
                    None => connection.complete(started.op, Outcome::Err(OpError::Canceled)),
                }
                return;
            }
            self.open(&started, watching.open, connection);
            return;
        }
        let op = started.op;
        // A shell-only call is queued only while the instance is the shell, checked under its
        // part's lock: `name_shell` clears the flag before it drops the part's shell-only calls
        // under that lock, so one queued meanwhile is dropped, never taken.
        let queued = match crate::published::shell_only_call(&started) {
            true => {
                let shell = Arc::clone(&self.shell);
                be_host_base::watches::call_granted_if(&self.part, started, move || {
                    shell.load(Ordering::SeqCst)
                })
            }
            false => be_host_base::watches::call_granted(&self.part, started),
        };
        let outcome = match queued {
            true => Outcome::returned_as::<wire::Schema, _>(&()),
            false => Outcome::Err(OpError::Denied),
        };
        connection.complete(op, outcome);
    }

    fn canceled(&mut self, op: OpId, connection: &mut Connection) {
        if let Some((open, mut watch, _)) = self.watches.remove(&op) {
            watch.end(connection);
            self.part().close(open);
            self.nexts.retain(|_, watch| *watch != op);
            return;
        }
        if let Some(watch) = self.nexts.remove(&op)
            && let Some((_, watch, _)) = self.watches.get_mut(&watch)
        {
            watch.withdraw(connection, op);
        }
    }

    fn poll(&mut self, connection: &mut Connection) {
        // No longer the shell: what only the shell holds ends, and its calls not taken yet go.
        if !self.shell() {
            let ended: Vec<OpId> = self
                .watches
                .iter()
                .filter(|(_, (open, _, _))| crate::published::shell_only(*open))
                .map(|(op, _)| *op)
                .collect();
            for op in ended {
                if let Some((open, mut watch, _)) = self.watches.remove(&op) {
                    watch.end(connection);
                    connection.complete(op, Outcome::Err(OpError::Denied));
                    self.part().close(open);
                }
            }
            self.part().drop_calls(crate::published::shell_only_call);
        }
        let part = Arc::clone(&self.part);
        let part = part.lock().unwrap_or_else(PoisonError::into_inner);
        for (open, watch, set) in self.watches.values_mut() {
            let Some(value) = part.value(*open) else {
                continue;
            };
            if set.as_ref().is_some_and(|set| Arc::ptr_eq(set, &value)) {
                continue;
            }
            watch.set(connection, value.to_vec());
            *set = Some(value);
        }
        // A `next` answered no longer needs telling apart.
        let watches = &self.watches;
        self.nexts.retain(|_, watch| {
            watches
                .get(watch)
                .is_some_and(|(_, watch, _)| watch.waiting())
        });
    }

    fn unsettled(&self) -> Option<&'static str> {
        None
    }

    fn holds(&self) -> usize {
        0
    }
}

#[cfg(test)]
mod tests;
