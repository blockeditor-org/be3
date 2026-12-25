use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use beui_layer_drive::Reply;

use crate::{Unanswered, launch, request};

/// How beui-layer-drive's `close` answers once the window closed.
const CLOSED: &str = "The window closed.";
const CLOSING: Duration = Duration::from_secs(60);
const LOG_TAIL: usize = 40;
const PANIC_LINES: usize = 12;

/// What [`Driven::start`] starts.
#[derive(Clone, Debug, Default)]
pub struct Start {
    pub program: String,
    pub arguments: Vec<String>,
    /// The headless window's size, `WIDTHxHEIGHT[@SCALE]`.
    pub size: String,
    /// `LD_LIBRARY_PATH` for the program.
    pub libraries: Option<String>,
    pub space: bool,
    pub render: bool,
    /// Set in the program's environment on top of what `be-drive run` sets.
    pub environment: Vec<(String, String)>,
}

/// A program started headless for a test, with fresh data in a directory of its own and its
/// clock pinned, as `be-drive run` starts one: projects/be3/crates/be-host-tests drives be-host through it.
///
/// Unless `render` is set it runs with `BEUI_RENDERER=none`: frames are painted but no GPU draws
/// them, so `paint` works and `shot` does not, and neither does anything that is a texture
/// (space's 3D view, block previews).
pub struct Driven {
    child: Option<Running>,
    dir: PathBuf,
    socket: PathBuf,
    log: PathBuf,
    timeout: Duration,
    start: Start,
    starts: u32,
    /// The shared host the session `shut` closed ran on.
    ran_on: Option<u32>,
}

/// The program as it runs: a process of its own, or a session of a shared host
/// ([`crate::shared`]).
enum Running {
    Own(Child),
    Session(crate::shared::Session),
}

impl Running {
    fn start(
        start: &Start,
        fresh: bool,
        before: Option<u32>,
        dir: &Path,
        log: &Path,
        first: &[&str],
    ) -> Result<Self, String> {
        match crate::shared::enabled() {
            true => launch::session(start, fresh, before, dir, log, first).map(Self::Session),
            false => launch::start(start, fresh, dir, log, first).map(Self::Own),
        }
    }

    fn kill(self) {
        match self {
            Self::Own(mut child) => {
                launch::kill(child.id());
                let _ = child.wait();
            }
            Self::Session(session) => session.kill(),
        }
    }

    /// Waits for it to end, failing unless it ends cleanly.
    fn wait_for_exit(self, timeout: Duration) -> Result<(), String> {
        match self {
            Self::Own(child) => launch::wait_for_exit(child, timeout),
            Self::Session(session) => session.end(timeout),
        }
    }

    /// Waits for it to end, however it ends.
    fn wait_for_end(self, timeout: Duration) -> Result<(), String> {
        match self {
            Self::Own(child) => launch::wait_for_end(child, timeout).map(|_| ()),
            Self::Session(session) => session.ended(timeout).map(|_| ()),
        }
    }
}

impl Driven {
    pub fn start(start: Start) -> Result<Self, String> {
        static STARTED: AtomicU32 = AtomicU32::new(0);
        let dir = Path::new("/tmp").join(format!(
            "be3-{}-{}",
            std::process::id(),
            STARTED.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)
            .map_err(|error| format!("could not create {}: {error}", dir.display()))?;
        let mut driven = Self {
            child: None,
            socket: dir.join("drive.sock"),
            log: PathBuf::new(),
            dir,
            timeout: crate::TIMEOUT,
            start,
            starts: 1,
            ran_on: None,
        };
        driven.log = driven.log_path();
        driven.child = Some(Running::start(
            &driven.start,
            true,
            None,
            &driven.dir,
            &driven.log,
            launch::SETTLED,
        )?);
        Ok(driven)
    }

    /// Where this start's log goes: in `KEEP_LOGS`, when set, named after the program, its
    /// directory and the start, so it stays however the run ends (a kill included); else beside
    /// its data, gone with it.
    fn log_path(&self) -> PathBuf {
        let name = match self.starts {
            1 => "app.log".to_owned(),
            starts => format!("app.{starts}.log"),
        };
        let Some(keep) = std::env::var_os(KEEP_LOGS) else {
            return self.dir.join(name);
        };
        let keep = PathBuf::from(keep);
        let _ = std::fs::create_dir_all(&keep);
        let run = self
            .dir
            .file_name()
            .map_or_else(String::new, |run| run.to_string_lossy().into_owned());
        keep.join(format!("{}.{run}.{name}", self.name()))
    }

    /// Closes the program as [`Driven::close`] does, failing unless it exits cleanly, and
    /// starts it again on the data it kept, as a person quitting and opening it again. The log
    /// starts over in a file of its own, so the one before stays beside it.
    pub fn restart(&mut self) -> Result<(), String> {
        let arguments = self.start.arguments.clone();
        self.restart_with(arguments)
    }

    /// Closes the program, failing unless it exits cleanly, and starts it again on the data it
    /// kept with `arguments` in place of those it was started with. They stay: a later
    /// `restart` starts it with them too.
    pub fn restart_with(&mut self, arguments: Vec<String>) -> Result<(), String> {
        self.start.arguments = arguments;
        self.shut()?;
        self.start_on_its_data(launch::SETTLED)
    }

    /// Closes the program, failing unless it exits cleanly, for `start_again` to start it on the
    /// data it kept.
    pub fn shut(&mut self) -> Result<(), String> {
        self.ran_on = match &self.child {
            Some(Running::Session(session)) => session.host(),
            _ => None,
        };
        self.close_child()
    }

    /// Starts the program `shut` closed, answering with its first frame, whatever it still does.
    pub fn start_again(&mut self) -> Result<(), String> {
        self.start_on_its_data(launch::SHOWN)
    }

    fn start_on_its_data(&mut self, first: &[&str]) -> Result<(), String> {
        self.starts += 1;
        self.log = self.log_path();
        self.child = Some(Running::start(
            &self.start,
            false,
            self.ran_on.take(),
            &self.dir,
            &self.log,
            first,
        )?);
        Ok(())
    }

    /// The program's process, or none for a session of a shared host.
    pub fn process(&self) -> Option<u32> {
        match &self.child {
            Some(Running::Own(child)) => Some(child.id()),
            _ => None,
        }
    }

    pub fn set_timeout(&mut self, timeout: Duration) {
        self.timeout = timeout;
    }

    pub fn log_report(&self) -> String {
        log_report(
            &self.name(),
            &std::fs::read_to_string(&self.log).unwrap_or_default(),
        )
    }

    pub fn request(&self, words: &[&str]) -> Result<Reply, String> {
        self.request_within(words, self.timeout)
    }

    /// `request` with a timeout of its own, rather than the one `set_timeout` set.
    pub fn request_within(&self, words: &[&str], timeout: Duration) -> Result<Reply, String> {
        let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        request(&self.socket, &words, timeout).map_err(|error| error.to_string())
    }

    /// Asks the program to close and fails unless it exits cleanly within [`CLOSING`].
    pub fn close(mut self) -> Result<(), String> {
        self.close_child()
    }

    /// Waits for the program to exit on its own, as one does once it stopped, and answers its
    /// log; fails unless it exits within [`CLOSING`].
    pub fn exits(mut self) -> Result<String, String> {
        let Some(child) = self.child.take() else {
            return Err("the program is not running".to_owned());
        };
        child
            .wait_for_end(CLOSING)
            .map_err(|error| format!("{error}\n\n{}", self.log_report()))?;
        Ok(std::fs::read_to_string(&self.log).unwrap_or_default())
    }

    fn close_child(&mut self) -> Result<(), String> {
        let Some(child) = self.child.take() else {
            return Ok(());
        };
        let closed = match request(&self.socket, &["close".to_owned()], self.timeout) {
            Ok(Reply::Text(text)) if !text.starts_with(CLOSED) => {
                child.kill();
                Err(format!(
                    "the program stayed open when asked to close (to ask about unsaved changes?), and changed:\n{text}"
                ))
            }
            Ok(_) | Err(Unanswered::Closed) => child.wait_for_exit(CLOSING),
            Err(Unanswered::Failed(error)) => {
                child.kill();
                Err(error)
            }
        };
        closed.map_err(|error| format!("{error}\n\n{}", self.log_report()))
    }
}

/// The panics in `log`, the log of the program `name`, and its last lines.
pub fn log_report(name: &str, log: &str) -> String {
    let lines: Vec<&str> = log.lines().collect();
    let mut panics: Vec<(usize, usize)> = Vec::new();
    for (start, line) in lines.iter().enumerate() {
        if line.contains(" panicked") && panics.last().is_none_or(|(_, end)| *end <= start) {
            panics.push((start, panic_end(&lines, start)));
        }
    }
    let mut tail = lines.len().saturating_sub(LOG_TAIL);
    if let Some(&(start, _)) = panics
        .iter()
        .find(|(start, end)| *start < tail && tail < *end)
    {
        tail = start;
    }
    let before: Vec<String> = panics
        .iter()
        .filter(|(start, _)| *start < tail)
        .map(|&(start, end)| lines[start..end.min(tail)].join("\n"))
        .collect();
    let end = match lines.is_empty() {
        true => format!("{name} logged nothing."),
        false => format!("The end of {name}'s log:\n{}", lines[tail..].join("\n")),
    };
    match before.is_empty() {
        true => end,
        false => format!(
            "{name}'s panics before that:\n{}\n\n{end}",
            before.join("\n\n")
        ),
    }
}

fn panic_end(lines: &[&str], start: usize) -> usize {
    let message = lines[start + 1..]
        .iter()
        .take(PANIC_LINES)
        .position(|line| {
            line.is_empty() || line.starts_with("note: run with") || *line == "stack backtrace:"
        })
        .map_or_else(
            || lines.len().min(start + 1 + PANIC_LINES),
            |end| start + 1 + end,
        );
    let mut end = message;
    while end < lines.len() && (lines[end].is_empty() || lines[end] == "stack backtrace:") {
        end += 1;
    }
    let frames = lines[end..]
        .iter()
        .take_while(|line| backtrace_line(line))
        .count();
    if frames == 0 {
        return message;
    }
    end += frames;
    if lines
        .get(end)
        .is_some_and(|line| line.starts_with("note: Some details are omitted"))
    {
        end += 1;
    }
    end
}

fn backtrace_line(line: &str) -> bool {
    let trimmed = line.trim_start();
    if trimmed.len() == line.len() {
        return false;
    }
    trimmed.starts_with("at ")
        || trimmed.split_once(": ").is_some_and(|(frame, _)| {
            !frame.is_empty() && frame.bytes().all(|b| b.is_ascii_digit())
        })
}

/// Where a program writes its logs (every start's) when set, rather than beside its data, so a
/// run that fails or is killed keeps them whole: a test's failure carries only the end of the
/// last one. `stress` sets it for each run, and removes it for a run that passed.
pub const KEEP_LOGS: &str = "BE_DRIVE_KEEP_LOGS";

impl Drop for Driven {
    fn drop(&mut self) {
        if let Some(child) = self.child.take() {
            child.kill();
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Driven {
    /// The program's file name, which its log is reported under.
    fn name(&self) -> String {
        Path::new(&self.start.program).file_name().map_or_else(
            || "the program".to_owned(),
            |name| name.to_string_lossy().into_owned(),
        )
    }
}

#[cfg(test)]
mod tests;
