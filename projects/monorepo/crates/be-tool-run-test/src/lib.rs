//! What starts every test (be_test in projects/monorepo/buck/dev/test.bzl), the same under
//! `buck2 test`, as ./scripts/verify's action and as ./scripts/test's:
//!
//! ```text
//! run-test [--library-path PATHS] [--time-limit 20m] [--one-test]
//!          [--snapshots OUT] [--passed OUT] [--record OUT] -- COMMAND...
//! ```
//!
//! - TMPDIR is a fresh directory under /tmp, removed afterwards. A worker's own
//!   temporary directory can sit so deep that a Unix socket made in it is
//!   longer than a socket's path may be (SUN_LEN), which failed every test that
//!   listens on one (a Wayland server, a D-Bus daemon, an OpenXR runtime).
//! - `--library-path` is the test's LD_LIBRARY_PATH, set for the test alone:
//!   a sysroot's libc in it would load into the launcher.
//! - `--time-limit` stops the test, and everything it started, once that long
//!   (`90s`, `20m`, `1h`) went by without a test of it ending, as a libtest
//!   harness says on its stdout, or since it started, when it says nothing of
//!   the kind. So a suite may take longer, however slow its machine is, and one
//!   that hangs does not hold its worker until the build server gives up on it,
//!   with every later run of the same action waiting on that one.
//! - `--one-test` fails a libtest harness that passed without running exactly
//!   one test (its `running 1 test` line): a run_apart part, which names its
//!   file's test with --exact, so that a file whose test is not named after it
//!   cannot pass having run nothing.
//! - `--snapshots OUT` makes the directory OUT and names it in
//!   MADE_SNAPSHOTS, where a snapshot test writes every snapshot it makes and
//!   reads none (projects/monorepo/guides/buck2.md).
//! - `--passed OUT` writes an empty OUT when the test passes.
//! - `--record OUT` writes the test's output to OUT/log and its exit status to
//!   OUT/status, names OUT/made in MADE_SNAPSHOTS, and exits 0, so a failure
//!   is kept like a pass (./scripts/test, projects/monorepo/buck/dev/test.bxl).
//!
//! - When the test ends, it stops what the test left running in its process
//!   group, and says on stderr (in the log under `--record`) how much CPU the
//!   test used: `run-test: the test used 12.3 s of CPU (10.1 user, 2.2 system)
//!   in 5.0 s, at most 812 MB resident`. That counts every process the test
//!   started, a browser's or a server's too, since the launcher adopts what is
//!   orphaned (a subreaper on Linux) and reaps it. The build server is short of
//!   CPU rather than of time, so this is what a test costs (projects/be3/guides/performance.md,
//!   Keeping verify cheap); ./scripts/verify's record keeps it for each test.
//!
//! Otherwise it exits with the test's status, 128 and the signal for a test a
//! signal stopped, and 124 for one the time limit stopped.

use std::ffi::OsString;
use std::fs::File;
use std::io::{PipeReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::{Duration, Instant};

use progress::Progress;

mod progress;

pub const USAGE: &str = "usage: run-test [--library-path PATHS] [--time-limit 20m] [--one-test] [--snapshots OUT] [--passed OUT] [--record OUT] -- COMMAND...";

/// What starts the line that says how much CPU the test used, which a build's
/// record (projects/monorepo/crates/be-lib-build-record) reads back out of the action's output.
pub use be_lib_build_record::{USAGE_LINE, cpu_seconds};

/// How long the launcher waits, once the test ended, for what it could not stop.
const LEFT_BEHIND: Duration = Duration::from_secs(5);

/// The status a test the time limit stopped exits with, as timeout(1)'s.
pub const TIMED_OUT: i32 = 124;

#[derive(Debug, Default, PartialEq)]
pub struct Options {
    pub library_path: Option<OsString>,
    /// The limit as it was written, for the message, and as a duration.
    pub time_limit: Option<(String, Duration)>,
    pub one_test: bool,
    pub snapshots: Option<PathBuf>,
    pub passed: Option<PathBuf>,
    pub record: Option<PathBuf>,
    pub command: Vec<OsString>,
}

pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Options, String> {
    let mut options = Options::default();
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        if argument == "--" {
            options.command = arguments.collect();
            break;
        }
        let flag = argument.to_string_lossy().into_owned();
        let mut value = || {
            arguments
                .next()
                .ok_or_else(|| format!("{flag} needs a value\n{USAGE}"))
        };
        match flag.as_str() {
            "--library-path" => options.library_path = Some(value()?),
            "--time-limit" => {
                let text = value()?.to_string_lossy().into_owned();
                let limit = parse_duration(&text)?;
                options.time_limit = Some((text, limit));
            }
            "--one-test" => options.one_test = true,
            "--snapshots" => options.snapshots = Some(value()?.into()),
            "--passed" => options.passed = Some(value()?.into()),
            "--record" => options.record = Some(value()?.into()),
            _ => return Err(format!("unknown argument {flag}\n{USAGE}")),
        }
    }
    if options.command.is_empty() {
        return Err(format!("no command to run\n{USAGE}"));
    }
    Ok(options)
}

/// A number of seconds, or one followed by s, m or h.
pub fn parse_duration(text: &str) -> Result<Duration, String> {
    let (number, unit) = match text.char_indices().last() {
        Some((at, unit @ ('s' | 'm' | 'h'))) => (&text[..at], unit),
        _ => (text, 's'),
    };
    let number: u64 = number.parse().map_err(|_| {
        format!("a time limit is a number of seconds, or one followed by s, m or h, not {text:?}")
    })?;
    let seconds = match unit {
        'h' => number * 3600,
        'm' => number * 60,
        _ => number,
    };
    Ok(Duration::from_secs(seconds))
}

/// Runs the test as the options say, and returns what to exit with.
pub fn run(options: &Options) -> Result<i32, String> {
    let temporary = TemporaryDirectory::new()?;
    let mut command = Command::new(&options.command[0]);
    command
        .args(&options.command[1..])
        .env("TMPDIR", &temporary.0)
        // What a test writes dies with it, so nothing waits for the disk
        // (be_block_store::FileStore::open, and a guest's `fd_sync` in be-wasm-host's wasi.rs).
        .env("BE3_NO_FSYNC", "1");
    if let Some(library_path) = &options.library_path {
        command.env("LD_LIBRARY_PATH", library_path);
    }
    if let Some(out) = &options.snapshots {
        create_dir(out)?;
        command.env("MADE_SNAPSHOTS", out);
    }
    let mut log = None;
    // Read here as it comes, for what it says of its tests.
    let (output, writer) = std::io::pipe().map_err(|error| error.to_string())?;
    let mut copy: Box<dyn Write + Send> = Box::new(std::io::stdout());
    if let Some(out) = &options.record {
        let made = out.join("made");
        create_dir(&made)?;
        command.env("MADE_SNAPSHOTS", made);
        let file = File::create(out.join("log"))
            .map_err(|error| format!("cannot write {}: {error}", out.join("log").display()))?;
        command.stderr(writer.try_clone().map_err(|error| error.to_string())?);
        copy = Box::new(file);
        log = Some(out.join("log"));
    }
    command.stdout(writer);
    let before = process::children_usage();
    let started = Instant::now();
    let limit = options.time_limit.as_ref().map(|(_, limit)| *limit);
    let (mut status, progress) = match run_command(command, output, copy, limit) {
        Ok(ran) => ran,
        Err(message) => {
            // As a shell says it, and exits 127.
            report(log.as_deref(), &message);
            (127, Progress::default())
        }
    };
    if let (Some(before), Some(after)) = (before, process::children_usage()) {
        report(
            log.as_deref(),
            &after.since(&before).describe(started.elapsed()),
        );
    }
    if status == TIMED_OUT
        && let Some((limit, _)) = &options.time_limit
    {
        report(log.as_deref(), &progress.stopped(limit));
    }
    if options.one_test && status == 0 && !progress.ran_one {
        report(
            log.as_deref(),
            "the test passed without running exactly one test: a run_apart part runs the test named after its file (projects/monorepo/buck/rust/defs.bzl), so the file needs one test of that name",
        );
        status = 1;
    }
    drop(temporary);
    if let Some(out) = &options.record {
        let path = out.join("status");
        std::fs::write(&path, format!("{status}\n"))
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        return Ok(0);
    }
    if status == 0
        && let Some(passed) = &options.passed
    {
        File::create(passed)
            .map_err(|error| format!("cannot write {}: {error}", passed.display()))?;
    }
    Ok(status)
}

fn create_dir(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path)
        .map_err(|error| format!("cannot create {}: {error}", path.display()))
}

/// A message of the launcher's own, after the test's output: in the log when
/// there is one, else on stderr.
fn report(log: Option<&Path>, message: &str) {
    let appended = log.is_some_and(|log| {
        std::fs::OpenOptions::new()
            .append(true)
            .open(log)
            .and_then(|mut file| writeln!(file, "{message}"))
            .is_ok()
    });
    if !appended {
        eprintln!("{message}");
    }
}

/// Runs the command, which writes to the pipe `output` reads, to its end, or until no test of it
/// ended for the time limit, and copies what it writes to `copy` as it comes. Its status, and what
/// it said of its tests.
fn run_command(
    mut command: Command,
    output: PipeReader,
    copy: Box<dyn Write + Send>,
    time_limit: Option<Duration>,
) -> Result<(i32, Progress), String> {
    command.stdin(Stdio::null());
    process::own_group(&mut command);
    let program = command.get_program().to_string_lossy().into_owned();
    let child = command
        .spawn()
        .map_err(|error| format!("{program}: {error}"))?;
    // It holds the pipe open.
    drop(command);
    let id = child.id();
    process::stop_with_launcher(id);
    let (sender, events) = mpsc::channel();
    let progress = Arc::new(Mutex::new(Progress::default()));
    let (read, moved) = (progress.clone(), sender.clone());
    std::thread::spawn(move || copy_output(output, copy, &read, &moved));
    let waiter = std::thread::spawn(move || {
        let status = wait(child);
        let _ = sender.send(Event::Exited);
        status
    });
    let timed_out = loop {
        let event = match time_limit {
            Some(limit) => events.recv_timeout(limit).ok(),
            None => events.recv().ok(),
        };
        match event {
            Some(Event::Moved) => {}
            Some(Event::Exited) => break false,
            None => break true,
        }
    };
    if timed_out {
        process::kill_group(id);
    }
    let status = waiter
        .join()
        .map_err(|_| "the test's waiter panicked".to_owned())??;
    process::reap_orphans();
    // The output ends once nothing holds it open, which what could not be stopped still does.
    while events.recv_timeout(LEFT_BEHIND).is_ok() {}
    let progress = progress
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    Ok((if timed_out { TIMED_OUT } else { status }, progress))
}

enum Event {
    /// A test of it ended, or began.
    Moved,
    Exited,
}

fn copy_output(
    mut output: PipeReader,
    mut copy: Box<dyn Write + Send>,
    progress: &Mutex<Progress>,
    moved: &mpsc::Sender<Event>,
) {
    let progress = || progress.lock().unwrap_or_else(PoisonError::into_inner);
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let came = match output.read(&mut buffer) {
            Ok(0) => break,
            Ok(length) => &buffer[..length],
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        };
        let _ = copy.write_all(came);
        let _ = copy.flush();
        if progress().read(came) {
            let _ = moved.send(Event::Moved);
        }
    }
    // The launcher's own lines come next.
    if progress().mid_line() {
        let _ = copy.write_all(b"\n");
        let _ = copy.flush();
    }
}

/// Waits for the test to exit, then stops what it left running in its group, so that a server or a browser it
/// forgot to stop neither runs on (holding its output open) nor goes uncounted, and only then reaps it: until
/// then the test is a zombie whose id is still its group's, which no new process can take.
fn wait(mut child: Child) -> Result<i32, String> {
    process::wait_unreaped(child.id());
    process::stop_group(child.id());
    let status = child.wait().map_err(|error| error.to_string())?;
    Ok(code(status))
}

fn code(status: ExitStatus) -> i32 {
    if let Some(code) = status.code() {
        return code;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return 128 + signal;
        }
    }
    1
}

/// The CPU time and memory the launcher's children used, as getrusage(2) counts them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usage {
    pub user: Duration,
    pub system: Duration,
    /// The most any one of them held resident, in kilobytes.
    pub max_resident_kb: u64,
}

impl Usage {
    /// What was used after `before`, which the launcher's own tests need since they run many tests in one process.
    /// The peak is the later one's: getrusage keeps no earlier peak to subtract.
    pub fn since(&self, before: &Usage) -> Usage {
        Usage {
            user: self.user.saturating_sub(before.user),
            system: self.system.saturating_sub(before.system),
            max_resident_kb: self.max_resident_kb,
        }
    }

    /// The line the launcher writes, `USAGE_LINE` and then the rest.
    pub fn describe(&self, wall: Duration) -> String {
        let seconds = |duration: Duration| duration.as_secs_f64();
        format!(
            "{USAGE_LINE}{:.1} s of CPU ({:.1} user, {:.1} system) in {:.1} s, at most {} MB resident",
            seconds(self.user + self.system),
            seconds(self.user),
            seconds(self.system),
            seconds(wall),
            self.max_resident_kb / 1024,
        )
    }
}

/// Has a signal that stops the launcher, as buck2 stops an action it
/// cancels, stop the test it runs too, which is in a group of its own. For the
/// launcher's main alone: it replaces the process's handlers.
pub fn forward_signals() {
    process::forward_signals();
}

/// Makes the launcher adopt what the test orphans, and reap it once the test ends, so that what it used is counted.
/// For the launcher's main alone: reaping waits for any child, which would take another thread's.
pub fn adopt_orphans() {
    process::adopt_orphans();
}

/// A new directory under /tmp, removed when dropped.
struct TemporaryDirectory(PathBuf);

impl TemporaryDirectory {
    fn new() -> Result<Self, String> {
        let base = if cfg!(unix) {
            PathBuf::from("/tmp")
        } else {
            std::env::temp_dir()
        };
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.as_nanos())
            .unwrap_or_default()
            ^ (u128::from(std::process::id()) << 64);
        for attempt in 0..1000u128 {
            let mixed = (seed.wrapping_add(attempt.wrapping_mul(0x9E37_79B9_7F4A_7C15))) as u64;
            let path = base.join(format!("test.{:06x}", mixed % 0x100_0000));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(format!("cannot create {}: {error}", path.display())),
            }
        }
        Err(format!(
            "cannot find a free directory name under {}",
            base.display()
        ))
    }
}

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The test in a process group of its own, as timeout(1) runs it, so that
/// stopping it stops what it started too.
#[cfg(unix)]
mod process {
    use std::os::unix::process::CommandExt;
    use std::process::Command;
    use std::sync::atomic::{AtomicI32, Ordering};

    const SIGHUP: i32 = 1;
    const SIGINT: i32 = 2;
    const SIGKILL: i32 = 9;
    const SIGTERM: i32 = 15;

    // unsafe(ffi)
    unsafe extern "C" {
        fn kill(pid: i32, signal: i32) -> i32;
        fn signal(signal: i32, handler: extern "C" fn(i32)) -> usize;
        fn _exit(status: i32) -> !;
        #[cfg(target_os = "linux")]
        fn getrusage(who: i32, usage: *mut RUsage) -> i32;
        fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
        fn waitid(idtype: i32, id: u32, info: *mut [u64; 16], options: i32) -> i32;
        #[cfg(target_os = "linux")]
        fn prctl(option: i32, argument: u64, ...) -> i32;
    }

    #[cfg(target_os = "linux")]
    const RUSAGE_CHILDREN: i32 = -1;
    const P_PID: i32 = 1;
    const WEXITED: i32 = 4;
    #[cfg(target_os = "linux")]
    const WNOWAIT: i32 = 0x0100_0000;
    #[cfg(not(target_os = "linux"))]
    const WNOWAIT: i32 = 0x20;
    #[cfg(target_os = "linux")]
    const PR_SET_CHILD_SUBREAPER: i32 = 36;

    /// struct rusage: two timevals, then fourteen longs, the first of them ru_maxrss (kilobytes on Linux).
    #[cfg(target_os = "linux")]
    #[repr(C)]
    struct RUsage {
        user: [i64; 2],
        system: [i64; 2],
        rest: [i64; 14],
    }

    static ADOPTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    /// The test's descendants become the launcher's children when their parents exit before them, so that
    /// reaping them counts what they used.
    pub fn adopt_orphans() {
        ADOPTING.store(true, Ordering::SeqCst);
        subreaper();
    }

    #[cfg(target_os = "linux")]
    fn subreaper() {
        // unsafe(ffi)
        unsafe {
            prctl(PR_SET_CHILD_SUBREAPER, 1);
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn subreaper() {}

    pub fn stop_group(id: u32) {
        kill_group(id);
    }

    /// Returns once the child has exited, leaving it unreaped (a zombie), so that its id, which is its group's,
    /// stays taken until it is reaped.
    pub fn wait_unreaped(id: u32) {
        let mut info = [0u64; 16];
        loop {
            // unsafe(ffi)
            if unsafe { waitid(P_PID, id, &mut info, WEXITED | WNOWAIT) } == 0 {
                return;
            }
            if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                return;
            }
        }
    }

    /// Stops and reaps what the test orphaned, which the launcher adopted: once the test has exited and its group
    /// is stopped, every child the launcher has is one, such as a browser that made a session of its own (Playwright
    /// starts Chromium detached), which stopping the group misses. Stopping one orphans its own children to the
    /// launcher in turn, so it stops and reaps until none is left. A child that cannot be stopped (stuck in the
    /// kernel) is waited for only a few seconds; the thread waiting on it is left behind, harmlessly, as the launcher
    /// exits right after.
    pub fn reap_orphans() {
        if !ADOPTING.load(Ordering::SeqCst) {
            return;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            loop {
                let children = own_children();
                for child in &children {
                    // unsafe(ffi)
                    unsafe {
                        kill(*child, SIGKILL);
                    }
                }
                let mut status = 0;
                // unsafe(ffi)
                if unsafe { waitpid(-1, &mut status, 0) } <= 0 {
                    break;
                }
            }
            let _ = sender.send(());
        });
        let _ = receiver.recv_timeout(super::LEFT_BEHIND);
    }

    /// The launcher's own children, from each of its threads' /proc children list.
    fn own_children() -> Vec<i32> {
        let Ok(tasks) = std::fs::read_dir("/proc/self/task") else {
            return Vec::new();
        };
        let mut children = Vec::new();
        for task in tasks.flatten() {
            if let Ok(text) = std::fs::read_to_string(task.path().join("children")) {
                children.extend(
                    text.split_whitespace()
                        .filter_map(|id| id.parse::<i32>().ok()),
                );
            }
        }
        children
    }

    /// Linux only: elsewhere ru_maxrss is not in kilobytes.
    #[cfg(not(target_os = "linux"))]
    pub fn children_usage() -> Option<super::Usage> {
        None
    }

    #[cfg(target_os = "linux")]
    pub fn children_usage() -> Option<super::Usage> {
        let mut usage = RUsage {
            user: [0; 2],
            system: [0; 2],
            rest: [0; 14],
        };
        // unsafe(ffi)
        if unsafe { getrusage(RUSAGE_CHILDREN, &mut usage) } != 0 {
            return None;
        }
        let time = |[seconds, micros]: [i64; 2]| {
            std::time::Duration::from_secs(seconds.max(0) as u64)
                + std::time::Duration::from_micros(micros.max(0) as u64)
        };
        Some(super::Usage {
            user: time(usage.user),
            system: time(usage.system),
            max_resident_kb: usage.rest[0].max(0) as u64,
        })
    }

    static GROUP: AtomicI32 = AtomicI32::new(0);

    pub fn own_group(command: &mut Command) {
        command.process_group(0);
    }

    pub fn kill_group(id: u32) {
        // unsafe(ffi)
        unsafe {
            kill(-(id as i32), SIGKILL);
        }
    }

    extern "C" fn stop(received: i32) {
        let group = GROUP.load(Ordering::SeqCst);
        // unsafe(ffi)
        unsafe {
            if group > 0 {
                kill(-group, SIGKILL);
            }
            _exit(128 + received);
        }
    }

    pub fn stop_with_launcher(id: u32) {
        GROUP.store(id as i32, Ordering::SeqCst);
    }

    pub fn forward_signals() {
        for received in [SIGHUP, SIGINT, SIGTERM] {
            // unsafe(ffi)
            unsafe {
                signal(received, stop);
            }
        }
    }
}

#[cfg(not(unix))]
mod process {
    use std::process::Command;

    pub fn own_group(_command: &mut Command) {}

    pub fn adopt_orphans() {}

    pub fn wait_unreaped(_id: u32) {}

    pub fn stop_group(_id: u32) {}

    pub fn reap_orphans() {}

    pub fn children_usage() -> Option<super::Usage> {
        None
    }

    pub fn kill_group(id: u32) {
        let _ = Command::new("taskkill")
            .args(["/F", "/T", "/PID", &id.to_string()])
            .status();
    }

    pub fn stop_with_launcher(_id: u32) {}

    pub fn forward_signals() {}
}

#[cfg(test)]
mod tests;
