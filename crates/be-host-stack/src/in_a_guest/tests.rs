use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
    time::Duration,
};

use be_host_stack_guest_testing::ENTRY;
use be_wasm_host::{
    Stored,
    sandbox::{self, Config, Grants, Instance, Source, Staged},
};

mod a_local_accounts_stack_runs_in_a_guest_and_keeps_what_it_made_across_restarts;

const GUEST: &[u8] = include_bytes!(env!("HOST_STACK_GUEST_WASM"));

/// The guest, staged standalone and spawned with `directory` and timers granted.
fn spawn(directory: PathBuf) -> (Instance, mpsc::Receiver<()>) {
    let (wake, woken) = mpsc::channel();
    let staged = Staged::new(
        ENTRY.to_owned(),
        Arc::new(|name| match name {
            ENTRY => Ok(Stored::Bytes(GUEST.to_vec())),
            _ => Err(format!("{name} is not staged")),
        }),
    );
    let instance = sandbox::spawn(
        Source::App(staged),
        Config {
            name: "host stack guest".to_owned(),
            memory_limit: 1 << 30,
            display: None,
            grants: Grants {
                files: Some(directory),
                timers: true,
                ..Grants::default()
            },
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
        // A report is words; anything else is a frame of its calls' that its host passed on (a
        // cancel of a sleep already answered), which a spawner ignores.
        let frames = instance.receive().expect("the guest runs");
        if let Some(frame) = frames
            .iter()
            .find(|frame| frame.first().is_some_and(u8::is_ascii_lowercase))
        {
            return String::from_utf8_lossy(frame).into_owned();
        }
        woken
            .recv_timeout(Duration::from_secs(120))
            .expect("the guest answers in time");
    }
}
