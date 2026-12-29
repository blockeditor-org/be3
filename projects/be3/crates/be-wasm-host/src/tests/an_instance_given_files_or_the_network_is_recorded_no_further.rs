use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use be_wasm_capabilities_api::{
    host::{Fetching, Net, Socket, SocketEvents},
    net::{Failure, Header, Request, Response},
};
use be_wasm_guest_host::Deadline;

use super::*;
use crate::{
    capabilities::{Grants, Regrant},
    tape::{Answer, Call, Called, Loading, Recorder, Tape},
};

struct Unreached;

impl Net for Unreached {
    fn connect(&self, _: String, _: Vec<Header>, _: SocketEvents) -> Box<dyn Socket> {
        unreachable!("the guest calls nothing")
    }

    fn fetch(&self, _: Request, _: Box<dyn FnOnce(Result<Response, Failure>) + Send>) -> Fetching {
        unreachable!("the guest calls nothing")
    }
}

/// The frames the recorded guests were handed.
#[derive(Clone, Default)]
struct Heard(Arc<Mutex<Vec<Vec<u8>>>>);

impl Recorder for Heard {
    fn tape(&self, _: Loading<'_>) -> Option<Box<dyn Tape>> {
        Some(Box::new(self.clone()))
    }
}

impl Tape for Heard {
    fn delivered(&mut self, frames: &[Vec<u8>]) {
        self.0.lock().unwrap().extend_from_slice(frames);
    }

    fn began(&mut self, _: Call) {}

    fn called(&mut self, _: &Called<'_>) -> Option<Answer<'static>> {
        None
    }

    fn answered(&mut self, _: Answer<'_>) {}

    fn sent(&mut self, _: &[u8]) {}

    fn ended(&mut self, _: bool, _: Option<&str>) -> bool {
        false
    }
}

fn spawned(grants: Grants, heard: &Heard) -> sandbox::Instance {
    let module = guest("(call $host_send (i32.const 0) (i32.const 1))").into_bytes();
    sandbox::spawn(
        sandbox::Source::Shipped("guest".to_owned()),
        sandbox::Config {
            name: "guest".to_owned(),
            memory_limit: 16 << 20,
            display: None,
            grants,
            clock: Clock::default(),
            pure: None,
            shipped: Arc::new(move |_| Ok(Stored::Bytes(module.clone()))),
            recorder: Some((Arc::new(heard.clone()) as Arc<dyn Recorder>).into()),
            waited_for: Arc::new(true.into()),
        },
        Arc::new(|| {}),
    )
    .unwrap()
}

/// Sends `instance` a frame, and returns once it stepped on it.
fn stepped(instance: &mut sandbox::Instance, frame: &[u8]) {
    instance.send(vec![frame.to_vec()]).unwrap();
    let answered = instance.wait(Deadline::after(Duration::from_secs(60)));
    assert_eq!(answered.unwrap().len(), 1, "it answers its step");
}

/// What an instance reads of files or the network may be a credential.
#[test]
fn an_instance_given_files_or_the_network_is_recorded_no_further() {
    let directory = std::env::temp_dir().join(format!("be3-files-granted-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let net = || Some(Arc::new(Unreached) as Arc<dyn Net>);
    for grants in [
        Grants {
            files: Some(directory.clone()),
            ..Grants::default()
        },
        Grants {
            net: net(),
            ..Grants::default()
        },
    ] {
        let heard = Heard::default();
        stepped(&mut spawned(grants, &heard), b"kept from it");
        assert_eq!(heard.0.lock().unwrap().len(), 0);
    }
    std::fs::remove_dir_all(&directory).unwrap();

    let heard = Heard::default();
    let mut instance = spawned(Grants::default(), &heard);
    stepped(&mut instance, b"before");
    instance.regrant(Regrant::Net(net()));
    stepped(&mut instance, b"after");
    assert_eq!(*heard.0.lock().unwrap(), [b"before".to_vec()]);
}
