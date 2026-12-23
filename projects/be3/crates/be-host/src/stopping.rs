//! How be-host hears that the system stops it, with no way to say no: SIGTERM, as a shutdown or a
//! service manager sends it, or the end of the Windows session. The window then closes as a
//! person's Close anyway closes it, after waiting `WAIT` at most on the apps and the stack
//! (`RootShell::stopped_by_the_system`).

use std::{io, time::Duration};

/// How long the window waits for the changes to be saved before it closes without.
pub(crate) const WAIT: Duration = Duration::from_secs(3);

/// How often it asks the root meanwhile whether everything is saved.
pub(crate) const ASK: Duration = Duration::from_millis(200);

/// How long after it was stopped the process ends whatever it does, such as one whose hidden
/// window gets no frames to close in. Windows ends it itself after five seconds.
const LIMIT: Duration = Duration::from_secs(6);

/// Calls `heard` once the system stops be-host, on a thread of its own.
pub(crate) fn listen(heard: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        let stop = move || {
            eprintln!("be-host: the system stops it");
            heard();
            std::thread::sleep(LIMIT);
            eprintln!("be-host: ended before it closed, so the last changes may be lost");
            std::process::exit(143);
        };
        if let Err(error) = hear(stop) {
            eprintln!("be-host: cannot hear when the system stops it: {error}");
        }
    });
}

#[cfg(unix)]
fn hear(stop: impl FnOnce()) -> io::Result<()> {
    tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .build()?
        .block_on(async {
            terminations()?.recv().await;
            io::Result::Ok(())
        })?;
    stop();
    Ok(())
}

#[cfg(unix)]
fn terminations() -> io::Result<tokio::signal::unix::Signal> {
    tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
}

#[cfg(windows)]
fn hear(stop: impl Fn() + 'static) -> io::Result<()> {
    be_host_win32::hear_session_end(stop)
}

#[cfg(all(test, unix))]
mod tests;
