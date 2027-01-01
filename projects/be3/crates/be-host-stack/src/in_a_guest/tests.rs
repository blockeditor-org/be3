use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
    time::Duration,
};

use be_host_stack_guest_testing::ENTRY;
use be_wasm_guest_host::pipe::{Change, Crossing, End, Passed, Piped, pipe};
use be_wasm_host::{
    Stored,
    capabilities::{Regrant, Role},
    sandbox::{self, Config, Grants, Instance, Source},
};
use be_wasm_sandbox_host::{Holds, Host, Modules};
use uuid::Uuid;

mod a_block_an_editor_opens_goes_to_the_nearest_editor_that_shows_blocks;
mod a_block_placed_as_it_is_made_opens_once_the_stack_took_it;
mod a_blocks_editor_the_stacks_instance_opens_is_sent_its_content_over_its_grant;
mod a_change_from_elsewhere_reaches_who_waits_on_the_stacks_instance;
mod a_kept_account_gets_past_a_gateway_with_no_cookie;
mod a_kind_of_settings_no_block_holds_is_the_defaults;
mod a_local_accounts_stack_runs_in_a_guest_and_keeps_what_it_made_across_restarts;
mod a_module_that_is_done_after_all_it_had_to_say_leaves_the_stack_idle;
mod a_pressed_notifications_block_never_listed_is_answered_as_not_opened;
mod a_pressed_notifications_block_opens_once_the_stack_lists_it;
mod a_push_is_not_dropped_when_the_stacks_state_did_not_open;
mod a_sign_in_approved_while_the_app_was_away_adds_its_account;
mod a_sign_in_through_a_gateway_is_kept_with_its_token_or_ended;
mod an_edit_has_the_stacks_instance_count_all_it_is_watched_for_once;
mod the_stacks_instance_acts_on_each_change_of_the_apps_it_is_told;
mod the_stacks_instance_answers_a_secret_its_core_hands_over_in_a_later_step;
mod the_stacks_instance_asked_anew_how_it_stands_says_how_it_stands_now;
mod the_stacks_instance_hands_a_secret_over_once_and_lets_go_of_it;
mod the_stacks_instance_hands_over_the_pages_its_core_asks_to_open;
mod the_stacks_instance_holds_the_devices_settings_and_writes_them_to_their_block;
mod the_stacks_instance_keeps_a_blocks_thumbnail_and_reads_it_back;
mod the_stacks_instance_lists_the_accounts_the_device_keeps_and_adds_one;
mod the_stacks_instance_refuses_its_push_calls_while_no_stack_runs;
mod the_stacks_instance_registers_a_push_endpoint_with_its_server_and_forgets_it;
mod the_stacks_instance_runs_no_host_component_for_a_local_accounts_block;
mod the_stacks_instance_says_whether_changes_are_saved_and_keeps_them_as_it_stops;
mod the_stacks_instance_shows_its_notices_and_lets_go_of_one_dismissed;
mod the_stacks_instance_signs_in_through_a_gateway_that_wants_its_token;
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
const COUNTER_EDITOR: Uuid = Uuid::from_u128(0x1c13640d_d444_4406_b19b_3fa0c75a073a);

/// An app that holds an editor of the stack's by its grant, as the root has the sandbox hand it
/// over (`Grant::Sibling`): what the two say of the editor crosses the pipe between them alone.
struct App {
    end: Arc<End>,
    piped: Piped,
    app: be_sdk_api::ops::guest::Executor,
    held: be_wasm_sandbox_api::held::guest::Held,
}

impl App {
    /// Runs `run` in the app, its calls under the editor.
    fn under<R>(&self, run: impl FnOnce() -> R) -> R {
        let held = self.held.op();
        self.app
            .enter(|| be_sdk_api::ops::guest::with_parent(held, run))
    }

    /// Passes what the app asks and what the stack answered so far.
    fn pass(&mut self) {
        let mut crossing = Crossing::default();
        let arrived = self.end.take().frames;
        crossing.took(&self.end);
        let mut sent = Vec::new();
        self.app
            .step(arrived, &mut sent)
            .expect("the stack's frames decode");
        if !sent.is_empty() {
            crossing.sent(&self.end, Passed::Frames(sent));
            crossing.send();
        }
    }

    /// Sends the stack `frame` under the editor's grant.
    fn sends(&self, frame: Vec<u8>) {
        let mut crossing = Crossing::default();
        crossing.sent(&self.end, Passed::Frames(vec![frame]));
        crossing.send();
    }
}

/// The counter app's type module, which the guest's stack starts through the sandbox.
const COUNTER_TYPES: &[u8] = include_bytes!(env!("COUNTER_TYPES_WASM"));

/// The guest, spawned with `directory`, `net`, timers and the sandbox granted,
/// whose type modules are the counter's.
fn spawn(
    directory: PathBuf,
    net: Option<be_wasm_sandbox_host::Net>,
) -> (Instance, mpsc::Receiver<()>) {
    let (wake, woken) = mpsc::channel();
    let clock = be_wasm_host::Clock::default();
    (spawn_waking(directory, net, clock, wake), woken)
}

/// `spawn`, `wake` hearing that the guest has something for its spawner.
fn spawn_waking(
    directory: PathBuf,
    net: Option<be_wasm_sandbox_host::Net>,
    clock: be_wasm_host::Clock,
    wake: mpsc::Sender<()>,
) -> Instance {
    sandbox::spawn(
        Source::Shipped(ENTRY.to_owned()),
        Config {
            name: "host stack guest".to_owned(),
            memory_limit: 1 << 30,
            display: None,
            clock,
            grants: Grants {
                files: Some(directory),
                net,
                timers: true,
                sandbox: Some(be_wasm_sandbox_host::granted_interface(&type_modules())),
                ..Grants::default()
            },
            pure: None,
            // Standalone, it links no library: it is the one file read.
            shipped: Arc::new(|_| Ok(Stored::Bytes(GUEST.to_vec()))),
            waited_for: Arc::new(true.into()),
            recorder: None,
        },
        Arc::new(move || {
            let _ = wake.send(());
        }),
    )
    .expect("the guest spawns")
}

/// What its sandbox holds: the counter app's type module.
fn type_modules() -> Holds {
    let host = Host {
        shipped: Arc::new(|_| Ok(Stored::Bytes(COUNTER_TYPES.to_vec()))),
        platform: Arc::new(|_, _, _| None),
        recorder: None,
    };
    let counter = Source::Shipped("counter_types.wasm".to_owned());
    Holds {
        modules: Modules::Handed([("be3.counter".to_owned(), counter)].into()),
        instances: 1,
        memory: 1 << 30,
        ..Holds::nothing(host)
    }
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
    /// The clock it reads and its sleeps fire on.
    clock: be_wasm_host::Clock,
    /// Hears that the guest has something for its spawner, or for an app it serves.
    woken: mpsc::Receiver<()>,
    wake: mpsc::Sender<()>,
    connection: be_wasm_ops::Connection,
    reports: std::collections::VecDeque<String>,
    completed: std::collections::HashMap<be_wasm_ops::OpId, be_wasm_ops::Outcome>,
}

impl Served {
    fn new(directory: PathBuf) -> Self {
        Self::reaching(directory, None)
    }

    /// `new`, granted `net`.
    fn reaching(directory: PathBuf, net: Option<be_wasm_sandbox_host::Net>) -> Self {
        let (wake, woken) = mpsc::channel();
        let clock = be_wasm_host::Clock::default();
        Self {
            instance: spawn_waking(directory, net, clock.clone(), wake.clone()),
            clock,
            woken,
            wake,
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
        while !self.take_in() {
            self.wait();
        }
    }

    fn wait(&self) {
        self.woken
            .recv_timeout(Duration::from_secs(120))
            .expect("the guest answers in time");
    }

    /// Takes in what the guest sent so far: whether it sent anything.
    fn take_in(&mut self) -> bool {
        let frames = self.instance.receive().expect("the guest runs");
        let sent = !frames.is_empty();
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
        sent
    }

    /// Passes what `app` asks and what the stack answers until `done`, taking in what the guest
    /// sends its spawner meanwhile, as its root does: what comes to it from outside, such as from
    /// its server, reaches it no other way.
    fn until(&mut self, app: &mut App, done: impl Fn() -> bool) {
        loop {
            app.pass();
            if done() {
                return;
            }
            while self.take_in() {}
            self.wait();
        }
    }

    /// What the guest answered `ticket`, waiting for it.
    fn answer<T: for<'any> be_wasm_schema::Decode<'any>>(
        &mut self,
        ticket: be_wasm_ops::Ticket<T>,
    ) -> T {
        loop {
            if let Some(outcome) = self.completed.remove(&ticket.op()) {
                return ticket.decode(outcome).expect("the guest answered");
            }
            self.turn();
        }
    }

    /// Has the stack serve a grant named `name`, as the root does before it opens an editor: the
    /// app that holds it.
    fn grant(&mut self, name: &str) -> App {
        let (holds, serves, piped) =
            pipe(&(Arc::new(|| {}) as be_wasm_guest_host::Wake)).expect("a pipe opens");
        let wake = self.wake.clone();
        holds.waking(Arc::new(move || {
            let _ = wake.send(());
        }));
        self.instance.regrant(Regrant::Sibling(
            name.to_owned(),
            Role::Serves,
            Change::Given(serves),
        ));
        let app = be_sdk_api::ops::guest::Executor::new(Box::new(|_, _| {
            panic!("the stack asks its editors nothing")
        }));
        let held = app.enter(|| be_wasm_sandbox_api::held::guest::Held::new(name.to_owned()));
        App {
            end: Arc::new(holds),
            piped,
            app,
            held,
        }
    }

    /// Takes back the grant `app` holds its editor by.
    fn take_back(&mut self, name: &str, app: &App) {
        let sent = app.piped.crossed(1).0;
        self.instance.regrant(Regrant::Sibling(
            name.to_owned(),
            Role::Serves,
            Change::TakenBack { sent },
        ));
    }

    /// Opens `block`'s editor in the root's instance `INSTANCE`, by a grant named "editor".
    fn open(&mut self, block: Uuid) -> (be_wasm_stack_api::OpenedEditor, App) {
        self.open_for(block, false)
    }

    /// `open`, for a `preview` of the block or not.
    fn open_for(&mut self, block: Uuid, preview: bool) -> (be_wasm_stack_api::OpenedEditor, App) {
        let app = self.grant("editor");
        let shown = be_wasm_stack_api::Shown::Block(be_wasm_stack_api::ShownBlock {
            block,
            editor: None,
            view_block: None,
        });
        let opening = be_wasm_stack_api::stack::embed::open_editor(
            &mut self.connection,
            INSTANCE,
            shown,
            preview,
            "editor".to_owned(),
        );
        (self.answer(opening).expect("the editor opens"), app)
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
