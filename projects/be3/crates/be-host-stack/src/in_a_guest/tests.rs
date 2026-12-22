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

mod a_block_an_editor_opens_goes_to_the_nearest_editor_that_shows_blocks;
mod a_blocks_editor_the_stacks_instance_opens_is_sent_its_content_through_the_root;
mod a_local_accounts_stack_runs_in_a_guest_and_keeps_what_it_made_across_restarts;
mod a_pressed_notifications_block_opens_once_the_stack_lists_it;
mod the_stacks_instance_acts_on_each_change_of_the_apps_it_is_told;
mod the_stacks_instance_answers_a_secret_its_core_hands_over_in_a_later_step;
mod the_stacks_instance_finds_blocks_for_quick_open;
mod the_stacks_instance_hands_a_secret_over_once_and_lets_go_of_it;
mod the_stacks_instance_hands_over_the_pages_its_core_asks_to_open;
mod the_stacks_instance_holds_the_hosts_settings_and_writes_them_to_their_block;
mod the_stacks_instance_keeps_a_blocks_thumbnail_and_reads_it_back;
mod the_stacks_instance_leaves_the_remaps_unread_while_the_input_settings_have_no_block;
mod the_stacks_instance_lists_the_accounts_the_device_keeps_and_adds_one;
mod the_stacks_instance_refuses_its_push_calls_while_no_stack_runs;
mod the_stacks_instance_runs_no_host_component_for_a_local_accounts_block;
mod the_stacks_instance_says_whether_changes_are_saved_and_keeps_them_as_it_stops;
mod the_stacks_instance_shows_its_notices_and_lets_go_of_one_dismissed;
mod the_stacks_instance_tells_the_catalog_of_the_apps_staged;
mod the_stacks_instance_tells_the_root_of_an_editor_that_broke_the_app_protocol;
mod the_stacks_instances_push_calls_reach_a_running_stack;

const GUEST: &[u8] = include_bytes!(env!("HOST_STACK_GUEST_WASM"));

/// The counter app's manifest (projects/be3/crates/be-app-example-counter/manifest.json), as its host hands
/// it to the guest's stack.
const COUNTER_APP: &str = r#"{"id":"be3.counter","name":"Counter","version":"0.1.0","editors":{"counter":{"id":"1c13640d-d444-4406-b19b-3fa0c75a073a","edits":"636f756e-7465-722d-626c-6f636b2d0001","display_name":"Counter","icon":"\ue0ef","templates":{"main":{"category":"debug"}},"views":["Main"]}},"block_types":{"counter":{"id":"636f756e-7465-722d-626c-6f636b2d0001","display_name":"Counter","icon":"\ue0ef","color":[64,155,173],"module":"counter_types.wasm"}},"hosts":{"counter_host":{"id":"6b1f0c2e-8d4a-4e7b-9c3f-2a5d7e9b1c04","edits":"636f756e-7465-722d-626c-6f636b2d0001","levels":[{"access":"join","name":"Join","line":"Connect to whoever hosts the counter, and count with them."},{"access":"edit","name":"Host","line":"Can run the counter, and so read and change it directly."},{"access":"manage","name":"Manage","line":"Can also share it."}]}},"entry_point":"counter.wasm"}"#;

/// The root's instance the editors of the tests that open one open in.
const INSTANCE: u64 = 7;

/// The counter's editor, as its manifest names it.
const COUNTER_EDITOR: [u8; 16] =
    *uuid::Uuid::from_u128(0x1c13640d_d444_4406_b19b_3fa0c75a073a).as_bytes();

/// Passes frames between the app, the root's wire and the stack's instance until none moves:
/// what the app sends on the editor's ops the root forwards (`forward`), and what the stack
/// answers (`forwarded`) it relays to the app unread.
struct Root {
    wire: be_sdk_app_host::wire::Wire,
    app: be_sdk_api::ops::guest::Executor,
}

impl Root {
    /// Moves what is waiting: the stack's answers to the app, the app's frames to the stack.
    /// Whether anything moved.
    fn exchange(&mut self, served: &mut Served, relayed: Vec<Vec<u8>>) -> bool {
        self.wire
            .relay_forwarded(relayed)
            .expect("the stack's frames decode");
        let mut items = Vec::new();
        self.app
            .step(self.wire.take_outbound(), &mut items)
            .expect("the root's frames decode");
        let mut heard = Vec::new();
        for item in &items {
            self.wire
                .receive(item, &mut heard)
                .expect("the app's frames decode");
        }
        assert!(heard.is_empty(), "the root hears nothing of the editor");
        let frames = self.wire.take_forwarded();
        let moved = !items.is_empty() || !frames.is_empty();
        if !frames.is_empty() {
            let forward =
                be_wasm_stack_api::stack::embed::forward(&mut served.connection, INSTANCE, frames);
            served.answer(forward);
        }
        moved
    }

    /// What the stack sent the app since, waiting for some.
    fn take_relayed(&mut self, served: &mut Served) -> Vec<Vec<u8>> {
        let forwarded = be_wasm_stack_api::stack::embed::forwarded(&mut served.connection);
        let relayed: Vec<be_wasm_stack_api::RelayedFrames> = served.answer(forwarded);
        relayed
            .into_iter()
            .inspect(|app| assert_eq!(app.instance, INSTANCE, "only one app is open"))
            .flat_map(|app| app.frames)
            .collect()
    }
}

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
    let clock = be_wasm_host::Clock::default();
    let instance = sandbox::spawn(
        Source::App(staged),
        Config {
            name: "host stack guest".to_owned(),
            memory_limit: 1 << 30,
            display: None,
            clock: clock.clone(),
            grants: Grants {
                files: Some(directory),
                timers: true,
                interfaces: vec![(
                    "sandbox".to_owned(),
                    be_wasm_sandbox_host::granted_interface(
                        be_wasm_sandbox_host::Spawnable {
                            type_modules: Arc::new(
                                [(
                                    "be3.counter".to_owned(),
                                    Staged::new(
                                        "counter_types.wasm".to_owned(),
                                        Arc::new(|_| Ok(Stored::Bytes(COUNTER_TYPES.to_vec()))),
                                    ),
                                )]
                                .into(),
                            ),
                            ..Default::default()
                        },
                        clock,
                    ),
                )],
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

    /// What the stack shows the person once it changed from `view` (`core`), which says only
    /// what changed: `view` with that taken in.
    fn core(&mut self, view: &be_wasm_stack_api::CoreView) -> be_wasm_stack_api::CoreView {
        let asked = be_wasm_stack_api::stack::embed::core(&mut self.connection, view.generation);
        let mut changed = view.clone();
        changed.apply(self.answer(asked));
        changed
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
    let mut view = be_wasm_stack_api::CoreView::default();
    loop {
        view = served.core(&view);
        if !view.accounts.is_empty() && view.waits_for.is_none() {
            return;
        }
    }
}
