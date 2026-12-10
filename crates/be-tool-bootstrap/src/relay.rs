//! re-relay: a relay between buck2 and the build server for a machine whose way out is an HTTPS proxy. buck2's remote
//! execution client dials its gRPC endpoints directly and never reads HTTPS_PROXY, so where the proxy is the only way
//! out, or the one that adds credentials, buck2 is pointed at this instead: it takes gRPC in over cleartext HTTP/2 on
//! localhost and sends each call on through the proxy (upstream.rs), or every call over HTTP/2 inside a tunnel of a
//! few long HTTP/1.1 requests to the server's tunnel end (tunnel.rs), for a proxy that handles few requests a second.
//! A proxy that only speaks HTTP/1.1 drops gRPC's trailers, so a call that ends without them is given the status the
//! proxy left out: the one in its headers when it had nothing else to say, and OK when its body arrived whole.
//!
//! The relay answers what it can itself: FindMissingBlobs about blobs the server said it holds (cas.rs), and the action
//! results it preloads (results.rs). The bootstrap starts one per checkout (`ensure`), as `bootstrap re-relay serve`
//! run from a copy of itself, which outlives the command that started it; `bootstrap re-relay tunnel-probe` times the
//! way to a tunnel end (probe.rs).

pub mod body;
pub mod cas;
pub mod forward;
pub mod grpc;
mod probe;
pub mod results;
pub mod tunnel;
pub mod upstream;

use std::convert::Infallible;
use std::io::{BufRead as _, Read as _, Write as _};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use http::{HeaderMap, HeaderValue, Method, Request, Response};
use http_body_util::BodyExt as _;
use hyper::body::Incoming;
use hyper_util::rt::{TokioExecutor, TokioIo};
use tokio::net::TcpListener;
use tokio::sync::watch;

use crate::{Result, repository};
use body::RelayBody;
use cas::{CasCache, Clock};
use forward::{Relay, Timings, grpc_error};
use results::{ActionResults, GET_RESULT_PATH};
use upstream::{Outer, Plain, Tunneled, Upstream};

/// Where re-relay writes its log.
pub const RELAY_LOG: &str = "target/re-relay.log";
/// What `ensure` asks a running relay: its version, and to quit.
const CONTROL_PATH: &str = "/__be3-re-relay";

/// A line in re-relay's log: `re-relay: TIME what`.
pub fn log(line: &str) {
    eprintln!("re-relay: {} {line}", rfc3339(SystemTime::now()));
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

/// The POSIX `cksum` of `data`: the relay's port and version are named by it.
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

const USAGE: &str = "usage: bootstrap re-relay serve --listen ADDR --upstream HOST [--version V] [--connections N] \
                     [--tunnel] [--preload] | tunnel-probe --upstream HOST";

pub fn main(arguments: Vec<String>) -> Result<ExitCode> {
    let mut arguments = arguments.into_iter();
    let command = arguments.next().unwrap_or_default();
    let mut options = Options::default();
    while let Some(argument) = arguments.next() {
        let mut value = || arguments.next().ok_or(format!("{argument} needs a value"));
        match argument.as_str() {
            "--listen" => options.listen = value()?,
            "--upstream" => options.upstream = value()?,
            "--version" => options.version = value()?,
            "--connections" => {
                options.connections = value()?
                    .parse()
                    .map_err(|_| "--connections needs a number".to_owned())?;
            }
            "--tunnel" => options.tunnel = true,
            "--preload" => options.preload = true,
            _ => return Err(USAGE.to_owned()),
        }
    }
    if options.upstream.is_empty() {
        return Err(USAGE.to_owned());
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    match command.as_str() {
        "serve" => runtime.block_on(serve(options)),
        "tunnel-probe" => runtime.block_on(probe::probe(&options.upstream)),
        _ => Err(USAGE.to_owned()),
    }
}

#[derive(Default)]
struct Options {
    listen: String,
    upstream: String,
    version: String,
    connections: usize,
    tunnel: bool,
    preload: bool,
}

/// What the relay serving buck2 holds.
struct Served {
    relay: Relay,
    authorization: Arc<Authorization>,
    timings: Arc<Timings>,
    version: String,
    preload: bool,
    quit: watch::Sender<bool>,
}

impl Served {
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
        if self.preload {
            self.relay.results.maybe_preload(
                &self.relay.upstream,
                self.own_headers(),
                self.authorization.get().is_some(),
            );
        }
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
            let _ = self.quit.send(true);
            return Ok(Response::new(RelayBody::empty()));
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
        let body = match body.collect().await {
            Ok(body) => body.to_bytes(),
            Err(error) => {
                return Ok(grpc_error(
                    grpc::CODE_UNAVAILABLE,
                    &format!("re-relay: reading the request: {error}"),
                ));
            }
        };
        let start = Instant::now();
        let (answer, how) = self.relay.relay(&path, &parts.headers, body).await;
        self.timings.add(&path, how, start.elapsed());
        Ok(answer)
    }
}

async fn serve(options: Options) -> Result<ExitCode> {
    let authorization = Authorization::new(std::env::var("BE3_RELAY_AUTHORIZATION").ok());
    let connections = options.connections.max(1);
    let upstream: Arc<dyn Upstream> = if options.tunnel {
        Tunneled::new(
            Outer::https(&options.upstream, 64)?,
            &options.upstream,
            Arc::clone(&authorization),
            tunnel::Times::default(),
        )
    } else {
        Arc::new(Plain {
            outer: Outer::https(&options.upstream, connections)?,
        })
    };
    let listener = TcpListener::bind(&options.listen)
        .await
        .map_err(|error| format!("listening on {}: {error}", options.listen))?;
    let clock = Arc::new(Clock::default());
    let cas = CasCache::new(clock);
    let results = ActionResults::new(Arc::clone(&cas));
    let forgetting = Arc::clone(&results);
    *cas.on_forget.lock().unwrap() = Some(Box::new(move |keys| forgetting.forget_naming(keys)));
    let (quit, mut quitting) = watch::channel(false);
    let served = Arc::new(Served {
        relay: Relay {
            upstream,
            cas,
            results,
        },
        authorization,
        timings: Arc::new(Timings::default()),
        version: options.version,
        preload: options.preload,
        quit,
    });
    served.maybe_preload();
    tokio::spawn(Arc::clone(&served.timings).report());

    println!("ready");
    let _ = std::io::stdout().flush();
    loop {
        let accepted = tokio::select! {
            accepted = listener.accept() => accepted,
            _ = quitting.changed() => break,
        };
        let Ok((stream, _)) = accepted else {
            continue;
        };
        let _ = stream.set_nodelay(true);
        let served = Arc::clone(&served);
        tokio::spawn(async move {
            let service =
                hyper::service::service_fn(move |request| Arc::clone(&served).handle(request));
            let mut builder = hyper_util::server::conn::auto::Builder::new(TokioExecutor::new());
            builder
                .http2()
                .max_concurrent_streams(4096)
                .initial_stream_window_size(8 << 20)
                .initial_connection_window_size(16 << 20);
            let _ = builder
                .serve_connection(TokioIo::new(stream), service)
                .await;
        });
    }
    // Asked to quit: the address is free once the listener goes, and what is under way has a moment to answer.
    drop(listener);
    tokio::time::sleep(Duration::from_millis(200)).await;
    Ok(ExitCode::SUCCESS)
}

/// A copy of this bootstrap to run the relay from, so that it can be replaced while the relay runs (as a cargo build
/// does on Windows, which cannot replace a running executable), and its version.
fn installed() -> Result<(PathBuf, u32)> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let metadata = std::fs::metadata(&executable)
        .map_err(|error| format!("{}: {error}", executable.display()))?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_nanos());
    let version =
        cksum(format!("{}:{}:{modified}", executable.display(), metadata.len()).as_bytes());
    let suffix = if cfg!(windows) { ".exe" } else { "" };
    let relay = repository().join(format!("target/tools/re-relay-{version}/re-relay{suffix}"));
    if !relay.is_file() {
        let directory = relay.parent().unwrap_or(repository());
        std::fs::create_dir_all(directory)
            .map_err(|error| format!("could not create {}: {error}", directory.display()))?;
        let partial = crate::partial_path(&relay);
        std::fs::copy(&executable, &partial)
            .map_err(|error| format!("could not write {}: {error}", partial.display()))?;
        std::fs::rename(&partial, &relay)
            .map_err(|error| format!("could not write {}: {error}", relay.display()))?;
    }
    Ok((relay, version))
}

/// One HTTP/1.1 request to the relay on `listen`: its status and body, or `None` when nothing answers there.
fn control(listen: &str, method: &str, path: &str) -> Option<(u16, String)> {
    let address = listen.parse().ok()?;
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(5)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {listen}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).ok()?;
    let answer = String::from_utf8_lossy(&answer);
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
    let status = head.split_whitespace().nth(1)?.parse().ok()?;
    Some((status, body.to_owned()))
}

/// Starts, or finds running, the relay to `upstream`, which carries all of buck2's calls (its executions and its
/// storage), and returns its local address. `tunnel` sends every call through the upstream's tunnel. The relay
/// preloads the server's action results as it starts (results.rs), with `header` (`Authorization:Bearer TOKEN`, or
/// empty where the proxy adds it), since buck2 sends its own only with its first call. One relay carries both, so that
/// an Execute the server refuses for a missing blob makes it forget the blob in the cache it answers FindMissingBlobs
/// from.
pub fn ensure(upstream: &str, tunnel: bool, header: &str) -> Result<String> {
    let (relay, version) = installed()?;
    let path = repository().to_string_lossy().into_owned();
    let listen = format!("127.0.0.1:{}", 20000 + cksum(path.as_bytes()) % 2000 * 2);
    let version = format!("{version}-{upstream}-{tunnel}");
    if let Some((status, body)) = control(&listen, "GET", CONTROL_PATH) {
        let Some(running) = body.strip_prefix("be3-re-relay ").filter(|_| status == 200) else {
            return Err(format!(
                "{listen} is taken by something other than the relay"
            ));
        };
        if running == version {
            return Ok(listen);
        }
        control(&listen, "POST", &format!("{CONTROL_PATH}/quit"));
        // It lets go of the address as it quits.
        let asked = Instant::now();
        while control(&listen, "GET", CONTROL_PATH).is_some()
            && asked.elapsed() < Duration::from_secs(5)
        {
            std::thread::sleep(Duration::from_millis(50));
        }
    }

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
        .args(["--version", &version, "--connections", "128", "--preload"])
        .args(tunnel.then_some("--tunnel"))
        .env(
            "BE3_RELAY_AUTHORIZATION",
            header.strip_prefix("Authorization:").unwrap_or_default(),
        )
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
