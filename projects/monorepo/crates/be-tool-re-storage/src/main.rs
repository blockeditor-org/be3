use std::{env, path::PathBuf, process::ExitCode, sync::Arc, time::Duration};

use be_tool_re_storage::{
    metrics, server,
    store::{Config, Store, SystemClock},
    tunnel::Tunnel,
};
use tokio::net::TcpListener;

const USAGE: &str = "\
Usage:
  re-storage --dir DIR [--listen ADDR] [--scheduler URL] [--metrics ADDR]
             [--max-gb N] [--keep-versions N] [--window-minutes N]
             [--stable-path PATH]...
  re-storage tunnel --listen ADDR --upstream ADDR

  --dir DIR           Where the blobs, the action results and the index are kept
  --listen ADDR       The remote execution API's address (default: 127.0.0.1:50052)
  --scheduler URL     Buildbarn's scheduler, which Execute and WaitExecution are
                      passed to (such as http://127.0.0.1:8982); without it this
                      server runs no actions
  --metrics ADDR      Where Prometheus scrapes the metrics (default: 127.0.0.1:9980)
  --max-gb N          Evict once the blobs fill more than N GB on disk, where
                      the larger ones are compressed (default: 450)
  --keep-versions N   How many of each output's newest versions are kept with
                      what nothing replaces (default: 1)
  --window-minutes N  Keep every blob a client was told is held for N minutes,
                      unless nothing older is left; past buck2's cas_ttl_secs
                      (.buckconfig) with room for the relay (default: 90)
  --stable-path PATH  Outputs whose paths have PATH in them, as a whole part
                      such as third-party/, seldom change, so they are evicted
                      last of all; each use adds one (default: third-party/ and
                      projects/monorepo/buck/tools/)

The build server's storage (projects/monorepo/guides/build_server.md): the CAS, the action cache,
ByteStream and Capabilities, evicting replaced outputs first.
`re-storage tunnel` is the server end of re-relay's tunnel (src/tunnel.rs), behind
Caddy: --listen is where Caddy sends it, and --upstream the remote execution API it
joins each session to.

RUST_LOG sets what is logged (default: info).";

/// The build server's disk has 40 million inodes and its index is in memory, while builds leave some 2 million small
/// blobs a day.
const MAX_BLOBS: usize = 12_000_000;

struct Options {
    config: Config,
    listen: String,
    scheduler: Option<String>,
    metrics: String,
}

fn parse() -> Result<Options, String> {
    let mut dir = None;
    let mut listen = "127.0.0.1:50052".to_owned();
    let mut scheduler = None;
    let mut metrics = "127.0.0.1:9980".to_owned();
    let mut max_gb = 450u64;
    let mut keep_versions = 1usize;
    let mut window_minutes = 90u64;
    let mut stable_paths = Vec::new();
    let mut arguments = env::args().skip(1);
    while let Some(argument) = arguments.next() {
        let mut value = || arguments.next().ok_or(format!("{argument} needs a value"));
        let number = |value: String| {
            value
                .parse()
                .map_err(|_| format!("{argument} needs a number"))
        };
        match argument.as_str() {
            "--dir" => dir = Some(PathBuf::from(value()?)),
            "--listen" => listen = value()?,
            "--scheduler" => scheduler = Some(value()?),
            "--metrics" => metrics = value()?,
            "--max-gb" => max_gb = number(value()?)?,
            "--keep-versions" => keep_versions = number(value()?)? as usize,
            "--window-minutes" => window_minutes = number(value()?)?,
            "--stable-path" => stable_paths.push(value()?),
            "--help" | "-h" => return Err(String::new()),
            _ => return Err(format!("unknown argument {argument}")),
        }
    }
    Ok(Options {
        config: Config {
            dir: dir.ok_or("--dir is needed")?,
            max_bytes: max_gb * 1_000_000_000,
            max_blobs: MAX_BLOBS,
            keep_versions,
            window: window_minutes * 60,
            stable_paths: if stable_paths.is_empty() {
                vec![
                    "third-party/".to_owned(),
                    "projects/monorepo/buck/tools/".to_owned(),
                ]
            } else {
                stable_paths
            },
        },
        listen,
        scheduler,
        metrics,
    })
}

/// `re-storage tunnel`'s addresses: where it listens and the remote execution API it joins sessions to.
fn parse_tunnel(arguments: impl Iterator<Item = String>) -> Result<(String, String), String> {
    let (mut listen, mut upstream) = (None, None);
    let mut arguments = arguments;
    while let Some(argument) = arguments.next() {
        let mut value = || arguments.next().ok_or(format!("{argument} needs a value"));
        match argument.as_str() {
            "--listen" => listen = Some(value()?),
            "--upstream" => upstream = Some(value()?),
            "--help" | "-h" => return Err(String::new()),
            _ => return Err(format!("unknown argument {argument}")),
        }
    }
    Ok((
        listen.ok_or("--listen is needed")?,
        upstream.ok_or("--upstream is needed")?,
    ))
}

async fn tunnel(arguments: impl Iterator<Item = String>) -> ExitCode {
    let (listen, upstream) = match parse_tunnel(arguments) {
        Ok(addresses) => addresses,
        Err(error) => {
            if !error.is_empty() {
                eprintln!("{error}\n");
            }
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let listener = match TcpListener::bind(&listen).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("could not listen: {error}");
            return ExitCode::FAILURE;
        }
    };
    tracing::info!("tunnelling {listen} to {upstream}");
    let tunnel = Tunnel::new(&upstream, Duration::from_secs(240));
    tokio::select! {
        () = tunnel.serve(listener) => {}
        _ = tokio::signal::ctrl_c() => {}
        _ = terminated() => {}
    }
    ExitCode::SUCCESS
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    if env::args().nth(1).as_deref() == Some("tunnel") {
        return tunnel(env::args().skip(2)).await;
    }
    let options = match parse() {
        Ok(options) => options,
        Err(error) => {
            if !error.is_empty() {
                eprintln!("{error}\n");
            }
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let store = match tokio::task::spawn_blocking(move || {
        Store::open(options.config, Box::new(SystemClock))
    })
    .await
    {
        Ok(Ok(store)) => Arc::new(store),
        Ok(Err(error)) => {
            eprintln!("could not open the store: {error}");
            return ExitCode::FAILURE;
        }
        Err(error) => {
            eprintln!("could not open the store: {error}");
            return ExitCode::FAILURE;
        }
    };
    let (listener, metrics_listener) = match (
        TcpListener::bind(&options.listen).await,
        TcpListener::bind(&options.metrics).await,
    ) {
        (Ok(listener), Ok(metrics_listener)) => (listener, metrics_listener),
        (Err(error), _) | (_, Err(error)) => {
            eprintln!("could not listen: {error}");
            return ExitCode::FAILURE;
        }
    };
    tokio::spawn(metrics::serve(metrics_listener, store.clone()));
    // Evicts when a write takes the store past its size, and once a minute in case one was missed.
    let evicting = store.clone();
    tokio::spawn(async move {
        loop {
            let _ = tokio::time::timeout(Duration::from_secs(60), evicting.over.notified()).await;
            let store = evicting.clone();
            let _ = tokio::task::spawn_blocking(move || store.evict()).await;
        }
    });
    tracing::info!("serving on {}", options.listen);
    let flushing = store.clone();
    tokio::select! {
        served = server::serve(listener, store, options.scheduler) => {
            if let Err(error) = served {
                eprintln!("could not serve: {error}");
                return ExitCode::FAILURE;
            }
        }
        _ = tokio::signal::ctrl_c() => {}
        _ = terminated() => {}
    }
    tokio::task::spawn_blocking(move || flushing.flush())
        .await
        .ok();
    ExitCode::SUCCESS
}

/// When systemd stops the unit.
async fn terminated() {
    match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
        Ok(mut signal) => {
            signal.recv().await;
        }
        Err(_) => std::future::pending().await,
    }
}
