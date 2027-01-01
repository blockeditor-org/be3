use std::ffi::OsString;
use std::fs::File;
use std::io::{BufRead as _, BufReader, IsTerminal as _, Read as _, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, ExitStatus, Stdio};

use crate::here;
use crate::platform::target_platform;
use crate::quiet::Quiet;
use be_lib_prompt::columns;

use crate::{Result, buck2, env_set, in_ci, repository, server, write_if_changed};

/// The commands that build, before which projects/monorepo/buck/build/build-info.json is
/// brought up to date with the working tree. A query reads no file's contents,
/// so before one it is only written if missing: buck2 cannot load
/// //projects/monorepo/buck/build without it.
pub(crate) const BUILD_COMMANDS: [&str; 5] = ["build", "run", "test", "bxl", "install"];

pub fn main(arguments: Vec<String>) -> Result<ExitCode> {
    let buck2 = prepare()?;
    let command = arguments.first().cloned().unwrap_or_default();
    if BUILD_COMMANDS.contains(&command.as_str()) || !repository().join(BUILD_INFO).exists() {
        write_build_id()?;
    }
    let own = OwnDirectory::new()?;
    let (status, output) = match command.as_str() {
        "test" => {
            let mut test: Vec<String> = vec![
                "test".into(),
                "--unstable-allow-compatible-tests-on-re".into(),
            ];
            test.extend(arguments.into_iter().skip(1));
            let quiet = !env_set("MONOREPO_VERBOSE") && !in_ci();
            recorded(&buck2, &own, test, quiet)?
        }
        "run" => return run(&buck2, own, arguments),
        "build" => recorded(
            &buck2,
            &own,
            downloading_only_what_is_asked(arguments),
            false,
        )?,
        "bxl" => recorded(&buck2, &own, arguments, false)?,
        _ => retrying(&buck2, &arguments, false, false, None)?,
    };
    print_captured(&output);
    Ok(exit_code(status))
}

/// `arguments`, a `build`, with `-M none`, which downloads no output, unless it says what to
/// download or has buck2 name an output's path, where the caller then reads it.
pub(crate) fn downloading_only_what_is_asked(mut arguments: Vec<String>) -> Vec<String> {
    let asks = before_separator(&arguments).any(|argument| {
        argument.starts_with("-M")
            || argument.starts_with("--materializations")
            || argument == "--out"
            || argument.starts_with("--out=")
            || (argument.starts_with("--show-") && argument.ends_with("output"))
    });
    if !asks {
        arguments.splice(1..1, ["-M".to_owned(), "none".to_owned()]);
    }
    arguments
}

/// The name of the file a run holds locked in its [`OwnDirectory`], which the system lets go of
/// however the run ends.
const ALIVE: &str = "alive";

/// A directory in target/runs/ for this run's own files, such as buck2's event log, so that
/// another run in the checkout at the same time neither reads nor writes them. It goes when this
/// is dropped, or when the next run starts if this one is killed first.
pub(crate) struct OwnDirectory {
    path: PathBuf,
    _alive: File,
}

impl OwnDirectory {
    pub(crate) fn new() -> Result<Self> {
        let runs = repository().join("target/runs");
        Self::within(&runs).map_err(|error| format!("could not use {}: {error}", runs.display()))
    }

    pub(crate) fn within(runs: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(runs)?;
        // One run at a time, so that none takes another's directory, not locked yet, for a dead
        // run's.
        let starting = File::create(runs.with_extension("lock"))?;
        starting.lock()?;
        for run in std::fs::read_dir(runs)?.flatten() {
            let alive = File::open(run.path().join(ALIVE));
            if alive.is_ok_and(|alive| alive.try_lock().is_err()) {
                continue;
            }
            let _ = std::fs::remove_dir_all(run.path());
        }
        let path = runs.join(std::process::id().to_string());
        std::fs::create_dir_all(&path)?;
        let alive = File::create(path.join(ALIVE))?;
        alive.lock()?;
        Ok(Self {
            path,
            _alive: alive,
        })
    }

    pub(crate) fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for OwnDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// `retrying` for a command that builds, which writes buck2's event log and sends the build's record to the build
/// server's dashboard from it (projects/monorepo/crates/be-lib-build-record).
fn recorded(
    buck2: &Path,
    own: &OwnDirectory,
    mut arguments: Vec<String>,
    quiet: bool,
) -> Result<(i32, Vec<u8>)> {
    let command = arguments.first().cloned().unwrap_or_default();
    let named = before_separator(&arguments)
        .any(|argument| argument == "--event-log" || argument.starts_with("--event-log="));
    let events = own.file("events.json-lines");
    if !named {
        arguments.splice(
            1..1,
            [
                "--event-log".to_owned(),
                events.to_string_lossy().into_owned(),
            ],
        );
    }
    let (status, output) = retrying(buck2, &arguments, quiet, false, None)?;
    if !named {
        let context = here::context(&command, status == 0);
        be_lib_build_record::report(repository(), &events, &context);
    }
    Ok((status, output))
}

pub fn prepare() -> Result<PathBuf> {
    let buck2 = buck2::ensure()?;
    let target = repository().join("target");
    std::fs::create_dir_all(&target)
        .map_err(|error| format!("could not create {}: {error}", target.display()))?;
    server::configure(&buck2)?;
    Ok(buck2)
}

pub fn exit_code(status: i32) -> ExitCode {
    ExitCode::from(u8::try_from(status).unwrap_or(1))
}

fn before_separator(arguments: &[String]) -> impl Iterator<Item = &String> {
    arguments.iter().take_while(|argument| *argument != "--")
}

fn run(buck2: &Path, own: OwnDirectory, mut arguments: Vec<String>) -> Result<ExitCode> {
    if let Some(host) = target_platform()
        && host != "linux_x86_64"
    {
        let named = before_separator(&arguments).any(|argument| {
            argument == "--target-platforms" || argument.starts_with("--target-platforms=")
        });
        if !named {
            arguments.splice(
                1..1,
                [
                    "--target-platforms".to_owned(),
                    format!("root//projects/monorepo/buck/platforms:{host}"),
                ],
            );
        }
    }
    let passthrough = before_separator(&arguments).any(|argument| {
        argument == "--emit-shell"
            || argument == "--command-args-file"
            || argument.starts_with("--command-args-file=")
    });
    if passthrough {
        let (status, output) = retrying(buck2, &arguments, false, false, None)?;
        print_captured(&output);
        return Ok(exit_code(status));
    }
    // buck2 cannot write the command to a file and change its directory in one
    // run, so the directory is taken here.
    let mut chdir = None;
    let mut build = vec!["run".to_owned(), "--command-args-file".to_owned()];
    let file = own.file("run-command-args");
    build.push(file.to_string_lossy().into_owned());
    let mut rest = arguments.into_iter().skip(1);
    while let Some(argument) = rest.next() {
        if argument == "--" {
            build.push(argument);
            build.extend(rest.by_ref());
            break;
        }
        if argument == "--chdir" {
            chdir = rest.next();
        } else if let Some(directory) = argument.strip_prefix("--chdir=") {
            chdir = Some(directory.to_owned());
        } else {
            build.push(argument);
        }
    }
    let (status, output) = recorded(buck2, &own, build, false)?;
    print_captured(&output);
    if status != 0 {
        return Ok(exit_code(status));
    }
    let given = buck2::environment(std::env::vars_os(), cfg!(windows));
    let mut command = run_command(&file, &given)?;
    // The program takes this process's place, which drops nothing.
    drop(own);
    if let Some(directory) = chdir {
        command.current_dir(directory);
    }
    if std::env::var_os("RUST_BACKTRACE").is_none() {
        command.env("RUST_BACKTRACE", "1");
    }
    exec(command)
}

/// The command `buck2 run --command-args-file` wrote: the program and its whole argv, in this
/// directory and this process's environment, with what buck2 would add to the one it was `given`.
pub fn run_command(file: &Path, given: &[(OsString, OsString)]) -> Result<Command> {
    let text = std::fs::read_to_string(file)
        .map_err(|error| format!("could not read {}: {error}", file.display()))?;
    let invalid = || format!("{} is not the command buck2 run writes", file.display());
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|_| invalid())?;
    let path = value["path"].as_str().ok_or_else(invalid)?;
    let argv = value["argv"].as_array().ok_or_else(invalid)?;
    let envp = value["envp"].as_object().ok_or_else(invalid)?;
    let mut command = Command::new(path);
    for argument in argv.iter().skip(1) {
        command.arg(argument.as_str().ok_or_else(invalid)?);
    }
    #[cfg(unix)]
    if let Some(first) = argv.first().and_then(|first| first.as_str()) {
        use std::os::unix::process::CommandExt as _;
        command.arg0(first);
    }
    for (name, value) in envp {
        let value = value.as_str().ok_or_else(invalid)?;
        let same = |(own, theirs): &(OsString, OsString)| own == name.as_str() && theirs == value;
        if !given.iter().any(same) {
            command.env(name, value);
        }
    }
    Ok(command)
}

pub fn exec(mut command: Command) -> Result<ExitCode> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        let error = command.exec();
        Err(format!(
            "could not run {}: {error}",
            command.get_program().to_string_lossy()
        ))
    }
    #[cfg(not(unix))]
    {
        let status = command.status().map_err(|error| {
            format!(
                "could not run {}: {error}",
                command.get_program().to_string_lossy()
            )
        })?;
        Ok(exit_code(status_code(status)))
    }
}

pub fn status_code(status: ExitStatus) -> i32 {
    if let Some(code) = status.code() {
        return code;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt as _;
        if let Some(signal) = status.signal() {
            return 128 + signal;
        }
    }
    1
}

/// Runs buck2, trying again (up to `BE3_BUCK_ATTEMPTS` runs in all, three unless set) when it fails with an
/// infrastructure error, or when the build server lost a blob buck2's daemon remembers it holding.
pub fn retrying(
    buck2: &Path,
    arguments: &[String],
    quiet: bool,
    capture: bool,
    stderr: Option<&Path>,
) -> Result<(i32, Vec<u8>)> {
    let attempts = match std::env::var("BE3_BUCK_ATTEMPTS") {
        Err(_) => 3,
        Ok(value) => match value.parse::<u32>() {
            Ok(attempts) if (1..=99).contains(&attempts) && !value.starts_with('0') => attempts,
            _ => {
                return Err(format!(
                    "BE3_BUCK_ATTEMPTS is a number of attempts from 1 to 99, not '{value}'."
                ));
            }
        },
    };
    let capture = capture || !std::io::stdout().is_terminal();
    let arguments = &here::asked(arguments);
    let attempt = |arguments: &[String]| attempt_once(buck2, arguments, quiet, capture, stderr);
    retrying_with(
        buck2,
        arguments,
        attempts,
        &repository().join(crate::relay::RELAY_LOG),
        attempt,
        || server::configure(buck2),
    )
}

/// `retrying`'s loop. buck2 exits 2 for an infrastructure error, after which the build server's configuration is
/// brought up to date (`configure`) and the command run again. An `Execute` the server refused because it lost a blob
/// fails the command as an action that failed does (`build` exits 3, `test` 32 or 3); buck2's daemon then keeps
/// remembering the blob as present (its `FindMissingCache`, for `cas_ttl_secs`, an hour) and every later run fails the same way.
/// re-relay logs a `forgot` line for each such refusal, and for nothing else, so any failure during which `relay_log`
/// gained one restarts the daemon (`buck2 kill`) before trying again: the new daemon asks the relay, which has
/// forgotten too, and uploads the blob.
pub fn retrying_with(
    buck2: &Path,
    arguments: &[String],
    attempts: u32,
    relay_log: &Path,
    mut attempt_once: impl FnMut(&[String]) -> Result<(i32, Vec<u8>)>,
    mut configure: impl FnMut() -> Result<()>,
) -> Result<(i32, Vec<u8>)> {
    let mut attempt = 1;
    loop {
        let logged = log_length(relay_log);
        let (status, output) = attempt_once(arguments)?;
        let lost_blob = status != 0 && status != 2 && forgot_since(relay_log, logged);
        if (status != 2 && !lost_blob) || attempt >= attempts {
            return Ok((status, output));
        }
        attempt += 1;
        if lost_blob {
            eprintln!(
                "The build server lost a blob buck2's daemon remembers it holding (re-relay forgot it: \
                 {}); restarting the daemon and trying again ({attempt} of {attempts}).",
                relay_log.display()
            );
            server::kill_daemon(buck2);
        } else {
            eprintln!(
                "buck2 failed with an infrastructure error; trying again ({attempt} of {attempts}). \
                 projects/monorepo/guides/build_server.md says what to do when this keeps happening."
            );
            configure()?;
        }
    }
}

fn log_length(log: &Path) -> u64 {
    std::fs::metadata(log).map_or(0, |metadata| metadata.len())
}

/// Whether re-relay logged a `forgot` line (`re-relay: TIME forgot ...`) after the first `from` bytes of `log`. The
/// log is only appended to; one that shrank was replaced, and is read whole.
fn forgot_since(log: &Path, from: u64) -> bool {
    use std::io::{Seek as _, SeekFrom};
    let Ok(mut file) = File::open(log) else {
        return false;
    };
    let from = if log_length(log) < from { 0 } else { from };
    if file.seek(SeekFrom::Start(from)).is_err() {
        return false;
    }
    let mut text = Vec::new();
    let _ = file.read_to_end(&mut text);
    String::from_utf8_lossy(&text).lines().any(|line| {
        let mut words = line.split_whitespace();
        words.next() == Some("re-relay:") && words.nth(1) == Some("forgot")
    })
}

pub fn print_captured(output: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(output);
    let _ = stdout.flush();
}

fn attempt_once(
    buck2: &Path,
    arguments: &[String],
    quiet: bool,
    capture: bool,
    stderr: Option<&Path>,
) -> Result<(i32, Vec<u8>)> {
    let mut command = buck2::command(buck2);
    command.args(arguments.iter().map(OsString::from));
    let spawn_error = |error: std::io::Error| format!("could not run {}: {error}", buck2.display());
    let mut output = Vec::new();
    if quiet {
        let (reader, writer) =
            std::io::pipe().map_err(|error| format!("could not open a pipe: {error}"))?;
        let duplicate = writer
            .try_clone()
            .map_err(|error| format!("could not open a pipe: {error}"))?;
        command.stdout(writer).stderr(duplicate);
        let mut child = command.spawn().map_err(spawn_error)?;
        drop(command);
        let mut filter = Quiet::new(!capture, columns());
        let mut reader = BufReader::new(reader);
        let mut line = Vec::new();
        let mut stdout = std::io::stdout();
        let out: &mut dyn Write = if capture { &mut output } else { &mut stdout };
        loop {
            line.clear();
            match reader.read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let text = String::from_utf8_lossy(&line);
                    filter.line(text.trim_end_matches(['\n', '\r']), out);
                }
            }
        }
        filter.finish(out);
        let status = child.wait().map_err(spawn_error)?;
        return Ok((status_code(status), output));
    }
    if let Some(log) = stderr {
        let file = File::create(log)
            .map_err(|error| format!("could not write {}: {error}", log.display()))?;
        command.stderr(file);
    }
    if capture {
        command.stdout(Stdio::piped());
    }
    let mut child = command.spawn().map_err(spawn_error)?;
    if let Some(mut stdout) = child.stdout.take() {
        let _ = stdout.read_to_end(&mut output);
    }
    let status = child.wait().map_err(spawn_error)?;
    Ok((status_code(status), output))
}

/// The build's identity, which ./scripts/buck writes before each command that builds: the hash
/// of the tree it builds (`id`, or `MONOREPO_BUILD_ID` when set), with the fields of the JSON
/// object in BUILD_INFO_FIELDS beside it, which ./scripts/deploy sets from its target. Git
/// ignores it, and its package exports it as a source file
/// (projects/monorepo/buck/build/BUCK).
const BUILD_INFO: &str = "projects/monorepo/buck/build/build-info.json";

/// The environment variable that holds the fields write_build_id adds to the build's id.
pub const BUILD_INFO_FIELDS: &str = "MONOREPO_BUILD_INFO_FIELDS";

pub fn write_build_id() -> Result<()> {
    let id = match std::env::var("MONOREPO_BUILD_ID") {
        Ok(id) if !id.is_empty() => id,
        _ => build_id(),
    };
    if !id
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || "._+-".contains(character))
    {
        return Err("Invalid MONOREPO_BUILD_ID".to_owned());
    }
    let mut info = serde_json::Map::new();
    info.insert("id".to_owned(), serde_json::Value::String(id));
    if let Ok(fields) = std::env::var(BUILD_INFO_FIELDS) {
        let fields: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&fields)
            .map_err(|error| format!("{BUILD_INFO_FIELDS} is not a JSON object: {error}"))?;
        info.extend(fields.into_iter().filter(|(key, _)| key != "id"));
    }
    let mut text = serde_json::Value::Object(info).to_string();
    text.push('\n');
    write_if_changed(&repository().join(BUILD_INFO), text.as_bytes())?;
    Ok(())
}

fn build_id() -> String {
    let repository = repository();
    let git = |index: &Path, arguments: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(repository)
            .args(arguments)
            .env("GIT_INDEX_FILE", index)
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    let index = std::env::temp_dir().join(format!("monorepo-build-id-{}", std::process::id()));
    let _ = std::fs::remove_file(&index);
    let real = Command::new("git")
        .arg("-C")
        .arg(repository)
        .args(["rev-parse", "--path-format=absolute", "--git-path", "index"])
        .stderr(Stdio::null())
        .output()
        .ok()
        .map(|output| PathBuf::from(String::from_utf8_lossy(&output.stdout).trim()));
    if let Some(real) = real {
        let _ = std::fs::copy(real, &index);
    }
    let tree = git(&index, &["add", "-A"]).and_then(|_| git(&index, &["write-tree"]));
    let _ = std::fs::remove_file(&index);
    tree.filter(|tree| !tree.is_empty())
        .unwrap_or_else(|| "unknown".to_owned())
}
