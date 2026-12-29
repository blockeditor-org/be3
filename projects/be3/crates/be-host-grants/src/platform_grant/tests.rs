use be_sdk_api::Watched as _;
use be_wasm_ops::{Incoming, Side};

use super::*;

mod a_granted_instance_hears_what_is_published_and_its_calls_are_taken;
mod a_shell_only_call_queued_before_the_shell_moves_on_is_never_taken;
mod an_extension_is_served_as_granted_where_the_host_offers_it;
mod an_instance_holds_at_most_so_many_watches_open;
mod only_the_named_shell_s_instance_hears_and_makes_the_shell_s_watches_and_calls;
mod the_shell_is_each_instance_s_own_and_lost_as_it_goes;
mod two_be_hosts_in_a_process_each_name_the_shell_among_their_own_instances;

/// An instance no other test's is, as every sandbox of the process numbers its own.
fn fresh_instance() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Has each test that names the shell run as a be-host of its own (`be_host_base::shell`), whose
/// shell is its alone, so the tests run at once: one that runs as a desktop, which alone offers
/// what only the shell may ask.
fn naming_the_shell() {
    be_host_base::shell::enter(be_host_base::shell::fresh());
    crate::published::run_as_desktop(true);
}

/// Grants the instance `instance` the desktop again, holding the shell or not
/// (`ExtensionGrant::shell`), as its spawner does while it runs.
fn grant_shell(instance: u64, holds: bool) {
    platform()("be3:desktop", instance, holds).expect("offered on this host");
}

/// An instance's end of its channel, with the guest's end it talks to.
struct Ends {
    guest: Connection,
    host: Connection,
    interface: Box<dyn Interface>,
}

impl Ends {
    fn granted(extension: &str) -> Self {
        Self::granted_as(extension, fresh_instance())
    }

    fn granted_as(extension: &str, instance: u64) -> Self {
        let make = platform()(extension, instance, false).expect("offered on this host");
        Self {
            guest: Connection::new(Side::Guest),
            host: Connection::new(Side::Host),
            interface: make(Arc::new(|| {})),
        }
    }

    /// The guest starts `method` under `parent`, which the interface takes if it accepts it.
    /// Whether it accepted it.
    fn start(&mut self, parent: Option<OpId>, method: MethodId, args: Vec<u8>) -> (OpId, bool) {
        let method = be_sdk_api::editor_app::method(method).expect("a method of the extension's");
        let op = self
            .guest
            .start(parent, method, be_wasm_ops::Carried::encoded(args));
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

    /// What the guest heard since.
    fn heard(&mut self) -> impl Iterator<Item = Incoming> + '_ {
        self.interface.poll(&mut self.host);
        for frame in self.host.take_outbound() {
            self.guest.receive(&frame).expect("a frame");
        }
        std::iter::from_fn(|| self.guest.next_event())
    }

    /// What the guest heard completed since, by op.
    fn completed(&mut self) -> Vec<(OpId, Outcome)> {
        self.heard()
            .filter_map(|event| match event {
                Incoming::Completed { op, outcome } => Some((op, outcome)),
                _ => None,
            })
            .collect()
    }

    /// What the guest's watches were told since, by op.
    fn yielded(&mut self) -> Vec<(OpId, Vec<u8>)> {
        self.heard()
            .filter_map(|event| match event {
                Incoming::Yielded { op, item } => Some((op, item)),
                _ => None,
            })
            .collect()
    }
}
