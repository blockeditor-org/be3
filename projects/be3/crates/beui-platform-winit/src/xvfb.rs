//! An X server of a test's own, for the tests that talk to X11 (the clipboard's, and the window
//! contract's conformance under X11). They skip, saying so, where Xvfb is not installed, as on
//! the build server's workers.

use std::io::BufRead as _;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Fails the whole test binary, stopping its Xvfb first, if a test that talks
/// to an X server has not finished within a minute: a broken owner otherwise
/// hangs the read.
pub(crate) struct Watchdog {
    _alive: std::sync::mpsc::Sender<()>,
}

impl Watchdog {
    pub(crate) fn start(server: &Xvfb) -> Self {
        let (alive, watched) = std::sync::mpsc::channel::<()>();
        let child = Arc::clone(&server.child);
        std::thread::spawn(move || {
            if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) =
                watched.recv_timeout(Duration::from_secs(60))
            {
                eprintln!("an X test did not finish within a minute");
                let _ = lock(&child).kill();
                std::process::abort();
            }
        });
        Self { _alive: alive }
    }
}

/// An Xvfb server of the test's own, stopped when dropped; `None`, with a
/// message, where Xvfb is not installed.
pub(crate) struct Xvfb {
    child: Arc<Mutex<Child>>,
    pub(crate) display: String,
}

impl Xvfb {
    pub(crate) fn start() -> Option<Self> {
        let spawned = Command::new("Xvfb")
            .args([
                "-displayfd",
                "1",
                "-nolisten",
                "tcp",
                "-screen",
                "0",
                "640x480x24",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let mut child = match spawned {
            Ok(child) => child,
            Err(error) => {
                eprintln!(
                    "skipped: Xvfb could not start ({error}); install it with apt install xvfb"
                );
                return None;
            }
        };
        // Xvfb writes its display number once it accepts connections.
        let mut line = String::new();
        let read = std::io::BufReader::new(child.stdout.take()?).read_line(&mut line);
        if read.is_err() || line.trim().is_empty() {
            let _ = child.kill();
            eprintln!("skipped: Xvfb started but named no display");
            return None;
        }
        Some(Self {
            display: format!(":{}", line.trim()),
            child: Arc::new(Mutex::new(child)),
        })
    }
}

impl Drop for Xvfb {
    fn drop(&mut self) {
        let mut child = lock(&self.child);
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn lock(child: &Mutex<Child>) -> MutexGuard<'_, Child> {
    child.lock().unwrap_or_else(PoisonError::into_inner)
}
