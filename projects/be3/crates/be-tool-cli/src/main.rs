use std::io::Read;
use std::process::ExitCode;

use be_block_content::BlockContent;
use be_tool_cli::cli::{self, Outcome, USAGE};
use be_tool_cli::session::{Settings, connect, connect_live};
use be_tool_cli::terminal_host::{Host, HostOptions};
use be_tool_cli::tracker::Tracker;

#[tokio::main]
async fn main() -> ExitCode {
    // A panic is reported in full, with its backtrace, as be-host reports it.
    be_host_base::panic_guard::install();
    match run().await {
        Ok(output) => {
            if !output.is_empty() {
                println!("{output}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("be: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<String, String> {
    let invocation = cli::parse(std::env::args().skip(1).collect(), || {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|error| format!("could not read standard input: {error}"))?;
        Ok(text)
    })?;
    if invocation.target.is_none() && invocation.verb == "help" {
        return Ok(USAGE.to_owned());
    }
    be_lib_build_id::current()?;
    let settings = Settings::from_env()?;
    be_tool_cli::release::serve(&settings.cache)?;
    if invocation.verb == "terminal-host"
        && let Some(target) = &invocation.target
    {
        return host_terminal(&settings, target, &invocation.options.command).await;
    }
    if invocation.verb == "host"
        && let Some(target) = &invocation.target
    {
        return host_block(&settings, target).await;
    }
    let tracker = Tracker::new(connect(&settings).await?, sources());
    let ran = run_signed_in(&tracker, &invocation).await;
    // A lowering whose write's answer was lost, settled by a read this command made.
    for told in be_tool_cli::session::lowerings(tracker.peer()) {
        eprintln!("be: {told}");
    }
    ran
}

async fn run_signed_in(
    tracker: &Tracker<be_block_store::FileStore>,
    invocation: &cli::Invocation,
) -> Result<String, String> {
    let (block, label, base) = match cli::run(tracker, invocation).await? {
        Outcome::Print(text) => return Ok(text),
        Outcome::Edit { block, label, base } => (block, label, base),
        Outcome::Watch {
            root,
            directory,
            every,
        } => {
            let stop = async {
                let _ = tokio::signal::ctrl_c().await;
            };
            be_block_sync::watch::watch(
                tracker.peer(),
                &mut *tracker.types().await,
                &directory,
                &be_block_sync::Target { root },
                every,
                stop,
                |passed| match passed {
                    Ok(report) if report.changed() || report.retry => println!("{report}"),
                    Ok(_) => {}
                    Err(error) => eprintln!("be: {error}"),
                },
            )
            .await?;
            return Ok(String::new());
        }
    };
    let directory = private_directory()?;
    let path = directory.join(format!("{}.md", block.simple()));
    std::fs::write(&path, cli::edit_document(&label, &base))
        .map_err(|error| format!("could not write {}: {error}", path.display()))?;
    let editor = std::env::var("VISUAL")
        .or_else(|_| std::env::var("EDITOR"))
        .unwrap_or_else(|_| "vi".to_owned());
    let status = std::process::Command::new("sh")
        .arg("-c")
        .arg(format!("{editor} \"$1\""))
        .arg("sh")
        .arg(&path)
        .status()
        .map_err(|error| format!("could not start {editor}: {error}"))?;
    let edited = std::fs::read_to_string(&path)
        .map_err(|error| format!("could not read {}: {error}", path.display()))?;
    let _ = std::fs::remove_dir_all(&directory);
    if !status.success() {
        return Err(format!("{editor} failed, so nothing was saved"));
    }
    let body = cli::edited_body(&edited);
    if body == base {
        return Ok("unchanged".to_owned());
    }
    match tracker.rewrite_text(block, &base, &body).await? {
        true => Ok(format!("saved {label}")),
        false => Ok(format!(
            "saved {label}, with conflict markers where someone else changed the same lines"
        )),
    }
}

/// The apps' type modules, found as be-host finds them (`be_tool_cli::release`): read, and
/// downloaded by a deployed `be`, only when a command first starts its types.
fn sources() -> be_tool_cli::tracker::Sources {
    Box::new(|| {
        be_tool_cli::apps::found();
        be_host_stack::types::app_sources()
    })
}

fn private_directory() -> Result<std::path::PathBuf, String> {
    let path = std::env::temp_dir().join(format!("be-{}", uuid::Uuid::new_v4().simple()));
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder
        .create(&path)
        .map_err(|error| format!("could not make {}: {error}", path.display()))?;
    Ok(path)
}

/// `be BLOCK host` (projects/be3/guides/apps/runtime.md, "Headless"): the block hosted as this
/// account by be-root, run without a UI, until Ctrl-C.
async fn host_block(settings: &Settings, target: &str) -> Result<String, String> {
    let tracker = Tracker::new(connect_live(settings).await?, sources());
    let entry = tracker.resolve(target).await?;
    let (block, block_type, label) = (entry.id, entry.block_type, entry.label());
    drop(tracker);
    let (task, data_dir) = be_tool_cli::session::host_task(settings, block, block_type).await?;
    let _held = be_tool_cli::session::hold_host_data(&data_dir)?;
    let (started, starting) = tokio::sync::oneshot::channel();
    // The root steps on the thread that started it.
    let hosted = tokio::task::spawn_blocking(move || {
        let hosting = be_tool_cli::hosting::Hosting::start(&task, &data_dir)?;
        let _ = started.send(hosting.stopper());
        hosting.run(|said| eprintln!("be: {label}: {said}"))
    });
    // The first Ctrl-C stops hosting once what the component wrote is saved; a second exits at
    // once.
    if let Ok(stopper) = starting.await {
        tokio::spawn(async move {
            let mut stopping = false;
            while tokio::signal::ctrl_c().await.is_ok() {
                if std::mem::replace(&mut stopping, true) {
                    eprintln!("be: stopped without waiting for the host component");
                    std::process::exit(130);
                }
                eprintln!("be: stopping; press Ctrl-C again to exit at once");
                stopper.stop();
            }
        });
    }
    hosted
        .await
        .map_err(|error| format!("the host stopped: {error}"))??;
    Ok(String::new())
}

async fn host_terminal(
    settings: &Settings,
    target: &str,
    command: &[String],
) -> Result<String, String> {
    settings.check_machine(std::env::var("BOAT_ID").ok().as_deref())?;
    let mut host = Host::new(HostOptions::here(command.to_vec()))?;
    let connect = async || {
        let tracker = Tracker::new(connect_live(settings).await?, sources());
        let entry = tracker.resolve(target).await?;
        if entry.block_type != be_type_terminal::TerminalContent::CONTENT_TYPE {
            return Err(format!("{} is not a terminal block", entry.label()));
        }
        Ok((tracker.shared_peer(), entry.id))
    };
    let stopped = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    tokio::task::LocalSet::new()
        .run_until(host.run(connect, &sources(), stopped))
        .await?;
    Ok(String::new())
}
