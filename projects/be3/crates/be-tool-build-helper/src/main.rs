use std::{env, error::Error, path::PathBuf, process::ExitCode, sync::Arc};

use be_tool_build_helper::{
    host::{Host, STORAGE_KEY},
    queue::Builds,
    serve,
};
use tokio::net::TcpListener;

/// Where the reverse proxy finds it.
const ADDRESS: &str = "127.0.0.1:9091";
const REPOSITORY: &str = "https://github.com/blockeditor-org/be3.git";
const ZONE: &str = "https://storage.bunnycdn.com/be3-ci";

const USAGE: &str = "\
Usage:
  build-helper --checkout DIR --state DIR --keystore FILE

  --checkout DIR   The clone of the repository that it makes and builds in
  --state DIR      Where build logs and what the zone holds are kept
  --keystore FILE  The Android keystore APKs are signed with (JKS, PKCS12 or
                   base64 of one, password android)

Builds be-host's Android app at commits on the repository's branches on request
with ./scripts/buck, one at a time, and publishes the APKs on the be3-ci Bunny
storage zone, which keeps the last 20 asked for (projects/be3/guides/build_helper.md).
It listens on 127.0.0.1:9091 and checks no credentials: the reverse proxy in
front of it does.

BUNNY_STORAGE_KEY is the storage zone's key.
RUST_LOG sets what is logged (default: info).";

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("{error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn Error>> {
    let mut arguments = env::args().skip(1);
    let (mut checkout, mut state, mut keystore) = (None, None, None);
    while let Some(argument) = arguments.next() {
        let mut value = || arguments.next().ok_or(format!("{argument} needs a value"));
        match argument.as_str() {
            "--checkout" => checkout = Some(PathBuf::from(value()?)),
            "--state" => state = Some(PathBuf::from(value()?)),
            "--keystore" => keystore = Some(PathBuf::from(value()?)),
            "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => return Err(format!("unknown argument {other}\n\n{USAGE}").into()),
        }
    }
    let named = |path: Option<PathBuf>, option: &str| match path {
        Some(path) => std::path::absolute(path).map_err(|error| error.to_string()),
        None => Err(format!("give {option}\n\n{USAGE}")),
    };
    let checkout = named(checkout, "--checkout")?;
    let state = named(state, "--state")?;
    let keystore = named(keystore, "--keystore")?;
    if !keystore.is_file() {
        return Err(format!("{} is not there", keystore.display()).into());
    }
    let key = env::var(STORAGE_KEY).ok().filter(|key| !key.is_empty());
    let key = key.ok_or(format!("{STORAGE_KEY} is not set"))?;
    let host = Host {
        checkout,
        state: state.clone(),
        keystore,
        repository: REPOSITORY.to_owned(),
        zone: ZONE.to_owned(),
        storage: be_tool_storage::Storage::new(Some(key)),
        limits: Default::default(),
        git: Default::default(),
    };
    host.prepare()?;
    let builds = Builds::new(Arc::new(host), &state)?;
    let listener = TcpListener::bind(ADDRESS).await?;
    tracing::info!(address = %listener.local_addr()?, "build-helper listening");
    serve(listener, builds, shutdown()).await?;
    Ok(())
}

async fn shutdown() {
    let Ok(mut terminate) =
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
    else {
        let _ = tokio::signal::ctrl_c().await;
        return;
    };
    tokio::select! {
        _ = terminate.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}
