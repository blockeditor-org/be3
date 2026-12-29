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
use be_sdk_descriptors::extension_of;
use be_wasm_capabilities_host::{Interface, MakeInterface};
use be_wasm_ops::{Carried, Connection, MethodId, OpError, OpId, Outcome, Started};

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
        }) as Box<dyn Interface>
    }))
}

/// Whether the be-host `host` offers any interface of `extension` (`published::offered_by`).
fn offers_any(host: u64, extension: &str) -> bool {
    be_sdk_api::editor_app::interfaces()
        .into_iter()
        .flatten()
        .any(|method| offered(host, extension, method.interface()))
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
    /// Each watch it opened, by its op: which watch, and the value it was last told.
    watches: HashMap<OpId, (MethodId, Option<Arc<Vec<u8>>>)>,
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
        let mut part = self.part();
        // A watch that starts anew is told only what is published after it opens.
        let told = be_sdk_api::starts_anew(open)
            .then(|| part.value(open))
            .flatten();
        part.open(open);
        drop(part);
        self.watches.insert(started.op, (open, told));
    }

    fn part(&self) -> std::sync::MutexGuard<'_, GrantedPart> {
        self.part.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Interface for PlatformInterface {
    fn accepts(&self, started: &Started) -> bool {
        match be_sdk_app_host::published::watching(started.method) {
            Some(watching) => self.ours(watching.interface()),
            None => be_sdk_app_host::published::interface_of(started)
                .is_some_and(|interface| self.ours(interface)),
        }
    }

    fn serves(&self, op: OpId) -> bool {
        self.watches.contains_key(&op)
    }

    fn call(&mut self, started: Started, connection: &mut Connection) {
        if let Some(watching) = be_sdk_app_host::published::watching(started.method) {
            self.open(&started, watching.id, connection);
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
            true => Outcome::returned(&()),
            false => Outcome::Err(OpError::Denied),
        };
        connection.complete(op, outcome);
    }

    fn canceled(&mut self, op: OpId, connection: &mut Connection) {
        if let Some((open, ..)) = self.watches.remove(&op) {
            connection.complete(op, Outcome::Err(OpError::Canceled));
            self.part().close(open);
        }
    }

    fn poll(&mut self, connection: &mut Connection) {
        // No longer the shell: what only the shell holds ends, and its calls not taken yet go.
        if !self.shell() {
            let ended: Vec<OpId> = self
                .watches
                .iter()
                .filter(|(_, (open, _))| crate::published::shell_only(*open))
                .map(|(op, _)| *op)
                .collect();
            for op in ended {
                if let Some((open, ..)) = self.watches.remove(&op) {
                    connection.complete(op, Outcome::Err(OpError::Denied));
                    self.part().close(open);
                }
            }
            self.part().drop_calls(crate::published::shell_only_call);
        }
        let part = Arc::clone(&self.part);
        let part = part.lock().unwrap_or_else(PoisonError::into_inner);
        for (op, (open, told)) in &mut self.watches {
            if !connection.ready(*op) {
                continue;
            }
            let Some(value) = part.value(*open) else {
                continue;
            };
            if told.as_ref().is_some_and(|told| Arc::ptr_eq(told, &value)) {
                continue;
            }
            let _ = connection.yield_item(*op, &Carried::encoded(value.to_vec()));
            *told = Some(value);
        }
    }

    fn unsettled(&self) -> Option<&'static str> {
        None
    }

    fn regranted(&mut self, _: &be_wasm_capabilities_host::Regrant) {}

    fn holds(&self) -> usize {
        0
    }

    fn revoked(&mut self, connection: &mut Connection) {
        for (op, (open, ..)) in std::mem::take(&mut self.watches) {
            connection.complete(op, Outcome::Err(OpError::Denied));
            self.part().close(open);
        }
        self.part().drop_calls(|_| true);
    }
}

#[cfg(test)]
mod tests;
