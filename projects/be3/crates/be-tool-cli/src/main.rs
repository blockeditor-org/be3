use std::io::Read;
use std::process::ExitCode;

use be_block_content::BlockContent;
use be_tool_cli::cli::{self, Outcome};
use be_tool_cli::session::{Settings, connect, connect_live};
use be_tool_cli::terminal_host::{Host, HostOptions};
use be_tool_cli::tracker::{PlainText, Tracker};
use be_wasm_stack_api::{Does, Task};

#[tokio::main]
async fn main() -> ExitCode {
    // A panic is reported in full, with its backtrace, as be-host reports it.
    be_host_base::panic_guard::install();
    match run().await {
        Ok(Ran::Said(output)) => {
            if !output.is_empty() {
                println!("{output}");
            }
            ExitCode::SUCCESS
        }
        Ok(Ran::Exited(code)) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        Err(error) => {
            eprintln!("be: {error}");
            ExitCode::FAILURE
        }
    }
}

/// How a command of `be` that did not fail ended.
enum Ran {
    /// With this to print.
    Said(String),
    /// As the command of an app, which exited with this code.
    Exited(i32),
}

async fn run() -> Result<Ran, String> {
    let invocation = cli::parse(std::env::args().skip(1).collect(), || {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|error| format!("could not read standard input: {error}"))?;
        Ok(text)
    })?;
    if invocation.target.is_none() && invocation.verb == "help" && invocation.arguments.is_empty() {
        // Discovery says why it could not read the apps.
        if let Err(why) = be_lib_build_id::current()
            .map(|_| ())
            .and_then(|()| be_tool_cli::release::serve(&be_tool_cli::session::cache_from_env()?))
        {
            eprintln!("be: the commands of the apps could not be read: {why}");
        }
        return Ok(Ran::Said(cli::usage()));
    }
    be_lib_build_id::current()?;
    let settings = Settings::from_env()?;
    be_tool_cli::release::serve(&settings.cache)?;
    if invocation.verb == "terminal-host"
        && let Some(target) = &invocation.target
    {
        let command = &invocation.options.command;
        return host_terminal(&settings, target, command)
            .await
            .map(Ran::Said);
    }
    if invocation.verb == "host"
        && let Some(target) = &invocation.target
    {
        return host_block(&settings, target).await.map(Ran::Said);
    }
    let tracker = Tracker::new(connect(&settings).await?, sources());
    let ran = run_signed_in(&settings, &tracker, &invocation).await;
    // A lowering whose write's answer was lost, settled by a read this command made.
    for told in be_tool_cli::session::lowerings(tracker.peer()) {
        eprintln!("be: {told}");
    }
    ran
}

async fn run_signed_in(
    settings: &Settings,
    tracker: &Tracker<be_block_store::FileStore>,
    invocation: &cli::Invocation,
) -> Result<Ran, String> {
    match cli::run(tracker, invocation).await? {
        Outcome::Print(text) => Ok(Ran::Said(text)),
        Outcome::Edit {
            block,
            block_type,
            label,
            base,
        } => edit(tracker, block, block_type, &label, &base)
            .await
            .map(Ran::Said),
        Outcome::Commands { entry, arguments } => {
            run_commands(settings, tracker, &entry, arguments)
                .await
                .map(Ran::Exited)
        }
        Outcome::Watch {
            root,
            directory,
            every,
        } => {
            be_block_sync::watch::watch(
                tracker.peer(),
                &mut *tracker.types().await,
                &directory,
                &be_block_sync::Target { root },
                every,
                be_tool_cli::stopping::asked(),
                |passed| match passed {
                    Ok(report) if report.changed() || report.retry => println!("{report}"),
                    Ok(_) => {}
                    Err(error) => eprintln!("be: {error}"),
                },
            )
            .await?;
            Ok(Ran::Said(String::new()))
        }
    }
}

/// `be BLOCK edit`: has the person edit the block's plain file, `base`, in their editor.
async fn edit(
    tracker: &Tracker<be_block_store::FileStore>,
    block: uuid::Uuid,
    block_type: uuid::Uuid,
    label: &str,
    base: &PlainText,
) -> Result<String, String> {
    let directory = private_directory()?;
    let extension = match base.extension.as_str() {
        "" => "txt",
        extension => extension,
    };
    let path = directory.join(format!("{}.{extension}", block.simple()));
    std::fs::write(&path, cli::edit_document(label, &base.text))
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
    if body == base.text {
        return Ok("unchanged".to_owned());
    }
    match tracker
        .rewrite_text(block, block_type, &base.text, &body)
        .await?
    {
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
/// account by be-root, run without a UI, until it is asked to stop.
async fn host_block(settings: &Settings, target: &str) -> Result<String, String> {
    let tracker = Tracker::new(connect_live(settings).await?, sources());
    let entry = tracker.resolve(target).await?;
    let peer = tracker.peer();
    let task = be_tool_cli::session::task(settings, peer, entry.id, entry.block_type, Does::Host)?;
    let data_dir = be_tool_cli::session::host_data(settings, peer);
    drop(tracker);
    let _held = be_tool_cli::session::hold_host_data(&data_dir)?;
    do_task(task, Vec::new(), data_dir, entry.label()).await?;
    Ok(String::new())
}

/// `be BLOCK ARGUMENTS`: the commands of the app of the block's type, run on it as this account,
/// with what they keep in a directory of their own, gone with them. Answers the code they exited
/// with.
async fn run_commands(
    settings: &Settings,
    tracker: &Tracker<be_block_store::FileStore>,
    entry: &be_tool_cli::blocks::Entry,
    arguments: Vec<String>,
) -> Result<i32, String> {
    let app = be_tool_cli::apps::commands(entry.block_type)
        .map_or_else(|| entry.label(), |commands| commands.app);
    let peer = tracker.peer();
    let task =
        be_tool_cli::session::task(settings, peer, entry.id, entry.block_type, Does::Command)?;
    let data_dir = private_directory()?;
    let ran = do_task(task, arguments, data_dir.clone(), app.clone()).await;
    let _ = std::fs::remove_dir_all(&data_dir);
    let why = match ran {
        Ok(Some(code)) => return Ok(code),
        Ok(None) => "it was stopped".to_owned(),
        Err(why) => why,
    };
    Err(format!(
        "the command of {app} did not finish: {why}. Some of its edits may have been made: read \
         the block before trying again"
    ))
}

/// Has be-root do `task`, as `hosting::Hosting` does, until it is done or this process is asked to
/// stop, telling on standard error, by `name`, what it says meanwhile.
async fn do_task(
    task: Task,
    arguments: Vec<String>,
    data_dir: std::path::PathBuf,
    name: String,
) -> Result<Option<i32>, String> {
    let (started, starting) = tokio::sync::oneshot::channel();
    // The root steps on the thread that started it.
    let done = tokio::task::spawn_blocking(move || {
        let hosting = be_tool_cli::hosting::Hosting::start(&task, arguments, &data_dir)?;
        let _ = started.send(hosting.stopper());
        hosting.run(|said| eprintln!("be: {name}: {said}"))
    });
    if let Ok(stopper) = starting.await {
        tokio::spawn(async move {
            be_tool_cli::stopping::asked().await;
            stopper.stop();
        });
    }
    done.await
        .map_err(|error| format!("the host stopped: {error}"))?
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
            return Err(format!("{} is not a terminal block", entry.label()).into());
        }
        Ok((tracker.shared_peer(), entry.id))
    };
    tokio::task::LocalSet::new()
        .run_until(host.run(connect, &sources(), be_tool_cli::stopping::asked()))
        .await?;
    Ok(String::new())
}
