use be_lib_stable_hash::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use be_sdk_api::{
    ContactsWatch, EditorInstanceId, PickableWindowsWatch, ScreenInputWatch, Watched as _,
    WindowsWatch,
    ops::{MethodId, Started},
};
use be_sdk_app_host::published::interface_of;
use be_sdk_manifest::AppManifest;
use be_sdk_manifest::extension_of;

use be_sdk_app_host::calls::{EditorCall, Outbound};

pub const MAX_CALLS: usize = 64;

const WINDOWS_DESKTOP: [&str; 3] = ["windows", "programs", "power"];

const PROGRAM_WINDOWS: [&str; 2] = ["windows", "programs"];

/// The be-hosts that run as a desktop (`be_host_base::shell`), each as it said last.
static DESKTOP: Mutex<std::collections::BTreeSet<u64>> = Mutex::new(std::collections::BTreeSet::new());

/// Whether the be-host this thread works for runs as a desktop, which it says as it starts:
/// each host started in the same process (be-host's sessions) says it again.
pub fn run_as_desktop(desktop: bool) {
    let shell = be_host_base::shell::current();
    let mut desktops = DESKTOP.lock().unwrap_or_else(PoisonError::into_inner);
    match desktop {
        true => desktops.insert(shell),
        false => desktops.remove(&shell),
    };
}

/// Whether the be-host this thread works for runs as a desktop.
fn desktop() -> bool {
    DESKTOP
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .contains(&be_host_base::shell::current())
}

/// Whether this host offers a be3:desktop interface (`Wire::offering`): which it offers depends
/// on the platform and on whether it runs as a desktop.
pub fn offered(interface: &str) -> bool {
    if extension_of(interface) != Some("be3:desktop") {
        return false;
    }
    offers(
        interface,
        Platform::current(),
        desktop(),
    )
}

/// Whether an editor of `app` may make the published call `started` on this host, the session's
/// shell or not, as a local editor of it may: the app's manifest grants the interface's
/// extension (`Wire`'s refusal), the host offers the interface (`offered`), and only the shell
/// makes the shell's calls (`Watched::call`).
pub fn admits(app: &AppManifest, shell: bool, started: &Started) -> bool {
    let Some(interface) = interface_of(started) else {
        return false;
    };
    let Some(extension) = extension_of(interface) else {
        return false;
    };
    app.extensions.iter().any(|granted| granted == extension)
        && offered(interface)
        && (shell || !shell_only_call(started))
}

/// Whether an editor of `app` can be the session's shell, which its host may take the block
/// stack's word that it is: an app declaring one of the editors a session opens in
/// (`be_block::SESSION_EDITORS`).
pub fn can_be_shell(app: &AppManifest) -> bool {
    app.editors
        .iter()
        .any(|editor| be_block::SESSION_EDITORS.contains(&uuid::Uuid::from_bytes(editor.id)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Linux,
    Windows,
    Other,
}

impl Platform {
    fn current() -> Self {
        if cfg!(target_os = "linux") {
            Self::Linux
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::Other
        }
    }
}

pub fn offers(interface: &str, platform: Platform, desktop: bool) -> bool {
    let name = interface
        .split_once('/')
        .map_or(interface, |(_, name)| name)
        .split('@')
        .next()
        .unwrap_or_default();
    match platform {
        Platform::Linux => desktop || !PROGRAM_WINDOWS.contains(&name),
        Platform::Windows => desktop && WINDOWS_DESKTOP.contains(&name),
        Platform::Other => false,
    }
}

/// The shell's screen input walls the pointer and takes touches, so only the shell sets it and
/// hears it.
pub(crate) fn shell_only(open: MethodId) -> bool {
    open == ContactsWatch::OPEN
        || open == WindowsWatch::OPEN
        || open == PickableWindowsWatch::OPEN
        || open == ScreenInputWatch::OPEN
}

pub(crate) fn shell_only_call(started: &Started) -> bool {
    interface_of(started) == Some(WindowsWatch::INTERFACE)
        || be_sdk_api::requested::set_screen_input(started).is_some()
}

pub type Published = HashMap<MethodId, Arc<Vec<u8>>>;

#[derive(Default)]
pub struct Watched {
    reported: HashMap<MethodId, Option<Arc<Vec<u8>>>>,
    calls: Vec<Started>,
}

impl Watched {
    /// A watch that `starts_anew` is not told what was published before it opened.
    pub fn watch(&mut self, open: MethodId, published: Option<&Arc<Vec<u8>>>) {
        let reported = self.reported.entry(open).or_default();
        if be_sdk_api::starts_anew(open) {
            *reported = published.cloned();
        }
    }

    pub fn unwatch(&mut self, open: MethodId) {
        self.reported.remove(&open);
    }

    pub fn call(&mut self, started: Started, shell: bool) -> bool {
        if !shell && shell_only_call(&started) {
            return false;
        }
        let queued = self
            .calls
            .iter()
            .filter(|queued| queued.method == started.method)
            .count();
        if queued >= MAX_CALLS || interface_of(&started).and_then(extension_of).is_none() {
            return false;
        }
        self.calls.push(started);
        true
    }

    pub fn watches(&self, open: MethodId, shell: bool) -> bool {
        self.reported.contains_key(&open) && (shell || !shell_only(open))
    }

    pub fn forget_reported(&mut self) {
        for reported in self.reported.values_mut() {
            *reported = None;
        }
    }

    /// The watches open, those only the shell hears left out unless it is the shell.
    pub fn opens(&self, shell: bool) -> impl Iterator<Item = MethodId> + '_ {
        self.reported
            .keys()
            .copied()
            .filter(move |open| shell || !shell_only(*open))
    }

    /// Every call made, oldest first, handed on as they are.
    pub fn drain_calls(&mut self) -> Vec<Started> {
        std::mem::take(&mut self.calls)
    }

    pub fn take_calls(&mut self, accept: &mut dyn FnMut(&Started) -> bool) {
        self.calls.retain(|called| !accept(called));
    }

    pub fn report(
        &mut self,
        instance: EditorInstanceId,
        shell: bool,
        published: &Published,
        messages: &mut Vec<Outbound>,
    ) {
        let mut opens: Vec<_> = self.reported.keys().copied().collect();
        opens.sort();
        for open in opens {
            if !shell && shell_only(open) {
                continue;
            }
            let Some(value) = published.get(&open) else {
                continue;
            };
            let reported = self.reported.entry(open).or_default();
            if reported
                .as_ref()
                .is_some_and(|reported| Arc::ptr_eq(reported, value))
            {
                continue;
            }
            *reported = Some(Arc::clone(value));
            messages.push(Outbound::Editor(
                instance,
                EditorCall::Watched {
                    open,
                    value: Arc::clone(value),
                },
            ));
        }
    }
}

#[cfg(test)]
mod tests;
