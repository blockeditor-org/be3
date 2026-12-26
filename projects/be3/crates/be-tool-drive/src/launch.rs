use std::fs::{self, File};
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use beui_runner::environment;

use crate::{Unanswered, request};

const USAGE: &str =
    "usage: be-drive launch --program=PATH [--archive=ARCHIVE [--beside=FILE]...] [--name=NAME] [--data]
       [--libraries=DIR] [--size=WIDTHxHEIGHT[@SCALE]] [--screen=WIDTHxHEIGHT] [--latency=MS]
       [--pin-clock] [--fresh] [--stop] [PROGRAM ARGUMENTS...]
Starts a beui program headless with a drive socket, waits until it settles, and writes
an env file that puts `drive` on PATH pointed at it. --latency adds MS milliseconds to every
round trip between the program and its server. --pin-clock starts its wall clock at the fixed
moment tests use (2026-03-02 09:41 UTC) in the UTC time zone, instead of the real time and zone.
With --archive, PROGRAM is a path in that program archive (projects/be3/crates/be-host-archive), unpacked first,
with each --beside=FILE copied in beside it.
Arguments it does not know go to the program.";
const STARTUP: Duration = Duration::from_secs(120);

/// What a program is asked first as it starts, which it answers once it settled, or with its first
/// frame.
pub(crate) const SETTLED: &[&str] = &["settle"];
pub(crate) const SHOWN: &[&str] = &["--no-settle", "settle"];
/// A Unix socket's path fits in 107 bytes, and the drive socket sits in `BE_DRIVE_DIR`, so keep
/// that directory's path short (`/tmp/be3-123`).
const SOCKET_PATH: usize = 107;
const SCREEN: &str = "1440x900";

#[derive(Default)]
struct Launch {
    program: Option<String>,
    archive: Option<String>,
    beside: Vec<PathBuf>,
    name: Option<String>,
    data: bool,
    libraries: Option<String>,
    size: Option<String>,
    screen: Option<String>,
    latency: Option<String>,
    fresh: bool,
    stop: bool,
    pin_clock: bool,
    space: bool,
    unrendered: bool,
    arguments: Vec<String>,
    environment: Vec<(String, String)>,
}

const RUN_USAGE: &str =
    "usage: be-drive run --program=PATH [--name=NAME] [--data] [--libraries=DIR]
       [--size=WIDTHxHEIGHT[@SCALE]] [--screen=WIDTHxHEIGHT] [--latency=MS] [PROGRAM ARGUMENTS...] < COMMANDS
Starts a beui program headless as launch does, with fresh data, its clock pinned as
--pin-clock pins it, and its output on this one's, runs COMMANDS against it one a line as
`drive -` does, then waits for it to exit. It fails
unless every command succeeded and the program exited cleanly, so COMMANDS end with close.";
const EXIT: Duration = Duration::from_secs(60);

fn parse(arguments: &[String], usage: &str) -> Result<Launch, String> {
    let mut launch = Launch::default();
    for argument in arguments {
        let value = |prefix: &str| argument.strip_prefix(prefix).map(str::to_owned);
        match argument.as_str() {
            "--data" => launch.data = true,
            "--fresh" => launch.fresh = true,
            "--stop" => launch.stop = true,
            "--pin-clock" => launch.pin_clock = true,
            "--help" => return Err(usage.to_owned()),
            _ => {
                if let Some(program) = value("--program=") {
                    launch.program = Some(program);
                } else if let Some(archive) = value("--archive=") {
                    launch.archive = Some(archive);
                } else if let Some(file) = value("--beside=") {
                    launch.beside.push(PathBuf::from(file));
                } else if let Some(name) = value("--name=") {
                    launch.name = Some(name);
                } else if let Some(libraries) = value("--libraries=") {
                    launch.libraries = Some(libraries);
                } else if let Some(size) = value("--size=") {
                    launch.size = Some(size);
                } else if let Some(screen) = value("--screen=") {
                    launch.screen = Some(screen);
                } else if let Some(latency) = value("--latency=") {
                    launch.latency = Some(latency);
                } else {
                    launch.arguments.push(argument.clone());
                }
            }
        }
    }
    if launch.program.is_none() || (launch.archive.is_none() && !launch.beside.is_empty()) {
        return Err(usage.to_owned());
    }
    Ok(launch)
}

impl Launch {
    fn program(&self) -> &str {
        self.program.as_deref().unwrap_or_default()
    }

    fn name(&self) -> String {
        self.name.clone().unwrap_or_else(|| {
            Path::new(self.program()).file_name().map_or_else(
                || "app".to_owned(),
                |name| name.to_string_lossy().into_owned(),
            )
        })
    }

    /// Starts it, answering once it answered `first` (`SETTLED`, `SHOWN`).
    fn start(&self, dir: &Path, log: Option<&Path>, first: &[&str]) -> Result<Child, String> {
        let name = self.name();
        let program = match &self.archive {
            Some(archive) => {
                be_host_archive::unpacked(Path::new(archive), &self.beside)?.join(self.program())
            }
            None => PathBuf::from(self.program()),
        };
        self.clear(dir)?;
        let socket = dir.join("drive.sock");
        let listener = UnixListener::bind(&socket)
            .map_err(|error| format!("could not listen on {}: {error}", socket.display()))?;
        fs::set_permissions(&socket, fs::Permissions::from_mode(0o600))
            .map_err(|error| error.to_string())?;
        let listening = listener.as_raw_fd();
        let mut command = Command::new(&program);
        command
            .args(&self.arguments)
            .env(environment::DRIVE_LISTENER, listening.to_string())
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .stdin(Stdio::null())
            .process_group(0);
        for (name, value) in self.environment(dir) {
            command.env(name, value);
        }
        // unsafe(ffi)
        unsafe {
            command.pre_exec(move || match libc::fcntl(listening, libc::F_SETFD, 0) {
                -1 => Err(std::io::Error::last_os_error()),
                _ => Ok(()),
            });
        }
        if let Some(log) = log {
            let file = File::create(log)
                .map_err(|error| format!("could not create {}: {error}", log.display()))?;
            command
                .stdout(file.try_clone().map_err(|error| error.to_string())?)
                .stderr(file);
        }
        if let Some(libraries) = &self.libraries {
            command.env("LD_LIBRARY_PATH", libraries);
        }
        let see = log.map_or_else(String::new, |log| format!("; see {}", log.display()));
        let spawned = command.spawn();
        drop(listener);
        let mut child =
            spawned.map_err(|error| format!("could not start {}: {error}", program.display()))?;
        if let Err(error) = answered(&socket, first) {
            kill_group(child.id());
            let status = child.wait().map_err(|error| error.to_string())?;
            return Err(match error {
                Unanswered::Closed => {
                    format!("{name} exited ({status}) before it answered; is it a beui app?{see}")
                }
                Unanswered::Failed(error) => format!("{error}{see}"),
            });
        }
        Ok(child)
    }

    /// Deletes the data under `dir` when `fresh`, and the drive socket a run before left.
    fn clear(&self, dir: &Path) -> Result<(), String> {
        let data = dir.join("data");
        if self.fresh && data.exists() {
            fs::remove_dir_all(&data)
                .map_err(|error| format!("could not delete {}: {error}", data.display()))?;
        }
        let socket = dir.join("drive.sock");
        let length = socket.as_os_str().len();
        if length > SOCKET_PATH {
            return Err(format!(
                "{} is {length} bytes, longer than the {SOCKET_PATH} a Unix socket's path may be; \
                 set BE_DRIVE_DIR to a shorter directory",
                socket.display()
            ));
        }
        let _ = fs::remove_file(&socket);
        Ok(())
    }

    /// The program's environment beyond the launcher's, but for its drive listener and its
    /// libraries, which a process of its own takes as it starts and a shared host's session
    /// does not ([`crate::shared`]). Its data and drive socket are under `dir`.
    fn environment(&self, dir: &Path) -> Vec<(String, String)> {
        let mut environment = vec![
            (environment::PLATFORM.to_owned(), "headless".to_owned()),
            (
                environment::HEADLESS_WINDOW.to_owned(),
                self.size
                    .clone()
                    .unwrap_or_else(|| environment::HEADLESS_WINDOW_SIZE.to_owned()),
            ),
            (
                environment::HEADLESS_SCREEN.to_owned(),
                self.screen.clone().unwrap_or_else(|| SCREEN.to_owned()),
            ),
            (
                environment::LAYERS.to_owned(),
                layers(std::env::var(environment::LAYERS).ok(), self.space),
            ),
            (
                environment::DRIVE_SOCKET.to_owned(),
                dir.join("drive.sock").display().to_string(),
            ),
            // No audio server, whatever the machine has: be-host shows a volume control in
            // the desktop's status bar when it reaches one, so paintings would depend on
            // where they were made.
            (
                "PULSE_SERVER".to_owned(),
                format!("unix:{}", dir.join("no-audio").display()),
            ),
        ];
        if self.unrendered {
            environment.push((environment::RENDERER.to_owned(), "none".to_owned()));
        }
        if self.pin_clock {
            environment.push((environment::HEADLESS_CLOCK.to_owned(), "pinned".to_owned()));
            environment.push(("TZ".to_owned(), "UTC".to_owned()));
        }
        if let Some(latency) = &self.latency {
            environment.push(("BE_LATENCY".to_owned(), latency.clone()));
        }
        if self.data {
            environment.push((
                "XDG_DATA_HOME".to_owned(),
                dir.join("data").display().to_string(),
            ));
        }
        environment.extend(self.environment.iter().cloned());
        environment
    }
}

/// `be-drive launch`, which every `:dev` target runs (`headless(...)` in projects/be3/buck/program/drive.bzl).
///
/// It adds drive to the `BEUI_LAYERS` it finds: `drive` alone when it names none, a tap under
/// each named layer plus one on top when it names no drive (`space` becomes
/// `drive,space,drive`), and the list unchanged when it names drive itself. It binds the drive
/// socket itself and hands the program the listener (`BEUI_DRIVE_LISTENER`), so it can ask the
/// program to settle at once instead of watching for the socket to appear. A program started
/// with `--data` keeps its data in `~/.cache/be3/NAME/data` through `XDG_DATA_HOME`, which
/// `--fresh` deletes. `--latency` sets `BE_LATENCY`, which be-block-client's native transport
/// reads; `--pin-clock` sets `BEUI_HEADLESS_CLOCK=pinned` and `TZ=UTC`.
pub fn run(arguments: &[String]) -> Result<(), String> {
    let launch = parse(arguments, USAGE)?;
    let name = launch.name();
    let dir = directory(&name)?;
    fs::create_dir_all(&dir)
        .map_err(|error| format!("could not create {}: {error}", dir.display()))?;
    stop(&dir.join("app.pid"), launch.program());
    if launch.stop {
        println!("Stopped {name}.");
        return Ok(());
    }
    let drive = install_drive(&dir)?;
    let log_path = dir.join("app.log");
    let child = launch.start(&dir, Some(&log_path), SETTLED)?;
    fs::write(dir.join("app.pid"), child.id().to_string()).map_err(|error| error.to_string())?;
    let env = dir.join("env");
    let bin = drive.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    fs::write(
        &env,
        format!(
            "export BE_DRIVE_SOCKET={}\nexport PATH={}:\"$PATH\"\n",
            quoted(&dir.join("drive.sock")),
            quoted(&bin),
        ),
    )
    .map_err(|error| format!("could not write {}: {error}", env.display()))?;
    println!(
        "{name} is running headless (pid {}); projects/be3/guides/running/drive.md says how to drive it.\n  source {}    puts `drive` on PATH, pointed at it\n  log:  {}",
        child.id(),
        quoted(&env),
        log_path.display()
    );
    Ok(())
}

/// Starts `start` as [`crate::Driven`] does, in `dir`, on the data already there unless `fresh`.
pub(crate) fn start(
    start: &crate::driven::Start,
    fresh: bool,
    dir: &Path,
    log: &Path,
    first: &[&str],
) -> Result<Child, String> {
    launch(start, fresh).start(dir, Some(log), first)
}

/// Starts `start` as [`start`] does, as a session of a shared host ([`crate::shared`]): on the
/// host `before` when it is idle, the one a restart ran on, so what the session before left is
/// in the hands of the process that left it.
pub(crate) fn session(
    start: &crate::driven::Start,
    fresh: bool,
    before: Option<u32>,
    dir: &Path,
    log: &Path,
    first: &[&str],
) -> Result<crate::shared::Session, String> {
    let launch = launch(start, fresh);
    launch.clear(dir)?;
    let session = crate::shared::Session::start(
        launch.program(),
        launch.libraries.as_deref(),
        before,
        &launch.arguments,
        &launch.environment(dir),
        log,
    )?;
    let socket = dir.join("drive.sock");
    if let Err(error) = answered(&socket, first) {
        let see = format!("; see {}", log.display());
        session.kill();
        return Err(match error {
            Unanswered::Closed => format!("{} ended before it answered{see}", launch.name()),
            Unanswered::Failed(error) => format!("{error}{see}"),
        });
    }
    Ok(session)
}

fn answered(socket: &Path, first: &[&str]) -> Result<(), Unanswered> {
    let words: Vec<String> = first.iter().map(|word| (*word).to_owned()).collect();
    request(socket, &words, STARTUP).map(|_| ())
}

fn launch(start: &crate::driven::Start, fresh: bool) -> Launch {
    Launch {
        program: Some(start.program.clone()),
        data: true,
        fresh,
        pin_clock: true,
        space: start.space,
        unrendered: !start.render,
        libraries: start.libraries.clone(),
        size: Some(start.size.clone()),
        arguments: start.arguments.clone(),
        environment: start.environment.clone(),
        ..Launch::default()
    }
}

pub(crate) fn wait_for_exit(child: Child, timeout: Duration) -> Result<(), String> {
    match wait_for_end(child, timeout)? {
        status if status.success() => Ok(()),
        status => Err(format!("the app exited with {status}")),
    }
}

/// Waits for `child` to exit, however it exits, killing it once `timeout` passes.
pub(crate) fn wait_for_end(
    mut child: Child,
    timeout: Duration,
) -> Result<std::process::ExitStatus, String> {
    let pid = child.id();
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(child.wait());
    });
    match receiver.recv_timeout(timeout) {
        Ok(Ok(status)) => Ok(status),
        Ok(Err(error)) => Err(format!("could not wait for the app: {error}")),
        Err(_) => {
            kill_group(pid);
            Err(format!(
                "the app did not exit within {} seconds",
                timeout.as_secs()
            ))
        }
    }
}

pub(crate) fn kill(pid: u32) {
    kill_group(pid);
}

pub fn run_script(arguments: &[String]) -> Result<(), String> {
    let mut launch = parse(arguments, RUN_USAGE)?;
    launch.fresh = true;
    launch.pin_clock = true;
    let name = launch.name();
    let dir = directory(&name)?;
    fs::create_dir_all(&dir)
        .map_err(|error| format!("could not create {}: {error}", dir.display()))?;
    let mut child = launch.start(&dir, None, SETTLED)?;
    if let Err(error) = crate::script(&dir.join("drive.sock"), &[], crate::TIMEOUT) {
        kill_group(child.id());
        let _ = child.wait();
        return Err(error);
    }
    let pid = child.id();
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(child.wait());
    });
    match receiver.recv_timeout(EXIT) {
        Ok(Ok(status)) if status.success() => {
            println!("{name} exited cleanly.");
            Ok(())
        }
        Ok(Ok(status)) => Err(format!("{name} exited with {status}")),
        Ok(Err(error)) => Err(format!("could not wait for {name}: {error}")),
        Err(_) => {
            kill_group(pid);
            Err(format!(
                "{name} did not exit within {} seconds of the last command; end the commands with close",
                EXIT.as_secs()
            ))
        }
    }
}

fn layers(inherited: Option<String>, space: bool) -> String {
    let inherited = inherited.unwrap_or_default();
    let mut named: Vec<&str> = inherited
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    if space && !named.iter().any(|name| *name == "space" || *name == "xr") {
        named.push("space");
    }
    match named.as_slice() {
        [] => "drive".to_owned(),
        named if named.contains(&"drive") => named.join(","),
        named => named
            .iter()
            .flat_map(|name| ["drive", name])
            .chain(["drive"])
            .collect::<Vec<_>>()
            .join(","),
    }
}

fn kill_group(pid: u32) {
    let _ = Command::new("kill")
        .args(["-9", "--", &format!("-{pid}")])
        .status();
}

fn quoted(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

fn directory(name: &str) -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os("BE_DRIVE_DIR") {
        return Ok(PathBuf::from(dir));
    }
    let cache = match std::env::var_os("XDG_CACHE_HOME") {
        Some(cache) => PathBuf::from(cache),
        None => PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?).join(".cache"),
    };
    Ok(cache.join("be3").join(name))
}

fn install_drive(dir: &Path) -> Result<PathBuf, String> {
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).map_err(|error| error.to_string())?;
    let drive = bin.join("drive");
    let me = std::env::current_exe().map_err(|error| error.to_string())?;
    let staged = bin.join("drive.new");
    fs::copy(&me, &staged)
        .and_then(|_| fs::rename(&staged, &drive))
        .map_err(|error| format!("could not install {}: {error}", drive.display()))?;
    Ok(drive)
}

fn stop(pid_file: &Path, program: &str) {
    let Ok(pid) = fs::read_to_string(pid_file) else {
        return;
    };
    let _ = fs::remove_file(pid_file);
    let Ok(pid) = pid.trim().parse::<i32>() else {
        return;
    };
    let name: String = Path::new(program)
        .file_name()
        .map(|name| name.to_string_lossy().chars().take(15).collect())
        .unwrap_or_default();
    let comm = format!("/proc/{pid}/comm");
    let running = || fs::read_to_string(&comm).is_ok_and(|comm| comm.trim() == name);
    if !running() {
        return;
    }
    let _ = Command::new("kill").arg(pid.to_string()).status();
    let started = Instant::now();
    while running() && started.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(50));
    }
    if running() {
        let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
    }
}
