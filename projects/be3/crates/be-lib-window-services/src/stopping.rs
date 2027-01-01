//! Hearing that the system stops the program, which cannot say no: SIGTERM, as a shutdown or a
//! service manager sends it, SIGHUP, as its terminal closes, Ctrl-C there, or the end of the
//! Windows session. A platform hands it on as `App::stopped`.

#[cfg(windows)]
mod session_end;

use std::io::{self, Write as _};
use std::sync::{Arc, Mutex, Once, PoisonError, Weak, mpsc};
use std::time::{Duration, Instant};

use be_lib_window_system::app::Waker;

/// How long a program has to save and close, from when the system stops it.
const WAIT: Duration = Duration::from_secs(3);

/// How long after it was stopped the process ends whatever it does, such as one whose hidden
/// window gets no frames to close in. Windows ends it itself after five seconds.
const LIMIT: Duration = Duration::from_millis(4_500);

/// The platforms that run a program in this process.
static RUNNING: Mutex<Vec<Weak<Heard>>> = Mutex::new(Vec::new());

/// A platform's ear for the system stopping the program it runs, as long as it is kept. Once the
/// process had one, the system stopping it while none is kept ends it at once.
pub struct Stopping(Arc<Heard>);

struct Heard {
    at: Mutex<Option<Instant>>,
    waker: Waker,
}

impl Stopping {
    /// Wakes `waker` once the system stops the program.
    pub fn listen(waker: Waker) -> Self {
        static HEARS: Once = Once::new();
        let heard = Arc::new(Heard {
            at: Mutex::default(),
            waker,
        });
        let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
        running.retain(|heard| heard.strong_count() > 0);
        running.push(Arc::downgrade(&heard));
        HEARS.call_once(|| {
            let (starting, listens) = mpsc::channel();
            std::thread::spawn(|| {
                if let Err(error) = hear(starting, |code| end(code, LIMIT)) {
                    say(format_args!(
                        "the program cannot hear when the system stops it: {error}"
                    ));
                }
            });
            // Until then a signal ends the process at once.
            let _ = listens.recv();
        });
        Self(heard)
    }

    /// How long the program has left, once after the system stopped it.
    pub fn take(&self) -> Option<Duration> {
        let mut at = self.0.at.lock().unwrap_or_else(PoisonError::into_inner);
        Some(WAIT.saturating_sub(at.take()?.elapsed()))
    }
}

/// Tells every platform that runs a program, and ends the process with `code` if it still runs
/// after `limit`, or at once where none does.
fn end(code: i32, limit: Duration) {
    let ends = Instant::now() + limit;
    let running: Vec<_> = {
        let running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
        running.iter().filter_map(Weak::upgrade).collect()
    };
    if running.is_empty() {
        std::process::exit(code);
    }
    say(format_args!("the system stops the program"));
    for heard in running {
        *heard.at.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
        heard.waker.wake();
    }
    std::thread::sleep(ends.saturating_duration_since(Instant::now()));
    say(format_args!(
        "the program ended before it closed, so its last changes may be lost"
    ));
    std::process::exit(code);
}

/// Says `what` where someone may still read it: a terminal that closed takes nothing more, at which
/// `eprintln` panics.
fn say(what: std::fmt::Arguments<'_>) {
    let _ = writeln!(io::stderr(), "beui: {what}");
}

/// Calls `stop` with the code of a process a signal ends, once one asks it to stop. It lets go of
/// `starting` once it listens.
#[cfg(unix)]
fn hear(starting: mpsc::Sender<()>, stop: impl FnOnce(i32)) -> io::Result<()> {
    let signal = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .build()?
        .block_on(async {
            let stops = stops()?;
            drop(starting);
            io::Result::Ok(stops.await)
        })?;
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
fn hear(starting: mpsc::Sender<()>, stop: impl Fn(i32) + 'static) -> io::Result<()> {
    // Until it listens the session's end ends the process, as any other's.
    drop(starting);
    session_end::hear_session_end(move || stop(143))
}

#[cfg(all(test, unix))]
mod tests;
