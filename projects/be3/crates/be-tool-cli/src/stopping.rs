//! How a command that runs until it is stopped (`be sync --watch`, `be TARGET terminal-host`,
//! `be BLOCK host`) hears that it is: Ctrl-C, SIGTERM, which a service manager stops it with, or
//! SIGHUP, which a terminal that closes sends.

/// The signals heard, from when it is made: until then each ends the process.
struct Signals {
    #[cfg(unix)]
    terminated: tokio::signal::unix::Signal,
    #[cfg(unix)]
    hung_up: tokio::signal::unix::Signal,
}

impl Signals {
    fn listen() -> std::io::Result<Self> {
        Ok(Self {
            #[cfg(unix)]
            terminated: tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?,
            #[cfg(unix)]
            hung_up: tokio::signal::unix::signal(tokio::signal::unix::SignalKind::hangup())?,
        })
    }

    /// Waits for the next, answering the code of a process it ends.
    async fn next(&mut self) -> i32 {
        #[cfg(unix)]
        tokio::select! {
            _ = tokio::signal::ctrl_c() => 130,
            _ = self.terminated.recv() => 143,
            _ = self.hung_up.recv() => 129,
        }
        #[cfg(not(unix))]
        {
            let _ = tokio::signal::ctrl_c().await;
            130
        }
    }
}

/// Answers once the process is asked to stop, from when being asked again exits it at once.
pub async fn asked() {
    let mut signals = match Signals::listen() {
        Ok(signals) => signals,
        Err(error) => {
            // Each signal ends the process still, as it does where none is heard.
            eprintln!("be: cannot hear when it is asked to stop: {error}");
            return std::future::pending().await;
        }
    };
    signals.next().await;
    eprintln!("be: stopping; press Ctrl-C again to exit at once");
    tokio::spawn(async move {
        let code = signals.next().await;
        eprintln!("be: exited before it stopped, so the last changes may be lost");
        std::process::exit(code);
    });
}

#[cfg(all(test, unix))]
mod tests;
