//! Sessions: one be-host process that runs one headless session after another, for the host
//! tests (crates/be-host-tests), so that what a start costs once per process (V8 compiling the
//! same libraries and apps, reading and checking their modules) is paid once for several tests
//! rather than once for each (guides/testing_a_gui.md, 6, Shared starts).
//!
//! With `BE3_HOST_SESSIONS=FD`, a listening Unix socket be-tool-drive hands it
//! (crates/be-tool-drive/src/shared.rs), be-host runs each session a connection asks for, one
//! at a time, as a process of its own would run: the connection sends the session's arguments,
//! environment and log, and reads `started` once the session's drive socket listens, then, when
//! the session ends, `ended` or `failed: WHY`. Between sessions the process keeps what is the
//! same whatever a session does: V8, its compiled modules and the modules it read. It exits once
//! its stdin, a pipe from the process that started it, closes.

use std::error::Error;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, IntoRawFd};
use std::os::unix::net::{UnixListener, UnixStream};

use beui_host::native::environment;

/// The variable naming the socket be-host takes sessions on, as a file descriptor.
pub const SESSIONS: &str = "BE3_HOST_SESSIONS";

/// What a connection asks for, NUL-separated, each part tagged by its first byte: `a` an
/// argument, `e` a `NAME=VALUE` to set in the environment, `l` the log's path.
struct Asked {
    arguments: Vec<String>,
    environment: Vec<(String, String)>,
    log: Option<String>,
}

fn read_asked(stream: &mut UnixStream) -> Result<Asked, String> {
    let mut bytes = Vec::new();
    BufReader::new(stream)
        .read_until(b'\n', &mut bytes)
        .map_err(|error| format!("could not read the session asked for: {error}"))?;
    let text = String::from_utf8(bytes).map_err(|_| "the session asked for is not UTF-8")?;
    let mut asked = Asked {
        arguments: Vec::new(),
        environment: Vec::new(),
        log: None,
    };
    for part in text
        .trim_end_matches('\n')
        .split('\0')
        .filter(|part| !part.is_empty())
    {
        let (tag, value) = part.split_at(1);
        match tag {
            "a" => asked.arguments.push(value.to_owned()),
            "e" => {
                let (name, value) = value
                    .split_once('=')
                    .ok_or_else(|| format!("{value:?} is not NAME=VALUE"))?;
                asked.environment.push((name.to_owned(), value.to_owned()));
            }
            "l" => asked.log = Some(value.to_owned()),
            _ => return Err(format!("the session asked for has a part {part:?}")),
        }
    }
    Ok(asked)
}

/// Takes sessions on `listening` until this process's stdin closes.
pub async fn serve(listening: &str) -> Result<(), Box<dyn Error>> {
    let fd: std::os::fd::RawFd = listening
        .parse()
        .map_err(|_| format!("{SESSIONS} takes a file descriptor, not {listening}"))?;
    // unsafe(ffi)
    let listener = unsafe { <UnixListener as std::os::fd::FromRawFd>::from_raw_fd(fd) };
    // unsafe(env)
    unsafe {
        std::env::remove_var(SESSIONS);
    }
    std::thread::Builder::new()
        .name("sessions stdin".to_owned())
        .spawn(|| {
            let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
            std::process::exit(0);
        })?;
    be_wasm_host::keep_compiled();
    let mut set: Vec<String> = Vec::new();
    for stream in listener.incoming() {
        let mut stream = stream?;
        let asked = match read_asked(&mut stream) {
            Ok(asked) => asked,
            Err(error) => {
                let _ = writeln!(stream, "failed: {error}");
                continue;
            }
        };
        let ended = run(&asked, &mut set, &mut stream);
        let _ = std::io::stdout().flush();
        let _ = std::io::stderr().flush();
        let _ = match ended {
            Ok(()) => writeln!(stream, "ended"),
            Err(error) => writeln!(stream, "failed: {}", error.to_string().replace('\n', " ")),
        };
    }
    Ok(())
}

fn run(
    asked: &Asked,
    set: &mut Vec<String>,
    stream: &mut UnixStream,
) -> Result<(), Box<dyn Error>> {
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    if let Some(log) = &asked.log {
        let file = std::fs::File::create(log)
            .map_err(|error| format!("could not create {log}: {error}"))?;
        // unsafe(ffi)
        unsafe {
            libc::dup2(file.as_raw_fd(), 1);
            libc::dup2(file.as_raw_fd(), 2);
        }
    }
    // The last session's variables go, so each session sees only its own over the process's.
    // unsafe(env)
    unsafe {
        for name in set.drain(..) {
            std::env::remove_var(name);
        }
        for (name, value) in &asked.environment {
            std::env::set_var(name, value);
            set.push(name.clone());
        }
    }
    let socket = std::env::var(environment::DRIVE_SOCKET)
        .map_err(|_| format!("a session needs {}", environment::DRIVE_SOCKET))?;
    let _ = std::fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket)
        .map_err(|error| format!("could not listen on {socket}: {error}"))?;
    // The runner takes the listener over, as it does one a launcher hands it.
    let listening = listener.into_raw_fd();
    // unsafe(env)
    unsafe {
        std::env::set_var(environment::DRIVE_LISTENER, listening.to_string());
    }
    set.push(environment::DRIVE_LISTENER.to_owned());
    writeln!(stream, "started")?;
    let dev_token = std::env::var(crate::DEV_TOKEN)
        .ok()
        .filter(|token| !token.is_empty());
    // unsafe(env)
    unsafe {
        std::env::remove_var(crate::DEV_TOKEN);
    }
    let platform = std::env::var(environment::PLATFORM).ok();
    let arguments = crate::arguments::parse(
        &asked.arguments,
        platform.as_deref(),
        crate::arguments::LINUX,
    )?;
    forget_last_session();
    // On a thread of its own, so what a session keeps per thread (the host's runtime, its
    // desk, beui's reactive graph) starts afresh, as in a process of its own. The main
    // thread's stack size, which a deep tree or a guest's calls may need.
    std::thread::Builder::new()
        .name("be_host".to_owned())
        .stack_size(SESSION_STACK)
        .spawn(move || {
            beui_host_window::block_on(crate::run_host(arguments, dev_token, false))
                .map_err(|error| error.to_string())
        })?
        .join()
        .map_err(|_| "the session panicked")??;
    // A process ends with its stack's worker, which keeps what it held as it stops; a session
    // ends once it has, so the next one, here or in another process, finds it kept.
    be_host_stack::stop_and_wait();
    Ok(())
}

/// A session thread's stack: the main thread's usual 8 MiB.
const SESSION_STACK: usize = 8 << 20;

/// Lets go of what the session before left in the process's own state, which a process of its
/// own starts without: its notices, whether it ran as a desktop, the blocks it cut. The rest of
/// that state is set again as a host starts (the block stack's, `be_host_stack::start`), keyed
/// by thread (a session runs on a thread of its own), or the same for every session.
fn forget_last_session() {
    be_host_base::notices::clear();
    be_host_blocks::published::run_as_desktop(false);
    be_host_blocks::cuts::record([]);
}
