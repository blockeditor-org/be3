use be_sdk_api::Watched as _;
use be_wasm_ops::{Incoming, Side};

use super::*;

mod a_granted_instance_hears_what_is_published_and_its_calls_are_taken;
mod an_extension_is_granted_only_to_an_app_that_names_it_on_a_host_that_offers_it;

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
        extensions: extensions.iter().map(|&extension| extension.to_owned()).collect(),
        block_agents: false,
        sharing: false,
        hosts: Vec::new(),
        workers: Vec::new(),
        root: false,
        stack: false,
    }
}

/// An instance's end of its channel, with the guest's end it talks to.
struct Ends {
    guest: Connection,
    host: Connection,
    interface: Box<dyn Interface>,
}

impl Ends {
    fn granted(extension: &str) -> Self {
        let make = grant(&app(&[extension]), extension).expect("granted");
        Self {
            guest: Connection::new(Side::Guest),
            host: Connection::new(Side::Host),
            interface: make(Arc::new(|| {})),
        }
    }

    /// The guest starts `method` under `parent`, which the interface takes if it accepts it.
    /// Whether it accepted it.
    fn start(&mut self, parent: Option<OpId>, method: MethodId, args: Vec<u8>) -> (OpId, bool) {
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
