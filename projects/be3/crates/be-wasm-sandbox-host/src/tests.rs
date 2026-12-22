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
use be_wasm_host::{Stored, library_file_name};
use be_wasm_ops::{Incoming, Side};
use be_wasm_sandbox_api::{
    embed, guest,
    sandbox::{Config, FromBytes, Source, StagedModule},
};

use super::*;

mod a_capability_call_under_its_spawners_op_is_answered;
mod a_compile_under_way_is_work_in_flight;
mod a_files_grant_names_one_directory_directly_under_the_hosts;
mod a_granted_app_plays_sound_on_its_hosts_output;
mod a_granted_instance_reaches_the_network_sleeps_and_keeps_files_without_its_spawner;
mod a_granted_instance_s_sleep_on_a_held_clock_ends_only_as_its_host_moves_the_clock;
mod a_granted_instance_sleeps_and_hears_an_in_memory_peer_alike_in_rounds;
mod a_guest_compiles_a_module_and_talks_to_an_instance_of_it;
mod a_guest_spawns_a_staged_app_by_its_id_and_talks_to_it;
mod a_module_from_bytes_is_granted_nothing;
mod a_next_asked_of_frames_already_sent_is_answered_in_the_call;
mod a_request_its_instance_drops_is_cancelled_on_the_host;
mod a_running_instance_is_granted_the_network_and_has_it_taken_back;
mod a_sandbox_taken_back_answers_the_compiles_under_way;
mod a_settled_waited_on_an_instance_the_guest_drops_is_canceled;
mod a_socket_that_does_not_open_ends_what_waits_on_it;
mod a_type_module_mid_step_keeps_the_instance_that_spawned_it_unsettled_until_it_goes;
mod a_worker_that_stops_fails_what_waits_for_it_and_the_next_call_starts_it_anew;
mod an_app_granted_no_timers_reads_its_hosts_clock;
mod an_app_s_workers_modules_and_compiles_share_its_bound;
mod an_app_spawns_a_module_it_compiled_but_not_another_apps;
mod an_app_speaks_an_interface_of_its_own_with_a_module_it_compiled;
mod an_extension_the_host_refuses_an_app_keeps_its_instance_from_starting;
mod an_instance_granted_the_sandbox_compiles_and_spawns_only_the_staged_modules_its_grant_names;
mod an_instance_granted_the_sandbox_may_not_grant_what_it_spawns_anything;
mod an_instance_is_refused_what_it_was_not_granted;
mod an_instance_of_an_app_no_staged_app_has_the_id_of_says_so;
mod an_instance_says_it_started_before_it_sends_anything_or_why_it_could_not;
mod an_instance_that_stopped_says_why;
mod an_instance_the_guest_drops_stops;
mod calls_of_a_worker_share_one_instance_and_are_each_answered;
mod frames_no_guest_asks_for_are_not_work_in_flight;
mod frames_sent_to_an_instance_still_starting_are_work_in_flight;
mod the_calls_an_instance_makes_of_its_host_are_numbered_apart;
mod the_watches_an_instance_and_its_spawner_keep_are_standing;
mod what_an_instance_serving_between_passes_sends_during_a_pass_waits_for_the_next;
mod what_waits_on_a_socket_is_bounded;

const ECHO: &[u8] = include_bytes!(env!("GUEST_ECHO_WASM"));

/// The pure guest that asks its spawner over an interface of the two's own.
const ASKING: &[u8] = include_bytes!(env!("GUEST_ASKING_WASM"));

/// The echo guest as a staged app, linked against the base library.
const ECHO_APP: &[u8] = include_bytes!(env!("GUEST_ECHO_APP_WASM"));

const BASE_LIBRARY: &[u8] = include_bytes!(env!("BASE_LIBRARY_WASM"));

/// The echo app's worker (projects/be3/crates/be-sdk-worker-echo), linked against the base library.
const ECHO_WORKER: &[u8] = include_bytes!(env!("ECHO_WORKER_WASM"));

const ECHO_ENTRY: &str = "echo.wasm";

/// The capabilities testing guest as a staged app, linked against the base library.
const CAPABILITIES_APP: &[u8] = include_bytes!(env!("CAPABILITIES_APP_WASM"));

/// Where the echo app's worker is staged, as be-tool-package stages it.
const ECHO_WORKER_PATH: &str = "workers/be3.echo/echo-worker.wasm";

/// Finds the one staged app, the echo app, with its module, its worker and the base library staged
/// as be-tool-package stages them: the library named by its identity.
fn staged(app_id: &str, module: &str) -> Result<Staged, String> {
    let library = library_file_name(&be_wasm_dylink::identity(BASE_LIBRARY));
    if app_id == be_wasm_capabilities_testing::APP_ID
        && module == be_wasm_capabilities_testing::ENTRY
    {
        return Ok(Staged::new(
            module.to_owned(),
            Arc::new(move |name| match name {
                be_wasm_capabilities_testing::ENTRY => Ok(Stored::Bytes(CAPABILITIES_APP.to_vec())),
                _ if name == library => Ok(Stored::Bytes(BASE_LIBRARY.to_vec())),
                _ => Err(format!("{name} is not staged")),
            }),
        ));
    }
    if app_id != be_wasm_guest_echo::APP_ID {
        return Err(format!("no staged app has the id {app_id}"));
    }
    let entry = match module {
        ECHO_ENTRY => ECHO_ENTRY,
        _ if module == be_sdk_worker_echo::ECHO.module() => ECHO_WORKER_PATH,
        _ => return Err(format!("{app_id} stages no module named {module:?}")),
    };
    Ok(Staged::new(
        entry.to_owned(),
        Arc::new(move |name| match name {
            ECHO_ENTRY => Ok(Stored::Bytes(ECHO_APP.to_vec())),
            ECHO_WORKER_PATH => Ok(Stored::Bytes(ECHO_WORKER.to_vec())),
            _ if name == library => Ok(Stored::Bytes(BASE_LIBRARY.to_vec())),
            _ => Err(format!("{name} is not staged")),
        }),
    ))
}

/// The echo app's own module, its entry point.
fn echo_app() -> Source {
    Source::App(StagedModule {
        app: be_wasm_guest_echo::APP_ID.to_owned(),
        module: ECHO_ENTRY.to_owned(),
    })
}

fn config() -> Config {
    Config {
        name: "echo".to_owned(),
        memory_limit: 16 << 20,
        grants: Vec::new(),
        between_passes: false,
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
    }
}

/// The capabilities testing guest's own module, its entry point.
fn capabilities_app() -> Source {
    Source::App(StagedModule {
        app: be_wasm_capabilities_testing::APP_ID.to_owned(),
        module: be_wasm_capabilities_testing::ENTRY.to_owned(),
    })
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
                status: 200,
                headers: Vec::new(),
                body: sent_header(&request.headers).into_bytes(),
            }))
        });
        Box::new(())
    }
}

/// The echo app's worker, as that app names it.
fn echo_worker() -> Source {
    Source::App(StagedModule {
        app: String::new(),
        module: be_sdk_worker_echo::ECHO.module().to_owned(),
    })
}

fn echo_workers() -> StagedModules {
    let worker = be_sdk_worker_echo::ECHO.module();
    let staged = staged(be_wasm_guest_echo::APP_ID, worker).expect("the worker is staged");
    Arc::new([(worker.to_owned(), staged)].into())
}

/// The pure echo guest, which stands in for the echo app's type module.
fn echo_types() -> StagedModules {
    let types = Staged::new(
        "echo-types.wasm".to_owned(),
        Arc::new(|_| Ok(Stored::Bytes(ECHO.to_vec()))),
    );
    Arc::new([(be_wasm_guest_echo::APP_ID.to_owned(), types)].into())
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
async fn reports(instance: &guest::sandbox::Instance, commands: &[&str]) -> Vec<String> {
    let mut reports = Vec::new();
    for command in commands {
        reports.push(report(instance, be_wasm_capabilities_testing::command(command)).await);
    }
    reports
}

/// What the capabilities testing guest reports to the command `frame`.
async fn report(instance: &guest::sandbox::Instance, frame: Vec<u8>) -> String {
    instance.send(vec![frame]).await.unwrap();
    let frames = instance.next().await.unwrap().expect("the guest runs");
    let [report] = &frames[..] else {
        panic!("the guest reported {frames:?} to one command");
    };
    String::from_utf8_lossy(report).into_owned()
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
    /// A guest served as the root guest is, which may spawn any staged app's modules.
    fn new() -> Self {
        Self::serving(|wake| Server::new(wake, Box::new(staged)))
    }

    /// A guest served as the root guest is, which may grant `capabilities`.
    fn granting(capabilities: Capabilities) -> Self {
        Self::serving(|wake| {
            let mut server = Server::new(wake, Box::new(staged));
            server.set_capabilities(capabilities);
            server
        })
    }

    /// A guest served as the echo app is, granted the sandbox for its worker.
    fn echo_app() -> Self {
        Self::serving(|wake| {
            Server::granted(
                wake,
                Spawnable {
                    workers: echo_workers(),
                    ..Spawnable::default()
                },
            )
        })
    }

    fn serving(server: impl FnOnce(Wake) -> Server) -> Self {
        let (wake, woken) = mpsc::channel();
        Self {
            executor: guest::executor(()),
            host: Connection::new(Side::Host),
            server: server(Arc::new(move || {
                let _ = wake.send(());
            })),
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
                    if let Some(call) = embed::sandbox::Call::accept(&mut self.host, started) {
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
    Server::new(Arc::new(|| {}), Box::new(staged))
}

/// An instance stopped for `why`, holding `received` for the guest, and waiting for its guest's
/// `next` when `asked`.
fn stopped_served(received: Vec<Vec<u8>>, asked: bool) -> Served {
    Served {
        instance: Err("it stopped".to_owned()),
        app: None,
        type_module: false,
        extensions: Default::default(),
        between_passes: false,
        received,
        next: asked.then(|| -> (OpId, Answer<Frames>) {
            (
                1,
                Box::new(|_: &Frames| (1, Outcome::Ok(Vec::new().into()))),
            )
        }),
        started: None,
        settling: Vec::new(),
    }
}
