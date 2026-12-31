//! re-relay: a relay between buck2 and the build server for a machine whose way out is an HTTPS proxy. buck2's remote
//! execution client dials its gRPC endpoints directly and never reads HTTPS_PROXY, so where the proxy is the only way
//! out, or the one that adds credentials, buck2 is pointed at this instead: it takes gRPC in over cleartext HTTP/2 on
//! localhost and sends every call on through the proxy (upstream.rs) over HTTP/2 inside a tunnel of a few long HTTP/1.1
//! requests to the server's tunnel end (tunnel.rs), for a proxy that handles few requests a second. A proxy that only speaks HTTP/1.1 drops gRPC's trailers, so a call that ends without them is given the status the
//! proxy left out: the one in its headers when it had nothing else to say, and OK when its body arrived whole.
//!
//! The relay answers what it can itself: FindMissingBlobs about blobs the server said it holds (cas.rs), and the action
//! results it preloads (results.rs). The bootstrap starts one per checkout (`ensure`), as `bootstrap re-relay serve`
//! run from a copy of itself, which outlives the command that started it.

pub mod body;
pub mod cas;
pub mod forward;
pub mod grpc;
pub mod results;
pub mod tunnel;
pub mod upstream;

use std::convert::Infallible;
use std::io::{BufRead as _, Read as _, Write as _};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use http::{HeaderMap, HeaderValue, Method, Request, Response};
use hyper::body::Incoming;
use hyper_util::rt::{TokioExecutor, TokioIo};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};

use crate::{Result, repository};
use body::RelayBody;
use cas::{CasCache, Clock};
use forward::{Relay, Timings};
use http_body::Frame;
use results::{ActionResults, GET_RESULT_PATH};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use upstream::{Outer, Tunneled, Upstream};

/// Where re-relay writes its log.
pub const RELAY_LOG: &str = "target/re-relay.log";
/// What `ensure` asks a running relay: its version, and to quit.
const CONTROL_PATH: &str = "/__be3-re-relay";

/// How long the calls under way in a relay that was replaced have to finish: an action's own, which a build waits for.
const FINISH_WITHIN: Duration = Duration::from_secs(60 * 60);

/// How long the relay being replaced has to give up its address.
const GIVE_UP_WITHIN: Duration = Duration::from_secs(5);
/// What it says once it has.
const GIVEN_UP: &str = "given up";

/// A line in re-relay's log: `re-relay: TIME what`. One that cannot be written, as on a full disk, is lost, where
/// `eprintln!` would panic.
pub fn log(line: &str) {
    let line = format!("re-relay: {} {line}\n", rfc3339(SystemTime::now()));
    let _ = std::io::stderr().write_all(line.as_bytes());
}

/// A time as UTC, to the second: 2026-12-10T22:02:30Z.
pub fn rfc3339(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Howard Hinnant's days-to-civil.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

/// The Authorization header buck2 sends, which a tunnel's own requests carry too, and so do the relay's own calls;
/// until buck2's first call, the one the bootstrap gave it, if any.
#[derive(Default)]
pub struct Authorization(Mutex<Option<String>>);

impl Authorization {
    pub fn new(given: Option<String>) -> Arc<Self> {
        Arc::new(Self(Mutex::new(given.filter(|given| !given.is_empty()))))
    }

    pub fn get(&self) -> Option<String> {
        self.0.lock().unwrap().clone()
    }

    pub fn set(&self, value: String) {
        *self.0.lock().unwrap() = Some(value);
    }
}

/// The POSIX `cksum` of `data`: the relay's port is named by it.
pub fn cksum(data: &[u8]) -> u32 {
    let mut crc: u32 = 0;
    let mut feed = |byte: u8| {
        crc ^= u32::from(byte) << 24;
        for _ in 0..8 {
            crc = if crc & 0x8000_0000 != 0 {
                (crc << 1) ^ 0x04C1_1DB7
            } else {
                crc << 1
            };
        }
    };
    for &byte in data {
        feed(byte);
    }
    let mut length = data.len() as u64;
    while length != 0 {
        feed((length & 0xff) as u8);
        length >>= 8;
    }
    !crc
}

const USAGE: &str = "usage: bootstrap re-relay serve --listen ADDR --upstream HOST";

pub fn main(arguments: Vec<String>) -> Result<ExitCode> {
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let ["serve", "--listen", listen, "--upstream", upstream] = arguments[..] else {
        return Err(USAGE.to_owned());
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    runtime.block_on(serve(listen, upstream))
}

/// What the relay serving buck2 holds.
struct Served {
    relay: Relay,
    authorization: Arc<Authorization>,
    timings: Arc<Timings>,
    version: String,
    stage: watch::Sender<Stage>,
}

/// How far a relay that is asked to quit has got.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Serving,
    /// It is to give up its address.
    Asked,
    /// Its address is free. It still takes the calls of the connections it has, which could not yet be made elsewhere.
    GivenUp,
    /// The relay that replaces it serves, or is gone: what is under way finishes.
    Replaced,
}

impl Served {
    fn new(
        upstream: Arc<dyn Upstream>,
        authorization: Arc<Authorization>,
        version: String,
    ) -> Arc<Self> {
        let cas = CasCache::new(Arc::new(Clock::default()));
        let results = ActionResults::new(Arc::clone(&cas));
        let forgetting = Arc::clone(&results);
        *cas.on_forget.lock().unwrap() = Some(Box::new(move |keys| forgetting.forget_naming(keys)));
        Arc::new(Self {
            relay: Relay {
                upstream,
                cas,
                results,
            },
            authorization,
            timings: Arc::default(),
            version,
            stage: watch::Sender::new(Stage::Serving),
        })
    }

    /// The headers of a call of the relay's own, such as a preload.
    fn own_headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            http::header::CONTENT_TYPE,
            HeaderValue::from_static("application/grpc"),
        );
        headers.insert(http::header::TE, HeaderValue::from_static("trailers"));
        if let Some(authorization) = self.authorization.get()
            && let Ok(value) = HeaderValue::from_str(&authorization)
        {
            headers.insert(http::header::AUTHORIZATION, value);
        }
        headers
    }

    fn maybe_preload(&self) {
        self.relay.results.maybe_preload(
            &self.relay.upstream,
            self.own_headers(),
            self.authorization.get().is_some(),
        );
    }

    fn reach(&self, stage: Stage) {
        self.stage
            .send_modify(|reached| *reached = stage.max(*reached));
    }

    async fn handle(
        self: Arc<Self>,
        request: Request<Incoming>,
    ) -> std::result::Result<Response<RelayBody>, Infallible> {
        let path = request.uri().path().to_owned();
        if path == CONTROL_PATH && request.method() == Method::GET {
            return Ok(Response::new(RelayBody::data(
                format!("be3-re-relay {}", self.version).into(),
            )));
        }
        if path == format!("{CONTROL_PATH}/quit") && request.method() == Method::POST {
            let (sender, body) = RelayBody::channel(1);
            tokio::spawn(async move {
                let mut stage = self.stage.subscribe();
                self.reach(Stage::Asked);
                let _ = stage.wait_for(|stage| *stage >= Stage::GivenUp).await;
                let _ = sender.send(Frame::data(GIVEN_UP.into())).await;
                // Whoever asked hangs up once it serves the address.
                sender.closed().await;
                self.reach(Stage::Replaced);
            });
            return Ok(Response::new(body));
        }
        if let Some(authorization) = request
            .headers()
            .get(http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .filter(|value| !value.is_empty())
        {
            self.authorization.set(authorization.to_owned());
        }
        if path == GET_RESULT_PATH {
            self.maybe_preload();
        }
        let (parts, body) = request.into_parts();
        let start = Instant::now();
        let (answer, how) = self
            .relay
            .relay(&path, &parts.headers, body::read_body(body))
            .await;
        self.timings.add(&path, how, start.elapsed());
        Ok(answer)
    }
}

async fn serve(listen: &str, upstream: &str) -> Result<ExitCode> {
    allow_open_files();
    // Held while this runs: `clear_old` leaves the directory be.
    let _running = std::env::current_exe()
        .and_then(|executable| std::fs::File::create(executable.with_file_name(RUNNING)))
        .and_then(|running| running.lock_shared().map(|()| running))
        .map_err(|error| format!("could not mark the relay as running: {error}"))?;
    let authorization = Authorization::new(std::env::var("BE3_RELAY_AUTHORIZATION").ok());
    let tunneled = Tunneled::new(
        Outer::https(upstream)?,
        upstream,
        Arc::clone(&authorization),
        tunnel::Times::default(),
    );
    let version = format!("{}-{}", executable()?, environment(upstream));
    let served = Served::new(tunneled, authorization, version);
    served.maybe_preload();
    tokio::spawn(Arc::clone(&served.timings).report());
    // Last of all, so that a relay it replaces has served until this one can.
    let listener = take_address(listen)
        .await
        .map_err(|error| format!("listening on {listen}: {error}"))?;

    println!("ready");
    let _ = std::io::stdout().flush();
    served.accept(listener).await;
    Ok(ExitCode::SUCCESS)
}

/// Listens on `address`, once the relay that does now, if any, has given it up for this one.
async fn take_address(address: &str) -> std::io::Result<TcpListener> {
    if let Ok(listener) = TcpListener::bind(address).await {
        return Ok(listener);
    }
    let asked = Instant::now();
    // Held until this one listens: the other then sends its connections here.
    let _quitting = ask_to_quit(address).await;
    loop {
        match TcpListener::bind(address).await {
            Err(_) if asked.elapsed() < GIVE_UP_WITHIN => {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            bound => return bound,
        }
    }
}

/// Asks the relay on `address` to give it up, and waits until it says so or, being an older one, hangs up.
async fn ask_to_quit(address: &str) -> Option<tokio::net::TcpStream> {
    let asked = async {
        let mut relay = tokio::net::TcpStream::connect(address).await?;
        relay
            .write_all(control_request("POST", &format!("{CONTROL_PATH}/quit"), address).as_bytes())
            .await?;
        let mut answer = Vec::new();
        while !String::from_utf8_lossy(&answer).contains(GIVEN_UP)
            && relay.read_buf(&mut answer).await? > 0
        {}
        Ok::<_, std::io::Error>(relay)
    };
    tokio::time::timeout(GIVE_UP_WITHIN, asked).await.ok()?.ok()
}

impl Served {
    /// Serves `listener` until asked to quit; then gives up the address at once, for the relay that replaces this one.
    /// Once that one serves, each connection is told to make its next call elsewhere. Returns when the calls under way
    /// have finished, or `FINISH_WITHIN` has passed.
    async fn accept(self: Arc<Self>, listener: TcpListener) {
        let mut stage = self.stage.subscribe();
        // Each connection holds the sender: the receiver ends with the last of them.
        let (open, mut finished) = mpsc::channel::<Infallible>(1);
        loop {
            let accepted = tokio::select! {
                accepted = listener.accept() => accepted,
                _ = stage.wait_for(|stage| *stage >= Stage::Asked) => break,
            };
            match accepted {
                Ok((stream, _)) => {
                    let connection = Arc::clone(&self).connection(stream);
                    let open = open.clone();
                    tokio::spawn(async move {
                        connection.await;
                        drop(open);
                    });
                }
                Err(error) => {
                    // Out of open files, most likely, which passes.
                    log(&format!("accepting a connection: {error}"));
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
        }
        drop(listener);
        drop(open);
        self.reach(Stage::GivenUp);
        if tokio::time::timeout(FINISH_WITHIN, finished.recv())
            .await
            .is_err()
        {
            log("replaced, and gave up on the calls still under way");
        }
    }

    async fn connection(self: Arc<Self>, stream: tokio::net::TcpStream) {
        let _ = stream.set_nodelay(true);
        let mut stage = self.stage.subscribe();
        let service = hyper::service::service_fn(move |request| Arc::clone(&self).handle(request));
        let mut builder = hyper_util::server::conn::auto::Builder::new(TokioExecutor::new());
        builder
            .http2()
            .max_concurrent_streams(4096)
            .initial_stream_window_size(8 << 20)
            .initial_connection_window_size(16 << 20);
        let connection = builder.serve_connection(TokioIo::new(stream), service);
        tokio::pin!(connection);
        tokio::select! {
            _ = &mut connection => return,
            _ = stage.wait_for(|stage| *stage >= Stage::Replaced) => {
                connection.as_mut().graceful_shutdown();
            }
        }
        let _ = connection.await;
    }
}

/// Raises this process's limit on open files, which each upload under way takes one of and a shell may set to 256.
fn allow_open_files() {
    #[cfg(unix)]
    {
        use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
        /// macOS refuses to raise it further.
        const OPEN_FILES: u64 = 10_240;
        let limit = getrlimit(Resource::Nofile);
        let wanted = limit
            .maximum
            .map_or(OPEN_FILES, |most| most.min(OPEN_FILES));
        if limit.current.is_some_and(|current| current < wanted) {
            let raised = Rlimit {
                current: Some(wanted),
                maximum: limit.maximum,
            };
            if let Err(error) = setrlimit(Resource::Nofile, raised) {
                log(&format!("could not allow {wanted} open files: {error}"));
            }
        }
    }
}

/// The start of a hash of this executable: a bootstrap that differs in anything, such as a dependency, is another
/// relay's.
fn executable() -> Result<String> {
    let hash = std::env::current_exe()
        .and_then(std::fs::File::open)
        .and_then(be_lib_sha256::sha256_read)
        .map_err(|error| format!("could not read this program: {error}"))?;
    Ok(hash.0[..16].to_owned())
}

/// What a relay to `upstream` takes from its environment, as a hash that shows none of it. With `executable` it is the
/// relay's version: one keeps what it started with, so another proxy needs another relay.
fn environment(upstream: &str) -> String {
    format!("{}-{upstream}", hash_of(&upstream::environment()))
}

fn hash_of(values: &[String]) -> String {
    be_lib_sha256::sha256(values.join("\0").as_bytes())[..16].to_owned()
}

/// The file beside a relay that it keeps locked while it runs.
const RUNNING: &str = "running";

/// A copy of this bootstrap, whose hash is `executable`, in `tools` to run the relay from, so that it can be replaced while the relay runs (as a
/// cargo build does on Windows, which cannot replace a running executable).
fn installed(tools: &Path, executable: &str) -> Result<PathBuf> {
    let suffix = if cfg!(windows) { ".exe" } else { "" };
    let directory = tools.join(format!("re-relay-{executable}"));
    let relay = directory.join(format!("re-relay{suffix}"));
    if !relay.is_file() {
        std::fs::create_dir_all(&directory)
            .map_err(|error| format!("could not create {}: {error}", directory.display()))?;
        let partial = crate::partial_path(&relay);
        std::env::current_exe()
            .and_then(|executable| std::fs::copy(executable, &partial))
            .map_err(|error| format!("could not write {}: {error}", partial.display()))?;
        std::fs::rename(&partial, &relay)
            .map_err(|error| format!("could not write {}: {error}", relay.display()))?;
    }
    clear_old(tools, &directory);
    Ok(relay)
}

/// Deletes the copies of relays in `tools` but `kept` that no relay runs from.
fn clear_old(tools: &Path, kept: &Path) {
    for copy in std::fs::read_dir(tools).into_iter().flatten().flatten() {
        let path = copy.path();
        if path == kept || !copy.file_name().to_string_lossy().starts_with("re-relay-") {
            continue;
        }
        let running = std::fs::File::open(path.join(RUNNING));
        if running.is_ok_and(|running| running.try_lock().is_err()) {
            continue;
        }
        let _ = std::fs::remove_dir_all(path);
    }
}

fn control_request(method: &str, path: &str, address: &str) -> String {
    format!(
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )
}

/// What the relay on `listen` answers when asked its version: a status and body, or `None` when nothing answers there.
fn ask_version(listen: &str) -> Option<(u16, String)> {
    let address = listen.parse().ok()?;
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(5)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    stream
        .write_all(control_request("GET", CONTROL_PATH, listen).as_bytes())
        .ok()?;
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).ok()?;
    let answer = String::from_utf8_lossy(&answer);
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
    let status = head.split_whitespace().nth(1)?.parse().ok()?;
    Some((status, body.to_owned()))
}

/// Starts, or finds running, the relay to `upstream`, which carries all of buck2's calls (its executions and its
/// storage) through the upstream's tunnel, and returns its local address. The relay preloads the server's action
/// results as it starts (results.rs), with `header` (`Authorization:Bearer TOKEN`, or empty where the proxy adds it),
/// since buck2 sends its own only with its first call. One relay carries both, so that an Execute the server refuses
/// for a missing blob makes it forget the blob in the cache it answers FindMissingBlobs from.
pub fn ensure(upstream: &str, header: &str) -> Result<String> {
    let tools = repository().join("target/tools");
    // One command at a time: two would each find no relay, and only one of the two they start can have the address.
    let _starting = std::fs::create_dir_all(&tools)
        .and_then(|()| std::fs::File::create(tools.join("re-relay.lock")))
        .and_then(|starting| {
            if starting.try_lock().is_err() {
                eprintln!("Waiting for another command to start the relay to the build server...");
                starting.lock()?;
            }
            Ok(starting)
        })
        .map_err(|error| format!("could not lock {}: {error}", tools.display()))?;
    let (executable, environment) = (executable()?, environment(upstream));
    let path = repository().to_string_lossy().into_owned();
    let listen = format!("127.0.0.1:{}", 20000 + cksum(path.as_bytes()) % 2000 * 2);
    if let Some((status, body)) = ask_version(&listen) {
        let Some(running) = body.strip_prefix("be3-re-relay ").filter(|_| status == 200) else {
            return Err(format!(
                "{listen} is taken by something other than the relay"
            ));
        };
        // A release that only builds the bootstrap to run in its place (source.rs) leaves that one's relay be: they
        // would replace each other's with every command.
        let building = std::env::var("BE3_BOOTSTRAP").is_ok_and(|from| from == "source");
        if running
            .split_once('-')
            .is_some_and(|(its, its_environment)| {
                its_environment == environment && (building || its == executable)
            })
        {
            return Ok(listen);
        }
        // The one started now replaces it (`take_address`).
    }

    let relay = installed(&tools, &executable)?;
    let log = repository().join(RELAY_LOG);
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
        .map_err(|error| format!("could not open {}: {error}", log.display()))?;
    let mut command = Command::new(&relay);
    command
        .args([
            "re-relay",
            "serve",
            "--listen",
            &listen,
            "--upstream",
            upstream,
        ])
        .env(
            "BE3_RELAY_AUTHORIZATION",
            header.strip_prefix("Authorization:").unwrap_or_default(),
        )
        // This is the bootstrap to run, not one built from source.
        .env_remove("BE3_BOOTSTRAP")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(log);
    detach(&mut command);
    let mut child = command
        .spawn()
        .map_err(|error| format!("could not start {}: {error}", relay.display()))?;
    let mut line = String::new();
    if let Some(stdout) = child.stdout.take() {
        let _ = std::io::BufReader::new(stdout).read_line(&mut line);
    }
    if line.trim() != "ready" {
        return Err(format!(
            "could not start the relay to {upstream} on {listen}; {RELAY_LOG} says why"
        ));
    }
    Ok(listen)
}

/// The relay outlives the command that started it, so it leaves that terminal's process group: a Ctrl-C there is
/// meant for buck2, not for it.
fn detach(command: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        command.creation_flags(CREATE_NEW_PROCESS_GROUP);
    }
}

#[cfg(test)]
mod tests;
