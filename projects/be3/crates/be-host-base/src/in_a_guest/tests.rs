use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
    time::Duration,
};

use be_host_stack_guest_testing::ENTRY;
use be_wasm_host::{
    Stored,
    sandbox::{self, Config, Grants, Instance, Source},
};

mod a_guest_keeps_the_host_state_in_its_directory_across_restarts;

const GUEST: &[u8] = include_bytes!(env!("HOST_STACK_GUEST_WASM"));

/// The guest, spawned with `directory` granted.
fn spawn(directory: PathBuf) -> (Instance, mpsc::Receiver<()>) {
    let (wake, woken) = mpsc::channel();
    let instance = sandbox::spawn(
        Source::Shipped(ENTRY.to_owned()),
        Config {
            name: "host stack guest".to_owned(),
            memory_limit: 1 << 30,
            display: None,
            clock: be_wasm_host::Clock::default(),
            grants: Grants {
                files: Some(directory),
                ..Grants::default()
            },
            recorder: None,
            pure: None,
            // Standalone, it links no library: it is the one file read.
            shipped: Arc::new(|_| Ok(Stored::Bytes(GUEST.to_vec()))),
            waited_for: Arc::new(true.into()),
        },
        Arc::new(move || {
            let _ = wake.send(());
        }),
    )
    .expect("the guest spawns");
    (instance, woken)
}

/// What the guest reports to `command`.
fn report(instance: &mut Instance, woken: &mpsc::Receiver<()>, command: &str) -> String {
    instance
        .send(vec![command.as_bytes().to_vec()])
        .expect("the guest takes the command");
    loop {
        if let Some(frame) = instance.receive().expect("the guest runs").pop() {
            return String::from_utf8_lossy(&frame).into_owned();
        }
        woken
            .recv_timeout(Duration::from_secs(60))
            .expect("the guest answers in time");
    }
}
