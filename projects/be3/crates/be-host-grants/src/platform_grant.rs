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
use be_sdk_descriptors::extension_of;
use be_wasm_capabilities_host::{Interface, MakeInterface};
use be_wasm_ops::{Connection, MethodId, OpError, OpId, Outcome, Started, wire};

use be_host_base::watches::GrantedPart;

/// A granted instance's standing as the session's shell: the be-host whose root's instances it is
/// among (`be_host_base::shell`), one flag for every extension it holds, and the steps and parts
/// that answer its interfaces.
struct Shell {
    host: u64,
    flag: Arc<AtomicBool>,
    steps: Vec<Arc<dyn Fn() + Send + Sync>>,
    parts: Vec<std::sync::Weak<Mutex<GrantedPart>>>,
}

/// Those of the granted instances that run, by the number that names each alone in the process.
static SHELLS: Mutex<Option<HashMap<u64, Shell>>> = Mutex::new(None);

fn with_shells<R>(act: impl FnOnce(&mut HashMap<u64, Shell>) -> R) -> R {
    let mut shells = SHELLS.lock().unwrap_or_else(PoisonError::into_inner);
    let shells = shells.get_or_insert_with(HashMap::default);
    // An instance whose interfaces all went holds its flag here alone.
    shells.retain(|_, shell| Arc::strong_count(&shell.flag) > 1);
    act(shells)
}

/// Whether an instance of the be-host this thread works for holds the session's shell
/// (`ExtensionGrant::shell`), while the instance runs.
pub fn shell_held() -> bool {
    let host = be_host_base::shell::current();
    with_shells(|shells| {
        shells
            .values()
            .any(|shell| shell.host == host && shell.flag.load(Ordering::SeqCst))
    })
}

/// Sets whether the instance `instance` holds the session's shell: one that no longer does loses the
/// shell's watches and calls, its shell-only calls not taken yet dropped now, and is asked for a
/// step to end the shell-only watches it holds; one that now does is asked for a step too.
fn hold_shell(instance: u64, held: bool) {
    let (steps, lost) = with_shells(|shells| {
        let Some(shell) = shells.get(&instance) else {
            return (Vec::new(), Vec::new());
        };
        if shell.flag.swap(held, Ordering::SeqCst) == held {
            return (Vec::new(), Vec::new());
        }
        let lost = match held {
            true => Vec::new(),
            false => shell
                .parts
                .iter()
                .filter_map(std::sync::Weak::upgrade)
                .collect(),
        };
        (shell.steps.clone(), lost)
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

/// Makes the interfaces the be-host this thread works for grants the instances of its sandboxes
/// (be-wasm-sandbox-host's `Platform`), of what this thread publishes: called on its own, as an
/// instance is spawned, or granted or revoked while it runs, on whichever thread its spawner runs.
pub fn platform()
-> impl Fn(&str, u64, bool) -> Option<MakeInterface> + Send + Sync + Clone + 'static {
    let host = be_host_base::shell::current();
    let scope = be_host_base::watches::publishing_scope();
    move |extension, instance, shell| grant(host, scope, extension, instance, shell)
}

/// Makes the interface of `extension` for the instance `instance`, its shell-only part too while
/// `holds_shell` (`ExtensionGrant::shell`). The root decides which instance is granted what, from
/// its app's manifest, and the host serves what it is granted: it is the root the host trusts.
/// None where the be-host `host` offers none of its interfaces, which the instance is granted
/// nothing of: it runs without them, as an app's calls of an interface its host does not offer
/// are refused. Granted again to an instance that holds it, it changes only whether the instance
/// holds the shell, and the interface it holds goes on (its watches stay).
fn grant(
    host: u64,
    scope: be_host_base::watches::Scope,
    extension: &str,
    instance: u64,
    holds_shell: bool,
) -> Option<MakeInterface> {
    if !offers_any(host, extension) {
        return None;
    }
    let shell = with_shells(|shells| {
        let held = shells.entry(instance).or_insert_with(|| Shell {
            host,
            flag: Arc::new(AtomicBool::new(false)),
            steps: Vec::new(),
            parts: Vec::new(),
        });
        Arc::clone(&held.flag)
    });
    hold_shell(instance, holds_shell);
    let extension: Arc<str> = extension.into();
    Some(Arc::new(move |step: Arc<dyn Fn() + Send + Sync>| {
        let part = be_host_base::watches::granted_part(scope);
        part.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .wake_with(Arc::clone(&step));
        with_shells(|shells| {
            if let Some(held) = shells.get_mut(&instance) {
                held.steps.push(step);
                held.parts.push(Arc::downgrade(&part));
            }
        });
        Box::new(PlatformInterface {
            host,
            extension: Arc::clone(&extension),
            shell: Arc::clone(&shell),
            part,
            watches: HashMap::default(),
            nexts: HashMap::default(),
        }) as Box<dyn Interface>
    }))
}

/// Whether the be-host `host` offers any interface of `extension` (`published::offered_by`), as
/// one of its watches says: every interface a host offers of `be3:desktop` has one.
fn offers_any(host: u64, extension: &str) -> bool {
    be_sdk_api::editor_app::watches().any(|watching| offered(host, extension, watching.interface))
}

/// Whether `interface` is one of `extension`'s that the be-host `host` offers.
fn offered(host: u64, extension: &str, interface: &str) -> bool {
    extension_of(interface) == Some(extension) && crate::published::offered_by(host, interface)
}

/// The most watches an instance holds open of one extension at once: one more is refused.
pub const MAX_WATCHES: usize = 256;

/// An instance's watches and calls of one extension.
struct PlatformInterface {
    host: u64,
    extension: Arc<str>,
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
        offered(self.host, &self.extension, interface)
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
        // part's lock: `hold_shell` clears the flag before it drops the part's shell-only calls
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

    fn regranted(&mut self, _: &be_wasm_capabilities_host::Regrant) {}

    fn holds(&self) -> usize {
        0
    }

    fn revoked(&mut self, connection: &mut Connection) -> Vec<OpId> {
        let mut ended: Vec<OpId> = self.nexts.drain().map(|(next, _)| next).collect();
        for (op, (open, mut watch, _)) in std::mem::take(&mut self.watches) {
            watch.end(connection);
            connection.complete(op, Outcome::Err(OpError::Denied));
            self.part().close(open);
            ended.push(op);
        }
        self.part().drop_calls(|_| true);
        ended
    }
}

#[cfg(test)]
mod tests;
