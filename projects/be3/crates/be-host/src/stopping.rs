//! How be-host hears that the system stops it, with no way to say no: SIGTERM, as a shutdown or a
//! service manager sends it, SIGHUP, as its terminal closes, Ctrl-C there, or the end of the Windows
//! session. The window then closes as a person's Close anyway closes it, after waiting `WAIT` at
//! most on the apps and the stack
//! (`RootShell::stopped_by_the_system`).

use std::io::{self, Write as _};
use std::time::Duration;

/// How long the window waits for the changes to be saved before it closes without.
pub(crate) const WAIT: Duration = Duration::from_secs(3);

/// How long after it was stopped the process ends whatever it does, such as one whose hidden
/// window gets no frames to close in. Windows ends it itself after five seconds.
const LIMIT: Duration = Duration::from_millis(4_500);

/// Calls `heard` once the system stops be-host, on a thread of its own.
pub(crate) fn listen(heard: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        if let Err(error) = hear(move |code| end(&heard, code, LIMIT)) {
            say(format_args!(
                "cannot hear when the system stops it: {error}"
            ));
        }
    });
}

/// Calls `heard`, and ends the process with `code` if it still runs after `limit`.
fn end(heard: impl Fn(), code: i32, limit: Duration) {
    let ends = std::time::Instant::now() + limit;
    heard();
    say(format_args!("the system stops it"));
    // Whatever becomes of its window, no fault ends it from here on.
    be_host_root::keeper::closes();
    std::thread::sleep(ends.saturating_duration_since(std::time::Instant::now()));
    say(format_args!(
        "ended before it closed, so the last changes may be lost"
    ));
    std::process::exit(code);
}

/// Says `what` where someone may still read it: a terminal that closed takes nothing more, at which
/// `eprintln` panics.
fn say(what: std::fmt::Arguments<'_>) {
    let _ = writeln!(io::stderr(), "be-host: {what}");
}

/// Calls `stop` with the code of a process a signal ends, once one asks it to stop.
#[cfg(unix)]
fn hear(stop: impl FnOnce(i32)) -> io::Result<()> {
    let signal = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .build()?
        .block_on(async { io::Result::Ok(stops()?.await) })?;
    stop(128 + signal);
    Ok(())
}

/// Answers the signal that asks it to stop, heard from when this returns. A hangup or Ctrl-C that
/// whoever started it had ignored (`nohup`) stays so.
#[cfg(unix)]
fn stops() -> io::Result<impl Future<Output = i32>> {
    let mut heard = Vec::new();
    for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
        if signal == libc::SIGTERM || !is_ignored(signal)? {
            let kind = tokio::signal::unix::SignalKind::from_raw(signal);
            heard.push((signal, tokio::signal::unix::signal(kind)?));
        }
    }
    Ok(std::future::poll_fn(move |context| {
        let came = heard
            .iter_mut()
            .find_map(|(signal, stream)| stream.poll_recv(context).is_ready().then_some(*signal));
        came.map_or(std::task::Poll::Pending, std::task::Poll::Ready)
    }))
}

#[cfg(unix)]
fn is_ignored(signal: i32) -> io::Result<bool> {
    // SAFETY: with no new action it only writes the one in place to `held`, valid as zeroes.
    // unsafe(ffi)
    unsafe {
        let mut held: libc::sigaction = std::mem::zeroed();
        match libc::sigaction(signal, std::ptr::null(), &raw mut held) {
            0 => Ok(held.sa_sigaction == libc::SIG_IGN),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

#[cfg(windows)]
fn hear(stop: impl Fn(i32) + 'static) -> io::Result<()> {
    be_host_win32::hear_session_end(move || stop(143))
}

#[cfg(all(test, unix))]
mod tests;
