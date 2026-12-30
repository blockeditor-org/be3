use std::{env, error::Error, net::SocketAddr, path::PathBuf, process::ExitCode, sync::Arc};

use be_tool_build_helper::{
    host::{Host, STORAGE_KEY, ZONE},
    queue::Builds,
    serve,
};
use tokio::net::TcpListener;

const USAGE: &str = "\
Usage:
  build-helper --checkout DIR --state DIR --keystore FILE [--addr ADDR]
               [--max-buck-out-gb N]

  --checkout DIR        A clone of the repository the helper owns: it fetches,
                        checks out and cleans it for every build
  --state DIR           Where build logs and the manifests of the builds the
                        zone keeps are
  --keystore FILE       The Android keystore APKs are signed with (JKS, PKCS12 or
                        base64 of one, password android)
  --addr ADDR           Address to listen on (default: 127.0.0.1:9091)
  --max-buck-out-gb N   Run `./scripts/buck clean` after a build once buck-out
                        is larger than this (default: 10)

Builds be-host's Android app at commits on the repository's branches on request
with ./scripts/buck, one at a time, and publishes the APKs on the be3-ci Bunny
storage zone, which keeps the last 20 asked for (projects/be3/guides/build_helper.md).
It checks no credentials: the reverse proxy in front of it does.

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
    let mut address: SocketAddr = "127.0.0.1:9091".parse()?;
    let (mut checkout, mut state, mut keystore) = (None, None, None);
    let mut max_buck_out_gb: u64 = 10;
    while let Some(argument) = arguments.next() {
        let mut value = || arguments.next().ok_or(format!("{argument} needs a value"));
        match argument.as_str() {
            "--addr" => address = value()?.parse()?,
            "--checkout" => checkout = Some(PathBuf::from(value()?)),
            "--state" => state = Some(PathBuf::from(value()?)),
            "--keystore" => keystore = Some(PathBuf::from(value()?)),
            "--max-buck-out-gb" => max_buck_out_gb = value()?.parse()?,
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
    if !checkout.join(".git").exists() {
        return Err(format!("{} is not a git checkout", checkout.display()).into());
    }
    if !keystore.is_file() {
        return Err(format!("{} is not there", keystore.display()).into());
    }
    let key = env::var(STORAGE_KEY).ok().filter(|key| !key.is_empty());
    let key = key.ok_or(format!("{STORAGE_KEY} is not set"))?;
    let host = Host {
        checkout,
        state: state.clone(),
        keystore,
        zone: ZONE.to_owned(),
        storage: be_tool_storage::Storage::new(Some(key)),
        max_buck_out: max_buck_out_gb << 30,
        git: Default::default(),
    };
    let builds = Builds::new(Arc::new(host), &state)?;
    let listener = TcpListener::bind(address).await?;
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
