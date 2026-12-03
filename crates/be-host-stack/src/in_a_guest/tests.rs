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

mod a_blocks_editor_the_stacks_instance_opens_is_sent_its_content_through_the_root;
mod a_local_accounts_stack_runs_in_a_guest_and_keeps_what_it_made_across_restarts;
mod the_stacks_instance_answers_a_secret_its_core_hands_over_in_a_later_step;
mod the_stacks_instance_finds_blocks_for_quick_open;
mod the_stacks_instance_hands_a_secret_over_once_and_lets_go_of_it;
mod the_stacks_instance_hands_over_the_pages_its_core_asks_to_open;
mod the_stacks_instance_holds_the_hosts_settings_and_writes_them_to_their_block;
mod the_stacks_instance_keeps_a_blocks_thumbnail_and_reads_it_back;
mod the_stacks_instance_lists_the_accounts_the_device_keeps_and_adds_one;
mod the_stacks_instance_refuses_its_push_calls_while_no_stack_runs;
mod the_stacks_instance_says_whether_changes_are_saved_and_keeps_them_as_it_stops;
mod the_stacks_instance_shows_its_notices_and_lets_go_of_one_dismissed;
mod the_stacks_instance_tells_the_catalog_of_the_apps_staged;
mod the_stacks_instances_push_calls_reach_a_running_stack;

const GUEST: &[u8] = include_bytes!(env!("HOST_STACK_GUEST_WASM"));

/// The counter app's manifest (crates/be-app-example-counter/manifest.json), as its host hands
/// it to the guest's stack.
const COUNTER_APP: &str = r#"{"id":"be3.counter","name":"Counter","version":"0.1.0","editors":{"counter":{"id":"1c13640d-d444-4406-b19b-3fa0c75a073a","edits":"636f756e-7465-722d-626c-6f636b2d0001","display_name":"Counter","icon":"\ue0ef","templates":{"main":{"category":"debug"}},"views":["Main"]}},"block_types":{"counter":{"id":"636f756e-7465-722d-626c-6f636b2d0001","display_name":"Counter","icon":"\ue0ef","color":[64,155,173],"module":"counter_types.wasm"}},"hosts":{"counter_host":{"id":"6b1f0c2e-8d4a-4e7b-9c3f-2a5d7e9b1c04","edits":"636f756e-7465-722d-626c-6f636b2d0001","levels":[{"access":"join","name":"Join","line":"Connect to whoever hosts the counter, and count with them."},{"access":"edit","name":"Host","line":"Can run the counter, and so read and change it directly."},{"access":"manage","name":"Manage","line":"Can also share it."}]}},"entry_point":"counter.wasm"}"#;

/// The counter app's type module, which the guest's stack starts through the sandbox.
const COUNTER_TYPES: &[u8] = include_bytes!(env!("COUNTER_TYPES_WASM"));

/// The guest, staged standalone and spawned with `directory`, timers and the sandbox granted,
/// whose type modules are the counter's.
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
                interfaces: vec![be_wasm_sandbox_host::type_module_sandbox(Arc::new(
                    |app: &str| match app {
                        "be3.counter" => Ok(Staged::new(
                            "counter_types.wasm".to_owned(),
                            Arc::new(|_| Ok(Stored::Bytes(COUNTER_TYPES.to_vec()))),
                        )),
                        _ => Err(format!("{app} stages no type module here")),
                    },
                ))],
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

/// The guest spawned, spoken to through `be3:stack` as its spawner speaks to the stack's
/// instance, beside its commands.
struct Served {
    instance: Instance,
    woken: mpsc::Receiver<()>,
    connection: be_wasm_ops::Connection,
    reports: std::collections::VecDeque<String>,
    completed: std::collections::HashMap<be_wasm_ops::OpId, be_wasm_ops::Outcome>,
}

impl Served {
    fn new(directory: PathBuf) -> Self {
        let (instance, woken) = spawn(directory);
        Self {
            instance,
            woken,
            connection: be_wasm_ops::Connection::new(be_wasm_ops::Side::Host),
            reports: Default::default(),
            completed: Default::default(),
        }
    }

    /// Sends what was called and takes in what the guest sent, waiting for it to send something.
    fn turn(&mut self) {
        let calls = self.connection.take_outbound();
        if !calls.is_empty() {
            self.instance
                .send(calls)
                .expect("the guest takes its calls");
        }
        loop {
            let frames = self.instance.receive().expect("the guest runs");
            if !frames.is_empty() {
                for frame in frames {
                    match frame.first().is_some_and(u8::is_ascii_lowercase) {
                        true => self
                            .reports
                            .push_back(String::from_utf8_lossy(&frame).into_owned()),
                        false => self
                            .connection
                            .receive(&frame)
                            .expect("the guest's frames decode"),
                    }
                }
                while let Some(event) = self.connection.next_event() {
                    if let be_wasm_ops::Incoming::Completed { op, outcome } = event {
                        self.completed.insert(op, outcome);
                    }
                }
                return;
            }
            self.woken
                .recv_timeout(Duration::from_secs(120))
                .expect("the guest answers in time");
        }
    }

    /// What the guest answered `ticket`, waiting for it.
    fn answer<T, S: be_wasm_ops::wire::Decode<T>>(
        &mut self,
        ticket: be_wasm_ops::Ticket<T, S>,
    ) -> T {
        loop {
            if let Some(outcome) = self.completed.remove(&ticket.op()) {
                return ticket.decode(outcome).expect("the guest answered");
            }
            self.turn();
        }
    }

    /// What the guest reports to `command`.
    fn report(&mut self, command: &str) -> String {
        self.command(command);
        self.next_report()
    }

    /// Sends `command`, with the calls made since, in one step of the guest's: its report
    /// `next_report` waits for.
    fn command(&mut self, command: &str) {
        let mut frames = vec![command.as_bytes().to_vec()];
        frames.extend(self.connection.take_outbound());
        self.instance
            .send(frames)
            .expect("the guest takes the command");
    }

    /// The guest's next report.
    fn next_report(&mut self) -> String {
        loop {
            if let Some(report) = self.reports.pop_front() {
                return report;
            }
            self.turn();
        }
    }
}

/// Starts the guest's stack for `config`, and waits until the organization open on this device
/// opened, the dev workspace's the first time, so its block stack runs.
fn start_and_open(served: &mut Served, config: be_wasm_stack_api::StartConfig) {
    let started = be_wasm_stack_api::stack::embed::start(&mut served.connection, config);
    served.answer(started);
    let mut seen = 0;
    loop {
        let core = be_wasm_stack_api::stack::embed::core(&mut served.connection, seen);
        let view = served.answer(core);
        if !view.accounts.is_empty() && view.waits_for.is_none() {
            return;
        }
        seen = view.generation;
    }
}
