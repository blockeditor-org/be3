//! Shared hosts: with `BE3_DRIVE_SHARED=1`, [`crate::Driven`] runs each start of be-host as a
//! session of a be-host process kept between starts (be-host's `BE3_HOST_SESSIONS`,
//! projects/be3/crates/be-host/src/sessions.rs) rather than as a process of its own, so a test binary that
//! starts be-host many times, one start after another, pays once for what every start costs
//! the same: V8 compiling and checking the same modules. A session runs on data of its own,
//! with its own environment, log and drive socket, as a process would.
//!
//! An idle host waits in this process for the next start of the same program with the same
//! libraries; a start while every host is busy (tests on several threads) starts another. A
//! host whose session did not end cleanly is killed, never reused. Each host reads its stdin,
//! a pipe from this process, and exits once it closes: when this process ends.

use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// The variable that makes [`crate::Driven`] share hosts.
pub const SHARED: &str = "BE3_DRIVE_SHARED";
/// be-host's variable naming the listening socket it takes sessions on, as a file descriptor.
const SESSIONS: &str = "BE3_HOST_SESSIONS";
/// How long a host may take to start a session, up to the point where its drive socket listens.
const STARTING: Duration = Duration::from_secs(120);

pub(crate) fn enabled() -> bool {
    std::env::var(SHARED).is_ok_and(|shared| shared == "1")
}

struct Host {
    child: Child,
    /// Closed as this process ends, which ends the host.
    _stdin: ChildStdin,
    socket: PathBuf,
    program: String,
    libraries: Option<String>,
    /// Which host it is, among those this process started.
    number: u32,
}

static IDLE: Mutex<Vec<Host>> = Mutex::new(Vec::new());

fn idle() -> std::sync::MutexGuard<'static, Vec<Host>> {
    IDLE.lock().unwrap_or_else(|held| held.into_inner())
}

impl Host {
    fn spawn(program: &str, libraries: Option<&str>) -> Result<Self, String> {
        static SPAWNED: AtomicU32 = AtomicU32::new(0);
        let number = SPAWNED.fetch_add(1, Ordering::Relaxed);
        let dir = Path::new("/tmp").join(format!("be3-shared-{}-{number}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)
            .map_err(|error| format!("could not create {}: {error}", dir.display()))?;
        let socket = dir.join("sessions.sock");
        let listener = UnixListener::bind(&socket)
            .map_err(|error| format!("could not listen on {}: {error}", socket.display()))?;
        let listening = listener.as_raw_fd();
        let log = dir.join("host.log");
        let file = std::fs::File::create(&log)
            .map_err(|error| format!("could not create {}: {error}", log.display()))?;
        let mut command = Command::new(program);
        command
            .env(SESSIONS, listening.to_string())
            .env("TZ", "UTC")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .stdin(Stdio::piped())
            .stdout(file.try_clone().map_err(|error| error.to_string())?)
            .stderr(file)
            .process_group(0);
        if let Some(libraries) = libraries {
            command.env("LD_LIBRARY_PATH", libraries);
        }
        // unsafe(ffi)
        unsafe {
            command.pre_exec(move || match libc::fcntl(listening, libc::F_SETFD, 0) {
                -1 => Err(std::io::Error::last_os_error()),
                _ => Ok(()),
            });
        }
        let spawned = command.spawn();
        drop(listener);
        let mut child = spawned.map_err(|error| format!("could not start {program}: {error}"))?;
        let stdin = child.stdin.take().ok_or("the host has no stdin")?;
        Ok(Self {
            child,
            _stdin: stdin,
            socket,
            program: program.to_owned(),
            libraries: libraries.map(str::to_owned),
            number,
        })
    }

    fn kill(mut self) {
        crate::launch::kill(self.child.id());
        let _ = self.child.wait();
    }

    /// Asks for a session, answering the connection its end is said on once it has started.
    fn begin(
        &mut self,
        arguments: &[String],
        environment: &[(String, String)],
        log: &Path,
    ) -> Result<BufReader<UnixStream>, String> {
        let mut stream = UnixStream::connect(&self.socket)
            .map_err(|error| format!("could not reach the shared host: {error}"))?;
        stream
            .set_read_timeout(Some(STARTING))
            .map_err(|error| error.to_string())?;
        let mut asked = Vec::new();
        for argument in arguments {
            asked.push(format!("a{argument}"));
        }
        for (name, value) in environment {
            asked.push(format!("e{name}={value}"));
        }
        asked.push(format!("l{}", log.display()));
        if asked.iter().any(|part| part.contains(['\0', '\n'])) {
            return Err("a session's arguments and environment hold no NUL or newline".to_owned());
        }
        writeln!(stream, "{}", asked.join("\0"))
            .map_err(|error| format!("could not ask the shared host for a session: {error}"))?;
        let mut reply = BufReader::new(stream);
        let mut line = String::new();
        reply
            .read_line(&mut line)
            .map_err(|error| format!("the shared host did not start the session: {error}"))?;
        match line.trim_end() {
            "started" => Ok(reply),
            "" => Err("the shared host ended before it started the session".to_owned()),
            other => Err(format!(
                "the shared host did not start the session: {other}"
            )),
        }
    }
}

/// A session of a shared host, which [`Session::end`] waits out.
pub(crate) struct Session {
    host: Option<Host>,
    reply: BufReader<UnixStream>,
}

impl Session {
    /// Starts a session on an idle host of `program` with `libraries`, `before` when it is one
    /// (the host a program restarting ran on), or on a new one.
    pub(crate) fn start(
        program: &str,
        libraries: Option<&str>,
        before: Option<u32>,
        arguments: &[String],
        environment: &[(String, String)],
        log: &Path,
    ) -> Result<Self, String> {
        let reused = {
            let mut idle = idle();
            let fits =
                |host: &Host| host.program == program && host.libraries.as_deref() == libraries;
            idle.iter()
                .position(|host| fits(host) && Some(host.number) == before)
                .or_else(|| idle.iter().position(fits))
                .map(|at| idle.remove(at))
        };
        // A host that has run sessions may have ended since its last; one of its own is tried
        // once before the start fails.
        if let Some(mut host) = reused {
            match host.begin(arguments, environment, log) {
                Ok(reply) => {
                    return Ok(Self {
                        host: Some(host),
                        reply,
                    });
                }
                Err(_) => host.kill(),
            }
        }
        let mut host = Host::spawn(program, libraries)?;
        match host.begin(arguments, environment, log) {
            Ok(reply) => Ok(Self {
                host: Some(host),
                reply,
            }),
            Err(error) => {
                host.kill();
                Err(error)
            }
        }
    }

    /// Waits for the session to end, at most `timeout`, failing unless it ended cleanly; the
    /// host then waits for the next start.
    pub(crate) fn end(self, timeout: Duration) -> Result<(), String> {
        self.ended(timeout).and_then(|clean| clean)
    }

    /// Waits for the session to end, at most `timeout`, however it ends: `Ok` with whether it
    /// ended cleanly (the session's own error otherwise), `Err` when it did not end. Only a host
    /// whose session ended cleanly runs another.
    pub(crate) fn ended(mut self, timeout: Duration) -> Result<Result<(), String>, String> {
        let _ = self.reply.get_ref().set_read_timeout(Some(timeout));
        let mut line = String::new();
        let read = self.reply.read_line(&mut line);
        let host = self
            .host
            .take()
            .expect("a session has its host until it ends");
        match (read, line.trim_end()) {
            (Ok(_), "ended") => {
                idle().push(host);
                Ok(Ok(()))
            }
            (Ok(_), "") => {
                host.kill();
                Ok(Err("the shared host ended during the session".to_owned()))
            }
            (Ok(_), failed) => {
                host.kill();
                Ok(Err(failed
                    .strip_prefix("failed: ")
                    .unwrap_or(failed)
                    .to_owned()))
            }
            (Err(_), _) => {
                host.kill();
                Err(format!(
                    "the session did not end within {} seconds",
                    timeout.as_secs()
                ))
            }
        }
    }

    /// Which host it runs on, for [`Session::start`]'s `before`.
    pub(crate) fn host(&self) -> Option<u32> {
        self.host.as_ref().map(|host| host.number)
    }

    /// Ends the session at once, with its host.
    pub(crate) fn kill(mut self) {
        if let Some(host) = self.host.take() {
            host.kill();
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(host) = self.host.take() {
            host.kill();
        }
    }
}
