use be_lib_stable_hash::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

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

static DESKTOP: AtomicBool = AtomicBool::new(false);

/// What the host the block stack's instance serves editors for offers (`serve_offer`), which
/// the instance offers its editors in place of its own platform's.
static SERVED_OFFER: std::sync::Mutex<Option<(Platform, bool)>> = std::sync::Mutex::new(None);

pub fn run_as_desktop() {
    DESKTOP.store(true, Ordering::Relaxed);
}

/// Whether this host offers a be3:desktop interface (`Wire::offering`): which it offers depends
/// on the platform and on whether it runs as a desktop, or, in the block stack's instance, on
/// those of the host it serves editors for (`serve_offer`).
pub fn offered(interface: &str) -> bool {
    if extension_of(interface) != Some("be3:desktop") {
        return false;
    }
    let (platform, desktop) = served_offer();
    offers(interface, platform, desktop)
}

/// The platform and desktop whose interfaces are offered here. In the block stack's instance,
/// before its host's offer reaches it (`serve_offer`), the instance's own: no platform, which
/// offers nothing, so its editors' calls fail closed until then.
fn served_offer() -> (Platform, bool) {
    SERVED_OFFER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .unwrap_or((Platform::current(), DESKTOP.load(Ordering::Relaxed)))
}

/// What this host offers on the published interfaces, as it tells the block stack's instance
/// (`be3:root`'s `published`).
pub fn offer() -> be_wasm_stack_api::PublishedOffer {
    let (platform, desktop) = served_offer();
    be_wasm_stack_api::PublishedOffer {
        platform: match platform {
            Platform::Linux => be_wasm_stack_api::HostPlatform::Linux,
            Platform::Windows => be_wasm_stack_api::HostPlatform::Windows,
            Platform::Other => be_wasm_stack_api::HostPlatform::Other,
        },
        desktop,
    }
}

/// Offers the block stack's instance's editors what the host it serves them for offers
/// (`be3:stack`'s `publish`), so an editor is refused there what it would be refused on the
/// host.
pub fn serve_offer(offer: be_wasm_stack_api::PublishedOffer) {
    let platform = match offer.platform {
        be_wasm_stack_api::HostPlatform::Linux => Platform::Linux,
        be_wasm_stack_api::HostPlatform::Windows => Platform::Windows,
        be_wasm_stack_api::HostPlatform::Other => Platform::Other,
    };
    *SERVED_OFFER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((platform, offer.desktop));
}

/// Offers this host's own platform's interfaces again, as before `serve_offer`.
#[cfg(test)]
fn forget_served_offer() {
    *SERVED_OFFER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
}

/// The watches the block stack publishes itself (be-host-base's `watches::STACK_OWNED`), which
/// are not relayed.
pub use be_host_base::watches::STACK_OWNED;

/// What this host offers and published, as it hands it to the block stack's instance
/// (`be3:root`'s `published`): every value but the stack's own (`STACK_OWNED`), in method order.
pub fn relayed_values() -> (
    be_wasm_stack_api::PublishedOffer,
    Vec<be_wasm_stack_api::PublishedValue>,
) {
    let mut values: Vec<_> = be_host_base::watches::published()
        .into_iter()
        .filter(|(open, _)| !STACK_OWNED.contains(open))
        .map(|(open, value)| be_wasm_stack_api::PublishedValue {
            open,
            value: value.to_vec(),
        })
        .collect();
    values.sort_by_key(|value| value.open);
    (offer(), values)
}

/// Takes in what the host the block stack's instance serves editors for offers and published
/// (`be3:stack`'s `publish`): offered here from now on, and published here as there, but the
/// stack's own watches (`STACK_OWNED`), which the instance publishes itself.
pub fn take_relayed(values: be_wasm_stack_api::PublishedValues) {
    serve_offer(values.offer);
    for value in values.values {
        if !STACK_OWNED.contains(&value.open) {
            be_host_base::watches::publish_encoded(value.open, value.value);
        }
    }
}

/// The calls the block stack's instance's editors made (`be3:root`'s `call-published`) that the
/// platform may take, as `Started`: each from an editor of the app the host runs in the root's
/// instance it names (`app_of`, which the host knows, having spawned it; a call naming an
/// instance it does not run, or no longer, is refused), and admitted as that app's own editor's
/// would be (`admits`). Only whether it is the shell's is the stack's word.
pub fn admit_relayed(
    calls: Vec<be_wasm_stack_api::PublishedCall>,
    app_of: impl Fn(u64) -> Option<String>,
    manifests: &[std::sync::Arc<AppManifest>],
) -> Vec<Started> {
    calls
        .into_iter()
        .filter_map(|call| {
            let app = app_of(call.instance)?;
            let manifest = manifests
                .iter()
                .find(|manifest| manifest.identity.id == app)?;
            // The stack's word that its editor is the shell is taken only for an app that can be.
            if call.shell && !can_be_shell(manifest) {
                return None;
            }
            let started = Started::new(0, None, call.method, call.args);
            admits(manifest, call.shell, &started).then_some(started)
        })
        .collect()
}

/// Whether an editor of `app` may make the published call `started` on this host, the session's
/// shell or not, as a local editor of it may: the app's manifest grants the interface's
/// extension (`Wire`'s refusal), the host offers the interface (`offered`), and only the shell
/// makes the shell's calls (`Watched::call`). A call relayed from the block stack's instance
/// passes here before the host takes it (`be3:root`'s `call-published`).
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

/// What a host relays between the platform and the block stack's instance its root reaches,
/// for the root it runs now: what the root last showed it was published, and which root that
/// was. A root that stops or is replaced takes what the instance relayed with it (`root`).
#[derive(Default)]
pub struct InstanceRelay {
    /// The root it relays for (the host's count of the roots it started), none while none runs.
    root: Option<u64>,
    /// The revision of what is published (`watches::revision`) the root was last shown.
    shown: Option<u64>,
}

impl InstanceRelay {
    /// The root the host runs now, by its count of the roots it started (none while none does):
    /// another than before lets go of what the instance of the one before relayed (its
    /// watches, openings and calls not taken yet), and is shown what is published afresh.
    pub fn root(&mut self, root: Option<u64>) {
        if self.root == root {
            return;
        }
        self.root = root;
        self.shown = None;
        be_host_base::watches::forget_relayed(be_host_base::watches::Relayed::Instance);
    }

    /// Takes in the calls the instance's editors made, which the current root (`root`)
    /// handed over: each from an editor of the app the host runs in the root's instance it
    /// names (`app_of`, the current root's alone), admitted as that app's own editor's would be
    /// (`admit_relayed`).
    pub fn calls(
        &self,
        calls: Vec<be_wasm_stack_api::PublishedCall>,
        app_of: impl Fn(u64) -> Option<String>,
        manifests: &[std::sync::Arc<AppManifest>],
    ) {
        if self.root.is_none() || calls.is_empty() {
            return;
        }
        be_host_base::watches::relay_calls(
            be_host_base::watches::Relayed::Instance,
            admit_relayed(calls, app_of, manifests),
        );
    }

    /// What is published, once it changed since the current root was last shown it.
    pub fn changed_values(
        &mut self,
    ) -> Option<(
        be_wasm_stack_api::PublishedOffer,
        Vec<be_wasm_stack_api::PublishedValue>,
    )> {
        self.root?;
        let revision = be_host_base::watches::revision();
        if self.shown == Some(revision) {
            return None;
        }
        self.shown = Some(revision);
        Some(relayed_values())
    }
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
fn shell_only(open: MethodId) -> bool {
    open == ContactsWatch::OPEN
        || open == WindowsWatch::OPEN
        || open == PickableWindowsWatch::OPEN
        || open == ScreenInputWatch::OPEN
}

fn shell_only_call(started: &Started) -> bool {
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
