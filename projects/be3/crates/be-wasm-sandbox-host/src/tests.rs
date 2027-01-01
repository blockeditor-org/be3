use std::{
    cell::RefCell,
    future::Future,
    rc::Rc,
    sync::{Arc, mpsc},
    time::Duration,
};

use be_wasm_capabilities_api::{
    host::{Net, Socket, SocketEvent, SocketEvents},
    net::{Failure, Header, Request, Response},
};
use be_wasm_capabilities_testing::{ENTRY, checks, reported};
use be_wasm_host::{Stored, library_file_name};
use be_wasm_ops::{Carried, Incoming, Side};
use be_wasm_sandbox_api::sandbox::{Config, Module, embed, guest};

use super::*;

mod a_call_that_ended_as_its_server_let_go_is_awaited_no_more;
mod a_capability_call_under_its_spawners_op_is_answered;
mod a_compile_under_way_is_work_in_flight;
mod a_files_grant_names_one_directory_directly_under_the_hosts;
mod a_grant_taken_back_is_taken_from_the_instances_below_too;
mod a_granted_app_plays_sound_on_its_hosts_output;
mod a_granted_instance_reaches_the_network_sleeps_and_keeps_files_without_its_spawner;
mod a_granted_instance_s_sleep_on_a_held_clock_ends_only_as_its_host_moves_the_clock;
mod a_granted_instance_sleeps_and_hears_an_in_memory_peer_alike_in_rounds;
mod a_next_asked_of_frames_already_sent_is_answered_in_the_call;
mod a_next_leaves_what_is_too_long_for_one_answer_for_the_one_after;
mod a_request_its_instance_drops_is_cancelled_on_the_host;
mod a_sandbox_taken_back_answers_the_compiles_under_way;
mod a_settled_waited_on_an_instance_the_guest_drops_is_canceled;
mod a_socket_that_does_not_open_ends_what_waits_on_it;
mod a_type_module_mid_step_keeps_the_instance_that_spawned_it_unsettled_until_it_goes;
mod a_worker_that_stops_fails_what_waits_for_it_and_the_next_call_starts_it_anew;
mod an_app_granted_no_timers_reads_its_hosts_clock;
mod an_app_speaks_an_interface_of_its_own_with_a_module_it_compiled;
mod an_extension_is_asked_of_the_platform_for_each_instance_and_handed_on_no_wider;
mod an_instance_ends_with_the_one_that_spawned_it_or_with_its_sandbox;
mod an_instance_is_heard_done_by_a_guest_that_asks_though_its_host_hears_none_out;
mod calls_of_a_worker_share_one_instance_and_are_each_answered;
mod frames_no_guest_asks_for_are_not_work_in_flight;
mod frames_sent_to_an_instance_still_starting_are_work_in_flight;
mod only_what_the_root_spawns_is_recorded;
mod the_calls_an_instance_makes_of_its_host_are_numbered_apart;
mod the_hosts_process_is_granted_only_where_it_has_one;
mod the_sandbox_of_a_root_an_app_and_an_apps_child_passes_every_check;
mod the_watches_an_instance_and_its_spawner_keep_are_standing;
mod what_an_instance_serving_between_passes_sends_during_a_pass_waits_for_the_next;
mod what_crosses_between_two_instances_wakes_no_one_who_waits_for_neither;
mod what_one_instance_serves_another_crosses_alike_in_rounds;
mod what_one_step_of_the_guest_sends_an_instance_takes_one_step_of_its;
mod what_waits_on_a_socket_is_bounded;

const ECHO: &[u8] = include_bytes!(env!("GUEST_ECHO_WASM"));

/// The pure guest that asks its spawner over an interface of the two's own.
const ASKING: &[u8] = include_bytes!(env!("GUEST_ASKING_WASM"));

/// The echo guest linked against the base library.
const ECHO_APP: &[u8] = include_bytes!(env!("GUEST_ECHO_APP_WASM"));

const BASE_LIBRARY: &[u8] = include_bytes!(env!("BASE_LIBRARY_WASM"));

/// The echo app's worker (projects/be3/crates/be-sdk-worker-echo), linked against the base library.
const ECHO_WORKER: &[u8] = include_bytes!(env!("ECHO_WORKER_WASM"));

/// The capabilities testing guest, linked against the base library.
const CAPABILITIES_APP: &[u8] = include_bytes!(env!("CAPABILITIES_APP_WASM"));

/// Reads the files the tests' host ships: the echo guest, linked and pure, its worker, the
/// capabilities testing guest and the base library, as be-tool-package stages them, a library
/// named by its identity.
fn shipped(path: &str) -> Result<Stored, String> {
    let bytes = match path {
        checks::ECHO => ECHO_APP,
        checks::PURE => ECHO,
        ENTRY => CAPABILITIES_APP,
        _ if path == be_sdk_worker_echo::ECHO.module() => ECHO_WORKER,
        _ if path == library_file_name(&be_wasm_dylink::identity(BASE_LIBRARY)) => BASE_LIBRARY,
        _ => return Err(format!("no file is shipped as {path}")),
    };
    Ok(Stored::Bytes(bytes.to_vec()))
}

/// What the tests' root holds: what its host ships, room for a few apps, and timers.
fn holds() -> Holds {
    let host = Host {
        shipped: Arc::new(shipped),
        platform: Arc::new(|_, _, _| None),
        recorder: None,
    };
    Holds {
        modules: Modules::Shipped,
        instances: 16,
        memory: 16 << 30,
        timers: true,
        extensions: Extensions::All,
        ..Holds::nothing(host)
    }
}

/// `holds`, on a host with the network `Loopback`.
fn networked() -> Holds {
    Holds {
        net: Some(Arc::new(Loopback)),
        ..holds()
    }
}

/// An instance of the capabilities testing guest granted `granted` and room for one of its own
/// below it (its `below`).
fn spawner(granted: Option<api::Grant>) -> guest::Instance {
    let sandbox = api::Grant::Sandbox(api::SandboxGrant {
        modules: vec![api::NamedModule {
            name: ENTRY.to_owned(),
            module: capabilities(),
        }],
        instances: 1,
        memory: 1 << 30,
    });
    guest::Instance::new(
        capabilities(),
        Config {
            grants: granted.into_iter().chain([sandbox]).collect(),
            ..app_config()
        },
    )
}

/// The echo guest, linked.
fn echo_app() -> Module {
    Module::Named(checks::ECHO.to_owned())
}

/// The capabilities testing guest.
fn capabilities() -> Module {
    Module::Named(ENTRY.to_owned())
}

/// The pure echo guest's config.
fn config() -> Config {
    Config {
        name: "echo".to_owned(),
        memory_limit: 16 << 20,
        grants: Vec::new(),
        between_passes: false,
        pure: Some([0; 32]),
    }
}

/// An app links its libraries into one memory, which the base library alone fills more of
/// than a module from bytes needs.
fn app_config() -> Config {
    Config {
        name: "echo app".to_owned(),
        memory_limit: 1 << 30,
        grants: Vec::new(),
        between_passes: false,
        pure: None,
    }
}

/// What a URL holds for `Loopback` to fail to open a socket to it.
const UNREACHABLE: &str = "unreachable";

/// What a URL holds for `Loopback` never to answer: a socket to it never opens, and a request to
/// it never answers, until dropped (`dropped`).
const SILENT: &str = "silent";

/// What a URL holds for `Loopback`'s socket to it to hear more at once, as it opens, than an
/// instance may leave untaken (`net::MAX_WAITING_HEARD`).
const FLOOD: &str = "flood";

/// How long each message is that a socket to `FLOOD` hears.
const FLOOD_BYTES: usize = 64 << 10;

/// How many of `FLOOD`'s messages a socket holds untaken: it hears one more than it takes and
/// holds.
fn flood_fits() -> usize {
    be_wasm_capabilities_api::net::MAX_WAITING_HEARD
        / (FLOOD_BYTES + be_wasm_capabilities_api::net::MESSAGE_WEIGHT)
}

/// The URLs of the requests to `SILENT` that were dropped, cancelled.
static DROPPED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Told as `DROPPED` grows.
static DROPS: std::sync::Condvar = std::sync::Condvar::new();

/// Waits until a request to `url` is dropped.
fn until_dropped(url: &str) {
    let seen = DROPPED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (_seen, waited) = DROPS
        .wait_timeout_while(seen, Duration::from_secs(60), |seen| {
            !seen.iter().any(|dropped| dropped == url)
        })
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    assert!(
        !waited.timed_out(),
        "the request to {url} was not cancelled"
    );
}

/// Whether a request to `url` was dropped.
fn dropped(url: &str) -> bool {
    DROPPED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .any(|dropped| dropped == url)
}

/// A request to `SILENT` on its way, which notes its URL once dropped.
struct Unanswered(String);

impl Drop for Unanswered {
    fn drop(&mut self) {
        DROPPED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(std::mem::take(&mut self.0));
        DROPS.notify_all();
    }
}

/// A socket that never opens, whose sends wait forever.
struct Shut;

impl Socket for Shut {
    fn send(&mut self, _: Vec<u8>, _: Box<dyn FnOnce(Result<(), String>) + Send>) {}
}

/// A network that answers on the host's side: a socket echoes each message after the value of
/// the header its handshake sent, and a request answers 200 with the header's value. A socket to
/// a URL holding `UNREACHABLE` does not open.
struct Loopback;

fn sent_header(headers: &[Header]) -> String {
    headers
        .iter()
        .find(|header| header.name == be_wasm_capabilities_testing::HEADER.0)
        .map_or_else(String::new, |header| header.value.clone())
}

struct Echoing {
    events: SocketEvents,
    header: String,
}

impl Socket for Echoing {
    fn send(&mut self, message: Vec<u8>, done: Box<dyn FnOnce(Result<(), String>) + Send>) {
        done(Ok(()));
        let echoed = [self.header.as_bytes(), b" ", &message].concat();
        (self.events)(SocketEvent::Message(echoed));
    }
}

impl Net for Loopback {
    fn connect(
        &self,
        url: String,
        headers: Vec<Header>,
        mut events: SocketEvents,
    ) -> Box<dyn Socket> {
        if url.contains(UNREACHABLE) {
            // As a real network says it: that it did not open, and nothing more.
            events(SocketEvent::Opened(Err(format!("{url} is unreachable"))));
            return Box::new(Echoing {
                events: Box::new(|_| {}),
                header: String::new(),
            });
        }
        if url.contains(SILENT) {
            return Box::new(Shut);
        }
        events(SocketEvent::Opened(Ok(())));
        if url.contains(FLOOD) {
            // The instance waits on its first already, which it takes as it arrives: the rest
            // are held, one more than fit.
            for _ in 0..flood_fits() + 2 {
                events(SocketEvent::Message(vec![0; FLOOD_BYTES]));
            }
        }
        Box::new(Echoing {
            events,
            header: sent_header(&headers),
        })
    }

    fn fetch(
        &self,
        request: Request,
        done: Box<dyn FnOnce(Result<Response, Failure>) + Send>,
    ) -> be_wasm_capabilities_api::host::Fetching {
        if request.url.contains(SILENT) {
            return Box::new(Unanswered(request.url));
        }
        // From another thread, as a real request answers.
        std::thread::spawn(move || {
            done(Ok(Response {
                url: request.url.clone(),
                status: 200,
                headers: Vec::new(),
                body: sent_header(&request.headers).into_bytes(),
            }))
        });
        Box::new(())
    }
}

/// A directory of its own for a test's files grants, emptied first.
fn files_root(test: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "be-wasm-sandbox-host-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("the test's directory is made");
    root
}

/// What the capabilities testing guest reports to each of `commands`, run one at a time.
async fn reports(instance: &guest::Instance, commands: &[&str]) -> Vec<String> {
    let mut reports = Vec::new();
    for command in commands {
        reports.push(report(instance, be_wasm_capabilities_testing::command(command)).await);
    }
    reports
}

/// What the capabilities testing guest reports to the command `frame`.
async fn report(instance: &guest::Instance, frame: Vec<u8>) -> String {
    reported(instance, frame).await.expect("the guest runs")
}

/// A guest run in process against a `Server`, as a host serves one.
struct Pump {
    executor: be_wasm_ops::guest::Executor,
    host: Connection,
    server: Server,
    woken: mpsc::Receiver<()>,
    to_guest: Vec<Vec<u8>>,
    /// Whether a call the guest made was answered as the server took it (`Server::call`).
    answered_in_call: bool,
    /// The rounds its instances step in, if it runs them in rounds (`paced`): waiting runs one.
    pacer: Option<Arc<dyn be_wasm_guest_host::thread::Pacer>>,
}

impl Pump {
    /// The root guest, which holds `holds()`.
    fn new() -> Self {
        Self::holding(holds())
    }

    fn holding(holds: Holds) -> Self {
        let (wake, woken) = mpsc::channel();
        Self {
            executor: be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
                unreachable!("a sandbox calls its guest nothing")
            })),
            host: Connection::new(Side::Host),
            server: Server::new(
                Arc::new(move || {
                    let _ = wake.send(());
                }),
                holds,
            ),
            woken,
            to_guest: Vec::new(),
            answered_in_call: false,
            pacer: None,
        }
    }

    /// Runs the instances it spawns in `pacer`'s rounds (be-sim), which it steps between: call
    /// it, and spawn, under `be_wasm_guest_host::thread::paced`.
    fn paced(mut self, pacer: Arc<dyn be_wasm_guest_host::thread::Pacer>) -> Self {
        self.pacer = Some(pacer);
        self
    }

    /// Runs `task` in the guest, passing frames both ways, until it finishes.
    fn run<T: 'static>(&mut self, task: impl Future<Output = T> + 'static) -> T {
        let done = Rc::new(RefCell::new(None));
        let finished = Rc::clone(&done);
        self.executor.enter(|| {
            be_wasm_ops::guest::spawn(async move {
                *finished.borrow_mut() = Some(task.await);
            });
        });
        loop {
            let moved = self.turn();
            if let Some(value) = done.borrow_mut().take() {
                return value;
            }
            if !moved {
                self.wait();
            }
        }
    }

    /// Passes frames both ways until `done` holds of the pump. A turn can settle what `done`
    /// reads without moving frames (it takes in a step's end the wake for which came before),
    /// so `done` is read again after each turn, before waiting for the next wake.
    fn until(&mut self, done: impl Fn(&Self) -> bool) {
        while !done(self) {
            let moved = self.turn();
            if !moved && !done(self) {
                self.wait();
            }
        }
    }

    /// Steps the guest with what the server answered, and serves what it sent. Whether frames
    /// moved either way.
    fn turn(&mut self) -> bool {
        let mut from_guest = Vec::new();
        self.executor
            .step(std::mem::take(&mut self.to_guest), &mut from_guest)
            .unwrap();
        for frame in &from_guest {
            self.host.receive(frame).unwrap();
        }
        while let Some(event) = self.host.next_event() {
            match event {
                Incoming::Started(started) => {
                    if let Some(call) = embed::Call::accept(&mut self.host, started) {
                        self.answered_in_call |= self.server.call(call, &mut self.host);
                    }
                }
                Incoming::Canceled { op } => {
                    self.server.canceled(op, &mut self.host);
                }
                _ => {}
            }
        }
        self.server.poll(&mut self.host);
        self.to_guest = self.host.take_outbound();
        !self.to_guest.is_empty() || !from_guest.is_empty()
    }

    fn wait(&self) {
        if let Some(pacer) = &self.pacer {
            match pacer.step_round() {
                Ok(true) => return,
                Ok(false) => panic!("nothing in the rounds can answer what the test waits on"),
                Err(why) => panic!("{why}"),
            }
        }
        self.woken
            .recv_timeout(Duration::from_secs(60))
            .expect("the sandbox answers in time");
    }
}

/// A server with nothing to wake for, to look at what it holds.
fn idle_server() -> Server {
    Server::new(Arc::new(|| {}), holds())
}

/// An instance stopped for `why`, holding `received` for the guest, and waiting for its guest's
/// `next` when `asked`.
fn stopped_served(received: Vec<Vec<u8>>, asked: bool) -> Served {
    Served {
        instance: Err("it stopped".to_owned()),
        name: "stopped".to_owned(),
        number: 0,
        memory: 0,
        pure: false,
        holds: Holds::nothing(holds().host),
        between_passes: false,
        sending: Vec::new(),
        received,
        next: asked.then(|| -> (OpId, Answer<Received>) {
            (
                1,
                Box::new(|_: &Received| (1, Outcome::Ok(Carried::default()))),
            )
        }),
        started: None,
        settling: Vec::new(),
        taking: Vec::new(),
    }
}
