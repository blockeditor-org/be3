use be_sdk_api::Watched as _;
use be_wasm_ops::{Incoming, Side};

use super::*;

mod a_granted_instance_hears_what_is_published_and_its_calls_are_taken;
mod a_shell_only_call_queued_before_the_shell_moves_on_is_never_taken;
mod an_extension_is_granted_only_to_an_app_that_names_it_on_a_host_that_offers_it;
mod an_instance_holds_at_most_so_many_watches_open;
mod only_the_named_shell_s_instance_hears_and_makes_the_shell_s_watches_and_calls;
mod the_shell_is_held_by_root_and_handle_and_lost_as_its_instance_goes;
mod two_be_hosts_in_a_process_each_name_the_shell_among_their_own_instances;

fn app(extensions: &[&str]) -> AppManifest {
    AppManifest {
        identity: be_sdk_manifest::AppIdentity {
            id: "be3.settings".to_owned(),
            name: "Settings".to_owned(),
            version: "0.1.0".to_owned(),
        },
        editors: Vec::new(),
        block_types: Vec::new(),
        entry_point: "settings.wasm".to_owned(),
        network: Vec::new(),
        extensions: extensions
            .iter()
            .map(|&extension| extension.to_owned())
            .collect(),
        block_agents: false,
        sharing: false,
        hosts: Vec::new(),
        workers: Vec::new(),
        root: false,
        stack: false,
    }
}

/// A root no other test's instances were spawned by, as the host counts the roots it started:
/// its handles start afresh, so tests reuse them as restarted roots do.
fn fresh_root() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Has each test that names the shell run as a be-host of its own (`be_host_base::shell`), whose
/// shell is its alone, so the tests run at once.
fn naming_the_shell() {
    be_host_base::shell::enter(be_host_base::shell::fresh());
}

/// An app with the session's own editor (`be_sdk_manifest::DESKTOP_EDITOR`), which may be the shell.
fn desktop() -> AppManifest {
    let mut desktop = app(&["be3:desktop"]);
    desktop.editors.push(be_sdk_manifest::EditorManifest {
        id: be_sdk_manifest::DESKTOP_EDITOR.into_bytes(),
        name: "desktop".to_owned(),
        edits: be_sdk_manifest::Edits::Any,
        display_name: "Desktop".to_owned(),
        icon: String::new(),
        templates: Vec::new(),
        interaction: Default::default(),
        capabilities: Default::default(),
        resize: Default::default(),
        views: Vec::new(),
        accepts: Vec::new(),
        opens: Vec::new(),
        exporters: Vec::new(),
    });
    desktop
}

/// Grants the instance `instance` of `root`, of `app`, the desktop again, holding the shell or
/// not (`extension-grant.shell`), as its root does while it runs.
fn grant_shell(app: &AppManifest, root: u64, instance: u64, holds: bool) {
    grant(app, "be3:desktop", root, instance, holds)
        .expect("granted")
        .expect("offered on this host");
}

/// An instance's end of its channel, with the guest's end it talks to.
struct Ends {
    guest: Connection,
    host: Connection,
    interface: Box<dyn Interface>,
}

impl Ends {
    fn granted(extension: &str) -> Self {
        Self::granted_as(extension, &app(&[extension]), fresh_root(), 1)
    }

    fn granted_as(extension: &str, app: &AppManifest, root: u64, instance: u64) -> Self {
        let make = grant(app, extension, root, instance, false)
            .expect("granted")
            .expect("offered on this host");
        Self {
            guest: Connection::new(Side::Guest),
            host: Connection::new(Side::Host),
            interface: make(Arc::new(|| {})),
        }
    }

    /// The guest starts `method` under `parent`, which the interface takes if it accepts it.
    /// Whether it accepted it.
    fn start(&mut self, parent: Option<OpId>, method: MethodId, args: Vec<u8>) -> (OpId, bool) {
        let method = be_wasm_ops::Method {
            id: method,
            name: "a method of the granted interface",
            op: be_wasm_ops::OpKind::Awaited,
        };
        let op = self.guest.start(parent, method, args);
        self.deliver_to_host();
        let mut accepted = false;
        while let Some(event) = self.host.next_event() {
            if let Incoming::Started(started) = event
                && self.interface.accepts(&started)
            {
                accepted = true;
                self.interface.call(started, &mut self.host);
            }
        }
        (op, accepted)
    }

    /// The guest cancels `op`, which the interface lets go of.
    fn cancel(&mut self, op: OpId) {
        self.guest.cancel(op);
        self.deliver_to_host();
        while let Some(event) = self.host.next_event() {
            if let Incoming::Canceled { op } = event {
                self.interface.canceled(op, &mut self.host);
            }
        }
    }

    fn deliver_to_host(&mut self) {
        for frame in self.guest.take_outbound() {
            self.host.receive(&frame).expect("a frame");
        }
    }

    /// What the guest heard completed since, by op.
    fn completed(&mut self) -> Vec<(OpId, Outcome)> {
        self.interface.poll(&mut self.host);
        for frame in self.host.take_outbound() {
            self.guest.receive(&frame).expect("a frame");
        }
        let mut completed = Vec::new();
        while let Some(event) = self.guest.next_event() {
            if let Incoming::Completed { op, outcome } = event {
                completed.push((op, outcome));
            }
        }
        completed
    }
}
